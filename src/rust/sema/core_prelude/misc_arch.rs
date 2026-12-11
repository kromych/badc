pub mod hash {
    pub trait Hasher {
        fn finish(&self) -> u64;
        fn write(&mut self, bytes: &[u8]);
        fn write_u8(&mut self, i: u8) { self.write(&[i]); }
        fn write_u16(&mut self, i: u16) { self.write(&i.to_ne_bytes()); }
        fn write_u32(&mut self, i: u32) { self.write(&i.to_ne_bytes()); }
        fn write_u64(&mut self, i: u64) { self.write(&i.to_ne_bytes()); }
        fn write_u128(&mut self, i: u128) {
            self.write_u64(i as u64);
            self.write_u64((i >> 64) as u64);
        }
        fn write_usize(&mut self, i: usize) { self.write_u64(i as u64); }
        fn write_i8(&mut self, i: i8) { self.write_u8(i as u8); }
        fn write_i16(&mut self, i: i16) { self.write_u16(i as u16); }
        fn write_i32(&mut self, i: i32) { self.write_u32(i as u32); }
        fn write_i64(&mut self, i: i64) { self.write_u64(i as u64); }
        fn write_i128(&mut self, i: i128) { self.write_u128(i as u128); }
        fn write_isize(&mut self, i: isize) { self.write_usize(i as usize); }
        fn write_str(&mut self, s: &str) {
            self.write(s.as_bytes());
            self.write_u8(0xff);
        }
    }

    pub trait Hash {
        fn hash<H: Hasher>(&self, state: &mut H);
    }

    pub trait BuildHasher {
        type Hasher: Hasher;
        fn build_hasher(&self) -> Self::Hasher;
        fn hash_one<T: Hash>(&self, x: T) -> u64 {
            let mut hasher = self.build_hasher();
            x.hash(&mut hasher);
            hasher.finish()
        }
    }

    #[derive(Copy, Clone, Debug)]
    pub struct SipHasher {
        state: u64,
    }

    impl SipHasher {
        pub fn new() -> SipHasher {
            SipHasher { state: 0xcbf29ce484222325u64 }
        }
        pub fn new_with_keys(k0: u64, k1: u64) -> SipHasher {
            SipHasher { state: 0xcbf29ce484222325u64 ^ k0 ^ k1.rotate_left(17) }
        }
    }

    impl crate::default::Default for SipHasher {
        fn default() -> SipHasher { SipHasher::new() }
    }

    impl Hasher for SipHasher {
        fn finish(&self) -> u64 {
            let mut x = self.state;
            x ^= x >> 33;
            x = x.wrapping_mul(0xff51afd7ed558ccd);
            x ^= x >> 33;
            x = x.wrapping_mul(0xc4ceb9fe1a85ec53);
            x ^= x >> 33;
            x
        }
        fn write(&mut self, bytes: &[u8]) {
            let mut i: usize = 0;
            while i < bytes.len() {
                self.state ^= bytes[i] as u64;
                self.state = self.state.wrapping_mul(0x100000001b3);
                i += 1;
            }
        }
    }

    pub type DefaultHasher = SipHasher;

    #[derive(Copy, Clone, Debug)]
    pub struct RandomState;

    impl RandomState {
        pub fn new() -> RandomState { RandomState }
    }

    impl crate::default::Default for RandomState {
        fn default() -> RandomState { RandomState }
    }

    impl BuildHasher for RandomState {
        type Hasher = DefaultHasher;
        fn build_hasher(&self) -> DefaultHasher { DefaultHasher::new() }
    }

    pub struct BuildHasherDefault<H> {
        _marker: crate::marker::PhantomData<fn() -> H>,
    }

    impl<H> BuildHasherDefault<H> {
        pub const fn new() -> BuildHasherDefault<H> {
            BuildHasherDefault { _marker: crate::marker::PhantomData }
        }
    }

    impl<H> crate::default::Default for BuildHasherDefault<H> {
        fn default() -> BuildHasherDefault<H> {
            BuildHasherDefault::new()
        }
    }

    impl<H> crate::clone::Clone for BuildHasherDefault<H> {
        fn clone(&self) -> BuildHasherDefault<H> {
            BuildHasherDefault::new()
        }
    }

    impl<H> crate::marker::Copy for BuildHasherDefault<H> {}

    impl<H> crate::cmp::PartialEq for BuildHasherDefault<H> {
        fn eq(&self, _other: &BuildHasherDefault<H>) -> bool { true }
    }

    impl<H> crate::cmp::Eq for BuildHasherDefault<H> {}

    impl<H> crate::fmt::Debug for BuildHasherDefault<H> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            f.write_str("BuildHasherDefault")
        }
    }

    impl<H: crate::default::Default + Hasher> BuildHasher for BuildHasherDefault<H> {
        type Hasher = H;
        fn build_hasher(&self) -> H {
            H::default()
        }
    }

    impl Hash for () { fn hash<H: Hasher>(&self, _state: &mut H) {} }
    impl Hash for bool { fn hash<H: Hasher>(&self, state: &mut H) { state.write_u8(*self as u8); } }
    impl Hash for char { fn hash<H: Hasher>(&self, state: &mut H) { state.write_u32(*self as u32); } }
    impl Hash for i8 { fn hash<H: Hasher>(&self, state: &mut H) { state.write_i8(*self); } }
    impl Hash for i16 { fn hash<H: Hasher>(&self, state: &mut H) { state.write_i16(*self); } }
    impl Hash for i32 { fn hash<H: Hasher>(&self, state: &mut H) { state.write_i32(*self); } }
    impl Hash for i64 { fn hash<H: Hasher>(&self, state: &mut H) { state.write_i64(*self); } }
    impl Hash for i128 { fn hash<H: Hasher>(&self, state: &mut H) { state.write_i128(*self); } }
    impl Hash for isize { fn hash<H: Hasher>(&self, state: &mut H) { state.write_isize(*self); } }
    impl Hash for u8 { fn hash<H: Hasher>(&self, state: &mut H) { state.write_u8(*self); } }
    impl Hash for u16 { fn hash<H: Hasher>(&self, state: &mut H) { state.write_u16(*self); } }
    impl Hash for u32 { fn hash<H: Hasher>(&self, state: &mut H) { state.write_u32(*self); } }
    impl Hash for u64 { fn hash<H: Hasher>(&self, state: &mut H) { state.write_u64(*self); } }
    impl Hash for u128 { fn hash<H: Hasher>(&self, state: &mut H) { state.write_u128(*self); } }
    impl Hash for usize { fn hash<H: Hasher>(&self, state: &mut H) { state.write_usize(*self); } }
    impl Hash for str {
        fn hash<H: Hasher>(&self, state: &mut H) {
            state.write(self.as_bytes());
            state.write_u8(0xff);
        }
    }
    impl<T: Hash> Hash for [T] {
        fn hash<H: Hasher>(&self, state: &mut H) {
            state.write_usize(self.len());
            let mut i: usize = 0;
            while i < self.len() {
                Hash::hash(&self[i], state);
                i += 1;
            }
        }
    }
    impl Hash for &str { fn hash<H: Hasher>(&self, state: &mut H) { state.write_str(*self); } }
    impl Hash for crate::string::String { fn hash<H: Hasher>(&self, state: &mut H) { state.write_str(self.as_str()); } }
    impl<T: Hash> Hash for &T { fn hash<H: Hasher>(&self, state: &mut H) { Hash::hash(*self, state); } }
    impl<T: Hash> Hash for &mut T { fn hash<H: Hasher>(&self, state: &mut H) { Hash::hash(&**self, state); } }
    impl<T: Hash> Hash for crate::boxed::Box<T> { fn hash<H: Hasher>(&self, state: &mut H) { Hash::hash(&**self, state); } }
    impl<T: Hash> Hash for crate::option::Option<T> {
        fn hash<H: Hasher>(&self, state: &mut H) {
            match self {
                crate::option::Option::None => state.write_u8(0),
                crate::option::Option::Some(v) => { state.write_u8(1); Hash::hash(v, state); }
            }
        }
    }
    impl<T: Hash> Hash for crate::vec::Vec<T> {
        fn hash<H: Hasher>(&self, state: &mut H) {
            let s = self.as_slice();
            state.write_usize(s.len());
            let mut i: usize = 0;
            while i < s.len() {
                Hash::hash(&s[i], state);
                i += 1;
            }
        }
    }
    impl<T: Hash> Hash for &[T] {
        fn hash<H: Hasher>(&self, state: &mut H) {
            state.write_usize(self.len());
            let mut i: usize = 0;
            while i < self.len() {
                Hash::hash(&(*self)[i], state);
                i += 1;
            }
        }
    }
    impl<A: Hash, B: Hash> Hash for (A, B) {
        fn hash<H: Hasher>(&self, state: &mut H) {
            Hash::hash(&self.0, state);
            Hash::hash(&self.1, state);
        }
    }
}

