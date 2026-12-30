/// Defines the pointer `$Rc` to a shared value and its `Weak`. `$Count` is the counter type, and
/// `$Any` the bounds of the objects of `Any` that a pointer can be made of.
macro_rules! __shared_pointer {
    ($Rc:ident, $Inner:ident, $ptr:ident, $Count:ident, $($Any:tt)+) => {
        use crate::alloc::{Allocator, Global, Layout};
        use crate::borrow::{Borrow, Cow, ToOwned};
        use crate::boxed::Box;
        use crate::clone::CloneToUninit;
        use crate::fmt;
        use crate::marker::PhantomData;
        use crate::mem::{self, MaybeUninit};
        use crate::vec::Vec;

        #[repr(C)]
        struct $Inner<T: ?Sized> {
            strong: $Count,
            /// The number of `Weak` pointers, plus one while a strong pointer exists.
            weak: $Count,
            value: T,
        }

        #[repr(transparent)]
        #[rustc_layout_scalar_valid_range_start(1)]
        #[badc_allocator_parameter]
        pub struct $Rc<T: ?Sized> {
            $ptr: *const $Inner<T>,
            owns: PhantomData<T>,
        }

        /// `Weak::new` has no allocation; its address is `usize::MAX`.
        #[repr(transparent)]
        #[rustc_layout_scalar_valid_range_start(1)]
        #[badc_allocator_parameter]
        pub struct Weak<T: ?Sized> {
            $ptr: *const $Inner<T>,
        }

        unsafe impl<T: ?Sized> crate::pin::PinSafePointer for $Rc<T> {}
        impl<T: ?Sized, U: ?Sized> crate::ops::CoerceUnsized<$Rc<U>> for $Rc<T>
        where
            T: crate::marker::Unsize<U>,
        {
        }
        impl<T: ?Sized, U: ?Sized> crate::ops::CoerceUnsized<Weak<U>> for Weak<T>
        where
            T: crate::marker::Unsize<U>,
        {
        }

        /// Memory for a value of the given layout, owned by one strong pointer. The value has
        /// the metadata of `like` and is not initialized.
        unsafe fn __allocate<T: ?Sized>(value: Layout, like: *const T) -> *mut $Inner<T> {
            let layout = match Layout::new::<[$Count; 2]>().extend(value) {
                Ok((layout, _)) => layout.pad_to_align(),
                Err(_) => panic!("capacity overflow"),
            };
            unsafe {
                let data = crate::alloc::__allocate(layout);
                let counts = data as *mut $Count;
                counts.write($Count::new(1));
                counts.add(1).write($Count::new(1));
                crate::ptr::__with_metadata_of(data, like as *const $Inner<T>)
            }
        }

        /// The allocation whose value is at `ptr`.
        unsafe fn __inner_of<T: ?Sized>(ptr: *const T) -> *mut $Inner<T> {
            unsafe {
                let counts = mem::size_of::<[$Count; 2]>();
                let align = mem::align_of_val_raw(ptr);
                let offset = (counts + align - 1) & !(align - 1);
                let data = (ptr as *mut u8).sub(offset);
                crate::ptr::__with_metadata_of(data, ptr as *const $Inner<T>)
            }
        }

        impl<T> $Rc<T> {
            pub fn new(value: T) -> $Rc<T> {
                let room = Box::into_raw(Box::<$Inner<T>>::new_uninit()) as *mut $Inner<T>;
                let (strong, weak) = ($Count::new(1), $Count::new(1));
                unsafe { crate::ptr::__construct(room, $Inner { strong, weak, value }) };
                $Rc { $ptr: room, owns: PhantomData }
            }
            pub fn new_cyclic<F: FnOnce(&Weak<T>) -> T>(data_fn: F) -> $Rc<T> {
                unsafe {
                    let ptr = __allocate(Layout::new::<T>(), crate::ptr::null::<T>());
                    (*ptr).strong.set(0);
                    let weak = Weak { $ptr: ptr };
                    let value = data_fn(&weak);
                    (&raw mut (*ptr).value).write(value);
                    (*ptr).strong.set(1);
                    // The strong pointer takes over the count that `weak` held.
                    mem::forget(weak);
                    $Rc { $ptr: ptr, owns: PhantomData }
                }
            }
            pub fn new_uninit() -> $Rc<MaybeUninit<T>> {
                $Rc::new(MaybeUninit::uninit())
            }
            pub fn new_zeroed() -> $Rc<MaybeUninit<T>> {
                $Rc::new(MaybeUninit::zeroed())
            }
            pub fn pin(value: T) -> crate::pin::Pin<$Rc<T>> {
                unsafe { crate::pin::Pin::new_unchecked($Rc::new(value)) }
            }
            pub fn try_unwrap(this: $Rc<T>) -> Result<T, $Rc<T>> {
                unsafe {
                    let ptr = this.$ptr;
                    if !(*ptr).strong.swap_if_one(0) {
                        return Err(this);
                    }
                    mem::forget(this);
                    let _weak = Weak { $ptr: ptr };
                    Ok((&raw const (*ptr).value).read())
                }
            }
            /// The value, if `this` was the last strong pointer.
            pub fn into_inner(this: $Rc<T>) -> Option<T> {
                unsafe {
                    let ptr = this.$ptr;
                    mem::forget(this);
                    if !(*ptr).strong.decrement() {
                        return None;
                    }
                    let _weak = Weak { $ptr: ptr };
                    Some((&raw const (*ptr).value).read())
                }
            }
            /// The result of `f`, in the same memory if `this` is the only pointer and the types have
            /// one layout.
            pub fn map<U>(this: $Rc<T>, f: impl FnOnce(&T) -> U) -> $Rc<U> {
                if Layout::new::<T>() != Layout::new::<U>() || !$Rc::is_unique(&this) {
                    return $Rc::new(f(&this));
                }
                unsafe {
                    let ptr = $Rc::into_raw(this);
                    let value = ptr.read();
                    let mut to = $Rc::from_raw(ptr.cast::<MaybeUninit<U>>());
                    $Rc::get_mut_unchecked(&mut to).write(f(&value));
                    to.assume_init()
                }
            }
            pub fn unwrap_or_clone(this: $Rc<T>) -> T
            where
                T: Clone,
            {
                match $Rc::try_unwrap(this) {
                    Ok(value) => value,
                    Err(shared) => T::clone(&*shared),
                }
            }
        }

        impl<T: ?Sized> $Rc<T> {
            /// Moves `*value` out of its place.
            unsafe fn __move_from(value: *const T) -> $Rc<T> {
                unsafe {
                    let layout = Layout::for_value_raw(value);
                    let ptr = __allocate(layout, value);
                    let dst = &raw mut (*ptr).value as *mut u8;
                    crate::ptr::copy_nonoverlapping(value as *const u8, dst, layout.size());
                    $Rc { $ptr: ptr, owns: PhantomData }
                }
            }
            fn is_unique(this: &$Rc<T>) -> bool {
                let inner = unsafe { &*this.$ptr };
                // No `Weak` can be made from another strong pointer while the count is locked.
                if !inner.weak.swap_if_one(usize::MAX) {
                    return false;
                }
                let unique = inner.strong.get() == 1;
                inner.weak.set(1);
                unique
            }
            pub fn get_mut(this: &mut $Rc<T>) -> Option<&mut T> {
                if $Rc::is_unique(this) { unsafe { Some(&mut (*this.$ptr.cast_mut()).value) } } else { None }
            }
            pub unsafe fn get_mut_unchecked(this: &mut $Rc<T>) -> &mut T {
                unsafe { &mut (*this.$ptr.cast_mut()).value }
            }
            pub fn as_ptr(this: &$Rc<T>) -> *const T {
                unsafe { &raw const (*this.$ptr).value }
            }
            pub fn into_raw(this: $Rc<T>) -> *const T {
                let ptr = $Rc::as_ptr(&this);
                mem::forget(this);
                ptr
            }
            pub unsafe fn from_raw(ptr: *const T) -> $Rc<T> {
                unsafe { $Rc { $ptr: __inner_of(ptr), owns: PhantomData } }
            }
            pub unsafe fn increment_strong_count(ptr: *const T) {
                unsafe { (*__inner_of(ptr)).strong.increment() }
            }
            pub unsafe fn decrement_strong_count(ptr: *const T) {
                unsafe { mem::drop($Rc::from_raw(ptr)) }
            }
            pub fn strong_count(this: &$Rc<T>) -> usize {
                unsafe { (*this.$ptr).strong.get() }
            }
            pub fn weak_count(this: &$Rc<T>) -> usize {
                let count = unsafe { (*this.$ptr).weak.get() };
                if count == usize::MAX { 0 } else { count - 1 }
            }
            pub fn downgrade(this: &$Rc<T>) -> Weak<T> {
                unsafe { (*this.$ptr).weak.increment_when_unlocked() };
                Weak { $ptr: this.$ptr }
            }
            pub fn ptr_eq(this: &$Rc<T>, other: &$Rc<T>) -> bool {
                crate::ptr::addr_eq(this.$ptr, other.$ptr)
            }
        }

        impl<T: ?Sized + CloneToUninit> $Rc<T> {
            pub fn clone_from_ref(value: &T) -> $Rc<T> {
                unsafe {
                    let ptr = __allocate(Layout::for_value(value), value as *const T);
                    // Frees the memory if there is no value for it.
                    let weak = Weak { $ptr: ptr };
                    value.clone_to_uninit(&raw mut (*ptr).value as *mut u8);
                    mem::forget(weak);
                    $Rc { $ptr: ptr, owns: PhantomData }
                }
            }
            pub fn make_mut(this: &mut $Rc<T>) -> &mut T {
                unsafe {
                    let ptr = this.$ptr;
                    if !(*ptr).strong.swap_if_one(0) {
                        *this = $Rc::clone_from_ref(&**this);
                    } else if (*ptr).weak.get() != 1 {
                        // Only `Weak` pointers are left besides `this`; they lose the value.
                        let _weak = Weak { $ptr: ptr };
                        let moved = $Rc::__move_from(&raw const (*ptr).value);
                        crate::ptr::write(this, moved);
                    } else {
                        (*ptr).strong.set(1);
                    }
                    &mut (*this.$ptr.cast_mut()).value
                }
            }
        }

        impl<T> $Rc<MaybeUninit<T>> {
            pub unsafe fn assume_init(self) -> $Rc<T> {
                unsafe { $Rc::from_raw($Rc::into_raw(self) as *const T) }
            }
        }

        impl<T> $Rc<[T]> {
            pub fn new_uninit_slice(len: usize) -> $Rc<[MaybeUninit<T>]> {
                let Ok(layout) = Layout::array::<T>(len) else { panic!("capacity overflow") };
                let like = crate::ptr::slice_from_raw_parts(crate::ptr::null::<MaybeUninit<T>>(), len);
                unsafe { $Rc { $ptr: __allocate(layout, like), owns: PhantomData } }
            }
            pub fn new_zeroed_slice(len: usize) -> $Rc<[MaybeUninit<T>]> {
                let mut slice = $Rc::<[T]>::new_uninit_slice(len);
                unsafe {
                    let values = $Rc::get_mut_unchecked(&mut slice);
                    crate::ptr::write_bytes(values.as_mut_ptr(), 0, len);
                }
                slice
            }
        }

        impl<T> $Rc<[MaybeUninit<T>]> {
            pub unsafe fn assume_init(self) -> $Rc<[T]> {
                unsafe { $Rc::from_raw($Rc::into_raw(self) as *const [T]) }
            }
        }

        impl $Rc<dyn $($Any)+> {
            pub fn downcast<T: $($Any)+>(self) -> Result<$Rc<T>, $Rc<dyn $($Any)+>> {
                if (*self).is::<T>() {
                    unsafe { Ok($Rc::from_raw($Rc::into_raw(self) as *const T)) }
                } else {
                    Err(self)
                }
            }
        }

        impl<T: ?Sized> Clone for $Rc<T> {
            #[inline]
            fn clone(&self) -> $Rc<T> {
                unsafe { (*self.$ptr).strong.increment() };
                $Rc { $ptr: self.$ptr, owns: PhantomData }
            }
        }
        impl<T: ?Sized> crate::ops::LegacyReceiver for $Rc<T> {}
        unsafe impl<T: ?Sized> crate::ops::DerefPure for $Rc<T> {}
        impl<T: ?Sized> crate::ops::Deref for $Rc<T> {
            type Target = T;
            #[inline]
            fn deref(&self) -> &T {
                unsafe { &(*self.$ptr).value }
            }
        }
        unsafe impl<#[may_dangle] T: ?Sized> Drop for $Rc<T> {
            #[inline]
            fn drop(&mut self) {
                unsafe {
                    if (*self.$ptr).strong.decrement() {
                        let _weak = Weak { $ptr: self.$ptr };
                        crate::ptr::drop_in_place(&raw mut (*self.$ptr.cast_mut()).value);
                    }
                }
            }
        }
        impl<T: ?Sized> crate::marker::Unpin for $Rc<T> {}
        impl<T: ?Sized> AsRef<T> for $Rc<T> {
            fn as_ref(&self) -> &T { &**self }
        }
        impl<T: ?Sized> Borrow<T> for $Rc<T> {
            fn borrow(&self) -> &T { &**self }
        }

        impl<T: crate::hash::Hash + ?Sized> crate::hash::Hash for $Rc<T> {
            fn hash<H: crate::hash::Hasher>(&self, state: &mut H) { (**self).hash(state) }
        }
        impl<T: PartialEq + ?Sized> PartialEq for $Rc<T> {
            fn eq(&self, other: &$Rc<T>) -> bool {
                crate::cmp::is_itself(&**self, &**other) || **self == **other
            }
            fn ne(&self, other: &$Rc<T>) -> bool {
                !crate::cmp::is_itself(&**self, &**other) && **self != **other
            }
        }
        impl<T: Eq + ?Sized> Eq for $Rc<T> {}
        impl<T: PartialOrd + ?Sized> PartialOrd for $Rc<T> {
            fn partial_cmp(&self, other: &$Rc<T>) -> Option<crate::cmp::Ordering> {
                (**self).partial_cmp(&**other)
            }
        }
        impl<T: Ord + ?Sized> Ord for $Rc<T> {
            fn cmp(&self, other: &$Rc<T>) -> crate::cmp::Ordering { (**self).cmp(&**other) }
        }
        impl<T: fmt::Debug + ?Sized> fmt::Debug for $Rc<T> {
            fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { fmt::Debug::fmt(&**self, f) }
        }
        impl<T: fmt::Display + ?Sized> fmt::Display for $Rc<T> {
            fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { fmt::Display::fmt(&**self, f) }
        }
        impl<T: ?Sized> fmt::Pointer for $Rc<T> {
            fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
                fmt::Pointer::fmt(&($Rc::as_ptr(self) as *const u8), f)
            }
        }

        impl<T: Default> Default for $Rc<T> {
            fn default() -> $Rc<T> {
                let mut room = Box::<$Inner<T>>::new_uninit();
                let ptr = room.as_mut_ptr();
                let (strong, weak) = ($Count::new(1), $Count::new(1));
                let inner = unsafe {
                    crate::ptr::__construct(ptr, $Inner { strong, weak, value: T::default() });
                    room.assume_init()
                };
                $Rc { $ptr: Box::into_raw(inner), owns: PhantomData }
            }
        }
        impl Default for $Rc<str> {
            fn default() -> $Rc<str> { $Rc::clone_from_ref("") }
        }
        impl<T> Default for $Rc<[T]> {
            fn default() -> $Rc<[T]> { $Rc::from(Vec::new()) }
        }

        impl<T> From<T> for $Rc<T> {
            fn from(value: T) -> $Rc<T> { $Rc::new(value) }
        }
        impl<T: ?Sized> From<Box<T>> for $Rc<T> {
            fn from(value: Box<T>) -> $Rc<T> {
                unsafe {
                    let ptr = Box::into_raw(value);
                    let shared = $Rc::__move_from(ptr);
                    let memory = crate::ptr::NonNull::new_unchecked(ptr.cast());
                    Global.deallocate(memory, Layout::for_value_raw(ptr));
                    shared
                }
            }
        }
        impl<T> From<Vec<T>> for $Rc<[T]> {
            fn from(mut value: Vec<T>) -> $Rc<[T]> {
                unsafe {
                    let shared = $Rc::__move_from(value.as_slice() as *const [T]);
                    value.set_len(0);
                    shared
                }
            }
        }
        impl<T, const N: usize> From<[T; N]> for $Rc<[T]> {
            fn from(value: [T; N]) -> $Rc<[T]> {
                let shared: $Rc<[T; N]> = $Rc::new(value);
                shared
            }
        }
        impl<T: Clone> From<&[T]> for $Rc<[T]> {
            fn from(value: &[T]) -> $Rc<[T]> { $Rc::clone_from_ref(value) }
        }
        impl<T: Clone> From<&mut [T]> for $Rc<[T]> {
            fn from(value: &mut [T]) -> $Rc<[T]> { $Rc::clone_from_ref(value) }
        }
        impl From<&str> for $Rc<str> {
            fn from(value: &str) -> $Rc<str> { $Rc::clone_from_ref(value) }
        }
        impl From<&mut str> for $Rc<str> {
            fn from(value: &mut str) -> $Rc<str> { $Rc::clone_from_ref(value) }
        }
        impl From<crate::string::String> for $Rc<str> {
            fn from(value: crate::string::String) -> $Rc<str> { $Rc::clone_from_ref(value.as_str()) }
        }
        impl<'a, B: ToOwned + ?Sized> From<Cow<'a, B>> for $Rc<B>
        where
            $Rc<B>: From<&'a B> + From<B::Owned>,
        {
            fn from(value: Cow<'a, B>) -> $Rc<B> {
                match value {
                    Cow::Borrowed(value) => $Rc::from(value),
                    Cow::Owned(value) => $Rc::from(value),
                }
            }
        }
        impl From<$Rc<str>> for $Rc<[u8]> {
            fn from(value: $Rc<str>) -> $Rc<[u8]> {
                unsafe { $Rc::from_raw($Rc::into_raw(value) as *const [u8]) }
            }
        }
        impl<T, const N: usize> TryFrom<$Rc<[T]>> for $Rc<[T; N]> {
            type Error = $Rc<[T]>;
            fn try_from(value: $Rc<[T]>) -> Result<$Rc<[T; N]>, $Rc<[T]>> {
                if value.len() == N {
                    unsafe { Ok($Rc::from_raw($Rc::into_raw(value) as *const [T; N])) }
                } else {
                    Err(value)
                }
            }
        }
        impl<T> crate::iter::FromIterator<T> for $Rc<[T]> {
            fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> $Rc<[T]> {
                let values: Vec<T> = iter.into_iter().collect();
                $Rc::from(values)
            }
        }

        impl<T> Weak<T> {
            pub const fn new() -> Weak<T> {
                Weak { $ptr: usize::MAX as *mut $Inner<T> }
            }
        }
        impl<T: ?Sized> Weak<T> {
            #[inline]
            fn is_dangling(&self) -> bool {
                self.$ptr as *const u8 as usize == usize::MAX
            }
            pub fn upgrade(&self) -> Option<$Rc<T>> {
                if self.is_dangling() || !unsafe { (*self.$ptr).strong.increment_if_nonzero() } {
                    return None;
                }
                Some($Rc { $ptr: self.$ptr, owns: PhantomData })
            }
            pub fn strong_count(&self) -> usize {
                if self.is_dangling() { 0 } else { unsafe { (*self.$ptr).strong.get() } }
            }
            pub fn weak_count(&self) -> usize {
                if self.is_dangling() {
                    return 0;
                }
                let inner = unsafe { &*self.$ptr };
                let count = inner.weak.get();
                if inner.strong.get() == 0 { 0 } else { count - 1 }
            }
            pub fn ptr_eq(&self, other: &Weak<T>) -> bool {
                crate::ptr::addr_eq(self.$ptr, other.$ptr)
            }
            pub fn as_ptr(&self) -> *const T {
                if self.is_dangling() {
                    self.$ptr as *const T
                } else {
                    unsafe { &raw const (*self.$ptr).value }
                }
            }
            pub fn into_raw(self) -> *const T {
                let ptr = self.as_ptr();
                mem::forget(self);
                ptr
            }
            pub unsafe fn from_raw(ptr: *const T) -> Weak<T> {
                if ptr as *const u8 as usize == usize::MAX {
                    Weak { $ptr: ptr as *mut $Inner<T> }
                } else {
                    unsafe { Weak { $ptr: __inner_of(ptr) } }
                }
            }
        }
        impl<T> Default for Weak<T> {
            fn default() -> Weak<T> { Weak::new() }
        }
        impl<T: ?Sized> fmt::Debug for Weak<T> {
            fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { f.write_str("(Weak)") }
        }
        impl<T: ?Sized> Clone for Weak<T> {
            #[inline]
            fn clone(&self) -> Weak<T> {
                if !self.is_dangling() {
                    unsafe { (*self.$ptr).weak.increment() };
                }
                Weak { $ptr: self.$ptr }
            }
        }
        unsafe impl<#[may_dangle] T: ?Sized> Drop for Weak<T> {
            #[inline]
            fn drop(&mut self) {
                unsafe {
                    if !self.is_dangling() && (*self.$ptr).weak.decrement() {
                        crate::alloc::dealloc(self.$ptr as *mut u8, Layout::for_value_raw(self.$ptr));
                    }
                }
            }
        }
    };
}

