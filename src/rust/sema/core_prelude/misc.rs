#[cfg(badc_next)]
pub mod arch {
    #[cfg(target_arch = "aarch64")]
    pub mod aarch64;
    #[cfg(target_arch = "x86_64")]
    pub mod x86_64;
}
#[cfg(not(badc_next))]
pub mod hash {
    pub trait Hasher {
        fn finish(&self) -> u64;
        fn write(&mut self, bytes: &[u8]);
        #[inline]
        fn write_u8(&mut self, i: u8) { self.write(&[i]); }
        #[inline]
        fn write_u16(&mut self, i: u16) { self.write(&i.to_ne_bytes()); }
        #[inline]
        fn write_u32(&mut self, i: u32) { self.write(&i.to_ne_bytes()); }
        #[inline]
        fn write_u64(&mut self, i: u64) { self.write(&i.to_ne_bytes()); }
        #[inline]
        fn write_u128(&mut self, i: u128) {
            self.write_u64(i as u64);
            self.write_u64((i >> 64) as u64);
        }
        #[inline]
        fn write_usize(&mut self, i: usize) { self.write_u64(i as u64); }
        #[inline]
        fn write_i8(&mut self, i: i8) { self.write_u8(i as u8); }
        #[inline]
        fn write_i16(&mut self, i: i16) { self.write_u16(i as u16); }
        #[inline]
        fn write_i32(&mut self, i: i32) { self.write_u32(i as u32); }
        #[inline]
        fn write_i64(&mut self, i: i64) { self.write_u64(i as u64); }
        #[inline]
        fn write_i128(&mut self, i: i128) { self.write_u128(i as u128); }
        #[inline]
        fn write_isize(&mut self, i: isize) { self.write_usize(i as usize); }
        #[inline]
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
        #[inline]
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
        #[inline]
        pub fn new() -> SipHasher {
            SipHasher { state: 0xcbf29ce484222325u64 }
        }
        #[inline]
        pub fn new_with_keys(k0: u64, k1: u64) -> SipHasher {
            SipHasher { state: 0xcbf29ce484222325u64 ^ k0 ^ k1.rotate_left(17) }
        }
    }

    impl crate::default::Default for SipHasher {
        #[inline]
        fn default() -> SipHasher { SipHasher::new() }
    }

    impl Hasher for SipHasher {
        #[inline]
        fn finish(&self) -> u64 {
            let mut x = self.state;
            x ^= x >> 33;
            x = x.wrapping_mul(0xff51afd7ed558ccd);
            x ^= x >> 33;
            x = x.wrapping_mul(0xc4ceb9fe1a85ec53);
            x ^= x >> 33;
            x
        }
        #[inline]
        fn write(&mut self, bytes: &[u8]) {
            let mut i: usize = 0;
            while i < bytes.len() {
                self.state ^= unsafe { *bytes.as_ptr().add(i) } as u64;
                self.state = self.state.wrapping_mul(0x100000001b3);
                i += 1;
            }
        }
    }

    pub type DefaultHasher = SipHasher;

    #[derive(Copy, Clone, Debug)]
    pub struct RandomState;

    impl RandomState {
        #[inline]
        pub fn new() -> RandomState { RandomState }
    }

    impl crate::default::Default for RandomState {
        #[inline]
        fn default() -> RandomState { RandomState }
    }

    impl BuildHasher for RandomState {
        type Hasher = DefaultHasher;
        #[inline]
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

    const impl<H> crate::default::Default for BuildHasherDefault<H> {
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
        #[inline]
        fn build_hasher(&self) -> H {
            H::default()
        }
    }

    impl Hash for () { #[inline] fn hash<H: Hasher>(&self, _state: &mut H) {} }
    impl Hash for bool { #[inline] fn hash<H: Hasher>(&self, state: &mut H) { state.write_u8(*self as u8); } }
    impl Hash for char { #[inline] fn hash<H: Hasher>(&self, state: &mut H) { state.write_u32(*self as u32); } }
    impl Hash for i8 { #[inline] fn hash<H: Hasher>(&self, state: &mut H) { state.write_i8(*self); } }
    impl Hash for i16 { #[inline] fn hash<H: Hasher>(&self, state: &mut H) { state.write_i16(*self); } }
    impl Hash for i32 { #[inline] fn hash<H: Hasher>(&self, state: &mut H) { state.write_i32(*self); } }
    impl Hash for i64 { #[inline] fn hash<H: Hasher>(&self, state: &mut H) { state.write_i64(*self); } }
    impl Hash for i128 { #[inline] fn hash<H: Hasher>(&self, state: &mut H) { state.write_i128(*self); } }
    impl Hash for isize { #[inline] fn hash<H: Hasher>(&self, state: &mut H) { state.write_isize(*self); } }
    impl Hash for u8 { #[inline] fn hash<H: Hasher>(&self, state: &mut H) { state.write_u8(*self); } }
    impl Hash for u16 { #[inline] fn hash<H: Hasher>(&self, state: &mut H) { state.write_u16(*self); } }
    impl Hash for u32 { #[inline] fn hash<H: Hasher>(&self, state: &mut H) { state.write_u32(*self); } }
    impl Hash for u64 { #[inline] fn hash<H: Hasher>(&self, state: &mut H) { state.write_u64(*self); } }
    impl Hash for u128 { #[inline] fn hash<H: Hasher>(&self, state: &mut H) { state.write_u128(*self); } }
    impl Hash for usize { #[inline] fn hash<H: Hasher>(&self, state: &mut H) { state.write_usize(*self); } }
    impl Hash for str {
        #[inline]
        fn hash<H: Hasher>(&self, state: &mut H) {
            state.write(self.as_bytes());
            state.write_u8(0xff);
        }
    }
    impl<T: Hash> Hash for [T] {
        #[inline]
        fn hash<H: Hasher>(&self, state: &mut H) {
            state.write_usize(self.len());
            let mut i: usize = 0;
            while i < self.len() {
                Hash::hash(unsafe { &*self.as_ptr().add(i) }, state);
                i += 1;
            }
        }
    }
    impl Hash for crate::string::String { #[inline] fn hash<H: Hasher>(&self, state: &mut H) { state.write_str(self.as_str()); } }
    impl<T: Hash + ?Sized> Hash for &T { #[inline] fn hash<H: Hasher>(&self, state: &mut H) { Hash::hash(*self, state); } }
    impl<T: Hash + ?Sized> Hash for &mut T { #[inline] fn hash<H: Hasher>(&self, state: &mut H) { Hash::hash(&**self, state); } }
    impl<T: Hash + ?Sized> Hash for crate::boxed::Box<T> { #[inline] fn hash<H: Hasher>(&self, state: &mut H) { Hash::hash(&**self, state); } }
    impl<T: Hash> Hash for crate::vec::Vec<T> {
        #[inline]
        fn hash<H: Hasher>(&self, state: &mut H) {
            Hash::hash(self.as_slice(), state);
        }
    }
    impl<T: Hash, const N: usize> Hash for [T; N] {
        #[inline]
        fn hash<H: Hasher>(&self, state: &mut H) {
            Hash::hash(&self[..], state);
        }
    }
    macro_rules! impl_hash_tuple {
        ($($t:ident : $i:tt),+) => {
            impl<$($t: Hash),+> Hash for ($($t,)+) {
                #[inline]
                fn hash<S: Hasher>(&self, state: &mut S) {
                    $(Hash::hash(&self.$i, state);)+
                }
            }
        };
    }
    impl_hash_tuple!(A: 0);
    impl_hash_tuple!(A: 0, B: 1);
    impl_hash_tuple!(A: 0, B: 1, C: 2);
    impl_hash_tuple!(A: 0, B: 1, C: 2, D: 3);
    impl_hash_tuple!(A: 0, B: 1, C: 2, D: 3, E: 4);
    impl_hash_tuple!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5);
    impl_hash_tuple!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5, G: 6);
    impl_hash_tuple!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5, G: 6, H: 7);
    impl_hash_tuple!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5, G: 6, H: 7, I: 8);
    impl_hash_tuple!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5, G: 6, H: 7, I: 8, J: 9);
    impl_hash_tuple!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5, G: 6, H: 7, I: 8, J: 9, K: 10);
    impl_hash_tuple!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5, G: 6, H: 7, I: 8, J: 9, K: 10, L: 11);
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

#[cfg(not(badc_next))]
pub mod task {
    pub use crate::ready;

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub enum Poll<T> {
        Ready(T),
        Pending,
    }