pub mod task {
    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub enum Poll<T> {
        Ready(T),
        Pending,
    }

    impl<T> Poll<T> {
        pub fn is_ready(&self) -> bool {
            match self { Poll::Ready(_) => true, Poll::Pending => false }
        }
        pub fn is_pending(&self) -> bool { !self.is_ready() }
        pub fn map<U, F: FnOnce(T) -> U>(self, f: F) -> Poll<U> {
            match self {
                Poll::Ready(t) => Poll::Ready(f(t)),
                Poll::Pending => Poll::Pending,
            }
        }
    }

    #[derive(Copy, Clone)]
    pub struct RawWakerVTable {
        pub clone: fn(*const ()) -> RawWaker,
        pub wake: fn(*const ()),
        pub wake_by_ref: fn(*const ()),
        pub drop: fn(*const ()),
    }

    impl RawWakerVTable {
        pub const fn new(
            clone: fn(*const ()) -> RawWaker,
            wake: fn(*const ()),
            wake_by_ref: fn(*const ()),
            drop: fn(*const ()),
        ) -> RawWakerVTable {
            RawWakerVTable { clone, wake, wake_by_ref, drop }
        }
    }

    #[derive(Copy, Clone)]
    pub struct RawWaker {
        pub data: *const (),
        pub vtable: *const RawWakerVTable,
    }

