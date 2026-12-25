/// Errors, what caused them, and what they can tell about themselves.
pub mod error {
    use crate::any::TypeId;
    use crate::boxed::Box;
    use crate::fmt::{self, Debug, Display};
    use crate::iter::FusedIterator;

    pub trait Error: Debug + Display {
        fn source(&self) -> Option<&(dyn Error + 'static)> { None }
        #[deprecated]
        fn description(&self) -> &str { "description() is deprecated; use Display" }
        #[deprecated]
        fn cause(&self) -> Option<&dyn Error> { self.source() }
        #[unstable(feature = "error_generic_member_access")]
        #[allow(unused_variables)]
        fn provide<'a>(&'a self, request: &mut Request<'a>) {}
        /// The downcasts rely on this. Other crates cannot name the parameter, so they cannot
        /// define the method.
        fn type_id(&self, _: private::Internal) -> TypeId
        where
            Self: 'static,
        {
            TypeId::of::<Self>()
        }
    }
    mod private {
        #[derive(Debug)]
        pub struct Internal;
    }

    impl<T: Error + ?Sized> Error for &T {
        fn source(&self) -> Option<&(dyn Error + 'static)> { (**self).source() }
        fn cause(&self) -> Option<&dyn Error> { (**self).cause() }
        fn provide<'b>(&'b self, request: &mut Request<'b>) { (**self).provide(request) }
    }

    /// The methods of the objects of `Error`, whose types differ in their auto traits.
    macro_rules! __error_methods {
        ($($object:ty),*) => { $(
            impl $object {
                pub fn is<T: Error + 'static>(&self) -> bool {
                    Error::type_id(self, private::Internal) == TypeId::of::<T>()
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
                pub fn downcast<T: Error + 'static>(self: Box<Self>) -> Result<Box<T>, Box<Self>> {
                    match self.is::<T>() {
                        true => Ok(unsafe { Box::from_raw(Box::into_raw(self) as *mut T) }),
                        false => Err(self),
                    }
                }
            }
        )* };
    }
    __error_methods! { dyn Error, dyn Error + Send, dyn Error + Send + Sync }

    impl dyn Error {
        #[unstable(feature = "error_iter")]
        pub fn sources(&self) -> Source<'_> { Source { current: Some(self) } }
    }

    /// An error and those that caused it, from the last to the first.
    #[unstable(feature = "error_iter")]
    #[derive(Clone, Debug)]
    pub struct Source<'a> {
        current: Option<&'a (dyn Error + 'static)>,
    }
    impl<'a> Iterator for Source<'a> {
        type Item = &'a (dyn Error + 'static);
        fn next(&mut self) -> Option<Self::Item> {
            let current = self.current;
            self.current = current.and_then(Error::source);
            current
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            if self.current.is_some() { (1, None) } else { (0, Some(0)) }
        }
    }
    impl FusedIterator for Source<'_> {}

    #[unstable(feature = "error_generic_member_access")]
    pub fn request_value<'a, T: 'static>(err: &'a (impl Error + ?Sized)) -> Option<T> {
        request::<tags::Value<T>>(err)
    }
    #[unstable(feature = "error_generic_member_access")]
    pub fn request_ref<'a, T: ?Sized + 'static>(err: &'a (impl Error + ?Sized)) -> Option<&'a T> {
        request::<tags::Ref<T>>(err)
    }
    fn request<'a, I: tags::Tag<'a>>(err: &'a (impl Error + ?Sized)) -> Option<I::Value> {
        let mut slot = Tagged { tag: TypeId::of::<I>(), value: Slot::<'a, I>(None) };
        err.provide(slot.as_request());
        slot.value.0
    }

    /// The place for a value of one type, of which only the tag is visible.
    #[unstable(feature = "error_generic_member_access")]
    #[repr(transparent)]
    pub struct Request<'a>(Tagged<dyn AnySlot<'a> + 'a>);
    impl<'a> Request<'a> {
        pub fn provide_value<T: 'static>(&mut self, value: T) -> &mut Self {
            self.provide::<tags::Value<T>>(|| value)
        }
        pub fn provide_value_with<T: 'static>(&mut self, fulfil: impl FnOnce() -> T) -> &mut Self {
            self.provide::<tags::Value<T>>(fulfil)
        }
        pub fn provide_ref<T: ?Sized + 'static>(&mut self, value: &'a T) -> &mut Self {
            self.provide::<tags::Ref<T>>(|| value)
        }
        pub fn provide_ref_with<T: ?Sized + 'static>(
            &mut self,
            fulfil: impl FnOnce() -> &'a T,
        ) -> &mut Self {
            self.provide::<tags::Ref<T>>(fulfil)
        }
        pub fn would_be_satisfied_by_value_of<T: 'static>(&self) -> bool {
            self.waits_for::<tags::Value<T>>()
        }
        pub fn would_be_satisfied_by_ref_of<T: ?Sized + 'static>(&self) -> bool {
            self.waits_for::<tags::Ref<T>>()
        }

        /// The first value of the type that was asked for counts.
        fn provide<I: tags::Tag<'a>>(&mut self, fulfil: impl FnOnce() -> I::Value) -> &mut Self {
            if self.waits_for::<I>() {
                let slot = (&raw mut self.0).cast::<Tagged<Slot<'a, I>>>();
                // The tag tells the type of the slot.
                unsafe { (*slot).value.0 = Some(fulfil()) };
            }
            self
        }
        fn waits_for<I: tags::Tag<'a>>(&self) -> bool {
            let slot = (&raw const self.0).cast::<Tagged<Slot<'a, I>>>();
            self.0.tag == TypeId::of::<I>() && unsafe { (*slot).value.0.is_none() }
        }
    }
    impl Debug for Request<'_> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("Request").finish_non_exhaustive()
        }
    }

    /// A request for a value and one for a reference to a value of the same type differ.
    mod tags {
        use crate::marker::PhantomData;

        pub trait Tag<'a>: 'static {
            type Value: 'a;
        }
        pub struct Value<T: 'static>(PhantomData<T>);
        impl<'a, T: 'static> Tag<'a> for Value<T> {
            type Value = T;
        }
        pub struct Ref<T: ?Sized + 'static>(PhantomData<T>);
        impl<'a, T: ?Sized + 'static> Tag<'a> for Ref<T> {
            type Value = &'a T;
        }
    }
    struct Tagged<S: ?Sized> {
        tag: TypeId,
        value: S,
    }
    struct Slot<'a, I: tags::Tag<'a>>(Option<I::Value>);
    impl<'a, I: tags::Tag<'a>> Tagged<Slot<'a, I>> {
        fn as_request(&mut self) -> &mut Request<'a> {
            let slot = self as &mut Tagged<dyn AnySlot<'a> + 'a>;
            unsafe { &mut *(slot as *mut Tagged<dyn AnySlot<'a> + 'a> as *mut Request<'a>) }
        }
    }
    trait AnySlot<'a>: 'a {}
    impl<'a, I: tags::Tag<'a>> AnySlot<'a> for Slot<'a, I> {}
}