    const impl<T> crate::convert::From<T> for Poll<T> {
        fn from(t: T) -> Poll<T> {
            Poll::Ready(t)
        }
    }

    impl<T> Poll<T> {
        pub const fn is_ready(&self) -> bool {
            match self { Poll::Ready(_) => true, Poll::Pending => false }
        }
        pub const fn is_pending(&self) -> bool { !self.is_ready() }
        pub fn map<U, F: FnOnce(T) -> U>(self, f: F) -> Poll<U> {
            match self {
                Poll::Ready(t) => Poll::Ready(f(t)),
                Poll::Pending => Poll::Pending,
            }
        }
    }

    impl<T, E> Poll<crate::result::Result<T, E>> {
        pub fn map_ok<U, F: FnOnce(T) -> U>(self, f: F) -> Poll<crate::result::Result<U, E>> {
            match self {
                Poll::Ready(crate::result::Result::Ok(t)) => Poll::Ready(crate::result::Result::Ok(f(t))),
                Poll::Ready(crate::result::Result::Err(e)) => Poll::Ready(crate::result::Result::Err(e)),
                Poll::Pending => Poll::Pending,
            }
        }
        pub fn map_err<U, F: FnOnce(E) -> U>(self, f: F) -> Poll<crate::result::Result<T, U>> {
            match self {
                Poll::Ready(crate::result::Result::Ok(t)) => Poll::Ready(crate::result::Result::Ok(t)),
                Poll::Ready(crate::result::Result::Err(e)) => Poll::Ready(crate::result::Result::Err(f(e))),
                Poll::Pending => Poll::Pending,
            }
        }
    }

    impl<T, E> Poll<crate::option::Option<crate::result::Result<T, E>>> {
        pub fn map_ok<U, F: FnOnce(T) -> U>(self, f: F) -> Poll<crate::option::Option<crate::result::Result<U, E>>> {
            match self {
                Poll::Ready(crate::option::Option::Some(crate::result::Result::Ok(t))) => {
                    Poll::Ready(crate::option::Option::Some(crate::result::Result::Ok(f(t))))
                }
                Poll::Ready(crate::option::Option::Some(crate::result::Result::Err(e))) => {
                    Poll::Ready(crate::option::Option::Some(crate::result::Result::Err(e)))
                }
                Poll::Ready(crate::option::Option::None) => Poll::Ready(crate::option::Option::None),
                Poll::Pending => Poll::Pending,
            }
        }
        pub fn map_err<U, F: FnOnce(E) -> U>(self, f: F) -> Poll<crate::option::Option<crate::result::Result<T, U>>> {
            match self {
                Poll::Ready(crate::option::Option::Some(crate::result::Result::Ok(t))) => {
                    Poll::Ready(crate::option::Option::Some(crate::result::Result::Ok(t)))
                }
                Poll::Ready(crate::option::Option::Some(crate::result::Result::Err(e))) => {
                    Poll::Ready(crate::option::Option::Some(crate::result::Result::Err(f(e))))
                }
                Poll::Ready(crate::option::Option::None) => Poll::Ready(crate::option::Option::None),
                Poll::Pending => Poll::Pending,
            }
        }
    }

    #[derive(Copy, Clone, PartialEq, Eq)]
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

    #[derive(Copy, Clone, PartialEq, Eq)]
    pub struct RawWaker {
        pub data: *const (),
        pub vtable: &'static RawWakerVTable,
    }

    impl RawWaker {
        pub const fn new(data: *const (), vtable: &'static RawWakerVTable) -> RawWaker {
            RawWaker { data, vtable }
        }
    }

    #[repr(transparent)]
    pub struct Waker {
        pub raw: RawWaker,
    }

