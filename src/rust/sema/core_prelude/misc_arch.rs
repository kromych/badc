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

pub mod arch {
    pub mod aarch64 {
        #[repr(C, align(16))]
        #[derive(Copy, Clone, Debug)]
        pub struct uint8x16_t(pub [u8; 16]);
        #[repr(C, align(8))]
        #[derive(Copy, Clone, Debug)]
        pub struct uint8x8_t(pub [u8; 8]);
        #[repr(C, align(16))]
        #[derive(Copy, Clone, Debug)]
        pub struct uint16x8_t(pub [u16; 8]);
        #[repr(C, align(16))]
        #[derive(Copy, Clone, Debug)]
        pub struct uint32x4_t(pub [u32; 4]);
        #[repr(C, align(8))]
        #[derive(Copy, Clone, Debug)]
        pub struct uint64x1_t(pub [u64; 1]);
        #[repr(C, align(16))]
        #[derive(Copy, Clone, Debug)]
        pub struct uint64x2_t(pub [u64; 2]);
        #[repr(C, align(8))]
        #[derive(Copy, Clone, Debug)]
        pub struct int32x2_t(pub [i32; 2]);
        #[repr(C, align(16))]
        #[derive(Copy, Clone, Debug)]
        pub struct int32x4_t(pub [i32; 4]);
        #[repr(C, align(16))]
        #[derive(Copy, Clone, Debug)]
        pub struct int64x2_t(pub [i64; 2]);
        #[repr(C, align(8))]
        #[derive(Copy, Clone, Debug)]
        pub struct int8x8_t(pub [i8; 8]);
        #[repr(C, align(16))]
        #[derive(Copy, Clone, Debug)]
        pub struct int8x16_t(pub [i8; 16]);
        #[repr(C, align(8))]
        #[derive(Copy, Clone, Debug)]
        pub struct int16x4_t(pub [i16; 4]);
        #[repr(C, align(8))]
        #[derive(Copy, Clone, Debug)]
        pub struct uint16x4_t(pub [u16; 4]);
        #[repr(C, align(16))]
        #[derive(Copy, Clone, Debug)]
        pub struct int16x8_t(pub [i16; 8]);
        #[repr(C, align(8))]
        #[derive(Copy, Clone, Debug)]
        pub struct int64x1_t(pub [i64; 1]);
        #[repr(C, align(8))]
        #[derive(Copy, Clone, Debug)]
        pub struct uint32x2_t(pub [u32; 2]);
        #[repr(C, align(8))]
        #[derive(Copy, Clone, Debug)]
        pub struct float32x2_t(pub [f32; 2]);
        #[repr(C, align(16))]
        #[derive(Copy, Clone, Debug)]
        pub struct float32x4_t(pub [f32; 4]);
        #[repr(C, align(8))]
        #[derive(Copy, Clone, Debug)]
        pub struct float64x1_t(pub [f64; 1]);
        #[repr(C, align(16))]
        #[derive(Copy, Clone, Debug)]
        pub struct float64x2_t(pub [f64; 2]);
        #[repr(C, align(8))]
        #[derive(Copy, Clone, Debug)]
        pub struct poly8x8_t(pub [u8; 8]);
        #[repr(C, align(16))]
        #[derive(Copy, Clone, Debug)]
        pub struct poly8x16_t(pub [u8; 16]);
        #[repr(C, align(8))]
        #[derive(Copy, Clone, Debug)]
        pub struct poly16x4_t(pub [u16; 4]);
        #[repr(C, align(16))]
        #[derive(Copy, Clone, Debug)]
        pub struct poly16x8_t(pub [u16; 8]);
        #[repr(C, align(8))]
        #[derive(Copy, Clone, Debug)]
        pub struct poly64x1_t(pub [u64; 1]);
        #[repr(C, align(16))]
        #[derive(Copy, Clone, Debug)]
        pub struct poly64x2_t(pub [u64; 2]);
        macro_rules! __neon_tuple_tys {
            ($(($base:ident, $x2:ident, $x3:ident, $x4:ident)),* $(,)?) => {
                $(
                    #[repr(C)]
                    #[derive(Copy, Clone, Debug)]
                    pub struct $x2(pub $base, pub $base);
                    #[repr(C)]
                    #[derive(Copy, Clone, Debug)]
                    pub struct $x3(pub $base, pub $base, pub $base);
                    #[repr(C)]
                    #[derive(Copy, Clone, Debug)]
                    pub struct $x4(pub $base, pub $base, pub $base, pub $base);
                )*
            };
        }
        __neon_tuple_tys!(
            (float32x2_t, float32x2x2_t, float32x2x3_t, float32x2x4_t),
            (float32x4_t, float32x4x2_t, float32x4x3_t, float32x4x4_t),
            (float64x1_t, float64x1x2_t, float64x1x3_t, float64x1x4_t),
            (float64x2_t, float64x2x2_t, float64x2x3_t, float64x2x4_t),
            (int8x8_t, int8x8x2_t, int8x8x3_t, int8x8x4_t),
            (int16x4_t, int16x4x2_t, int16x4x3_t, int16x4x4_t),
            (int16x8_t, int16x8x2_t, int16x8x3_t, int16x8x4_t),
            (int32x2_t, int32x2x2_t, int32x2x3_t, int32x2x4_t),
            (int32x4_t, int32x4x2_t, int32x4x3_t, int32x4x4_t),
            (int64x1_t, int64x1x2_t, int64x1x3_t, int64x1x4_t),
            (int64x2_t, int64x2x2_t, int64x2x3_t, int64x2x4_t),
            (uint16x4_t, uint16x4x2_t, uint16x4x3_t, uint16x4x4_t),
            (uint32x2_t, uint32x2x2_t, uint32x2x3_t, uint32x2x4_t),
            (uint64x1_t, uint64x1x2_t, uint64x1x3_t, uint64x1x4_t),
            (poly8x8_t, poly8x8x2_t, poly8x8x3_t, poly8x8x4_t),
            (poly8x16_t, poly8x16x2_t, poly8x16x3_t, poly8x16x4_t),
            (poly16x4_t, poly16x4x2_t, poly16x4x3_t, poly16x4x4_t),
            (poly16x8_t, poly16x8x2_t, poly16x8x3_t, poly16x8x4_t),
            (poly64x1_t, poly64x1x2_t, poly64x1x3_t, poly64x1x4_t),
            (poly64x2_t, poly64x2x2_t, poly64x2x3_t, poly64x2x4_t),
        );
        #[repr(C)]
        #[derive(Copy, Clone, Debug)]
        pub struct uint8x16x2_t(pub uint8x16_t, pub uint8x16_t);
        #[repr(C)]
        #[derive(Copy, Clone, Debug)]
        pub struct uint8x16x3_t(pub uint8x16_t, pub uint8x16_t, pub uint8x16_t);
        #[repr(C)]
        #[derive(Copy, Clone, Debug)]
        pub struct uint8x16x4_t(pub uint8x16_t, pub uint8x16_t, pub uint8x16_t, pub uint8x16_t);
        #[repr(C)]
        #[derive(Copy, Clone, Debug)]
        pub struct uint8x8x2_t(pub uint8x8_t, pub uint8x8_t);
        #[repr(C)]
        #[derive(Copy, Clone, Debug)]
        pub struct uint8x8x3_t(pub uint8x8_t, pub uint8x8_t, pub uint8x8_t);
        #[repr(C)]
        #[derive(Copy, Clone, Debug)]
        pub struct uint8x8x4_t(pub uint8x8_t, pub uint8x8_t, pub uint8x8_t, pub uint8x8_t);
        #[repr(C)]
        #[derive(Copy, Clone, Debug)]
        pub struct int8x16x2_t(pub int8x16_t, pub int8x16_t);
        #[repr(C)]
        #[derive(Copy, Clone, Debug)]
        pub struct int8x16x3_t(pub int8x16_t, pub int8x16_t, pub int8x16_t);
        #[repr(C)]
        #[derive(Copy, Clone, Debug)]
        pub struct int8x16x4_t(pub int8x16_t, pub int8x16_t, pub int8x16_t, pub int8x16_t);
        #[repr(C)]
        #[derive(Copy, Clone, Debug)]
        pub struct uint16x8x2_t(pub uint16x8_t, pub uint16x8_t);
        #[repr(C)]
        #[derive(Copy, Clone, Debug)]
        pub struct uint16x8x3_t(pub uint16x8_t, pub uint16x8_t, pub uint16x8_t);
        #[repr(C)]
        #[derive(Copy, Clone, Debug)]
        pub struct uint16x8x4_t(pub uint16x8_t, pub uint16x8_t, pub uint16x8_t, pub uint16x8_t);
        #[repr(C)]
        #[derive(Copy, Clone, Debug)]
        pub struct uint32x4x2_t(pub uint32x4_t, pub uint32x4_t);
        #[repr(C)]
        #[derive(Copy, Clone, Debug)]
        pub struct uint32x4x3_t(pub uint32x4_t, pub uint32x4_t, pub uint32x4_t);
        #[repr(C)]
        #[derive(Copy, Clone, Debug)]
        pub struct uint32x4x4_t(pub uint32x4_t, pub uint32x4_t, pub uint32x4_t, pub uint32x4_t);
        #[repr(C)]
        #[derive(Copy, Clone, Debug)]
        pub struct uint64x2x2_t(pub uint64x2_t, pub uint64x2_t);
        #[repr(C)]
        #[derive(Copy, Clone, Debug)]
        pub struct uint64x2x3_t(pub uint64x2_t, pub uint64x2_t, pub uint64x2_t);
        #[repr(C)]
        #[derive(Copy, Clone, Debug)]
        pub struct uint64x2x4_t(pub uint64x2_t, pub uint64x2_t, pub uint64x2_t, pub uint64x2_t);

        pub unsafe fn vld1q_u8_x2(ptr: *const u8) -> uint8x16x2_t {
            uint8x16x2_t(vld1q_u8(ptr), vld1q_u8(ptr.add(16)))
        }
        pub unsafe fn vld1q_u8_x3(ptr: *const u8) -> uint8x16x3_t {
            uint8x16x3_t(vld1q_u8(ptr), vld1q_u8(ptr.add(16)), vld1q_u8(ptr.add(32)))
        }
        pub unsafe fn vld1q_u8_x4(ptr: *const u8) -> uint8x16x4_t {
            uint8x16x4_t(vld1q_u8(ptr), vld1q_u8(ptr.add(16)), vld1q_u8(ptr.add(32)), vld1q_u8(ptr.add(48)))
        }
        pub unsafe fn vld4q_u8(ptr: *const u8) -> uint8x16x4_t {
            let mut r0 = [0u8; 16];
            let mut r1 = [0u8; 16];
            let mut r2 = [0u8; 16];
            let mut r3 = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                r0[i] = *ptr.add(i * 4);
                r1[i] = *ptr.add(i * 4 + 1);
                r2[i] = *ptr.add(i * 4 + 2);
                r3[i] = *ptr.add(i * 4 + 3);
                i += 1;
            }
            uint8x16x4_t(uint8x16_t(r0), uint8x16_t(r1), uint8x16_t(r2), uint8x16_t(r3))
        }
        pub unsafe fn vst1q_u8_x2(ptr: *mut u8, a: uint8x16x2_t) {
            vst1q_u8(ptr, a.0);
            vst1q_u8(ptr.add(16), a.1);
        }
        pub unsafe fn vst1q_u8_x3(ptr: *mut u8, a: uint8x16x3_t) {
            vst1q_u8(ptr, a.0);
            vst1q_u8(ptr.add(16), a.1);
            vst1q_u8(ptr.add(32), a.2);
        }
        pub unsafe fn vst1q_u8_x4(ptr: *mut u8, a: uint8x16x4_t) {
            vst1q_u8(ptr, a.0);
            vst1q_u8(ptr.add(16), a.1);
            vst1q_u8(ptr.add(32), a.2);
            vst1q_u8(ptr.add(48), a.3);
        }

