

pub mod rt {
    /// Run `main`; the result is the exit status of the program.
    pub(crate) fn lang_start<T: crate::process::Termination>(main: fn() -> T) -> i32 {
        #[cfg(unix)]
        {
            unsafe extern "C" {
                fn signal(signum: i32, handler: usize) -> usize;
            }
            const SIGPIPE: i32 = 13;
            const SIG_IGN: usize = 1;
            // A write to a closed pipe is an error and does not end the program.
            unsafe { signal(SIGPIPE, SIG_IGN) };
        }
        return crate::thread::__run_main(|| {
            // A panic that nothing else catches ends the program.
            let result = crate::panic::catch_unwind(|| main().report().__number());
            result.unwrap_or_else(|payload| {
                let guard = crate::thread::__NoPanic(
                    "fatal runtime error: drop of the panic payload panicked, aborting",
                );
                drop(payload);
                crate::mem::forget(guard);
                101
            })
        });
    }

    /// `panic!(msg)` before the edition 2021.
    #[cfg(any(unix, windows))]
    #[track_caller]
    pub const fn begin_panic<M: crate::any::Any + Send>(msg: M) -> ! {
        crate::__std_panicking::panic_any(msg)
    }
    #[cfg(not(any(unix, windows)))]
    #[track_caller]
    pub const fn begin_panic(msg: &'static str) -> ! {
        crate::panicking::panic(msg)
    }
}

pub mod any {
    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct TypeId {
        pub __id: u64,
    }
    impl crate::fmt::Debug for TypeId {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            write!(f, "TypeId({:#034x})", self.__id)
        }
    }

    impl TypeId {
        #[rustc_intrinsic = "type_id"]
        pub const fn of<T: ?Sized + 'static>() -> TypeId {
            TypeId { __id: 0 }
        }
    }

    pub trait Any: 'static {
        fn type_id(&self) -> TypeId;
    }

    impl<T: 'static + ?Sized> Any for T {
        fn type_id(&self) -> TypeId {
            TypeId::of::<T>()
        }
    }

    /// The methods of the objects of `Any`, whose types differ in their auto traits.
    macro_rules! __any_objects {
        ($($object:ty),*) => { $(
            impl $object {
                pub fn is<T: Any>(&self) -> bool {
                    self.type_id() == TypeId::of::<T>()
                }
                pub fn downcast_ref<T: Any>(&self) -> Option<&T> {
                    match self.is::<T>() {
                        true => Some(unsafe { self.downcast_unchecked_ref() }),
                        false => None,
                    }
                }
                pub fn downcast_mut<T: Any>(&mut self) -> Option<&mut T> {
                    match self.is::<T>() {
                        true => Some(unsafe { self.downcast_unchecked_mut() }),
                        false => None,
                    }
                }
                /// The value must have the type `T`.
                pub unsafe fn downcast_unchecked_ref<T: Any>(&self) -> &T {
                    unsafe { &*(self as *const $object as *const T) }
                }
                /// The value must have the type `T`.
                pub unsafe fn downcast_unchecked_mut<T: Any>(&mut self) -> &mut T {
                    unsafe { &mut *(self as *mut $object as *mut T) }
                }
            }

            impl crate::fmt::Debug for $object {
                fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
                    f.debug_struct("Any").finish_non_exhaustive()
                }
            }

            impl crate::boxed::Box<$object> {
                pub fn downcast<T: Any>(self) -> Result<crate::boxed::Box<T>, Self> {
                    match self.is::<T>() {
                        true => Ok(unsafe { self.downcast_unchecked() }),
                        false => Err(self),
                    }
                }
                /// The value must have the type `T`.
                #[unstable(feature = "downcast_unchecked")]
                pub unsafe fn downcast_unchecked<T: Any>(self) -> crate::boxed::Box<T> {
                    let raw = crate::boxed::Box::into_raw(self);
                    unsafe { crate::boxed::Box::from_raw(raw as *mut T) }
                }
            }
        )* };
    }

    __any_objects! { dyn Any, dyn Any + Send, dyn Any + Send + Sync }


    #[rustc_intrinsic]
    #[rustc_const_unstable(feature = "const_type_name")]
    pub const fn type_name<T: ?Sized>() -> &'static str {
        ""
    }

    #[rustc_const_unstable(feature = "const_type_name")]
    pub const fn type_name_of_val<T: ?Sized>(_val: &T) -> &'static str {
        type_name::<T>()
    }
}