    impl Waker {
        pub const unsafe fn new(data: *const (), vtable: &'static RawWakerVTable) -> Waker {
            Waker { raw: RawWaker::new(data, vtable) }
        }
        pub const unsafe fn from_raw(waker: RawWaker) -> Waker { Waker { raw: waker } }
        pub fn wake(self) {
            let raw = self.raw;
            crate::mem::forget(self);
            unsafe { (raw.vtable.wake)(raw.data); }
        }
        pub fn wake_by_ref(&self) { unsafe { (self.raw.vtable.wake_by_ref)(self.raw.data); } }
        pub fn will_wake(&self, other: &Waker) -> bool {
            if (self.raw.data as usize) != (other.raw.data as usize) {
                return false;
            }
            let av = self.raw.vtable as *const RawWakerVTable as usize;
            let bv = other.raw.vtable as *const RawWakerVTable as usize;
            if av == bv {
                return true;
            }
            if av == 0 || bv == 0 {
                return false;
            }
            let a = self.raw.vtable;
            let b = other.raw.vtable;
            (a.clone as usize) == (b.clone as usize)
                && (a.wake as usize) == (b.wake as usize)
                && (a.wake_by_ref as usize) == (b.wake_by_ref as usize)
                && (a.drop as usize) == (b.drop as usize)
        }
        pub fn as_raw(&self) -> &RawWaker { &self.raw }
        pub fn data(&self) -> *const () { self.raw.data }
        pub fn vtable(&self) -> &'static RawWakerVTable { self.raw.vtable }
        pub const fn noop() -> &'static Waker {
            fn noop_clone(p: *const ()) -> RawWaker { RawWaker::new(p, &NOOP_VTABLE) }
            fn noop_wake(_: *const ()) {}
            static NOOP_VTABLE: RawWakerVTable = RawWakerVTable::new(noop_clone, noop_wake, noop_wake, noop_wake);
            static NOOP_WAKER: Waker = Waker { raw: RawWaker::new(0 as *const (), &NOOP_VTABLE) };
            &NOOP_WAKER
        }
    }

    impl crate::ops::Drop for Waker {
        fn drop(&mut self) {
            if (self.raw.vtable as *const RawWakerVTable as usize) != 0 {
                unsafe { (self.raw.vtable.drop)(self.raw.data); }
            }
        }
    }

    impl crate::clone::Clone for Waker {
        fn clone(&self) -> Waker {
            unsafe { Waker { raw: (self.raw.vtable.clone)(self.raw.data) } }
        }
    }

    impl crate::fmt::Debug for Waker {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            f.write_str("Waker { .. }")
        }
    }

    pub struct Context<'a> {
        pub waker: &'a Waker,
    }

    impl<'a> Context<'a> {
        pub const fn from_waker(waker: &'a Waker) -> Context<'a> { Context { waker } }
        pub const fn waker(&self) -> &'a Waker { self.waker }
    }

    pub trait Wake {
        fn wake(self: crate::sync::Arc<Self>);
        fn wake_by_ref(self: &crate::sync::Arc<Self>) {
            self.clone().wake();
        }
    }

    fn __arc_waker_clone<W: Wake>(data: *const ()) -> RawWaker {
        unsafe { crate::sync::Arc::<W>::increment_strong_count(data as *const W); }
        RawWaker::new(data, __arc_waker_vtable::<W>())
    }
    fn __arc_waker_wake<W: Wake>(data: *const ()) {
        let arc = unsafe { crate::sync::Arc::<W>::from_raw(data as *const W) };
        <W as Wake>::wake(arc);
    }
    fn __arc_waker_wake_by_ref<W: Wake>(data: *const ()) {
        let arc = crate::mem::ManuallyDrop::new(unsafe {
            crate::sync::Arc::<W>::from_raw(data as *const W)
        });
        <W as Wake>::wake_by_ref(&*arc);
    }
    fn __arc_waker_drop<W: Wake>(data: *const ()) {
        let _ = unsafe { crate::sync::Arc::<W>::from_raw(data as *const W) };
    }
    struct __ArcWakerVTable<W>(crate::marker::PhantomData<W>);
    impl<W: Wake> __ArcWakerVTable<W> {
        const VTABLE: RawWakerVTable = RawWakerVTable::new(
            __arc_waker_clone::<W>,
            __arc_waker_wake::<W>,
            __arc_waker_wake_by_ref::<W>,
            __arc_waker_drop::<W>,
        );
    }
    fn __arc_waker_vtable<W: Wake>() -> &'static RawWakerVTable {
        &__ArcWakerVTable::<W>::VTABLE
    }

    impl<W: Wake + Send + Sync + 'static> crate::convert::From<crate::sync::Arc<W>> for Waker {
        fn from(waker: crate::sync::Arc<W>) -> Waker {
            let ptr = crate::sync::Arc::into_raw(waker) as *const ();
            unsafe { Waker::from_raw(RawWaker::new(ptr, __arc_waker_vtable::<W>())) }
        }
    }
    impl<W: Wake + Send + Sync + 'static> crate::convert::From<crate::sync::Arc<W>> for RawWaker {
        fn from(waker: crate::sync::Arc<W>) -> RawWaker {
            let ptr = crate::sync::Arc::into_raw(waker) as *const ();
            RawWaker::new(ptr, __arc_waker_vtable::<W>())
        }
    }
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

    #[cfg(not(badc_next))]
    impl<F: Future + ?Sized> Future for Pin<&mut F> {
        type Output = F::Output;
        #[inline]
        fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<F::Output> {
            let inner = unsafe { self.get_unchecked_mut().as_mut() };
            <F as Future>::poll(inner, cx)
        }
    }