pub mod sync {
    pub mod atomic {
        use crate::cell::UnsafeCell;
        use crate::ops::FnMut;
        use crate::option::Option;
        use crate::result::Result;

        #[non_exhaustive]
        #[derive(Copy, Clone, PartialEq, Eq, Debug)]
        pub enum Ordering {
            Relaxed,
            Release,
            Acquire,
            AcqRel,
            SeqCst,
        }

        // The last argument of these is an `Ordering` as a number.
        #[rustc_intrinsic]
        const unsafe fn __atomic_load<T, const ORDER: u8>(p: *const T) -> T;
        #[rustc_intrinsic]
        const unsafe fn __atomic_store<T, const ORDER: u8>(p: *mut T, value: T);
        #[rustc_intrinsic]
        const unsafe fn __atomic_swap<T, const ORDER: u8>(p: *mut T, value: T) -> T;
        #[rustc_intrinsic]
        const unsafe fn __atomic_add<T, const ORDER: u8>(p: *mut T, value: T) -> T;
        #[rustc_intrinsic]
        const unsafe fn __atomic_sub<T, const ORDER: u8>(p: *mut T, value: T) -> T;
        #[rustc_intrinsic]
        const unsafe fn __atomic_and<T, const ORDER: u8>(p: *mut T, value: T) -> T;
        #[rustc_intrinsic]
        const unsafe fn __atomic_or<T, const ORDER: u8>(p: *mut T, value: T) -> T;
        #[rustc_intrinsic]
        const unsafe fn __atomic_xor<T, const ORDER: u8>(p: *mut T, value: T) -> T;
        /// Stores `new` if the value is `old`; returns the value found.
        #[rustc_intrinsic]
        const unsafe fn __atomic_cas<T, const ORDER: u8>(p: *mut T, old: T, new: T) -> T;
        #[rustc_intrinsic]
        const unsafe fn __atomic_fence<const ORDER: u8>();
        #[rustc_intrinsic]
        const unsafe fn __compiler_fence();

