pub mod sync {
    pub mod atomic {
        use crate::cell::UnsafeCell;
        use crate::result::Result;

        #[derive(Copy, Clone, PartialEq, Eq)]
        pub enum Ordering {
            Relaxed,
            Release,
            Acquire,
            AcqRel,
            SeqCst,
        }

        pub fn fence(_order: Ordering) {}
        pub fn compiler_fence(_order: Ordering) {}

        pub struct AtomicBool {
            v: UnsafeCell<bool>,
        }
        impl AtomicBool {
            pub const fn new(v: bool) -> AtomicBool {
                AtomicBool { v: UnsafeCell::new(v) }
            }
            pub fn load(&self, _order: Ordering) -> bool {
                unsafe { *self.v.get() }
            }
            pub fn store(&self, val: bool, _order: Ordering) {
                unsafe { *self.v.get() = val; }
            }
            pub fn swap(&self, val: bool, _order: Ordering) -> bool {
                unsafe {
                    let p = self.v.get();
                    let old = *p;
                    *p = val;
                    old
                }
            }
            pub fn compare_exchange(&self, current: bool, new: bool, _s: Ordering, _f: Ordering) -> Result<bool, bool> {
                unsafe {
                    let p = self.v.get();
                    let cur = *p;
                    if cur == current {
                        *p = new;
                        Result::Ok(cur)
                    } else {
                        Result::Err(cur)
                    }
                }
            }
            pub fn fetch_update<F: FnMut(bool) -> crate::option::Option<bool>>(
                &self,
                _set_order: Ordering,
                _fetch_order: Ordering,
                mut f: F,
            ) -> Result<bool, bool> {
                unsafe {
                    let prev = *self.v.get();
                    match f(prev) {
                        crate::option::Option::Some(next) => {
                            *self.v.get() = next;
                            Result::Ok(prev)
                        }
                        crate::option::Option::None => Result::Err(prev),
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
            pub fn into_inner(self) -> bool {
                self.v.into_inner()
            }
            pub fn get_mut(&mut self) -> &mut bool {
                self.v.get_mut()
            }
        }

        macro_rules! impl_atomic_int {
            ($name:ident, $ty:ty) => {
                pub struct $name {
                    v: UnsafeCell<$ty>,
                }
                impl $name {
                    pub const fn new(v: $ty) -> $name {
                        $name { v: UnsafeCell::new(v) }
                    }
                    pub fn load(&self, _order: Ordering) -> $ty {
                        unsafe { *self.v.get() }
                    }
                    pub fn store(&self, val: $ty, _order: Ordering) {
                        unsafe { *self.v.get() = val; }
                    }
                    pub fn swap(&self, val: $ty, _order: Ordering) -> $ty {
                        unsafe {
                            let p = self.v.get();
                            let old = *p;
                            *p = val;
                            old
                        }
                    }
                    pub fn fetch_add(&self, val: $ty, _order: Ordering) -> $ty {
                        unsafe {
                            let p = self.v.get();
                            let old = *p;
                            *p = old.wrapping_add(val);
                            old
                        }
                    }
                    pub fn fetch_sub(&self, val: $ty, _order: Ordering) -> $ty {
                        unsafe {
                            let p = self.v.get();
                            let old = *p;
                            *p = old.wrapping_sub(val);
                            old
                        }
                    }
                    pub fn fetch_and(&self, val: $ty, _order: Ordering) -> $ty {
                        unsafe {
                            let p = self.v.get();
                            let old = *p;
                            *p = old & val;
                            old
                        }
                    }
                    pub fn fetch_or(&self, val: $ty, _order: Ordering) -> $ty {
                        unsafe {
                            let p = self.v.get();
                            let old = *p;
                            *p = old | val;
                            old
                        }
                    }
                    pub fn fetch_xor(&self, val: $ty, _order: Ordering) -> $ty {
                        unsafe {
                            let p = self.v.get();
                            let old = *p;
                            *p = old ^ val;
                            old
                        }
                    }
                    pub fn fetch_max(&self, val: $ty, _order: Ordering) -> $ty {
                        unsafe {
                            let p = self.v.get();
                            let old = *p;
                            if val > old { *p = val; }
                            old
                        }
                    }
                    pub fn fetch_min(&self, val: $ty, _order: Ordering) -> $ty {
                        unsafe {
                            let p = self.v.get();
                            let old = *p;
                            if val < old { *p = val; }
                            old
                        }
                    }
                    pub fn compare_exchange(&self, current: $ty, new: $ty, _s: Ordering, _f: Ordering) -> Result<$ty, $ty> {
                        unsafe {
                            let p = self.v.get();
                            let cur = *p;
                            if cur == current {
                                *p = new;
                                Result::Ok(cur)
                            } else {
                                Result::Err(cur)
                            }
                        }
                    }
                    pub fn compare_exchange_weak(&self, current: $ty, new: $ty, s: Ordering, f: Ordering) -> Result<$ty, $ty> {
                        self.compare_exchange(current, new, s, f)
                    }
                    pub fn fetch_update<F: FnMut($ty) -> crate::option::Option<$ty>>(
                        &self,
                        _set_order: Ordering,
                        _fetch_order: Ordering,
                        mut f: F,
                    ) -> Result<$ty, $ty> {
                        unsafe {
                            let prev = *self.v.get();
                            match f(prev) {
                                crate::option::Option::Some(next) => {
                                    *self.v.get() = next;
                                    Result::Ok(prev)
                                }
                                crate::option::Option::None => Result::Err(prev),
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
                    pub fn into_inner(self) -> $ty {
                        self.v.into_inner()
                    }
                    pub fn get_mut(&mut self) -> &mut $ty {
                        self.v.get_mut()
                    }
                    pub const fn as_ptr(&self) -> *mut $ty {
                        self.v.get()
                    }
                    pub unsafe fn from_ptr(ptr: *mut $ty) -> &$name {
                        unsafe { &*(ptr as *const $name) }
                    }
                }
                impl crate::default::Default for $name {
                    fn default() -> $name {
                        $name::new(0)
                    }
                }
                impl crate::convert::From<$ty> for $name {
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

        pub struct AtomicPtr<T> {
            p: UnsafeCell<*mut T>,
        }
        impl<T> AtomicPtr<T> {
            pub const fn new(p: *mut T) -> AtomicPtr<T> {
                AtomicPtr { p: UnsafeCell::new(p) }
            }
            pub const fn as_ptr(&self) -> *mut *mut T {
                self.p.get()
            }
            pub fn get_mut(&mut self) -> &mut *mut T {
                self.p.get_mut()
            }
            pub fn into_inner(self) -> *mut T {
                self.p.into_inner()
            }
            pub unsafe fn from_ptr(ptr: *mut *mut T) -> &AtomicPtr<T> {
                unsafe { &*(ptr as *const AtomicPtr<T>) }
            }
            pub fn load(&self, _order: Ordering) -> *mut T {
                unsafe { *self.p.get() }
            }
            pub fn store(&self, ptr: *mut T, _order: Ordering) {
                unsafe { *self.p.get() = ptr; }
            }
            pub fn swap(&self, ptr: *mut T, _order: Ordering) -> *mut T {
                unsafe {
                    let old = *self.p.get();
                    *self.p.get() = ptr;
                    old
                }
            }
            pub fn compare_exchange(
                &self,
                current: *mut T,
                new: *mut T,
                _success: Ordering,
                _failure: Ordering,
            ) -> crate::result::Result<*mut T, *mut T> {
                unsafe {
                    let old = *self.p.get();
                    if (old as usize) == (current as usize) {
                        *self.p.get() = new;
                        crate::result::Result::Ok(old)
                    } else {
                        crate::result::Result::Err(old)
                    }
                }
            }
            pub fn compare_exchange_weak(
                &self,
                current: *mut T,
                new: *mut T,
                success: Ordering,
                failure: Ordering,
            ) -> crate::result::Result<*mut T, *mut T> {
                self.compare_exchange(current, new, success, failure)
            }
            pub fn fetch_update<F: FnMut(*mut T) -> crate::option::Option<*mut T>>(
                &self,
                _set_order: Ordering,
                _fetch_order: Ordering,
                mut f: F,
            ) -> crate::result::Result<*mut T, *mut T> {
                unsafe {
                    let prev = *self.p.get();
                    match f(prev) {
                        crate::option::Option::Some(next) => {
                            *self.p.get() = next;
                            crate::result::Result::Ok(prev)
                        }
                        crate::option::Option::None => crate::result::Result::Err(prev),
                    }
                }
            }
            pub fn fetch_byte_add(&self, val: usize, _order: Ordering) -> *mut T {
                unsafe {
                    let old = *self.p.get();
                    *self.p.get() = (old as usize).wrapping_add(val) as *mut T;
                    old
                }
            }
            pub fn fetch_byte_sub(&self, val: usize, _order: Ordering) -> *mut T {
                unsafe {
                    let old = *self.p.get();
                    *self.p.get() = (old as usize).wrapping_sub(val) as *mut T;
                    old
                }
            }
            pub fn fetch_ptr_add(&self, val: usize, _order: Ordering) -> *mut T {
                self.fetch_byte_add(val.wrapping_mul(crate::mem::size_of::<T>()), _order)
            }
            pub fn fetch_ptr_sub(&self, val: usize, _order: Ordering) -> *mut T {
                self.fetch_byte_sub(val.wrapping_mul(crate::mem::size_of::<T>()), _order)
            }
            pub fn fetch_and(&self, val: usize, _order: Ordering) -> *mut T {
                unsafe {
                    let old = *self.p.get();
                    *self.p.get() = ((old as usize) & val) as *mut T;
                    old
                }
            }
            pub fn fetch_or(&self, val: usize, _order: Ordering) -> *mut T {
                unsafe {
                    let old = *self.p.get();
                    *self.p.get() = ((old as usize) | val) as *mut T;
                    old
                }
            }
            pub fn fetch_xor(&self, val: usize, _order: Ordering) -> *mut T {
                unsafe {
                    let old = *self.p.get();
                    *self.p.get() = ((old as usize) ^ val) as *mut T;
                    old
                }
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
        pub const ATOMIC_I32_INIT: AtomicI32 = AtomicI32::new(0);
        pub const ATOMIC_U32_INIT: AtomicU32 = AtomicU32::new(0);
        pub const ATOMIC_U64_INIT: AtomicU64 = AtomicU64::new(0);
        pub const ATOMIC_U8_INIT: AtomicU8 = AtomicU8::new(0);
    }

    #[repr(C)]
    pub struct ArcInner<T: ?Sized> {
        pub strong: usize,
        pub value: T,
    }

    pub struct Arc<T: ?Sized> {
        pub __arc_ptr: *mut ArcInner<T>,
    }

    impl<T> Arc<T> {
        pub fn new(value: T) -> Arc<T> {
            let sz = crate::mem::size_of::<ArcInner<T>>();
            let raw = unsafe { crate::alloc::malloc(if sz == 0 { 1 } else { sz }) } as *mut ArcInner<T>;
            unsafe {
                crate::ptr::write(raw, ArcInner { strong: 1, value });
            }
            Arc { __arc_ptr: raw }
        }
        pub fn into_raw(this: Arc<T>) -> *const T {
            let p = unsafe { &(*this.__arc_ptr).value as *const T };
            crate::mem::forget(this);
            p
        }
        pub fn as_ptr(this: &Arc<T>) -> *const T {
            unsafe { &(*this.__arc_ptr).value as *const T }
        }
        pub unsafe fn from_raw(ptr: *const T) -> Arc<T> {
            let a = crate::mem::align_of::<T>();
            let off = if a > 8 { a } else { 8 };
            let raw = ((ptr as usize) - off) as *mut ArcInner<T>;
            Arc { __arc_ptr: raw }
        }
        pub unsafe fn increment_strong_count(ptr: *const T) {
            let a = crate::mem::align_of::<T>();
            let off = if a > 8 { a } else { 8 };
            let raw = ((ptr as usize) - off) as *mut ArcInner<T>;
            unsafe { (*raw).strong += 1; }
        }
        pub unsafe fn decrement_strong_count(ptr: *const T) {
            let _ = unsafe { Arc::from_raw(ptr) };
        }
        pub fn make_mut(this: &mut Arc<T>) -> &mut T where T: crate::clone::Clone {
            unsafe {
                if (*this.__arc_ptr).strong > 1 {
                    let cloned = crate::clone::Clone::clone(&(*this.__arc_ptr).value);
                    *this = Arc::new(cloned);
                }
                &mut (*this.__arc_ptr).value
            }
        }
        pub fn try_unwrap(this: Arc<T>) -> crate::result::Result<T, Arc<T>> {
            unsafe {
                if (*this.__arc_ptr).strong == 1 {
                    let p = this.__arc_ptr;
                    let val = crate::ptr::read(&(*p).value as *const T);
                    crate::alloc::free(p as *mut u8);
                    crate::mem::forget(this);
                    crate::result::Result::Ok(val)
                } else {
                    crate::result::Result::Err(this)
                }
            }
        }
    }

    impl<T: ?Sized> Arc<T> {
        pub fn strong_count(this: &Arc<T>) -> usize {
            unsafe { (*this.__arc_ptr).strong }
        }
        pub fn ptr_eq(this: &Arc<T>, other: &Arc<T>) -> bool {
            (this.__arc_ptr as *const u8 as usize) == (other.__arc_ptr as *const u8 as usize)
        }
        pub fn clone(this: &Arc<T>) -> Arc<T> {
            unsafe {
                (*this.__arc_ptr).strong += 1;
            }
            Arc { __arc_ptr: this.__arc_ptr }
        }
        pub fn get_mut(this: &mut Arc<T>) -> crate::option::Option<&mut T> {
            unsafe {
                if (*this.__arc_ptr).strong == 1 {
                    crate::option::Option::Some(&mut (*this.__arc_ptr).value)
                } else {
                    crate::option::Option::None
                }
            }
        }
    }

    impl<T: ?Sized> crate::clone::Clone for Arc<T> {
        fn clone(&self) -> Arc<T> {
            Arc::clone(self)
        }
    }

    impl<T: ?Sized> crate::ops::Deref for Arc<T> {
        type Target = T;
        fn deref(&self) -> &T {
            unsafe { &(*self.__arc_ptr).value }
        }
    }

    impl<T: crate::hash::Hash + ?Sized> crate::hash::Hash for Arc<T> {
        fn hash<H: crate::hash::Hasher>(&self, state: &mut H) {
            crate::hash::Hash::hash(unsafe { &(*self.__arc_ptr).value }, state);
        }
    }

    impl crate::convert::From<&str> for Arc<str> {
        fn from(s: &str) -> Arc<str> {
            let bs = s.as_bytes();
            let len = bs.len();
            let raw = unsafe { crate::alloc::malloc(8 + len) };
            unsafe {
                *(raw as *mut usize) = 1usize;
                if len > 0 {
                    crate::alloc::memcpy(((raw as usize) + 8) as *mut u8, bs.as_ptr(), len);
                }
                let fat = crate::ptr::slice_from_raw_parts(raw as *const u8, len);
                Arc { __arc_ptr: crate::mem::transmute::<*const [u8], *mut ArcInner<str>>(fat) }
            }
        }
    }

    impl crate::convert::From<crate::string::String> for Arc<str> {
        fn from(s: crate::string::String) -> Arc<str> {
            <Arc<str> as crate::convert::From<&str>>::from(s.as_str())
        }
    }

    impl crate::convert::From<&crate::ffi::OsStr> for Arc<crate::ffi::OsStr> {
        fn from(s: &crate::ffi::OsStr) -> Arc<crate::ffi::OsStr> {
            let bs = s.as_encoded_bytes();
            let len = bs.len();
            let raw = unsafe { crate::alloc::malloc(8 + len) };
            unsafe {
                *(raw as *mut usize) = 1usize;
                if len > 0 {
                    crate::alloc::memcpy(((raw as usize) + 8) as *mut u8, bs.as_ptr(), len);
                }
                let fat = crate::ptr::slice_from_raw_parts(raw as *const u8, len);
                Arc { __arc_ptr: crate::mem::transmute::<*const [u8], *mut ArcInner<crate::ffi::OsStr>>(fat) }
            }
        }
    }

    impl crate::convert::From<crate::ffi::OsString> for Arc<crate::ffi::OsStr> {
        fn from(s: crate::ffi::OsString) -> Arc<crate::ffi::OsStr> {
            <Arc<crate::ffi::OsStr> as crate::convert::From<&crate::ffi::OsStr>>::from(s.as_os_str())
        }
    }

    impl<T: ?Sized> crate::convert::AsRef<T> for Arc<T> {
        fn as_ref(&self) -> &T {
            unsafe { &(*self.__arc_ptr).value }
        }
    }

    impl<T: crate::clone::Clone> crate::convert::From<&[T]> for Arc<[T]> {
        fn from(s: &[T]) -> Arc<[T]> {
            let len = s.len();
            let elem_size = crate::mem::size_of::<T>();
            let elem_align = crate::mem::align_of::<T>();
            let header = if elem_align > 8 { elem_align } else { 8 };
            let raw = unsafe { crate::alloc::malloc(header + len * elem_size) };
            unsafe {
                *(raw as *mut usize) = 1usize;
                let dst = ((raw as usize) + header) as *mut T;
                let mut i: usize = 0;
                while i < len {
                    crate::ptr::write(dst.add(i), crate::clone::Clone::clone(&s[i]));
                    i += 1;
                }
                let fat = crate::ptr::slice_from_raw_parts(raw as *const T, len);
                Arc { __arc_ptr: crate::mem::transmute::<*const [T], *mut ArcInner<[T]>>(fat) }
            }
        }
    }

    impl<T> crate::convert::From<crate::vec::Vec<T>> for Arc<[T]> {
        fn from(mut v: crate::vec::Vec<T>) -> Arc<[T]> {
            let len = v.len();
            let elem_size = crate::mem::size_of::<T>();
            let elem_align = crate::mem::align_of::<T>();
            let header = if elem_align > 8 { elem_align } else { 8 };
            let raw = unsafe { crate::alloc::malloc(header + len * elem_size) };
            unsafe {
                *(raw as *mut usize) = 1usize;
                let dst = ((raw as usize) + header) as *mut T;
                if len > 0 && elem_size > 0 {
                    crate::alloc::memcpy(dst as *mut u8, v.as_ptr() as *const u8, len * elem_size);
                }
                v.len = 0;
                let fat = crate::ptr::slice_from_raw_parts(raw as *const T, len);
                Arc { __arc_ptr: crate::mem::transmute::<*const [T], *mut ArcInner<[T]>>(fat) }
            }
        }
    }

    impl<T: crate::default::Default> crate::default::Default for Arc<T> {
        fn default() -> Arc<T> {
            Arc::new(T::default())
        }
    }

    impl Arc<dyn crate::any::Any> {
        pub fn downcast<T: crate::any::Any>(
            self,
        ) -> crate::result::Result<Arc<T>, Arc<dyn crate::any::Any>> {
            let tid = unsafe { (&(*self.__arc_ptr).value).type_id() };
            if tid == crate::any::TypeId::of::<T>() {
                let raw: *mut ArcInner<T> = self.__arc_ptr as *mut ArcInner<T>;
                crate::mem::forget(self);
                crate::result::Result::Ok(Arc { __arc_ptr: raw })
            } else {
                crate::result::Result::Err(self)
            }
        }
    }

    impl<T: ?Sized> crate::ops::Drop for Arc<T> {
        fn drop(&mut self) {
            unsafe {
                (*self.__arc_ptr).strong -= 1;
                if (*self.__arc_ptr).strong == 0 {
                    crate::ptr::drop_in_place(&mut (*self.__arc_ptr).value as *mut T);
                    crate::alloc::free(self.__arc_ptr as *mut u8);
                }
            }
        }
    }

    pub struct Weak<T> {
        pub __arc_ptr: *mut ArcInner<T>,
    }

    impl<T> Weak<T> {
        pub const fn new() -> Weak<T> {
            Weak {
                __arc_ptr: 0 as *mut ArcInner<T>,
            }
        }
        pub fn upgrade(&self) -> crate::option::Option<Arc<T>> {
            if (self.__arc_ptr as usize) == 0 {
                return crate::option::Option::None;
            }
            unsafe {
                if (*self.__arc_ptr).strong == 0 {
                    crate::option::Option::None
                } else {
                    (*self.__arc_ptr).strong += 1;
                    crate::option::Option::Some(Arc {
                        __arc_ptr: self.__arc_ptr,
                    })
                }
            }
        }
        pub fn strong_count(&self) -> usize {
            if (self.__arc_ptr as usize) == 0 {
                0
            } else {
                unsafe { (*self.__arc_ptr).strong }
            }
        }
    }

    impl<T> crate::default::Default for Weak<T> {
        fn default() -> Weak<T> {
            Weak::new()
        }
    }
    impl<T> crate::clone::Clone for Weak<T> {
        fn clone(&self) -> Weak<T> {
            Weak {
                __arc_ptr: self.__arc_ptr,
            }
        }
    }

    pub struct PoisonError<T> {
        guard: T,
    }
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
    impl<T> crate::fmt::Debug for PoisonError<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Write::write_str(f, "PoisonError { .. }")
        }
    }
    impl<T> crate::fmt::Display for PoisonError<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Write::write_str(f, "poisoned lock: another task failed inside")
        }
    }

    pub enum TryLockError<T> {
        Poisoned(PoisonError<T>),
        WouldBlock,
    }

    pub type LockResult<Guard> = crate::result::Result<Guard, PoisonError<Guard>>;
    pub type TryLockResult<Guard> = crate::result::Result<Guard, TryLockError<Guard>>;

    pub struct MutexGuard<T> {
        __ptr: *mut T,
    }
    impl<T> crate::ops::Deref for MutexGuard<T> {
        type Target = T;
        fn deref(&self) -> &T {
            unsafe { &*self.__ptr }
        }
    }
    impl<T> crate::ops::DerefMut for MutexGuard<T> {
        fn deref_mut(&mut self) -> &mut T {
            unsafe { &mut *self.__ptr }
        }
    }
    impl<T: crate::fmt::Debug> crate::fmt::Debug for MutexGuard<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            unsafe { crate::fmt::Debug::fmt(&*self.__ptr, f) }
        }
    }
    impl<T: crate::fmt::Display> crate::fmt::Display for MutexGuard<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            unsafe { crate::fmt::Display::fmt(&*self.__ptr, f) }
        }
    }

    pub struct Mutex<T> {
        data: crate::cell::UnsafeCell<T>,
    }
    impl<T> Mutex<T> {
        pub const fn new(t: T) -> Mutex<T> {
            Mutex {
                data: crate::cell::UnsafeCell::new(t),
            }
        }
        pub fn lock(&self) -> LockResult<MutexGuard<T>> {
            crate::result::Result::Ok(MutexGuard {
                __ptr: self.data.get(),
            })
        }
        pub fn try_lock(&self) -> TryLockResult<MutexGuard<T>> {
            crate::result::Result::Ok(MutexGuard {
                __ptr: self.data.get(),
            })
        }
        pub fn is_poisoned(&self) -> bool {
            false
        }
        pub fn into_inner(self) -> LockResult<T> {
            crate::result::Result::Ok(self.data.into_inner())
        }
        pub fn get_mut(&mut self) -> LockResult<&mut T> {
            crate::result::Result::Ok(self.data.get_mut())
        }
    }
    impl<T: crate::default::Default> crate::default::Default for Mutex<T> {
        fn default() -> Mutex<T> {
            Mutex::new(T::default())
        }
    }
    impl<T> crate::convert::From<T> for Mutex<T> {
        fn from(t: T) -> Mutex<T> {
            Mutex::new(t)
        }
    }
    impl<T: crate::fmt::Debug> crate::fmt::Debug for Mutex<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            let mut d = f.debug_struct("Mutex");
            d.field("data", unsafe { &*self.data.get() });
            d.finish()
        }
    }