    #[cfg(not(badc_next))]
    impl<F: Future + ?Sized> Future for Pin<crate::boxed::Box<F>> {
        type Output = F::Output;
        #[inline]
        fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<F::Output> {
            let inner = unsafe { self.get_unchecked_mut().as_mut() };
            <F as Future>::poll(inner, cx)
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

    #[cfg(not(badc_next))]
    pub struct LazyFuture<F, T> {
        pub func: crate::option::Option<F>,
        pub __m: crate::marker::PhantomData<T>,
    }

    #[cfg(not(badc_next))]
    pub fn __lazy<T, F: FnOnce() -> T>(f: F) -> LazyFuture<F, T> {
        LazyFuture {
            func: crate::option::Option::Some(f),
            __m: crate::marker::PhantomData,
        }
    }

    #[cfg(not(badc_next))]
    impl<T, F: FnOnce() -> T> Future for LazyFuture<F, T> {
        type Output = T;
        fn poll(mut self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<T> {
            match self.as_mut().get_mut().func.take() {
                crate::option::Option::Some(f) => Poll::Ready(f()),
                crate::option::Option::None => panic!("async fn polled after completion"),
            }
        }
    }

    #[cfg(not(badc_next))]
    fn __noop_clone(p: *const ()) -> crate::task::RawWaker {
        crate::task::RawWaker::new(p, &__NOOP_VTABLE)
    }
    #[cfg(not(badc_next))]
    fn __noop_wake(_p: *const ()) {}

    #[cfg(not(badc_next))]
    static __NOOP_VTABLE: crate::task::RawWakerVTable = crate::task::RawWakerVTable {
        clone: __noop_clone,
        wake: __noop_wake,
        wake_by_ref: __noop_wake,
        drop: __noop_wake,
    };

    #[cfg(not(badc_next))]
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



#[cfg(not(badc_next))]
pub mod time {
    const NANOS_PER_SEC: u32 = 1_000_000_000;

    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
    pub struct Duration {
        secs: u64,
        nanos: u32,
    }

    impl Duration {
        pub const ZERO: Duration = Duration { secs: 0, nanos: 0 };
        pub const MAX: Duration = Duration { secs: u64::MAX, nanos: NANOS_PER_SEC - 1 };
        pub const SECOND: Duration = Duration::from_secs(1);
        pub const MILLISECOND: Duration = Duration::from_millis(1);
        pub const MICROSECOND: Duration = Duration::from_micros(1);
        pub const NANOSECOND: Duration = Duration::from_nanos(1);

        pub const fn new(secs: u64, nanos: u32) -> Duration {
            match secs.checked_add((nanos / NANOS_PER_SEC) as u64) {
                Option::Some(secs) => Duration { secs, nanos: nanos % NANOS_PER_SEC },
                Option::None => panic!("overflow in Duration::new"),
            }
        }
        pub const fn from_secs(secs: u64) -> Duration {
            Duration { secs, nanos: 0 }
        }
        pub const fn from_mins(mins: u64) -> Duration {
            match mins.checked_mul(60) {
                Option::Some(secs) => Duration { secs, nanos: 0 },
                Option::None => panic!("overflow in Duration::from_mins"),
            }
        }
        pub const fn from_hours(hours: u64) -> Duration {
            match hours.checked_mul(60 * 60) {
                Option::Some(secs) => Duration { secs, nanos: 0 },
                Option::None => panic!("overflow in Duration::from_hours"),
            }
        }
        #[unstable(feature = "duration_constructors")]
        pub const fn from_days(days: u64) -> Duration {
            match days.checked_mul(24 * 60 * 60) {
                Option::Some(secs) => Duration { secs, nanos: 0 },
                Option::None => panic!("overflow in Duration::from_days"),
            }
        }
        #[unstable(feature = "duration_constructors")]
        pub const fn from_weeks(weeks: u64) -> Duration {
            match weeks.checked_mul(7 * 24 * 60 * 60) {
                Option::Some(secs) => Duration { secs, nanos: 0 },
                Option::None => panic!("overflow in Duration::from_weeks"),
            }
        }
        pub const fn from_millis(millis: u64) -> Duration {
            Duration { secs: millis / 1_000, nanos: (millis % 1_000) as u32 * 1_000_000 }
        }
        pub const fn from_micros(micros: u64) -> Duration {
            Duration { secs: micros / 1_000_000, nanos: (micros % 1_000_000) as u32 * 1_000 }
        }
        pub const fn from_nanos(nanos: u64) -> Duration {
            let unit = NANOS_PER_SEC as u64;
            Duration { secs: nanos / unit, nanos: (nanos % unit) as u32 }
        }
        pub const fn from_nanos_u128(nanos: u128) -> Duration {
            let unit = NANOS_PER_SEC as u128;
            let secs = nanos / unit;
            if secs > u64::MAX as u128 {
                panic!("overflow in `Duration::from_nanos_u128`");
            }
            Duration { secs: secs as u64, nanos: (nanos % unit) as u32 }
        }
        pub const fn is_zero(&self) -> bool {
            self.secs == 0 && self.nanos == 0
        }
        pub const fn as_secs(&self) -> u64 {
            self.secs
        }
        pub const fn subsec_millis(&self) -> u32 {
            self.nanos / 1_000_000
        }
        pub const fn subsec_micros(&self) -> u32 {
            self.nanos / 1_000
        }
        pub const fn subsec_nanos(&self) -> u32 {
            self.nanos
        }
        pub const fn as_millis(&self) -> u128 {
            self.secs as u128 * 1_000 + self.subsec_millis() as u128
        }
        pub const fn as_micros(&self) -> u128 {
            self.secs as u128 * 1_000_000 + self.subsec_micros() as u128
        }
        pub const fn as_nanos(&self) -> u128 {
            self.secs as u128 * NANOS_PER_SEC as u128 + self.nanos as u128
        }
        pub const fn as_secs_f64(&self) -> f64 {
            self.secs as f64 + self.nanos as f64 / NANOS_PER_SEC as f64
        }
        pub const fn as_secs_f32(&self) -> f32 {
            self.secs as f32 + self.nanos as f32 / NANOS_PER_SEC as f32
        }
        #[unstable(feature = "duration_millis_float")]
        pub const fn as_millis_f64(&self) -> f64 {
            self.secs as f64 * 1e3 + self.nanos as f64 / 1e6
        }
        #[unstable(feature = "duration_millis_float")]
        pub const fn as_millis_f32(&self) -> f32 {
            self.secs as f32 * 1e3 + self.nanos as f32 / 1e6
        }

        pub const fn checked_add(self, rhs: Duration) -> Option<Duration> {
            let nanos = self.nanos + rhs.nanos;
            match self.secs.checked_add(rhs.secs) {
                Option::None => Option::None,
                Option::Some(secs) if nanos < NANOS_PER_SEC => Option::Some(Duration { secs, nanos }),
                Option::Some(secs) => match secs.checked_add(1) {
                    Option::None => Option::None,
                    Option::Some(secs) => {
                        Option::Some(Duration { secs, nanos: nanos - NANOS_PER_SEC })
                    }
                },
            }
        }
        pub const fn checked_sub(self, rhs: Duration) -> Option<Duration> {
            let (nanos, borrow) = if self.nanos >= rhs.nanos {
                (self.nanos - rhs.nanos, 0)
            } else {
                (self.nanos + NANOS_PER_SEC - rhs.nanos, 1)
            };
            match self.secs.checked_sub(rhs.secs) {
                Option::None => Option::None,
                Option::Some(secs) => match secs.checked_sub(borrow) {
                    Option::None => Option::None,
                    Option::Some(secs) => Option::Some(Duration { secs, nanos }),
                },
            }
        }
        pub const fn checked_mul(self, rhs: u32) -> Option<Duration> {
            let nanos = self.nanos as u64 * rhs as u64;
            let carry = nanos / NANOS_PER_SEC as u64;
            match self.secs.checked_mul(rhs as u64) {
                Option::None => Option::None,
                Option::Some(secs) => match secs.checked_add(carry) {
                    Option::None => Option::None,
                    Option::Some(secs) => Option::Some(Duration {
                        secs,
                        nanos: (nanos % NANOS_PER_SEC as u64) as u32,
                    }),
                },
            }
        }
        pub const fn checked_div(self, rhs: u32) -> Option<Duration> {
            if rhs == 0 {
                return Option::None;
            }
            let rhs = rhs as u64;
            // The remaining seconds are divided together with the nanoseconds.
            let rest = self.secs % rhs * NANOS_PER_SEC as u64 + self.nanos as u64;
            Option::Some(Duration { secs: self.secs / rhs, nanos: (rest / rhs) as u32 })
        }
        pub const fn saturating_add(self, rhs: Duration) -> Duration {
            match self.checked_add(rhs) {
                Option::Some(d) => d,
                Option::None => Duration::MAX,
            }
        }
        pub const fn saturating_sub(self, rhs: Duration) -> Duration {
            match self.checked_sub(rhs) {
                Option::Some(d) => d,
                Option::None => Duration::ZERO,
            }
        }
        pub const fn saturating_mul(self, rhs: u32) -> Duration {
            match self.checked_mul(rhs) {
                Option::Some(d) => d,
                Option::None => Duration::MAX,
            }
        }
        pub const fn abs_diff(self, other: Duration) -> Duration {
            match self.checked_sub(other) {
                Option::Some(d) => d,
                Option::None => other.saturating_sub(self),
            }
        }

        /// The exact value of `secs` rounded to nanoseconds, a tie to the even one.
        pub const fn try_from_secs_f64(secs: f64) -> Result<Duration, TryFromFloatSecsError> {
            const MANTISSA_BITS: u32 = 52;
            if secs < 0.0 {
                return Result::Err(TryFromFloatSecsError { kind: TryFromFloatSecsErrorKind::Negative });
            }
            // 2^64 seconds do not fit.
            if secs != secs || secs >= 18446744073709551616.0 {
                return Result::Err(TryFromFloatSecsError {
                    kind: TryFromFloatSecsErrorKind::OverflowOrNan,
                });
            }
            let bits = secs.to_bits();
            let mantissa = (bits & ((1 << MANTISSA_BITS) - 1)) | (1 << MANTISSA_BITS);
            let exponent = ((bits >> MANTISSA_BITS) & 0x7ff) as i32 - 1023 - MANTISSA_BITS as i32;
            if exponent >= 0 {
                return Result::Ok(Duration::from_secs(mantissa << exponent));
            }
            // Below 2^-32 seconds the nearest number of nanoseconds is zero.
            if exponent < -84 {
                return Result::Ok(Duration::ZERO);
            }
            let scaled = mantissa as u128 * NANOS_PER_SEC as u128;
            let floor = scaled >> -exponent;
            let rest = scaled - (floor << -exponent);
            let half = 1u128 << (-exponent - 1);
            let up = rest > half || (rest == half && floor & 1 == 1);
            Result::Ok(Duration::from_nanos_u128(floor + up as u128))
        }
        pub const fn try_from_secs_f32(secs: f32) -> Result<Duration, TryFromFloatSecsError> {
            Duration::try_from_secs_f64(secs as f64)
        }
        pub const fn from_secs_f64(secs: f64) -> Duration {
            match Duration::try_from_secs_f64(secs) {
                Result::Ok(d) => d,
                Result::Err(e) => panic!("{}", e.description()),
            }
        }
        pub const fn from_secs_f32(secs: f32) -> Duration {
            Duration::from_secs_f64(secs as f64)
        }
        pub const fn mul_f64(self, rhs: f64) -> Duration {
            Duration::from_secs_f64(rhs * self.as_secs_f64())
        }
        pub const fn mul_f32(self, rhs: f32) -> Duration {
            Duration::from_secs_f32(rhs * self.as_secs_f32())
        }
        pub const fn div_f64(self, rhs: f64) -> Duration {
            Duration::from_secs_f64(self.as_secs_f64() / rhs)
        }
        pub const fn div_f32(self, rhs: f32) -> Duration {
            Duration::from_secs_f32(self.as_secs_f32() / rhs)
        }
        pub const fn div_duration_f64(self, rhs: Duration) -> f64 {
            let unit = NANOS_PER_SEC as f64;
            (self.secs as f64 * unit + self.nanos as f64) / (rhs.secs as f64 * unit + rhs.nanos as f64)
        }
        pub const fn div_duration_f32(self, rhs: Duration) -> f32 {
            let unit = NANOS_PER_SEC as f32;
            (self.secs as f32 * unit + self.nanos as f32) / (rhs.secs as f32 * unit + rhs.nanos as f32)
        }
    }

    #[derive(Clone, PartialEq, Eq, Debug)]
    enum TryFromFloatSecsErrorKind {
        Negative,
        OverflowOrNan,
    }
    #[derive(Clone, PartialEq, Eq, Debug)]
    pub struct TryFromFloatSecsError {
        kind: TryFromFloatSecsErrorKind,
    }
    impl TryFromFloatSecsError {
        const fn description(&self) -> &'static str {
            match self.kind {
                TryFromFloatSecsErrorKind::Negative => {
                    "cannot convert float seconds to Duration: value is negative"
                }
                TryFromFloatSecsErrorKind::OverflowOrNan => {
                    "cannot convert float seconds to Duration: value is either too big or NaN"
                }
            }
        }
    }
    impl crate::fmt::Display for TryFromFloatSecsError {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            f.pad(self.description())
        }
    }
    impl crate::error::Error for TryFromFloatSecsError {}

    impl crate::default::Default for Duration {
        fn default() -> Duration { Duration::ZERO }
    }
    const impl crate::ops::Add for Duration {
        type Output = Duration;
        fn add(self, rhs: Duration) -> Duration {
            self.checked_add(rhs).expect("overflow when adding durations")
        }
    }
    const impl crate::ops::AddAssign for Duration {
        fn add_assign(&mut self, rhs: Duration) { *self = *self + rhs; }
    }
    const impl crate::ops::Sub for Duration {
        type Output = Duration;
        fn sub(self, rhs: Duration) -> Duration {
            self.checked_sub(rhs).expect("overflow when subtracting durations")
        }
    }
    const impl crate::ops::SubAssign for Duration {
        fn sub_assign(&mut self, rhs: Duration) { *self = *self - rhs; }
    }
    const impl crate::ops::Mul<u32> for Duration {
        type Output = Duration;
        fn mul(self, rhs: u32) -> Duration {
            self.checked_mul(rhs).expect("overflow when multiplying duration by scalar")
        }
    }
    const impl crate::ops::Mul<Duration> for u32 {
        type Output = Duration;
        fn mul(self, rhs: Duration) -> Duration { rhs * self }
    }
    const impl crate::ops::MulAssign<u32> for Duration {
        fn mul_assign(&mut self, rhs: u32) { *self = *self * rhs; }
    }
    const impl crate::ops::Div<u32> for Duration {
        type Output = Duration;
        fn div(self, rhs: u32) -> Duration {
            self.checked_div(rhs).expect("divide by zero error when dividing duration by scalar")
        }
    }
    const impl crate::ops::DivAssign<u32> for Duration {
        fn div_assign(&mut self, rhs: u32) { *self = *self / rhs; }
    }
    impl crate::iter::Sum for Duration {
        fn sum<I: Iterator<Item = Duration>>(iter: I) -> Duration {
            iter.fold(Duration::ZERO, |acc, d| {
                acc.checked_add(d).expect("overflow in iter::sum over durations")
            })
        }
    }
    impl<'a> crate::iter::Sum<&'a Duration> for Duration {
        fn sum<I: Iterator<Item = &'a Duration>>(iter: I) -> Duration {
            iter.copied().sum()
        }
    }