        /// Calls the operation with each of the orderings that it can have.
        macro_rules! at_order {
            ($order:expr, $f:ident $args:tt, [$($may:ident)*] $(, $not:ident $message:literal)*) => {
                match $order {
                    $(Ordering::$may => unsafe { $f::<_, { Ordering::$may as u8 }> $args },)*
                    $(Ordering::$not => panic!($message),)*
                }
            };
        }

        #[inline]
        const unsafe fn load<T>(p: *const T, order: Ordering) -> T {
            at_order!(order, __atomic_load(p), [Relaxed Acquire SeqCst],
                Release "there is no such thing as a release load",
                AcqRel "there is no such thing as an acquire-release load")
        }
        #[inline]
        const unsafe fn store<T>(p: *mut T, value: T, order: Ordering) {
            at_order!(order, __atomic_store(p, value), [Relaxed Release SeqCst],
                Acquire "there is no such thing as an acquire store",
                AcqRel "there is no such thing as an acquire-release store")
        }
        macro_rules! updates {
            ($($name:ident $f:ident;)*) => {$(
                #[inline]
                const unsafe fn $name<T>(p: *mut T, value: T, order: Ordering) -> T {
                    at_order!(order, $f(p, value), [Relaxed Acquire Release AcqRel SeqCst])
                }
            )*};
        }
        updates! {
            swap __atomic_swap;
            add __atomic_add;
            sub __atomic_sub;
            and __atomic_and;
            or __atomic_or;
            xor __atomic_xor;
        }
        #[inline]
        const unsafe fn cas<T>(p: *mut T, old: T, new: T, order: Ordering) -> T {
            at_order!(order, __atomic_cas(p, old, new), [Relaxed Acquire Release AcqRel SeqCst])
        }