    impl RawWaker {
        pub const fn new(data: *const (), vtable: &'static RawWakerVTable) -> RawWaker {
            RawWaker { data, vtable: vtable as *const RawWakerVTable }
        }
    }

    pub struct Waker {
        pub raw: RawWaker,
    }

    impl Waker {
        pub unsafe fn from_raw(waker: RawWaker) -> Waker { Waker { raw: waker } }
        pub fn wake(self) { unsafe { ((*self.raw.vtable).wake)(self.raw.data); } }
        pub fn wake_by_ref(&self) { unsafe { ((*self.raw.vtable).wake_by_ref)(self.raw.data); } }
    }

    impl crate::clone::Clone for Waker {
        fn clone(&self) -> Waker {
            unsafe { Waker { raw: ((*self.raw.vtable).clone)(self.raw.data) } }
        }
    }

    pub struct Context<'a> {
        pub waker: &'a Waker,
    }

    impl<'a> Context<'a> {
        pub fn from_waker(waker: &'a Waker) -> Context<'a> { Context { waker } }
        pub fn waker(&self) -> &'a Waker { self.waker }
    }
}

pub mod future {
    use crate::pin::Pin;
    use crate::task::{Context, Poll};

    pub trait Future {
        type Output;
        fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output>;
    }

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

    impl<T> Future for Ready<T> {
        type Output = T;
        fn poll(mut self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<T> {
            match self.as_mut().get_mut().0.take() {
                crate::option::Option::Some(v) => Poll::Ready(v),
                crate::option::Option::None => panic!("Ready polled after completion"),
            }
        }
    }

    pub struct LazyFuture<F, T> {
        pub func: crate::option::Option<F>,
        pub __m: crate::marker::PhantomData<T>,
    }

    pub fn __lazy<T, F: FnOnce() -> T>(f: F) -> LazyFuture<F, T> {
        LazyFuture {
            func: crate::option::Option::Some(f),
            __m: crate::marker::PhantomData,
        }
    }

    impl<T, F: FnOnce() -> T> Future for LazyFuture<F, T> {
        type Output = T;
        fn poll(mut self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<T> {
            match self.as_mut().get_mut().func.take() {
                crate::option::Option::Some(f) => Poll::Ready(f()),
                crate::option::Option::None => panic!("async fn polled after completion"),
            }
        }
    }

    fn __noop_clone(p: *const ()) -> crate::task::RawWaker {
        crate::task::RawWaker::new(p, &__NOOP_VTABLE)
    }
    fn __noop_wake(_p: *const ()) {}

    static __NOOP_VTABLE: crate::task::RawWakerVTable = crate::task::RawWakerVTable {
        clone: __noop_clone,
        wake: __noop_wake,
        wake_by_ref: __noop_wake,
        drop: __noop_wake,
    };

    pub fn __await<F: IntoFuture>(fut: F) -> F::Output {
        let mut f = fut.into_future();
        let waker = unsafe {
            crate::task::Waker::from_raw(crate::task::RawWaker::new(
                0 as *const (),
                &__NOOP_VTABLE,
            ))
        };
        let mut cx = crate::task::Context::from_waker(&waker);
        loop {
            let pin = unsafe { Pin::new_unchecked(&mut f) };
            match Future::poll(pin, &mut cx) {
                Poll::Ready(v) => return v,
                Poll::Pending => {}
            }
        }
    }
}

impl<T: crate::fmt::Debug> crate::fmt::Debug for crate::option::Option<T> {
    fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
        match self {
            crate::option::Option::Some(v) => {
                let _ = crate::fmt::Write::write_str(f, "Some(");
                let _ = crate::fmt::Debug::fmt(v, f);
                crate::fmt::Write::write_str(f, ")")
            }
            crate::option::Option::None => crate::fmt::Write::write_str(f, "None"),
        }
    }
}

impl<T: crate::fmt::Debug, E: crate::fmt::Debug> crate::fmt::Debug for crate::result::Result<T, E> {
    fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
        match self {
            crate::result::Result::Ok(v) => {
                let _ = crate::fmt::Write::write_str(f, "Ok(");
                let _ = crate::fmt::Debug::fmt(v, f);
                crate::fmt::Write::write_str(f, ")")
            }
            crate::result::Result::Err(e) => {
                let _ = crate::fmt::Write::write_str(f, "Err(");
                let _ = crate::fmt::Debug::fmt(e, f);
                crate::fmt::Write::write_str(f, ")")
            }
        }
    }
}