    #[cfg(not(target_os = "windows"))]
    #[repr(C)]
    struct __Timespec {
        tv_sec: i64,
        tv_nsec: i64,
    }
    #[cfg(not(target_os = "windows"))]
    unsafe extern "C" {
        fn clock_gettime(clk_id: i32, tp: *mut __Timespec) -> i32;
    }
    #[cfg(target_os = "windows")]
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn QueryPerformanceCounter(lpPerformanceCount: *mut i64) -> i32;
        fn QueryPerformanceFrequency(lpFrequency: *mut i64) -> i32;
        fn GetSystemTimeAsFileTime(lpSystemTimeAsFileTime: *mut u64);
    }

    /// The time since the origin of the monotonic clock.
    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
    pub struct Instant(Duration);

    /// The time in the unit of the waits of Windows, rounded up. The largest number is a wait
    /// without an end.
    #[cfg(all(badc_next, windows))]
    pub(crate) fn __milliseconds(time: Duration) -> u32 {
        time.as_nanos().div_ceil(1_000_000).try_into().unwrap_or(u32::MAX)
    }

    impl Instant {
        #[cfg(badc_next)]
        pub(crate) fn __since_origin(self) -> Duration {
            self.0
        }
        pub fn now() -> Instant {
            #[cfg(target_os = "windows")]
            {
                let mut ctr: i64 = 0;
                let mut freq: i64 = 0;
                unsafe {
                    let _ = QueryPerformanceCounter(&mut ctr as *mut i64);
                    let _ = QueryPerformanceFrequency(&mut freq as *mut i64);
                }
                if freq <= 0 || ctr <= 0 {
                    return Instant(Duration { secs: 0, nanos: 0 });
                }
                let c = ctr as u64;
                let f = freq as u64;
                let secs = c / f;
                let rem = c % f;
                let nanos = (((rem as u128) * 1_000_000_000u128) / (f as u128)) as u32;
                return Instant(Duration { secs, nanos });
            }
            #[cfg(not(target_os = "windows"))]
            {
                let mut ts = __Timespec { tv_sec: 0, tv_nsec: 0 };
                #[cfg(target_os = "macos")]
                let clk: i32 = 8; // CLOCK_UPTIME_RAW (nanosecond resolution, matches rustc std)
                #[cfg(not(target_os = "macos"))]
                let clk: i32 = 1;
                unsafe { let _ = clock_gettime(clk, &mut ts as *mut __Timespec); }
                Instant(Duration {
                    secs: if ts.tv_sec > 0 { ts.tv_sec as u64 } else { 0 },
                    nanos: if ts.tv_nsec > 0 { ts.tv_nsec as u32 } else { 0 },
                })
            }
        }
        pub fn duration_since(&self, earlier: Instant) -> Duration {
            self.saturating_duration_since(earlier)
        }
        pub fn checked_duration_since(&self, earlier: Instant) -> Option<Duration> {
            self.0.checked_sub(earlier.0)
        }
        pub fn saturating_duration_since(&self, earlier: Instant) -> Duration {
            self.0.saturating_sub(earlier.0)
        }
        pub fn elapsed(&self) -> Duration {
            Instant::now().saturating_duration_since(*self)
        }
        pub fn checked_add(&self, duration: Duration) -> Option<Instant> {
            self.0.checked_add(duration).map(Instant)
        }
        pub fn checked_sub(&self, duration: Duration) -> Option<Instant> {
            self.0.checked_sub(duration).map(Instant)
        }
    }