        /// The ordering for both results of a comparison, which the operations need: it is at
        /// least as strong as each of the two.
        #[inline]
        const fn stronger(success: Ordering, failure: Ordering) -> Ordering {
            use Ordering::*;
            match (success, failure) {
                (_, AcqRel) => panic!("there is no such thing as an acquire-release failure ordering"),
                (_, Release) => panic!("there is no such thing as a release failure ordering"),
                (SeqCst, _) | (_, SeqCst) => SeqCst,
                (AcqRel, _) | (Release, Acquire) => AcqRel,
                (Release, Relaxed) => Release,
                (Acquire, _) | (_, Acquire) => Acquire,
                (Relaxed, Relaxed) => Relaxed,
            }
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_atomic")]
        pub const fn fence(order: Ordering) {
            match order {
                Ordering::Acquire => unsafe { __atomic_fence::<{ Ordering::Acquire as u8 }>() },
                Ordering::Release => unsafe { __atomic_fence::<{ Ordering::Release as u8 }>() },
                Ordering::AcqRel => unsafe { __atomic_fence::<{ Ordering::AcqRel as u8 }>() },
                Ordering::SeqCst => unsafe { __atomic_fence::<{ Ordering::SeqCst as u8 }>() },
                Ordering::Relaxed => panic!("there is no such thing as a relaxed fence"),
            }
        }
        #[inline]
        #[rustc_const_unstable(feature = "const_atomic")]
        pub const fn compiler_fence(order: Ordering) {
            if let Ordering::Relaxed = order {
                panic!("there is no such thing as a relaxed fence");
            }
            unsafe { __compiler_fence() }
        }

        /// Replaces the value, by `$next` for the current one, until no other thread is faster.
        macro_rules! retry {
            ($self:ident, $order:ident, |$now:ident| $next:expr) => {{
                let mut $now = $self.load(Ordering::Relaxed);
                loop {
                    match $self.compare_exchange_weak($now, $next, $order, Ordering::Relaxed) {
                        Result::Ok(old) => return old,
                        Result::Err(found) => $now = found,
                    }
                }
            }};
        }

        /// A type and what all atomic types have in common.
        macro_rules! atomic_type {
            ([$($param:ident)?] $name:ident($value:ty)) => {
                #[repr(transparent)]
                pub struct $name$(<$param>)? {
                    v: UnsafeCell<$value>,
                }
                impl$(<$param>)? $name$(<$param>)? {
                    #[inline]
                    pub const fn new(v: $value) -> Self { Self { v: UnsafeCell::new(v) } }
                    #[inline]
                    pub const unsafe fn from_ptr<'a>(ptr: *mut $value) -> &'a Self {
                        unsafe { &*(ptr as *const Self) }
                    }
                    #[inline]
                    pub const fn as_ptr(&self) -> *mut $value { self.v.get() }
                    #[inline]
                    #[rustc_const_unstable(feature = "const_atomic")]
                    pub const fn get_mut(&mut self) -> &mut $value { self.v.get_mut() }
                    #[inline]
                    #[rustc_const_unstable(feature = "const_atomic")]
                    pub const fn from_mut(v: &mut $value) -> &mut Self {
                        unsafe { &mut *(v as *mut $value as *mut Self) }
                    }
                    #[inline]
                    #[rustc_const_unstable(feature = "const_atomic")]
                    pub const fn get_mut_slice(this: &mut [Self]) -> &mut [$value] {
                        unsafe { &mut *(this as *mut [Self] as *mut [$value]) }
                    }
                    #[inline]
                    #[rustc_const_unstable(feature = "const_atomic")]
                    pub const fn from_mut_slice(v: &mut [$value]) -> &mut [Self] {
                        unsafe { &mut *(v as *mut [$value] as *mut [Self]) }
                    }
                    #[inline]
                    pub const fn into_inner(self) -> $value { self.v.into_inner() }
                    #[inline]
                    #[rustc_const_unstable(feature = "const_atomic")]
                    pub const fn load(&self, order: Ordering) -> $value {
                        unsafe { load(self.as_ptr(), order) }
                    }
                    #[inline]
                    #[rustc_const_unstable(feature = "const_atomic")]
                    pub const fn store(&self, value: $value, order: Ordering) {
                        unsafe { store(self.as_ptr(), value, order) }
                    }
                    #[inline]
                    #[rustc_const_unstable(feature = "const_atomic")]
                    pub const fn swap(&self, value: $value, order: Ordering) -> $value {
                        unsafe { swap(self.as_ptr(), value, order) }
                    }
                    #[inline]
                    #[rustc_const_unstable(feature = "const_atomic")]
                    pub const fn compare_exchange(
                        &self,
                        current: $value,
                        new: $value,
                        success: Ordering,
                        failure: Ordering,
                    ) -> Result<$value, $value> {
                        let order = stronger(success, failure);
                        let found = unsafe { cas(self.as_ptr(), current, new, order) };
                        if found == current { Result::Ok(found) } else { Result::Err(found) }
                    }
                    #[inline]
                    #[rustc_const_unstable(feature = "const_atomic")]
                    pub const fn compare_exchange_weak(
                        &self,
                        current: $value,
                        new: $value,
                        success: Ordering,
                        failure: Ordering,
                    ) -> Result<$value, $value> {
                        self.compare_exchange(current, new, success, failure)
                    }
                    #[inline]
                    #[rustc_const_unstable(feature = "const_atomic")]
                    pub const fn compare_and_swap(&self, current: $value, new: $value, order: Ordering) -> $value {
                        let failure = match order {
                            Ordering::Release => Ordering::Relaxed,
                            Ordering::AcqRel => Ordering::Acquire,
                            order => order,
                        };
                        match self.compare_exchange(current, new, order, failure) {
                            Result::Ok(v) | Result::Err(v) => v,
                        }
                    }
                    #[inline]
                    pub fn try_update(
                        &self,
                        set_order: Ordering,
                        fetch_order: Ordering,
                        mut f: impl FnMut($value) -> Option<$value>,
                    ) -> Result<$value, $value> {
                        let mut now = self.load(fetch_order);
                        while let Option::Some(next) = f(now) {
                            match self.compare_exchange_weak(now, next, set_order, fetch_order) {
                                Result::Err(found) => now = found,
                                done => return done,
                            }
                        }
                        Result::Err(now)
                    }
                    #[inline]
                    pub fn fetch_update<F: FnMut($value) -> Option<$value>>(
                        &self,
                        set_order: Ordering,
                        fetch_order: Ordering,
                        f: F,
                    ) -> Result<$value, $value> {
                        self.try_update(set_order, fetch_order, f)
                    }
                    #[inline]
                    pub fn update(
                        &self,
                        set_order: Ordering,
                        fetch_order: Ordering,
                        mut f: impl FnMut($value) -> $value,
                    ) -> $value {
                        let mut now = self.load(fetch_order);
                        loop {
                            match self.compare_exchange_weak(now, f(now), set_order, fetch_order) {
                                Result::Ok(old) => return old,
                                Result::Err(found) => now = found,
                            }
                        }
                    }
                }
                const impl$(<$param>)? crate::convert::From<$value> for $name$(<$param>)? {
                    #[inline]
                    fn from(v: $value) -> Self { Self::new(v) }
                }
            };
        }

        atomic_type!([] AtomicBool(bool));
        impl AtomicBool {
            #[inline]
            #[rustc_const_unstable(feature = "const_atomic")]
            pub const fn fetch_and(&self, value: bool, order: Ordering) -> bool {
                unsafe { and(self.as_ptr(), value, order) }
            }
            #[inline]
            #[rustc_const_unstable(feature = "const_atomic")]
            pub const fn fetch_or(&self, value: bool, order: Ordering) -> bool {
                unsafe { or(self.as_ptr(), value, order) }
            }
            #[inline]
            #[rustc_const_unstable(feature = "const_atomic")]
            pub const fn fetch_xor(&self, value: bool, order: Ordering) -> bool {
                unsafe { xor(self.as_ptr(), value, order) }
            }
            #[inline]
            #[rustc_const_unstable(feature = "const_atomic")]
            pub const fn fetch_not(&self, order: Ordering) -> bool { self.fetch_xor(true, order) }
            #[inline]
            #[rustc_const_unstable(feature = "const_atomic")]
            pub const fn fetch_nand(&self, value: bool, order: Ordering) -> bool {
                match value {
                    true => self.fetch_xor(true, order),
                    false => self.swap(true, order),
                }
            }
        }

        macro_rules! atomic_ints {
            ($($name:ident $int:ident)*) => {$(
                atomic_type!([] $name($int));
                impl $name {
                    #[inline]
                    #[rustc_const_unstable(feature = "const_atomic")]
                    pub const fn fetch_add(&self, value: $int, order: Ordering) -> $int {
                        unsafe { add(self.as_ptr(), value, order) }
                    }
                    #[inline]
                    #[rustc_const_unstable(feature = "const_atomic")]
                    pub const fn fetch_sub(&self, value: $int, order: Ordering) -> $int {
                        unsafe { sub(self.as_ptr(), value, order) }
                    }
                    #[inline]
                    #[rustc_const_unstable(feature = "const_atomic")]
                    pub const fn fetch_and(&self, value: $int, order: Ordering) -> $int {
                        unsafe { and(self.as_ptr(), value, order) }
                    }
                    #[inline]
                    #[rustc_const_unstable(feature = "const_atomic")]
                    pub const fn fetch_or(&self, value: $int, order: Ordering) -> $int {
                        unsafe { or(self.as_ptr(), value, order) }
                    }
                    #[inline]
                    #[rustc_const_unstable(feature = "const_atomic")]
                    pub const fn fetch_xor(&self, value: $int, order: Ordering) -> $int {
                        unsafe { xor(self.as_ptr(), value, order) }
                    }
                    #[inline]
                    #[rustc_const_unstable(feature = "const_atomic")]
                    pub const fn fetch_nand(&self, value: $int, order: Ordering) -> $int {
                        retry!(self, order, |now| !(now & value))
                    }
                    #[inline]
                    #[rustc_const_unstable(feature = "const_atomic")]
                    pub const fn fetch_max(&self, value: $int, order: Ordering) -> $int {
                        retry!(self, order, |now| if now > value { now } else { value })
                    }
                    #[inline]
                    #[rustc_const_unstable(feature = "const_atomic")]
                    pub const fn fetch_min(&self, value: $int, order: Ordering) -> $int {
                        retry!(self, order, |now| if now < value { now } else { value })
                    }
                }
                const impl crate::default::Default for $name {
                    #[inline]
                    fn default() -> $name { $name::new(0) }
                }
                impl crate::fmt::Debug for $name {
                    fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
                        crate::fmt::Debug::fmt(&self.load(Ordering::Relaxed), f)
                    }
                }
            )*};
        }
        atomic_ints! {
            AtomicI8 i8 AtomicU8 u8 AtomicI16 i16 AtomicU16 u16 AtomicI32 i32 AtomicU32 u32
            AtomicI64 i64 AtomicU64 u64 AtomicIsize isize AtomicUsize usize
        }