pub mod time {
    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
    pub struct Duration {
        pub secs: u64,
        pub nanos: u32,
    }

    impl Duration {
        pub const ZERO: Duration = Duration { secs: 0, nanos: 0 };
        pub const MAX: Duration = Duration { secs: u64::MAX, nanos: 999_999_999 };

        pub const fn new(secs: u64, nanos: u32) -> Duration {
            let extra = (nanos / 1_000_000_000) as u64;
            Duration {
                secs: secs + extra,
                nanos: nanos % 1_000_000_000,
            }
        }
        pub const fn from_secs(secs: u64) -> Duration {
            Duration { secs, nanos: 0 }
        }
        pub const fn from_millis(millis: u64) -> Duration {
            Duration {
                secs: millis / 1_000,
                nanos: ((millis % 1_000) * 1_000_000) as u32,
            }
        }
        pub const fn from_micros(micros: u64) -> Duration {
            Duration {
                secs: micros / 1_000_000,
                nanos: ((micros % 1_000_000) * 1_000) as u32,
            }
        }
        pub const fn from_nanos(nanos: u64) -> Duration {
            Duration {
                secs: nanos / 1_000_000_000,
                nanos: (nanos % 1_000_000_000) as u32,
            }
        }
        pub const fn as_secs(&self) -> u64 {
            self.secs
        }
        pub const fn subsec_nanos(&self) -> u32 {
            self.nanos
        }
        pub const fn as_millis(&self) -> u128 {
            (self.secs as u128) * 1_000 + ((self.nanos / 1_000_000) as u128)
        }
        pub const fn as_nanos(&self) -> u128 {
            (self.secs as u128) * 1_000_000_000 + (self.nanos as u128)
        }
        pub const fn is_zero(&self) -> bool {
            self.secs == 0 && self.nanos == 0
        }
    }
}

macro_rules! impl_int_try_from_uu {
    ($src:ty => $($dst:ty),*) => {
        $(
            impl crate::convert::TryFrom<$src> for $dst {
                type Error = crate::num::TryFromIntError;
                fn try_from(v: $src) -> crate::result::Result<$dst, crate::num::TryFromIntError> {
                    if (v as u128) <= (<$dst>::MAX as u128) {
                        crate::result::Result::Ok(v as $dst)
                    } else {
                        crate::result::Result::Err(crate::num::TryFromIntError)
                    }
                }
            }
        )*
    };
}
macro_rules! impl_int_try_from_su {
    ($src:ty => $($dst:ty),*) => {
        $(
            impl crate::convert::TryFrom<$src> for $dst {
                type Error = crate::num::TryFromIntError;
                fn try_from(v: $src) -> crate::result::Result<$dst, crate::num::TryFromIntError> {
                    if v >= 0 && (v as u128) <= (<$dst>::MAX as u128) {
                        crate::result::Result::Ok(v as $dst)
                    } else {
                        crate::result::Result::Err(crate::num::TryFromIntError)
                    }
                }
            }
        )*
    };
}
macro_rules! impl_int_try_from_us {
    ($src:ty => $($dst:ty),*) => {
        $(
            impl crate::convert::TryFrom<$src> for $dst {
                type Error = crate::num::TryFromIntError;
                fn try_from(v: $src) -> crate::result::Result<$dst, crate::num::TryFromIntError> {
                    if (v as u128) <= (<$dst>::MAX as u128) {
                        crate::result::Result::Ok(v as $dst)
                    } else {
                        crate::result::Result::Err(crate::num::TryFromIntError)
                    }
                }
            }
        )*
    };
}
macro_rules! impl_int_try_from_ss {
    ($src:ty => $($dst:ty),*) => {
        $(
            impl crate::convert::TryFrom<$src> for $dst {
                type Error = crate::num::TryFromIntError;
                fn try_from(v: $src) -> crate::result::Result<$dst, crate::num::TryFromIntError> {
                    if (v as i128) >= (<$dst>::MIN as i128) && (v as i128) <= (<$dst>::MAX as i128) {
                        crate::result::Result::Ok(v as $dst)
                    } else {
                        crate::result::Result::Err(crate::num::TryFromIntError)
                    }
                }
            }
        )*
    };
}