    impl crate::ops::Add<Duration> for Instant {
        type Output = Instant;
        fn add(self, other: Duration) -> Instant {
            self.checked_add(other).expect("overflow when adding duration to instant")
        }
    }
    impl crate::ops::AddAssign<Duration> for Instant {
        fn add_assign(&mut self, other: Duration) { *self = *self + other; }
    }
    impl crate::ops::Sub<Duration> for Instant {
        type Output = Instant;
        fn sub(self, other: Duration) -> Instant {
            self.checked_sub(other).expect("overflow when subtracting duration from instant")
        }
    }
    impl crate::ops::SubAssign<Duration> for Instant {
        fn sub_assign(&mut self, other: Duration) { *self = *self - other; }
    }
    impl crate::ops::Sub<Instant> for Instant {
        type Output = Duration;
        fn sub(self, other: Instant) -> Duration { self.saturating_duration_since(other) }
    }

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub struct SystemTimeError(Duration);
    impl SystemTimeError {
        pub fn duration(&self) -> Duration { self.0 }
    }
    impl crate::fmt::Display for SystemTimeError {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            f.write_str("second time provided was later than self")
        }
    }
    impl crate::error::Error for SystemTimeError {}

    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
    pub struct SystemTime {
        secs: i64,
        nanos: u32,
    }

    pub const UNIX_EPOCH: SystemTime = SystemTime { secs: 0, nanos: 0 };

