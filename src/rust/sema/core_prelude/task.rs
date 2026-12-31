pub mod task {
    pub use crate::ready;
    use crate::any::Any;
    use crate::fmt;
    use crate::marker::PhantomData;
    use crate::mem::{self, ManuallyDrop};
    use crate::ops::{ControlFlow, FromResidual, Try};
    use crate::panic::AssertUnwindSafe;
    use crate::ptr;
    use crate::rc::Rc;
    use crate::sync::Arc;

    #[derive(Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    #[derive_const(Clone)]
    pub enum Poll<T> {
        Ready(T),
        Pending,
    }

    impl<T> Poll<T> {
        #[inline]
        pub fn map<U, F: FnOnce(T) -> U>(self, f: F) -> Poll<U> {
            match self {
                Poll::Ready(t) => Poll::Ready(f(t)),
                Poll::Pending => Poll::Pending,
            }
        }
        #[inline]
        pub const fn is_ready(&self) -> bool {
            matches!(*self, Poll::Ready(_))
        }
        #[inline]
        pub const fn is_pending(&self) -> bool {
            !self.is_ready()
        }
    }

    impl<T, E> Poll<Result<T, E>> {
        #[inline]
        pub fn map_ok<U, F: FnOnce(T) -> U>(self, f: F) -> Poll<Result<U, E>> {
            self.map(|r| r.map(f))
        }
        #[inline]
        pub fn map_err<U, F: FnOnce(E) -> U>(self, f: F) -> Poll<Result<T, U>> {
            self.map(|r| r.map_err(f))
        }
    }

    impl<T, E> Poll<Option<Result<T, E>>> {
        #[inline]
        pub fn map_ok<U, F: FnOnce(T) -> U>(self, f: F) -> Poll<Option<Result<U, E>>> {
            self.map(|r| r.map(|r| r.map(f)))
        }
        #[inline]
        pub fn map_err<U, F: FnOnce(E) -> U>(self, f: F) -> Poll<Option<Result<T, U>>> {
            self.map(|r| r.map(|r| r.map_err(f)))
        }
    }

    const impl<T> From<T> for Poll<T> {
        fn from(t: T) -> Poll<T> {
            Poll::Ready(t)
        }
    }

    impl<T, E> Try for Poll<Result<T, E>> {
        type Output = Poll<T>;
        type Residual = Result<!, E>;
        #[inline]
        fn from_output(c: Self::Output) -> Self {
            c.map(Ok)
        }
        #[inline]
        fn branch(self) -> ControlFlow<Self::Residual, Self::Output> {
            match self {
                Poll::Ready(Ok(x)) => ControlFlow::Continue(Poll::Ready(x)),
                Poll::Ready(Err(e)) => ControlFlow::Break(Err(e)),
                Poll::Pending => ControlFlow::Continue(Poll::Pending),
            }
        }
    }

    impl<T, E, F: From<E>> FromResidual<Result<!, E>> for Poll<Result<T, F>> {
        #[inline]
        fn from_residual(residual: Result<!, E>) -> Self {
            let Err(e) = residual;
            Poll::Ready(Err(From::from(e)))
        }
    }

    impl<T, E> Try for Poll<Option<Result<T, E>>> {
        type Output = Poll<Option<T>>;
        type Residual = Result<!, E>;
        #[inline]
        fn from_output(c: Self::Output) -> Self {
            c.map(|x| x.map(Ok))
        }
        #[inline]
        fn branch(self) -> ControlFlow<Self::Residual, Self::Output> {
            match self {
                Poll::Ready(Some(Ok(x))) => ControlFlow::Continue(Poll::Ready(Some(x))),
                Poll::Ready(Some(Err(e))) => ControlFlow::Break(Err(e)),
                Poll::Ready(None) => ControlFlow::Continue(Poll::Ready(None)),
                Poll::Pending => ControlFlow::Continue(Poll::Pending),
            }
        }
    }

    impl<T, E, F: From<E>> FromResidual<Result<!, E>> for Poll<Option<Result<T, F>>> {
        #[inline]
        fn from_residual(residual: Result<!, E>) -> Self {
            let Err(e) = residual;
            Poll::Ready(Some(Err(From::from(e))))
        }
    }

    #[derive(PartialEq, Debug)]
    pub struct RawWaker {
        data: *const (),
        vtable: &'static RawWakerVTable,
    }

    impl RawWaker {
        #[rustc_promotable]
        pub const fn new(data: *const (), vtable: &'static RawWakerVTable) -> RawWaker {
            RawWaker { data, vtable }
        }
        const NOOP: RawWaker = {
            const VTABLE: RawWakerVTable =
                RawWakerVTable::new(|_| RawWaker::NOOP, |_| {}, |_| {}, |_| {});
            RawWaker::new(ptr::null(), &VTABLE)
        };
    }

    #[derive(PartialEq, Copy, Clone, Debug)]
    pub struct RawWakerVTable {
        clone: unsafe fn(*const ()) -> RawWaker,
        wake: unsafe fn(*const ()),
        wake_by_ref: unsafe fn(*const ()),
        drop: unsafe fn(*const ()),
    }

    impl RawWakerVTable {
        #[rustc_promotable]
        pub const fn new(
            clone: unsafe fn(*const ()) -> RawWaker,
            wake: unsafe fn(*const ()),
            wake_by_ref: unsafe fn(*const ()),
            drop: unsafe fn(*const ()),
        ) -> Self {
            Self { clone, wake, wake_by_ref, drop }
        }
    }

    macro_rules! wakers {
        ($($(#[$attr:meta])* $Waker:ident;)*) => {$(
            $(#[$attr])*
            #[repr(transparent)]
            pub struct $Waker {
                waker: RawWaker,
            }

            impl $Waker {
                #[inline]
                pub fn wake(self) {
                    let this = ManuallyDrop::new(self);
                    unsafe { (this.waker.vtable.wake)(this.waker.data) };
                }
                #[inline]
                pub fn wake_by_ref(&self) {
                    unsafe { (self.waker.vtable.wake_by_ref)(self.waker.data) }
                }
                #[inline]
                pub fn will_wake(&self, other: &$Waker) -> bool {
                    let (a, b) = (&self.waker, &other.waker);
                    a.data == b.data && ptr::eq(a.vtable, b.vtable)
                }
                #[inline]
                pub const unsafe fn new(
                    data: *const (),
                    vtable: &'static RawWakerVTable,
                ) -> Self {
                    $Waker { waker: RawWaker { data, vtable } }
                }
                #[inline]
                pub const unsafe fn from_raw(waker: RawWaker) -> Self {
                    $Waker { waker }
                }
                #[inline]
                pub const fn noop() -> &'static $Waker {
                    const WAKER: &$Waker = &$Waker { waker: RawWaker::NOOP };
                    WAKER
                }
                #[inline]
                pub fn data(&self) -> *const () {
                    self.waker.data
                }
                #[inline]
                pub fn vtable(&self) -> &'static RawWakerVTable {
                    self.waker.vtable
                }
                pub const fn from_fn_ptr(f: fn()) -> Self {
                    unsafe fn call(this: *const ()) {
                        unsafe { mem::transmute::<*const (), fn()>(this)() }
                    }
                    static VTABLE: RawWakerVTable =
                        RawWakerVTable::new(|this| RawWaker::new(this, &VTABLE), call, call, |_| {});
                    $Waker { waker: RawWaker::new(f as *const (), &VTABLE) }
                }
            }

            impl Clone for $Waker {
                #[inline]
                fn clone(&self) -> Self {
                    $Waker { waker: unsafe { (self.waker.vtable.clone)(self.waker.data) } }
                }
                #[inline]
                fn clone_from(&mut self, source: &Self) {
                    if !self.will_wake(source) {
                        *self = source.clone();
                    }
                }
            }

            impl Drop for $Waker {
                #[inline]
                fn drop(&mut self) {
                    unsafe { (self.waker.vtable.drop)(self.waker.data) }
                }
            }

            impl fmt::Debug for $Waker {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    let vtable = self.waker.vtable as *const RawWakerVTable;
                    f.debug_struct(stringify!($Waker))
                        .field("data", &self.waker.data)
                        .field("vtable", &vtable)
                        .finish()
                }
            }
        )*};
    }
    wakers! {
        Waker;
        #[unstable(feature = "local_waker")]
        LocalWaker;
    }

    const impl AsRef<LocalWaker> for Waker {
        fn as_ref(&self) -> &LocalWaker {
            unsafe { &*(self as *const Waker as *const LocalWaker) }
        }
    }

    #[derive(Debug)]
    enum ExtData<'a> {
        Some(&'a mut dyn Any),
        None(()),
    }

    pub struct Context<'a> {
        waker: &'a Waker,
        local_waker: &'a LocalWaker,
        ext: AssertUnwindSafe<ExtData<'a>>,
        _marker: PhantomData<fn(&'a ()) -> &'a ()>,
        _marker2: PhantomData<*mut ()>,
    }

    impl<'a> Context<'a> {
        #[inline]
        pub const fn from_waker(waker: &'a Waker) -> Self {
            ContextBuilder::from_waker(waker).build()
        }
        #[inline]
        pub const fn waker(&self) -> &'a Waker {
            self.waker
        }
        #[inline]
        #[unstable(feature = "local_waker")]
        pub const fn local_waker(&self) -> &'a LocalWaker {
            self.local_waker
        }
        #[inline]
        #[unstable(feature = "context_ext")]
        pub const fn ext(&mut self) -> &mut dyn Any {
            match &mut self.ext.0 {
                ExtData::Some(data) => *data,
                ExtData::None(unit) => unit,
            }
        }
    }

    impl fmt::Debug for Context<'_> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("Context").field("waker", &self.waker).finish()
        }
    }

    #[derive(Debug)]
    #[unstable(feature = "local_waker")]
    pub struct ContextBuilder<'a> {
        waker: &'a Waker,
        local_waker: &'a LocalWaker,
        ext: ExtData<'a>,
        _marker: PhantomData<fn(&'a ()) -> &'a ()>,
        _marker2: PhantomData<*mut ()>,
    }

    impl<'a> ContextBuilder<'a> {
        #[inline]
        #[unstable(feature = "local_waker")]
        pub const fn from_waker(waker: &'a Waker) -> Self {
            Self {
                waker,
                local_waker: waker.as_ref(),
                ext: ExtData::None(()),
                _marker: PhantomData,
                _marker2: PhantomData,
            }
        }
        #[inline]
        #[unstable(feature = "context_ext")]
        pub const fn from(cx: &'a mut Context<'_>) -> Self {
            let ext = match &mut cx.ext.0 {
                ExtData::Some(ext) => ExtData::Some(*ext),
                ExtData::None(()) => ExtData::None(()),
            };
            Self {
                waker: cx.waker,
                local_waker: cx.local_waker,
                ext,
                _marker: PhantomData,
                _marker2: PhantomData,
            }
        }
        #[inline]
        #[unstable(feature = "context_ext")]
        pub const fn waker(self, waker: &'a Waker) -> Self {
            Self { waker, ..self }
        }
        #[inline]
        #[unstable(feature = "local_waker")]
        pub const fn local_waker(self, local_waker: &'a LocalWaker) -> Self {
            Self { local_waker, ..self }
        }
        #[inline]
        #[unstable(feature = "context_ext")]
        pub const fn ext(self, data: &'a mut dyn Any) -> Self {
            Self { ext: ExtData::Some(data), ..self }
        }
        #[inline]
        #[unstable(feature = "local_waker")]
        pub const fn build(self) -> Context<'a> {
            let ContextBuilder { waker, local_waker, ext, _marker, _marker2 } = self;
            Context { waker, local_waker, ext: AssertUnwindSafe(ext), _marker, _marker2 }
        }
    }

    /// Wakers that are shared pointers to values of the trait `$Wake`.
    macro_rules! shared_wakers {
        ($(
            $(#[$attr:meta])*
            $Wake:ident $Shared:ident $Waker:ident $VTable:ident ($($bounds:tt)*);
        )*) => {$(
            $(#[$attr])*
            pub trait $Wake {
                fn wake(self: $Shared<Self>);
                fn wake_by_ref(self: &$Shared<Self>) {
                    self.clone().wake();
                }
            }

            struct $VTable<W>(PhantomData<W>);

            impl<W: $Wake + $($bounds)*> $VTable<W> {
                const VTABLE: RawWakerVTable =
                    RawWakerVTable::new(Self::clone, Self::wake, Self::wake_by_ref, Self::drop);

                unsafe fn clone(waker: *const ()) -> RawWaker {
                    unsafe { $Shared::increment_strong_count(waker as *const W) };
                    RawWaker::new(waker, &Self::VTABLE)
                }
                unsafe fn wake(waker: *const ()) {
                    <W as $Wake>::wake(unsafe { $Shared::from_raw(waker as *const W) });
                }
                unsafe fn wake_by_ref(waker: *const ()) {
                    let waker = unsafe { $Shared::from_raw(waker as *const W) };
                    <W as $Wake>::wake_by_ref(&ManuallyDrop::new(waker));
                }
                unsafe fn drop(waker: *const ()) {
                    unsafe { $Shared::decrement_strong_count(waker as *const W) };
                }
            }

            impl<W: $Wake + $($bounds)*> From<$Shared<W>> for RawWaker {
                fn from(waker: $Shared<W>) -> RawWaker {
                    let data = $Shared::into_raw(waker) as *const ();
                    RawWaker::new(data, &$VTable::<W>::VTABLE)
                }
            }

            impl<W: $Wake + $($bounds)*> From<$Shared<W>> for $Waker {
                fn from(waker: $Shared<W>) -> $Waker {
                    unsafe { $Waker::from_raw(waker.into()) }
                }
            }
        )*};
    }
    shared_wakers! {
        Wake Arc Waker ArcVTable (Send + Sync + 'static);
        #[unstable(feature = "local_waker")]
        LocalWake Rc LocalWaker RcVTable ('static);
    }

    macro_rules! waker_fns {
        ($($name:ident $Wake:ident $Shared:ident $Waker:ident;)*) => {$(
            #[unstable(feature = "waker_fn")]
            pub fn $name<F: Fn() + Send + Sync + 'static>(f: F) -> $Waker {
                struct WakeFn<F> {
                    f: F,
                }
                impl<F: Fn()> $Wake for WakeFn<F> {
                    fn wake(self: $Shared<Self>) {
                        (self.f)()
                    }
                    fn wake_by_ref(self: &$Shared<Self>) {
                        (self.f)()
                    }
                }
                $Waker::from($Shared::new(WakeFn { f }))
            }
        )*};
    }
    waker_fns! {
        waker_fn Wake Arc Waker;
        local_waker_fn LocalWake Rc LocalWaker;
    }
}