    pub struct RwLockReadGuard<T> {
        __ptr: *const T,
    }
    impl<T> crate::ops::Deref for RwLockReadGuard<T> {
        type Target = T;
        fn deref(&self) -> &T {
            unsafe { &*self.__ptr }
        }
    }
    impl<T: crate::fmt::Debug> crate::fmt::Debug for RwLockReadGuard<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            unsafe { crate::fmt::Debug::fmt(&*self.__ptr, f) }
        }
    }

    pub struct RwLockWriteGuard<T> {
        __ptr: *mut T,
    }
    impl<T> crate::ops::Deref for RwLockWriteGuard<T> {
        type Target = T;
        fn deref(&self) -> &T {
            unsafe { &*self.__ptr }
        }
    }
    impl<T> crate::ops::DerefMut for RwLockWriteGuard<T> {
        fn deref_mut(&mut self) -> &mut T {
            unsafe { &mut *self.__ptr }
        }
    }
    impl<T: crate::fmt::Debug> crate::fmt::Debug for RwLockWriteGuard<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            unsafe { crate::fmt::Debug::fmt(&*self.__ptr, f) }
        }
    }

    pub struct RwLock<T> {
        data: crate::cell::UnsafeCell<T>,
    }
    impl<T> RwLock<T> {
        pub const fn new(t: T) -> RwLock<T> {
            RwLock {
                data: crate::cell::UnsafeCell::new(t),
            }
        }
        pub fn read(&self) -> LockResult<RwLockReadGuard<T>> {
            crate::result::Result::Ok(RwLockReadGuard {
                __ptr: self.data.get() as *const T,
            })
        }
        pub fn try_read(&self) -> TryLockResult<RwLockReadGuard<T>> {
            crate::result::Result::Ok(RwLockReadGuard {
                __ptr: self.data.get() as *const T,
            })
        }
        pub fn write(&self) -> LockResult<RwLockWriteGuard<T>> {
            crate::result::Result::Ok(RwLockWriteGuard {
                __ptr: self.data.get(),
            })
        }
        pub fn try_write(&self) -> TryLockResult<RwLockWriteGuard<T>> {
            crate::result::Result::Ok(RwLockWriteGuard {
                __ptr: self.data.get(),
            })
        }
        pub fn is_poisoned(&self) -> bool {
            false
        }
        pub fn into_inner(self) -> LockResult<T> {
            crate::result::Result::Ok(self.data.into_inner())
        }
        pub fn get_mut(&mut self) -> LockResult<&mut T> {
            crate::result::Result::Ok(self.data.get_mut())
        }
    }
    impl<T: crate::default::Default> crate::default::Default for RwLock<T> {
        fn default() -> RwLock<T> {
            RwLock::new(T::default())
        }
    }
    impl<T> crate::convert::From<T> for RwLock<T> {
        fn from(t: T) -> RwLock<T> {
            RwLock::new(t)
        }
    }
    impl<T: crate::fmt::Debug> crate::fmt::Debug for RwLock<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            let mut d = f.debug_struct("RwLock");
            d.field("data", unsafe { &*self.data.get() });
            d.finish()
        }
    }

    pub struct Once {
        done: crate::sync::atomic::AtomicBool,
    }
    impl Once {
        pub const fn new() -> Once {
            Once {
                done: crate::sync::atomic::AtomicBool::new(false),
            }
        }
        pub fn call_once<F: FnOnce()>(&self, f: F) {
            if !self.done.swap(true, crate::sync::atomic::Ordering::SeqCst) {
                f();
            }
        }
        pub fn is_completed(&self) -> bool {
            self.done.load(crate::sync::atomic::Ordering::SeqCst)
        }
    }

    pub const ONCE_INIT: Once = Once::new();

    pub struct OnceLock<T> {
        cell: crate::cell::OnceCell<T>,
    }
    impl<T> OnceLock<T> {
        pub const fn new() -> OnceLock<T> {
            OnceLock {
                cell: crate::cell::OnceCell::new(),
            }
        }
        pub fn get(&self) -> crate::option::Option<&T> {
            self.cell.get()
        }
        pub fn get_mut(&mut self) -> crate::option::Option<&mut T> {
            self.cell.get_mut()
        }
        pub fn set(&self, value: T) -> crate::result::Result<(), T> {
            self.cell.set(value)
        }
        pub fn get_or_init<F: FnOnce() -> T>(&self, f: F) -> &T {
            self.cell.get_or_init(f)
        }
        pub fn get_or_try_init<F: FnOnce() -> crate::result::Result<T, E>, E>(
            &self,
            f: F,
        ) -> crate::result::Result<&T, E> {
            self.cell.get_or_try_init(f)
        }
        pub fn into_inner(self) -> crate::option::Option<T> {
            self.cell.into_inner()
        }
        pub fn take(&mut self) -> crate::option::Option<T> {
            self.cell.take()
        }
    }
    impl<T> crate::default::Default for OnceLock<T> {
        fn default() -> OnceLock<T> {
            OnceLock::new()
        }
    }
    impl<T: crate::clone::Clone> crate::clone::Clone for OnceLock<T> {
        fn clone(&self) -> OnceLock<T> {
            OnceLock {
                cell: self.cell.clone(),
            }
        }
    }
    impl<T: crate::cmp::PartialEq> crate::cmp::PartialEq for OnceLock<T> {
        fn eq(&self, other: &OnceLock<T>) -> bool {
            self.get() == other.get()
        }
    }
    impl<T: crate::cmp::Eq> crate::cmp::Eq for OnceLock<T> {}
    impl<T: crate::fmt::Debug> crate::fmt::Debug for OnceLock<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            let mut d = f.debug_tuple("OnceLock");
            if let crate::option::Option::Some(v) = self.get() {
                d.field(v);
            }
            d.finish()
        }
    }

    pub struct LazyLock<T, F = fn() -> T> {
        val: crate::cell::UnsafeCell<crate::option::Option<T>>,
        init: crate::cell::UnsafeCell<crate::option::Option<F>>,
    }
    impl<T, F> LazyLock<T, F> {
        pub const fn new(f: F) -> LazyLock<T, F> {
            LazyLock {
                val: crate::cell::UnsafeCell::new(crate::option::Option::None),
                init: crate::cell::UnsafeCell::new(crate::option::Option::Some(f)),
            }
        }
    }
    impl<T, F: FnOnce() -> T> LazyLock<T, F> {
        pub fn force(this: &LazyLock<T, F>) -> &T {
            unsafe {
                let slot = &mut *this.val.get();
                if slot.is_none() {
                    let f = (*this.init.get()).take().unwrap();
                    *slot = crate::option::Option::Some(f());
                }
                match slot {
                    crate::option::Option::Some(v) => v,
                    crate::option::Option::None => unreachable!(),
                }
            }
        }
    }
    impl<T, F: FnOnce() -> T> crate::ops::Deref for LazyLock<T, F> {
        type Target = T;
        fn deref(&self) -> &T {
            LazyLock::force(self)
        }
    }

    pub struct BarrierWaitResult(bool);
    impl BarrierWaitResult {
        pub fn is_leader(&self) -> bool { self.0 }
    }
    pub struct Barrier {
        _n: usize,
    }
    impl Barrier {
        pub const fn new(n: usize) -> Barrier { Barrier { _n: n } }
        pub fn wait(&self) -> BarrierWaitResult { BarrierWaitResult(true) }
    }

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub struct WaitTimeoutResult(bool);
    impl WaitTimeoutResult {
        pub fn timed_out(&self) -> bool { self.0 }
    }

    pub struct Condvar;
    impl Condvar {
        pub const fn new() -> Condvar { Condvar }
        pub fn notify_one(&self) {}
        pub fn notify_all(&self) {}
        pub fn wait<T>(&self, guard: MutexGuard<T>) -> LockResult<MutexGuard<T>> {
            crate::result::Result::Ok(guard)
        }
        pub fn wait_while<T, F: FnMut(&mut T) -> bool>(
            &self,
            mut guard: MutexGuard<T>,
            mut condition: F,
        ) -> LockResult<MutexGuard<T>> {
            while condition(&mut *guard) {
                break;
            }
            crate::result::Result::Ok(guard)
        }
        pub fn wait_timeout<T>(
            &self,
            guard: MutexGuard<T>,
            _dur: crate::time::Duration,
        ) -> LockResult<(MutexGuard<T>, WaitTimeoutResult)> {
            crate::result::Result::Ok((guard, WaitTimeoutResult(true)))
        }
    }

    pub mod mpsc {
        use crate::option::Option;
        use crate::result::Result;

        #[derive(Copy, Clone, PartialEq, Eq, Debug)]
        pub struct SendError<T>(pub T);

        #[derive(Copy, Clone, PartialEq, Eq, Debug)]
        pub enum TrySendError<T> {
            Full(T),
            Disconnected(T),
        }

        #[derive(Copy, Clone, PartialEq, Eq, Debug)]
        pub struct RecvError;

        #[derive(Copy, Clone, PartialEq, Eq, Debug)]
        pub enum TryRecvError {
            Empty,
            Disconnected,
        }

        pub struct ChannelInner<T> {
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

        pub fn channel<T>() -> (Sender<T>, Receiver<T>) {
            let inner = crate::sync::Arc::new(crate::cell::UnsafeCell::new(ChannelInner {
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
                    if !ch.rx_alive {
                        return Result::Err(SendError(t));
                    }
                    ch.buf.push(t);
                    Result::Ok(())
                }
            }
        }
        impl<T> crate::clone::Clone for Sender<T> {
            fn clone(&self) -> Sender<T> {
                unsafe {
                    (*(*self.inner).get()).senders += 1;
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
                    if ch.senders > 0 {
                        ch.senders -= 1;
                    }
                }
            }
        }

        impl<T> SyncSender<T> {
            pub fn send(&self, t: T) -> Result<(), SendError<T>> {
                unsafe {
                    let ch = &mut *(*self.inner).get();
                    if !ch.rx_alive {
                        return Result::Err(SendError(t));
                    }
                    ch.buf.push(t);
                    Result::Ok(())
                }
            }
            pub fn try_send(&self, t: T) -> Result<(), TrySendError<T>> {
                unsafe {
                    let ch = &mut *(*self.inner).get();
                    if !ch.rx_alive {
                        return Result::Err(TrySendError::Disconnected(t));
                    }
                    if self.bound > 0 && ch.buf.len() - ch.head >= self.bound {
                        return Result::Err(TrySendError::Full(t));
                    }
                    ch.buf.push(t);
                    Result::Ok(())
                }
            }
        }
        impl<T> crate::clone::Clone for SyncSender<T> {
            fn clone(&self) -> SyncSender<T> {
                unsafe {
                    (*(*self.inner).get()).senders += 1;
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
                    if ch.senders > 0 {
                        ch.senders -= 1;
                    }
                }
            }
        }

        impl<T> Receiver<T> {
            pub fn try_recv(&self) -> Result<T, TryRecvError> {
                unsafe {
                    let ch = &mut *(*self.inner).get();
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
                        Result::Ok(val)
                    } else if ch.senders == 0 {
                        Result::Err(TryRecvError::Disconnected)
                    } else {
                        Result::Err(TryRecvError::Empty)
                    }
                }
            }
            pub fn recv(&self) -> Result<T, RecvError> {
                match self.try_recv() {
                    Result::Ok(v) => Result::Ok(v),
                    Result::Err(_) => Result::Err(RecvError),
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
                    ch.rx_alive = false;
                    while ch.head < ch.buf.len() {
                        let elem_sz = crate::mem::size_of::<T>();
                        let p = ((ch.buf.__ptr as usize) + ch.head * elem_sz) as *mut T;
                        crate::ptr::drop_in_place(p);
                        ch.head += 1;
                    }
                    ch.buf.__len = 0;
                    ch.head = 0;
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
}