    impl SystemTime {
        pub const UNIX_EPOCH: SystemTime = SystemTime { secs: 0, nanos: 0 };

        pub const fn __from_unix(secs: u64, nanos: u32) -> SystemTime {
            SystemTime { secs: secs as i64, nanos }
        }

        pub fn now() -> SystemTime {
            #[cfg(target_os = "windows")]
            {
                let mut ft: u64 = 0;
                unsafe { GetSystemTimeAsFileTime(&mut ft as *mut u64); }
                let epoch_ticks: i128 = 116_444_736_000_000_000i128;
                let diff: i128 = (ft as i128) - epoch_ticks;
                let mut secs = (diff / 10_000_000i128) as i64;
                let mut rem = (diff % 10_000_000i128) as i64;
                if rem < 0 {
                    rem += 10_000_000i64;
                    secs -= 1;
                }
                return SystemTime {
                    secs,
                    nanos: (rem as u32) * 100u32,
                };
            }
            #[cfg(not(target_os = "windows"))]
            {
                let mut ts = __Timespec { tv_sec: 0, tv_nsec: 0 };
                unsafe { let _ = clock_gettime(0, &mut ts as *mut __Timespec); }
                SystemTime {
                    secs: ts.tv_sec as i64,
                    nanos: if ts.tv_nsec > 0 { ts.tv_nsec as u32 } else { 0 },
                }
            }
        }

        const fn __unix_nanos(&self) -> i128 {
            self.secs as i128 * NANOS_PER_SEC as i128 + self.nanos as i128
        }

        const fn __from_unix_nanos(nanos: i128) -> Option<SystemTime> {
            let secs = nanos.div_euclid(NANOS_PER_SEC as i128);
            if secs < i64::MIN as i128 || secs > i64::MAX as i128 {
                return Option::None;
            }
            let nanos = nanos.rem_euclid(NANOS_PER_SEC as i128) as u32;
            Option::Some(SystemTime { secs: secs as i64, nanos })
        }

        pub fn duration_since(&self, earlier: SystemTime) -> Result<Duration, SystemTimeError> {
            let nanos = self.__unix_nanos() - earlier.__unix_nanos();
            let d = Duration::from_nanos_u128(nanos.unsigned_abs());
            if nanos >= 0 { Result::Ok(d) } else { Result::Err(SystemTimeError(d)) }
        }

        pub fn elapsed(&self) -> crate::result::Result<Duration, SystemTimeError> {
            SystemTime::now().duration_since(*self)
        }

        pub fn checked_add(&self, duration: Duration) -> Option<SystemTime> {
            SystemTime::__from_unix_nanos(self.__unix_nanos() + duration.as_nanos() as i128)
        }

        pub fn checked_sub(&self, duration: Duration) -> Option<SystemTime> {
            SystemTime::__from_unix_nanos(self.__unix_nanos() - duration.as_nanos() as i128)
        }
    }

    impl crate::ops::Add<Duration> for SystemTime {
        type Output = SystemTime;
        fn add(self, rhs: Duration) -> SystemTime {
            self.checked_add(rhs).expect("overflow when adding duration to instant")
        }
    }

    impl crate::ops::AddAssign<Duration> for SystemTime {
        fn add_assign(&mut self, rhs: Duration) {
            *self = *self + rhs;
        }
    }

    impl crate::ops::Sub<Duration> for SystemTime {
        type Output = SystemTime;
        fn sub(self, rhs: Duration) -> SystemTime {
            self.checked_sub(rhs).expect("overflow when subtracting duration from instant")
        }
    }

    impl crate::ops::SubAssign<Duration> for SystemTime {
        fn sub_assign(&mut self, rhs: Duration) {
            *self = *self - rhs;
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
#[cfg(badc_next)]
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
    #[cfg(badc_next)]
    impl dyn Error {
        #[unstable(feature = "error_iter")]
        pub fn sources(&self) -> Source<'_> {
            Source { current: Some(self) }
        }
    }

    /// The methods of the objects of `Error`, whose types differ in their auto traits.
    #[cfg(badc_next)]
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

    #[cfg(badc_next)]
    __error_methods! { dyn Error, dyn Error + Send, dyn Error + Send + Sync }

    #[cfg(not(badc_next))]
    impl dyn Error {
        pub fn sources(&self) -> Source<'_> {
            Source {
                current: crate::option::Option::Some(self),
            }
        }
        pub fn is<T: Error>(&self) -> bool {
            self.__type_id() == crate::any::TypeId::of::<T>()
        }
        pub fn downcast_ref<T: Error>(&self) -> crate::option::Option<&T> {
            if self.__type_id() == crate::any::TypeId::of::<T>() {
                unsafe { crate::option::Option::Some(&*(self as *const dyn Error as *const T)) }
            } else {
                crate::option::Option::None
            }
        }
        pub fn downcast_mut<T: Error>(&mut self) -> crate::option::Option<&mut T> {
            if self.__type_id() == crate::any::TypeId::of::<T>() {
                unsafe {
                    crate::option::Option::Some(&mut *(self as *mut dyn Error as *mut T))
                }
            } else {
                crate::option::Option::None
            }
        }
    }
}

#[cfg(not(badc_next))]
pub mod array {
    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub struct TryFromSliceError;
    impl crate::fmt::Display for TryFromSliceError {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Write::write_str(f, "could not convert slice to array")
        }
    }
    impl crate::error::Error for TryFromSliceError {}

    pub const fn as_slice<T, const N: usize>(s: &[T; N]) -> &[T] {
        s
    }
    pub const fn as_mut_slice<T, const N: usize>(s: &mut [T; N]) -> &mut [T] {
        s
    }

    pub const fn from_ref<T>(s: &T) -> &[T; 1] {
        unsafe { &*(s as *const T as *const [T; 1]) }
    }
    pub const fn from_mut<T>(s: &mut T) -> &mut [T; 1] {
        unsafe { &mut *(s as *mut T as *mut [T; 1]) }
    }

