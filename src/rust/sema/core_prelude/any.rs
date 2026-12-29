pub mod any {
    use crate::alloc::Allocator;
    use crate::boxed::Box;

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

            impl<A: Allocator> Box<$object, A> {
                pub fn downcast<T: Any>(self) -> Result<Box<T, A>, Self> {
                    match self.is::<T>() {
                        true => Ok(unsafe { self.downcast_unchecked() }),
                        false => Err(self),
                    }
                }
                /// The value must have the type `T`.
                #[unstable(feature = "downcast_unchecked")]
                pub unsafe fn downcast_unchecked<T: Any>(self) -> Box<T, A> {
                    let (raw, alloc) = Box::into_raw_with_allocator(self);
                    unsafe { Box::from_raw_in(raw as *mut T, alloc) }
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