impl_int_try_from_uu!(u8 => u8, u16, u32, u64, usize, u128);
impl_int_try_from_uu!(u16 => u8, u16, u32, u64, usize, u128);
impl_int_try_from_uu!(u32 => u8, u16, u32, u64, usize, u128);
impl_int_try_from_uu!(u64 => u8, u16, u32, u64, usize, u128);
impl_int_try_from_uu!(usize => u8, u16, u32, u64, usize, u128);
impl_int_try_from_uu!(u128 => u8, u16, u32, u64, usize, u128);
impl_int_try_from_su!(i8 => u8, u16, u32, u64, usize, u128);
impl_int_try_from_su!(i16 => u8, u16, u32, u64, usize, u128);
impl_int_try_from_su!(i32 => u8, u16, u32, u64, usize, u128);
impl_int_try_from_su!(i64 => u8, u16, u32, u64, usize, u128);
impl_int_try_from_su!(isize => u8, u16, u32, u64, usize, u128);
impl_int_try_from_su!(i128 => u8, u16, u32, u64, usize, u128);
impl_int_try_from_us!(u8 => i8, i16, i32, i64, isize, i128);
impl_int_try_from_us!(u16 => i8, i16, i32, i64, isize, i128);
impl_int_try_from_us!(u32 => i8, i16, i32, i64, isize, i128);
impl_int_try_from_us!(u64 => i8, i16, i32, i64, isize, i128);
impl_int_try_from_us!(usize => i8, i16, i32, i64, isize, i128);
impl_int_try_from_us!(u128 => i8, i16, i32, i64, isize, i128);
impl_int_try_from_ss!(i8 => i8, i16, i32, i64, isize, i128);
impl_int_try_from_ss!(i16 => i8, i16, i32, i64, isize, i128);
impl_int_try_from_ss!(i32 => i8, i16, i32, i64, isize, i128);
impl_int_try_from_ss!(i64 => i8, i16, i32, i64, isize, i128);
impl_int_try_from_ss!(isize => i8, i16, i32, i64, isize, i128);
impl_int_try_from_ss!(i128 => i8, i16, i32, i64, isize, i128);

impl crate::convert::TryFrom<char> for u8 {
    type Error = crate::num::TryFromIntError;
    fn try_from(c: char) -> crate::result::Result<u8, crate::num::TryFromIntError> {
        let v = c as u32;
        if v <= 255 {
            crate::result::Result::Ok(v as u8)
        } else {
            crate::result::Result::Err(crate::num::TryFromIntError)
        }
    }
}
impl crate::convert::TryFrom<u32> for char {
    type Error = crate::num::TryFromIntError;
    fn try_from(v: u32) -> crate::result::Result<char, crate::num::TryFromIntError> {
        match crate::char::from_u32(v) {
            crate::option::Option::Some(c) => crate::result::Result::Ok(c),
            crate::option::Option::None => crate::result::Result::Err(crate::num::TryFromIntError),
        }
    }
}
impl crate::convert::TryFrom<u8> for char {
    type Error = crate::convert::Infallible;
    fn try_from(b: u8) -> crate::result::Result<char, crate::convert::Infallible> {
        crate::result::Result::Ok(b as char)
    }
}
impl crate::convert::TryFrom<char> for u32 {
    type Error = crate::convert::Infallible;
    fn try_from(c: char) -> crate::result::Result<u32, crate::convert::Infallible> {
        crate::result::Result::Ok(c as u32)
    }
}
impl crate::convert::From<u8> for char {
    fn from(b: u8) -> char { b as char }
}
impl crate::convert::From<char> for u32 {
    fn from(c: char) -> u32 { c as u32 }
}

pub mod primitive {
    pub type bool = bool;
    pub type char = char;
    pub type f32 = f32;
    pub type f64 = f64;
    pub type i8 = i8;
    pub type i16 = i16;
    pub type i32 = i32;
    pub type i64 = i64;
    pub type i128 = i128;
    pub type isize = isize;
    pub type u8 = u8;
    pub type u16 = u16;
    pub type u32 = u32;
    pub type u64 = u64;
    pub type u128 = u128;
    pub type usize = usize;
    pub type str = str;
}

pub mod error {
    pub trait Error: crate::fmt::Debug + crate::fmt::Display {
        fn source(&self) -> crate::option::Option<&dyn Error> {
            crate::option::Option::None
        }
    }
    impl Error for crate::string::String {}
    impl Error for &str {}
}

