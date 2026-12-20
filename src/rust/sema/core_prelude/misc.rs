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
    impl Hash for &str { #[inline] fn hash<H: Hasher>(&self, state: &mut H) { state.write_str(*self); } }
    impl Hash for crate::string::String { #[inline] fn hash<H: Hasher>(&self, state: &mut H) { state.write_str(self.as_str()); } }
    impl<T: Hash + ?Sized> Hash for &T { #[inline] fn hash<H: Hasher>(&self, state: &mut H) { Hash::hash(*self, state); } }
    impl<T: Hash + ?Sized> Hash for &mut T { #[inline] fn hash<H: Hasher>(&self, state: &mut H) { Hash::hash(&**self, state); } }
    impl<T: Hash + ?Sized> Hash for crate::boxed::Box<T> { #[inline] fn hash<H: Hasher>(&self, state: &mut H) { Hash::hash(&**self, state); } }
    impl<T: Hash> Hash for crate::option::Option<T> {
        #[inline]
        fn hash<H: Hasher>(&self, state: &mut H) {
            match self {
                crate::option::Option::None => state.write_u8(0),
                crate::option::Option::Some(v) => { state.write_u8(1); Hash::hash(v, state); }
            }
        }
    }
    impl<T: Hash> Hash for crate::vec::Vec<T> {
        #[inline]
        fn hash<H: Hasher>(&self, state: &mut H) {
            Hash::hash(self.as_slice(), state);
        }
    }
    impl<T: Hash> Hash for &[T] {
        #[inline]
        fn hash<H: Hasher>(&self, state: &mut H) {
            Hash::hash(*self, state);
        }
    }
    impl<T: Hash, const N: usize> Hash for [T; N] {
        #[inline]
        fn hash<H: Hasher>(&self, state: &mut H) {
            Hash::hash(self.as_slice(), state);
        }
    }
    impl<T: Hash> Hash for &mut [T] {
        #[inline]
        fn hash<H: Hasher>(&self, state: &mut H) {
            Hash::hash(&**self, state);
        }
    }
    impl<A: Hash> Hash for (A,) {
        #[inline]
        fn hash<H: Hasher>(&self, state: &mut H) {
            Hash::hash(&self.0, state);
        }
    }
    impl<A: Hash, B: Hash> Hash for (A, B) {
        #[inline]
        fn hash<H: Hasher>(&self, state: &mut H) {
            Hash::hash(&self.0, state);
            Hash::hash(&self.1, state);
        }
    }
    macro_rules! impl_hash_tuple {
        ($($t:ident : $i:tt),+) => {
            impl<$($t: Hash),+> Hash for ($($t,)+) {
                #[inline]
                fn hash<H: Hasher>(&self, state: &mut H) {
                    $(Hash::hash(&self.$i, state);)+
                }
            }
        };
    }
    impl_hash_tuple!(A: 0, B: 1, C: 2);
    impl_hash_tuple!(A: 0, B: 1, C: 2, D: 3);
    impl_hash_tuple!(A: 0, B: 1, C: 2, D: 3, E: 4);
    impl_hash_tuple!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5);
    impl_hash_tuple!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5, G: 6);
    impl_hash_tuple!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5, G: 6, H: 7);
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

pub mod task {
    pub use crate::ready;

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub enum Poll<T> {
        Ready(T),
        Pending,
    }

    impl<T> crate::convert::From<T> for Poll<T> {
        fn from(t: T) -> Poll<T> {
            Poll::Ready(t)
        }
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
        pub vtable: *const RawWakerVTable,
    }

    impl RawWaker {
        pub const fn new(data: *const (), vtable: &'static RawWakerVTable) -> RawWaker {
            RawWaker { data, vtable: vtable as *const RawWakerVTable }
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
        pub unsafe fn from_raw(waker: RawWaker) -> Waker { Waker { raw: waker } }
        pub fn wake(self) {
            let raw = self.raw;
            crate::mem::forget(self);
            unsafe { ((*raw.vtable).wake)(raw.data); }
        }
        pub fn wake_by_ref(&self) { unsafe { ((*self.raw.vtable).wake_by_ref)(self.raw.data); } }
        pub fn will_wake(&self, other: &Waker) -> bool {
            if (self.raw.data as usize) != (other.raw.data as usize) {
                return false;
            }
            if (self.raw.vtable as usize) == (other.raw.vtable as usize) {
                return true;
            }
            if (self.raw.vtable as usize) == 0 || (other.raw.vtable as usize) == 0 {
                return false;
            }
            unsafe {
                let a = &*self.raw.vtable;
                let b = &*other.raw.vtable;
                (a.clone as usize) == (b.clone as usize)
                    && (a.wake as usize) == (b.wake as usize)
                    && (a.wake_by_ref as usize) == (b.wake_by_ref as usize)
                    && (a.drop as usize) == (b.drop as usize)
            }
        }
        pub fn as_raw(&self) -> &RawWaker { &self.raw }
        pub fn data(&self) -> *const () { self.raw.data }
        pub fn vtable(&self) -> &'static RawWakerVTable { unsafe { &*self.raw.vtable } }
        pub fn noop() -> &'static Waker {
            fn noop_clone(p: *const ()) -> RawWaker { RawWaker::new(p, &NOOP_VTABLE) }
            fn noop_wake(_: *const ()) {}
            static NOOP_VTABLE: RawWakerVTable = RawWakerVTable::new(noop_clone, noop_wake, noop_wake, noop_wake);
            static NOOP_WAKER: Waker = Waker { raw: RawWaker::new(0 as *const (), &NOOP_VTABLE) };
            &NOOP_WAKER
        }
    }

    impl crate::ops::Drop for Waker {
        fn drop(&mut self) {
            if (self.raw.vtable as usize) != 0 {
                unsafe { ((*self.raw.vtable).drop)(self.raw.data); }
            }
        }
    }

    impl crate::clone::Clone for Waker {
        fn clone(&self) -> Waker {
            unsafe { Waker { raw: ((*self.raw.vtable).clone)(self.raw.data) } }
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
        pub fn from_waker(waker: &'a Waker) -> Context<'a> { Context { waker } }
        pub fn waker(&self) -> &'a Waker { self.waker }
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

    impl<W: Wake> crate::convert::From<crate::sync::Arc<W>> for Waker {
        fn from(waker: crate::sync::Arc<W>) -> Waker {
            let ptr = crate::sync::Arc::into_raw(waker) as *const ();
            unsafe { Waker::from_raw(RawWaker::new(ptr, __arc_waker_vtable::<W>())) }
        }
    }
    impl<W: Wake> crate::convert::From<crate::sync::Arc<W>> for RawWaker {
        fn from(waker: crate::sync::Arc<W>) -> RawWaker {
            let ptr = crate::sync::Arc::into_raw(waker) as *const ();
            RawWaker::new(ptr, __arc_waker_vtable::<W>())
        }
    }
}

pub mod future {
    use crate::pin::Pin;
    use crate::task::{Context, Poll};

    pub trait Future {
        type Output;
        fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output>;
    }

    impl<F: Future + ?Sized> Future for &mut F {
        type Output = F::Output;
        #[inline]
        fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
            unsafe { Pin::new_unchecked(*self.pointer) }.poll(cx)
        }
    }

    impl<F: Future + ?Sized> Future for crate::boxed::Box<F> {
        type Output = F::Output;
        #[inline]
        fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
            unsafe { Pin::new_unchecked(&mut *self.pointer.__ptr) }.poll(cx)
        }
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

    impl<F: Future + ?Sized> Future for Pin<&mut F> {
        type Output = F::Output;
        #[inline]
        fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<F::Output> {
            let inner = unsafe { self.get_unchecked_mut().as_mut() };
            <F as Future>::poll(inner, cx)
        }
    }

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
            (self.as_mut().get_mut().f)(cx)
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
        pub const fn from_mins(mins: u64) -> Duration {
            Duration { secs: mins * 60, nanos: 0 }
        }
        pub const fn from_hours(hours: u64) -> Duration {
            Duration { secs: hours * 3600, nanos: 0 }
        }
        pub const fn from_days(days: u64) -> Duration {
            Duration { secs: days * 86400, nanos: 0 }
        }
        pub const fn from_weeks(weeks: u64) -> Duration {
            Duration { secs: weeks * 604800, nanos: 0 }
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
        pub fn as_secs_f64(&self) -> f64 {
            (self.secs as f64) + ((self.nanos as f64) / 1_000_000_000.0)
        }
        pub fn as_secs_f32(&self) -> f32 {
            (self.secs as f32) + ((self.nanos as f32) / 1_000_000_000.0)
        }
        pub const fn subsec_nanos(&self) -> u32 {
            self.nanos
        }
        pub const fn subsec_micros(&self) -> u32 {
            self.nanos / 1_000
        }
        pub const fn subsec_millis(&self) -> u32 {
            self.nanos / 1_000_000
        }
        pub const fn as_millis(&self) -> u128 {
            (self.secs as u128) * 1_000 + ((self.nanos / 1_000_000) as u128)
        }
        pub const fn as_micros(&self) -> u128 {
            (self.secs as u128) * 1_000_000 + ((self.nanos / 1_000) as u128)
        }
        pub const fn as_nanos(&self) -> u128 {
            (self.secs as u128) * 1_000_000_000 + (self.nanos as u128)
        }
        pub const fn is_zero(&self) -> bool {
            self.secs == 0 && self.nanos == 0
        }
        pub const fn checked_add(self, rhs: Duration) -> crate::option::Option<Duration> {
            let mut s = self.secs.wrapping_add(rhs.secs);
            let mut n = self.nanos + rhs.nanos;
            if n >= 1_000_000_000 {
                n -= 1_000_000_000;
                s = s.wrapping_add(1);
            }
            crate::option::Option::Some(Duration { secs: s, nanos: n })
        }
        pub const fn checked_sub(self, rhs: Duration) -> crate::option::Option<Duration> {
            if self.secs < rhs.secs || (self.secs == rhs.secs && self.nanos < rhs.nanos) {
                return crate::option::Option::None;
            }
            if self.nanos >= rhs.nanos {
                crate::option::Option::Some(Duration { secs: self.secs - rhs.secs, nanos: self.nanos - rhs.nanos })
            } else {
                crate::option::Option::Some(Duration { secs: self.secs - rhs.secs - 1, nanos: self.nanos + 1_000_000_000 - rhs.nanos })
            }
        }
        pub const fn abs_diff(self, other: Duration) -> Duration {
            match self.checked_sub(other) {
                crate::option::Option::Some(d) => d,
                crate::option::Option::None => match other.checked_sub(self) {
                    crate::option::Option::Some(d) => d,
                    crate::option::Option::None => Duration::ZERO,
                },
            }
        }
        pub const fn saturating_add(self, rhs: Duration) -> Duration {
            match self.checked_add(rhs) {
                crate::option::Option::Some(d) => d,
                crate::option::Option::None => Duration::MAX,
            }
        }
        pub const fn from_nanos_u128(nanos: u128) -> Duration {
            Duration {
                secs: (nanos / 1_000_000_000u128) as u64,
                nanos: (nanos % 1_000_000_000u128) as u32,
            }
        }
        pub const fn saturating_sub(self, rhs: Duration) -> Duration {
            match self.checked_sub(rhs) {
                crate::option::Option::Some(d) => d,
                crate::option::Option::None => Duration::ZERO,
            }
        }
        pub fn from_secs_f64(secs: f64) -> Duration {
            if secs <= 0.0 || secs != secs {
                return Duration::ZERO;
            }
            let whole = secs as u64;
            let frac = secs - (whole as f64);
            let mut nanos = (frac * 1_000_000_000.0 + 0.5) as u32;
            let mut s = whole;
            if nanos >= 1_000_000_000 {
                nanos -= 1_000_000_000;
                s = s.saturating_add(1);
            }
            Duration { secs: s, nanos }
        }
        pub fn from_secs_f32(secs: f32) -> Duration {
            Duration::from_secs_f64(secs as f64)
        }
        pub fn try_from_secs_f64(secs: f64) -> crate::result::Result<Duration, TryFromFloatSecsError> {
            if secs < 0.0 || secs != secs || secs >= 18446744073709551616.0 {
                return crate::result::Result::Err(TryFromFloatSecsError);
            }
            crate::result::Result::Ok(Duration::from_secs_f64(secs))
        }
        pub fn try_from_secs_f32(secs: f32) -> crate::result::Result<Duration, TryFromFloatSecsError> {
            Duration::try_from_secs_f64(secs as f64)
        }
        pub fn mul_f64(self, rhs: f64) -> Duration {
            Duration::from_secs_f64(self.as_secs_f64() * rhs)
        }
        pub fn mul_f32(self, rhs: f32) -> Duration {
            Duration::from_secs_f64(self.as_secs_f64() * (rhs as f64))
        }
        pub fn div_f64(self, rhs: f64) -> Duration {
            Duration::from_secs_f64(self.as_secs_f64() / rhs)
        }
        pub fn div_f32(self, rhs: f32) -> Duration {
            Duration::from_secs_f64(self.as_secs_f64() / (rhs as f64))
        }
        pub fn div_duration_f64(self, rhs: Duration) -> f64 {
            self.as_secs_f64() / rhs.as_secs_f64()
        }
        pub fn div_duration_f32(self, rhs: Duration) -> f32 {
            (self.as_secs_f64() / rhs.as_secs_f64()) as f32
        }
        pub const fn checked_mul(self, rhs: u32) -> crate::option::Option<Duration> {
            let total_nanos = (self.secs as u128) * 1_000_000_000u128 + (self.nanos as u128);
            let prod = total_nanos * (rhs as u128);
            let s = prod / 1_000_000_000u128;
            if s > (u64::MAX as u128) {
                crate::option::Option::None
            } else {
                crate::option::Option::Some(Duration {
                    secs: s as u64,
                    nanos: (prod % 1_000_000_000u128) as u32,
                })
            }
        }
        pub const fn saturating_mul(self, rhs: u32) -> Duration {
            match self.checked_mul(rhs) {
                crate::option::Option::Some(d) => d,
                crate::option::Option::None => Duration::MAX,
            }
        }
        pub const fn checked_div(self, rhs: u32) -> crate::option::Option<Duration> {
            if rhs == 0 {
                return crate::option::Option::None;
            }
            let total_nanos = (self.secs as u128) * 1_000_000_000u128 + (self.nanos as u128);
            let q = total_nanos / (rhs as u128);
            crate::option::Option::Some(Duration {
                secs: (q / 1_000_000_000u128) as u64,
                nanos: (q % 1_000_000_000u128) as u32,
            })
        }
    }

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub struct TryFromFloatSecsError;
    impl crate::fmt::Display for TryFromFloatSecsError {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Write::write_str(f, "can not convert float seconds to Duration")
        }
    }
    impl crate::error::Error for TryFromFloatSecsError {}

    impl crate::default::Default for Duration {
        fn default() -> Duration { Duration::ZERO }
    }
    impl crate::ops::Add<Duration> for Duration {
        type Output = Duration;
        fn add(self, rhs: Duration) -> Duration { self.saturating_add(rhs) }
    }
    impl crate::ops::AddAssign<Duration> for Duration {
        fn add_assign(&mut self, rhs: Duration) { *self = self.saturating_add(rhs); }
    }
    impl crate::ops::Sub<Duration> for Duration {
        type Output = Duration;
        fn sub(self, rhs: Duration) -> Duration { self.saturating_sub(rhs) }
    }
    impl crate::ops::SubAssign<Duration> for Duration {
        fn sub_assign(&mut self, rhs: Duration) { *self = self.saturating_sub(rhs); }
    }
    impl crate::ops::Mul<u32> for Duration {
        type Output = Duration;
        fn mul(self, rhs: u32) -> Duration {
            let total_nanos = (self.secs as u128) * 1_000_000_000u128 + (self.nanos as u128);
            let prod = total_nanos * (rhs as u128);
            Duration {
                secs: (prod / 1_000_000_000u128) as u64,
                nanos: (prod % 1_000_000_000u128) as u32,
            }
        }
    }
    impl crate::ops::Mul<Duration> for u32 {
        type Output = Duration;
        fn mul(self, rhs: Duration) -> Duration {
            crate::ops::Mul::mul(rhs, self)
        }
    }
    impl crate::ops::MulAssign<u32> for Duration {
        fn mul_assign(&mut self, rhs: u32) { *self = crate::ops::Mul::mul(*self, rhs); }
    }
    impl crate::ops::Div<u32> for Duration {
        type Output = Duration;
        fn div(self, rhs: u32) -> Duration {
            let total_nanos = (self.secs as u128) * 1_000_000_000u128 + (self.nanos as u128);
            let q = total_nanos / (rhs as u128);
            Duration {
                secs: (q / 1_000_000_000u128) as u64,
                nanos: (q % 1_000_000_000u128) as u32,
            }
        }
    }
    impl crate::ops::DivAssign<u32> for Duration {
        fn div_assign(&mut self, rhs: u32) { *self = crate::ops::Div::div(*self, rhs); }
    }
    impl crate::iter::Sum<Duration> for Duration {
        fn sum<I: crate::iter::Iterator<Item = Duration>>(mut iter: I) -> Duration {
            let mut acc = Duration::ZERO;
            while let crate::option::Option::Some(d) = iter.next() {
                acc = acc + d;
            }
            acc
        }
    }
    impl<'a> crate::iter::Sum<&'a Duration> for Duration {
        fn sum<I: crate::iter::Iterator<Item = &'a Duration>>(mut iter: I) -> Duration {
            let mut acc = Duration::ZERO;
            while let crate::option::Option::Some(d) = iter.next() {
                acc = acc + *d;
            }
            acc
        }
    }

    #[cfg(not(target_os = "windows"))]
    #[repr(C)]
    struct __Timespec {
        tv_sec: i64,
        tv_nsec: i64,
    }
    #[cfg(not(target_os = "windows"))]
    extern "C" {
        fn clock_gettime(clk_id: i32, tp: *mut __Timespec) -> i32;
    }
    #[cfg(target_os = "windows")]
    #[link(name = "kernel32")]
    extern "system" {
        fn QueryPerformanceCounter(lpPerformanceCount: *mut i64) -> i32;
        fn QueryPerformanceFrequency(lpFrequency: *mut i64) -> i32;
        fn GetSystemTimeAsFileTime(lpSystemTimeAsFileTime: *mut u64);
    }

    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
    pub struct Instant {
        secs: u64,
        nanos: u32,
    }

    impl Instant {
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
                    return Instant { secs: 0, nanos: 0 };
                }
                let c = ctr as u64;
                let f = freq as u64;
                let secs = c / f;
                let rem = c % f;
                let nanos = (((rem as u128) * 1_000_000_000u128) / (f as u128)) as u32;
                return Instant { secs, nanos };
            }
            #[cfg(not(target_os = "windows"))]
            {
                let mut ts = __Timespec { tv_sec: 0, tv_nsec: 0 };
                #[cfg(target_os = "macos")]
                let clk: i32 = 8; // CLOCK_UPTIME_RAW (nanosecond resolution, matches rustc std)
                #[cfg(not(target_os = "macos"))]
                let clk: i32 = 1;
                unsafe { let _ = clock_gettime(clk, &mut ts as *mut __Timespec); }
                Instant {
                    secs: if ts.tv_sec > 0 { ts.tv_sec as u64 } else { 0 },
                    nanos: if ts.tv_nsec > 0 { ts.tv_nsec as u32 } else { 0 },
                }
            }
        }
        pub fn duration_since(&self, earlier: Instant) -> Duration {
            self.saturating_duration_since(earlier)
        }
        pub fn checked_duration_since(&self, earlier: Instant) -> crate::option::Option<Duration> {
            if self.secs < earlier.secs || (self.secs == earlier.secs && self.nanos < earlier.nanos) {
                return crate::option::Option::None;
            }
            if self.nanos >= earlier.nanos {
                crate::option::Option::Some(Duration { secs: self.secs - earlier.secs, nanos: self.nanos - earlier.nanos })
            } else {
                crate::option::Option::Some(Duration { secs: self.secs - earlier.secs - 1, nanos: self.nanos + 1_000_000_000 - earlier.nanos })
            }
        }
        pub fn saturating_duration_since(&self, earlier: Instant) -> Duration {
            match self.checked_duration_since(earlier) {
                crate::option::Option::Some(d) => d,
                crate::option::Option::None => Duration::ZERO,
            }
        }
        pub fn elapsed(&self) -> Duration {
            Instant::now().saturating_duration_since(*self)
        }
        pub fn checked_add(&self, duration: Duration) -> crate::option::Option<Instant> {
            let mut s = self.secs.checked_add(duration.secs)?;
            let mut n = self.nanos + duration.nanos;
            if n >= 1_000_000_000 {
                n -= 1_000_000_000;
                s = s.checked_add(1)?;
            }
            crate::option::Option::Some(Instant { secs: s, nanos: n })
        }
        pub fn checked_sub(&self, duration: Duration) -> crate::option::Option<Instant> {
            if self.secs < duration.secs || (self.secs == duration.secs && self.nanos < duration.nanos) {
                return crate::option::Option::None;
            }
            if self.nanos >= duration.nanos {
                crate::option::Option::Some(Instant { secs: self.secs - duration.secs, nanos: self.nanos - duration.nanos })
            } else {
                crate::option::Option::Some(Instant { secs: self.secs - duration.secs - 1, nanos: self.nanos + 1_000_000_000 - duration.nanos })
            }
        }
    }

    impl crate::ops::Add<Duration> for Instant {
        type Output = Instant;
        fn add(self, other: Duration) -> Instant {
            self.checked_add(other).unwrap()
        }
    }
    impl crate::ops::Sub<Duration> for Instant {
        type Output = Instant;
        fn sub(self, other: Duration) -> Instant {
            self.checked_sub(other).unwrap()
        }
    }
    impl crate::ops::Sub<Instant> for Instant {
        type Output = Duration;
        fn sub(self, other: Instant) -> Duration {
            self.saturating_duration_since(other)
        }
    }
    impl crate::ops::AddAssign<Duration> for Instant {
        fn add_assign(&mut self, other: Duration) {
            *self = self.checked_add(other).unwrap();
        }
    }
    impl crate::ops::SubAssign<Duration> for Instant {
        fn sub_assign(&mut self, other: Duration) {
            *self = self.checked_sub(other).unwrap();
        }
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

        pub fn duration_since(&self, earlier: SystemTime) -> crate::result::Result<Duration, SystemTimeError> {
            if self.secs < earlier.secs || (self.secs == earlier.secs && self.nanos < earlier.nanos) {
                let d = if earlier.nanos >= self.nanos {
                    Duration {
                        secs: ((earlier.secs as i128) - (self.secs as i128)) as u64,
                        nanos: earlier.nanos - self.nanos,
                    }
                } else {
                    Duration {
                        secs: ((earlier.secs as i128) - (self.secs as i128) - 1) as u64,
                        nanos: earlier.nanos + 1_000_000_000 - self.nanos,
                    }
                };
                return crate::result::Result::Err(SystemTimeError(d));
            }
            if self.nanos >= earlier.nanos {
                crate::result::Result::Ok(Duration {
                    secs: ((self.secs as i128) - (earlier.secs as i128)) as u64,
                    nanos: self.nanos - earlier.nanos,
                })
            } else {
                crate::result::Result::Ok(Duration {
                    secs: ((self.secs as i128) - (earlier.secs as i128) - 1) as u64,
                    nanos: self.nanos + 1_000_000_000 - earlier.nanos,
                })
            }
        }

        pub fn elapsed(&self) -> crate::result::Result<Duration, SystemTimeError> {
            SystemTime::now().duration_since(*self)
        }

        pub fn checked_add(&self, duration: Duration) -> crate::option::Option<SystemTime> {
            let total_nanos = (self.nanos as u64) + (duration.nanos as u64);
            let carry = (total_nanos / 1_000_000_000) as i128;
            let nanos = (total_nanos % 1_000_000_000) as u32;
            let total_secs = (self.secs as i128) + (duration.secs as i128) + carry;
            if total_secs >= (i64::MIN as i128) && total_secs <= (i64::MAX as i128) {
                crate::option::Option::Some(SystemTime {
                    secs: total_secs as i64,
                    nanos,
                })
            } else {
                crate::option::Option::None
            }
        }

        pub fn checked_sub(&self, duration: Duration) -> crate::option::Option<SystemTime> {
            let (nanos, borrow) = if self.nanos >= duration.nanos {
                (self.nanos - duration.nanos, 0i128)
            } else {
                (self.nanos + 1_000_000_000 - duration.nanos, 1i128)
            };
            let total_secs = (self.secs as i128) - (duration.secs as i128) - borrow;
            if total_secs >= (i64::MIN as i128) && total_secs <= (i64::MAX as i128) {
                crate::option::Option::Some(SystemTime {
                    secs: total_secs as i64,
                    nanos,
                })
            } else {
                crate::option::Option::None
            }
        }
    }

    impl crate::ops::Add<Duration> for SystemTime {
        type Output = SystemTime;
        fn add(self, rhs: Duration) -> SystemTime {
            match self.checked_add(rhs) {
                crate::option::Option::Some(t) => t,
                crate::option::Option::None => panic!("overflow when adding duration to system time"),
            }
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
            match self.checked_sub(rhs) {
                crate::option::Option::Some(t) => t,
                crate::option::Option::None => panic!("overflow when subtracting duration from system time"),
            }
        }
    }

    impl crate::ops::SubAssign<Duration> for SystemTime {
        fn sub_assign(&mut self, rhs: Duration) {
            *self = *self - rhs;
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
impl crate::convert::TryFrom<u8> for bool {
    type Error = crate::num::TryFromIntError;
    fn try_from(v: u8) -> crate::result::Result<bool, crate::num::TryFromIntError> {
        match v {
            0 => crate::result::Result::Ok(false),
            1 => crate::result::Result::Ok(true),
            _ => crate::result::Result::Err(crate::num::TryFromIntError),
        }
    }
}
impl crate::convert::TryFrom<u32> for char {
    type Error = crate::char::CharTryFromError;
    fn try_from(v: u32) -> crate::result::Result<char, crate::char::CharTryFromError> {
        match crate::char::from_u32(v) {
            crate::option::Option::Some(c) => crate::result::Result::Ok(c),
            crate::option::Option::None => crate::result::Result::Err(crate::char::CharTryFromError),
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

#[repr(transparent)]
#[derive(Copy, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct f16(u16);
impl f16 {
    #[inline]
    pub const fn from_bits(v: u16) -> f16 { f16(v) }
    #[inline]
    pub const fn to_bits(self) -> u16 { self.0 }
    pub fn to_f32(self) -> f32 {
        let bits = self.0 as u32;
        let sign = (bits & 0x8000) << 16;
        let exp = (bits >> 10) & 0x1F;
        let frac = bits & 0x03FF;
        let f32_bits = if exp == 0 {
            if frac == 0 {
                sign
            } else {
                let mut e: u32 = 127 - 14;
                let mut m = frac;
                while (m & 0x0400) == 0 {
                    m <<= 1;
                    e -= 1;
                }
                m &= 0x03FF;
                sign | (e << 23) | (m << 13)
            }
        } else if exp == 31 {
            sign | 0x7F80_0000 | (frac << 13)
        } else {
            sign | ((exp + (127 - 15)) << 23) | (frac << 13)
        };
        f32::from_bits(f32_bits)
    }
    pub fn from_f32(v: f32) -> f16 {
        let bits = v.to_bits();
        let sign = ((bits >> 16) & 0x8000) as u16;
        let exp = ((bits >> 23) & 0xFF) as i32;
        let frac = bits & 0x007F_FFFF;
        if exp == 255 {
            if frac == 0 {
                return f16(sign | 0x7C00);
            }
            return f16(sign | 0x7E00 | ((frac >> 13) as u16));
        }
        let new_exp = exp - 127 + 15;
        if new_exp >= 31 {
            return f16(sign | 0x7C00);
        }
        if new_exp <= 0 {
            if new_exp < -10 {
                return f16(sign);
            }
            let mant = (frac | 0x0080_0000) >> (14 - new_exp);
            return f16(sign | (mant as u16));
        }
        f16(sign | ((new_exp as u16) << 10) | ((frac >> 13) as u16))
    }
}
impl crate::str::FromStr for f16 {
    type Err = crate::num::ParseFloatError;
    fn from_str(s: &str) -> crate::result::Result<f16, crate::num::ParseFloatError> {
        match <f32 as crate::str::FromStr>::from_str(s) {
            crate::result::Result::Ok(v) => crate::result::Result::Ok(f16::from_f32(v)),
            crate::result::Result::Err(e) => crate::result::Result::Err(e),
        }
    }
}
impl crate::fmt::Debug for f16 {
    fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
        crate::fmt::Debug::fmt(&self.to_f32(), f)
    }
}
impl crate::fmt::Display for f16 {
    fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
        crate::fmt::Display::fmt(&self.to_f32(), f)
    }
}

pub mod primitive {
    pub use crate::f16;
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
        fn description(&self) -> &str {
            "description() is deprecated; use Display"
        }
        fn __type_id(&self) -> crate::any::TypeId {
            crate::any::TypeId::of::<Self>()
        }
    }
    impl Error for crate::string::String {}
    impl Error for &str {}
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

pub mod array {
    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub struct TryFromSliceError;
    impl crate::fmt::Display for TryFromSliceError {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Write::write_str(f, "could not convert slice to array")
        }
    }
    impl crate::error::Error for TryFromSliceError {}

    pub fn from_ref<T>(s: &T) -> &[T; 1] {
        unsafe { &*(s as *const T as *const [T; 1]) }
    }
    pub fn from_mut<T>(s: &mut T) -> &mut [T; 1] {
        unsafe { &mut *(s as *mut T as *mut [T; 1]) }
    }

    impl<T: crate::marker::Copy, const N: usize> crate::convert::TryFrom<&[T]> for [T; N] {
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
    impl<T: crate::marker::Copy, const N: usize> crate::convert::TryFrom<&mut [T]> for [T; N] {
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
    impl<'a, T, const N: usize> crate::convert::TryFrom<&'a [T]> for &'a [T; N] {
        type Error = TryFromSliceError;
        fn try_from(slice: &'a [T]) -> crate::result::Result<&'a [T; N], TryFromSliceError> {
            if slice.len() == N {
                unsafe { crate::result::Result::Ok(&*(slice.as_ptr() as *const [T; N])) }
            } else {
                crate::result::Result::Err(TryFromSliceError)
            }
        }
    }
    impl<'a, T, const N: usize> crate::convert::TryFrom<&'a mut [T]> for &'a mut [T; N] {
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

    pub fn each_ref<'a, T, const N: usize>(arr: &'a [T; N]) -> [&'a T; N] {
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

    pub fn each_mut<'a, T, const N: usize>(arr: &'a mut [T; N]) -> [&'a mut T; N] {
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