    const impl<T: crate::marker::Copy, const N: usize> crate::convert::TryFrom<&[T]> for [T; N] {
        type Error = TryFromSliceError;
        fn try_from(slice: &[T]) -> crate::result::Result<[T; N], TryFromSliceError> {
            if slice.len() != N {
                return crate::result::Result::Err(TryFromSliceError);
            }
            let mut out = crate::mem::MaybeUninit::<[T; N]>::uninit();
            unsafe {
                crate::ptr::copy_nonoverlapping(slice.as_ptr(), out.as_mut_ptr() as *mut T, N);
                crate::result::Result::Ok(out.assume_init())
            }
        }
    }
    const impl<T: crate::marker::Copy, const N: usize> crate::convert::TryFrom<&mut [T]> for [T; N] {
        type Error = TryFromSliceError;
        fn try_from(slice: &mut [T]) -> crate::result::Result<[T; N], TryFromSliceError> {
            if slice.len() != N {
                return crate::result::Result::Err(TryFromSliceError);
            }
            let mut out = crate::mem::MaybeUninit::<[T; N]>::uninit();
            unsafe {
                crate::ptr::copy_nonoverlapping(slice.as_ptr(), out.as_mut_ptr() as *mut T, N);
                crate::result::Result::Ok(out.assume_init())
            }
        }
    }
    const impl<'a, T, const N: usize> crate::convert::TryFrom<&'a [T]> for &'a [T; N] {
        type Error = TryFromSliceError;
        fn try_from(slice: &'a [T]) -> crate::result::Result<&'a [T; N], TryFromSliceError> {
            if slice.len() == N {
                unsafe { crate::result::Result::Ok(&*(slice.as_ptr() as *const [T; N])) }
            } else {
                crate::result::Result::Err(TryFromSliceError)
            }
        }
    }
    const impl<'a, T, const N: usize> crate::convert::TryFrom<&'a mut [T]> for &'a mut [T; N] {
        type Error = TryFromSliceError;
        fn try_from(slice: &'a mut [T]) -> crate::result::Result<&'a mut [T; N], TryFromSliceError> {
            if slice.len() == N {
                unsafe { crate::result::Result::Ok(&mut *(slice.as_mut_ptr() as *mut [T; N])) }
            } else {
                crate::result::Result::Err(TryFromSliceError)
            }
        }
    }
    impl<'a, T, const N: usize> crate::convert::TryFrom<&'a mut [T]> for &'a [T; N] {
        type Error = TryFromSliceError;
        fn try_from(slice: &'a mut [T]) -> crate::result::Result<&'a [T; N], TryFromSliceError> {
            if slice.len() == N {
                unsafe { crate::result::Result::Ok(&*(slice.as_ptr() as *const [T; N])) }
            } else {
                crate::result::Result::Err(TryFromSliceError)
            }
        }
    }

    pub fn repeat<T: crate::clone::Clone, const N: usize>(val: T) -> [T; N] {
        let mut out = crate::mem::MaybeUninit::<[T; N]>::uninit();
        let dst = out.as_mut_ptr() as *mut T;
        let mut i: usize = 0;
        while i < N {
            unsafe {
                crate::ptr::write(dst.add(i), crate::clone::Clone::clone(&val));
            }
            i += 1;
        }
        unsafe { out.assume_init() }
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

    pub fn try_map<T, U, R, Out, const N: usize, F: FnMut(T) -> R>(
        arr: [T; N],
        mut f: F,
    ) -> Out
    where
        R: crate::ops::Try<Output = U>,
        Out: crate::ops::Try<Output = [U; N]> + crate::ops::FromResidual<R::Residual>,
    {
        let mut md = crate::mem::ManuallyDrop::new(arr);
        let src = (&mut md as *mut crate::mem::ManuallyDrop<[T; N]>) as *const T;
        let mut out = crate::mem::MaybeUninit::<[U; N]>::uninit();
        let dst = out.as_mut_ptr() as *mut U;
        let mut i: usize = 0;
        while i < N {
            let v = unsafe { crate::ptr::read(src.add(i)) };
            match crate::ops::Try::branch(f(v)) {
                crate::ops::ControlFlow::Continue(val) => unsafe {
                    dst.add(i).write(val);
                },
                crate::ops::ControlFlow::Break(res) => {
                    return crate::ops::FromResidual::from_residual(res);
                }
            }
            i += 1;
        }
        crate::ops::Try::from_output(unsafe { out.assume_init() })
    }

    pub const fn each_ref<'a, T, const N: usize>(arr: &'a [T; N]) -> [&'a T; N] {
        let src = (arr as *const [T; N]) as *const T;
        let mut out = crate::mem::MaybeUninit::<[&'a T; N]>::uninit();
        let dst = out.as_mut_ptr() as *mut &'a T;
        let mut i: usize = 0;
        while i < N {
            unsafe {
                dst.add(i).write(&*src.add(i));
            }
            i += 1;
        }
        unsafe { out.assume_init() }
    }

    pub const fn each_mut<'a, T, const N: usize>(arr: &'a mut [T; N]) -> [&'a mut T; N] {
        let src = (arr as *mut [T; N]) as *mut T;
        let mut out = crate::mem::MaybeUninit::<[&'a mut T; N]>::uninit();
        let dst = out.as_mut_ptr() as *mut &'a mut T;
        let mut i: usize = 0;
        while i < N {
            unsafe {
                dst.add(i).write(&mut *src.add(i));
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

    impl<T: crate::clone::Clone, const N: usize> crate::clone::Clone for IntoIter<T, N> {
        fn clone(&self) -> IntoIter<T, N> {
            let mut data: [crate::mem::MaybeUninit<T>; N] = unsafe {
                crate::mem::MaybeUninit::<[crate::mem::MaybeUninit<T>; N]>::uninit().assume_init()
            };
            let mut i = self.__idx;
            while i < self.__end {
                unsafe {
                    let src = (&self.__data as *const [crate::mem::MaybeUninit<T>; N] as *const T).add(i);
                    let dst = (&mut data as *mut [crate::mem::MaybeUninit<T>; N] as *mut T).add(i);
                    crate::ptr::write(dst, crate::clone::Clone::clone(&*src));
                }
                i += 1;
            }
            IntoIter {
                __data: data,
                __idx: self.__idx,
                __end: self.__end,
            }
        }
    }

    impl<T, const N: usize> crate::ops::Drop for IntoIter<T, N> {
        fn drop(&mut self) {
            if crate::mem::needs_drop::<T>() {
                while self.__idx < self.__end {
                    let i = self.__idx;
                    self.__idx += 1;
                    unsafe {
                        let p = (&mut self.__data as *mut [crate::mem::MaybeUninit<T>; N] as *mut T).add(i);
                        crate::ptr::drop_in_place(p);
                    }
                }
            } else {
                self.__idx = self.__end;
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