pub mod array {
    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub struct TryFromSliceError;
    impl crate::fmt::Display for TryFromSliceError {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Write::write_str(f, "could not convert slice to array")
        }
    }

    pub fn map<T, U, const N: usize, F: FnMut(T) -> U>(arr: [T; N], mut f: F) -> [U; N] {
        let mut md = crate::mem::ManuallyDrop::new(arr);
        let src = (&mut md as *mut crate::mem::ManuallyDrop<[T; N]>) as *const T;
        let mut out = crate::mem::MaybeUninit::<[U; N]>::uninit();
        let dst = out.as_mut_ptr() as *mut U;
        let mut i: usize = 0;
        while i < N {
            unsafe {
                let v = crate::ptr::read(src.add(i));
                dst.add(i).write(f(v));
            }
            i += 1;
        }
        unsafe { out.assume_init() }
    }

    pub fn from_fn<T, const N: usize, F: FnMut(usize) -> T>(mut cb: F) -> [T; N] {
        let mut arr: [crate::mem::MaybeUninit<T>; N] = unsafe {
            crate::mem::MaybeUninit::<[crate::mem::MaybeUninit<T>; N]>::uninit().assume_init()
        };
        let mut i: usize = 0;
        while i < N {
            arr[i] = crate::mem::MaybeUninit::new(cb(i));
            i += 1;
        }
        unsafe {
            let p = (&arr as *const [crate::mem::MaybeUninit<T>; N]) as *const [T; N];
            let res = crate::ptr::read(p);
            crate::mem::forget(arr);
            res
        }
    }

    pub struct IntoIter<T, const N: usize> {
        pub __data: [crate::mem::MaybeUninit<T>; N],
        pub __idx: usize,
        pub __end: usize,
    }

    impl<T, const N: usize> crate::iter::Iterator for IntoIter<T, N> {
        type Item = T;
        fn next(&mut self) -> crate::option::Option<T> {
            if self.__idx < self.__end {
                let i = self.__idx;
                self.__idx += 1;
                unsafe {
                    let p = (&self.__data as *const [crate::mem::MaybeUninit<T>; N] as *const T).add(i);
                    crate::option::Option::Some(crate::ptr::read(p))
                }
            } else {
                crate::option::Option::None
            }
        }
        fn size_hint(&self) -> (usize, crate::option::Option<usize>) {
            let rem = self.__end - self.__idx;
            (rem, crate::option::Option::Some(rem))
        }
    }

    impl<T, const N: usize> crate::iter::DoubleEndedIterator for IntoIter<T, N> {
        fn next_back(&mut self) -> crate::option::Option<T> {
            if self.__idx < self.__end {
                self.__end -= 1;
                let i = self.__end;
                unsafe {
                    let p = (&self.__data as *const [crate::mem::MaybeUninit<T>; N] as *const T).add(i);
                    crate::option::Option::Some(crate::ptr::read(p))
                }
            } else {
                crate::option::Option::None
            }
        }
    }

    impl<T, const N: usize> crate::iter::ExactSizeIterator for IntoIter<T, N> {
        fn len(&self) -> usize {
            self.__end - self.__idx
        }
    }

    impl<T, const N: usize> crate::ops::Drop for IntoIter<T, N> {
        fn drop(&mut self) {
            while self.__idx < self.__end {
                let i = self.__idx;
                self.__idx += 1;
                unsafe {
                    let p = (&mut self.__data as *mut [crate::mem::MaybeUninit<T>; N] as *mut T).add(i);
                    crate::ptr::drop_in_place(p);
                }
            }
        }
    }

    impl<T, const N: usize> crate::iter::IntoIterator for [T; N] {
        type Item = T;
        type IntoIter = IntoIter<T, N>;
        fn into_iter(self) -> IntoIter<T, N> {
            let mut data: [crate::mem::MaybeUninit<T>; N] = unsafe {
                crate::mem::MaybeUninit::<[crate::mem::MaybeUninit<T>; N]>::uninit().assume_init()
            };
            let mut i: usize = 0;
            while i < N {
                unsafe {
                    let src = (&self as *const [T; N] as *const T).add(i);
                    data[i] = crate::mem::MaybeUninit::new(crate::ptr::read(src));
                }
                i += 1;
            }
            crate::mem::forget(self);
            IntoIter {
                __data: data,
                __idx: 0,
                __end: N,
            }
        }
    }
}