        atomic_type!([T] AtomicPtr(*mut T));
        impl<T> AtomicPtr<T> {
            /// The address as a number.
            #[inline]
            const fn bits(&self) -> *mut usize { self.as_ptr() as *mut usize }
            #[inline]
            pub fn fetch_ptr_add(&self, count: usize, order: Ordering) -> *mut T {
                self.fetch_byte_add(count.wrapping_mul(crate::mem::size_of::<T>()), order)
            }
            #[inline]
            pub fn fetch_ptr_sub(&self, count: usize, order: Ordering) -> *mut T {
                self.fetch_byte_sub(count.wrapping_mul(crate::mem::size_of::<T>()), order)
            }
            #[inline]
            pub fn fetch_byte_add(&self, count: usize, order: Ordering) -> *mut T {
                unsafe { add(self.bits(), count, order) as *mut T }
            }
            #[inline]
            pub fn fetch_byte_sub(&self, count: usize, order: Ordering) -> *mut T {
                unsafe { sub(self.bits(), count, order) as *mut T }
            }
            #[inline]
            pub fn fetch_or(&self, bits: usize, order: Ordering) -> *mut T {
                unsafe { or(self.bits(), bits, order) as *mut T }
            }
            #[inline]
            pub fn fetch_and(&self, bits: usize, order: Ordering) -> *mut T {
                unsafe { and(self.bits(), bits, order) as *mut T }
            }
            #[inline]
            pub fn fetch_xor(&self, bits: usize, order: Ordering) -> *mut T {
                unsafe { xor(self.bits(), bits, order) as *mut T }
            }
        }
        const impl<T> crate::default::Default for AtomicPtr<T> {
            fn default() -> AtomicPtr<T> { AtomicPtr::new(crate::ptr::null_mut()) }
        }
        impl<T> crate::fmt::Debug for AtomicPtr<T> {
            fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
                crate::fmt::Debug::fmt(&self.load(Ordering::Relaxed), f)
            }
        }

