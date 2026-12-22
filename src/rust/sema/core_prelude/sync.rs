pub mod sync {
    pub mod atomic {
        use crate::cell::UnsafeCell;
        use crate::result::Result;

        #[derive(Copy, Clone, PartialEq, Eq, Debug)]
        pub enum Ordering {
            Relaxed,
            Release,
            Acquire,
            AcqRel,
            SeqCst,
        }

        #[inline(always)]
        unsafe fn __atomic_fence_acquire() {}
        #[inline(always)]
        unsafe fn __atomic_fence_release() {}
        #[inline(always)]
        unsafe fn __atomic_fence_acqrel() {}
        #[inline(always)]
        unsafe fn __atomic_fence_seqcst() {}
        #[inline(always)]
        unsafe fn __atomic_compiler_fence() {}

        #[inline(always)]
        unsafe fn __atomic_load_relaxed<T>(p: *const T) -> T { unsafe { *p } }
        #[inline(always)]
        unsafe fn __atomic_load_acquire<T>(p: *const T) -> T { unsafe { *p } }
        #[inline(always)]
        unsafe fn __atomic_load_seqcst<T>(p: *const T) -> T { unsafe { *p } }

        #[inline(always)]
        unsafe fn __atomic_store_relaxed<T>(p: *mut T, v: T) { unsafe { *p = v; } }
        #[inline(always)]
        unsafe fn __atomic_store_release<T>(p: *mut T, v: T) { unsafe { *p = v; } }
        #[inline(always)]
        unsafe fn __atomic_store_seqcst<T>(p: *mut T, v: T) { unsafe { *p = v; } }

        macro_rules! decl_atomic_rmw_stubs {
            ($($op:ident),*) => {
                $(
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
        pub fn fence(order: Ordering) {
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
        pub fn compiler_fence(_order: Ordering) {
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
            pub fn load(&self, order: Ordering) -> bool {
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
            pub fn store(&self, val: bool, order: Ordering) {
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
            pub fn swap(&self, val: bool, order: Ordering) -> bool {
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
            pub fn compare_exchange(&self, current: bool, new: bool, s: Ordering, f: Ordering) -> Result<bool, bool> {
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
            pub fn compare_exchange_weak(&self, current: bool, new: bool, s: Ordering, f: Ordering) -> Result<bool, bool> {
                self.compare_exchange(current, new, s, f)
            }
            #[inline]
            pub fn compare_and_swap(&self, current: bool, new: bool, order: Ordering) -> bool {
                match self.compare_exchange(current, new, order, order) {
                    Result::Ok(v) | Result::Err(v) => v,
                }
            }
            #[inline]
            pub fn fetch_and(&self, val: bool, order: Ordering) -> bool {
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
            pub fn fetch_nand(&self, val: bool, order: Ordering) -> bool {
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
            pub fn fetch_or(&self, val: bool, order: Ordering) -> bool {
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
            pub fn fetch_xor(&self, val: bool, order: Ordering) -> bool {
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
            pub fn into_inner(self) -> bool {
                self.v.into_inner()
            }
            #[inline]
            pub fn get_mut(&mut self) -> &mut bool {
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
            pub fn get_mut(&mut self) -> &mut *mut T {
                self.p.get_mut()
            }
            #[inline]
            pub fn into_inner(self) -> *mut T {
                self.p.into_inner()
            }
            #[inline]
            pub unsafe fn from_ptr(ptr: *mut *mut T) -> &AtomicPtr<T> {
                unsafe { &*(ptr as *const AtomicPtr<T>) }
            }
            #[inline]
            pub fn load(&self, order: Ordering) -> *mut T {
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
            pub fn store(&self, ptr: *mut T, order: Ordering) {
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
            pub fn swap(&self, ptr: *mut T, order: Ordering) -> *mut T {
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
        impl<T> crate::convert::From<*mut T> for AtomicPtr<T> {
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
        impl crate::convert::From<bool> for AtomicBool {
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

    #[cfg(not(target_os = "windows"))]
    extern "C" {
        fn sched_yield() -> i32;
        fn usleep(usec: u32) -> i32;
    }
    #[cfg(target_os = "windows")]
    #[link(name = "kernel32")]
    extern "system" {
        fn SwitchToThread() -> i32;
        fn Sleep(dwMilliseconds: u32);
    }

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

    #[inline]
    fn __unlock_u32(lock: &atomic::AtomicU32) {
        lock.store(0, atomic::Ordering::Release);
    }

    #[repr(C)]
    pub struct ArcInner<T: ?Sized> {
        pub strong: atomic::AtomicUsize,
        pub weak: atomic::AtomicUsize,
        pub value: T,
    }

    #[repr(transparent)]
    pub struct Arc<T: ?Sized> {
        pub __arc_ptr: *mut ArcInner<T>,
    }

    impl<T> Arc<T> {
        pub fn new(value: T) -> Arc<T> {
            let sz = crate::mem::size_of::<ArcInner<T>>();
            let raw = unsafe {
                if sz == 0 {
                    crate::alloc::malloc(1)
                } else {
                    crate::alloc::alloc(crate::alloc::Layout::new::<ArcInner<T>>())
                }
            } as *mut ArcInner<T>;
            unsafe {
                crate::ptr::write(
                    raw,
                    ArcInner {
                        strong: atomic::AtomicUsize::new(1),
                        weak: atomic::AtomicUsize::new(1),
                        value,
                    },
                );
            }
            Arc { __arc_ptr: raw }
        }
        pub fn new_cyclic<F: crate::ops::FnOnce(&Weak<T>) -> T>(data_fn: F) -> Arc<T> {
            let raw = unsafe {
                crate::alloc::alloc(crate::alloc::Layout::new::<ArcInner<T>>()) as *mut ArcInner<T>
            };
            unsafe {
                crate::ptr::write(&mut (*raw).strong, atomic::AtomicUsize::new(0));
                crate::ptr::write(&mut (*raw).weak, atomic::AtomicUsize::new(2));
            }
            let weak: Weak<T> = Weak { __arc_ptr: raw };
            let value = data_fn(&weak);
            unsafe {
                crate::ptr::write(&mut (*raw).value, value);
                (*raw).strong.store(1, atomic::Ordering::Release);
            }
            crate::mem::drop(weak);
            Arc { __arc_ptr: raw }
        }
        pub fn new_uninit() -> Arc<crate::mem::MaybeUninit<T>> {
            Arc::new(crate::mem::MaybeUninit::uninit())
        }
        pub fn new_uninit_slice(len: usize) -> Arc<[crate::mem::MaybeUninit<T>]> {
            let elem_size = crate::mem::size_of::<T>();
            let elem_align = crate::mem::align_of::<T>();
            let min_hdr = 2 * crate::mem::size_of::<usize>();
            let header = if elem_align > min_hdr { elem_align } else { min_hdr };
            let raw = unsafe {
                crate::alloc::alloc(crate::alloc::Layout::from_size_align_unchecked(
                    header + len * elem_size,
                    header,
                ))
            };
            unsafe {
                *(raw as *mut usize) = 1;
                *((raw as usize + crate::mem::size_of::<usize>()) as *mut usize) = 1;
                let fat = crate::ptr::slice_from_raw_parts(
                    raw as *const crate::mem::MaybeUninit<T>,
                    len,
                );
                Arc {
                    __arc_ptr: crate::mem::transmute::<
                        *const [crate::mem::MaybeUninit<T>],
                        *mut ArcInner<[crate::mem::MaybeUninit<T>]>,
                    >(fat),
                }
            }
        }
        pub fn new_zeroed_slice(len: usize) -> Arc<[crate::mem::MaybeUninit<T>]> {
            let mut a = Arc::<T>::new_uninit_slice(len);
            let elem_size = crate::mem::size_of::<T>();
            if len > 0 && elem_size > 0 {
                if let crate::option::Option::Some(sl) = Arc::get_mut(&mut a) {
                    unsafe {
                        crate::ptr::write_bytes(sl.as_mut_ptr() as *mut u8, 0, len * elem_size);
                    }
                }
            }
            a
        }
        pub fn pin(value: T) -> crate::pin::Pin<Arc<T>> {
            crate::pin::Pin { pointer: Arc::new(value) }
        }
        pub fn make_mut(this: &mut Arc<T>) -> &mut T where T: crate::clone::Clone {
            unsafe {
                if (*this.__arc_ptr).strong.load(atomic::Ordering::Acquire) > 1 {
                    let cloned = crate::clone::Clone::clone(&(*this.__arc_ptr).value);
                    *this = Arc::new(cloned);
                }
                &mut (*this.__arc_ptr).value
            }
        }
        pub fn try_unwrap(this: Arc<T>) -> crate::result::Result<T, Arc<T>> {
            unsafe {
                if (*this.__arc_ptr)
                    .strong
                    .compare_exchange(
                        1,
                        0,
                        atomic::Ordering::Acquire,
                        atomic::Ordering::Relaxed,
                    )
                    .is_ok()
                {
                    let p = this.__arc_ptr;
                    let val = crate::ptr::read(&(*p).value as *const T);
                    if (*p).weak.fetch_sub(1, atomic::Ordering::Release) == 1 {
                        atomic::fence(atomic::Ordering::Acquire);
                        crate::alloc::__dealloc_aligned(
                            p as *mut u8,
                            crate::mem::align_of::<ArcInner<T>>(),
                        );
                    }
                    crate::mem::forget(this);
                    crate::result::Result::Ok(val)
                } else {
                    crate::result::Result::Err(this)
                }
            }
        }
        pub fn into_inner(this: Arc<T>) -> crate::option::Option<T> {
            match Arc::try_unwrap(this) {
                crate::result::Result::Ok(v) => crate::option::Option::Some(v),
                crate::result::Result::Err(_) => crate::option::Option::None,
            }
        }
        pub fn unwrap_or_clone(this: Arc<T>) -> T where T: crate::clone::Clone {
            match Arc::try_unwrap(this) {
                crate::result::Result::Ok(v) => v,
                crate::result::Result::Err(a) => crate::clone::Clone::clone(&*a),
            }
        }
    }

    impl<T: ?Sized> Arc<T> {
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
            let hdr = 2 * crate::mem::size_of::<usize>();
            let off = if a > hdr { a } else { hdr };
            let mut raw = ptr as *mut ArcInner<T>;
            unsafe {
                let data_slot = &mut raw as *mut *mut ArcInner<T> as *mut usize;
                *data_slot = (*data_slot) - off;
            }
            Arc { __arc_ptr: raw }
        }
        pub unsafe fn increment_strong_count(ptr: *const T) {
            let a = crate::mem::align_of::<T>();
            let hdr = 2 * crate::mem::size_of::<usize>();
            let off = if a > hdr { a } else { hdr };
            let mut raw = ptr as *mut ArcInner<T>;
            unsafe {
                let data_slot = &mut raw as *mut *mut ArcInner<T> as *mut usize;
                *data_slot = (*data_slot) - off;
                (*raw).strong.fetch_add(1, atomic::Ordering::Relaxed);
            }
        }
        pub unsafe fn decrement_strong_count(ptr: *const T) {
            let _ = unsafe { Arc::from_raw(ptr) };
        }
        #[inline]
        pub fn strong_count(this: &Arc<T>) -> usize {
            unsafe { (*this.__arc_ptr).strong.load(atomic::Ordering::Acquire) as usize }
        }
        #[inline]
        pub fn weak_count(this: &Arc<T>) -> usize {
            unsafe {
                let w = (*this.__arc_ptr).weak.load(atomic::Ordering::Acquire) as usize;
                if w > 0 { w - 1 } else { 0 }
            }
        }
        #[inline]
        pub fn downgrade(this: &Arc<T>) -> Weak<T> {
            unsafe {
                (*this.__arc_ptr).weak.fetch_add(1, atomic::Ordering::Relaxed);
            }
            Weak { __arc_ptr: this.__arc_ptr }
        }
        #[inline]
        pub fn ptr_eq(this: &Arc<T>, other: &Arc<T>) -> bool {
            (this.__arc_ptr as *const u8 as usize) == (other.__arc_ptr as *const u8 as usize)
        }
        #[inline]
        pub fn clone(this: &Arc<T>) -> Arc<T> {
            unsafe {
                (*this.__arc_ptr).strong.fetch_add(1, atomic::Ordering::Relaxed);
            }
            Arc { __arc_ptr: this.__arc_ptr }
        }
        pub fn get_mut(this: &mut Arc<T>) -> crate::option::Option<&mut T> {
            unsafe {
                if (*this.__arc_ptr).strong.load(atomic::Ordering::Acquire) == 1
                    && (*this.__arc_ptr).weak.load(atomic::Ordering::Acquire) == 1
                {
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
        #[inline]
        fn deref(&self) -> &T {
            unsafe { &(*self.__arc_ptr).value }
        }
    }

    impl<T: crate::hash::Hash + ?Sized> crate::hash::Hash for Arc<T> {
        fn hash<H: crate::hash::Hasher>(&self, state: &mut H) {
            crate::hash::Hash::hash(unsafe { &(*self.__arc_ptr).value }, state);
        }
    }

    impl<T: crate::cmp::PartialEq + ?Sized> crate::cmp::PartialEq for Arc<T> {
        fn eq(&self, other: &Arc<T>) -> bool {
            unsafe { crate::cmp::PartialEq::eq(&(*self.__arc_ptr).value, &(*other.__arc_ptr).value) }
        }
    }

    impl<T: crate::cmp::Eq + ?Sized> crate::cmp::Eq for Arc<T> {}

    impl<T: crate::cmp::PartialOrd + ?Sized> crate::cmp::PartialOrd for Arc<T> {
        fn partial_cmp(&self, other: &Arc<T>) -> crate::option::Option<crate::cmp::Ordering> {
            unsafe { crate::cmp::PartialOrd::partial_cmp(&(*self.__arc_ptr).value, &(*other.__arc_ptr).value) }
        }
    }

    impl<T: crate::cmp::Ord + ?Sized> crate::cmp::Ord for Arc<T> {
        fn cmp(&self, other: &Arc<T>) -> crate::cmp::Ordering {
            unsafe { crate::cmp::Ord::cmp(&(*self.__arc_ptr).value, &(*other.__arc_ptr).value) }
        }
    }

    impl crate::convert::From<&str> for Arc<str> {
        fn from(s: &str) -> Arc<str> {
            let bs = s.as_bytes();
            let len = bs.len();
            let hdr = 2 * crate::mem::size_of::<usize>();
            let raw = unsafe { crate::alloc::malloc(hdr + len) };
            unsafe {
                *(raw as *mut usize) = 1;
                *((raw as usize + crate::mem::size_of::<usize>()) as *mut usize) = 1;
                if len > 0 {
                    crate::alloc::memcpy(((raw as usize) + hdr) as *mut u8, bs.as_ptr(), len);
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
            let hdr = 2 * crate::mem::size_of::<usize>();
            let raw = unsafe { crate::alloc::malloc(hdr + len) };
            unsafe {
                *(raw as *mut usize) = 1;
                *((raw as usize + crate::mem::size_of::<usize>()) as *mut usize) = 1;
                if len > 0 {
                    crate::alloc::memcpy(((raw as usize) + hdr) as *mut u8, bs.as_ptr(), len);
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

    impl<T: crate::fmt::Debug + ?Sized> crate::fmt::Debug for Arc<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            unsafe { crate::fmt::Debug::fmt(&(*self.__arc_ptr).value, f) }
        }
    }

    impl<T> Arc<crate::mem::MaybeUninit<T>> {
        pub unsafe fn assume_init(self) -> Arc<T> {
            unsafe { Arc::from_raw(Arc::into_raw(self) as *const T) }
        }
    }

    impl<T> Arc<[crate::mem::MaybeUninit<T>]> {
        pub unsafe fn assume_init(self) -> Arc<[T]> {
            let ptr = self.__arc_ptr;
            crate::mem::forget(self);
            Arc {
                __arc_ptr: unsafe {
                    crate::mem::transmute::<
                        *mut ArcInner<[crate::mem::MaybeUninit<T>]>,
                        *mut ArcInner<[T]>,
                    >(ptr)
                },
            }
        }
    }

    impl<T: ?Sized> crate::fmt::Pointer for Arc<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            let p: *const u8 = unsafe { &(*self.__arc_ptr).value as *const T as *const u8 };
            crate::fmt::Pointer::fmt(&p, f)
        }
    }

    impl<T: crate::fmt::Display + ?Sized> crate::fmt::Display for Arc<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            unsafe { crate::fmt::Display::fmt(&(*self.__arc_ptr).value, f) }
        }
    }

    impl<T: ?Sized + crate::error::Error> crate::error::Error for Arc<T> {
        fn source(&self) -> crate::option::Option<&dyn crate::error::Error> {
            unsafe { crate::error::Error::source(&(*self.__arc_ptr).value) }
        }
    }

    impl<T: crate::clone::Clone> crate::convert::From<&[T]> for Arc<[T]> {
        fn from(s: &[T]) -> Arc<[T]> {
            let len = s.len();
            let elem_size = crate::mem::size_of::<T>();
            let elem_align = crate::mem::align_of::<T>();
            let min_hdr = 2 * crate::mem::size_of::<usize>();
            let header = if elem_align > min_hdr { elem_align } else { min_hdr };
            let raw = unsafe {
                crate::alloc::alloc(crate::alloc::Layout::from_size_align_unchecked(
                    header + len * elem_size,
                    header,
                ))
            };
            unsafe {
                *(raw as *mut usize) = 1;
                *((raw as usize + crate::mem::size_of::<usize>()) as *mut usize) = 1;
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

    impl<T: crate::clone::Clone> crate::convert::From<&mut [T]> for Arc<[T]> {
        fn from(s: &mut [T]) -> Arc<[T]> {
            <Arc<[T]> as crate::convert::From<&[T]>>::from(&*s)
        }
    }

    impl<T, const N: usize> crate::convert::From<[T; N]> for Arc<[T]> {
        fn from(arr: [T; N]) -> Arc<[T]> {
            let elem_size = crate::mem::size_of::<T>();
            let elem_align = crate::mem::align_of::<T>();
            let min_hdr = 2 * crate::mem::size_of::<usize>();
            let header = if elem_align > min_hdr { elem_align } else { min_hdr };
            let raw = unsafe {
                crate::alloc::alloc(crate::alloc::Layout::from_size_align_unchecked(
                    header + N * elem_size,
                    header,
                ))
            };
            unsafe {
                *(raw as *mut usize) = 1;
                *((raw as usize + crate::mem::size_of::<usize>()) as *mut usize) = 1;
                let dst = ((raw as usize) + header) as *mut T;
                let arr = crate::mem::ManuallyDrop::new(arr);
                crate::ptr::copy_nonoverlapping(arr.as_ptr(), dst, N);
                let fat = crate::ptr::slice_from_raw_parts(raw as *const T, N);
                Arc { __arc_ptr: crate::mem::transmute::<*const [T], *mut ArcInner<[T]>>(fat) }
            }
        }
    }

    impl<T: crate::clone::Clone, const N: usize> crate::convert::From<&[T; N]> for Arc<[T]> {
        fn from(s: &[T; N]) -> Arc<[T]> {
            <Arc<[T]> as crate::convert::From<&[T]>>::from(&s[..])
        }
    }

    impl<T: crate::clone::Clone, const N: usize> crate::convert::From<&mut [T; N]> for Arc<[T]> {
        fn from(s: &mut [T; N]) -> Arc<[T]> {
            <Arc<[T]> as crate::convert::From<&[T]>>::from(&s[..])
        }
    }

    impl<T> crate::convert::From<crate::vec::Vec<T>> for Arc<[T]> {
        fn from(mut v: crate::vec::Vec<T>) -> Arc<[T]> {
            let len = v.len();
            let elem_size = crate::mem::size_of::<T>();
            let elem_align = crate::mem::align_of::<T>();
            let min_hdr = 2 * crate::mem::size_of::<usize>();
            let header = if elem_align > min_hdr { elem_align } else { min_hdr };
            let raw = unsafe {
                crate::alloc::alloc(crate::alloc::Layout::from_size_align_unchecked(
                    header + len * elem_size,
                    header,
                ))
            };
            unsafe {
                *(raw as *mut usize) = 1;
                *((raw as usize + crate::mem::size_of::<usize>()) as *mut usize) = 1;
                let dst = ((raw as usize) + header) as *mut T;
                if len > 0 && elem_size > 0 {
                    crate::alloc::memcpy(dst as *mut u8, v.as_ptr() as *const u8, len * elem_size);
                }
                v.__len = 0;
                let fat = crate::ptr::slice_from_raw_parts(raw as *const T, len);
                Arc { __arc_ptr: crate::mem::transmute::<*const [T], *mut ArcInner<[T]>>(fat) }
            }
        }
    }

    impl<T> crate::iter::FromIterator<T> for Arc<[T]> {
        fn from_iter<I: crate::iter::IntoIterator<Item = T>>(iter: I) -> Arc<[T]> {
            let v: crate::vec::Vec<T> = <crate::vec::Vec<T> as crate::iter::FromIterator<T>>::from_iter(iter);
            <Arc<[T]> as crate::convert::From<crate::vec::Vec<T>>>::from(v)
        }
    }

    impl<T> crate::convert::From<T> for Arc<T> {
        fn from(v: T) -> Arc<T> {
            Arc::new(v)
        }
    }

    impl<T: ?Sized> crate::convert::From<crate::boxed::Box<T>> for Arc<T> {
        fn from(b: crate::boxed::Box<T>) -> Arc<T> {
            let mut p: *mut T = crate::boxed::Box::into_raw(b);
            unsafe {
                let sz = crate::mem::size_of_val_raw(p as *const T);
                let align = crate::mem::align_of_val_raw(p as *const T);
                let min_hdr = 2 * crate::mem::size_of::<usize>();
                let hdr = if align > min_hdr { align } else { min_hdr };
                let raw = crate::alloc::alloc(
                    crate::alloc::Layout::from_size_align_unchecked(hdr + sz, hdr),
                );
                *(raw as *mut usize) = 1;
                *((raw as usize + crate::mem::size_of::<usize>()) as *mut usize) = 1;
                let src_data = *(&p as *const *mut T as *const *mut u8);
                if sz > 0 {
                    crate::alloc::memcpy(((raw as usize) + hdr) as *mut u8, src_data as *const u8, sz);
                    crate::alloc::__dealloc_aligned(src_data, align);
                }
                *(&mut p as *mut *mut T as *mut *mut u8) = raw;
                Arc { __arc_ptr: crate::mem::transmute_copy(&p) }
            }
        }
    }

    impl<T> crate::convert::From<crate::boxed::Box<[T]>> for Arc<[T]> {
        fn from(b: crate::boxed::Box<[T]>) -> Arc<[T]> {
            <Arc<[T]> as crate::convert::From<crate::vec::Vec<T>>>::from(b.into_vec())
        }
    }

    impl crate::convert::From<crate::boxed::Box<str>> for Arc<str> {
        fn from(b: crate::boxed::Box<str>) -> Arc<str> {
            <Arc<str> as crate::convert::From<&str>>::from(&*b)
        }
    }

    impl crate::convert::From<crate::borrow::Cow<str>> for Arc<str> {
        fn from(c: crate::borrow::Cow<str>) -> Arc<str> {
            <Arc<str> as crate::convert::From<&str>>::from(&*c)
        }
    }

    impl<T: crate::clone::Clone> crate::convert::From<crate::borrow::Cow<[T]>> for Arc<[T]> {
        fn from(c: crate::borrow::Cow<[T]>) -> Arc<[T]> {
            match c {
                crate::borrow::Cow::Borrowed(s) => <Arc<[T]> as crate::convert::From<&[T]>>::from(s),
                crate::borrow::Cow::Owned(v) => <Arc<[T]> as crate::convert::From<crate::vec::Vec<T>>>::from(v),
            }
        }
    }

    impl crate::default::Default for Arc<str> {
        fn default() -> Arc<str> {
            <Arc<str> as crate::convert::From<&str>>::from("")
        }
    }

    impl<T> crate::default::Default for Arc<[T]> {
        fn default() -> Arc<[T]> {
            <Arc<[T]> as crate::convert::From<crate::vec::Vec<T>>>::from(crate::vec::Vec::<T>::new())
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
                if (*self.__arc_ptr).strong.fetch_sub(1, atomic::Ordering::Release) == 1 {
                    atomic::fence(atomic::Ordering::Acquire);
                    let align = crate::mem::align_of_val_raw(self.__arc_ptr as *const ArcInner<T>);
                    crate::ptr::drop_in_place(&mut (*self.__arc_ptr).value as *mut T);
                    if (*self.__arc_ptr).weak.fetch_sub(1, atomic::Ordering::Release) == 1 {
                        atomic::fence(atomic::Ordering::Acquire);
                        crate::alloc::__dealloc_aligned(self.__arc_ptr as *mut u8, align);
                    }
                }
            }
        }
    }

    pub struct Weak<T: ?Sized> {
        pub __arc_ptr: *mut ArcInner<T>,
    }

    impl<T> Weak<T> {
        pub const fn new() -> Weak<T> {
            Weak {
                __arc_ptr: 0 as *mut ArcInner<T>,
            }
        }
        #[inline]
        pub fn as_ptr(&self) -> *const T {
            if (self.__arc_ptr as *const u8 as usize) == 0 {
                0 as *const T
            } else {
                unsafe { &(*self.__arc_ptr).value as *const T }
            }
        }
        pub fn into_raw(self) -> *const T {
            let p = self.as_ptr();
            crate::mem::forget(self);
            p
        }
        pub unsafe fn from_raw(ptr: *const T) -> Weak<T> {
            let a = crate::mem::align_of::<T>();
            let hdr = 2 * crate::mem::size_of::<usize>();
            let off = if a > hdr { a } else { hdr };
            if (ptr as usize) <= off {
                Weak {
                    __arc_ptr: 0 as *mut ArcInner<T>,
                }
            } else {
                let raw = ((ptr as usize) - off) as *mut ArcInner<T>;
                Weak { __arc_ptr: raw }
            }
        }
    }

    impl<T: ?Sized> Weak<T> {
        pub fn upgrade(&self) -> crate::option::Option<Arc<T>> {
            if (self.__arc_ptr as *const u8 as usize) == 0 {
                return crate::option::Option::None;
            }
            unsafe {
                let mut cur = (*self.__arc_ptr).strong.load(atomic::Ordering::Relaxed);
                loop {
                    if cur == 0 {
                        return crate::option::Option::None;
                    }
                    match (*self.__arc_ptr).strong.compare_exchange_weak(
                        cur,
                        cur + 1,
                        atomic::Ordering::Acquire,
                        atomic::Ordering::Relaxed,
                    ) {
                        crate::result::Result::Ok(_) => {
                            return crate::option::Option::Some(Arc {
                                __arc_ptr: self.__arc_ptr,
                            });
                        }
                        crate::result::Result::Err(obs) => cur = obs,
                    }
                }
            }
        }
        pub fn strong_count(&self) -> usize {
            if (self.__arc_ptr as *const u8 as usize) == 0 {
                0
            } else {
                unsafe { (*self.__arc_ptr).strong.load(atomic::Ordering::Acquire) as usize }
            }
        }
        pub fn weak_count(&self) -> usize {
            if (self.__arc_ptr as *const u8 as usize) == 0 {
                0
            } else {
                unsafe {
                    let s = (*self.__arc_ptr).strong.load(atomic::Ordering::Acquire);
                    let w = (*self.__arc_ptr).weak.load(atomic::Ordering::Acquire) as usize;
                    if s == 0 { 0 } else if w > 0 { w - 1 } else { 0 }
                }
            }
        }
        pub fn ptr_eq(&self, other: &Weak<T>) -> bool {
            (self.__arc_ptr as *const u8 as usize) == (other.__arc_ptr as *const u8 as usize)
        }
    }

    impl<T> crate::default::Default for Weak<T> {
        fn default() -> Weak<T> {
            Weak::new()
        }
    }
    impl<T: ?Sized> crate::fmt::Debug for Weak<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            f.write_str("(Weak)")
        }
    }
    impl<T: ?Sized> crate::clone::Clone for Weak<T> {
        fn clone(&self) -> Weak<T> {
            if (self.__arc_ptr as *const u8 as usize) != 0 {
                unsafe {
                    (*self.__arc_ptr).weak.fetch_add(1, atomic::Ordering::Relaxed);
                }
            }
            Weak {
                __arc_ptr: self.__arc_ptr,
            }
        }
    }
    impl<T: ?Sized> crate::ops::Drop for Weak<T> {
        fn drop(&mut self) {
            if (self.__arc_ptr as *const u8 as usize) != 0 {
                unsafe {
                    if (*self.__arc_ptr).weak.fetch_sub(1, atomic::Ordering::Release) == 1 {
                        atomic::fence(atomic::Ordering::Acquire);
                        let align = crate::mem::align_of_val_raw(self.__arc_ptr as *const ArcInner<T>);
                        crate::alloc::__dealloc_aligned(self.__arc_ptr as *mut u8, align);
                    }
                }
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
    impl<T> crate::fmt::Debug for TryLockError<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            match self {
                TryLockError::Poisoned(_) => crate::fmt::Write::write_str(f, "Poisoned(..)"),
                TryLockError::WouldBlock => crate::fmt::Write::write_str(f, "WouldBlock"),
            }
        }
    }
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

    pub type LockResult<Guard> = crate::result::Result<Guard, PoisonError<Guard>>;
    pub type TryLockResult<Guard> = crate::result::Result<Guard, TryLockError<Guard>>;

    pub struct MutexGuard<T: ?Sized> {
        __lock: *const atomic::AtomicU32,
        __ptr: *mut T,
    }
    impl<T: ?Sized> crate::ops::Drop for MutexGuard<T> {
        #[inline]
        fn drop(&mut self) {
            unsafe { __unlock_u32(&*self.__lock); }
        }
    }
    impl<T: ?Sized> crate::ops::Deref for MutexGuard<T> {
        type Target = T;
        #[inline]
        fn deref(&self) -> &T {
            unsafe { &*self.__ptr }
        }
    }
    impl<T: ?Sized> crate::ops::DerefMut for MutexGuard<T> {
        #[inline]
        fn deref_mut(&mut self) -> &mut T {
            unsafe { &mut *self.__ptr }
        }
    }
    impl<T: ?Sized + crate::fmt::Debug> crate::fmt::Debug for MutexGuard<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            unsafe { crate::fmt::Debug::fmt(&*self.__ptr, f) }
        }
    }
    impl<T: ?Sized + crate::fmt::Display> crate::fmt::Display for MutexGuard<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            unsafe { crate::fmt::Display::fmt(&*self.__ptr, f) }
        }
    }

    pub struct Mutex<T: ?Sized> {
        state: atomic::AtomicU32,
        data: crate::cell::UnsafeCell<T>,
    }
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

    pub struct RwLockReadGuard<T: ?Sized> {
        __state: *const atomic::AtomicUsize,
        __ptr: *const T,
    }
    impl<T: ?Sized> crate::ops::Drop for RwLockReadGuard<T> {
        #[inline]
        fn drop(&mut self) {
            unsafe { (*self.__state).fetch_sub(1, atomic::Ordering::Release); }
        }
    }
    impl<T: ?Sized> crate::ops::Deref for RwLockReadGuard<T> {
        type Target = T;
        #[inline]
        fn deref(&self) -> &T {
            unsafe { &*self.__ptr }
        }
    }
    impl<T: ?Sized + crate::fmt::Debug> crate::fmt::Debug for RwLockReadGuard<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            unsafe { crate::fmt::Debug::fmt(&*self.__ptr, f) }
        }
    }

    pub struct RwLockWriteGuard<T: ?Sized> {
        __state: *const atomic::AtomicUsize,
        __ptr: *mut T,
    }
    impl<T: ?Sized> crate::ops::Drop for RwLockWriteGuard<T> {
        #[inline]
        fn drop(&mut self) {
            unsafe { (*self.__state).store(0, atomic::Ordering::Release); }
        }
    }
    impl<T: ?Sized> crate::ops::Deref for RwLockWriteGuard<T> {
        type Target = T;
        #[inline]
        fn deref(&self) -> &T {
            unsafe { &*self.__ptr }
        }
    }
    impl<T: ?Sized> crate::ops::DerefMut for RwLockWriteGuard<T> {
        #[inline]
        fn deref_mut(&mut self) -> &mut T {
            unsafe { &mut *self.__ptr }
        }
    }
    impl<T: ?Sized + crate::fmt::Debug> crate::fmt::Debug for RwLockWriteGuard<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            unsafe { crate::fmt::Debug::fmt(&*self.__ptr, f) }
        }
    }

    pub struct RwLock<T: ?Sized> {
        state: atomic::AtomicUsize,
        data: crate::cell::UnsafeCell<T>,
    }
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

    pub struct Once {
        state: atomic::AtomicU8,
    }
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

    pub const ONCE_INIT: Once = Once::new();

    pub struct OnceLock<T> {
        state: atomic::AtomicU8,
        val: crate::cell::UnsafeCell<crate::option::Option<T>>,
    }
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
    impl<T> crate::default::Default for OnceLock<T> {
        fn default() -> OnceLock<T> {
            OnceLock::new()
        }
    }
    impl<T> crate::convert::From<T> for OnceLock<T> {
        #[inline]
        fn from(value: T) -> OnceLock<T> {
            OnceLock {
                state: atomic::AtomicU8::new(2),
                val: crate::cell::UnsafeCell::new(crate::option::Option::Some(value)),
            }
        }
    }
    impl<T: crate::clone::Clone> crate::clone::Clone for OnceLock<T> {
        fn clone(&self) -> OnceLock<T> {
            let out = OnceLock::new();
            if let crate::option::Option::Some(v) = self.get() {
                let _ = out.set(v.clone());
            }
            out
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
        state: atomic::AtomicU8,
        val: crate::cell::UnsafeCell<crate::option::Option<T>>,
        init: crate::cell::UnsafeCell<crate::option::Option<F>>,
    }
    impl<T, F> LazyLock<T, F> {
        pub const fn new(f: F) -> LazyLock<T, F> {
            LazyLock {
                state: atomic::AtomicU8::new(0),
                val: crate::cell::UnsafeCell::new(crate::option::Option::None),
                init: crate::cell::UnsafeCell::new(crate::option::Option::Some(f)),
            }
        }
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
    impl<T, F: FnOnce() -> T> LazyLock<T, F> {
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
    impl<T, F: FnOnce() -> T> crate::ops::Deref for LazyLock<T, F> {
        type Target = T;
        #[inline]
        fn deref(&self) -> &T {
            LazyLock::force(self)
        }
    }

    pub struct BarrierWaitResult(bool);
    impl BarrierWaitResult {
        pub fn is_leader(&self) -> bool { self.0 }
    }
    pub struct Barrier {
        n: usize,
        count: atomic::AtomicUsize,
        gen: atomic::AtomicUsize,
    }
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

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub struct WaitTimeoutResult(bool);
    impl WaitTimeoutResult {
        pub fn timed_out(&self) -> bool { self.0 }
    }

    pub struct Condvar {
        seq: atomic::AtomicU32,
    }
    impl crate::default::Default for Condvar {
        fn default() -> Condvar { Condvar::new() }
    }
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
}