pub mod arch {
    pub mod aarch64 {
        #[repr(C)]
        #[derive(Copy, Clone, Debug)]
        pub struct uint8x16_t(pub [u8; 16]);
        #[repr(C)]
        #[derive(Copy, Clone, Debug)]
        pub struct uint8x8_t(pub [u8; 8]);
        #[repr(C)]
        #[derive(Copy, Clone, Debug)]
        pub struct uint16x8_t(pub [u16; 8]);
        #[repr(C)]
        #[derive(Copy, Clone, Debug)]
        pub struct uint64x1_t(pub [u64; 1]);
        #[repr(C)]
        #[derive(Copy, Clone, Debug)]
        pub struct uint64x2_t(pub [u64; 2]);

        pub unsafe fn vdupq_n_u8(val: u8) -> uint8x16_t {
            uint8x16_t([val; 16])
        }
        pub unsafe fn vld1q_u8(ptr: *const u8) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = *ptr.add(i);
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vceqq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = if a.0[i] == b.0[i] { 0xFF } else { 0 };
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vandq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = a.0[i] & b.0[i];
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vorrq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = a.0[i] | b.0[i];
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vrev16q_u8(a: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = a.0[i + 1];
                out[i + 1] = a.0[i];
                i += 2;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vpmaxq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 8 {
                let x = a.0[i * 2];
                let y = a.0[i * 2 + 1];
                out[i] = if x >= y { x } else { y };
                let u = b.0[i * 2];
                let v = b.0[i * 2 + 1];
                out[8 + i] = if u >= v { u } else { v };
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vreinterpretq_u16_u8(a: uint8x16_t) -> uint16x8_t {
            let mut out = [0u16; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = (a.0[i * 2] as u16) | ((a.0[i * 2 + 1] as u16) << 8);
                i += 1;
            }
            uint16x8_t(out)
        }
        pub unsafe fn vshrn_n_u16(a: uint16x8_t, n: i32) -> uint8x8_t {
            let mut out = [0u8; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = (a.0[i] >> (n as u32)) as u8;
                i += 1;
            }
            uint8x8_t(out)
        }
        pub unsafe fn vreinterpret_u64_u8(a: uint8x8_t) -> uint64x1_t {
            let mut v: u64 = 0;
            let mut i: usize = 0;
            while i < 8 {
                v |= (a.0[i] as u64) << (i * 8);
                i += 1;
            }
            uint64x1_t([v])
        }
        pub unsafe fn vreinterpretq_u64_u8(a: uint8x16_t) -> uint64x2_t {
            let mut lo: u64 = 0;
            let mut hi: u64 = 0;
            let mut i: usize = 0;
            while i < 8 {
                lo |= (a.0[i] as u64) << (i * 8);
                hi |= (a.0[8 + i] as u64) << (i * 8);
                i += 1;
            }
            uint64x2_t([lo, hi])
        }
        pub unsafe fn vget_lane_u64(a: uint64x1_t, _lane: i32) -> u64 {
            a.0[0]
        }
        pub unsafe fn vgetq_lane_u64(a: uint64x2_t, lane: i32) -> u64 {
            a.0[lane as usize]
        }
    }
}

impl str {
    pub fn to_string(&self) -> crate::string::String {
        crate::string::String::from(self)
    }
    pub fn trim(&self) -> &str {
        crate::str::trim(self)
    }
    pub fn len(&self) -> usize {
        self.as_bytes().len()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn is_char_boundary(&self, index: usize) -> bool {
        crate::str::is_char_boundary(self, index)
    }
    pub fn starts_with(&self, pat: &str) -> bool {
        crate::str::starts_with(self, pat)
    }
    pub fn ends_with(&self, pat: &str) -> bool {
        crate::str::ends_with(self, pat)
    }
    pub fn contains(&self, pat: &str) -> bool {
        crate::str::contains(self, pat)
    }
}

macro_rules! impl_uint_ext {
    ($t:ty, $bits:expr, $bytes:expr) => {
        impl $t {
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
            pub const fn overflowing_add(self, rhs: $t) -> ($t, bool) {
                let r = self.wrapping_add(rhs);
                (r, r < self)
            }
            pub const fn overflowing_sub(self, rhs: $t) -> ($t, bool) {
                let r = self.wrapping_sub(rhs);
                (r, self < rhs)
            }
            pub const fn overflowing_mul(self, rhs: $t) -> ($t, bool) {
                let r = self.wrapping_mul(rhs);
                let ov = self != 0 && rhs != 0 && (self > (<$t>::MAX / rhs));
                (r, ov)
            }
            pub const fn overflowing_neg(self) -> ($t, bool) {
                (self.wrapping_neg(), self != 0)
            }
            pub const fn div_ceil(self, rhs: $t) -> $t {
                let q = self / rhs;
                let r = self % rhs;
                if r > 0 { q + 1 } else { q }
            }
            pub const fn div_euclid(self, rhs: $t) -> $t {
                self / rhs
            }
            pub const fn rem_euclid(self, rhs: $t) -> $t {
                self % rhs
            }
            pub const fn is_power_of_two(self) -> bool {
                self != 0 && (self & (self - 1)) == 0
            }
            pub const fn next_power_of_two(self) -> $t {
                if self <= 1 {
                    1
                } else {
                    let shift = ($bits as u32) - (self - 1).leading_zeros();
                    (1 as $t) << shift
                }
            }
            pub const fn to_le(self) -> $t { self }
            pub const fn from_le(x: $t) -> $t { x }
            pub const fn to_be(self) -> $t { self.swap_bytes() }
            pub const fn from_be(x: $t) -> $t { x.swap_bytes() }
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
            pub const fn from_ne_bytes(bytes: [u8; $bytes]) -> $t {
                Self::from_le_bytes(bytes)
            }
            pub const fn ilog2(self) -> u32 {
                (($bits as u32) - 1) - self.leading_zeros()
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
        }
    };
}

impl_uint_ext!(u8, 8, 1);
impl_uint_ext!(u16, 16, 2);
impl_uint_ext!(u32, 32, 4);
impl_uint_ext!(u64, 64, 8);
impl_uint_ext!(usize, 64, 8);
impl_uint_ext!(u128, 128, 16);

macro_rules! impl_sint_ext {
    ($t:ty, $u:ty, $bits:expr, $bytes:expr) => {
        impl $t {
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
            pub const fn overflowing_neg(self) -> ($t, bool) {
                (self.wrapping_neg(), self == <$t>::MIN)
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
            pub const fn to_le(self) -> $t { self }
            pub const fn from_le(x: $t) -> $t { x }
            pub const fn to_be(self) -> $t { self.swap_bytes() }
            pub const fn from_be(x: $t) -> $t { x.swap_bytes() }
            pub const fn from_le_bytes(bytes: [u8; $bytes]) -> $t {
                <$u>::from_le_bytes(bytes) as $t
            }
            pub const fn from_be_bytes(bytes: [u8; $bytes]) -> $t {
                <$u>::from_be_bytes(bytes) as $t
            }
            pub const fn from_ne_bytes(bytes: [u8; $bytes]) -> $t {
                <$u>::from_le_bytes(bytes) as $t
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
            pub const fn unsigned_abs(self) -> $u {
                self.wrapping_abs() as $u
            }
            pub const fn wrapping_abs(self) -> $t {
                if self < 0 { self.wrapping_neg() } else { self }
            }
            pub const fn div_euclid(self, rhs: $t) -> $t {
                let q = self / rhs;
                if self % rhs < 0 {
                    if rhs > 0 { q - 1 } else { q + 1 }
                } else {
                    q
                }
            }
            pub const fn rem_euclid(self, rhs: $t) -> $t {
                let r = self % rhs;
                if r < 0 {
                    if rhs < 0 { r - rhs } else { r + rhs }
                } else {
                    r
                }
            }
            pub const fn is_positive(self) -> bool { self > 0 }
            pub const fn is_negative(self) -> bool { self < 0 }
            pub const fn signum(self) -> $t {
                if self > 0 { 1 } else if self < 0 { -1 } else { 0 }
            }
        }
    };
}

impl_sint_ext!(i8, u8, 8, 1);
impl_sint_ext!(i16, u16, 16, 2);
impl_sint_ext!(i32, u32, 32, 4);
impl_sint_ext!(i64, u64, 64, 8);
impl_sint_ext!(isize, usize, 64, 8);
impl_sint_ext!(i128, u128, 128, 16);

pub mod prelude {
    pub use crate::borrow::ToOwned;
    pub use crate::boxed::Box;
    pub use crate::clone::Clone;
    pub use crate::cmp::{Eq, Ord, PartialEq, PartialOrd};
    pub use crate::convert::{AsMut, AsRef, From, Into, TryFrom, TryInto};
    pub use crate::default::Default;
    pub use crate::future::{Future, IntoFuture};
    pub use crate::iter::{DoubleEndedIterator, ExactSizeIterator, Extend, FromIterator, IntoIterator, Iterator};
    pub use crate::marker::{Copy, Send, Sized, Sync, Unpin};
    pub use crate::mem::drop;
    pub use crate::ops::Drop;
    pub use crate::option::Option;
    pub use crate::option::Option::*;
    pub use crate::result::Result;
    pub use crate::result::Result::*;
    pub use crate::string::{String, ToString};
    pub use crate::vec::Vec;

    pub mod v1 {
        pub use super::*;
    }
    pub mod rust_2015 {
        pub use super::*;
    }
    pub mod rust_2018 {
        pub use super::*;
    }
    pub mod rust_2021 {
        pub use super::*;
    }
}
