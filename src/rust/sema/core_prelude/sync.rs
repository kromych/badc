/// Defines the pointer `$Rc` to a shared value and its `Weak`. `$Count` is the counter type, and
/// `$Any` the type of the objects of `Any` that a pointer can be made of.
macro_rules! __shared_pointer {
    ($Rc:ident, $Inner:ident, $ptr:ident, $Count:ident, $Any:ty) => {
        use crate::alloc::Layout;
        use crate::borrow::{Borrow, Cow, ToOwned};
        use crate::boxed::Box;
        use crate::clone::CloneToUninit;
        use crate::fmt;
        use crate::mem::{self, MaybeUninit};
        use crate::vec::Vec;

        #[repr(C)]
        pub struct $Inner<T: ?Sized> {
            strong: $Count,
            /// The number of `Weak` pointers, plus one while a strong pointer exists.
            weak: $Count,
            value: T,
        }

        #[repr(transparent)]
        #[rustc_layout_scalar_valid_range_start(1)]
        pub struct $Rc<T: ?Sized> {
            $ptr: *mut $Inner<T>,
        }

        /// `Weak::new` has no allocation; its address is `usize::MAX`.
        #[repr(transparent)]
        pub struct Weak<T: ?Sized> {
            $ptr: *mut $Inner<T>,
        }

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
                let inner = $Inner { strong: $Count::new(1), weak: $Count::new(1), value };
                $Rc { $ptr: Box::into_raw(Box::new(inner)) }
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
                    $Rc { $ptr: ptr }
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
                    $Rc { $ptr: ptr }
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
                if $Rc::is_unique(this) { unsafe { Some(&mut (*this.$ptr).value) } } else { None }
            }
            pub unsafe fn get_mut_unchecked(this: &mut $Rc<T>) -> &mut T {
                unsafe { &mut (*this.$ptr).value }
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
                unsafe { $Rc { $ptr: __inner_of(ptr) } }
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
                    value.clone_to_uninit(&raw mut (*ptr).value as *mut u8);
                    $Rc { $ptr: ptr }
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
                    &mut (*this.$ptr).value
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
                unsafe { $Rc { $ptr: __allocate(layout, like) } }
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

        impl $Rc<$Any> {
            pub fn downcast<T: crate::any::Any>(self) -> Result<$Rc<T>, $Rc<$Any>> {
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
                $Rc { $ptr: self.$ptr }
            }
        }
        unsafe impl<T: ?Sized> crate::ops::DerefPure for $Rc<T> {}
        impl<T: ?Sized> crate::ops::Deref for $Rc<T> {
            type Target = T;
            #[inline]
            fn deref(&self) -> &T {
                unsafe { &(*self.$ptr).value }
            }
        }
        impl<T: ?Sized> Drop for $Rc<T> {
            #[inline]
            fn drop(&mut self) {
                unsafe {
                    if (*self.$ptr).strong.decrement() {
                        let _weak = Weak { $ptr: self.$ptr };
                        crate::ptr::drop_in_place(&raw mut (*self.$ptr).value);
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
            fn eq(&self, other: &$Rc<T>) -> bool { **self == **other }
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
            fn default() -> $Rc<T> { $Rc::new(T::default()) }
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
                    crate::boxed::__free(ptr);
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
                Some($Rc { $ptr: self.$ptr })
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
        impl<T: ?Sized> Drop for Weak<T> {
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

        #[rustc_intrinsic]
        #[inline(always)]
        unsafe fn __atomic_fence_acquire() {}
        #[rustc_intrinsic]
        #[inline(always)]
        unsafe fn __atomic_fence_release() {}
        #[rustc_intrinsic]
        #[inline(always)]
        unsafe fn __atomic_fence_acqrel() {}
        #[rustc_intrinsic]
        #[inline(always)]
        unsafe fn __atomic_fence_seqcst() {}
        #[rustc_intrinsic]
        #[inline(always)]
        unsafe fn __atomic_compiler_fence() {}

        #[rustc_intrinsic]
        #[inline(always)]
        unsafe fn __atomic_load_relaxed<T>(p: *const T) -> T { unsafe { *p } }
        #[rustc_intrinsic]
        #[inline(always)]
        unsafe fn __atomic_load_acquire<T>(p: *const T) -> T { unsafe { *p } }
        #[rustc_intrinsic]
        #[inline(always)]
        unsafe fn __atomic_load_seqcst<T>(p: *const T) -> T { unsafe { *p } }

        #[rustc_intrinsic]
        #[inline(always)]
        unsafe fn __atomic_store_relaxed<T>(p: *mut T, v: T) { unsafe { *p = v; } }
        #[rustc_intrinsic]
        #[inline(always)]
        unsafe fn __atomic_store_release<T>(p: *mut T, v: T) { unsafe { *p = v; } }
        #[rustc_intrinsic]
        #[inline(always)]
        unsafe fn __atomic_store_seqcst<T>(p: *mut T, v: T) { unsafe { *p = v; } }

        macro_rules! decl_atomic_rmw_stubs {
            ($($op:ident),*) => {
                $(
                    #[rustc_intrinsic]
                    #[inline(always)]
                    unsafe fn $op<T>(p: *mut T, v: T) -> T {
                        unsafe { let old = *p; *p = v; old }
                    }
                )*
            };
        }
        decl_atomic_rmw_stubs!(
            __atomic_xchg_relaxed, __atomic_xchg_acquire, __atomic_xchg_release, __atomic_xchg_acqrel, __atomic_xchg_seqcst,
            __atomic_add_relaxed, __atomic_add_acquire, __atomic_add_release, __atomic_add_acqrel, __atomic_add_seqcst,
            __atomic_sub_relaxed, __atomic_sub_acquire, __atomic_sub_release, __atomic_sub_acqrel, __atomic_sub_seqcst,
            __atomic_and_relaxed, __atomic_and_acquire, __atomic_and_release, __atomic_and_acqrel, __atomic_and_seqcst,
            __atomic_or_relaxed, __atomic_or_acquire, __atomic_or_release, __atomic_or_acqrel, __atomic_or_seqcst,
            __atomic_xor_relaxed, __atomic_xor_acquire, __atomic_xor_release, __atomic_xor_acqrel, __atomic_xor_seqcst
        );

        macro_rules! decl_atomic_cas_stubs {
            ($($op:ident),*) => {
                $(
                    #[rustc_intrinsic]
                    #[inline(always)]
                    unsafe fn $op<T>(p: *mut T, _cur: T, new: T) -> T {
                        unsafe { let old = *p; *p = new; old }
                    }
                )*
            };
        }
        decl_atomic_cas_stubs!(
            __atomic_cas_relaxed, __atomic_cas_acquire, __atomic_cas_release, __atomic_cas_acqrel, __atomic_cas_seqcst
        );

        #[inline]
        pub const fn fence(order: Ordering) {
            unsafe {
                match order {
                    Ordering::Relaxed => {}
                    Ordering::Acquire => __atomic_fence_acquire(),
                    Ordering::Release => __atomic_fence_release(),
                    Ordering::AcqRel => __atomic_fence_acqrel(),
                    Ordering::SeqCst => __atomic_fence_seqcst(),
                }
            }
        }
        #[inline]
        pub const fn compiler_fence(_order: Ordering) {
            unsafe { __atomic_compiler_fence(); }
        }

        #[inline]
        fn __combine_cas_order(success: Ordering, failure: Ordering) -> Ordering {
            match (success, failure) {
                (Ordering::SeqCst, _) | (_, Ordering::SeqCst) => Ordering::SeqCst,
                (Ordering::AcqRel, _) => Ordering::AcqRel,
                (Ordering::Release, Ordering::Acquire) => Ordering::AcqRel,
                (Ordering::Release, _) => Ordering::Release,
                (Ordering::Acquire, _) | (_, Ordering::Acquire) => Ordering::Acquire,
                _ => Ordering::Relaxed,
            }
        }

        #[repr(transparent)]
        pub struct AtomicBool {
            v: UnsafeCell<bool>,
        }
        impl AtomicBool {
            #[inline]
            pub const fn new(v: bool) -> AtomicBool {
                AtomicBool { v: UnsafeCell::new(v) }
            }
            #[inline]
            pub const fn as_ptr(&self) -> *mut bool {
                self.v.get()
            }
            #[inline]
            pub const unsafe fn from_ptr<'a>(ptr: *mut bool) -> &'a AtomicBool {
                unsafe { &*(ptr as *const AtomicBool) }
            }
            #[inline]
            pub const fn load(&self, order: Ordering) -> bool {
                let p = self.v.get() as *const bool;
                unsafe {
                    match order {
                        Ordering::Relaxed => __atomic_load_relaxed(p),
                        Ordering::Acquire => __atomic_load_acquire(p),
                        _ => __atomic_load_seqcst(p),
                    }
                }
            }
            #[inline]
            pub const fn store(&self, val: bool, order: Ordering) {
                let p = self.v.get();
                unsafe {
                    match order {
                        Ordering::Relaxed => __atomic_store_relaxed(p, val),
                        Ordering::Release => __atomic_store_release(p, val),
                        _ => __atomic_store_seqcst(p, val),
                    }
                }
            }
            #[inline]
            pub const fn swap(&self, val: bool, order: Ordering) -> bool {
                let p = self.v.get();
                unsafe {
                    match order {
                        Ordering::Relaxed => __atomic_xchg_relaxed(p, val),
                        Ordering::Acquire => __atomic_xchg_acquire(p, val),
                        Ordering::Release => __atomic_xchg_release(p, val),
                        Ordering::AcqRel => __atomic_xchg_acqrel(p, val),
                        Ordering::SeqCst => __atomic_xchg_seqcst(p, val),
                    }
                }
            }
            #[inline]
            pub const fn compare_exchange(&self, current: bool, new: bool, s: Ordering, f: Ordering) -> Result<bool, bool> {
                let p = self.v.get();
                let ord = __combine_cas_order(s, f);
                let prev = unsafe {
                    match ord {
                        Ordering::Relaxed => __atomic_cas_relaxed(p, current, new),
                        Ordering::Acquire => __atomic_cas_acquire(p, current, new),
                        Ordering::Release => __atomic_cas_release(p, current, new),
                        Ordering::AcqRel => __atomic_cas_acqrel(p, current, new),
                        Ordering::SeqCst => __atomic_cas_seqcst(p, current, new),
                    }
                };
                if prev == current {
                    Result::Ok(prev)
                } else {
                    Result::Err(prev)
                }
            }
            #[inline]
            pub const fn compare_exchange_weak(&self, current: bool, new: bool, s: Ordering, f: Ordering) -> Result<bool, bool> {
                self.compare_exchange(current, new, s, f)
            }
            #[inline]
            pub const fn compare_and_swap(&self, current: bool, new: bool, order: Ordering) -> bool {
                match self.compare_exchange(current, new, order, order) {
                    Result::Ok(v) | Result::Err(v) => v,
                }
            }
            #[inline]
            pub const fn fetch_and(&self, val: bool, order: Ordering) -> bool {
                let mut cur = self.load(Ordering::Relaxed);
                loop {
                    let next = cur & val;
                    match self.compare_exchange_weak(cur, next, order, Ordering::Relaxed) {
                        Result::Ok(prev) => return prev,
                        Result::Err(observed) => cur = observed,
                    }
                }
            }
            #[inline]
            pub const fn fetch_nand(&self, val: bool, order: Ordering) -> bool {
                let mut cur = self.load(Ordering::Relaxed);
                loop {
                    let next = !(cur & val);
                    match self.compare_exchange_weak(cur, next, order, Ordering::Relaxed) {
                        Result::Ok(prev) => return prev,
                        Result::Err(observed) => cur = observed,
                    }
                }
            }
            #[inline]
            pub const fn fetch_or(&self, val: bool, order: Ordering) -> bool {
                let mut cur = self.load(Ordering::Relaxed);
                loop {
                    let next = cur | val;
                    match self.compare_exchange_weak(cur, next, order, Ordering::Relaxed) {
                        Result::Ok(prev) => return prev,
                        Result::Err(observed) => cur = observed,
                    }
                }
            }
            #[inline]
            pub const fn fetch_xor(&self, val: bool, order: Ordering) -> bool {
                let mut cur = self.load(Ordering::Relaxed);
                loop {
                    let next = cur ^ val;
                    match self.compare_exchange_weak(cur, next, order, Ordering::Relaxed) {
                        Result::Ok(prev) => return prev,
                        Result::Err(observed) => cur = observed,
                    }
                }
            }
            pub fn fetch_update<F: FnMut(bool) -> crate::option::Option<bool>>(
                &self,
                set_order: Ordering,
                fetch_order: Ordering,
                mut f: F,
            ) -> Result<bool, bool> {
                let mut prev = self.load(fetch_order);
                loop {
                    match f(prev) {
                        crate::option::Option::Some(next) => {
                            match self.compare_exchange_weak(prev, next, set_order, fetch_order) {
                                Result::Ok(v) => return Result::Ok(v),
                                Result::Err(cur) => prev = cur,
                            }
                        }
                        crate::option::Option::None => return Result::Err(prev),
                    }
                }
            }
            pub fn try_update<F: FnMut(bool) -> crate::option::Option<bool>>(
                &self,
                set_order: Ordering,
                fetch_order: Ordering,
                f: F,
            ) -> Result<bool, bool> {
                self.fetch_update(set_order, fetch_order, f)
            }
            pub fn update<F: FnMut(bool) -> bool>(
                &self,
                set_order: Ordering,
                fetch_order: Ordering,
                mut f: F,
            ) -> bool {
                let mut prev = self.load(fetch_order);
                loop {
                    let next = f(prev);
                    match self.compare_exchange_weak(prev, next, set_order, fetch_order) {
                        Result::Ok(v) => return v,
                        Result::Err(cur) => prev = cur,
                    }
                }
            }
            #[inline]
            pub const fn into_inner(self) -> bool {
                self.v.into_inner()
            }
            #[inline]
            pub const fn get_mut(&mut self) -> &mut bool {
                self.v.get_mut()
            }
        }

        macro_rules! impl_atomic_int {
            ($name:ident, $ty:ty) => {
                #[repr(transparent)]
                pub struct $name {
                    v: UnsafeCell<$ty>,
                }
                impl $name {
                    #[inline]
                    pub const fn new(v: $ty) -> $name {
                        $name { v: UnsafeCell::new(v) }
                    }
                    #[inline]
                    pub fn load(&self, order: Ordering) -> $ty {
                        let p = self.v.get() as *const $ty;
                        unsafe {
                            match order {
                                Ordering::Relaxed => __atomic_load_relaxed(p),
                                Ordering::Acquire => __atomic_load_acquire(p),
                                _ => __atomic_load_seqcst(p),
                            }
                        }
                    }
                    #[inline]
                    pub fn store(&self, val: $ty, order: Ordering) {
                        let p = self.v.get();
                        unsafe {
                            match order {
                                Ordering::Relaxed => __atomic_store_relaxed(p, val),
                                Ordering::Release => __atomic_store_release(p, val),
                                _ => __atomic_store_seqcst(p, val),
                            }
                        }
                    }
                    #[inline]
                    pub fn swap(&self, val: $ty, order: Ordering) -> $ty {
                        let p = self.v.get();
                        unsafe {
                            match order {
                                Ordering::Relaxed => __atomic_xchg_relaxed(p, val),
                                Ordering::Acquire => __atomic_xchg_acquire(p, val),
                                Ordering::Release => __atomic_xchg_release(p, val),
                                Ordering::AcqRel => __atomic_xchg_acqrel(p, val),
                                Ordering::SeqCst => __atomic_xchg_seqcst(p, val),
                            }
                        }
                    }
                    #[inline]
                    pub fn fetch_add(&self, val: $ty, order: Ordering) -> $ty {
                        let p = self.v.get();
                        unsafe {
                            match order {
                                Ordering::Relaxed => __atomic_add_relaxed(p, val),
                                Ordering::Acquire => __atomic_add_acquire(p, val),
                                Ordering::Release => __atomic_add_release(p, val),
                                Ordering::AcqRel => __atomic_add_acqrel(p, val),
                                Ordering::SeqCst => __atomic_add_seqcst(p, val),
                            }
                        }
                    }
                    #[inline]
                    pub fn fetch_sub(&self, val: $ty, order: Ordering) -> $ty {
                        let p = self.v.get();
                        unsafe {
                            match order {
                                Ordering::Relaxed => __atomic_sub_relaxed(p, val),
                                Ordering::Acquire => __atomic_sub_acquire(p, val),
                                Ordering::Release => __atomic_sub_release(p, val),
                                Ordering::AcqRel => __atomic_sub_acqrel(p, val),
                                Ordering::SeqCst => __atomic_sub_seqcst(p, val),
                            }
                        }
                    }
                    #[inline]
                    pub fn fetch_and(&self, val: $ty, order: Ordering) -> $ty {
                        let p = self.v.get();
                        unsafe {
                            match order {
                                Ordering::Relaxed => __atomic_and_relaxed(p, val),
                                Ordering::Acquire => __atomic_and_acquire(p, val),
                                Ordering::Release => __atomic_and_release(p, val),
                                Ordering::AcqRel => __atomic_and_acqrel(p, val),
                                Ordering::SeqCst => __atomic_and_seqcst(p, val),
                            }
                        }
                    }
                    #[inline]
                    pub fn fetch_or(&self, val: $ty, order: Ordering) -> $ty {
                        let p = self.v.get();
                        unsafe {
                            match order {
                                Ordering::Relaxed => __atomic_or_relaxed(p, val),
                                Ordering::Acquire => __atomic_or_acquire(p, val),
                                Ordering::Release => __atomic_or_release(p, val),
                                Ordering::AcqRel => __atomic_or_acqrel(p, val),
                                Ordering::SeqCst => __atomic_or_seqcst(p, val),
                            }
                        }
                    }
                    #[inline]
                    pub fn fetch_xor(&self, val: $ty, order: Ordering) -> $ty {
                        let p = self.v.get();
                        unsafe {
                            match order {
                                Ordering::Relaxed => __atomic_xor_relaxed(p, val),
                                Ordering::Acquire => __atomic_xor_acquire(p, val),
                                Ordering::Release => __atomic_xor_release(p, val),
                                Ordering::AcqRel => __atomic_xor_acqrel(p, val),
                                Ordering::SeqCst => __atomic_xor_seqcst(p, val),
                            }
                        }
                    }
                    #[inline]
                    pub fn fetch_nand(&self, val: $ty, order: Ordering) -> $ty {
                        let mut cur = self.load(Ordering::Relaxed);
                        loop {
                            let next = !(cur & val);
                            match self.compare_exchange_weak(cur, next, order, Ordering::Relaxed) {
                                Result::Ok(prev) => return prev,
                                Result::Err(observed) => cur = observed,
                            }
                        }
                    }
                    #[inline]
                    pub fn fetch_max(&self, val: $ty, order: Ordering) -> $ty {
                        let mut cur = self.load(Ordering::Relaxed);
                        loop {
                            let next = if val > cur { val } else { cur };
                            match self.compare_exchange_weak(cur, next, order, Ordering::Relaxed) {
                                Result::Ok(prev) => return prev,
                                Result::Err(observed) => cur = observed,
                            }
                        }
                    }
                    #[inline]
                    pub fn fetch_min(&self, val: $ty, order: Ordering) -> $ty {
                        let mut cur = self.load(Ordering::Relaxed);
                        loop {
                            let next = if val < cur { val } else { cur };
                            match self.compare_exchange_weak(cur, next, order, Ordering::Relaxed) {
                                Result::Ok(prev) => return prev,
                                Result::Err(observed) => cur = observed,
                            }
                        }
                    }
                    #[inline]
                    pub fn compare_exchange(&self, current: $ty, new: $ty, s: Ordering, f: Ordering) -> Result<$ty, $ty> {
                        let p = self.v.get();
                        let ord = __combine_cas_order(s, f);
                        let prev = unsafe {
                            match ord {
                                Ordering::Relaxed => __atomic_cas_relaxed(p, current, new),
                                Ordering::Acquire => __atomic_cas_acquire(p, current, new),
                                Ordering::Release => __atomic_cas_release(p, current, new),
                                Ordering::AcqRel => __atomic_cas_acqrel(p, current, new),
                                Ordering::SeqCst => __atomic_cas_seqcst(p, current, new),
                            }
                        };
                        if prev == current {
                            Result::Ok(prev)
                        } else {
                            Result::Err(prev)
                        }
                    }
                    #[inline]
                    pub fn compare_exchange_weak(&self, current: $ty, new: $ty, s: Ordering, f: Ordering) -> Result<$ty, $ty> {
                        self.compare_exchange(current, new, s, f)
                    }
                    #[inline]
                    pub fn compare_and_swap(&self, current: $ty, new: $ty, order: Ordering) -> $ty {
                        match self.compare_exchange(current, new, order, order) {
                            Result::Ok(v) | Result::Err(v) => v,
                        }
                    }
                    pub fn fetch_update<F: FnMut($ty) -> crate::option::Option<$ty>>(
                        &self,
                        set_order: Ordering,
                        fetch_order: Ordering,
                        mut f: F,
                    ) -> Result<$ty, $ty> {
                        let mut prev = self.load(fetch_order);
                        loop {
                            match f(prev) {
                                crate::option::Option::Some(next) => {
                                    match self.compare_exchange_weak(prev, next, set_order, fetch_order) {
                                        Result::Ok(v) => return Result::Ok(v),
                                        Result::Err(cur) => prev = cur,
                                    }
                                }
                                crate::option::Option::None => return Result::Err(prev),
                            }
                        }
                    }
                    pub fn try_update<F: FnMut($ty) -> crate::option::Option<$ty>>(
                        &self,
                        set_order: Ordering,
                        fetch_order: Ordering,
                        f: F,
                    ) -> Result<$ty, $ty> {
                        self.fetch_update(set_order, fetch_order, f)
                    }
                    pub fn update<F: FnMut($ty) -> $ty>(
                        &self,
                        set_order: Ordering,
                        fetch_order: Ordering,
                        mut f: F,
                    ) -> $ty {
                        let mut prev = self.load(fetch_order);
                        loop {
                            let next = f(prev);
                            match self.compare_exchange_weak(prev, next, set_order, fetch_order) {
                                Result::Ok(v) => return v,
                                Result::Err(cur) => prev = cur,
                            }
                        }
                    }
                    #[inline]
                    pub fn into_inner(self) -> $ty {
                        self.v.into_inner()
                    }
                    #[inline]
                    pub fn get_mut(&mut self) -> &mut $ty {
                        self.v.get_mut()
                    }
                    #[inline]
                    pub const fn as_ptr(&self) -> *mut $ty {
                        self.v.get()
                    }
                    #[inline]
                    pub unsafe fn from_ptr(ptr: *mut $ty) -> &$name {
                        unsafe { &*(ptr as *const $name) }
                    }
                }
                impl crate::default::Default for $name {
                    #[inline]
                    fn default() -> $name {
                        $name::new(0)
                    }
                }
                impl crate::convert::From<$ty> for $name {
                    #[inline]
                    fn from(v: $ty) -> $name {
                        $name::new(v)
                    }
                }
                impl crate::fmt::Debug for $name {
                    fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
                        crate::fmt::Debug::fmt(&self.load(Ordering::Relaxed), f)
                    }
                }
            };
        }

        impl_atomic_int!(AtomicI8, i8);
        impl_atomic_int!(AtomicU8, u8);
        impl_atomic_int!(AtomicI16, i16);
        impl_atomic_int!(AtomicU16, u16);
        impl_atomic_int!(AtomicI32, i32);
        impl_atomic_int!(AtomicU32, u32);
        impl_atomic_int!(AtomicI64, i64);
        impl_atomic_int!(AtomicU64, u64);
        impl_atomic_int!(AtomicIsize, isize);
        impl_atomic_int!(AtomicUsize, usize);

        #[repr(transparent)]
        pub struct AtomicPtr<T> {
            p: UnsafeCell<*mut T>,
        }
        impl<T> AtomicPtr<T> {
            #[inline]
            pub const fn new(p: *mut T) -> AtomicPtr<T> {
                AtomicPtr { p: UnsafeCell::new(p) }
            }
            #[inline]
            pub const fn as_ptr(&self) -> *mut *mut T {
                self.p.get()
            }
            #[inline]
            pub const fn get_mut(&mut self) -> &mut *mut T {
                self.p.get_mut()
            }
            #[inline]
            pub const fn into_inner(self) -> *mut T {
                self.p.into_inner()
            }
            #[inline]
            pub const unsafe fn from_ptr(ptr: *mut *mut T) -> &AtomicPtr<T> {
                unsafe { &*(ptr as *const AtomicPtr<T>) }
            }
            #[inline]
            pub const fn load(&self, order: Ordering) -> *mut T {
                let p = self.p.get() as *const usize;
                let v = unsafe {
                    match order {
                        Ordering::Relaxed => __atomic_load_relaxed(p),
                        Ordering::Acquire => __atomic_load_acquire(p),
                        _ => __atomic_load_seqcst(p),
                    }
                };
                v as *mut T
            }
            #[inline]
            pub const fn store(&self, ptr: *mut T, order: Ordering) {
                let p = self.p.get() as *mut usize;
                let val = ptr as usize;
                unsafe {
                    match order {
                        Ordering::Relaxed => __atomic_store_relaxed(p, val),
                        Ordering::Release => __atomic_store_release(p, val),
                        _ => __atomic_store_seqcst(p, val),
                    }
                }
            }
            #[inline]
            pub const fn swap(&self, ptr: *mut T, order: Ordering) -> *mut T {
                let p = self.p.get() as *mut usize;
                let val = ptr as usize;
                let old = unsafe {
                    match order {
                        Ordering::Relaxed => __atomic_xchg_relaxed(p, val),
                        Ordering::Acquire => __atomic_xchg_acquire(p, val),
                        Ordering::Release => __atomic_xchg_release(p, val),
                        Ordering::AcqRel => __atomic_xchg_acqrel(p, val),
                        Ordering::SeqCst => __atomic_xchg_seqcst(p, val),
                    }
                };
                old as *mut T
            }
            #[inline]
            pub fn compare_exchange(
                &self,
                current: *mut T,
                new: *mut T,
                success: Ordering,
                failure: Ordering,
            ) -> crate::result::Result<*mut T, *mut T> {
                let p = self.p.get() as *mut usize;
                let cur_u = current as usize;
                let new_u = new as usize;
                let ord = __combine_cas_order(success, failure);
                let prev = unsafe {
                    match ord {
                        Ordering::Relaxed => __atomic_cas_relaxed(p, cur_u, new_u),
                        Ordering::Acquire => __atomic_cas_acquire(p, cur_u, new_u),
                        Ordering::Release => __atomic_cas_release(p, cur_u, new_u),
                        Ordering::AcqRel => __atomic_cas_acqrel(p, cur_u, new_u),
                        Ordering::SeqCst => __atomic_cas_seqcst(p, cur_u, new_u),
                    }
                };
                if prev == cur_u {
                    crate::result::Result::Ok(prev as *mut T)
                } else {
                    crate::result::Result::Err(prev as *mut T)
                }
            }
            #[inline]
            pub fn compare_exchange_weak(
                &self,
                current: *mut T,
                new: *mut T,
                success: Ordering,
                failure: Ordering,
            ) -> crate::result::Result<*mut T, *mut T> {
                self.compare_exchange(current, new, success, failure)
            }
            #[inline]
            pub fn compare_and_swap(&self, current: *mut T, new: *mut T, order: Ordering) -> *mut T {
                match self.compare_exchange(current, new, order, order) {
                    crate::result::Result::Ok(v) | crate::result::Result::Err(v) => v,
                }
            }
            pub fn fetch_update<F: FnMut(*mut T) -> crate::option::Option<*mut T>>(
                &self,
                set_order: Ordering,
                fetch_order: Ordering,
                mut f: F,
            ) -> crate::result::Result<*mut T, *mut T> {
                let mut prev = self.load(fetch_order);
                loop {
                    match f(prev) {
                        crate::option::Option::Some(next) => {
                            match self.compare_exchange_weak(prev, next, set_order, fetch_order) {
                                crate::result::Result::Ok(v) => return crate::result::Result::Ok(v),
                                crate::result::Result::Err(cur) => prev = cur,
                            }
                        }
                        crate::option::Option::None => return crate::result::Result::Err(prev),
                    }
                }
            }
            pub fn update<F: FnMut(*mut T) -> *mut T>(
                &self,
                set_order: Ordering,
                fetch_order: Ordering,
                mut f: F,
            ) -> *mut T {
                let mut prev = self.load(fetch_order);
                loop {
                    let next = f(prev);
                    match self.compare_exchange_weak(prev, next, set_order, fetch_order) {
                        crate::result::Result::Ok(v) => return v,
                        crate::result::Result::Err(cur) => prev = cur,
                    }
                }
            }
            #[inline]
            pub fn fetch_byte_add(&self, val: usize, order: Ordering) -> *mut T {
                let p = self.p.get() as *mut usize;
                let old = unsafe {
                    match order {
                        Ordering::Relaxed => __atomic_add_relaxed(p, val),
                        Ordering::Acquire => __atomic_add_acquire(p, val),
                        Ordering::Release => __atomic_add_release(p, val),
                        Ordering::AcqRel => __atomic_add_acqrel(p, val),
                        Ordering::SeqCst => __atomic_add_seqcst(p, val),
                    }
                };
                old as *mut T
            }
            #[inline]
            pub fn fetch_byte_sub(&self, val: usize, order: Ordering) -> *mut T {
                let p = self.p.get() as *mut usize;
                let old = unsafe {
                    match order {
                        Ordering::Relaxed => __atomic_sub_relaxed(p, val),
                        Ordering::Acquire => __atomic_sub_acquire(p, val),
                        Ordering::Release => __atomic_sub_release(p, val),
                        Ordering::AcqRel => __atomic_sub_acqrel(p, val),
                        Ordering::SeqCst => __atomic_sub_seqcst(p, val),
                    }
                };
                old as *mut T
            }
            #[inline]
            pub fn fetch_ptr_add(&self, val: usize, order: Ordering) -> *mut T {
                self.fetch_byte_add(val.wrapping_mul(crate::mem::size_of::<T>()), order)
            }
            #[inline]
            pub fn fetch_ptr_sub(&self, val: usize, order: Ordering) -> *mut T {
                self.fetch_byte_sub(val.wrapping_mul(crate::mem::size_of::<T>()), order)
            }
            #[inline]
            pub fn fetch_and(&self, val: usize, order: Ordering) -> *mut T {
                let p = self.p.get() as *mut usize;
                let old = unsafe {
                    match order {
                        Ordering::Relaxed => __atomic_and_relaxed(p, val),
                        Ordering::Acquire => __atomic_and_acquire(p, val),
                        Ordering::Release => __atomic_and_release(p, val),
                        Ordering::AcqRel => __atomic_and_acqrel(p, val),
                        Ordering::SeqCst => __atomic_and_seqcst(p, val),
                    }
                };
                old as *mut T
            }
            #[inline]
            pub fn fetch_or(&self, val: usize, order: Ordering) -> *mut T {
                let p = self.p.get() as *mut usize;
                let old = unsafe {
                    match order {
                        Ordering::Relaxed => __atomic_or_relaxed(p, val),
                        Ordering::Acquire => __atomic_or_acquire(p, val),
                        Ordering::Release => __atomic_or_release(p, val),
                        Ordering::AcqRel => __atomic_or_acqrel(p, val),
                        Ordering::SeqCst => __atomic_or_seqcst(p, val),
                    }
                };
                old as *mut T
            }
            #[inline]
            pub fn fetch_xor(&self, val: usize, order: Ordering) -> *mut T {
                let p = self.p.get() as *mut usize;
                let old = unsafe {
                    match order {
                        Ordering::Relaxed => __atomic_xor_relaxed(p, val),
                        Ordering::Acquire => __atomic_xor_acquire(p, val),
                        Ordering::Release => __atomic_xor_release(p, val),
                        Ordering::AcqRel => __atomic_xor_acqrel(p, val),
                        Ordering::SeqCst => __atomic_xor_seqcst(p, val),
                    }
                };
                old as *mut T
            }
            pub fn try_update<F: FnMut(*mut T) -> crate::option::Option<*mut T>>(
                &self,
                set_order: Ordering,
                fetch_order: Ordering,
                f: F,
            ) -> crate::result::Result<*mut T, *mut T> {
                self.fetch_update(set_order, fetch_order, f)
            }
        }
        impl<T> crate::default::Default for AtomicPtr<T> {
            fn default() -> AtomicPtr<T> {
                AtomicPtr::new(0 as *mut T)
            }
        }
        impl<T> crate::fmt::Debug for AtomicPtr<T> {
            fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
                crate::fmt::Debug::fmt(&(self.load(Ordering::Relaxed) as usize), f)
            }
        }
        const impl<T> crate::convert::From<*mut T> for AtomicPtr<T> {
            #[inline]
            fn from(p: *mut T) -> AtomicPtr<T> {
                AtomicPtr::new(p)
            }
        }

        pub const ATOMIC_BOOL_INIT: AtomicBool = AtomicBool::new(false);
        impl crate::default::Default for AtomicBool {
            fn default() -> AtomicBool {
                AtomicBool::new(false)
            }
        }
        const impl crate::convert::From<bool> for AtomicBool {
            #[inline]
            fn from(b: bool) -> AtomicBool {
                AtomicBool::new(b)
            }
        }
        impl crate::fmt::Debug for AtomicBool {
            fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
                crate::fmt::Debug::fmt(&self.load(Ordering::Relaxed), f)
            }
        }
        pub const ATOMIC_ISIZE_INIT: AtomicIsize = AtomicIsize::new(0);
        pub const ATOMIC_USIZE_INIT: AtomicUsize = AtomicUsize::new(0);
        pub const ATOMIC_I32_INIT: AtomicI32 = AtomicI32::new(0);
        pub const ATOMIC_U32_INIT: AtomicU32 = AtomicU32::new(0);
        pub const ATOMIC_U64_INIT: AtomicU64 = AtomicU64::new(0);
        pub const ATOMIC_U8_INIT: AtomicU8 = AtomicU8::new(0);

        #[inline]
        pub fn spin_loop_hint() {
            crate::hint::spin_loop();
        }
    }

    #[cfg(not(badc_next))]
    #[cfg(not(target_os = "windows"))]
    unsafe extern "C" {
        fn sched_yield() -> i32;
        fn usleep(usec: u32) -> i32;
    }
    #[cfg(not(badc_next))]
    #[cfg(target_os = "windows")]
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SwitchToThread() -> i32;
        fn Sleep(dwMilliseconds: u32);
    }

    #[cfg(not(badc_next))]
    #[cold]
    #[inline(never)]
    fn __spin_wait(iters: u32) {
        if iters < 32 {
            crate::hint::spin_loop();
        } else if iters < 256 {
            #[cfg(not(target_os = "windows"))]
            unsafe { let _ = sched_yield(); }
            #[cfg(target_os = "windows")]
            unsafe { let _ = SwitchToThread(); }
        } else {
            #[cfg(not(target_os = "windows"))]
            unsafe { let _ = usleep(50); }
            #[cfg(target_os = "windows")]
            unsafe { Sleep(1); }
        }
    }

    #[cfg(not(badc_next))]
    #[cold]
    #[inline(never)]
    fn __lock_u32_contended(lock: &atomic::AtomicU32) {
        let mut iters: u32 = 0;
        loop {
            if lock.load(atomic::Ordering::Relaxed) == 0 {
                if lock
                    .compare_exchange_weak(
                        0,
                        1,
                        atomic::Ordering::Acquire,
                        atomic::Ordering::Relaxed,
                    )
                    .is_ok()
                {
                    return;
                }
            }
            __spin_wait(iters);
            if iters < 1000 {
                iters += 1;
            }
        }
    }

    #[cfg(not(badc_next))]
    #[inline]
    fn __lock_u32(lock: &atomic::AtomicU32) {
        if lock
            .compare_exchange(
                0,
                1,
                atomic::Ordering::Acquire,
                atomic::Ordering::Relaxed,
            )
            .is_err()
        {
            __lock_u32_contended(lock);
        }
    }

    #[cfg(not(badc_next))]
    #[inline]
    fn __unlock_u32(lock: &atomic::AtomicU32) {
        lock.store(0, atomic::Ordering::Release);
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
                crate::process::abort();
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

    __shared_pointer!(Arc, ArcInner, __arc_ptr, __ArcCount, dyn crate::any::Any + Send + Sync);

    impl<T: ?Sized + crate::error::Error> crate::error::Error for Arc<T> {
        fn source(&self) -> crate::option::Option<&dyn crate::error::Error> { (**self).source() }
    }

    #[cfg(not(badc_next))]
    pub struct PoisonError<T> {
        guard: T,
    }
    #[cfg(not(badc_next))]
    impl<T> PoisonError<T> {
        pub fn new(guard: T) -> PoisonError<T> {
            PoisonError { guard }
        }
        pub fn into_inner(self) -> T {
            self.guard
        }
        pub fn get_ref(&self) -> &T {
            &self.guard
        }
        pub fn get_mut(&mut self) -> &mut T {
            &mut self.guard
        }
    }
    #[cfg(not(badc_next))]
    impl<T> crate::fmt::Debug for PoisonError<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Write::write_str(f, "PoisonError { .. }")
        }
    }
    #[cfg(not(badc_next))]
    impl<T> crate::fmt::Display for PoisonError<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Write::write_str(f, "poisoned lock: another task failed inside")
        }
    }

    #[cfg(not(badc_next))]
    pub enum TryLockError<T> {
        Poisoned(PoisonError<T>),
        WouldBlock,
    }
    #[cfg(not(badc_next))]
    impl<T> crate::fmt::Debug for TryLockError<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            match self {
                TryLockError::Poisoned(_) => crate::fmt::Write::write_str(f, "Poisoned(..)"),
                TryLockError::WouldBlock => crate::fmt::Write::write_str(f, "WouldBlock"),
            }
        }
    }
    #[cfg(not(badc_next))]
    impl<T> crate::fmt::Display for TryLockError<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            match self {
                TryLockError::Poisoned(_) => {
                    crate::fmt::Write::write_str(f, "poisoned lock: another task failed inside")
                }
                TryLockError::WouldBlock => {
                    crate::fmt::Write::write_str(f, "try_lock failed because the operation would block")
                }
            }
        }
    }

    #[cfg(not(badc_next))]
    pub type LockResult<Guard> = crate::result::Result<Guard, PoisonError<Guard>>;
    #[cfg(not(badc_next))]
    pub type TryLockResult<Guard> = crate::result::Result<Guard, TryLockError<Guard>>;

    #[cfg(not(badc_next))]
    pub struct MutexGuard<T: ?Sized> {
        __lock: *const atomic::AtomicU32,
        __ptr: *mut T,
    }
    #[cfg(not(badc_next))]
    impl<T: ?Sized> crate::ops::Drop for MutexGuard<T> {
        #[inline]
        fn drop(&mut self) {
            unsafe { __unlock_u32(&*self.__lock); }
        }
    }
    #[cfg(not(badc_next))]
    impl<T: ?Sized> crate::ops::Deref for MutexGuard<T> {
        type Target = T;
        #[inline]
        fn deref(&self) -> &T {
            unsafe { &*self.__ptr }
        }
    }
    #[cfg(not(badc_next))]
    impl<T: ?Sized> crate::ops::DerefMut for MutexGuard<T> {
        #[inline]
        fn deref_mut(&mut self) -> &mut T {
            unsafe { &mut *self.__ptr }
        }
    }
    #[cfg(not(badc_next))]
    impl<T: ?Sized + crate::fmt::Debug> crate::fmt::Debug for MutexGuard<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            unsafe { crate::fmt::Debug::fmt(&*self.__ptr, f) }
        }
    }
    #[cfg(not(badc_next))]
    impl<T: ?Sized + crate::fmt::Display> crate::fmt::Display for MutexGuard<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            unsafe { crate::fmt::Display::fmt(&*self.__ptr, f) }
        }
    }

    #[cfg(not(badc_next))]
    pub struct Mutex<T: ?Sized> {
        state: atomic::AtomicU32,
        data: crate::cell::UnsafeCell<T>,
    }
    #[cfg(not(badc_next))]
    impl<T> Mutex<T> {
        #[inline]
        pub const fn new(t: T) -> Mutex<T> {
            Mutex {
                state: atomic::AtomicU32::new(0),
                data: crate::cell::UnsafeCell::new(t),
            }
        }
        pub fn into_inner(self) -> LockResult<T> {
            crate::result::Result::Ok(self.data.into_inner())
        }
    }
    #[cfg(not(badc_next))]
    impl<T: ?Sized> Mutex<T> {
        #[inline]
        pub fn lock(&self) -> LockResult<MutexGuard<T>> {
            __lock_u32(&self.state);
            crate::result::Result::Ok(MutexGuard {
                __lock: &self.state as *const atomic::AtomicU32,
                __ptr: self.data.get(),
            })
        }
        #[inline]
        pub fn try_lock(&self) -> TryLockResult<MutexGuard<T>> {
            if self
                .state
                .compare_exchange(
                    0,
                    1,
                    atomic::Ordering::Acquire,
                    atomic::Ordering::Relaxed,
                )
                .is_ok()
            {
                crate::result::Result::Ok(MutexGuard {
                    __lock: &self.state as *const atomic::AtomicU32,
                    __ptr: self.data.get(),
                })
            } else {
                crate::result::Result::Err(TryLockError::WouldBlock)
            }
        }
        pub fn is_poisoned(&self) -> bool {
            false
        }
        pub fn clear_poison(&self) {}
        pub fn get_mut(&mut self) -> LockResult<&mut T> {
            crate::result::Result::Ok(self.data.get_mut())
        }
    }
    #[cfg(not(badc_next))]
    impl<T: crate::default::Default> crate::default::Default for Mutex<T> {
        fn default() -> Mutex<T> {
            Mutex::new(T::default())
        }
    }
    #[cfg(not(badc_next))]
    impl<T> crate::convert::From<T> for Mutex<T> {
        fn from(t: T) -> Mutex<T> {
            Mutex::new(t)
        }
    }
    #[cfg(not(badc_next))]
    impl<T: ?Sized + crate::fmt::Debug> crate::fmt::Debug for Mutex<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            let mut d = f.debug_struct("Mutex");
            match self.try_lock() {
                crate::result::Result::Ok(g) => {
                    d.field("data", &*g);
                }
                crate::result::Result::Err(_) => {
                    d.field("data", &"<locked>");
                }
            }
            d.finish()
        }
    }

    #[cfg(not(badc_next))]
    pub struct RwLockReadGuard<T: ?Sized> {
        __state: *const atomic::AtomicUsize,
        __ptr: *const T,
    }
    #[cfg(not(badc_next))]
    impl<T: ?Sized> crate::ops::Drop for RwLockReadGuard<T> {
        #[inline]
        fn drop(&mut self) {
            unsafe { (*self.__state).fetch_sub(1, atomic::Ordering::Release); }
        }
    }
    #[cfg(not(badc_next))]
    impl<T: ?Sized> crate::ops::Deref for RwLockReadGuard<T> {
        type Target = T;
        #[inline]
        fn deref(&self) -> &T {
            unsafe { &*self.__ptr }
        }
    }
    #[cfg(not(badc_next))]
    impl<T: ?Sized + crate::fmt::Debug> crate::fmt::Debug for RwLockReadGuard<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            unsafe { crate::fmt::Debug::fmt(&*self.__ptr, f) }
        }
    }

    #[cfg(not(badc_next))]
    pub struct RwLockWriteGuard<T: ?Sized> {
        __state: *const atomic::AtomicUsize,
        __ptr: *mut T,
    }
    #[cfg(not(badc_next))]
    impl<T: ?Sized> crate::ops::Drop for RwLockWriteGuard<T> {
        #[inline]
        fn drop(&mut self) {
            unsafe { (*self.__state).store(0, atomic::Ordering::Release); }
        }
    }
    #[cfg(not(badc_next))]
    impl<T: ?Sized> crate::ops::Deref for RwLockWriteGuard<T> {
        type Target = T;
        #[inline]
        fn deref(&self) -> &T {
            unsafe { &*self.__ptr }
        }
    }
    #[cfg(not(badc_next))]
    impl<T: ?Sized> crate::ops::DerefMut for RwLockWriteGuard<T> {
        #[inline]
        fn deref_mut(&mut self) -> &mut T {
            unsafe { &mut *self.__ptr }
        }
    }
    #[cfg(not(badc_next))]
    impl<T: ?Sized + crate::fmt::Debug> crate::fmt::Debug for RwLockWriteGuard<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            unsafe { crate::fmt::Debug::fmt(&*self.__ptr, f) }
        }
    }

    #[cfg(not(badc_next))]
    pub struct RwLock<T: ?Sized> {
        state: atomic::AtomicUsize,
        data: crate::cell::UnsafeCell<T>,
    }
    #[cfg(not(badc_next))]
    impl<T> RwLock<T> {
        #[inline]
        pub const fn new(t: T) -> RwLock<T> {
            RwLock {
                state: atomic::AtomicUsize::new(0),
                data: crate::cell::UnsafeCell::new(t),
            }
        }
        pub fn into_inner(self) -> LockResult<T> {
            crate::result::Result::Ok(self.data.into_inner())
        }
    }
    #[cfg(not(badc_next))]
    impl<T: ?Sized> RwLock<T> {
        pub fn read(&self) -> LockResult<RwLockReadGuard<T>> {
            let mut iters: u32 = 0;
            loop {
                let cur = self.state.load(atomic::Ordering::Relaxed);
                if cur != usize::MAX {
                    if self
                        .state
                        .compare_exchange_weak(
                            cur,
                            cur + 1,
                            atomic::Ordering::Acquire,
                            atomic::Ordering::Relaxed,
                        )
                        .is_ok()
                    {
                        return crate::result::Result::Ok(RwLockReadGuard {
                            __state: &self.state as *const atomic::AtomicUsize,
                            __ptr: self.data.get() as *const T,
                        });
                    }
                } else {
                    __spin_wait(iters);
                    if iters < 1000 { iters += 1; }
                }
            }
        }
        pub fn try_read(&self) -> TryLockResult<RwLockReadGuard<T>> {
            let mut cur = self.state.load(atomic::Ordering::Relaxed);
            loop {
                if cur == usize::MAX {
                    return crate::result::Result::Err(TryLockError::WouldBlock);
                }
                match self.state.compare_exchange_weak(
                    cur,
                    cur + 1,
                    atomic::Ordering::Acquire,
                    atomic::Ordering::Relaxed,
                ) {
                    crate::result::Result::Ok(_) => {
                        return crate::result::Result::Ok(RwLockReadGuard {
                            __state: &self.state as *const atomic::AtomicUsize,
                            __ptr: self.data.get() as *const T,
                        });
                    }
                    crate::result::Result::Err(obs) => cur = obs,
                }
            }
        }
        pub fn write(&self) -> LockResult<RwLockWriteGuard<T>> {
            let mut iters: u32 = 0;
            loop {
                if self.state.load(atomic::Ordering::Relaxed) == 0 {
                    if self
                        .state
                        .compare_exchange_weak(
                            0,
                            usize::MAX,
                            atomic::Ordering::Acquire,
                            atomic::Ordering::Relaxed,
                        )
                        .is_ok()
                    {
                        return crate::result::Result::Ok(RwLockWriteGuard {
                            __state: &self.state as *const atomic::AtomicUsize,
                            __ptr: self.data.get(),
                        });
                    }
                }
                __spin_wait(iters);
                if iters < 1000 { iters += 1; }
            }
        }
        pub fn try_write(&self) -> TryLockResult<RwLockWriteGuard<T>> {
            if self
                .state
                .compare_exchange(
                    0,
                    usize::MAX,
                    atomic::Ordering::Acquire,
                    atomic::Ordering::Relaxed,
                )
                .is_ok()
            {
                crate::result::Result::Ok(RwLockWriteGuard {
                    __state: &self.state as *const atomic::AtomicUsize,
                    __ptr: self.data.get(),
                })
            } else {
                crate::result::Result::Err(TryLockError::WouldBlock)
            }
        }
        pub fn is_poisoned(&self) -> bool {
            false
        }
        pub fn clear_poison(&self) {}
        pub fn get_mut(&mut self) -> LockResult<&mut T> {
            crate::result::Result::Ok(self.data.get_mut())
        }
    }
    #[cfg(not(badc_next))]
    impl<T: crate::default::Default> crate::default::Default for RwLock<T> {
        fn default() -> RwLock<T> {
            RwLock::new(T::default())
        }
    }
    #[cfg(not(badc_next))]
    impl<T> crate::convert::From<T> for RwLock<T> {
        fn from(t: T) -> RwLock<T> {
            RwLock::new(t)
        }
    }
    #[cfg(not(badc_next))]
    impl<T: ?Sized + crate::fmt::Debug> crate::fmt::Debug for RwLock<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            let mut d = f.debug_struct("RwLock");
            match self.try_read() {
                crate::result::Result::Ok(g) => { d.field("data", &*g); }
                crate::result::Result::Err(_) => { d.field("data", &"<locked>"); }
            }
            d.finish()
        }
    }

    #[cfg(not(badc_next))]
    pub struct Once {
        state: atomic::AtomicU8,
    }
    #[cfg(not(badc_next))]
    impl Once {
        pub const fn new() -> Once {
            Once {
                state: atomic::AtomicU8::new(0),
            }
        }
        pub fn call_once<F: FnOnce()>(&self, f: F) {
            if self.state.load(atomic::Ordering::Acquire) == 2 {
                return;
            }
            if self
                .state
                .compare_exchange(0, 1, atomic::Ordering::AcqRel, atomic::Ordering::Acquire)
                .is_ok()
            {
                f();
                self.state.store(2, atomic::Ordering::Release);
            } else {
                let mut iters: u32 = 0;
                while self.state.load(atomic::Ordering::Acquire) != 2 {
                    __spin_wait(iters);
                    if iters < 1000 { iters += 1; }
                }
            }
        }
        pub fn is_completed(&self) -> bool {
            self.state.load(atomic::Ordering::Acquire) == 2
        }
    }

    #[cfg(not(badc_next))]
    pub const ONCE_INIT: Once = Once::new();

    #[cfg(not(badc_next))]
    pub struct OnceLock<T> {
        state: atomic::AtomicU8,
        val: crate::cell::UnsafeCell<crate::option::Option<T>>,
    }
    #[cfg(not(badc_next))]
    impl<T> OnceLock<T> {
        #[inline]
        pub const fn new() -> OnceLock<T> {
            OnceLock {
                state: atomic::AtomicU8::new(0),
                val: crate::cell::UnsafeCell::new(crate::option::Option::None),
            }
        }
        #[inline]
        pub fn get(&self) -> crate::option::Option<&T> {
            if self.state.load(atomic::Ordering::Acquire) == 2 {
                unsafe { (*self.val.get()).as_ref() }
            } else {
                crate::option::Option::None
            }
        }
        #[inline]
        pub fn get_mut(&mut self) -> crate::option::Option<&mut T> {
            if *self.state.get_mut() == 2 {
                self.val.get_mut().as_mut()
            } else {
                crate::option::Option::None
            }
        }
        pub fn set(&self, value: T) -> crate::result::Result<(), T> {
            if self
                .state
                .compare_exchange(0, 1, atomic::Ordering::AcqRel, atomic::Ordering::Acquire)
                .is_ok()
            {
                unsafe { *self.val.get() = crate::option::Option::Some(value); }
                self.state.store(2, atomic::Ordering::Release);
                crate::result::Result::Ok(())
            } else {
                let mut iters: u32 = 0;
                while self.state.load(atomic::Ordering::Acquire) == 1 {
                    __spin_wait(iters);
                    if iters < 1000 { iters += 1; }
                }
                crate::result::Result::Err(value)
            }
        }
        #[cold]
        #[inline(never)]
        fn init_cold<F: FnOnce() -> T>(&self, f: F) -> &T {
            if self
                .state
                .compare_exchange(0, 1, atomic::Ordering::AcqRel, atomic::Ordering::Acquire)
                .is_ok()
            {
                unsafe { *self.val.get() = crate::option::Option::Some(f()); }
                self.state.store(2, atomic::Ordering::Release);
            } else {
                let mut iters: u32 = 0;
                while self.state.load(atomic::Ordering::Acquire) != 2 {
                    __spin_wait(iters);
                    if iters < 1000 { iters += 1; }
                }
            }
            unsafe {
                match &*self.val.get() {
                    crate::option::Option::Some(v) => v,
                    crate::option::Option::None => unreachable!(),
                }
            }
        }
        #[inline]
        pub fn wait(&self) -> &T {
            while self.state.load(atomic::Ordering::Acquire) != 2 {}
            unsafe {
                match &*self.val.get() {
                    crate::option::Option::Some(v) => v,
                    crate::option::Option::None => unreachable!(),
                }
            }
        }
        #[inline]
        pub fn get_or_init<F: FnOnce() -> T>(&self, f: F) -> &T {
            if self.state.load(atomic::Ordering::Acquire) == 2 {
                unsafe {
                    if let crate::option::Option::Some(v) = &*self.val.get() {
                        return v;
                    }
                }
            }
            self.init_cold(f)
        }
        pub fn get_or_try_init<F: FnOnce() -> crate::result::Result<T, E>, E>(
            &self,
            f: F,
        ) -> crate::result::Result<&T, E> {
            let mut iters: u32 = 0;
            loop {
                let st = self.state.load(atomic::Ordering::Acquire);
                if st == 2 {
                    unsafe {
                        match &*self.val.get() {
                            crate::option::Option::Some(v) => return crate::result::Result::Ok(v),
                            crate::option::Option::None => unreachable!(),
                        }
                    }
                }
                if st == 0
                    && self
                        .state
                        .compare_exchange(0, 1, atomic::Ordering::AcqRel, atomic::Ordering::Acquire)
                        .is_ok()
                {
                    match f() {
                        crate::result::Result::Ok(v) => {
                            unsafe { *self.val.get() = crate::option::Option::Some(v); }
                            self.state.store(2, atomic::Ordering::Release);
                            unsafe {
                                match &*self.val.get() {
                                    crate::option::Option::Some(r) => return crate::result::Result::Ok(r),
                                    crate::option::Option::None => unreachable!(),
                                }
                            }
                        }
                        crate::result::Result::Err(e) => {
                            self.state.store(0, atomic::Ordering::Release);
                            return crate::result::Result::Err(e);
                        }
                    }
                }
                __spin_wait(iters);
                if iters < 1000 { iters += 1; }
            }
        }
        pub fn into_inner(self) -> crate::option::Option<T> {
            self.val.into_inner()
        }
        pub fn take(&mut self) -> crate::option::Option<T> {
            *self.state.get_mut() = 0;
            self.val.get_mut().take()
        }
    }
    #[cfg(not(badc_next))]
    const impl<T> crate::default::Default for OnceLock<T> {
        fn default() -> OnceLock<T> {
            OnceLock::new()
        }
    }
    #[cfg(not(badc_next))]
    impl<T> crate::convert::From<T> for OnceLock<T> {
        #[inline]
        fn from(value: T) -> OnceLock<T> {
            OnceLock {
                state: atomic::AtomicU8::new(2),
                val: crate::cell::UnsafeCell::new(crate::option::Option::Some(value)),
            }
        }
    }
    #[cfg(not(badc_next))]
    impl<T: crate::clone::Clone> crate::clone::Clone for OnceLock<T> {
        fn clone(&self) -> OnceLock<T> {
            let out = OnceLock::new();
            if let crate::option::Option::Some(v) = self.get() {
                let _ = out.set(v.clone());
            }
            out
        }
    }
    #[cfg(not(badc_next))]
    impl<T: crate::cmp::PartialEq> crate::cmp::PartialEq for OnceLock<T> {
        fn eq(&self, other: &OnceLock<T>) -> bool {
            self.get() == other.get()
        }
    }
    #[cfg(not(badc_next))]
    impl<T: crate::cmp::Eq> crate::cmp::Eq for OnceLock<T> {}
    #[cfg(not(badc_next))]
    impl<T: crate::fmt::Debug> crate::fmt::Debug for OnceLock<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            let mut d = f.debug_tuple("OnceLock");
            if let crate::option::Option::Some(v) = self.get() {
                d.field(v);
            }
            d.finish()
        }
    }

    #[cfg(not(badc_next))]
    pub struct LazyLock<T, F = fn() -> T> {
        state: atomic::AtomicU8,
        val: crate::cell::UnsafeCell<crate::option::Option<T>>,
        init: crate::cell::UnsafeCell<crate::option::Option<F>>,
    }
    #[cfg(not(badc_next))]
    impl<T, F> LazyLock<T, F> {
        #[inline]
        pub fn get(this: &LazyLock<T, F>) -> crate::option::Option<&T> {
            if this.state.load(atomic::Ordering::Acquire) == 2 {
                unsafe { (*this.val.get()).as_ref() }
            } else {
                crate::option::Option::None
            }
        }
        #[inline]
        pub fn get_mut(this: &mut LazyLock<T, F>) -> crate::option::Option<&mut T> {
            if this.state.load(atomic::Ordering::Acquire) == 2 {
                unsafe { (*this.val.get()).as_mut() }
            } else {
                crate::option::Option::None
            }
        }
    }
    #[cfg(not(badc_next))]
    impl<T, F: FnOnce() -> T> LazyLock<T, F> {
        pub const fn new(f: F) -> LazyLock<T, F> {
            LazyLock {
                state: atomic::AtomicU8::new(0),
                val: crate::cell::UnsafeCell::new(crate::option::Option::None),
                init: crate::cell::UnsafeCell::new(crate::option::Option::Some(f)),
            }
        }
        #[cold]
        #[inline(never)]
        fn force_cold(this: &LazyLock<T, F>) -> &T {
            if this
                .state
                .compare_exchange(0, 1, atomic::Ordering::AcqRel, atomic::Ordering::Acquire)
                .is_ok()
            {
                unsafe {
                    let f = (*this.init.get()).take().unwrap();
                    *this.val.get() = crate::option::Option::Some(f());
                }
                this.state.store(2, atomic::Ordering::Release);
            } else {
                let mut iters: u32 = 0;
                while this.state.load(atomic::Ordering::Acquire) != 2 {
                    __spin_wait(iters);
                    if iters < 1000 { iters += 1; }
                }
            }
            unsafe {
                match &*this.val.get() {
                    crate::option::Option::Some(v) => v,
                    crate::option::Option::None => unreachable!(),
                }
            }
        }
        #[inline]
        pub fn force(this: &LazyLock<T, F>) -> &T {
            if this.state.load(atomic::Ordering::Acquire) == 2 {
                unsafe {
                    if let crate::option::Option::Some(v) = &*this.val.get() {
                        return v;
                    }
                }
            }
            LazyLock::force_cold(this)
        }
    }
    #[cfg(not(badc_next))]
    impl<T, F: FnOnce() -> T> crate::ops::Deref for LazyLock<T, F> {
        type Target = T;
        #[inline]
        fn deref(&self) -> &T {
            LazyLock::force(self)
        }
    }

    #[cfg(not(badc_next))]
    pub struct BarrierWaitResult(bool);
    #[cfg(not(badc_next))]
    impl BarrierWaitResult {
        pub fn is_leader(&self) -> bool { self.0 }
    }
    #[cfg(not(badc_next))]
    pub struct Barrier {
        n: usize,
        count: atomic::AtomicUsize,
        gen: atomic::AtomicUsize,
    }
    #[cfg(not(badc_next))]
    impl Barrier {
        pub const fn new(n: usize) -> Barrier {
            Barrier {
                n: if n == 0 { 1 } else { n },
                count: atomic::AtomicUsize::new(0),
                gen: atomic::AtomicUsize::new(0),
            }
        }
        pub fn wait(&self) -> BarrierWaitResult {
            let g = self.gen.load(atomic::Ordering::Acquire);
            if self.count.fetch_add(1, atomic::Ordering::AcqRel) + 1 == self.n {
                self.count.store(0, atomic::Ordering::Relaxed);
                self.gen.fetch_add(1, atomic::Ordering::Release);
                BarrierWaitResult(true)
            } else {
                let mut iters: u32 = 0;
                while self.gen.load(atomic::Ordering::Acquire) == g {
                    __spin_wait(iters);
                    if iters < 1000 { iters += 1; }
                }
                BarrierWaitResult(false)
            }
        }
    }

    #[cfg(not(badc_next))]
    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub struct WaitTimeoutResult(bool);
    #[cfg(not(badc_next))]
    impl WaitTimeoutResult {
        pub fn timed_out(&self) -> bool { self.0 }
    }

    #[cfg(not(badc_next))]
    pub struct Condvar {
        seq: atomic::AtomicU32,
    }
    #[cfg(not(badc_next))]
    impl crate::default::Default for Condvar {
        fn default() -> Condvar { Condvar::new() }
    }
    #[cfg(not(badc_next))]
    impl crate::fmt::Debug for Condvar {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            f.debug_struct("Condvar").finish_non_exhaustive()
        }
    }
    #[cfg(not(badc_next))]
    impl Condvar {
        pub const fn new() -> Condvar {
            Condvar { seq: atomic::AtomicU32::new(0) }
        }
        pub fn notify_one(&self) {
            let _ = self.seq.fetch_add(1, atomic::Ordering::Release);
        }
        pub fn notify_all(&self) {
            let _ = self.seq.fetch_add(1, atomic::Ordering::Release);
        }
        pub fn wait<T>(&self, guard: MutexGuard<T>) -> LockResult<MutexGuard<T>> {
            let s = self.seq.load(atomic::Ordering::Acquire);
            let lock = guard.__lock;
            let ptr = guard.__ptr;
            crate::mem::forget(guard);
            unsafe { __unlock_u32(&*lock); }
            let mut iters: u32 = 0;
            while self.seq.load(atomic::Ordering::Acquire) == s {
                __spin_wait(iters);
                if iters < 1000 { iters += 1; }
            }
            unsafe { __lock_u32(&*lock); }
            crate::result::Result::Ok(MutexGuard { __lock: lock, __ptr: ptr })
        }
        pub fn wait_while<T, F: FnMut(&mut T) -> bool>(
            &self,
            mut guard: MutexGuard<T>,
            mut condition: F,
        ) -> LockResult<MutexGuard<T>> {
            while condition(&mut *guard) {
                guard = match self.wait(guard) {
                    crate::result::Result::Ok(g) => g,
                    crate::result::Result::Err(e) => return crate::result::Result::Err(e),
                };
            }
            crate::result::Result::Ok(guard)
        }
        pub fn wait_timeout<T>(
            &self,
            guard: MutexGuard<T>,
            dur: crate::time::Duration,
        ) -> LockResult<(MutexGuard<T>, WaitTimeoutResult)> {
            let s = self.seq.load(atomic::Ordering::Acquire);
            let lock = guard.__lock;
            let ptr = guard.__ptr;
            crate::mem::forget(guard);
            unsafe { __unlock_u32(&*lock); }
            let start = crate::time::Instant::now();
            let mut iters: u32 = 0;
            let mut timed_out = false;
            while self.seq.load(atomic::Ordering::Acquire) == s {
                if start.elapsed() >= dur {
                    timed_out = true;
                    break;
                }
                __spin_wait(iters);
                if iters < 1000 { iters += 1; }
            }
            unsafe { __lock_u32(&*lock); }
            crate::result::Result::Ok((
                MutexGuard { __lock: lock, __ptr: ptr },
                WaitTimeoutResult(timed_out),
            ))
        }
        pub fn wait_timeout_while<T, F: FnMut(&mut T) -> bool>(
            &self,
            mut guard: MutexGuard<T>,
            dur: crate::time::Duration,
            mut condition: F,
        ) -> LockResult<(MutexGuard<T>, WaitTimeoutResult)> {
            let start = crate::time::Instant::now();
            while condition(&mut *guard) {
                let elapsed = start.elapsed();
                if elapsed >= dur {
                    return crate::result::Result::Ok((guard, WaitTimeoutResult(true)));
                }
                let rem = dur - elapsed;
                let (g, res) = match self.wait_timeout(guard, rem) {
                    crate::result::Result::Ok(pair) => pair,
                    crate::result::Result::Err(e) => return crate::result::Result::Err(e),
                };
                guard = g;
                if res.timed_out() {
                    return crate::result::Result::Ok((guard, res));
                }
            }
            crate::result::Result::Ok((guard, WaitTimeoutResult(false)))
        }
    }

    #[cfg(not(badc_next))]
    pub mod mpsc {
        use crate::option::Option;
        use crate::result::Result;

        #[derive(Copy, Clone, PartialEq, Eq)]
        pub struct SendError<T>(pub T);

        impl<T> crate::fmt::Debug for SendError<T> {
            fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
                f.write_str("SendError(..)")
            }
        }
        impl<T> crate::fmt::Display for SendError<T> {
            fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
                crate::fmt::Write::write_str(f, "sending on a closed channel")
            }
        }
        impl<T> crate::error::Error for SendError<T> {}

        #[derive(Copy, Clone, PartialEq, Eq)]
        pub enum TrySendError<T> {
            Full(T),
            Disconnected(T),
        }

        impl<T> crate::fmt::Debug for TrySendError<T> {
            fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
                match self {
                    TrySendError::Full(_) => f.write_str("Full(..)"),
                    TrySendError::Disconnected(_) => f.write_str("Disconnected(..)"),
                }
            }
        }
        impl<T> crate::fmt::Display for TrySendError<T> {
            fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
                match self {
                    TrySendError::Full(_) => crate::fmt::Write::write_str(f, "sending on a full channel"),
                    TrySendError::Disconnected(_) => crate::fmt::Write::write_str(f, "sending on a closed channel"),
                }
            }
        }
        impl<T> crate::error::Error for TrySendError<T> {}

        #[derive(Copy, Clone, PartialEq, Eq, Debug)]
        pub struct RecvError;
        impl crate::fmt::Display for RecvError {
            fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
                crate::fmt::Write::write_str(f, "receiving on a closed channel")
            }
        }
        impl crate::error::Error for RecvError {}

        #[derive(Copy, Clone, PartialEq, Eq, Debug)]
        pub enum TryRecvError {
            Empty,
            Disconnected,
        }
        impl crate::fmt::Display for TryRecvError {
            fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
                match self {
                    TryRecvError::Empty => crate::fmt::Write::write_str(f, "receiving on an empty channel"),
                    TryRecvError::Disconnected => crate::fmt::Write::write_str(f, "receiving on a closed channel"),
                }
            }
        }
        impl crate::error::Error for TryRecvError {}

        #[derive(Copy, Clone, PartialEq, Eq, Debug)]
        pub enum RecvTimeoutError {
            Timeout,
            Disconnected,
        }
        impl crate::fmt::Display for RecvTimeoutError {
            fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
                match self {
                    RecvTimeoutError::Timeout => crate::fmt::Write::write_str(f, "timed out waiting on channel"),
                    RecvTimeoutError::Disconnected => crate::fmt::Write::write_str(f, "channel is empty and sending half is closed"),
                }
            }
        }
        impl crate::error::Error for RecvTimeoutError {}

        pub struct ChannelInner<T> {
            pub lock: super::atomic::AtomicU32,
            pub buf: crate::vec::Vec<T>,
            pub head: usize,
            pub senders: usize,
            pub rx_alive: bool,
        }

        pub struct Sender<T> {
            inner: crate::sync::Arc<crate::cell::UnsafeCell<ChannelInner<T>>>,
        }

        pub struct SyncSender<T> {
            inner: crate::sync::Arc<crate::cell::UnsafeCell<ChannelInner<T>>>,
            bound: usize,
        }

        pub struct Receiver<T> {
            inner: crate::sync::Arc<crate::cell::UnsafeCell<ChannelInner<T>>>,
        }

        impl<T> crate::fmt::Debug for Sender<T> {
            fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
                f.write_str("Sender { .. }")
            }
        }
        impl<T> crate::fmt::Debug for SyncSender<T> {
            fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
                f.write_str("SyncSender { .. }")
            }
        }
        impl<T> crate::fmt::Debug for Receiver<T> {
            fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
                f.write_str("Receiver { .. }")
            }
        }

        pub fn channel<T>() -> (Sender<T>, Receiver<T>) {
            let inner = crate::sync::Arc::new(crate::cell::UnsafeCell::new(ChannelInner {
                lock: super::atomic::AtomicU32::new(0),
                buf: crate::vec::Vec::<T>::new(),
                head: 0,
                senders: 1,
                rx_alive: true,
            }));
            let rx_inner = crate::sync::Arc::clone(&inner);
            (Sender { inner }, Receiver { inner: rx_inner })
        }

        pub fn sync_channel<T>(bound: usize) -> (SyncSender<T>, Receiver<T>) {
            let inner = crate::sync::Arc::new(crate::cell::UnsafeCell::new(ChannelInner {
                lock: super::atomic::AtomicU32::new(0),
                buf: crate::vec::Vec::<T>::new(),
                head: 0,
                senders: 1,
                rx_alive: true,
            }));
            let rx_inner = crate::sync::Arc::clone(&inner);
            (SyncSender { inner, bound }, Receiver { inner: rx_inner })
        }

        impl<T> Sender<T> {
            pub fn send(&self, t: T) -> Result<(), SendError<T>> {
                unsafe {
                    let ch = &mut *(*self.inner).get();
                    super::__lock_u32(&ch.lock);
                    if !ch.rx_alive {
                        super::__unlock_u32(&ch.lock);
                        return Result::Err(SendError(t));
                    }
                    ch.buf.push(t);
                    super::__unlock_u32(&ch.lock);
                    Result::Ok(())
                }
            }
        }
        impl<T> crate::clone::Clone for Sender<T> {
            fn clone(&self) -> Sender<T> {
                unsafe {
                    let ch = &mut *(*self.inner).get();
                    super::__lock_u32(&ch.lock);
                    ch.senders += 1;
                    super::__unlock_u32(&ch.lock);
                }
                Sender {
                    inner: crate::sync::Arc::clone(&self.inner),
                }
            }
        }
        impl<T> crate::ops::Drop for Sender<T> {
            fn drop(&mut self) {
                unsafe {
                    let ch = &mut *(*self.inner).get();
                    super::__lock_u32(&ch.lock);
                    if ch.senders > 0 {
                        ch.senders -= 1;
                    }
                    super::__unlock_u32(&ch.lock);
                }
            }
        }

        impl<T> SyncSender<T> {
            pub fn send(&self, mut t: T) -> Result<(), SendError<T>> {
                let mut iters: u32 = 0;
                loop {
                    match self.try_send(t) {
                        Result::Ok(()) => return Result::Ok(()),
                        Result::Err(TrySendError::Disconnected(v)) => return Result::Err(SendError(v)),
                        Result::Err(TrySendError::Full(v)) => {
                            t = v;
                            super::__spin_wait(iters);
                            if iters < 1000 { iters += 1; }
                        }
                    }
                }
            }
            pub fn try_send(&self, t: T) -> Result<(), TrySendError<T>> {
                unsafe {
                    let ch = &mut *(*self.inner).get();
                    super::__lock_u32(&ch.lock);
                    if !ch.rx_alive {
                        super::__unlock_u32(&ch.lock);
                        return Result::Err(TrySendError::Disconnected(t));
                    }
                    if self.bound > 0 && ch.buf.len() - ch.head >= self.bound {
                        super::__unlock_u32(&ch.lock);
                        return Result::Err(TrySendError::Full(t));
                    }
                    ch.buf.push(t);
                    super::__unlock_u32(&ch.lock);
                    Result::Ok(())
                }
            }
        }
        impl<T> crate::clone::Clone for SyncSender<T> {
            fn clone(&self) -> SyncSender<T> {
                unsafe {
                    let ch = &mut *(*self.inner).get();
                    super::__lock_u32(&ch.lock);
                    ch.senders += 1;
                    super::__unlock_u32(&ch.lock);
                }
                SyncSender {
                    inner: crate::sync::Arc::clone(&self.inner),
                    bound: self.bound,
                }
            }
        }
        impl<T> crate::ops::Drop for SyncSender<T> {
            fn drop(&mut self) {
                unsafe {
                    let ch = &mut *(*self.inner).get();
                    super::__lock_u32(&ch.lock);
                    if ch.senders > 0 {
                        ch.senders -= 1;
                    }
                    super::__unlock_u32(&ch.lock);
                }
            }
        }

        impl<T> Receiver<T> {
            pub fn try_recv(&self) -> Result<T, TryRecvError> {
                unsafe {
                    let ch = &mut *(*self.inner).get();
                    super::__lock_u32(&ch.lock);
                    if ch.head < ch.buf.len() {
                        let idx = ch.head;
                        ch.head += 1;
                        let elem_sz = crate::mem::size_of::<T>();
                        let p = ((ch.buf.__ptr as usize) + idx * elem_sz) as *const T;
                        let val = crate::ptr::read(p);
                        if ch.head == ch.buf.len() {
                            ch.buf.__len = 0;
                            ch.head = 0;
                        }
                        super::__unlock_u32(&ch.lock);
                        Result::Ok(val)
                    } else if ch.senders == 0 {
                        super::__unlock_u32(&ch.lock);
                        Result::Err(TryRecvError::Disconnected)
                    } else {
                        super::__unlock_u32(&ch.lock);
                        Result::Err(TryRecvError::Empty)
                    }
                }
            }
            pub fn recv(&self) -> Result<T, RecvError> {
                let mut iters: u32 = 0;
                loop {
                    match self.try_recv() {
                        Result::Ok(v) => return Result::Ok(v),
                        Result::Err(TryRecvError::Disconnected) => return Result::Err(RecvError),
                        Result::Err(TryRecvError::Empty) => {
                            super::__spin_wait(iters);
                            if iters < 1000 { iters += 1; }
                        }
                    }
                }
            }
            pub fn recv_timeout(&self, timeout: crate::time::Duration) -> Result<T, RecvTimeoutError> {
                let start = crate::time::Instant::now();
                let mut iters: u32 = 0;
                loop {
                    match self.try_recv() {
                        Result::Ok(v) => return Result::Ok(v),
                        Result::Err(TryRecvError::Disconnected) => {
                            return Result::Err(RecvTimeoutError::Disconnected);
                        }
                        Result::Err(TryRecvError::Empty) => {
                            if start.elapsed() >= timeout {
                                return Result::Err(RecvTimeoutError::Timeout);
                            }
                            super::__spin_wait(iters);
                            if iters < 1000 { iters += 1; }
                        }
                    }
                }
            }
            pub fn iter(&self) -> Iter<T> {
                Iter { rx: self as *const Receiver<T> }
            }
            pub fn try_iter(&self) -> TryIter<T> {
                TryIter { rx: self as *const Receiver<T> }
            }
        }
        impl<T> crate::ops::Drop for Receiver<T> {
            fn drop(&mut self) {
                unsafe {
                    let ch = &mut *(*self.inner).get();
                    super::__lock_u32(&ch.lock);
                    ch.rx_alive = false;
                    if crate::mem::needs_drop::<T>() {
                        while ch.head < ch.buf.len() {
                            let elem_sz = crate::mem::size_of::<T>();
                            let p = ((ch.buf.__ptr as usize) + ch.head * elem_sz) as *mut T;
                            crate::ptr::drop_in_place(p);
                            ch.head += 1;
                        }
                    }
                    ch.buf.__len = 0;
                    ch.head = 0;
                    super::__unlock_u32(&ch.lock);
                }
            }
        }

        pub struct Iter<T> {
            rx: *const Receiver<T>,
        }
        impl<T> crate::iter::Iterator for Iter<T> {
            type Item = T;
            fn next(&mut self) -> Option<T> {
                match unsafe { (*self.rx).recv() } {
                    Result::Ok(v) => Option::Some(v),
                    Result::Err(_) => Option::None,
                }
            }
        }

        pub struct TryIter<T> {
            rx: *const Receiver<T>,
        }
        impl<T> crate::iter::Iterator for TryIter<T> {
            type Item = T;
            fn next(&mut self) -> Option<T> {
                match unsafe { (*self.rx).try_recv() } {
                    Result::Ok(v) => Option::Some(v),
                    Result::Err(_) => Option::None,
                }
            }
        }

        pub struct IntoIter<T> {
            rx: Receiver<T>,
        }
        impl<T> crate::iter::Iterator for IntoIter<T> {
            type Item = T;
            fn next(&mut self) -> Option<T> {
                match self.rx.recv() {
                    Result::Ok(v) => Option::Some(v),
                    Result::Err(_) => Option::None,
                }
            }
        }
        impl<T> crate::iter::IntoIterator for Receiver<T> {
            type Item = T;
            type IntoIter = IntoIter<T>;
            fn into_iter(self) -> IntoIter<T> {
                IntoIter { rx: self }
            }
        }
    }

    #[cfg(badc_next)]
    pub use crate::__mpsc as mpsc;
    #[cfg(badc_next)]
    pub use crate::__sync::{
        Barrier, BarrierWaitResult, Condvar, LazyLock, LockResult, Mutex, MutexGuard, ONCE_INIT, Once,
        OnceLock, OnceState, PoisonError, ReentrantLock, ReentrantLockGuard, RwLock, RwLockReadGuard,
        RwLockWriteGuard, TryLockError, TryLockResult, WaitTimeoutResult,
    };
}