        pub const ATOMIC_BOOL_INIT: AtomicBool = AtomicBool::new(false);
        impl crate::default::Default for AtomicBool {
            fn default() -> AtomicBool {
                AtomicBool::new(false)
            }
        }
        impl crate::fmt::Debug for AtomicBool {
            fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
                crate::fmt::Debug::fmt(&self.load(Ordering::Relaxed), f)
            }
        }
        pub const ATOMIC_ISIZE_INIT: AtomicIsize = AtomicIsize::new(0);
        pub const ATOMIC_USIZE_INIT: AtomicUsize = AtomicUsize::new(0);

        #[inline]
        pub fn spin_loop_hint() {
            crate::hint::spin_loop();
        }
    }

    /// A reference count of `Arc`. The value `usize::MAX` locks the count of `Weak` pointers.
    pub struct __ArcCount(atomic::AtomicUsize);
    impl __ArcCount {
        const fn new(count: usize) -> __ArcCount { __ArcCount(atomic::AtomicUsize::new(count)) }
        #[inline]
        fn get(&self) -> usize { self.0.load(atomic::Ordering::Acquire) }
        #[inline]
        fn set(&self, count: usize) { self.0.store(count, atomic::Ordering::Release) }
        #[inline]
        fn increment(&self) {
            if self.0.fetch_add(1, atomic::Ordering::Relaxed) > isize::MAX as usize {
                crate::intrinsics::abort();
            }
        }
        /// Adds 1 unless the count is `excluded`; returns whether it did.
        fn increment_unless(&self, excluded: usize) -> bool {
            let mut count = self.0.load(atomic::Ordering::Relaxed);
            while count != excluded {
                let (acquire, relaxed) = (atomic::Ordering::Acquire, atomic::Ordering::Relaxed);
                match self.0.compare_exchange_weak(count, count + 1, acquire, relaxed) {
                    Ok(_) => return true,
                    Err(now) => count = now,
                }
            }
            false
        }
        fn increment_when_unlocked(&self) {
            while !self.increment_unless(usize::MAX) {
                crate::hint::spin_loop();
            }
        }
        fn increment_if_nonzero(&self) -> bool { self.increment_unless(0) }
        /// Whether the count is 0 now.
        #[inline]
        fn decrement(&self) -> bool {
            if self.0.fetch_sub(1, atomic::Ordering::Release) != 1 {
                return false;
            }
            atomic::fence(atomic::Ordering::Acquire);
            true
        }
        /// Replaces the count 1 by `count`; `false` for another count.
        #[inline]
        fn swap_if_one(&self, count: usize) -> bool {
            let (acquire, relaxed) = (atomic::Ordering::Acquire, atomic::Ordering::Relaxed);
            self.0.compare_exchange(1, count, acquire, relaxed).is_ok()
        }
    }

    __shared_pointer!(Arc, ArcInner, __arc_ptr, __ArcCount, crate::any::Any + Send + Sync);

    impl<T: ?Sized + crate::error::Error> crate::error::Error for Arc<T> {
        fn source(&self) -> crate::option::Option<&(dyn crate::error::Error + 'static)> {
            (**self).source()
        }
        fn cause(&self) -> crate::option::Option<&dyn crate::error::Error> { (**self).cause() }
    }

    #[cfg(has_std)]
    pub use crate::__mpsc as mpsc;
    #[cfg(has_std)]
    pub use crate::__sync::{
        Barrier, BarrierWaitResult, Condvar, LazyLock, LockResult, Mutex, MutexGuard, ONCE_INIT, Once,
        OnceLock, OnceState, PoisonError, ReentrantLock, ReentrantLockGuard, RwLock, RwLockReadGuard,
        RwLockWriteGuard, TryLockError, TryLockResult, WaitTimeoutResult,
    };
}