        pub unsafe fn vdupq_n_u8(val: u8) -> uint8x16_t {
            uint8x16_t([val; 16])
        }
        #[inline]
        fn __crc32_step(mut crc: u32, byte: u8, poly: u32) -> u32 {
            crc ^= byte as u32;
            let mut i = 0;
            while i < 8 {
                let mask = 0u32.wrapping_sub(crc & 1);
                crc = (crc >> 1) ^ (poly & mask);
                i += 1;
            }
            crc
        }
        pub unsafe fn __crc32b(crc: u32, data: u8) -> u32 {
            __crc32_step(crc, data, 0xEDB8_8320)
        }
        pub unsafe fn __crc32h(crc: u32, data: u16) -> u32 {
            let c = __crc32_step(crc, data as u8, 0xEDB8_8320);
            __crc32_step(c, (data >> 8) as u8, 0xEDB8_8320)
        }
        pub unsafe fn __crc32w(crc: u32, data: u32) -> u32 {
            let c = __crc32h(crc, data as u16);
            __crc32h(c, (data >> 16) as u16)
        }
        pub unsafe fn __crc32d(crc: u32, data: u64) -> u32 {
            let c = __crc32w(crc, data as u32);
            __crc32w(c, (data >> 32) as u32)
        }
        pub unsafe fn __crc32cb(crc: u32, data: u8) -> u32 {
            __crc32_step(crc, data, 0x82F6_3B78)
        }
        pub unsafe fn __crc32ch(crc: u32, data: u16) -> u32 {
            let c = __crc32_step(crc, data as u8, 0x82F6_3B78);
            __crc32_step(c, (data >> 8) as u8, 0x82F6_3B78)
        }
        pub unsafe fn __crc32cw(crc: u32, data: u32) -> u32 {
            let c = __crc32ch(crc, data as u16);
            __crc32ch(c, (data >> 16) as u16)
        }
        pub unsafe fn __crc32cd(crc: u32, data: u64) -> u32 {
            let c = __crc32cw(crc, data as u32);
            __crc32cw(c, (data >> 32) as u32)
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
        pub unsafe fn vbicq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = a.0[i] & !b.0[i];
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vmvnq_u8(a: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = !a.0[i];
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vcleq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = if a.0[i] <= b.0[i] { 0xff } else { 0 };
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vshrq_n_u8(a: uint8x16_t, n: i32) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = a.0[i] >> (n as u32);
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vsriq_n_u8(a: uint8x16_t, b: uint8x16_t, n: i32) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mask: u8 = if n <= 0 {
                0
            } else if n >= 8 {
                0xff
            } else {
                0xffu8 << ((8 - n) as u32)
            };
            let shift: u32 = if n < 0 { 0 } else { n as u32 };
            let mut i: usize = 0;
            while i < 16 {
                let lo = if shift >= 8 { 0u8 } else { b.0[i] >> shift };
                out[i] = (a.0[i] & mask) | lo;
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vqtbl1q_u8(t: uint8x16_t, idx: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                let k = idx.0[i] as usize;
                out[i] = if k < 16 { t.0[k] } else { 0 };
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
        pub unsafe fn vld1_u8(ptr: *const u8) -> uint8x8_t {
            let mut out = [0u8; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = *ptr.add(i);
                i += 1;
            }
            uint8x8_t(out)
        }
        pub unsafe fn vst1_u8(ptr: *mut u8, val: uint8x8_t) {
            let mut i: usize = 0;
            while i < 8 {
                *ptr.add(i) = val.0[i];
                i += 1;
            }
        }
        pub unsafe fn vdup_n_u8(value: u8) -> uint8x8_t {
            uint8x8_t([value; 8])
        }
        pub unsafe fn vceq_u8(a: uint8x8_t, b: uint8x8_t) -> uint8x8_t {
            let mut out = [0u8; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = if a.0[i] == b.0[i] { 0xFF } else { 0 };
                i += 1;
            }
            uint8x8_t(out)
        }
        pub unsafe fn vreinterpret_s8_u8(a: uint8x8_t) -> int8x8_t {
            let mut out = [0i8; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = a.0[i] as i8;
                i += 1;
            }
            int8x8_t(out)
        }
        pub unsafe fn vreinterpret_u8_s8(a: int8x8_t) -> uint8x8_t {
            let mut out = [0u8; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = a.0[i] as u8;
                i += 1;
            }
            uint8x8_t(out)
        }
        pub unsafe fn vcltz_s8(a: int8x8_t) -> uint8x8_t {
            let mut out = [0u8; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = if a.0[i] < 0 { 0xFF } else { 0 };
                i += 1;
            }
            uint8x8_t(out)
        }
        pub unsafe fn vcgez_s8(a: int8x8_t) -> uint8x8_t {
            let mut out = [0u8; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = if a.0[i] >= 0 { 0xFF } else { 0 };
                i += 1;
            }
            uint8x8_t(out)
        }
        pub unsafe fn vorr_u8(a: uint8x8_t, b: uint8x8_t) -> uint8x8_t {
            let mut out = [0u8; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = a.0[i] | b.0[i];
                i += 1;
            }
            uint8x8_t(out)
        }
        pub fn vreinterpretq_u64_u8(a: uint8x16_t) -> uint64x2_t {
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
        pub fn vreinterpretq_u32_u8(a: uint8x16_t) -> uint32x4_t {
            let mut out = [0u32; 4];
            let mut i: usize = 0;
            while i < 4 {
                let b = i * 4;
                out[i] = (a.0[b] as u32)
                    | ((a.0[b + 1] as u32) << 8)
                    | ((a.0[b + 2] as u32) << 16)
                    | ((a.0[b + 3] as u32) << 24);
                i += 1;
            }
            uint32x4_t(out)
        }
        pub unsafe fn vld1q_u32(ptr: *const u32) -> uint32x4_t {
            uint32x4_t([*ptr, *ptr.add(1), *ptr.add(2), *ptr.add(3)])
        }
        pub unsafe fn vld1q_u64(ptr: *const u64) -> uint64x2_t {
            uint64x2_t([*ptr, *ptr.add(1)])
        }
        pub unsafe fn vst1q_u32(ptr: *mut u32, a: uint32x4_t) {
            *ptr = a.0[0];
            *ptr.add(1) = a.0[1];
            *ptr.add(2) = a.0[2];
            *ptr.add(3) = a.0[3];
        }
        pub unsafe fn vst1q_u64(ptr: *mut u64, a: uint64x2_t) {
            *ptr = a.0[0];
            *ptr.add(1) = a.0[1];
        }
        pub fn vaddq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t {
            uint32x4_t([
                a.0[0].wrapping_add(b.0[0]),
                a.0[1].wrapping_add(b.0[1]),
                a.0[2].wrapping_add(b.0[2]),
                a.0[3].wrapping_add(b.0[3]),
            ])
        }
        pub unsafe fn vdupq_n_u32(val: u32) -> uint32x4_t {
            uint32x4_t([val, val, val, val])
        }
        pub unsafe fn vgetq_lane_u32(a: uint32x4_t, lane: i32) -> u32 {
            a.0[(lane & 3) as usize]
        }
        pub unsafe fn vsha1h_u32(hash_e: u32) -> u32 {
            hash_e.rotate_left(30)
        }
        pub unsafe fn vsha1cq_u32(hash_abcd: uint32x4_t, mut e: u32, wk: uint32x4_t) -> uint32x4_t {
            let mut abcd = hash_abcd.0;
            let mut i = 0;
            while i < 4 {
                let f = ((abcd[2] ^ abcd[3]) & abcd[1]) ^ abcd[3];
                let t = f
                    .wrapping_add(abcd[0].rotate_left(5))
                    .wrapping_add(e)
                    .wrapping_add(wk.0[i]);
                e = abcd[3];
                abcd[3] = abcd[2];
                abcd[2] = abcd[1].rotate_left(30);
                abcd[1] = abcd[0];
                abcd[0] = t;
                i += 1;
            }
            uint32x4_t(abcd)
        }
        pub unsafe fn vsha1pq_u32(hash_abcd: uint32x4_t, mut e: u32, wk: uint32x4_t) -> uint32x4_t {
            let mut abcd = hash_abcd.0;
            let mut i = 0;
            while i < 4 {
                let f = abcd[1] ^ abcd[2] ^ abcd[3];
                let t = f
                    .wrapping_add(abcd[0].rotate_left(5))
                    .wrapping_add(e)
                    .wrapping_add(wk.0[i]);
                e = abcd[3];
                abcd[3] = abcd[2];
                abcd[2] = abcd[1].rotate_left(30);
                abcd[1] = abcd[0];
                abcd[0] = t;
                i += 1;
            }
            uint32x4_t(abcd)
        }
        pub unsafe fn vsha1mq_u32(hash_abcd: uint32x4_t, mut e: u32, wk: uint32x4_t) -> uint32x4_t {
            let mut abcd = hash_abcd.0;
            let mut i = 0;
            while i < 4 {
                let f = (abcd[1] & abcd[2]) | ((abcd[1] | abcd[2]) & abcd[3]);
                let t = f
                    .wrapping_add(abcd[0].rotate_left(5))
                    .wrapping_add(e)
                    .wrapping_add(wk.0[i]);
                e = abcd[3];
                abcd[3] = abcd[2];
                abcd[2] = abcd[1].rotate_left(30);
                abcd[1] = abcd[0];
                abcd[0] = t;
                i += 1;
            }
            uint32x4_t(abcd)
        }
        pub unsafe fn vsha1su0q_u32(
            w0_3: uint32x4_t,
            w4_7: uint32x4_t,
            w8_11: uint32x4_t,
        ) -> uint32x4_t {
            uint32x4_t([
                w0_3.0[0] ^ w0_3.0[2] ^ w8_11.0[0],
                w0_3.0[1] ^ w0_3.0[3] ^ w8_11.0[1],
                w0_3.0[2] ^ w4_7.0[0] ^ w8_11.0[2],
                w0_3.0[3] ^ w4_7.0[1] ^ w8_11.0[3],
            ])
        }
        pub unsafe fn vsha1su1q_u32(tw0_3: uint32x4_t, w12_15: uint32x4_t) -> uint32x4_t {
            let t0 = (tw0_3.0[0] ^ w12_15.0[1]).rotate_left(1);
            let t1 = (tw0_3.0[1] ^ w12_15.0[2]).rotate_left(1);
            let t2 = (tw0_3.0[2] ^ w12_15.0[3]).rotate_left(1);
            let t3 = (tw0_3.0[3] ^ t0).rotate_left(1);
            uint32x4_t([t0, t1, t2, t3])
        }
        pub fn vaddq_u64(a: uint64x2_t, b: uint64x2_t) -> uint64x2_t {
            uint64x2_t([
                a.0[0].wrapping_add(b.0[0]),
                a.0[1].wrapping_add(b.0[1]),
            ])
        }
        pub unsafe fn veorq_u64(a: uint64x2_t, b: uint64x2_t) -> uint64x2_t {
            uint64x2_t([a.0[0] ^ b.0[0], a.0[1] ^ b.0[1]])
        }
        pub unsafe fn vshrq_n_u64(a: uint64x2_t, n: i32) -> uint64x2_t {
            if n <= 0 {
                a
            } else if n >= 64 {
                uint64x2_t([0, 0])
            } else {
                let s = n as u32;
                uint64x2_t([a.0[0] >> s, a.0[1] >> s])
            }
        }
        pub unsafe fn vextq_u64(a: uint64x2_t, b: uint64x2_t, n: i32) -> uint64x2_t {
            if (n & 1) == 0 {
                a
            } else {
                uint64x2_t([a.0[1], b.0[0]])
            }
        }
        pub unsafe fn vreinterpretq_u64_u32(a: uint32x4_t) -> uint64x2_t {
            crate::mem::transmute::<uint32x4_t, uint64x2_t>(a)
        }
        pub unsafe fn vuzp1q_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t {
            uint32x4_t([a.0[0], a.0[2], b.0[0], b.0[2]])
        }
        pub unsafe fn vuzp2q_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t {
            uint32x4_t([a.0[1], a.0[3], b.0[1], b.0[3]])
        }
        pub unsafe fn vuzpq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4x2_t {
            uint32x4x2_t(vuzp1q_u32(a, b), vuzp2q_u32(a, b))
        }
        pub unsafe fn vmov_n_u32(val: u32) -> uint32x2_t {
            uint32x2_t([val, val])
        }
        pub unsafe fn vmovq_n_u64(val: u64) -> uint64x2_t {
            uint64x2_t([val, val])
        }
        pub unsafe fn vmulq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t {
            uint32x4_t([
                a.0[0].wrapping_mul(b.0[0]),
                a.0[1].wrapping_mul(b.0[1]),
                a.0[2].wrapping_mul(b.0[2]),
                a.0[3].wrapping_mul(b.0[3]),
            ])
        }
        pub unsafe fn vmovn_u64(a: uint64x2_t) -> uint32x2_t {
            uint32x2_t([a.0[0] as u32, a.0[1] as u32])
        }
        pub unsafe fn vmlal_u32(a: uint64x2_t, b: uint32x2_t, c: uint32x2_t) -> uint64x2_t {
            uint64x2_t([
                a.0[0].wrapping_add((b.0[0] as u64).wrapping_mul(c.0[0] as u64)),
                a.0[1].wrapping_add((b.0[1] as u64).wrapping_mul(c.0[1] as u64)),
            ])
        }
        pub unsafe fn vmlal_high_u32(a: uint64x2_t, b: uint32x4_t, c: uint32x4_t) -> uint64x2_t {
            uint64x2_t([
                a.0[0].wrapping_add((b.0[2] as u64).wrapping_mul(c.0[2] as u64)),
                a.0[1].wrapping_add((b.0[3] as u64).wrapping_mul(c.0[3] as u64)),
            ])
        }
        pub fn vrev32q_u8(a: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = a.0[i + 3];
                out[i + 1] = a.0[i + 2];
                out[i + 2] = a.0[i + 1];
                out[i + 3] = a.0[i];
                i += 4;
            }
            uint8x16_t(out)
        }
        pub fn vrev64q_u8(a: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = a.0[7 - i];
                out[8 + i] = a.0[15 - i];
                i += 1;
            }
            uint8x16_t(out)
        }
        pub fn vsha256hq_u32(hash_abcd: uint32x4_t, hash_efgh: uint32x4_t, wk: uint32x4_t) -> uint32x4_t {
            let mut a = hash_abcd.0[0];
            let mut b = hash_abcd.0[1];
            let mut c = hash_abcd.0[2];
            let mut d = hash_abcd.0[3];
            let mut e = hash_efgh.0[0];
            let mut f = hash_efgh.0[1];
            let mut g = hash_efgh.0[2];
            let mut h = hash_efgh.0[3];
            let mut i: usize = 0;
            while i < 4 {
                let ch = (e & f) ^ ((!e) & g);
                let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
                let t1 = h.wrapping_add(s1).wrapping_add(ch).wrapping_add(wk.0[i]);
                let maj = (a & b) ^ (a & c) ^ (b & c);
                let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
                let t2 = s0.wrapping_add(maj);
                h = g;
                g = f;
                f = e;
                e = d.wrapping_add(t1);
                d = c;
                c = b;
                b = a;
                a = t1.wrapping_add(t2);
                i += 1;
            }
            uint32x4_t([a, b, c, d])
        }
        pub fn vsha256h2q_u32(hash_efgh: uint32x4_t, hash_abcd: uint32x4_t, wk: uint32x4_t) -> uint32x4_t {
            let mut a = hash_abcd.0[0];
            let mut b = hash_abcd.0[1];
            let mut c = hash_abcd.0[2];
            let mut d = hash_abcd.0[3];
            let mut e = hash_efgh.0[0];
            let mut f = hash_efgh.0[1];
            let mut g = hash_efgh.0[2];
            let mut h = hash_efgh.0[3];
            let mut i: usize = 0;
            while i < 4 {
                let ch = (e & f) ^ ((!e) & g);
                let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
                let t1 = h.wrapping_add(s1).wrapping_add(ch).wrapping_add(wk.0[i]);
                let maj = (a & b) ^ (a & c) ^ (b & c);
                let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
                let t2 = s0.wrapping_add(maj);
                h = g;
                g = f;
                f = e;
                e = d.wrapping_add(t1);
                d = c;
                c = b;
                b = a;
                a = t1.wrapping_add(t2);
                i += 1;
            }
            uint32x4_t([e, f, g, h])
        }
        pub fn vsha256su0q_u32(w0_3: uint32x4_t, w4_7: uint32x4_t) -> uint32x4_t {
            let mut out = [0u32; 4];
            let t = [w0_3.0[1], w0_3.0[2], w0_3.0[3], w4_7.0[0]];
            let mut i: usize = 0;
            while i < 4 {
                let x = t[i];
                let s0 = x.rotate_right(7) ^ x.rotate_right(18) ^ (x >> 3);
                out[i] = w0_3.0[i].wrapping_add(s0);
                i += 1;
            }
            uint32x4_t(out)
        }
        pub fn vsha256su1q_u32(tw0_3: uint32x4_t, w8_11: uint32x4_t, w12_15: uint32x4_t) -> uint32x4_t {
            let x0 = w12_15.0[2];
            let s1_0 = x0.rotate_right(17) ^ x0.rotate_right(19) ^ (x0 >> 10);
            let o0 = tw0_3.0[0].wrapping_add(w8_11.0[1]).wrapping_add(s1_0);
            let x1 = w12_15.0[3];
            let s1_1 = x1.rotate_right(17) ^ x1.rotate_right(19) ^ (x1 >> 10);
            let o1 = tw0_3.0[1].wrapping_add(w8_11.0[2]).wrapping_add(s1_1);
            let s1_2 = o0.rotate_right(17) ^ o0.rotate_right(19) ^ (o0 >> 10);
            let o2 = tw0_3.0[2].wrapping_add(w8_11.0[3]).wrapping_add(s1_2);
            let s1_3 = o1.rotate_right(17) ^ o1.rotate_right(19) ^ (o1 >> 10);
            let o3 = tw0_3.0[3].wrapping_add(w12_15.0[0]).wrapping_add(s1_3);
            uint32x4_t([o0, o1, o2, o3])
        }
        pub fn vsha512hq_u64(q: uint64x2_t, m: uint64x2_t, n: uint64x2_t) -> uint64x2_t {
            let e0 = n.0[1];
            let s1_0 = e0.rotate_right(14) ^ e0.rotate_right(18) ^ e0.rotate_right(41);
            let ch0 = (e0 & m.0[0]) ^ ((!e0) & m.0[1]);
            let o1 = q.0[1].wrapping_add(s1_0).wrapping_add(ch0);
            let e1 = n.0[0].wrapping_add(o1);
            let s1_1 = e1.rotate_right(14) ^ e1.rotate_right(18) ^ e1.rotate_right(41);
            let ch1 = (e1 & e0) ^ ((!e1) & m.0[0]);
            let o0 = q.0[0].wrapping_add(s1_1).wrapping_add(ch1);
            uint64x2_t([o0, o1])
        }
        pub fn vsha512h2q_u64(q: uint64x2_t, m: uint64x2_t, n: uint64x2_t) -> uint64x2_t {
            let a0 = n.0[0];
            let b0 = n.0[1];
            let c0 = m.0[0];
            let s0_0 = a0.rotate_right(28) ^ a0.rotate_right(34) ^ a0.rotate_right(39);
            let maj0 = (a0 & b0) ^ (a0 & c0) ^ (b0 & c0);
            let o1 = q.0[1].wrapping_add(s0_0).wrapping_add(maj0);
            let a1 = o1;
            let s0_1 = a1.rotate_right(28) ^ a1.rotate_right(34) ^ a1.rotate_right(39);
            let maj1 = (a1 & a0) ^ (a1 & b0) ^ (a0 & b0);
            let o0 = q.0[0].wrapping_add(s0_1).wrapping_add(maj1);
            uint64x2_t([o0, o1])
        }
        pub fn vsha512su0q_u64(w0_1: uint64x2_t, w2_3: uint64x2_t) -> uint64x2_t {
            let x0 = w0_1.0[1];
            let s0_0 = x0.rotate_right(1) ^ x0.rotate_right(8) ^ (x0 >> 7);
            let o0 = w0_1.0[0].wrapping_add(s0_0);
            let x1 = w2_3.0[0];
            let s0_1 = x1.rotate_right(1) ^ x1.rotate_right(8) ^ (x1 >> 7);
            let o1 = w0_1.0[1].wrapping_add(s0_1);
            uint64x2_t([o0, o1])
        }
        pub fn vsha512su1q_u64(tw0_1: uint64x2_t, w14_15: uint64x2_t, w9_10: uint64x2_t) -> uint64x2_t {
            let x0 = w14_15.0[0];
            let s1_0 = x0.rotate_right(19) ^ x0.rotate_right(61) ^ (x0 >> 6);
            let o0 = tw0_1.0[0].wrapping_add(w9_10.0[0]).wrapping_add(s1_0);
            let x1 = w14_15.0[1];
            let s1_1 = x1.rotate_right(19) ^ x1.rotate_right(61) ^ (x1 >> 6);
            let o1 = tw0_1.0[1].wrapping_add(w9_10.0[1]).wrapping_add(s1_1);
            uint64x2_t([o0, o1])
        }
        pub unsafe fn vget_lane_u64(a: uint64x1_t, _lane: i32) -> u64 {
            a.0[0]
        }
        pub unsafe fn vgetq_lane_u64(a: uint64x2_t, lane: i32) -> u64 {
            a.0[(lane & 1) as usize]
        }
        pub unsafe fn vgetq_lane_f32(a: float32x4_t, lane: i32) -> f32 {
            a.0[(lane & 3) as usize]
        }
        pub unsafe fn vget_lane_f32(a: float32x2_t, lane: i32) -> f32 {
            a.0[(lane & 1) as usize]
        }
        pub unsafe fn vdups_laneq_f32(a: float32x4_t, lane: i32) -> f32 {
            a.0[(lane & 3) as usize]
        }
        pub unsafe fn vget_low_f32(a: float32x4_t) -> float32x2_t {
            float32x2_t([a.0[0], a.0[1]])
        }
        pub unsafe fn vget_high_f32(a: float32x4_t) -> float32x2_t {
            float32x2_t([a.0[2], a.0[3]])
        }
        pub unsafe fn vdupq_n_f32(val: f32) -> float32x4_t {
            float32x4_t([val, val, val, val])
        }
        pub unsafe fn vdupq_n_s32(val: i32) -> int32x4_t {
            int32x4_t([val, val, val, val])
        }
        pub unsafe fn vdup_n_s16(val: i16) -> int16x4_t {
            int16x4_t([val, val, val, val])
        }
        pub unsafe fn vdupq_n_s16(val: i16) -> int16x8_t {
            int16x8_t([val, val, val, val, val, val, val, val])
        }
        pub unsafe fn vdup_n_u16(val: u16) -> uint16x4_t {
            uint16x4_t([val, val, val, val])
        }
        pub unsafe fn vld1_s16(ptr: *const i16) -> int16x4_t {
            int16x4_t([*ptr, *ptr.add(1), *ptr.add(2), *ptr.add(3)])
        }
        pub unsafe fn vld1_dup_s16(ptr: *const i16) -> int16x4_t {
            let v = *ptr;
            int16x4_t([v, v, v, v])
        }
        pub unsafe fn vld1q_s32(ptr: *const i32) -> int32x4_t {
            int32x4_t([*ptr, *ptr.add(1), *ptr.add(2), *ptr.add(3)])
        }
        pub unsafe fn vld1q_dup_s32(ptr: *const i32) -> int32x4_t {
            let v = *ptr;
            int32x4_t([v, v, v, v])
        }
        pub unsafe fn vld1q_s32_x2(ptr: *const i32) -> int32x4x2_t {
            int32x4x2_t(vld1q_s32(ptr), vld1q_s32(ptr.add(4)))
        }
        pub unsafe fn vcombine_s16(low: int16x4_t, high: int16x4_t) -> int16x8_t {
            int16x8_t([
                low.0[0], low.0[1], low.0[2], low.0[3], high.0[0], high.0[1], high.0[2], high.0[3],
            ])
        }
        pub unsafe fn vget_low_s16(a: int16x8_t) -> int16x4_t {
            int16x4_t([a.0[0], a.0[1], a.0[2], a.0[3]])
        }
        pub unsafe fn vget_high_s16(a: int16x8_t) -> int16x4_t {
            int16x4_t([a.0[4], a.0[5], a.0[6], a.0[7]])
        }
        pub unsafe fn vadd_s16(a: int16x4_t, b: int16x4_t) -> int16x4_t {
            int16x4_t([
                a.0[0].wrapping_add(b.0[0]),
                a.0[1].wrapping_add(b.0[1]),
                a.0[2].wrapping_add(b.0[2]),
                a.0[3].wrapping_add(b.0[3]),
            ])
        }
        pub unsafe fn vaddq_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t {
            int16x8_t([
                a.0[0].wrapping_add(b.0[0]),
                a.0[1].wrapping_add(b.0[1]),
                a.0[2].wrapping_add(b.0[2]),
                a.0[3].wrapping_add(b.0[3]),
                a.0[4].wrapping_add(b.0[4]),
                a.0[5].wrapping_add(b.0[5]),
                a.0[6].wrapping_add(b.0[6]),
                a.0[7].wrapping_add(b.0[7]),
            ])
        }
        pub unsafe fn vsub_s16(a: int16x4_t, b: int16x4_t) -> int16x4_t {
            int16x4_t([
                a.0[0].wrapping_sub(b.0[0]),
                a.0[1].wrapping_sub(b.0[1]),
                a.0[2].wrapping_sub(b.0[2]),
                a.0[3].wrapping_sub(b.0[3]),
            ])
        }
        pub unsafe fn vsubq_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t {
            int16x8_t([
                a.0[0].wrapping_sub(b.0[0]),
                a.0[1].wrapping_sub(b.0[1]),
                a.0[2].wrapping_sub(b.0[2]),
                a.0[3].wrapping_sub(b.0[3]),
                a.0[4].wrapping_sub(b.0[4]),
                a.0[5].wrapping_sub(b.0[5]),
                a.0[6].wrapping_sub(b.0[6]),
                a.0[7].wrapping_sub(b.0[7]),
            ])
        }
        pub unsafe fn vmax_s16(a: int16x4_t, b: int16x4_t) -> int16x4_t {
            int16x4_t([
                if a.0[0] > b.0[0] { a.0[0] } else { b.0[0] },
                if a.0[1] > b.0[1] { a.0[1] } else { b.0[1] },
                if a.0[2] > b.0[2] { a.0[2] } else { b.0[2] },
                if a.0[3] > b.0[3] { a.0[3] } else { b.0[3] },
            ])
        }
        pub unsafe fn vmin_s16(a: int16x4_t, b: int16x4_t) -> int16x4_t {
            int16x4_t([
                if a.0[0] < b.0[0] { a.0[0] } else { b.0[0] },
                if a.0[1] < b.0[1] { a.0[1] } else { b.0[1] },
                if a.0[2] < b.0[2] { a.0[2] } else { b.0[2] },
                if a.0[3] < b.0[3] { a.0[3] } else { b.0[3] },
            ])
        }
        pub unsafe fn vmin_u16(a: uint16x4_t, b: uint16x4_t) -> uint16x4_t {
            uint16x4_t([
                if a.0[0] < b.0[0] { a.0[0] } else { b.0[0] },
                if a.0[1] < b.0[1] { a.0[1] } else { b.0[1] },
                if a.0[2] < b.0[2] { a.0[2] } else { b.0[2] },
                if a.0[3] < b.0[3] { a.0[3] } else { b.0[3] },
            ])
        }
        pub unsafe fn vmovl_s16(a: int16x4_t) -> int32x4_t {
            int32x4_t([a.0[0] as i32, a.0[1] as i32, a.0[2] as i32, a.0[3] as i32])
        }
        pub unsafe fn vmlal_s16(a: int32x4_t, b: int16x4_t, c: int16x4_t) -> int32x4_t {
            int32x4_t([
                a.0[0].wrapping_add((b.0[0] as i32).wrapping_mul(c.0[0] as i32)),
                a.0[1].wrapping_add((b.0[1] as i32).wrapping_mul(c.0[1] as i32)),
                a.0[2].wrapping_add((b.0[2] as i32).wrapping_mul(c.0[2] as i32)),
                a.0[3].wrapping_add((b.0[3] as i32).wrapping_mul(c.0[3] as i32)),
            ])
        }
        pub unsafe fn vmlal_laneq_s16<const LANE: i32>(a: int32x4_t, b: int16x4_t, c: int16x8_t) -> int32x4_t {
            let cv = c.0[LANE as usize] as i32;
            int32x4_t([
                a.0[0].wrapping_add((b.0[0] as i32).wrapping_mul(cv)),
                a.0[1].wrapping_add((b.0[1] as i32).wrapping_mul(cv)),
                a.0[2].wrapping_add((b.0[2] as i32).wrapping_mul(cv)),
                a.0[3].wrapping_add((b.0[3] as i32).wrapping_mul(cv)),
            ])
        }
        pub unsafe fn vmlal_high_laneq_s16<const LANE: i32>(a: int32x4_t, b: int16x8_t, c: int16x8_t) -> int32x4_t {
            let cv = c.0[LANE as usize] as i32;
            int32x4_t([
                a.0[0].wrapping_add((b.0[4] as i32).wrapping_mul(cv)),
                a.0[1].wrapping_add((b.0[5] as i32).wrapping_mul(cv)),
                a.0[2].wrapping_add((b.0[6] as i32).wrapping_mul(cv)),
                a.0[3].wrapping_add((b.0[7] as i32).wrapping_mul(cv)),
            ])
        }
        pub unsafe fn vminq_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t {
            int16x8_t([
                if a.0[0] < b.0[0] { a.0[0] } else { b.0[0] },
                if a.0[1] < b.0[1] { a.0[1] } else { b.0[1] },
                if a.0[2] < b.0[2] { a.0[2] } else { b.0[2] },
                if a.0[3] < b.0[3] { a.0[3] } else { b.0[3] },
                if a.0[4] < b.0[4] { a.0[4] } else { b.0[4] },
                if a.0[5] < b.0[5] { a.0[5] } else { b.0[5] },
                if a.0[6] < b.0[6] { a.0[6] } else { b.0[6] },
                if a.0[7] < b.0[7] { a.0[7] } else { b.0[7] },
            ])
        }
        pub unsafe fn vmulq_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t {
            int16x8_t([
                a.0[0].wrapping_mul(b.0[0]),
                a.0[1].wrapping_mul(b.0[1]),
                a.0[2].wrapping_mul(b.0[2]),
                a.0[3].wrapping_mul(b.0[3]),
                a.0[4].wrapping_mul(b.0[4]),
                a.0[5].wrapping_mul(b.0[5]),
                a.0[6].wrapping_mul(b.0[6]),
                a.0[7].wrapping_mul(b.0[7]),
            ])
        }
        pub unsafe fn vshrq_n_s16<const N: i32>(a: int16x8_t) -> int16x8_t {
            int16x8_t([
                a.0[0] >> N, a.0[1] >> N, a.0[2] >> N, a.0[3] >> N,
                a.0[4] >> N, a.0[5] >> N, a.0[6] >> N, a.0[7] >> N,
            ])
        }
        pub unsafe fn vzip1q_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t {
            int16x8_t([a.0[0], b.0[0], a.0[1], b.0[1], a.0[2], b.0[2], a.0[3], b.0[3]])
        }
        pub unsafe fn vzip2q_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t {
            int16x8_t([a.0[4], b.0[4], a.0[5], b.0[5], a.0[6], b.0[6], a.0[7], b.0[7]])
        }
        #[derive(Copy, Clone)]
        pub struct int16x8x2_t(pub int16x8_t, pub int16x8_t);
        pub unsafe fn vld1q_s16_x2(ptr: *const i16) -> int16x8x2_t {
            int16x8x2_t(vld1q_s16(ptr), vld1q_s16(ptr.add(8)))
        }
        pub unsafe fn vst1q_s16_x2(ptr: *mut i16, a: int16x8x2_t) {
            vst1q_s16(ptr, a.0);
            vst1q_s16(ptr.add(8), a.1);
        }
        pub unsafe fn vaddq_s32(a: int32x4_t, b: int32x4_t) -> int32x4_t {
            int32x4_t([
                a.0[0].wrapping_add(b.0[0]),
                a.0[1].wrapping_add(b.0[1]),
                a.0[2].wrapping_add(b.0[2]),
                a.0[3].wrapping_add(b.0[3]),
            ])
        }
        pub unsafe fn vsubq_s32(a: int32x4_t, b: int32x4_t) -> int32x4_t {
            int32x4_t([
                a.0[0].wrapping_sub(b.0[0]),
                a.0[1].wrapping_sub(b.0[1]),
                a.0[2].wrapping_sub(b.0[2]),
                a.0[3].wrapping_sub(b.0[3]),
            ])
        }
        pub unsafe fn vmulq_s32(a: int32x4_t, b: int32x4_t) -> int32x4_t {
            int32x4_t([
                a.0[0].wrapping_mul(b.0[0]),
                a.0[1].wrapping_mul(b.0[1]),
                a.0[2].wrapping_mul(b.0[2]),
                a.0[3].wrapping_mul(b.0[3]),
            ])
        }
        pub unsafe fn vmaxvq_u32(a: uint32x4_t) -> u32 {
            let mut m = a.0[0];
            if a.0[1] > m { m = a.0[1]; }
            if a.0[2] > m { m = a.0[2]; }
            if a.0[3] > m { m = a.0[3]; }
            m
        }
        pub unsafe fn vtrn1q_s64(a: int64x2_t, b: int64x2_t) -> int64x2_t {
            int64x2_t([a.0[0], b.0[0]])
        }
        pub unsafe fn vtrn2q_s64(a: int64x2_t, b: int64x2_t) -> int64x2_t {
            int64x2_t([a.0[1], b.0[1]])
        }
        pub unsafe fn vreinterpretq_s64_s32(a: int32x4_t) -> int64x2_t {
            let lo = (a.0[0] as u32 as u64) | ((a.0[1] as u32 as u64) << 32);
            let hi = (a.0[2] as u32 as u64) | ((a.0[3] as u32 as u64) << 32);
            int64x2_t([lo as i64, hi as i64])
        }
        pub unsafe fn vcombine_u8(low: uint8x8_t, high: uint8x8_t) -> uint8x16_t {
            uint8x16_t([
                low.0[0], low.0[1], low.0[2], low.0[3], low.0[4], low.0[5], low.0[6], low.0[7],
                high.0[0], high.0[1], high.0[2], high.0[3], high.0[4], high.0[5], high.0[6], high.0[7],
            ])
        }
        pub unsafe fn vcombine_u16(low: uint16x4_t, high: uint16x4_t) -> uint16x8_t {
            uint16x8_t([
                low.0[0], low.0[1], low.0[2], low.0[3], high.0[0], high.0[1], high.0[2], high.0[3],
            ])
        }
        pub unsafe fn vqmovn_u16(a: uint16x8_t) -> uint8x8_t {
            let sat = |x: u16| -> u8 { if x > 255 { 255 } else { x as u8 } };
            uint8x8_t([
                sat(a.0[0]), sat(a.0[1]), sat(a.0[2]), sat(a.0[3]),
                sat(a.0[4]), sat(a.0[5]), sat(a.0[6]), sat(a.0[7]),
            ])
        }
        pub unsafe fn vqmovun_s32(a: int32x4_t) -> uint16x4_t {
            let sat = |x: i32| -> u16 {
                if x <= 0 { 0 } else if x >= 65535 { 65535 } else { x as u16 }
            };
            uint16x4_t([sat(a.0[0]), sat(a.0[1]), sat(a.0[2]), sat(a.0[3])])
        }
        pub unsafe fn vcvtq_f32_s32(a: int32x4_t) -> float32x4_t {
            float32x4_t([a.0[0] as f32, a.0[1] as f32, a.0[2] as f32, a.0[3] as f32])
        }
        pub unsafe fn vcvtaq_u32_f32(a: float32x4_t) -> uint32x4_t {
            let cvt = |x: f32| -> u32 {
                if x != x || x <= 0.0 {
                    0
                } else if x >= 4294967295.0 {
                    u32::MAX
                } else {
                    (x + 0.5) as u32
                }
            };
            uint32x4_t([cvt(a.0[0]), cvt(a.0[1]), cvt(a.0[2]), cvt(a.0[3])])
        }
        pub unsafe fn vqrdmulh_s16(a: int16x4_t, b: int16x4_t) -> int16x4_t {
            let lane = |x: i16, y: i16| -> i16 {
                let p = 2i64 * (x as i64) * (y as i64) + (1i64 << 15);
                let r = p >> 16;
                if r > 32767 { 32767 } else if r < -32768 { -32768 } else { r as i16 }
            };
            int16x4_t([
                lane(a.0[0], b.0[0]),
                lane(a.0[1], b.0[1]),
                lane(a.0[2], b.0[2]),
                lane(a.0[3], b.0[3]),
            ])
        }
        pub unsafe fn vqrdmulhq_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t {
            let lane = |x: i16, y: i16| -> i16 {
                let p = 2i64 * (x as i64) * (y as i64) + (1i64 << 15);
                let r = p >> 16;
                if r > 32767 { 32767 } else if r < -32768 { -32768 } else { r as i16 }
            };
            int16x8_t([
                lane(a.0[0], b.0[0]),
                lane(a.0[1], b.0[1]),
                lane(a.0[2], b.0[2]),
                lane(a.0[3], b.0[3]),
                lane(a.0[4], b.0[4]),
                lane(a.0[5], b.0[5]),
                lane(a.0[6], b.0[6]),
                lane(a.0[7], b.0[7]),
            ])
        }
        pub unsafe fn vqrdmulhq_s32(a: int32x4_t, b: int32x4_t) -> int32x4_t {
            let lane = |x: i32, y: i32| -> i32 {
                let p = 2i64 * (x as i64) * (y as i64) + (1i64 << 31);
                let r = p >> 32;
                if r > 2147483647 { 2147483647 } else if r < -2147483648 { -2147483648 } else { r as i32 }
            };
            int32x4_t([
                lane(a.0[0], b.0[0]),
                lane(a.0[1], b.0[1]),
                lane(a.0[2], b.0[2]),
                lane(a.0[3], b.0[3]),
            ])
        }
        pub unsafe fn vqrdmlahq_s32(a: int32x4_t, b: int32x4_t, c: int32x4_t) -> int32x4_t {
            let lane = |x: i32, y: i32, z: i32| -> i32 {
                let acc = ((x as i128) << 32) + 2i128 * (y as i128) * (z as i128) + (1i128 << 31);
                let r = acc >> 32;
                if r > 2147483647 { 2147483647 } else if r < -2147483648 { -2147483648 } else { r as i32 }
            };
            int32x4_t([
                lane(a.0[0], b.0[0], c.0[0]),
                lane(a.0[1], b.0[1], c.0[1]),
                lane(a.0[2], b.0[2], c.0[2]),
                lane(a.0[3], b.0[3], c.0[3]),
            ])
        }
        pub unsafe fn vorrq_s32(a: int32x4_t, b: int32x4_t) -> int32x4_t {
            int32x4_t([
                a.0[0] | b.0[0],
                a.0[1] | b.0[1],
                a.0[2] | b.0[2],
                a.0[3] | b.0[3],
            ])
        }
        pub unsafe fn vtrnq_s32(a: int32x4_t, b: int32x4_t) -> int32x4x2_t {
            int32x4x2_t(
                int32x4_t([a.0[0], b.0[0], a.0[2], b.0[2]]),
                int32x4_t([a.0[1], b.0[1], a.0[3], b.0[3]]),
            )
        }
        pub unsafe fn vminq_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t {
            let lane = |x: f32, y: f32| -> f32 {
                if x != x || y != y {
                    x + y
                } else if x < y {
                    x
                } else {
                    y
                }
            };
            float32x4_t([
                lane(a.0[0], b.0[0]),
                lane(a.0[1], b.0[1]),
                lane(a.0[2], b.0[2]),
                lane(a.0[3], b.0[3]),
            ])
        }
        pub unsafe fn vst3q_u8(ptr: *mut u8, val: uint8x16x3_t) {
            let mut i: usize = 0;
            while i < 16 {
                *ptr.add(i * 3) = val.0.0[i];
                *ptr.add(i * 3 + 1) = val.1.0[i];
                *ptr.add(i * 3 + 2) = val.2.0[i];
                i += 1;
            }
        }
        pub unsafe fn vst4q_u8(ptr: *mut u8, val: uint8x16x4_t) {
            let mut i: usize = 0;
            while i < 16 {
                *ptr.add(i * 4) = val.0.0[i];
                *ptr.add(i * 4 + 1) = val.1.0[i];
                *ptr.add(i * 4 + 2) = val.2.0[i];
                *ptr.add(i * 4 + 3) = val.3.0[i];
                i += 1;
            }
        }
        pub unsafe fn vqrdmlah_s16(a: int16x4_t, b: int16x4_t, c: int16x4_t) -> int16x4_t {
            let lane = |x: i16, y: i16, z: i16| -> i16 {
                let acc = ((x as i64) << 16) + 2i64 * (y as i64) * (z as i64) + (1i64 << 15);
                let r = acc >> 16;
                if r > 32767 { 32767 } else if r < -32768 { -32768 } else { r as i16 }
            };
            int16x4_t([
                lane(a.0[0], b.0[0], c.0[0]),
                lane(a.0[1], b.0[1], c.0[1]),
                lane(a.0[2], b.0[2], c.0[2]),
                lane(a.0[3], b.0[3], c.0[3]),
            ])
        }
        pub unsafe fn vqrdmlahq_s16(a: int16x8_t, b: int16x8_t, c: int16x8_t) -> int16x8_t {
            let lane = |x: i16, y: i16, z: i16| -> i16 {
                let acc = ((x as i64) << 16) + 2i64 * (y as i64) * (z as i64) + (1i64 << 15);
                let r = acc >> 16;
                if r > 32767 { 32767 } else if r < -32768 { -32768 } else { r as i16 }
            };
            int16x8_t([
                lane(a.0[0], b.0[0], c.0[0]),
                lane(a.0[1], b.0[1], c.0[1]),
                lane(a.0[2], b.0[2], c.0[2]),
                lane(a.0[3], b.0[3], c.0[3]),
                lane(a.0[4], b.0[4], c.0[4]),
                lane(a.0[5], b.0[5], c.0[5]),
                lane(a.0[6], b.0[6], c.0[6]),
                lane(a.0[7], b.0[7], c.0[7]),
            ])
        }
        pub unsafe fn vqrdmlsh_s16(a: int16x4_t, b: int16x4_t, c: int16x4_t) -> int16x4_t {
            let lane = |x: i16, y: i16, z: i16| -> i16 {
                let acc = ((x as i64) << 16) - 2i64 * (y as i64) * (z as i64) + (1i64 << 15);
                let r = acc >> 16;
                if r > 32767 { 32767 } else if r < -32768 { -32768 } else { r as i16 }
            };
            int16x4_t([
                lane(a.0[0], b.0[0], c.0[0]),
                lane(a.0[1], b.0[1], c.0[1]),
                lane(a.0[2], b.0[2], c.0[2]),
                lane(a.0[3], b.0[3], c.0[3]),
            ])
        }
        pub unsafe fn vqrdmlshq_s16(a: int16x8_t, b: int16x8_t, c: int16x8_t) -> int16x8_t {
            let lane = |x: i16, y: i16, z: i16| -> i16 {
                let acc = ((x as i64) << 16) - 2i64 * (y as i64) * (z as i64) + (1i64 << 15);
                let r = acc >> 16;
                if r > 32767 { 32767 } else if r < -32768 { -32768 } else { r as i16 }
            };
            int16x8_t([
                lane(a.0[0], b.0[0], c.0[0]),
                lane(a.0[1], b.0[1], c.0[1]),
                lane(a.0[2], b.0[2], c.0[2]),
                lane(a.0[3], b.0[3], c.0[3]),
                lane(a.0[4], b.0[4], c.0[4]),
                lane(a.0[5], b.0[5], c.0[5]),
                lane(a.0[6], b.0[6], c.0[6]),
                lane(a.0[7], b.0[7], c.0[7]),
            ])
        }
        pub unsafe fn vdupq_lane_f32(a: float32x2_t, lane: i32) -> float32x4_t {
            let v = a.0[(lane & 1) as usize];
            float32x4_t([v, v, v, v])
        }
        pub unsafe fn vcreate_s16(a: u64) -> int16x4_t {
            int16x4_t([
                (a & 0xffff) as i16,
                ((a >> 16) & 0xffff) as i16,
                ((a >> 32) & 0xffff) as i16,
                ((a >> 48) & 0xffff) as i16,
            ])
        }
        pub unsafe fn vget_lane_s16<const LANE: i32>(a: int16x4_t) -> i16 {
            a.0[(LANE & 3) as usize]
        }
        pub unsafe fn vget_lane_u16<const LANE: i32>(a: uint16x4_t) -> u16 {
            a.0[(LANE & 3) as usize]
        }
        pub unsafe fn vld1q_s16(ptr: *const i16) -> int16x8_t {
            int16x8_t([
                *ptr,
                *ptr.add(1),
                *ptr.add(2),
                *ptr.add(3),
                *ptr.add(4),
                *ptr.add(5),
                *ptr.add(6),
                *ptr.add(7),
            ])
        }
        pub unsafe fn vst1q_s16(ptr: *mut i16, a: int16x8_t) {
            let mut i: usize = 0;
            while i < 8 {
                *ptr.add(i) = a.0[i];
                i += 1;
            }
        }
        pub unsafe fn vmaxq_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t {
            int16x8_t([
                if a.0[0] > b.0[0] { a.0[0] } else { b.0[0] },
                if a.0[1] > b.0[1] { a.0[1] } else { b.0[1] },
                if a.0[2] > b.0[2] { a.0[2] } else { b.0[2] },
                if a.0[3] > b.0[3] { a.0[3] } else { b.0[3] },
                if a.0[4] > b.0[4] { a.0[4] } else { b.0[4] },
                if a.0[5] > b.0[5] { a.0[5] } else { b.0[5] },
                if a.0[6] > b.0[6] { a.0[6] } else { b.0[6] },
                if a.0[7] > b.0[7] { a.0[7] } else { b.0[7] },
            ])
        }
        pub unsafe fn vqmovn_s32(a: int32x4_t) -> int16x4_t {
            let sat = |x: i32| -> i16 {
                if x > 32767 { 32767 } else if x < -32768 { -32768 } else { x as i16 }
            };
            int16x4_t([sat(a.0[0]), sat(a.0[1]), sat(a.0[2]), sat(a.0[3])])
        }
        pub unsafe fn vqshrun_n_s32<const N: i32>(a: int32x4_t) -> uint16x4_t {
            let sat = |x: i32| -> u16 {
                let s = x >> N;
                if s <= 0 { 0 } else if s >= 65535 { 65535 } else { s as u16 }
            };
            uint16x4_t([sat(a.0[0]), sat(a.0[1]), sat(a.0[2]), sat(a.0[3])])
        }
        pub unsafe fn vreinterpretq_s32_s64(a: int64x2_t) -> int32x4_t {
            let mut out = [0i32; 4];
            crate::ptr::copy_nonoverlapping(
                a.0.as_ptr() as *const u8,
                out.as_mut_ptr() as *mut u8,
                16,
            );
            int32x4_t(out)
        }
        pub unsafe fn vreinterpretq_u32_s32(a: int32x4_t) -> uint32x4_t {
            uint32x4_t([a.0[0] as u32, a.0[1] as u32, a.0[2] as u32, a.0[3] as u32])
        }
        pub unsafe fn vsubq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t {
            uint32x4_t([
                a.0[0].wrapping_sub(b.0[0]),
                a.0[1].wrapping_sub(b.0[1]),
                a.0[2].wrapping_sub(b.0[2]),
                a.0[3].wrapping_sub(b.0[3]),
            ])
        }
        pub unsafe fn vqsubq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t {
            uint32x4_t([
                a.0[0].saturating_sub(b.0[0]),
                a.0[1].saturating_sub(b.0[1]),
                a.0[2].saturating_sub(b.0[2]),
                a.0[3].saturating_sub(b.0[3]),
            ])
        }
        pub unsafe fn vminq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t {
            uint32x4_t([
                if a.0[0] < b.0[0] { a.0[0] } else { b.0[0] },
                if a.0[1] < b.0[1] { a.0[1] } else { b.0[1] },
                if a.0[2] < b.0[2] { a.0[2] } else { b.0[2] },
                if a.0[3] < b.0[3] { a.0[3] } else { b.0[3] },
            ])
        }
        pub unsafe fn vorr_u32(a: uint32x2_t, b: uint32x2_t) -> uint32x2_t {
            uint32x2_t([a.0[0] | b.0[0], a.0[1] | b.0[1]])
        }
        pub unsafe fn vdup_lane_u32(a: uint32x2_t, lane: i32) -> uint32x2_t {
            let v = a.0[lane as usize];
            uint32x2_t([v, v])
        }
        pub unsafe fn vshrq_n_s32<const N: i32>(a: int32x4_t) -> int32x4_t {
            int32x4_t([a.0[0] >> N, a.0[1] >> N, a.0[2] >> N, a.0[3] >> N])
        }
        pub unsafe fn vtstq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t {
            uint32x4_t([
                if (a.0[0] & b.0[0]) != 0 { u32::MAX } else { 0 },
                if (a.0[1] & b.0[1]) != 0 { u32::MAX } else { 0 },
                if (a.0[2] & b.0[2]) != 0 { u32::MAX } else { 0 },
                if (a.0[3] & b.0[3]) != 0 { u32::MAX } else { 0 },
            ])
        }
        pub unsafe fn vld1q_s8(ptr: *const i8) -> int8x16_t {
            let mut out = [0i8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = *ptr.add(i);
                i += 1;
            }
            int8x16_t(out)
        }
        pub unsafe fn vpaddq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = a.0[2 * i].wrapping_add(a.0[2 * i + 1]);
                out[8 + i] = b.0[2 * i].wrapping_add(b.0[2 * i + 1]);
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vtstq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = if (a.0[i] & b.0[i]) != 0 { 0xff } else { 0 };
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vdupq_laneq_f32(a: float32x4_t, lane: i32) -> float32x4_t {
            let v = a.0[(lane & 3) as usize];
            float32x4_t([v, v, v, v])
        }
        pub unsafe fn vld1q_f32(ptr: *const f32) -> float32x4_t {
            float32x4_t([*ptr, *ptr.add(1), *ptr.add(2), *ptr.add(3)])
        }
        pub unsafe fn vld1q_dup_f32(ptr: *const f32) -> float32x4_t {
            let v = *ptr;
            float32x4_t([v, v, v, v])
        }
        pub unsafe fn vst1q_f32(ptr: *mut f32, a: float32x4_t) {
            *ptr = a.0[0];
            *ptr.add(1) = a.0[1];
            *ptr.add(2) = a.0[2];
            *ptr.add(3) = a.0[3];
        }
        pub unsafe fn vsetq_lane_f32(val: f32, mut a: float32x4_t, lane: i32) -> float32x4_t {
            a.0[(lane & 3) as usize] = val;
            a
        }
        pub unsafe fn vsetq_lane_u32(val: u32, mut a: uint32x4_t, lane: i32) -> uint32x4_t {
            a.0[(lane & 3) as usize] = val;
            a
        }
        pub unsafe fn vsetq_lane_u64(val: u64, mut a: uint64x2_t, lane: i32) -> uint64x2_t {
            a.0[(lane & 1) as usize] = val;
            a
        }
        pub unsafe fn vabsq_f32(a: float32x4_t) -> float32x4_t {
            float32x4_t([a.0[0].abs(), a.0[1].abs(), a.0[2].abs(), a.0[3].abs()])
        }
        pub unsafe fn vnegq_f32(a: float32x4_t) -> float32x4_t {
            float32x4_t([-a.0[0], -a.0[1], -a.0[2], -a.0[3]])
        }
        pub unsafe fn vaddq_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t {
            float32x4_t([
                a.0[0] + b.0[0],
                a.0[1] + b.0[1],
                a.0[2] + b.0[2],
                a.0[3] + b.0[3],
            ])
        }
        pub unsafe fn vaddvq_f32(a: float32x4_t) -> f32 {
            a.0[0] + a.0[1] + a.0[2] + a.0[3]
        }
        pub unsafe fn vsubq_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t {
            float32x4_t([
                a.0[0] - b.0[0],
                a.0[1] - b.0[1],
                a.0[2] - b.0[2],
                a.0[3] - b.0[3],
            ])
        }
        pub unsafe fn vsub_f32(a: float32x2_t, b: float32x2_t) -> float32x2_t {
            float32x2_t([a.0[0] - b.0[0], a.0[1] - b.0[1]])
        }
        pub unsafe fn vmulq_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t {
            float32x4_t([
                a.0[0] * b.0[0],
                a.0[1] * b.0[1],
                a.0[2] * b.0[2],
                a.0[3] * b.0[3],
            ])
        }
        pub unsafe fn vmulq_n_f32(a: float32x4_t, b: f32) -> float32x4_t {
            float32x4_t([a.0[0] * b, a.0[1] * b, a.0[2] * b, a.0[3] * b])
        }
        pub unsafe fn vmul_lane_f32(a: float32x2_t, b: float32x2_t, lane: i32) -> float32x2_t {
            let s = b.0[(lane & 1) as usize];
            float32x2_t([a.0[0] * s, a.0[1] * s])
        }
        pub unsafe fn vmuls_laneq_f32(a: f32, b: float32x4_t, lane: i32) -> f32 {
            a * b.0[(lane & 3) as usize]
        }
        pub unsafe fn vdivq_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t {
            float32x4_t([
                a.0[0] / b.0[0],
                a.0[1] / b.0[1],
                a.0[2] / b.0[2],
                a.0[3] / b.0[3],
            ])
        }
        pub unsafe fn vfmaq_f32(a: float32x4_t, b: float32x4_t, c: float32x4_t) -> float32x4_t {
            float32x4_t([
                a.0[0] + b.0[0] * c.0[0],
                a.0[1] + b.0[1] * c.0[1],
                a.0[2] + b.0[2] * c.0[2],
                a.0[3] + b.0[3] * c.0[3],
            ])
        }
        pub unsafe fn vfmaq_lane_f32(
            a: float32x4_t,
            b: float32x4_t,
            c: float32x2_t,
            lane: i32,
        ) -> float32x4_t {
            let s = c.0[(lane & 1) as usize];
            float32x4_t([
                a.0[0] + b.0[0] * s,
                a.0[1] + b.0[1] * s,
                a.0[2] + b.0[2] * s,
                a.0[3] + b.0[3] * s,
            ])
        }
        pub unsafe fn vfmsq_f32(a: float32x4_t, b: float32x4_t, c: float32x4_t) -> float32x4_t {
            float32x4_t([
                a.0[0] - b.0[0] * c.0[0],
                a.0[1] - b.0[1] * c.0[1],
                a.0[2] - b.0[2] * c.0[2],
                a.0[3] - b.0[3] * c.0[3],
            ])
        }
        pub unsafe fn vandq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t {
            uint32x4_t([
                a.0[0] & b.0[0],
                a.0[1] & b.0[1],
                a.0[2] & b.0[2],
                a.0[3] & b.0[3],
            ])
        }
        pub unsafe fn vorrq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t {
            uint32x4_t([
                a.0[0] | b.0[0],
                a.0[1] | b.0[1],
                a.0[2] | b.0[2],
                a.0[3] | b.0[3],
            ])
        }
        pub unsafe fn veorq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t {
            uint32x4_t([
                a.0[0] ^ b.0[0],
                a.0[1] ^ b.0[1],
                a.0[2] ^ b.0[2],
                a.0[3] ^ b.0[3],
            ])
        }
        pub unsafe fn vmvnq_u32(a: uint32x4_t) -> uint32x4_t {
            uint32x4_t([!a.0[0], !a.0[1], !a.0[2], !a.0[3]])
        }
        pub unsafe fn vceqq_f32(a: float32x4_t, b: float32x4_t) -> uint32x4_t {
            uint32x4_t([
                if a.0[0] == b.0[0] { 0xFFFF_FFFF } else { 0 },
                if a.0[1] == b.0[1] { 0xFFFF_FFFF } else { 0 },
                if a.0[2] == b.0[2] { 0xFFFF_FFFF } else { 0 },
                if a.0[3] == b.0[3] { 0xFFFF_FFFF } else { 0 },
            ])
        }
        pub unsafe fn vcgeq_f32(a: float32x4_t, b: float32x4_t) -> uint32x4_t {
            uint32x4_t([
                if a.0[0] >= b.0[0] { 0xFFFF_FFFF } else { 0 },
                if a.0[1] >= b.0[1] { 0xFFFF_FFFF } else { 0 },
                if a.0[2] >= b.0[2] { 0xFFFF_FFFF } else { 0 },
                if a.0[3] >= b.0[3] { 0xFFFF_FFFF } else { 0 },
            ])
        }
        pub unsafe fn vcgtq_f32(a: float32x4_t, b: float32x4_t) -> uint32x4_t {
            uint32x4_t([
                if a.0[0] > b.0[0] { 0xFFFF_FFFF } else { 0 },
                if a.0[1] > b.0[1] { 0xFFFF_FFFF } else { 0 },
                if a.0[2] > b.0[2] { 0xFFFF_FFFF } else { 0 },
                if a.0[3] > b.0[3] { 0xFFFF_FFFF } else { 0 },
            ])
        }
        pub unsafe fn vcleq_f32(a: float32x4_t, b: float32x4_t) -> uint32x4_t {
            uint32x4_t([
                if a.0[0] <= b.0[0] { 0xFFFF_FFFF } else { 0 },
                if a.0[1] <= b.0[1] { 0xFFFF_FFFF } else { 0 },
                if a.0[2] <= b.0[2] { 0xFFFF_FFFF } else { 0 },
                if a.0[3] <= b.0[3] { 0xFFFF_FFFF } else { 0 },
            ])
        }
        pub unsafe fn vcltq_f32(a: float32x4_t, b: float32x4_t) -> uint32x4_t {
            uint32x4_t([
                if a.0[0] < b.0[0] { 0xFFFF_FFFF } else { 0 },
                if a.0[1] < b.0[1] { 0xFFFF_FFFF } else { 0 },
                if a.0[2] < b.0[2] { 0xFFFF_FFFF } else { 0 },
                if a.0[3] < b.0[3] { 0xFFFF_FFFF } else { 0 },
            ])
        }
        pub unsafe fn vcltq_s32(a: int32x4_t, b: int32x4_t) -> uint32x4_t {
            uint32x4_t([
                if a.0[0] < b.0[0] { 0xFFFF_FFFF } else { 0 },
                if a.0[1] < b.0[1] { 0xFFFF_FFFF } else { 0 },
                if a.0[2] < b.0[2] { 0xFFFF_FFFF } else { 0 },
                if a.0[3] < b.0[3] { 0xFFFF_FFFF } else { 0 },
            ])
        }
        pub unsafe fn vbslq_f32(mask: uint32x4_t, a: float32x4_t, b: float32x4_t) -> float32x4_t {
            float32x4_t([
                f32::from_bits((a.0[0].to_bits() & mask.0[0]) | (b.0[0].to_bits() & !mask.0[0])),
                f32::from_bits((a.0[1].to_bits() & mask.0[1]) | (b.0[1].to_bits() & !mask.0[1])),
                f32::from_bits((a.0[2].to_bits() & mask.0[2]) | (b.0[2].to_bits() & !mask.0[2])),
                f32::from_bits((a.0[3].to_bits() & mask.0[3]) | (b.0[3].to_bits() & !mask.0[3])),
            ])
        }
        pub unsafe fn vreinterpretq_u32_f32(a: float32x4_t) -> uint32x4_t {
            uint32x4_t([
                a.0[0].to_bits(),
                a.0[1].to_bits(),
                a.0[2].to_bits(),
                a.0[3].to_bits(),
            ])
        }
        pub unsafe fn vreinterpretq_s32_f32(a: float32x4_t) -> int32x4_t {
            int32x4_t([
                a.0[0].to_bits() as i32,
                a.0[1].to_bits() as i32,
                a.0[2].to_bits() as i32,
                a.0[3].to_bits() as i32,
            ])
        }
        pub unsafe fn vreinterpretq_f32_u32(a: uint32x4_t) -> float32x4_t {
            float32x4_t([
                f32::from_bits(a.0[0]),
                f32::from_bits(a.0[1]),
                f32::from_bits(a.0[2]),
                f32::from_bits(a.0[3]),
            ])
        }
        pub unsafe fn vreinterpretq_u64_f32(a: float32x4_t) -> uint64x2_t {
            uint64x2_t([
                (a.0[0].to_bits() as u64) | ((a.0[1].to_bits() as u64) << 32),
                (a.0[2].to_bits() as u64) | ((a.0[3].to_bits() as u64) << 32),
            ])
        }
        pub unsafe fn vreinterpretq_f32_u64(a: uint64x2_t) -> float32x4_t {
            float32x4_t([
                f32::from_bits(a.0[0] as u32),
                f32::from_bits((a.0[0] >> 32) as u32),
                f32::from_bits(a.0[1] as u32),
                f32::from_bits((a.0[1] >> 32) as u32),
            ])
        }
        pub unsafe fn vextq_f32(a: float32x4_t, b: float32x4_t, n: i32) -> float32x4_t {
            let all = [a.0[0], a.0[1], a.0[2], a.0[3], b.0[0], b.0[1], b.0[2], b.0[3]];
            let k = (n & 3) as usize;
            float32x4_t([all[k], all[k + 1], all[k + 2], all[k + 3]])
        }
        pub unsafe fn vextq_u32(a: uint32x4_t, b: uint32x4_t, n: i32) -> uint32x4_t {
            let all = [a.0[0], a.0[1], a.0[2], a.0[3], b.0[0], b.0[1], b.0[2], b.0[3]];
            let k = (n & 3) as usize;
            uint32x4_t([all[k], all[k + 1], all[k + 2], all[k + 3]])
        }
        pub unsafe fn vrev64q_f32(a: float32x4_t) -> float32x4_t {
            float32x4_t([a.0[1], a.0[0], a.0[3], a.0[2]])
        }
        pub unsafe fn vtrn1q_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t {
            float32x4_t([a.0[0], b.0[0], a.0[2], b.0[2]])
        }
        pub unsafe fn vtrn2q_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t {
            float32x4_t([a.0[1], b.0[1], a.0[3], b.0[3]])
        }
        pub unsafe fn vuzp1q_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t {
            float32x4_t([a.0[0], a.0[2], b.0[0], b.0[2]])
        }
        pub unsafe fn vuzp2q_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t {
            float32x4_t([a.0[1], a.0[3], b.0[1], b.0[3]])
        }
        pub unsafe fn vzip1q_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t {
            float32x4_t([a.0[0], b.0[0], a.0[1], b.0[1]])
        }
        pub unsafe fn vzip2q_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t {
            float32x4_t([a.0[2], b.0[2], a.0[3], b.0[3]])
        }
        pub unsafe fn vzip2q_u64(a: uint64x2_t, b: uint64x2_t) -> uint64x2_t {
            uint64x2_t([a.0[1], b.0[1]])
        }
        #[inline]
        fn __f32_round_ties_even(x: f32) -> f32 {
            let f = x.floor();
            let diff = x - f;
            if diff < 0.5 {
                f
            } else if diff > 0.5 {
                f + 1.0
            } else if (f * 0.5).trunc() * 2.0 == f {
                f
            } else {
                f + 1.0
            }
        }
        pub unsafe fn vrndaq_f32(a: float32x4_t) -> float32x4_t {
            float32x4_t([a.0[0].round(), a.0[1].round(), a.0[2].round(), a.0[3].round()])
        }
        pub unsafe fn vrndmq_f32(a: float32x4_t) -> float32x4_t {
            float32x4_t([a.0[0].floor(), a.0[1].floor(), a.0[2].floor(), a.0[3].floor()])
        }
        pub unsafe fn vrndnq_f32(a: float32x4_t) -> float32x4_t {
            float32x4_t([
                __f32_round_ties_even(a.0[0]),
                __f32_round_ties_even(a.0[1]),
                __f32_round_ties_even(a.0[2]),
                __f32_round_ties_even(a.0[3]),
            ])
        }
        pub unsafe fn vrndpq_f32(a: float32x4_t) -> float32x4_t {
            float32x4_t([a.0[0].ceil(), a.0[1].ceil(), a.0[2].ceil(), a.0[3].ceil()])
        }
        pub unsafe fn vrndq_f32(a: float32x4_t) -> float32x4_t {
            float32x4_t([a.0[0].trunc(), a.0[1].trunc(), a.0[2].trunc(), a.0[3].trunc()])
        }
        pub unsafe fn vreinterpret_s32_u32(a: uint32x2_t) -> int32x2_t {
            crate::mem::transmute::<uint32x2_t, int32x2_t>(a)
        }
        pub unsafe fn vreinterpret_s32_u64(a: uint64x1_t) -> int32x2_t {
            crate::mem::transmute::<uint64x1_t, int32x2_t>(a)
        }
        pub unsafe fn vreinterpret_u16_s32(a: int32x2_t) -> uint16x4_t {
            crate::mem::transmute::<int32x2_t, uint16x4_t>(a)
        }
        pub unsafe fn vreinterpret_u32_s32(a: int32x2_t) -> uint32x2_t {
            crate::mem::transmute::<int32x2_t, uint32x2_t>(a)
        }
        pub unsafe fn vreinterpretq_s16_s32(a: int32x4_t) -> int16x8_t {
            crate::mem::transmute::<int32x4_t, int16x8_t>(a)
        }
        pub unsafe fn vreinterpretq_s32_u32(a: uint32x4_t) -> int32x4_t {
            crate::mem::transmute::<uint32x4_t, int32x4_t>(a)
        }
        pub unsafe fn vreinterpretq_s8_u8(a: uint8x16_t) -> int8x16_t {
            crate::mem::transmute::<uint8x16_t, int8x16_t>(a)
        }
        pub unsafe fn vreinterpretq_u16_s8(a: int8x16_t) -> uint16x8_t {
            crate::mem::transmute::<int8x16_t, uint16x8_t>(a)
        }
        pub unsafe fn vreinterpretq_u16_u32(a: uint32x4_t) -> uint16x8_t {
            crate::mem::transmute::<uint32x4_t, uint16x8_t>(a)
        }
        pub unsafe fn vreinterpretq_u32_u16(a: uint16x8_t) -> uint32x4_t {
            crate::mem::transmute::<uint16x8_t, uint32x4_t>(a)
        }
        pub unsafe fn vreinterpretq_u32_u64(a: uint64x2_t) -> uint32x4_t {
            crate::mem::transmute::<uint64x2_t, uint32x4_t>(a)
        }
        pub unsafe fn vreinterpretq_u64_u32(a: uint32x4_t) -> uint64x2_t {
            crate::mem::transmute::<uint32x4_t, uint64x2_t>(a)
        }
        pub unsafe fn vreinterpretq_u8_s16(a: int16x8_t) -> uint8x16_t {
            crate::mem::transmute::<int16x8_t, uint8x16_t>(a)
        }
        pub unsafe fn vreinterpretq_u8_u16(a: uint16x8_t) -> uint8x16_t {
            crate::mem::transmute::<uint16x8_t, uint8x16_t>(a)
        }
        pub unsafe fn vreinterpretq_u8_u32(a: uint32x4_t) -> uint8x16_t {
            crate::mem::transmute::<uint32x4_t, uint8x16_t>(a)
        }
        pub unsafe fn vreinterpretq_u8_u64(a: uint64x2_t) -> uint8x16_t {
            crate::mem::transmute::<uint64x2_t, uint8x16_t>(a)
        }
        pub unsafe fn vld1_u16(ptr: *const u16) -> uint16x4_t {
            uint16x4_t([*ptr, *ptr.add(1), *ptr.add(2), *ptr.add(3)])
        }
        pub unsafe fn vst1q_u8(ptr: *mut u8, a: uint8x16_t) {
            let mut i: usize = 0;
            while i < 16 {
                *ptr.add(i) = a.0[i];
                i += 1;
            }
        }
        pub unsafe fn vdup_n_s32(val: i32) -> int32x2_t {
            int32x2_t([val, val])
        }
        pub unsafe fn vdup_n_u32(val: u32) -> uint32x2_t {
            uint32x2_t([val, val])
        }
        pub unsafe fn vdupq_n_s8(val: i8) -> int8x16_t {
            int8x16_t([val; 16])
        }
        pub unsafe fn vdupq_n_u16(val: u16) -> uint16x8_t {
            uint16x8_t([val; 8])
        }
        pub unsafe fn vdupq_n_u64(val: u64) -> uint64x2_t {
            uint64x2_t([val, val])
        }
        pub unsafe fn vcreate_u64(a: u64) -> uint64x1_t {
            uint64x1_t([a])
        }
        pub unsafe fn vcombine_s32(a: int32x2_t, b: int32x2_t) -> int32x4_t {
            int32x4_t([a.0[0], a.0[1], b.0[0], b.0[1]])
        }
        pub unsafe fn vget_low_u8(a: uint8x16_t) -> uint8x8_t {
            uint8x8_t([a.0[0], a.0[1], a.0[2], a.0[3], a.0[4], a.0[5], a.0[6], a.0[7]])
        }
        pub unsafe fn vget_high_u8(a: uint8x16_t) -> uint8x8_t {
            uint8x8_t([a.0[8], a.0[9], a.0[10], a.0[11], a.0[12], a.0[13], a.0[14], a.0[15]])
        }
        pub unsafe fn vget_low_u16(a: uint16x8_t) -> uint16x4_t {
            uint16x4_t([a.0[0], a.0[1], a.0[2], a.0[3]])
        }
        pub unsafe fn vget_high_u16(a: uint16x8_t) -> uint16x4_t {
            uint16x4_t([a.0[4], a.0[5], a.0[6], a.0[7]])
        }
        pub unsafe fn vget_low_u32(a: uint32x4_t) -> uint32x2_t {
            uint32x2_t([a.0[0], a.0[1]])
        }
        pub unsafe fn vget_high_u32(a: uint32x4_t) -> uint32x2_t {
            uint32x2_t([a.0[2], a.0[3]])
        }
        pub unsafe fn vget_lane_u32(a: uint32x2_t, lane: i32) -> u32 {
            a.0[(lane & 1) as usize]
        }
        pub unsafe fn vgetq_lane_u8(a: uint8x16_t, lane: i32) -> u8 {
            a.0[(lane & 15) as usize]
        }
        pub unsafe fn vaddq_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t {
            let mut out = [0u16; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = a.0[i].wrapping_add(b.0[i]);
                i += 1;
            }
            uint16x8_t(out)
        }
        pub unsafe fn vaddvq_u32(a: uint32x4_t) -> u32 {
            a.0[0].wrapping_add(a.0[1]).wrapping_add(a.0[2]).wrapping_add(a.0[3])
        }
        pub unsafe fn vaddw_u8(a: uint16x8_t, b: uint8x8_t) -> uint16x8_t {
            let mut out = [0u16; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = a.0[i].wrapping_add(b.0[i] as u16);
                i += 1;
            }
            uint16x8_t(out)
        }
        pub unsafe fn vaddw_high_u8(a: uint16x8_t, b: uint8x16_t) -> uint16x8_t {
            let mut out = [0u16; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = a.0[i].wrapping_add(b.0[i + 8] as u16);
                i += 1;
            }
            uint16x8_t(out)
        }
        pub unsafe fn vcgtzq_s8(a: int8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = if a.0[i] > 0 { 0xFF } else { 0 };
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vextq_u8(a: uint8x16_t, b: uint8x16_t, n: i32) -> uint8x16_t {
            let k = (n & 15) as usize;
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                let idx = k + i;
                out[i] = if idx < 16 { a.0[idx] } else { b.0[idx - 16] };
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vmaxvq_u8(a: uint8x16_t) -> u8 {
            let mut m = a.0[0];
            let mut i: usize = 1;
            while i < 16 {
                if a.0[i] > m {
                    m = a.0[i];
                }
                i += 1;
            }
            m
        }
        pub unsafe fn vrev32q_u16(a: uint16x8_t) -> uint16x8_t {
            uint16x8_t([a.0[1], a.0[0], a.0[3], a.0[2], a.0[5], a.0[4], a.0[7], a.0[6]])
        }
        pub unsafe fn vpadd_u32(a: uint32x2_t, b: uint32x2_t) -> uint32x2_t {
            uint32x2_t([a.0[0].wrapping_add(a.0[1]), b.0[0].wrapping_add(b.0[1])])
        }
        pub unsafe fn vpaddlq_u8(a: uint8x16_t) -> uint16x8_t {
            let mut out = [0u16; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = (a.0[i * 2] as u16).wrapping_add(a.0[i * 2 + 1] as u16);
                i += 1;
            }
            uint16x8_t(out)
        }
        pub unsafe fn vpadalq_u8(a: uint16x8_t, b: uint8x16_t) -> uint16x8_t {
            let mut out = [0u16; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = a.0[i]
                    .wrapping_add(b.0[i * 2] as u16)
                    .wrapping_add(b.0[i * 2 + 1] as u16);
                i += 1;
            }
            uint16x8_t(out)
        }
        pub unsafe fn vpadalq_u16(a: uint32x4_t, b: uint16x8_t) -> uint32x4_t {
            let mut out = [0u32; 4];
            let mut i: usize = 0;
            while i < 4 {
                out[i] = a.0[i]
                    .wrapping_add(b.0[i * 2] as u32)
                    .wrapping_add(b.0[i * 2 + 1] as u32);
                i += 1;
            }
            uint32x4_t(out)
        }
        pub unsafe fn vmlal_u16(a: uint32x4_t, b: uint16x4_t, c: uint16x4_t) -> uint32x4_t {
            uint32x4_t([
                a.0[0].wrapping_add((b.0[0] as u32).wrapping_mul(c.0[0] as u32)),
                a.0[1].wrapping_add((b.0[1] as u32).wrapping_mul(c.0[1] as u32)),
                a.0[2].wrapping_add((b.0[2] as u32).wrapping_mul(c.0[2] as u32)),
                a.0[3].wrapping_add((b.0[3] as u32).wrapping_mul(c.0[3] as u32)),
            ])
        }
        pub unsafe fn vmlal_high_u16(a: uint32x4_t, b: uint16x8_t, c: uint16x8_t) -> uint32x4_t {
            uint32x4_t([
                a.0[0].wrapping_add((b.0[4] as u32).wrapping_mul(c.0[4] as u32)),
                a.0[1].wrapping_add((b.0[5] as u32).wrapping_mul(c.0[5] as u32)),
                a.0[2].wrapping_add((b.0[6] as u32).wrapping_mul(c.0[6] as u32)),
                a.0[3].wrapping_add((b.0[7] as u32).wrapping_mul(c.0[7] as u32)),
            ])
        }
        pub unsafe fn vmla_n_s32(a: int32x2_t, b: int32x2_t, n: i32) -> int32x2_t {
            int32x2_t([
                a.0[0].wrapping_add(b.0[0].wrapping_mul(n)),
                a.0[1].wrapping_add(b.0[1].wrapping_mul(n)),
            ])
        }
        pub unsafe fn vmlaq_n_s16(a: int16x8_t, b: int16x8_t, n: i16) -> int16x8_t {
            let mut out = [0i16; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = a.0[i].wrapping_add(b.0[i].wrapping_mul(n));
                i += 1;
            }
            int16x8_t(out)
        }
        pub unsafe fn vmlaq_n_s32(a: int32x4_t, b: int32x4_t, n: i32) -> int32x4_t {
            int32x4_t([
                a.0[0].wrapping_add(b.0[0].wrapping_mul(n)),
                a.0[1].wrapping_add(b.0[1].wrapping_mul(n)),
                a.0[2].wrapping_add(b.0[2].wrapping_mul(n)),
                a.0[3].wrapping_add(b.0[3].wrapping_mul(n)),
            ])
        }
        #[inline]
        fn __sqdmulh_i16(a: i16, b: i16) -> i16 {
            if a == i16::MIN && b == i16::MIN {
                i16::MAX
            } else {
                (((a as i32) * (b as i32)) >> 15) as i16
            }
        }
        #[inline]
        fn __sqdmulh_i32(a: i32, b: i32) -> i32 {
            if a == i32::MIN && b == i32::MIN {
                i32::MAX
            } else {
                (((a as i64) * (b as i64)) >> 31) as i32
            }
        }
        pub unsafe fn vqdmulh_n_s32(a: int32x2_t, n: i32) -> int32x2_t {
            int32x2_t([__sqdmulh_i32(a.0[0], n), __sqdmulh_i32(a.0[1], n)])
        }
        pub unsafe fn vqdmulhq_n_s16(a: int16x8_t, n: i16) -> int16x8_t {
            let mut out = [0i16; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = __sqdmulh_i16(a.0[i], n);
                i += 1;
            }
            int16x8_t(out)
        }
        pub unsafe fn vqdmulhq_n_s32(a: int32x4_t, n: i32) -> int32x4_t {
            int32x4_t([
                __sqdmulh_i32(a.0[0], n),
                __sqdmulh_i32(a.0[1], n),
                __sqdmulh_i32(a.0[2], n),
                __sqdmulh_i32(a.0[3], n),
            ])
        }
        pub unsafe fn vshll_n_u16(a: uint16x4_t, n: i32) -> uint32x4_t {
            let s = n as u32;
            uint32x4_t([
                (a.0[0] as u32) << s,
                (a.0[1] as u32) << s,
                (a.0[2] as u32) << s,
                (a.0[3] as u32) << s,
            ])
        }
        pub unsafe fn vshlq_n_u32(a: uint32x4_t, n: i32) -> uint32x4_t {
            let s = n as u32;
            uint32x4_t([a.0[0] << s, a.0[1] << s, a.0[2] << s, a.0[3] << s])
        }
        pub unsafe fn vshr_n_u32(a: uint32x2_t, n: i32) -> uint32x2_t {
            if n >= 32 {
                uint32x2_t([0, 0])
            } else {
                let s = n as u32;
                uint32x2_t([a.0[0] >> s, a.0[1] >> s])
            }
        }
        pub unsafe fn vshrq_n_u32(a: uint32x4_t, n: i32) -> uint32x4_t {
            if n >= 32 {
                uint32x4_t([0, 0, 0, 0])
            } else {
                let s = n as u32;
                uint32x4_t([a.0[0] >> s, a.0[1] >> s, a.0[2] >> s, a.0[3] >> s])
            }
        }
        pub unsafe fn vmovq_n_u8(val: u8) -> uint8x16_t {
            uint8x16_t([val; 16])
        }
        pub unsafe fn veorq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = a.0[i] ^ b.0[i];
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vcgtq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = if a.0[i] > b.0[i] { 0xFF } else { 0 };
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vqsubq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = a.0[i].saturating_sub(b.0[i]);
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vceqzq_u8(a: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = if a.0[i] == 0 { 0xFF } else { 0 };
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vaddq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = a.0[i].wrapping_add(b.0[i]);
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vsubq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = a.0[i].wrapping_sub(b.0[i]);
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vaddlvq_u8(a: uint8x16_t) -> u16 {
            let mut sum: u16 = 0;
            let mut i: usize = 0;
            while i < 16 {
                sum = sum.wrapping_add(a.0[i] as u16);
                i += 1;
            }
            sum
        }
        pub unsafe fn vcgtq_s8(a: int8x16_t, b: int8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = if a.0[i] > b.0[i] { 0xFF } else { 0 };
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vcltq_s8(a: int8x16_t, b: int8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = if a.0[i] < b.0[i] { 0xFF } else { 0 };
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vcltq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = if a.0[i] < b.0[i] { 0xFF } else { 0 };
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vcgeq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = if a.0[i] >= b.0[i] { 0xFF } else { 0 };
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vbslq_u8(mask: uint8x16_t, a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = (a.0[i] & mask.0[i]) | (b.0[i] & !mask.0[i]);
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vbslq_s8(mask: uint8x16_t, a: int8x16_t, b: int8x16_t) -> int8x16_t {
            let mut out = [0i8; 16];
            let mut i: usize = 0;
            while i < 16 {
                let m = mask.0[i];
                out[i] = (((a.0[i] as u8) & m) | ((b.0[i] as u8) & !m)) as i8;
                i += 1;
            }
            int8x16_t(out)
        }
        pub unsafe fn vbslq_u16(mask: uint16x8_t, a: uint16x8_t, b: uint16x8_t) -> uint16x8_t {
            let mut out = [0u16; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = (a.0[i] & mask.0[i]) | (b.0[i] & !mask.0[i]);
                i += 1;
            }
            uint16x8_t(out)
        }
        pub unsafe fn vbslq_u32(mask: uint32x4_t, a: uint32x4_t, b: uint32x4_t) -> uint32x4_t {
            let mut out = [0u32; 4];
            let mut i: usize = 0;
            while i < 4 {
                out[i] = (a.0[i] & mask.0[i]) | (b.0[i] & !mask.0[i]);
                i += 1;
            }
            uint32x4_t(out)
        }
        pub unsafe fn vbslq_u64(mask: uint64x2_t, a: uint64x2_t, b: uint64x2_t) -> uint64x2_t {
            let mut out = [0u64; 2];
            let mut i: usize = 0;
            while i < 2 {
                out[i] = (a.0[i] & mask.0[i]) | (b.0[i] & !mask.0[i]);
                i += 1;
            }
            uint64x2_t(out)
        }
        pub unsafe fn vminvq_u8(a: uint8x16_t) -> u8 {
            let mut m = a.0[0];
            let mut i: usize = 1;
            while i < 16 {
                if a.0[i] < m {
                    m = a.0[i];
                }
                i += 1;
            }
            m
        }
        pub unsafe fn vminvq_u32(a: uint32x4_t) -> u32 {
            let mut m = a.0[0];
            let mut i: usize = 1;
            while i < 4 {
                if a.0[i] < m {
                    m = a.0[i];
                }
                i += 1;
            }
            m
        }
        pub unsafe fn vcleq_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t {
            let mut out = [0u16; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = if a.0[i] <= b.0[i] { 0xFFFFu16 } else { 0u16 };
                i += 1;
            }
            uint16x8_t(out)
        }
        pub unsafe fn vqaddq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = a.0[i].saturating_add(b.0[i]);
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vcvtnq_s32_f32(a: float32x4_t) -> int32x4_t {
            let mut out = [0i32; 4];
            let mut i: usize = 0;
            while i < 4 {
                let x = a.0[i];
                out[i] = if x != x {
                    0
                } else if x >= 2147483647.5f32 {
                    i32::MAX
                } else if x <= -2147483648.0f32 {
                    i32::MIN
                } else {
                    let f = x.floor();
                    let d = x - f;
                    let r = if d > 0.5f32 {
                        f + 1.0f32
                    } else if d < 0.5f32 {
                        f
                    } else {
                        let fi = f as i64;
                        if (fi & 1) == 0 { f } else { f + 1.0f32 }
                    };
                    r as i32
                };
                i += 1;
            }
            int32x4_t(out)
        }
        pub unsafe fn vrecpeq_f32(a: float32x4_t) -> float32x4_t {
            let mut out = [0.0f32; 4];
            let mut i: usize = 0;
            while i < 4 {
                out[i] = 1.0f32 / a.0[i];
                i += 1;
            }
            float32x4_t(out)
        }
        pub unsafe fn vrsqrteq_f32(a: float32x4_t) -> float32x4_t {
            let mut out = [0.0f32; 4];
            let mut i: usize = 0;
            while i < 4 {
                out[i] = 1.0f32 / a.0[i].sqrt();
                i += 1;
            }
            float32x4_t(out)
        }
        pub unsafe fn vrecpsq_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t {
            let mut out = [0.0f32; 4];
            let mut i: usize = 0;
            while i < 4 {
                out[i] = 2.0f32 - a.0[i] * b.0[i];
                i += 1;
            }
            float32x4_t(out)
        }
        pub unsafe fn vrsqrtsq_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t {
            let mut out = [0.0f32; 4];
            let mut i: usize = 0;
            while i < 4 {
                out[i] = (3.0f32 - a.0[i] * b.0[i]) * 0.5f32;
                i += 1;
            }
            float32x4_t(out)
        }
        pub unsafe fn vmvnq_u16(a: uint16x8_t) -> uint16x8_t {
            let mut out = [0u16; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = !a.0[i];
                i += 1;
            }
            uint16x8_t(out)
        }
        pub unsafe fn vbslq_s32(mask: uint32x4_t, a: int32x4_t, b: int32x4_t) -> int32x4_t {
            let mut out = [0i32; 4];
            let mut i: usize = 0;
            while i < 4 {
                let m = mask.0[i];
                out[i] = (((a.0[i] as u32) & m) | ((b.0[i] as u32) & !m)) as i32;
                i += 1;
            }
            int32x4_t(out)
        }
        pub unsafe fn vceqq_s32(a: int32x4_t, b: int32x4_t) -> uint32x4_t {
            let mut out = [0u32; 4];
            let mut i: usize = 0;
            while i < 4 {
                out[i] = if a.0[i] == b.0[i] { 0xFFFF_FFFFu32 } else { 0u32 };
                i += 1;
            }
            uint32x4_t(out)
        }
        pub unsafe fn vcgtq_s32(a: int32x4_t, b: int32x4_t) -> uint32x4_t {
            let mut out = [0u32; 4];
            let mut i: usize = 0;
            while i < 4 {
                out[i] = if a.0[i] > b.0[i] { 0xFFFF_FFFFu32 } else { 0u32 };
                i += 1;
            }
            uint32x4_t(out)
        }
        pub unsafe fn vceqq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t {
            let mut out = [0u32; 4];
            let mut i: usize = 0;
            while i < 4 {
                out[i] = if a.0[i] == b.0[i] { 0xFFFF_FFFFu32 } else { 0u32 };
                i += 1;
            }
            uint32x4_t(out)
        }
        pub unsafe fn vshrq_n_u16<const N: i32>(a: uint16x8_t) -> uint16x8_t {
            let mut out = [0u16; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = if N >= 16 { 0u16 } else { a.0[i] >> (N as u32) };
                i += 1;
            }
            uint16x8_t(out)
        }
        pub unsafe fn vshlq_n_u16<const N: i32>(a: uint16x8_t) -> uint16x8_t {
            let mut out = [0u16; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = if N >= 16 { 0u16 } else { a.0[i] << (N as u32) };
                i += 1;
            }
            uint16x8_t(out)
        }
        pub unsafe fn vzip1q_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 8 {
                out[i * 2] = a.0[i];
                out[i * 2 + 1] = b.0[i];
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vzip2q_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 8 {
                out[i * 2] = a.0[i + 8];
                out[i * 2 + 1] = b.0[i + 8];
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vsetq_lane_u8(val: u8, mut a: uint8x16_t, lane: i32) -> uint8x16_t {
            a.0[(lane & 15) as usize] = val;
            a
        }
        pub unsafe fn vandq_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t {
            let mut out = [0u16; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = a.0[i] & b.0[i];
                i += 1;
            }
            uint16x8_t(out)
        }
        pub unsafe fn vorrq_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t {
            let mut out = [0u16; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = a.0[i] | b.0[i];
                i += 1;
            }
            uint16x8_t(out)
        }
        pub unsafe fn vsubq_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t {
            let mut out = [0u16; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = a.0[i].wrapping_sub(b.0[i]);
                i += 1;
            }
            uint16x8_t(out)
        }
        pub unsafe fn vmulq_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t {
            let mut out = [0u16; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = a.0[i].wrapping_mul(b.0[i]);
                i += 1;
            }
            uint16x8_t(out)
        }
        pub unsafe fn vmaxq_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t {
            let mut out = [0u16; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = if a.0[i] > b.0[i] { a.0[i] } else { b.0[i] };
                i += 1;
            }
            uint16x8_t(out)
        }
        pub unsafe fn vminq_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t {
            let mut out = [0u16; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = if a.0[i] < b.0[i] { a.0[i] } else { b.0[i] };
                i += 1;
            }
            uint16x8_t(out)
        }
        pub unsafe fn vmaxq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = if a.0[i] > b.0[i] { a.0[i] } else { b.0[i] };
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vminq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = if a.0[i] < b.0[i] { a.0[i] } else { b.0[i] };
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vmaxq_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t {
            let mut out = [0.0f32; 4];
            let mut i: usize = 0;
            while i < 4 {
                out[i] = if a.0[i] > b.0[i] { a.0[i] } else { b.0[i] };
                i += 1;
            }
            float32x4_t(out)
        }
        pub unsafe fn vsqrtq_f32(a: float32x4_t) -> float32x4_t {
            let mut out = [0.0f32; 4];
            let mut i: usize = 0;
            while i < 4 {
                out[i] = a.0[i].sqrt();
                i += 1;
            }
            float32x4_t(out)
        }
        pub unsafe fn vcvtq_s32_f32(a: float32x4_t) -> int32x4_t {
            let mut out = [0i32; 4];
            let mut i: usize = 0;
            while i < 4 {
                out[i] = a.0[i] as i32;
                i += 1;
            }
            int32x4_t(out)
        }
        pub unsafe fn vreinterpretq_s16_u16(a: uint16x8_t) -> int16x8_t {
            let mut out = [0i16; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = a.0[i] as i16;
                i += 1;
            }
            int16x8_t(out)
        }
        pub unsafe fn vreinterpretq_u16_s16(a: int16x8_t) -> uint16x8_t {
            let mut out = [0u16; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = a.0[i] as u16;
                i += 1;
            }
            uint16x8_t(out)
        }
        pub unsafe fn vzip1q_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t {
            uint32x4_t([a.0[0], b.0[0], a.0[1], b.0[1]])
        }
        pub unsafe fn vzip2q_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t {
            uint32x4_t([a.0[2], b.0[2], a.0[3], b.0[3]])
        }
    }
    pub mod x86_64 {
        pub use crate::__arch_x86::*;
    }
    pub mod x86 {
        pub use crate::__arch_x86::*;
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
    pub fn make_ascii_lowercase(&mut self) {
        let len = self.len();
        let ptr = self.as_ptr() as *mut u8;
        let mut i: usize = 0;
        while i < len {
            unsafe {
                let b = *ptr.add(i);
                if b >= b'A' && b <= b'Z' {
                    *ptr.add(i) = b + 32;
                }
            }
            i += 1;
        }
    }
    pub fn make_ascii_uppercase(&mut self) {
        let len = self.len();
        let ptr = self.as_ptr() as *mut u8;
        let mut i: usize = 0;
        while i < len {
            unsafe {
                let b = *ptr.add(i);
                if b >= b'a' && b <= b'z' {
                    *ptr.add(i) = b - 32;
                }
            }
            i += 1;
        }
    }
}

macro_rules! impl_uint_ext {
    ($t:ty, $s:ty, $bits:expr, $bytes:expr) => {
        impl $t {
            pub const fn wrapping_div(self, rhs: $t) -> $t {
                self / rhs
            }
            pub const fn wrapping_rem(self, rhs: $t) -> $t {
                self % rhs
            }
            pub const fn wrapping_add_signed(self, rhs: $s) -> $t {
                self.wrapping_add(rhs as $t)
            }
            pub const fn checked_add_signed(self, rhs: $s) -> crate::option::Option<$t> {
                let (res, overflowed) = self.overflowing_add(rhs as $t);
                if overflowed == (rhs < 0) {
                    crate::option::Option::Some(res)
                } else {
                    crate::option::Option::None
                }
            }
            pub const fn saturating_add_signed(self, rhs: $s) -> $t {
                match self.checked_add_signed(rhs) {
                    crate::option::Option::Some(v) => v,
                    crate::option::Option::None => if rhs < 0 { 0 } else { <$t>::MAX },
                }
            }
            pub const fn overflowing_add_signed(self, rhs: $s) -> ($t, bool) {
                let (res, overflowed) = self.overflowing_add(rhs as $t);
                (res, overflowed != (rhs < 0))
            }
            pub const fn strict_add_signed(self, rhs: $s) -> $t {
                match self.checked_add_signed(rhs) {
                    crate::option::Option::Some(v) => v,
                    crate::option::Option::None => panic!("attempt to add with overflow"),
                }
            }
            pub const fn wrapping_sub_signed(self, rhs: $s) -> $t {
                self.wrapping_sub(rhs as $t)
            }
            pub const fn checked_sub_signed(self, rhs: $s) -> crate::option::Option<$t> {
                let (res, overflowed) = self.overflowing_sub(rhs as $t);
                if overflowed == (rhs < 0) {
                    crate::option::Option::Some(res)
                } else {
                    crate::option::Option::None
                }
            }
            pub const fn overflowing_sub_signed(self, rhs: $s) -> ($t, bool) {
                let (res, overflowed) = self.overflowing_sub(rhs as $t);
                (res, overflowed != (rhs < 0))
            }
            pub const fn saturating_sub_signed(self, rhs: $s) -> $t {
                match self.checked_sub_signed(rhs) {
                    crate::option::Option::Some(v) => v,
                    crate::option::Option::None => if rhs < 0 { <$t>::MAX } else { 0 },
                }
            }
            pub const fn strict_sub_signed(self, rhs: $s) -> $t {
                match self.checked_sub_signed(rhs) {
                    crate::option::Option::Some(v) => v,
                    crate::option::Option::None => panic!("attempt to subtract with overflow"),
                }
            }
            pub const fn next_multiple_of(self, rhs: $t) -> $t {
                let r = self % rhs;
                if r == 0 { self } else { self + (rhs - r) }
            }
            pub const fn checked_next_multiple_of(self, rhs: $t) -> crate::option::Option<$t> {
                if rhs == 0 {
                    return crate::option::Option::None;
                }
                let r = self % rhs;
                if r == 0 {
                    crate::option::Option::Some(self)
                } else {
                    self.checked_add(rhs - r)
                }
            }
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
            pub const fn saturating_div(self, rhs: $t) -> $t {
                self / rhs
            }
            pub const fn midpoint(self, rhs: $t) -> $t {
                ((self ^ rhs) >> 1) + (self & rhs)
            }
            pub const fn overflowing_add(self, rhs: $t) -> ($t, bool) {
                let r = self.wrapping_add(rhs);
                (r, r < self)
            }
            pub const fn overflowing_sub(self, rhs: $t) -> ($t, bool) {
                let r = self.wrapping_sub(rhs);
                (r, self < rhs)
            }
            pub const fn carrying_add(self, rhs: $t, carry: bool) -> ($t, bool) {
                let (a, b) = self.overflowing_add(rhs);
                let (c, d) = a.overflowing_add(carry as $t);
                (c, b | d)
            }
            pub const fn borrowing_sub(self, rhs: $t, borrow: bool) -> ($t, bool) {
                let (a, b) = self.overflowing_sub(rhs);
                let (c, d) = a.overflowing_sub(borrow as $t);
                (c, b | d)
            }
            pub const fn overflowing_mul(self, rhs: $t) -> ($t, bool) {
                let r = self.wrapping_mul(rhs);
                let ov = self != 0 && rhs != 0 && (self > (<$t>::MAX / rhs));
                (r, ov)
            }
            pub const fn overflowing_div(self, rhs: $t) -> ($t, bool) {
                (self / rhs, false)
            }
            pub const fn overflowing_rem(self, rhs: $t) -> ($t, bool) {
                (self % rhs, false)
            }
            pub const fn overflowing_div_euclid(self, rhs: $t) -> ($t, bool) {
                (self / rhs, false)
            }
            pub const fn overflowing_rem_euclid(self, rhs: $t) -> ($t, bool) {
                (self % rhs, false)
            }
            pub const fn overflowing_neg(self) -> ($t, bool) {
                (self.wrapping_neg(), self != 0)
            }
            pub const fn overflowing_shl(self, rhs: u32) -> ($t, bool) {
                (self.wrapping_shl(rhs), rhs >= <$t>::BITS)
            }
            pub const fn overflowing_shr(self, rhs: u32) -> ($t, bool) {
                (self.wrapping_shr(rhs), rhs >= <$t>::BITS)
            }
            pub const fn unbounded_shl(self, rhs: u32) -> $t {
                if rhs < <$t>::BITS { self << rhs } else { 0 }
            }
            pub const fn unbounded_shr(self, rhs: u32) -> $t {
                if rhs < <$t>::BITS { self >> rhs } else { 0 }
            }
            pub const fn pow(self, mut exp: u32) -> $t {
                let mut base = self;
                let mut acc: $t = 1;
                while exp > 0 {
                    if (exp & 1) == 1 {
                        acc = acc.wrapping_mul(base);
                    }
                    exp >>= 1;
                    if exp > 0 {
                        base = base.wrapping_mul(base);
                    }
                }
                acc
            }
            pub const fn wrapping_pow(self, exp: u32) -> $t {
                self.pow(exp)
            }
            pub const fn checked_pow(self, mut exp: u32) -> crate::option::Option<$t> {
                let mut base = self;
                let mut acc: $t = 1;
                while exp > 0 {
                    if (exp & 1) == 1 {
                        match acc.checked_mul(base) {
                            crate::option::Option::Some(v) => acc = v,
                            crate::option::Option::None => return crate::option::Option::None,
                        }
                    }
                    exp >>= 1;
                    if exp > 0 {
                        match base.checked_mul(base) {
                            crate::option::Option::Some(v) => base = v,
                            crate::option::Option::None => return crate::option::Option::None,
                        }
                    }
                }
                crate::option::Option::Some(acc)
            }
            pub const fn saturating_pow(self, exp: u32) -> $t {
                match self.checked_pow(exp) {
                    crate::option::Option::Some(v) => v,
                    crate::option::Option::None => <$t>::MAX,
                }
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
            pub const fn wrapping_div_euclid(self, rhs: $t) -> $t {
                self / rhs
            }
            pub const fn wrapping_rem_euclid(self, rhs: $t) -> $t {
                self % rhs
            }
            pub const fn checked_div_euclid(self, rhs: $t) -> crate::option::Option<$t> {
                if rhs == 0 {
                    crate::option::Option::None
                } else {
                    crate::option::Option::Some(self / rhs)
                }
            }
            pub const fn checked_rem_euclid(self, rhs: $t) -> crate::option::Option<$t> {
                if rhs == 0 {
                    crate::option::Option::None
                } else {
                    crate::option::Option::Some(self % rhs)
                }
            }
            pub const fn is_power_of_two(self) -> bool {
                self != 0 && (self & (self - 1)) == 0
            }
            pub const fn is_multiple_of(self, rhs: $t) -> bool {
                if rhs == 0 {
                    self == 0
                } else {
                    (self % rhs) == 0
                }
            }
            pub const fn next_power_of_two(self) -> $t {
                if self <= 1 {
                    1
                } else {
                    let shift = ($bits as u32) - (self - 1).leading_zeros();
                    (1 as $t) << shift
                }
            }
            pub const fn checked_next_power_of_two(self) -> crate::option::Option<$t> {
                if self <= 1 {
                    crate::option::Option::Some(1)
                } else {
                    let shift = ($bits as u32) - (self - 1).leading_zeros();
                    if shift >= ($bits as u32) {
                        crate::option::Option::None
                    } else {
                        crate::option::Option::Some((1 as $t) << shift)
                    }
                }
            }
            pub const fn to_le(self) -> $t { self }
            pub const fn from_le(x: $t) -> $t { x }
            pub const fn to_be(self) -> $t { self.swap_bytes() }
            pub const fn from_be(x: $t) -> $t { x.swap_bytes() }
            #[inline]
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
            #[inline]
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
            #[inline]
            pub const fn from_ne_bytes(bytes: [u8; $bytes]) -> $t {
                Self::from_le_bytes(bytes)
            }
            #[inline]
            pub const fn cast_signed(self) -> $s {
                self as $s
            }
            pub const fn ilog2(self) -> u32 {
                (($bits as u32) - 1) - self.leading_zeros()
            }
            pub const fn ilog10(self) -> u32 {
                let mut v = self;
                let mut n: u32 = 0;
                while v >= 10 {
                    v /= 10;
                    n += 1;
                }
                n
            }
            pub const fn ilog(self, base: $t) -> u32 {
                let mut v = self;
                let mut n: u32 = 0;
                while v >= base {
                    v /= base;
                    n += 1;
                }
                n
            }
            pub const fn checked_ilog2(self) -> crate::option::Option<u32> {
                if self == 0 {
                    crate::option::Option::None
                } else {
                    crate::option::Option::Some(self.ilog2())
                }
            }
            pub const fn checked_ilog10(self) -> crate::option::Option<u32> {
                if self == 0 {
                    crate::option::Option::None
                } else {
                    crate::option::Option::Some(self.ilog10())
                }
            }
            pub const fn checked_ilog(self, base: $t) -> crate::option::Option<u32> {
                if self == 0 || base < 2 {
                    crate::option::Option::None
                } else {
                    crate::option::Option::Some(self.ilog(base))
                }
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
            pub const fn isolate_lowest_one(self) -> $t {
                self & self.wrapping_neg()
            }
            pub const fn highest_one(self) -> crate::option::Option<u32> {
                if self == 0 {
                    crate::option::Option::None
                } else {
                    crate::option::Option::Some((($bits as u32) - 1) - self.leading_zeros())
                }
            }
            pub const fn lowest_one(self) -> crate::option::Option<u32> {
                if self == 0 {
                    crate::option::Option::None
                } else {
                    crate::option::Option::Some(self.trailing_zeros())
                }
            }
            pub const fn abs_diff(self, other: $t) -> $t {
                if self >= other { self - other } else { other - self }
            }
            pub const fn reverse_bits(self) -> $t {
                let mut x = self;
                let mut out: $t = 0;
                let mut i: u32 = 0;
                while i < ($bits as u32) {
                    out = (out << 1) | (x & 1);
                    x >>= 1;
                    i += 1;
                }
                out
            }
        }
    };
}

impl_uint_ext!(u8, i8, 8, 1);
impl_uint_ext!(u16, i16, 16, 2);
impl_uint_ext!(u32, i32, 32, 4);
impl_uint_ext!(u64, i64, 64, 8);
impl_uint_ext!(usize, isize, 64, 8);
impl_uint_ext!(u128, i128, 128, 16);

macro_rules! impl_sint_ext {
    ($t:ty, $u:ty, $bits:expr, $bytes:expr) => {
        impl $t {
            pub const fn abs_diff(self, other: $t) -> $u {
                if self >= other {
                    (self as $u).wrapping_sub(other as $u)
                } else {
                    (other as $u).wrapping_sub(self as $u)
                }
            }
            pub const fn wrapping_div(self, rhs: $t) -> $t {
                if self == <$t>::MIN && rhs == -1 { self } else { self / rhs }
            }
            pub const fn wrapping_rem(self, rhs: $t) -> $t {
                if self == <$t>::MIN && rhs == -1 { 0 } else { self % rhs }
            }
            pub const fn wrapping_add_unsigned(self, rhs: $u) -> $t {
                self.wrapping_add(rhs as $t)
            }
            pub const fn wrapping_sub_unsigned(self, rhs: $u) -> $t {
                self.wrapping_sub(rhs as $t)
            }
            pub const fn checked_add_unsigned(self, rhs: $u) -> crate::option::Option<$t> {
                let res = self.wrapping_add(rhs as $t);
                if res >= self {
                    crate::option::Option::Some(res)
                } else {
                    crate::option::Option::None
                }
            }
            pub const fn checked_sub_unsigned(self, rhs: $u) -> crate::option::Option<$t> {
                let res = self.wrapping_sub(rhs as $t);
                if res <= self {
                    crate::option::Option::Some(res)
                } else {
                    crate::option::Option::None
                }
            }
            pub const fn saturating_add_unsigned(self, rhs: $u) -> $t {
                match self.checked_add_unsigned(rhs) {
                    crate::option::Option::Some(v) => v,
                    crate::option::Option::None => <$t>::MAX,
                }
            }
            pub const fn saturating_sub_unsigned(self, rhs: $u) -> $t {
                match self.checked_sub_unsigned(rhs) {
                    crate::option::Option::Some(v) => v,
                    crate::option::Option::None => <$t>::MIN,
                }
            }
            pub const fn strict_add_unsigned(self, rhs: $u) -> $t {
                match self.checked_add_unsigned(rhs) {
                    crate::option::Option::Some(v) => v,
                    crate::option::Option::None => panic!("attempt to add with overflow"),
                }
            }
            pub const fn strict_sub_unsigned(self, rhs: $u) -> $t {
                match self.checked_sub_unsigned(rhs) {
                    crate::option::Option::Some(v) => v,
                    crate::option::Option::None => panic!("attempt to subtract with overflow"),
                }
            }
            pub const fn next_multiple_of(self, rhs: $t) -> $t {
                let r = self % rhs;
                if r == 0 {
                    self
                } else if (r > 0 && rhs > 0) || (r < 0 && rhs < 0) {
                    self + (rhs - r)
                } else {
                    self - r
                }
            }
            pub const fn checked_next_multiple_of(self, rhs: $t) -> crate::option::Option<$t> {
                if rhs == 0 {
                    return crate::option::Option::None;
                }
                let r = self.wrapping_rem(rhs);
                if r == 0 {
                    crate::option::Option::Some(self)
                } else if (r > 0 && rhs > 0) || (r < 0 && rhs < 0) {
                    self.checked_add(rhs - r)
                } else {
                    self.checked_sub(r)
                }
            }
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
            pub const fn carrying_add(self, rhs: $t, carry: bool) -> ($t, bool) {
                let (a, b) = self.overflowing_add(rhs);
                let (c, d) = a.overflowing_add(carry as $t);
                (c, b != d)
            }
            pub const fn borrowing_sub(self, rhs: $t, borrow: bool) -> ($t, bool) {
                let (a, b) = self.overflowing_sub(rhs);
                let (c, d) = a.overflowing_sub(borrow as $t);
                (c, b != d)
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
            pub const fn overflowing_div(self, rhs: $t) -> ($t, bool) {
                if self == <$t>::MIN && rhs == -1 {
                    (<$t>::MIN, true)
                } else {
                    (self / rhs, false)
                }
            }
            pub const fn overflowing_rem(self, rhs: $t) -> ($t, bool) {
                if self == <$t>::MIN && rhs == -1 {
                    (0, true)
                } else {
                    (self % rhs, false)
                }
            }
            pub const fn overflowing_div_euclid(self, rhs: $t) -> ($t, bool) {
                if self == <$t>::MIN && rhs == -1 {
                    (<$t>::MIN, true)
                } else {
                    (self.div_euclid(rhs), false)
                }
            }
            pub const fn overflowing_rem_euclid(self, rhs: $t) -> ($t, bool) {
                if self == <$t>::MIN && rhs == -1 {
                    (0, true)
                } else {
                    (self.rem_euclid(rhs), false)
                }
            }
            pub const fn overflowing_neg(self) -> ($t, bool) {
                (self.wrapping_neg(), self == <$t>::MIN)
            }
            pub const fn overflowing_shl(self, rhs: u32) -> ($t, bool) {
                (self.wrapping_shl(rhs), rhs >= <$t>::BITS)
            }
            pub const fn overflowing_shr(self, rhs: u32) -> ($t, bool) {
                (self.wrapping_shr(rhs), rhs >= <$t>::BITS)
            }
            pub const fn unbounded_shl(self, rhs: u32) -> $t {
                if rhs < <$t>::BITS { self << rhs } else { 0 }
            }
            pub const fn unbounded_shr(self, rhs: u32) -> $t {
                if rhs < <$t>::BITS { self >> rhs } else if self < 0 { -1 } else { 0 }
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
            pub const fn saturating_div(self, rhs: $t) -> $t {
                if self == <$t>::MIN && rhs == -1 { <$t>::MAX } else { self / rhs }
            }
            pub const fn midpoint(self, rhs: $t) -> $t {
                let mut t = ((self ^ rhs) >> 1) + (self & rhs);
                if t < 0 && ((self ^ rhs) & 1) != 0 {
                    t += 1;
                }
                t
            }
            pub const fn pow(self, mut exp: u32) -> $t {
                let mut base = self;
                let mut acc: $t = 1;
                while exp > 0 {
                    if (exp & 1) == 1 {
                        acc = acc.wrapping_mul(base);
                    }
                    exp >>= 1;
                    if exp > 0 {
                        base = base.wrapping_mul(base);
                    }
                }
                acc
            }
            pub const fn wrapping_pow(self, exp: u32) -> $t {
                self.pow(exp)
            }
            pub const fn checked_pow(self, mut exp: u32) -> crate::option::Option<$t> {
                let mut base = self;
                let mut acc: $t = 1;
                while exp > 0 {
                    if (exp & 1) == 1 {
                        match acc.checked_mul(base) {
                            crate::option::Option::Some(v) => acc = v,
                            crate::option::Option::None => return crate::option::Option::None,
                        }
                    }
                    exp >>= 1;
                    if exp > 0 {
                        match base.checked_mul(base) {
                            crate::option::Option::Some(v) => base = v,
                            crate::option::Option::None => return crate::option::Option::None,
                        }
                    }
                }
                crate::option::Option::Some(acc)
            }
            pub const fn saturating_pow(self, exp: u32) -> $t {
                match self.checked_pow(exp) {
                    crate::option::Option::Some(v) => v,
                    crate::option::Option::None => {
                        if self < 0 && (exp & 1) == 1 { <$t>::MIN } else { <$t>::MAX }
                    }
                }
            }
            pub const fn to_le(self) -> $t { self }
            pub const fn from_le(x: $t) -> $t { x }
            pub const fn to_be(self) -> $t { self.swap_bytes() }
            pub const fn from_be(x: $t) -> $t { x.swap_bytes() }
            #[inline]
            pub const fn from_le_bytes(bytes: [u8; $bytes]) -> $t {
                <$u>::from_le_bytes(bytes) as $t
            }
            #[inline]
            pub const fn from_be_bytes(bytes: [u8; $bytes]) -> $t {
                <$u>::from_be_bytes(bytes) as $t
            }
            #[inline]
            pub const fn from_ne_bytes(bytes: [u8; $bytes]) -> $t {
                <$u>::from_le_bytes(bytes) as $t
            }
            #[inline]
            pub const fn cast_unsigned(self) -> $u {
                self as $u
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
            pub const fn isolate_lowest_one(self) -> $t {
                self & self.wrapping_neg()
            }
            pub const fn highest_one(self) -> crate::option::Option<u32> {
                if self == 0 {
                    crate::option::Option::None
                } else {
                    crate::option::Option::Some((($bits as u32) - 1) - self.leading_zeros())
                }
            }
            pub const fn lowest_one(self) -> crate::option::Option<u32> {
                if self == 0 {
                    crate::option::Option::None
                } else {
                    crate::option::Option::Some(self.trailing_zeros())
                }
            }
            pub const fn reverse_bits(self) -> $t {
                (self as $u).reverse_bits() as $t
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
            pub const fn wrapping_div_euclid(self, rhs: $t) -> $t {
                if self == <$t>::MIN && rhs == -1 {
                    <$t>::MIN
                } else {
                    self.div_euclid(rhs)
                }
            }
            pub const fn wrapping_rem_euclid(self, rhs: $t) -> $t {
                if self == <$t>::MIN && rhs == -1 {
                    0
                } else {
                    self.rem_euclid(rhs)
                }
            }
            pub const fn checked_div_euclid(self, rhs: $t) -> crate::option::Option<$t> {
                if rhs == 0 || (self == <$t>::MIN && rhs == -1) {
                    crate::option::Option::None
                } else {
                    crate::option::Option::Some(self.div_euclid(rhs))
                }
            }
            pub const fn checked_rem_euclid(self, rhs: $t) -> crate::option::Option<$t> {
                if rhs == 0 || (self == <$t>::MIN && rhs == -1) {
                    crate::option::Option::None
                } else {
                    crate::option::Option::Some(self.rem_euclid(rhs))
                }
            }
            pub const fn is_positive(self) -> bool { self > 0 }
            pub const fn is_negative(self) -> bool { self < 0 }
            pub const fn signum(self) -> $t {
                if self > 0 { 1 } else if self < 0 { -1 } else { 0 }
            }
            pub const fn ilog2(self) -> u32 {
                (self as $u).ilog2()
            }
            pub const fn ilog10(self) -> u32 {
                (self as $u).ilog10()
            }
            pub const fn ilog(self, base: $t) -> u32 {
                (self as $u).ilog(base as $u)
            }
            pub const fn checked_ilog2(self) -> crate::option::Option<u32> {
                if self <= 0 {
                    crate::option::Option::None
                } else {
                    crate::option::Option::Some(self.ilog2())
                }
            }
            pub const fn checked_ilog10(self) -> crate::option::Option<u32> {
                if self <= 0 {
                    crate::option::Option::None
                } else {
                    crate::option::Option::Some(self.ilog10())
                }
            }
            pub const fn checked_ilog(self, base: $t) -> crate::option::Option<u32> {
                if self <= 0 || base < 2 {
                    crate::option::Option::None
                } else {
                    crate::option::Option::Some(self.ilog(base))
                }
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

macro_rules! impl_uint_widening_mul {
    ($t:ty, $wide:ty, $bits:expr) => {
        impl $t {
            pub const fn widening_mul(self, rhs: $t) -> ($t, $t) {
                let wide = (self as $wide) * (rhs as $wide);
                (wide as $t, (wide >> $bits) as $t)
            }
            pub const fn carrying_mul(self, rhs: $t, carry: $t) -> ($t, $t) {
                let wide = (self as $wide) * (rhs as $wide) + (carry as $wide);
                (wide as $t, (wide >> $bits) as $t)
            }
            pub const fn carrying_mul_add(self, rhs: $t, carry: $t, add: $t) -> ($t, $t) {
                let wide = (self as $wide) * (rhs as $wide) + (carry as $wide) + (add as $wide);
                (wide as $t, (wide >> $bits) as $t)
            }
        }
    };
}
impl_uint_widening_mul!(u8, u16, 8);
impl_uint_widening_mul!(u16, u32, 16);
impl_uint_widening_mul!(u32, u64, 32);
impl_uint_widening_mul!(u64, u128, 64);
impl_uint_widening_mul!(usize, u128, 64);

pub mod prelude {
    pub use crate::f16;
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
    pub mod rust_2024 {
        pub use super::*;
    }
}
