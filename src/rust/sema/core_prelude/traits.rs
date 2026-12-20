pub mod clone {
    pub trait Clone {
        fn clone(&self) -> Self;
        fn clone_from(&mut self, source: &Self) {
            *self = source.clone();
        }
    }

    pub unsafe trait TrivialClone: Clone {}
    unsafe impl TrivialClone for () {}
    unsafe impl TrivialClone for bool {}
    unsafe impl TrivialClone for char {}
    unsafe impl TrivialClone for i8 {}
    unsafe impl TrivialClone for i16 {}
    unsafe impl TrivialClone for i32 {}
    unsafe impl TrivialClone for i64 {}
    unsafe impl TrivialClone for i128 {}
    unsafe impl TrivialClone for isize {}
    unsafe impl TrivialClone for u8 {}
    unsafe impl TrivialClone for u16 {}
    unsafe impl TrivialClone for u32 {}
    unsafe impl TrivialClone for u64 {}
    unsafe impl TrivialClone for u128 {}
    unsafe impl TrivialClone for usize {}
    unsafe impl TrivialClone for f32 {}
    unsafe impl TrivialClone for f64 {}
    unsafe impl<T: ?Sized> TrivialClone for &T {}
    unsafe impl<T: ?Sized> TrivialClone for *const T {}
    unsafe impl<T: ?Sized> TrivialClone for *mut T {}

    impl Clone for () { #[inline] fn clone(&self) -> () { () } }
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
    impl Clone for bool { #[inline] fn clone(&self) -> bool { *self } }
    impl Clone for char { #[inline] fn clone(&self) -> char { *self } }
    impl Clone for i8 { #[inline] fn clone(&self) -> i8 { *self } }
    impl Clone for i16 { #[inline] fn clone(&self) -> i16 { *self } }
    impl Clone for i32 { #[inline] fn clone(&self) -> i32 { *self } }
    impl Clone for i64 { #[inline] fn clone(&self) -> i64 { *self } }
    impl Clone for i128 { #[inline] fn clone(&self) -> i128 { *self } }
    impl Clone for isize { #[inline] fn clone(&self) -> isize { *self } }
    impl Clone for u8 { #[inline] fn clone(&self) -> u8 { *self } }
    impl Clone for u16 { #[inline] fn clone(&self) -> u16 { *self } }
    impl Clone for u32 { #[inline] fn clone(&self) -> u32 { *self } }
    impl Clone for u64 { #[inline] fn clone(&self) -> u64 { *self } }
    impl Clone for u128 { #[inline] fn clone(&self) -> u128 { *self } }
    impl Clone for usize { #[inline] fn clone(&self) -> usize { *self } }
    impl Clone for f32 { #[inline] fn clone(&self) -> f32 { *self } }
    impl Clone for f64 { #[inline] fn clone(&self) -> f64 { *self } }
    impl<T: Clone, const N: usize> Clone for [T; N] {
        fn clone(&self) -> [T; N] {
            let mut out = crate::mem::MaybeUninit::<[T; N]>::uninit();
            let ptr = out.as_mut_ptr() as *mut T;
            let mut i: usize = 0;
            while i < N {
                unsafe { ptr.add(i).write(Clone::clone(&self[i])); }
                i += 1;
            }
            unsafe { out.assume_init() }
        }
    }
    impl Clone for &str { #[inline] fn clone(&self) -> &str { *self } }
    impl<T: ?Sized> Clone for &T { #[inline] fn clone(&self) -> &T { *self } }
    impl<T: ?Sized> Clone for *const T { #[inline] fn clone(&self) -> *const T { *self } }
    impl<T: ?Sized> Clone for *mut T { #[inline] fn clone(&self) -> *mut T { *self } }
    impl<T> Clone for crate::marker::PhantomData<T> { #[inline] fn clone(&self) -> crate::marker::PhantomData<T> { crate::marker::PhantomData } }
    impl<T: Clone> Clone for crate::option::Option<T> {
        #[inline]
        fn clone(&self) -> crate::option::Option<T> {
            match self {
                crate::option::Option::Some(v) => crate::option::Option::Some(Clone::clone(v)),
                crate::option::Option::None => crate::option::Option::None,
            }
        }
    }
    impl<T: Clone, E: Clone> Clone for crate::result::Result<T, E> {
        #[inline]
        fn clone(&self) -> crate::result::Result<T, E> {
            match self {
                crate::result::Result::Ok(v) => crate::result::Result::Ok(Clone::clone(v)),
                crate::result::Result::Err(e) => crate::result::Result::Err(Clone::clone(e)),
            }
        }
    }
    impl Clone for crate::boxed::Box<str> {
        fn clone(&self) -> crate::boxed::Box<str> {
            let s: &str = self;
            crate::boxed::Box::from(s)
        }
    }
    impl<T: Clone> Clone for crate::boxed::Box<[T]> {
        fn clone(&self) -> crate::boxed::Box<[T]> {
            let sl: &[T] = self;
            crate::slice::to_vec(sl).into_boxed_slice()
        }
    }
    impl<T: Clone> Clone for crate::boxed::Box<T> {
        fn clone(&self) -> crate::boxed::Box<T> {
            crate::boxed::Box::new(Clone::clone(&**self))
        }
    }
}

pub mod default {
    pub trait Default {
        fn default() -> Self;
    }

    impl Default for () { fn default() -> () { () } }
    impl Default for bool { fn default() -> bool { false } }
    impl Default for char { fn default() -> char { '\0' } }
    impl Default for i8 { fn default() -> i8 { 0 } }
    impl Default for i16 { fn default() -> i16 { 0 } }
    impl Default for i32 { fn default() -> i32 { 0 } }
    impl Default for i64 { fn default() -> i64 { 0 } }
    impl<T: Default, const N: usize> Default for [T; N] {
        fn default() -> [T; N] {
            crate::array::from_fn(|_| T::default())
        }
    }
    impl Default for i128 { fn default() -> i128 { 0 } }
    impl Default for isize { fn default() -> isize { 0 } }
    impl Default for u8 { fn default() -> u8 { 0 } }
    impl Default for u16 { fn default() -> u16 { 0 } }
    impl Default for u32 { fn default() -> u32 { 0 } }
    impl Default for u64 { fn default() -> u64 { 0 } }
    impl Default for u128 { fn default() -> u128 { 0 } }
    impl Default for usize { fn default() -> usize { 0 } }
    impl Default for f32 { fn default() -> f32 { 0.0 } }
    impl Default for f64 { fn default() -> f64 { 0.0 } }
    impl Default for &str { fn default() -> &str { "" } }
    impl<T> Default for &[T] { fn default() -> &[T] { &[] } }
    impl<T> Default for &mut [T] { fn default() -> &mut [T] { &mut [] } }
    impl<T> Default for *const T { fn default() -> *const T { 0 as *const T } }
    impl<T> Default for *mut T { fn default() -> *mut T { 0 as *mut T } }
    impl<T> Default for crate::option::Option<T> {
        fn default() -> crate::option::Option<T> {
            crate::option::Option::None
        }
    }
    impl<T> Default for crate::marker::PhantomData<T> {
        fn default() -> crate::marker::PhantomData<T> {
            crate::marker::PhantomData
        }
    }
    impl<T> Default for crate::vec::Vec<T> {
        fn default() -> crate::vec::Vec<T> {
            crate::vec::Vec::new()
        }
    }
    impl Default for crate::string::String {
        fn default() -> crate::string::String {
            crate::string::String::new()
        }
    }
    impl<T: Default> Default for crate::cell::Cell<T> {
        fn default() -> crate::cell::Cell<T> {
            crate::cell::Cell::new(T::default())
        }
    }
    impl<T: Default> Default for crate::cell::RefCell<T> {
        fn default() -> crate::cell::RefCell<T> {
            crate::cell::RefCell::new(T::default())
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
    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
    pub enum Infallible {}

    impl crate::fmt::Display for Infallible {
        fn fmt(&self, _f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            match *self {}
        }
    }

    impl crate::error::Error for Infallible {}

    pub trait From<T> {
        fn from(value: T) -> Self;
    }

    impl<T> From<T> for T {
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

    impl_prim_from!(
        (bool => u8), (bool => u16), (bool => u32), (bool => u64), (bool => u128), (bool => usize),
        (bool => i8), (bool => i16), (bool => i32), (bool => i64), (bool => i128), (bool => isize),
        (u8 => u16), (u8 => u32), (u8 => u64), (u8 => u128), (u8 => usize),
        (u8 => i16), (u8 => i32), (u8 => i64), (u8 => i128), (u8 => isize),
        (u8 => f32), (u8 => f64), (u8 => char),
        (u16 => u32), (u16 => u64), (u16 => u128), (u16 => usize),
        (u16 => i32), (u16 => i64), (u16 => i128), (u16 => isize),
        (u16 => f32), (u16 => f64),
        (u32 => u64), (u32 => u128), (u32 => usize),
        (u32 => i64), (u32 => i128), (u32 => isize),
        (u32 => f64),
        (u64 => u128), (u64 => i128),
        (i8 => i16), (i8 => i32), (i8 => i64), (i8 => i128), (i8 => isize),
        (i8 => f32), (i8 => f64),
        (i16 => i32), (i16 => i64), (i16 => i128), (i16 => isize),
        (i16 => f32), (i16 => f64),
        (i32 => i64), (i32 => i128), (i32 => isize),
        (i32 => f64),
        (i64 => i128),
        (char => u32), (char => u64), (char => u128),
        (f32 => f64),
    );

    pub trait Into<T> {
        fn into(self) -> T;
    }

    impl<T, U> Into<U> for T where U: From<T> {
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

    pub trait TryFrom<T> {
        type Error;
        fn try_from(value: T) -> crate::result::Result<Self, Self::Error>;
    }

    impl<T, U> TryFrom<U> for T where T: From<U> {
        type Error = Infallible;
        fn try_from(value: U) -> crate::result::Result<Self, Infallible> {
            crate::result::Result::Ok(<T as From<U>>::from(value))
        }
    }

    pub trait TryInto<T> {
        type Error;
        fn try_into(self) -> crate::result::Result<T, Self::Error>;
    }

    impl<T, U> TryInto<U> for T where U: TryFrom<T> {
        type Error = <U as TryFrom<T>>::Error;
        fn try_into(self) -> crate::result::Result<U, <U as TryFrom<T>>::Error> {
            <U as TryFrom<T>>::try_from(self)
        }
    }

    pub trait AsRef<T> {
        fn as_ref(&self) -> &T;
    }

    pub trait AsMut<T> {
        fn as_mut(&mut self) -> &mut T;
    }

    pub const fn identity<T>(x: T) -> T {
        x
    }

    impl AsRef<str> for str {
        fn as_ref(&self) -> &str { self }
    }
    impl AsRef<[u8]> for str {
        fn as_ref(&self) -> &[u8] { self.as_bytes() }
    }
    impl AsRef<str> for &str {
        fn as_ref(&self) -> &str { *self }
    }
    impl AsRef<str> for &&str {
        fn as_ref(&self) -> &str { **self }
    }
    impl AsRef<[u8]> for &str {
        fn as_ref(&self) -> &[u8] { (*self).as_bytes() }
    }
    impl AsRef<[u8]> for &&str {
        fn as_ref(&self) -> &[u8] { (**self).as_bytes() }
    }
    impl AsRef<str> for crate::string::String {
        fn as_ref(&self) -> &str { self.as_str() }
    }
    impl AsRef<str> for &crate::string::String {
        fn as_ref(&self) -> &str { (*self).as_str() }
    }
    impl AsRef<[u8]> for crate::string::String {
        fn as_ref(&self) -> &[u8] { self.as_bytes() }
    }
    impl AsRef<[u8]> for &crate::string::String {
        fn as_ref(&self) -> &[u8] { (*self).as_bytes() }
    }
    impl<T> AsRef<[T]> for [T] {
        fn as_ref(&self) -> &[T] { self }
    }
    impl<T> AsMut<[T]> for [T] {
        fn as_mut(&mut self) -> &mut [T] { self }
    }
    impl<T> AsRef<[T]> for &[T] {
        fn as_ref(&self) -> &[T] { *self }
    }
    impl<T> AsRef<[T]> for crate::vec::Vec<T> {
        fn as_ref(&self) -> &[T] { self.as_slice() }
    }
    impl<T> AsMut<[T]> for crate::vec::Vec<T> {
        fn as_mut(&mut self) -> &mut [T] { self.as_mut_slice() }
    }
    impl<T, const N: usize> AsRef<[T]> for [T; N] {
        fn as_ref(&self) -> &[T] { self }
    }
    impl<T, const N: usize> AsMut<[T]> for [T; N] {
        fn as_mut(&mut self) -> &mut [T] { self }
    }
    impl<T: ?Sized, U: ?Sized> AsRef<U> for &T where T: AsRef<U> {
        fn as_ref(&self) -> &U {
            <T as AsRef<U>>::as_ref(*self)
        }
    }
    impl<T: ?Sized, U: ?Sized> AsRef<U> for &mut T where T: AsRef<U> {
        fn as_ref(&self) -> &U {
            <T as AsRef<U>>::as_ref(*self)
        }
    }
    impl<T: ?Sized, U: ?Sized> AsMut<U> for &mut T where T: AsMut<U> {
        fn as_mut(&mut self) -> &mut U {
            <T as AsMut<U>>::as_mut(*self)
        }
    }
}

