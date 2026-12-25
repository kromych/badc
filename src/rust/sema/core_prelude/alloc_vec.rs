pub mod alloc {
    unsafe extern "C" {
        pub fn malloc(size: usize) -> *mut u8;
        pub fn calloc(count: usize, size: usize) -> *mut u8;
        #[link_name = "realloc"]
        pub fn __c_realloc(ptr: *mut u8, size: usize) -> *mut u8;
        pub fn free(ptr: *mut u8);
        pub fn memcpy(dst: *mut u8, src: *const u8, n: usize) -> *mut u8;
        pub fn memmove(dst: *mut u8, src: *const u8, n: usize) -> *mut u8;
        pub fn memset(dst: *mut u8, c: i32, n: usize) -> *mut u8;
        pub fn memcmp(a: *const u8, b: *const u8, n: usize) -> i32;
        #[cfg(not(target_os = "windows"))]
        pub fn posix_memalign(memptr: *mut *mut u8, alignment: usize, size: usize) -> i32;
    }

    #[non_exhaustive]
    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub struct LayoutError;
    pub type LayoutErr = LayoutError;
    impl crate::fmt::Display for LayoutError {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Write::write_str(f, "invalid parameters to Layout::from_size_align")
        }
    }
    impl crate::error::Error for LayoutError {}

    #[derive(Clone, PartialEq, Eq, Debug)]
    pub struct TryReserveError {
        kind: TryReserveErrorKind,
    }
    #[derive(Clone, PartialEq, Eq, Debug)]
    pub enum TryReserveErrorKind {
        CapacityOverflow,
        AllocError { layout: Layout, non_exhaustive: () },
    }
    impl TryReserveError {
        #[unstable(feature = "try_reserve_kind")]
        pub const fn kind(&self) -> TryReserveErrorKind {
            self.kind.clone()
        }
    }
    const impl crate::convert::From<TryReserveErrorKind> for TryReserveError {
        fn from(kind: TryReserveErrorKind) -> TryReserveError {
            TryReserveError { kind }
        }
    }
    impl crate::fmt::Display for TryReserveError {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Write::write_str(f, "memory allocation failed")?;
            crate::fmt::Write::write_str(f, match self.kind {
                TryReserveErrorKind::CapacityOverflow => {
                    " because the computed capacity exceeded the collection's maximum"
                }
                TryReserveErrorKind::AllocError { .. } => {
                    " because the memory allocator returned an error"
                }
            })
        }
    }
    impl crate::error::Error for TryReserveError {}

    /// Resizes the buffer of a collection from `old` to `new` elements. A buffer of size 0 has
    /// no allocation.
    pub fn __try_resize_buffer<T>(
        ptr: *mut T,
        old: usize,
        new: usize,
    ) -> crate::result::Result<*mut T, TryReserveError> {
        let crate::result::Result::Ok(layout) = Layout::array::<T>(new) else {
            return crate::result::Result::Err(TryReserveErrorKind::CapacityOverflow.into());
        };
        let (size, align) = (crate::mem::size_of::<T>(), crate::mem::align_of::<T>());
        let before = unsafe { Layout::from_size_align_unchecked(old * size, align) };
        if layout.size() == before.size() {
            return crate::result::Result::Ok(ptr);
        }
        let ptr = unsafe {
            if layout.size() == 0 {
                dealloc(ptr as *mut u8, before);
                align as *mut u8
            } else if before.size() == 0 {
                alloc(layout)
            } else {
                realloc(ptr as *mut u8, before, layout.size())
            }
        };
        if ptr.is_null() {
            let kind = TryReserveErrorKind::AllocError { layout, non_exhaustive: () };
            return crate::result::Result::Err(kind.into());
        }
        crate::result::Result::Ok(ptr as *mut T)
    }

    /// The capacity of a buffer of `cap` elements after it grows to hold `needed`.
    pub fn __grown_capacity<T>(cap: usize, needed: usize) -> usize {
        let least: usize = match crate::mem::size_of::<T>() {
            1 => 8,
            2..=1024 => 4,
            _ => 1,
        };
        crate::cmp::max(crate::cmp::max(cap * 2, needed), least)
    }

    #[cold]
    pub fn __reserve_failed(e: TryReserveError) -> ! {
        match e.kind {
            TryReserveErrorKind::CapacityOverflow => panic!("capacity overflow"),
            TryReserveErrorKind::AllocError { layout, .. } => handle_alloc_error(layout),
        }
    }

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub struct AllocError;
    impl crate::fmt::Display for AllocError {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Write::write_str(f, "memory allocation failed")
        }
    }
    impl crate::error::Error for AllocError {}

    #[cfg_attr(not(badc_next), derive(Debug))]
    #[derive(Copy, Clone, PartialEq, Eq)]
    pub struct Layout {
        size_: usize,
        align_: usize,
    }

    impl Layout {
        pub const fn new<T>() -> Layout {
            Layout {
                size_: crate::mem::size_of::<T>(),
                align_: crate::mem::align_of::<T>(),
            }
        }
        pub const fn for_value<T: ?Sized>(t: &T) -> Layout {
            Layout {
                size_: crate::mem::size_of_val(t),
                align_: crate::mem::align_of_val(t),
            }
        }
        pub const unsafe fn for_value_raw<T: ?Sized>(t: *const T) -> Layout {
            Layout {
                size_: unsafe { crate::mem::size_of_val_raw(t) },
                align_: unsafe { crate::mem::align_of_val_raw(t) },
            }
        }
        pub const fn align_to(&self, align: usize) -> crate::result::Result<Layout, LayoutError> {
            if align == 0 || (align & (align - 1)) != 0 {
                return crate::result::Result::Err(LayoutError);
            }
            let a = if align > self.align_ { align } else { self.align_ };
            Layout::from_size_align(self.size_, a)
        }
        pub const fn from_size_align(size: usize, align: usize) -> crate::result::Result<Layout, LayoutError> {
            if align == 0 || (align & (align - 1)) != 0 || size > isize::MAX as usize - (align - 1) {
                return crate::result::Result::Err(LayoutError);
            }
            crate::result::Result::Ok(Layout { size_: size, align_: align })
        }
        pub const unsafe fn from_size_align_unchecked(size: usize, align: usize) -> Layout {
            Layout { size_: size, align_: align }
        }
        pub const fn array<T>(n: usize) -> crate::result::Result<Layout, LayoutError> {
            match crate::mem::size_of::<T>().checked_mul(n) {
                crate::option::Option::Some(size) => {
                    Layout::from_size_align(size, crate::mem::align_of::<T>())
                }
                crate::option::Option::None => crate::result::Result::Err(LayoutError),
            }
        }
        pub const fn size(&self) -> usize { self.size_ }
        pub const fn align(&self) -> usize { self.align_ }
        pub const fn pad_to_align(&self) -> Layout {
            let rem = self.size_ % self.align_;
            let sz = if rem == 0 { self.size_ } else { self.size_ + (self.align_ - rem) };
            Layout { size_: sz, align_: self.align_ }
        }
        #[unstable(feature = "ptr_alignment_type")]
        pub const fn padding_needed_for(&self, align: usize) -> usize {
            let rem = self.size_ % align;
            if rem == 0 { 0 } else { align - rem }
        }
        pub const fn extend(&self, next: Layout) -> crate::result::Result<(Layout, usize), LayoutError> {
            let new_align = if self.align_ > next.align_ { self.align_ } else { next.align_ };
            let pad = self.padding_needed_for(next.align_);
            let offset = match self.size_.checked_add(pad) {
                crate::option::Option::Some(v) => v,
                crate::option::Option::None => return crate::result::Result::Err(LayoutError),
            };
            let new_size = match offset.checked_add(next.size_) {
                crate::option::Option::Some(v) => v,
                crate::option::Option::None => return crate::result::Result::Err(LayoutError),
            };
            match Layout::from_size_align(new_size, new_align) {
                crate::result::Result::Ok(l) => crate::result::Result::Ok((l, offset)),
                crate::result::Result::Err(e) => crate::result::Result::Err(e),
            }
        }
        pub const fn extend_packed(&self, next: Layout) -> crate::result::Result<Layout, LayoutError> {
            let new_align = if self.align_ > next.align_ { self.align_ } else { next.align_ };
            let new_size = match self.size_.checked_add(next.size_) {
                crate::option::Option::Some(v) => v,
                crate::option::Option::None => return crate::result::Result::Err(LayoutError),
            };
            Layout::from_size_align(new_size, new_align)
        }
        pub const fn repeat(&self, n: usize) -> crate::result::Result<(Layout, usize), LayoutError> {
            let padded = self.pad_to_align();
            let stride = padded.size_;
            match stride.checked_mul(n) {
                crate::option::Option::Some(sz) => match Layout::from_size_align(sz, self.align_) {
                    crate::result::Result::Ok(l) => crate::result::Result::Ok((l, stride)),
                    crate::result::Result::Err(e) => crate::result::Result::Err(e),
                },
                crate::option::Option::None => crate::result::Result::Err(LayoutError),
            }
        }
        pub const fn dangling_ptr(&self) -> crate::ptr::NonNull<u8> {
            unsafe { crate::ptr::NonNull::new_unchecked(self.align_ as *mut u8) }
        }
        pub const fn dangling(&self) -> crate::ptr::NonNull<u8> {
            unsafe { crate::ptr::NonNull::new_unchecked(self.align_ as *mut u8) }
        }
    }

    pub unsafe fn alloc(layout: Layout) -> *mut u8 {
        let sz = if layout.size() == 0 { 1 } else { layout.size() };
        #[cfg(not(target_os = "windows"))]
        if layout.align() > 16 {
            let mut p: *mut u8 = 0 as *mut u8;
            let rc = unsafe { posix_memalign(&mut p as *mut *mut u8, layout.align(), sz) };
            return if rc == 0 { p } else { 0 as *mut u8 };
        }
        #[cfg(target_os = "windows")]
        if layout.align() > 16 {
            let align = layout.align();
            let hdr = crate::mem::size_of::<usize>();
            let raw = unsafe { malloc(sz + align + hdr) };
            if raw.is_null() {
                return 0 as *mut u8;
            }
            let aligned = ((raw as usize) + hdr + align - 1) & !(align - 1);
            unsafe { *((aligned - hdr) as *mut *mut u8) = raw };
            return aligned as *mut u8;
        }
        unsafe { malloc(sz) }
    }
    pub unsafe fn alloc_zeroed(layout: Layout) -> *mut u8 {
        let sz = if layout.size() == 0 { 1 } else { layout.size() };
        if layout.align() > 16 {
            let p = unsafe { alloc(layout) };
            if !p.is_null() {
                unsafe { memset(p, 0, sz) };
            }
            return p;
        }
        unsafe { calloc(1, sz) }
    }
    pub unsafe fn __dealloc_aligned(ptr: *mut u8, align: usize) {
        if ptr.is_null() {
            return;
        }
        #[cfg(target_os = "windows")]
        if align > 16 {
            let hdr = crate::mem::size_of::<usize>();
            let raw = unsafe { *((ptr as usize - hdr) as *const *mut u8) };
            unsafe { free(raw) };
            return;
        }
        let _ = align;
        unsafe { free(ptr) }
    }
    pub unsafe fn dealloc(ptr: *mut u8, layout: Layout) {
        unsafe { __dealloc_aligned(ptr, layout.align()) }
    }
    pub unsafe fn realloc(ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        if layout.align() > 16 {
            let new_layout = Layout {
                size_: new_size,
                align_: layout.align(),
            };
            let new_ptr = unsafe { alloc(new_layout) };
            if !new_ptr.is_null() {
                let copy_n = if layout.size() < new_size {
                    layout.size()
                } else {
                    new_size
                };
                if copy_n > 0 && !ptr.is_null() {
                    unsafe { memcpy(new_ptr, ptr as *const u8, copy_n) };
                }
                if !ptr.is_null() {
                    unsafe { __dealloc_aligned(ptr, layout.align()) };
                }
            }
            return new_ptr;
        }
        unsafe { __c_realloc(ptr, new_size) }
    }
    /// Memory for `layout`. The address for size 0 is only aligned.
    pub fn __allocate(layout: Layout) -> *mut u8 {
        match __try_allocate(layout) {
            crate::result::Result::Ok(ptr) => ptr,
            crate::result::Result::Err(_) => handle_alloc_error(layout),
        }
    }

    /// Memory for `layout`; for a layout of size 0, a dangling pointer.
    pub fn __try_allocate(layout: Layout) -> crate::result::Result<*mut u8, AllocError> {
        if layout.size() == 0 {
            return crate::result::Result::Ok(layout.align() as *mut u8);
        }
        let ptr = unsafe { alloc(layout) };
        if ptr.is_null() {
            crate::result::Result::Err(AllocError)
        } else {
            crate::result::Result::Ok(ptr)
        }
    }

    pub const fn handle_alloc_error(layout: Layout) -> ! {
        panic!("memory allocation of {} bytes failed", layout.size())
    }

    pub unsafe trait GlobalAlloc {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8;
        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout);
        unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
            unsafe { alloc_zeroed(layout) }
        }
        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
            unsafe { realloc(ptr, layout, new_size) }
        }
    }

    #[derive(Copy, Clone, Default, Debug)]
    pub struct System;

    unsafe impl GlobalAlloc for System {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            unsafe { alloc(layout) }
        }
        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            unsafe { dealloc(ptr, layout) }
        }
    }


    pub unsafe trait Allocator {
        fn allocate(
            &self,
            layout: Layout,
        ) -> crate::result::Result<crate::ptr::NonNull<[u8]>, AllocError>;
        fn allocate_zeroed(
            &self,
            layout: Layout,
        ) -> crate::result::Result<crate::ptr::NonNull<[u8]>, AllocError> {
            let ptr = self.allocate(layout)?;
            unsafe {
                if layout.size() > 0 {
                    memset(ptr.as_ptr() as *mut u8, 0, layout.size());
                }
            }
            crate::result::Result::Ok(ptr)
        }
        unsafe fn deallocate(&self, ptr: crate::ptr::NonNull<u8>, layout: Layout);
        unsafe fn grow(
            &self,
            ptr: crate::ptr::NonNull<u8>,
            old_layout: Layout,
            new_layout: Layout,
        ) -> crate::result::Result<crate::ptr::NonNull<[u8]>, AllocError> {
            let new_ptr = self.allocate(new_layout)?;
            unsafe {
                if old_layout.size() > 0 {
                    memcpy(
                        new_ptr.as_ptr() as *mut u8,
                        ptr.as_ptr() as *const u8,
                        old_layout.size(),
                    );
                    self.deallocate(ptr, old_layout);
                }
            }
            crate::result::Result::Ok(new_ptr)
        }
        unsafe fn grow_zeroed(
            &self,
            ptr: crate::ptr::NonNull<u8>,
            old_layout: Layout,
            new_layout: Layout,
        ) -> crate::result::Result<crate::ptr::NonNull<[u8]>, AllocError> {
            let new_ptr = self.allocate_zeroed(new_layout)?;
            unsafe {
                if old_layout.size() > 0 {
                    memcpy(
                        new_ptr.as_ptr() as *mut u8,
                        ptr.as_ptr() as *const u8,
                        old_layout.size(),
                    );
                    self.deallocate(ptr, old_layout);
                }
            }
            crate::result::Result::Ok(new_ptr)
        }
        unsafe fn shrink(
            &self,
            ptr: crate::ptr::NonNull<u8>,
            old_layout: Layout,
            new_layout: Layout,
        ) -> crate::result::Result<crate::ptr::NonNull<[u8]>, AllocError> {
            let new_ptr = self.allocate(new_layout)?;
            unsafe {
                if new_layout.size() > 0 {
                    memcpy(
                        new_ptr.as_ptr() as *mut u8,
                        ptr.as_ptr() as *const u8,
                        new_layout.size(),
                    );
                }
                if old_layout.size() > 0 {
                    self.deallocate(ptr, old_layout);
                }
            }
            crate::result::Result::Ok(new_ptr)
        }
        #[inline]
        fn by_ref(&self) -> &Self where Self: Sized {
            self
        }
    }

    /// An allocator whose clones can free what it allocated.
    pub unsafe trait AllocatorClone: Allocator + Clone {}
    unsafe impl<A: Allocator + ?Sized> AllocatorClone for &A {}
    unsafe impl AllocatorClone for Global {}

    const unsafe impl<A: Allocator + ?Sized> Allocator for &A {
        fn allocate(
            &self,
            layout: Layout,
        ) -> crate::result::Result<crate::ptr::NonNull<[u8]>, AllocError> {
            (**self).allocate(layout)
        }
        fn allocate_zeroed(
            &self,
            layout: Layout,
        ) -> crate::result::Result<crate::ptr::NonNull<[u8]>, AllocError> {
            (**self).allocate_zeroed(layout)
        }
        unsafe fn deallocate(&self, ptr: crate::ptr::NonNull<u8>, layout: Layout) {
            unsafe { (**self).deallocate(ptr, layout) }
        }
        unsafe fn grow(
            &self,
            ptr: crate::ptr::NonNull<u8>,
            old_layout: Layout,
            new_layout: Layout,
        ) -> crate::result::Result<crate::ptr::NonNull<[u8]>, AllocError> {
            unsafe { (**self).grow(ptr, old_layout, new_layout) }
        }
        unsafe fn grow_zeroed(
            &self,
            ptr: crate::ptr::NonNull<u8>,
            old_layout: Layout,
            new_layout: Layout,
        ) -> crate::result::Result<crate::ptr::NonNull<[u8]>, AllocError> {
            unsafe { (**self).grow_zeroed(ptr, old_layout, new_layout) }
        }
        unsafe fn shrink(
            &self,
            ptr: crate::ptr::NonNull<u8>,
            old_layout: Layout,
            new_layout: Layout,
        ) -> crate::result::Result<crate::ptr::NonNull<[u8]>, AllocError> {
            unsafe { (**self).shrink(ptr, old_layout, new_layout) }
        }
    }

    #[derive(Copy, Clone, Default, Debug)]
    pub struct Global;

    const unsafe impl Allocator for Global {
        #[inline]
        fn allocate(
            &self,
            layout: Layout,
        ) -> crate::result::Result<crate::ptr::NonNull<[u8]>, AllocError> {
            if layout.size() == 0 {
                let d = layout.dangling().as_ptr();
                return crate::result::Result::Ok(unsafe {
                    crate::ptr::NonNull::new_unchecked(crate::ptr::slice_from_raw_parts_mut(d, 0))
                });
            }
            let p = unsafe { alloc(layout) };
            if p.is_null() {
                crate::result::Result::Err(AllocError)
            } else {
                crate::result::Result::Ok(unsafe {
                    crate::ptr::NonNull::new_unchecked(crate::ptr::slice_from_raw_parts_mut(
                        p,
                        layout.size(),
                    ))
                })
            }
        }
        #[inline]
        fn allocate_zeroed(
            &self,
            layout: Layout,
        ) -> crate::result::Result<crate::ptr::NonNull<[u8]>, AllocError> {
            if layout.size() == 0 {
                let d = layout.dangling().as_ptr();
                return crate::result::Result::Ok(unsafe {
                    crate::ptr::NonNull::new_unchecked(crate::ptr::slice_from_raw_parts_mut(d, 0))
                });
            }
            let p = unsafe { alloc_zeroed(layout) };
            if p.is_null() {
                crate::result::Result::Err(AllocError)
            } else {
                crate::result::Result::Ok(unsafe {
                    crate::ptr::NonNull::new_unchecked(crate::ptr::slice_from_raw_parts_mut(
                        p,
                        layout.size(),
                    ))
                })
            }
        }
        #[inline]
        unsafe fn deallocate(&self, ptr: crate::ptr::NonNull<u8>, layout: Layout) {
            if layout.size() != 0 {
                unsafe { dealloc(ptr.as_ptr(), layout) };
            }
        }
    }
}

pub mod boxed {
    #[cfg(badc_next)]
    pub use crate::__impls::BoxedArrayIntoIter;

    #[repr(transparent)]
    #[rustc_layout_scalar_valid_range_start(1)]
    pub struct Box<T: ?Sized> {
        pub __ptr: *mut T,
    }

    impl<T: ?Sized + crate::marker::Unsize<U>, U: ?Sized> crate::ops::CoerceUnsized<Box<U>>
        for Box<T>
    {
    }

    impl<T> Box<T> {
        pub fn new(x: T) -> Box<T> {
            let p = crate::alloc::__allocate(crate::alloc::Layout::new::<T>()) as *mut T;
            unsafe { crate::ptr::write(p, x) };
            Box { __ptr: p }
        }

        pub fn pin(x: T) -> crate::pin::Pin<Box<T>> {
            unsafe { crate::pin::Pin::new_unchecked(Box::new(x)) }
        }

        pub const fn new_uninit() -> Box<crate::mem::MaybeUninit<T>> {
            let layout = crate::alloc::Layout::new::<T>();
            Box { __ptr: crate::alloc::__allocate(layout) as *mut crate::mem::MaybeUninit<T> }
        }

        pub fn new_zeroed() -> Box<crate::mem::MaybeUninit<T>> {
            let mut b = Box::<T>::new_uninit();
            unsafe { crate::ptr::write_bytes(b.__ptr, 0, 1) };
            b
        }

        #[unstable(feature = "allocator_ext")]
        pub fn try_new(x: T) -> crate::result::Result<Box<T>, crate::alloc::AllocError> {
            let mut b = Box::<T>::try_new_uninit()?;
            crate::result::Result::Ok(Box::write(b, x))
        }

        #[unstable(feature = "allocator_ext")]
        pub fn try_new_uninit() -> crate::result::Result<Box<crate::mem::MaybeUninit<T>>, crate::alloc::AllocError> {
            let ptr = crate::alloc::__try_allocate(crate::alloc::Layout::new::<T>())?;
            crate::result::Result::Ok(Box { __ptr: ptr as *mut crate::mem::MaybeUninit<T> })
        }

        #[unstable(feature = "allocator_ext")]
        pub fn try_new_zeroed() -> crate::result::Result<Box<crate::mem::MaybeUninit<T>>, crate::alloc::AllocError> {
            let mut b = Box::<T>::try_new_uninit()?;
            unsafe { crate::ptr::write_bytes(b.__ptr, 0, 1) };
            crate::result::Result::Ok(b)
        }

        #[unstable(feature = "box_into_inner")]
        pub fn into_inner(boxed: Box<T>) -> T {
            *boxed
        }
    }

    impl<T> Box<[T]> {
        pub fn new_uninit_slice(len: usize) -> Box<[crate::mem::MaybeUninit<T>]> {
            match crate::alloc::Layout::array::<T>(len) {
                crate::result::Result::Ok(layout) => {
                    let data = crate::alloc::__allocate(layout) as *mut crate::mem::MaybeUninit<T>;
                    Box { __ptr: crate::ptr::slice_from_raw_parts_mut(data, len) }
                }
                crate::result::Result::Err(_) => crate::alloc::__reserve_failed(
                    crate::alloc::TryReserveErrorKind::CapacityOverflow.into(),
                ),
            }
        }

        pub fn new_zeroed_slice(len: usize) -> Box<[crate::mem::MaybeUninit<T>]> {
            let mut b = Box::<[T]>::new_uninit_slice(len);
            unsafe { crate::ptr::write_bytes(b.as_mut_ptr(), 0, len) };
            b
        }

        #[unstable(feature = "allocator_ext")]
        pub fn try_new_uninit_slice(
            len: usize,
        ) -> crate::result::Result<Box<[crate::mem::MaybeUninit<T>]>, crate::alloc::AllocError> {
            let crate::result::Result::Ok(layout) = crate::alloc::Layout::array::<T>(len) else {
                return crate::result::Result::Err(crate::alloc::AllocError);
            };
            let data = crate::alloc::__try_allocate(layout)? as *mut crate::mem::MaybeUninit<T>;
            crate::result::Result::Ok(Box { __ptr: crate::ptr::slice_from_raw_parts_mut(data, len) })
        }

        #[unstable(feature = "allocator_ext")]
        pub fn try_new_zeroed_slice(
            len: usize,
        ) -> crate::result::Result<Box<[crate::mem::MaybeUninit<T>]>, crate::alloc::AllocError> {
            let mut b = Box::<[T]>::try_new_uninit_slice(len)?;
            unsafe { crate::ptr::write_bytes(b.as_mut_ptr(), 0, len) };
            crate::result::Result::Ok(b)
        }
    }

    impl<T> Box<crate::mem::MaybeUninit<T>> {
        pub fn write(mut boxed: Box<crate::mem::MaybeUninit<T>>, value: T) -> Box<T> {
            unsafe {
                let raw = Box::into_raw(boxed) as *mut T;
                crate::ptr::write(raw, value);
                Box::from_raw(raw)
            }
        }

        pub unsafe fn assume_init(self) -> Box<T> {
            let raw = Box::into_raw(self) as *mut T;
            unsafe { Box::from_raw(raw) }
        }
    }

    impl<T> Box<[crate::mem::MaybeUninit<T>]> {
        pub unsafe fn assume_init(self) -> Box<[T]> {
            let raw = Box::into_raw(self) as *mut [T];
            unsafe { Box::from_raw(raw) }
        }
    }

    /// Frees the allocation of a box whose value is moved out.
    pub unsafe fn __free<T: ?Sized>(ptr: *mut T) {
        unsafe {
            let layout = crate::alloc::Layout::for_value_raw(ptr);
            if layout.size() > 0 {
                crate::alloc::dealloc(ptr as *mut u8, layout);
            }
        }
    }

    impl<T: ?Sized + crate::clone::CloneToUninit> Box<T> {
        #[unstable(feature = "clone_from_ref")]
        pub fn clone_from_ref(value: &T) -> Box<T> {
            unsafe {
                let data = crate::alloc::__allocate(crate::alloc::Layout::for_value(value));
                value.clone_to_uninit(data);
                Box { __ptr: crate::ptr::__with_metadata_of(data, value as *const T) }
            }
        }
    }

    impl<T: ?Sized> Box<T> {
        pub fn into_raw(b: Box<T>) -> *mut T {
            let p = b.__ptr;
            crate::mem::forget(b);
            p
        }

        pub fn into_non_null(b: Box<T>) -> crate::ptr::NonNull<T> {
            unsafe { crate::ptr::NonNull::new_unchecked(Box::into_raw(b)) }
        }

        pub unsafe fn from_non_null(ptr: crate::ptr::NonNull<T>) -> Box<T> {
            unsafe { Box::from_raw(ptr.as_ptr()) }
        }

        pub unsafe fn from_raw(raw: *mut T) -> Box<T> {
            Box { __ptr: raw }
        }

        pub fn leak(b: Box<T>) -> &mut T {
            unsafe { &mut *Box::into_raw(b) }
        }

        pub fn into_pin(boxed: Box<T>) -> crate::pin::Pin<Box<T>> {
            unsafe { crate::pin::Pin::new_unchecked(boxed) }
        }
    }

    #[cfg(badc_next)]
    impl<T> Box<T> {
        #[unstable(feature = "box_into_boxed_slice")]
        pub fn into_boxed_slice(boxed: Self) -> Box<[T]> {
            unsafe { Box::from_raw(Box::into_raw(boxed) as *mut [T; 1]) }
        }
        pub fn take(boxed: Self) -> (T, Box<crate::mem::MaybeUninit<T>>) {
            let raw = Box::into_non_null(boxed);
            unsafe { (raw.read(), Box::from_non_null(raw.cast_uninit())) }
        }
        /// The result takes the allocation of the argument if its value fits.
        pub fn map<U>(this: Self, f: impl FnOnce(T) -> U) -> Box<U> {
            let layout = crate::alloc::Layout::new::<T>();
            if layout != crate::alloc::Layout::new::<U>() {
                return Box::new(f(*this));
            }
            let (value, allocation) = Box::take(this);
            let raw = Box::into_non_null(allocation);
            Box::write(unsafe { Box::from_non_null(raw.cast()) }, f(value))
        }
    }

    #[cfg(badc_next)]
    impl<T: ?Sized> Box<T> {
        #[inline]
        pub fn as_ptr(b: &Self) -> *const T {
            b.__ptr
        }
        #[inline]
        pub fn as_mut_ptr(b: &mut Self) -> *mut T {
            b.__ptr
        }
        #[inline]
        #[unstable(feature = "box_as_non_null")]
        pub fn as_non_null(b: &mut Self) -> crate::ptr::NonNull<T> {
            unsafe { crate::ptr::NonNull::new_unchecked(b.__ptr) }
        }
    }

    impl Box<str> {
        #[inline]
        pub fn into_boxed_bytes(self) -> Box<[u8]> {
            let raw = Box::into_raw(self) as *mut [u8];
            unsafe { Box::from_raw(raw) }
        }
        #[inline]
        pub fn into_string(self) -> crate::string::String {
            <crate::string::String as crate::convert::From<Box<str>>>::from(self)
        }
    }

    impl<T: ?Sized> crate::convert::From<Box<T>> for crate::pin::Pin<Box<T>> {
        fn from(boxed: Box<T>) -> crate::pin::Pin<Box<T>> {
            Box::into_pin(boxed)
        }
    }

    impl<T: crate::clone::Clone> crate::convert::From<&[T]> for Box<[T]> {
        fn from(s: &[T]) -> Box<[T]> { Box::clone_from_ref(s) }
    }

    impl<T: crate::clone::Clone> crate::convert::From<&mut [T]> for Box<[T]> {
        fn from(s: &mut [T]) -> Box<[T]> { Box::clone_from_ref(s) }
    }

    impl<T, const N: usize> crate::convert::From<[T; N]> for Box<[T]> {
        fn from(array: [T; N]) -> Box<[T]> {
            let b: Box<[T; N]> = Box::new(array);
            b
        }
    }



    impl<T> Box<[T]> {
        pub fn into_vec(self) -> crate::vec::Vec<T> {
            let raw: *mut [T] = Box::into_raw(self);
            let len = unsafe { (*raw).len() };
            let ptr = raw as *mut T;
            crate::vec::Vec { __ptr: ptr, __len: len, __cap: len }
        }
    }

    impl<T> crate::iter::IntoIterator for Box<[T]> {
        type Item = T;
        type IntoIter = crate::vec::IntoIter<T>;
        fn into_iter(self) -> crate::vec::IntoIter<T> {
            self.into_vec().into_iter()
        }
    }

    impl<'a, T> crate::iter::IntoIterator for &'a Box<[T]> {
        type Item = &'a T;
        type IntoIter = crate::slice::Iter<'a, T>;
        fn into_iter(self) -> crate::slice::Iter<'a, T> {
            crate::slice::iter(&**self)
        }
    }

    impl<'a, T> crate::iter::IntoIterator for &'a mut Box<[T]> {
        type Item = &'a mut T;
        type IntoIter = crate::slice::IterMut<'a, T>;
        fn into_iter(self) -> crate::slice::IterMut<'a, T> {
            crate::slice::iter_mut(&mut **self)
        }
    }

    impl<T> crate::convert::From<Box<[T]>> for crate::vec::Vec<T> {
        fn from(b: Box<[T]>) -> crate::vec::Vec<T> {
            b.into_vec()
        }
    }

    impl<T> crate::convert::From<crate::vec::Vec<T>> for Box<[T]> {
        fn from(v: crate::vec::Vec<T>) -> Box<[T]> {
            v.into_boxed_slice()
        }
    }

    impl<T: crate::clone::Clone> crate::convert::From<crate::borrow::Cow<[T]>> for Box<[T]> {
        fn from(c: crate::borrow::Cow<[T]>) -> Box<[T]> {
            match c {
                crate::borrow::Cow::Borrowed(s) => <Box<[T]> as crate::convert::From<&[T]>>::from(s),
                crate::borrow::Cow::Owned(v) => v.into_boxed_slice(),
            }
        }
    }

    impl crate::convert::From<crate::borrow::Cow<str>> for Box<str> {
        fn from(c: crate::borrow::Cow<str>) -> Box<str> {
            match c {
                crate::borrow::Cow::Borrowed(s) => <Box<str> as crate::convert::From<&str>>::from(s),
                crate::borrow::Cow::Owned(s) => s.into_boxed_str(),
            }
        }
    }

    impl<T, const N: usize> crate::convert::TryFrom<Box<[T]>> for Box<[T; N]> {
        type Error = Box<[T]>;
        fn try_from(boxed_slice: Box<[T]>) -> crate::result::Result<Box<[T; N]>, Box<[T]>> {
            if boxed_slice.len() == N {
                let raw = Box::into_raw(boxed_slice) as *mut [T; N];
                crate::result::Result::Ok(unsafe { Box::from_raw(raw) })
            } else {
                crate::result::Result::Err(boxed_slice)
            }
        }
    }

    impl crate::convert::From<&str> for Box<str> {
        fn from(s: &str) -> Box<str> { Box::clone_from_ref(s) }
    }

    impl crate::convert::From<&mut str> for Box<str> {
        fn from(s: &mut str) -> Box<str> { Box::clone_from_ref(s) }
    }

    impl crate::convert::From<Box<str>> for Box<[u8]> {
        fn from(s: Box<str>) -> Box<[u8]> { s.into_boxed_bytes() }
    }

    impl crate::convert::From<crate::string::String> for Box<str> {
        fn from(s: crate::string::String) -> Box<str> {
            s.into_boxed_str()
        }
    }



    impl<T> crate::convert::From<T> for Box<T> {
        fn from(x: T) -> Box<T> {
            Box::new(x)
        }
    }

    impl<T: ?Sized> crate::ops::Drop for Box<T> {
        fn drop(&mut self) {
            unsafe {
                let layout = crate::alloc::Layout::for_value_raw(self.__ptr);
                crate::ptr::drop_in_place(self.__ptr);
                if layout.size() > 0 {
                    crate::alloc::dealloc(self.__ptr as *mut u8, layout);
                }
            }
        }
    }

    impl<T: crate::clone::Clone> crate::clone::Clone for Box<T> {
        fn clone(&self) -> Box<T> { Box::new(T::clone(&**self)) }
    }

    impl<T: crate::clone::Clone> crate::clone::Clone for Box<[T]> {
        fn clone(&self) -> Box<[T]> { Box::clone_from_ref(&**self) }
    }

    impl crate::clone::Clone for Box<str> {
        fn clone(&self) -> Box<str> { Box::clone_from_ref(&**self) }
    }

    impl crate::default::Default for Box<str> {
        fn default() -> Box<str> {
            <Box<str> as crate::convert::From<&str>>::from("")
        }
    }

    impl<T> crate::default::Default for Box<[T]> {
        fn default() -> Box<[T]> {
            crate::vec::Vec::<T>::new().into_boxed_slice()
        }
    }

    impl<T: crate::default::Default> crate::default::Default for Box<T> {
        fn default() -> Box<T> {
            Box::new(<T as crate::default::Default>::default())
        }
    }



    impl<T: ?Sized> crate::fmt::Pointer for Box<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Pointer::fmt(&(self.__ptr as *const ()), f)
        }
    }

    impl<T: crate::error::Error> crate::error::Error for Box<T> {
        fn source(&self) -> crate::option::Option<&dyn crate::error::Error> {
            unsafe { crate::error::Error::source(&*self.__ptr) }
        }
    }

    impl<I: crate::iter::Iterator + ?Sized> crate::iter::Iterator for Box<I> {
        type Item = I::Item;
        #[inline]
        fn next(&mut self) -> crate::option::Option<I::Item> {
            unsafe { (&mut *self.__ptr).next() }
        }
        #[inline]
        fn size_hint(&self) -> (usize, crate::option::Option<usize>) {
            unsafe { (&*self.__ptr).size_hint() }
        }
    }

    impl<I: crate::iter::DoubleEndedIterator + ?Sized> crate::iter::DoubleEndedIterator for Box<I> {
        #[inline]
        fn next_back(&mut self) -> crate::option::Option<I::Item> {
            unsafe { (&mut *self.__ptr).next_back() }
        }
    }

    impl<I: crate::iter::ExactSizeIterator + ?Sized> crate::iter::ExactSizeIterator for Box<I> {
        #[inline]
        fn len(&self) -> usize {
            unsafe { (&*self.__ptr).len() }
        }
    }

    unsafe impl<T: ?Sized> crate::ops::DerefPure for Box<T> {}
    impl<T: ?Sized> crate::ops::Deref for Box<T> {
        type Target = T;
        #[inline]
        fn deref(&self) -> &T {
            unsafe { &*self.__ptr }
        }
    }

    impl<T: ?Sized> crate::ops::DerefMut for Box<T> {
        #[inline]
        fn deref_mut(&mut self) -> &mut T {
            unsafe { &mut *self.__ptr }
        }
    }

    impl<T: ?Sized> crate::convert::AsRef<T> for Box<T> {
        #[inline]
        fn as_ref(&self) -> &T {
            unsafe { &*self.__ptr }
        }
    }

    impl<T: ?Sized> crate::convert::AsMut<T> for Box<T> {
        #[inline]
        fn as_mut(&mut self) -> &mut T {
            unsafe { &mut *self.__ptr }
        }
    }

    #[derive(Clone, Debug)]
    pub struct __StringError(pub crate::string::String);
    impl crate::fmt::Display for __StringError {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Write::write_str(f, self.0.as_str())
        }
    }
    impl crate::error::Error for __StringError {}

    /// The conversions to the objects of `Error`, whose types differ in their auto traits.
    #[cfg(badc_next)]
    macro_rules! __error_objects {
        ($($object:ty, ($($auto:tt)*);)*) => { $(
            impl<'a, E: crate::error::Error $($auto)* + 'a> From<E> for Box<$object> {
                fn from(err: E) -> Box<$object> {
                    Box::new(err)
                }
            }
            impl<'a> From<crate::string::String> for Box<$object> {
                fn from(err: crate::string::String) -> Box<$object> {
                    Box::new(__StringError(err))
                }
            }
            impl<'a> From<&str> for Box<$object> {
                fn from(err: &str) -> Box<$object> {
                    From::from(crate::string::String::from(err))
                }
            }
            impl<'a, 'b> From<crate::borrow::Cow<'b, str>> for Box<$object> {
                fn from(err: crate::borrow::Cow<'b, str>) -> Box<$object> {
                    From::from(err.into_owned())
                }
            }
        )* };
    }

    #[cfg(badc_next)]
    __error_objects! {
        dyn crate::error::Error + 'a, ();
        dyn crate::error::Error + Send + Sync + 'a, (+ Send + Sync);
    }

    #[cfg(not(badc_next))]
    impl<E: crate::error::Error> crate::convert::From<E> for Box<dyn crate::error::Error> {
        fn from(err: E) -> Box<dyn crate::error::Error> {
            let b: Box<E> = Box::new(err);
            b
        }
    }

    #[cfg(not(badc_next))]
    impl crate::convert::From<crate::string::String> for Box<dyn crate::error::Error> {
        fn from(s: crate::string::String) -> Box<dyn crate::error::Error> {
            let b: Box<__StringError> = Box::new(__StringError(s));
            b
        }
    }

    #[cfg(not(badc_next))]
    impl crate::convert::From<&str> for Box<dyn crate::error::Error> {
        fn from(s: &str) -> Box<dyn crate::error::Error> {
            let b: Box<__StringError> = Box::new(__StringError(crate::string::String::from(s)));
            b
        }
    }

    #[cfg(not(badc_next))]
    impl Box<dyn crate::error::Error> {
        pub fn downcast<T: crate::error::Error>(
            self,
        ) -> crate::result::Result<Box<T>, Box<dyn crate::error::Error>> {
            let tid = unsafe { (&*self.__ptr).__type_id() };
            if tid == crate::any::TypeId::of::<T>() {
                let raw: *mut T = self.__ptr as *mut T;
                crate::mem::forget(self);
                crate::result::Result::Ok(Box { __ptr: raw })
            } else {
                crate::result::Result::Err(self)
            }
        }
    }

    #[cfg(not(badc_next))]
    impl Box<dyn crate::any::Any> {
        pub fn downcast<T>(
            self,
        ) -> crate::result::Result<Box<T>, Box<dyn crate::any::Any>> {
            let tid = unsafe { (&*self.__ptr).type_id() };
            if tid == crate::any::TypeId::of::<T>() {
                let raw: *mut T = self.__ptr as *mut T;
                crate::mem::forget(self);
                crate::result::Result::Ok(Box { __ptr: raw })
            } else {
                crate::result::Result::Err(self)
            }
        }
    }
}

pub mod vec {
    use crate::option::Option;

    /// `vec![elem; n]`
    #[cfg(badc_next)]
    pub fn from_elem<T: Clone>(elem: T, n: usize) -> Vec<T> {
        let size = crate::mem::size_of::<T>();
        if size != 0 && n != 0 && crate::mem::__is_bitwise_clone::<T>() {
            let bytes = &raw const elem as *const u8;
            if (0..size).all(|i| unsafe { *bytes.add(i) } == 0) {
                let Ok(layout) = crate::alloc::Layout::array::<T>(n) else {
                    panic!("capacity overflow");
                };
                let ptr = unsafe { crate::alloc::alloc_zeroed(layout) };
                if ptr.is_null() {
                    crate::alloc::handle_alloc_error(layout);
                }
                return unsafe { Vec::from_raw_parts(ptr as *mut T, n, n) };
            }
        }
        let mut v = Vec::with_capacity(n);
        v.resize(n, elem);
        v
    }

    /// `vec![a, b, c]`
    #[cfg(badc_next)]
    #[inline]
    pub fn __from_array<T, const N: usize>(elems: [T; N]) -> Vec<T> {
        elems.into()
    }

    #[repr(C)]
    pub struct Vec<T> {
        pub __ptr: *mut T,
        pub __len: usize,
        pub __cap: usize,
    }

    impl<T> Vec<T> {
        #[inline]
        pub const fn new() -> Vec<T> {
            Vec {
                __ptr: crate::mem::align_of::<T>() as *mut T,
                __len: 0,
                __cap: 0,
            }
        }

        pub const unsafe fn from_raw_parts(ptr: *mut T, length: usize, capacity: usize) -> Vec<T> {
            Vec {
                __ptr: ptr,
                __len: length,
                __cap: capacity,
            }
        }

        pub const fn into_raw_parts(self) -> (*mut T, usize, usize) {
            let ptr = self.__ptr;
            let len = self.__len;
            let cap = self.__cap;
            crate::mem::forget(self);
            (ptr, len, cap)
        }

        pub const fn with_capacity(capacity: usize) -> Vec<T> {
            let mut v = Vec::new();
            v.reserve_exact(capacity);
            v
        }

        #[inline]
        pub const fn len(&self) -> usize {
            self.__len
        }

        #[inline]
        pub const fn is_empty(&self) -> bool {
            self.__len == 0
        }

        #[inline]
        pub const fn capacity(&self) -> usize {
            if crate::mem::size_of::<T>() == 0 {
                usize::MAX
            } else {
                self.__cap
            }
        }

        #[inline]
        pub const fn as_ptr(&self) -> *const T {
            self.__ptr as *const T
        }

        #[inline]
        pub const fn as_mut_ptr(&mut self) -> *mut T {
            self.__ptr
        }

        #[inline]
        pub const fn as_slice(&self) -> &[T] {
            unsafe { crate::slice::from_raw_parts(self.__ptr as *const T, self.__len) }
        }

        #[inline]
        pub const fn as_mut_slice(&mut self) -> &mut [T] {
            unsafe { crate::slice::from_raw_parts_mut(self.__ptr, self.__len) }
        }

        pub const fn spare_capacity_mut(&mut self) -> &mut [crate::mem::MaybeUninit<T>] {
            let elem_sz = crate::mem::size_of::<T>();
            let cap = if elem_sz == 0 { usize::MAX } else { self.__cap };
            let p =
                ((self.__ptr as usize) + self.__len * elem_sz) as *mut crate::mem::MaybeUninit<T>;
            unsafe { crate::slice::from_raw_parts_mut(p, cap - self.__len) }
        }

        fn __resize_buffer(
            &mut self,
            cap: usize,
        ) -> crate::result::Result<(), crate::alloc::TryReserveError> {
            self.__ptr = crate::alloc::__try_resize_buffer(self.__ptr, self.__cap, cap)?;
            self.__cap = cap;
            crate::result::Result::Ok(())
        }

        fn __try_grow(
            &mut self,
            additional: usize,
            exact: bool,
        ) -> crate::result::Result<(), crate::alloc::TryReserveError> {
            if additional <= self.capacity() - self.__len {
                return crate::result::Result::Ok(());
            }
            match self.__len.checked_add(additional) {
                Option::Some(needed) if crate::mem::size_of::<T>() != 0 => {
                    let cap = if exact {
                        needed
                    } else {
                        crate::alloc::__grown_capacity::<T>(self.__cap, needed)
                    };
                    self.__resize_buffer(cap)
                }
                _ => {
                    let kind = crate::alloc::TryReserveErrorKind::CapacityOverflow;
                    crate::result::Result::Err(kind.into())
                }
            }
        }

        pub fn reserve(&mut self, additional: usize) {
            if let crate::result::Result::Err(e) = self.try_reserve(additional) {
                crate::alloc::__reserve_failed(e);
            }
        }

        pub fn reserve_exact(&mut self, additional: usize) {
            if let crate::result::Result::Err(e) = self.try_reserve_exact(additional) {
                crate::alloc::__reserve_failed(e);
            }
        }

        pub fn try_reserve(
            &mut self,
            additional: usize,
        ) -> crate::result::Result<(), crate::alloc::TryReserveError> {
            self.__try_grow(additional, false)
        }

        pub fn try_reserve_exact(
            &mut self,
            additional: usize,
        ) -> crate::result::Result<(), crate::alloc::TryReserveError> {
            self.__try_grow(additional, true)
        }

        pub fn shrink_to(&mut self, min_capacity: usize) {
            let cap = crate::cmp::max(self.__len, min_capacity);
            if cap < self.__cap
                && let crate::result::Result::Err(e) = self.__resize_buffer(cap)
            {
                crate::alloc::__reserve_failed(e);
            }
        }

        pub fn shrink_to_fit(&mut self) {
            self.shrink_to(0);
        }

        #[cold]
        #[inline(never)]
        fn grow_for_push(&mut self) {
            self.reserve(1);
        }

        #[inline]
        pub fn push(&mut self, value: T) {
            let elem_sz = crate::mem::size_of::<T>();
            if elem_sz > 0 && self.__len == self.__cap {
                self.grow_for_push();
            }
            unsafe {
                let dst = ((self.__ptr as usize) + self.__len * elem_sz) as *mut T;
                crate::ptr::write(dst, value);
            }
            self.__len += 1;
        }

        #[inline]
        pub fn push_mut(&mut self, value: T) -> &mut T {
            self.push(value);
            let idx = self.__len - 1;
            let elem_sz = crate::mem::size_of::<T>();
            unsafe { &mut *(((self.__ptr as usize) + idx * elem_sz) as *mut T) }
        }

        #[inline]
        pub fn pop(&mut self) -> Option<T> {
            if self.__len == 0 {
                return Option::None;
            }
            self.__len -= 1;
            let elem_sz = crate::mem::size_of::<T>();
            unsafe {
                let src = ((self.__ptr as usize) + self.__len * elem_sz) as *const T;
                Option::Some(crate::ptr::read(src))
            }
        }

        #[inline]
        pub fn pop_if<F: FnOnce(&mut T) -> bool>(&mut self, predicate: F) -> Option<T> {
            if self.__len == 0 {
                return Option::None;
            }
            let elem_sz = crate::mem::size_of::<T>();
            let last = unsafe { &mut *(((self.__ptr as usize) + (self.__len - 1) * elem_sz) as *mut T) };
            if predicate(last) {
                self.pop()
            } else {
                Option::None
            }
        }

        pub fn clear(&mut self) {
            let n = self.__len;
            self.__len = 0;
            if crate::mem::needs_drop::<T>() {
                let elem_sz = crate::mem::size_of::<T>();
                let mut i: usize = 0;
                while i < n {
                    unsafe {
                        let p = ((self.__ptr as usize) + i * elem_sz) as *mut T;
                        crate::ptr::drop_in_place(p);
                    }
                    i += 1;
                }
            }
        }

        pub fn truncate(&mut self, new_len: usize) {
            if new_len >= self.__len {
                return;
            }
            let old_len = self.__len;
            self.__len = new_len;
            if crate::mem::needs_drop::<T>() {
                let elem_sz = crate::mem::size_of::<T>();
                let mut i = new_len;
                while i < old_len {
                    unsafe {
                        let p = ((self.__ptr as usize) + i * elem_sz) as *mut T;
                        crate::ptr::drop_in_place(p);
                    }
                    i += 1;
                }
            }
        }

        #[inline]
        pub const unsafe fn set_len(&mut self, new_len: usize) {
            self.__len = new_len;
        }

        pub fn drain<R: crate::ops::RangeBounds<usize>>(&mut self, range: R) -> VecIntoIter<T> {
            let range = crate::slice::range(range, ..self.__len);
            self.__drain_range(range.start, range.end)
        }

        pub fn splice<R: crate::ops::RangeBounds<usize>, I: crate::iter::IntoIterator<Item = T>>(
            &mut self,
            range: R,
            replace_with: I,
        ) -> VecIntoIter<T> {
            let n = self.__len;
            let crate::ops::Range { start: s, end: e } = crate::slice::range(range, ..n);
            let mut rep: Vec<T> = Vec::new();
            let mut it = replace_with.into_iter();
            while let Option::Some(x) = it.next() {
                rep.push(x);
            }
            let removed_cnt = e - s;
            let rep_cnt = rep.__len;
            let tail_cnt = n - e;
            let mut removed: Vec<T> = Vec::with_capacity(removed_cnt);
            let elem_sz = crate::mem::size_of::<T>();
            if elem_sz > 0 && removed_cnt > 0 {
                unsafe {
                    crate::alloc::memcpy(
                        removed.__ptr as *mut u8,
                        ((self.__ptr as usize) + s * elem_sz) as *const u8,
                        removed_cnt * elem_sz,
                    );
                }
            }
            removed.__len = removed_cnt;
            let new_len = s + rep_cnt + tail_cnt;
            if new_len > self.__cap {
                self.reserve(new_len - self.__len);
            }
            if elem_sz > 0 && tail_cnt > 0 && (s + rep_cnt) != e {
                unsafe {
                    crate::alloc::memmove(
                        ((self.__ptr as usize) + (s + rep_cnt) * elem_sz) as *mut u8,
                        ((self.__ptr as usize) + e * elem_sz) as *const u8,
                        tail_cnt * elem_sz,
                    );
                }
            }
            if elem_sz > 0 && rep_cnt > 0 {
                unsafe {
                    crate::alloc::memcpy(
                        ((self.__ptr as usize) + s * elem_sz) as *mut u8,
                        rep.__ptr as *const u8,
                        rep_cnt * elem_sz,
                    );
                }
            }
            rep.__len = 0;
            self.__len = new_len;
            removed.into_iter()
        }

        pub fn __drain_range(&mut self, start: usize, end: usize) -> VecIntoIter<T> {
            let n = self.__len;
            let (s, e) = (start, end);
            if e <= s {
                return Vec::<T>::new().into_iter();
            }
            let cnt = e - s;
            let mut out: Vec<T> = Vec::with_capacity(cnt);
            let mut i: usize = 0;
            while i < cnt {
                unsafe {
                    out.push(crate::ptr::read(self.__ptr.add(s + i)));
                }
                i += 1;
            }
            let tail = n - e;
            if tail > 0 {
                let elem_sz = crate::mem::size_of::<T>();
                unsafe {
                    crate::alloc::memmove(
                        self.__ptr.add(s) as *mut u8,
                        self.__ptr.add(e) as *const u8,
                        tail * elem_sz,
                    );
                }
            }
            self.__len = n - cnt;
            out.into_iter()
        }

        pub fn insert(&mut self, index: usize, element: T) {
            let len = self.__len;
            assert!(index <= len, "insertion index (is {index}) should be <= len (is {len})");
            self.reserve(1);
            unsafe {
                let p = self.__ptr.add(index);
                crate::ptr::copy(p as *const T, p.add(1), len - index);
                crate::ptr::write(p, element);
            }
            self.__len = len + 1;
        }

        pub fn remove(&mut self, index: usize) -> T {
            let len = self.__len;
            assert!(index < len, "removal index (is {index}) should be < len (is {len})");
            unsafe {
                let p = self.__ptr.add(index);
                let removed = crate::ptr::read(p as *const T);
                crate::ptr::copy(p.add(1) as *const T, p, len - index - 1);
                self.__len = len - 1;
                removed
            }
        }

        pub fn swap_remove(&mut self, index: usize) -> T {
            let len = self.__len;
            assert!(index < len, "swap_remove index (is {index}) should be < len (is {len})");
            let last = len - 1;
            let elem_sz = crate::mem::size_of::<T>();
            let val = unsafe {
                let src = ((self.__ptr as usize) + index * elem_sz) as *const T;
                crate::ptr::read(src)
            };
            if index != last {
                unsafe {
                    let last_p = ((self.__ptr as usize) + last * elem_sz) as *const T;
                    let dst_p = ((self.__ptr as usize) + index * elem_sz) as *mut T;
                    crate::ptr::write(dst_p, crate::ptr::read(last_p));
                }
            }
            self.__len = last;
            val
        }

        pub fn append(&mut self, other: &mut Vec<T>) {
            let n = other.__len;
            if n == 0 {
                return;
            }
            self.reserve(n);
            let elem_sz = crate::mem::size_of::<T>();
            if elem_sz > 0 {
                unsafe {
                    let dst = ((self.__ptr as usize) + self.__len * elem_sz) as *mut u8;
                    crate::alloc::memcpy(dst, other.__ptr as *const u8, n * elem_sz);
                }
            }
            self.__len += n;
            other.__len = 0;
        }

        #[inline]
        pub fn extend_from_slice(&mut self, other: &[T]) where T: crate::clone::Clone {
            let n = other.len();
            if n == 0 {
                return;
            }
            self.reserve(n);
            let elem_sz = crate::mem::size_of::<T>();
            let base = (self.__ptr as usize) + self.__len * elem_sz;
            if crate::mem::__is_bitwise_clone::<T>() {
                if elem_sz > 0 {
                    unsafe {
                        crate::alloc::memcpy(base as *mut u8, other.as_ptr() as *const u8, n * elem_sz);
                    }
                }
                self.__len += n;
                return;
            }
            let src_base = other.as_ptr() as usize;
            let mut i: usize = 0;
            while i < n {
                unsafe {
                    let src = (src_base + i * elem_sz) as *const T;
                    let dst = (base + i * elem_sz) as *mut T;
                    crate::ptr::write(dst, (*src).clone());
                }
                i += 1;
                self.__len += 1;
            }
        }

        pub fn resize(&mut self, new_len: usize, value: T) where T: crate::clone::Clone {
            if new_len <= self.__len {
                self.truncate(new_len);
                return;
            }
            let extra = new_len - self.__len;
            self.reserve(extra);
            let mut i: usize = 1;
            while i < extra {
                self.push(value.clone());
                i += 1;
            }
            self.push(value);
        }

        pub fn resize_with<F: FnMut() -> T>(&mut self, new_len: usize, mut f: F) {
            if new_len <= self.__len {
                self.truncate(new_len);
                return;
            }
            let extra = new_len - self.__len;
            self.reserve(extra);
            let mut i: usize = 0;
            while i < extra {
                self.push(f());
                i += 1;
            }
        }

        pub fn into_boxed_slice(mut self) -> crate::boxed::Box<[T]> {
            self.shrink_to_fit();
            let sl = unsafe { crate::slice::from_raw_parts_mut(self.__ptr, self.__len) };
            let ptr = sl as *mut [T];
            crate::mem::forget(self);
            crate::boxed::Box { __ptr: ptr }
        }

        pub fn leak(self) -> &mut [T] {
            let sl = unsafe { crate::slice::from_raw_parts_mut(self.__ptr, self.__len) };
            crate::mem::forget(self);
            sl
        }

        pub fn retain<F: FnMut(&T) -> bool>(&mut self, mut f: F) {
            let mut keep: usize = 0;
            let mut i: usize = 0;
            let elem_sz = crate::mem::size_of::<T>();
            while i < self.__len {
                let p_i = ((self.__ptr as usize) + i * elem_sz) as *mut T;
                let ok = unsafe { f(&*p_i) };
                if ok {
                    if keep != i {
                        let p_k = ((self.__ptr as usize) + keep * elem_sz) as *mut T;
                        unsafe {
                            let v = crate::ptr::read(p_i);
                            crate::ptr::write(p_k, v);
                        }
                    }
                    keep += 1;
                } else {
                    unsafe { crate::ptr::drop_in_place(p_i); }
                }
                i += 1;
            }
            self.__len = keep;
        }

        pub fn retain_mut<F: FnMut(&mut T) -> bool>(&mut self, mut f: F) {
            let mut keep: usize = 0;
            let mut i: usize = 0;
            let elem_sz = crate::mem::size_of::<T>();
            while i < self.__len {
                let p_i = ((self.__ptr as usize) + i * elem_sz) as *mut T;
                let ok = unsafe { f(&mut *p_i) };
                if ok {
                    if keep != i {
                        let p_k = ((self.__ptr as usize) + keep * elem_sz) as *mut T;
                        unsafe {
                            let v = crate::ptr::read(p_i);
                            crate::ptr::write(p_k, v);
                        }
                    }
                    keep += 1;
                } else {
                    unsafe { crate::ptr::drop_in_place(p_i); }
                }
                i += 1;
            }
            self.__len = keep;
        }

        pub fn extract_if<F: FnMut(&mut T) -> bool, R: crate::ops::RangeBounds<usize>>(
            &mut self,
            range: R,
            mut filter: F,
        ) -> VecIntoIter<T> {
            let crate::ops::Range { start, end } = crate::slice::range(range, ..self.__len);
            let mut extracted: Vec<T> = Vec::new();
            let elem_sz = crate::mem::size_of::<T>();
            let mut keep: usize = start;
            let mut i: usize = start;
            while i < end {
                let p_i = ((self.__ptr as usize) + i * elem_sz) as *mut T;
                let take = unsafe { filter(&mut *p_i) };
                if take {
                    extracted.push(unsafe { crate::ptr::read(p_i) });
                } else {
                    if keep != i {
                        let p_k = ((self.__ptr as usize) + keep * elem_sz) as *mut T;
                        unsafe {
                            let v = crate::ptr::read(p_i);
                            crate::ptr::write(p_k, v);
                        }
                    }
                    keep += 1;
                }
                i += 1;
            }
            while i < self.__len {
                if keep != i {
                    let p_i = ((self.__ptr as usize) + i * elem_sz) as *mut T;
                    let p_k = ((self.__ptr as usize) + keep * elem_sz) as *mut T;
                    unsafe {
                        let v = crate::ptr::read(p_i);
                        crate::ptr::write(p_k, v);
                    }
                }
                keep += 1;
                i += 1;
            }
            self.__len = keep;
            extracted.into_iter()
        }

        pub fn dedup_by<F: FnMut(&mut T, &mut T) -> bool>(&mut self, mut same_bucket: F) {
            if self.__len <= 1 {
                return;
            }
            let elem_sz = crate::mem::size_of::<T>();
            let mut write: usize = 1;
            let mut read: usize = 1;
            while read < self.__len {
                let prev = ((self.__ptr as usize) + (write - 1) * elem_sz) as *mut T;
                let cur = ((self.__ptr as usize) + read * elem_sz) as *mut T;
                if unsafe { same_bucket(&mut *cur, &mut *prev) } {
                    unsafe { crate::ptr::drop_in_place(cur); }
                } else {
                    if write != read {
                        let dst = ((self.__ptr as usize) + write * elem_sz) as *mut T;
                        unsafe {
                            let v = crate::ptr::read(cur);
                            crate::ptr::write(dst, v);
                        }
                    }
                    write += 1;
                }
                read += 1;
            }
            self.__len = write;
        }

        pub fn dedup_by_key<F: FnMut(&mut T) -> K, K: crate::cmp::PartialEq>(&mut self, mut key: F) {
            self.dedup_by(|a, b| key(a) == key(b));
        }

        pub fn dedup(&mut self) where T: crate::cmp::PartialEq {
            if self.__len <= 1 {
                return;
            }
            let elem_sz = crate::mem::size_of::<T>();
            let mut write: usize = 1;
            let mut read: usize = 1;
            while read < self.__len {
                let prev = ((self.__ptr as usize) + (write - 1) * elem_sz) as *const T;
                let cur = ((self.__ptr as usize) + read * elem_sz) as *mut T;
                if unsafe { *prev == *cur } {
                    unsafe { crate::ptr::drop_in_place(cur); }
                } else {
                    if write != read {
                        let dst = ((self.__ptr as usize) + write * elem_sz) as *mut T;
                        unsafe {
                            let v = crate::ptr::read(cur);
                            crate::ptr::write(dst, v);
                        }
                    }
                    write += 1;
                }
                read += 1;
            }
            self.__len = write;
        }

        pub fn split_off(&mut self, at: usize) -> Vec<T> {
            let len = self.__len;
            assert!(at <= len, "`at` split index (is {at}) should be <= len (is {len})");
            let other_len = self.__len - at;
            let mut other = Vec::with_capacity(other_len);
            let elem_sz = crate::mem::size_of::<T>();
            if elem_sz > 0 && other_len > 0 {
                unsafe {
                    let src = ((self.__ptr as usize) + at * elem_sz) as *const u8;
                    crate::alloc::memcpy(other.__ptr as *mut u8, src, other_len * elem_sz);
                }
            }
            other.__len = other_len;
            self.__len = at;
            other
        }

        pub fn extend_from_within<R: crate::ops::RangeBounds<usize>>(&mut self, src: R)
        where
            T: crate::clone::Clone,
        {
            let crate::ops::Range { start, end } = crate::slice::range(src, ..self.__len);
            let count = end - start;
            self.reserve(count);
            let mut i = start;
            while i < end {
                let item = crate::clone::Clone::clone(&self.as_slice()[i]);
                self.push(item);
                i += 1;
            }
        }
    }

    pub struct VecIntoIter<T> {
        pub __ptr: *mut T,
        pub __idx: usize,
        pub __len: usize,
        pub __cap: usize,
    }
    pub use VecIntoIter as IntoIter;
    pub use VecIntoIter as Drain;

    impl<T> VecIntoIter<T> {
        #[inline]
        pub fn next(&mut self) -> Option<T> {
            if self.__idx < self.__len {
                let i = self.__idx;
                self.__idx += 1;
                let elem_sz = crate::mem::size_of::<T>();
                let p = ((self.__ptr as usize) + i * elem_sz) as *const T;
                Option::Some(unsafe { crate::ptr::read(p) })
            } else {
                Option::None
            }
        }

        #[inline]
        pub fn next_back(&mut self) -> Option<T> {
            if self.__idx < self.__len {
                self.__len -= 1;
                let elem_sz = crate::mem::size_of::<T>();
                let p = ((self.__ptr as usize) + self.__len * elem_sz) as *const T;
                Option::Some(unsafe { crate::ptr::read(p) })
            } else {
                Option::None
            }
        }

        #[inline]
        pub fn size_hint(&self) -> (usize, Option<usize>) {
            let rem = self.__len - self.__idx;
            (rem, Option::Some(rem))
        }

        pub fn as_slice(&self) -> &[T] {
            let rem = self.__len - self.__idx;
            let elem_sz = crate::mem::size_of::<T>();
            let p = ((self.__ptr as usize) + self.__idx * elem_sz) as *const T;
            unsafe { crate::slice::from_raw_parts(p, rem) }
        }

        pub fn as_mut_slice(&mut self) -> &mut [T] {
            let rem = self.__len - self.__idx;
            let elem_sz = crate::mem::size_of::<T>();
            let p = ((self.__ptr as usize) + self.__idx * elem_sz) as *mut T;
            unsafe { crate::slice::from_raw_parts_mut(p, rem) }
        }
    }

    impl<T: crate::fmt::Debug> crate::fmt::Debug for VecIntoIter<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            f.debug_tuple("IntoIter").field(&self.as_slice()).finish()
        }
    }

    impl<T: crate::clone::Clone> crate::clone::Clone for VecIntoIter<T> {
        fn clone(&self) -> VecIntoIter<T> {
            let mut v: Vec<T> = Vec::new();
            let mut i = self.__idx;
            let elem_sz = crate::mem::size_of::<T>();
            while i < self.__len {
                let p = ((self.__ptr as usize) + i * elem_sz) as *const T;
                v.push(crate::clone::Clone::clone(unsafe { &*p }));
                i += 1;
            }
            v.into_iter()
        }
    }

    impl<T> crate::default::Default for VecIntoIter<T> {
        fn default() -> VecIntoIter<T> {
            Vec::<T>::new().into_iter()
        }
    }

    impl<T> crate::iter::Iterator for VecIntoIter<T> {
        type Item = T;
        #[inline]
        fn next(&mut self) -> Option<T> {
            VecIntoIter::next(self)
        }
        #[inline]
        fn size_hint(&self) -> (usize, Option<usize>) {
            VecIntoIter::size_hint(self)
        }
    }

    impl<T> crate::iter::DoubleEndedIterator for VecIntoIter<T> {
        #[inline]
        fn next_back(&mut self) -> Option<T> {
            VecIntoIter::next_back(self)
        }
    }

    impl<T> crate::iter::FusedIterator for VecIntoIter<T> {}

    impl<T> crate::iter::ExactSizeIterator for VecIntoIter<T> {
        #[inline]
        fn len(&self) -> usize {
            self.__len - self.__idx
        }
    }

    impl<T> crate::iter::FromIterator<T> for Vec<T> {
        #[inline]
        fn from_iter<I: crate::iter::IntoIterator<Item = T>>(iter: I) -> Vec<T> {
            let mut it = iter.into_iter();
            let (lower, _) = it.size_hint();
            let mut out = Vec::with_capacity(lower);
            while let Option::Some(x) = it.next() {
                out.push(x);
            }
            out
        }
    }

    impl<T> crate::iter::Extend<T> for Vec<T> {
        #[inline]
        fn extend<I: crate::iter::IntoIterator<Item = T>>(&mut self, iter: I) {
            let mut it = iter.into_iter();
            let (lower, _) = it.size_hint();
            if lower > 0 {
                self.reserve(lower);
            }
            while let Option::Some(x) = it.next() {
                self.push(x);
            }
        }
    }

    impl<T: crate::marker::Copy> crate::iter::Extend<&T> for Vec<T> {
        #[inline]
        fn extend<I: crate::iter::IntoIterator<Item = &T>>(&mut self, iter: I) {
            let mut it = iter.into_iter();
            let (lower, _) = it.size_hint();
            if lower > 0 {
                self.reserve(lower);
            }
            while let Option::Some(x) = it.next() {
                self.push(*x);
            }
        }
    }

    impl crate::convert::From<&str> for Vec<u8> {
        #[inline]
        fn from(s: &str) -> Vec<u8> {
            crate::slice::to_vec(s.as_bytes())
        }
    }

    impl crate::convert::From<crate::string::String> for Vec<u8> {
        #[inline]
        fn from(s: crate::string::String) -> Vec<u8> {
            s.into_bytes()
        }
    }

    impl<T: crate::clone::Clone> crate::convert::From<&[T]> for Vec<T> {
        #[inline]
        fn from(s: &[T]) -> Vec<T> {
            crate::slice::to_vec(s)
        }
    }

    impl<T: crate::clone::Clone> crate::convert::From<&mut [T]> for Vec<T> {
        #[inline]
        fn from(s: &mut [T]) -> Vec<T> {
            crate::slice::to_vec(s)
        }
    }

    impl<T, const N: usize> crate::convert::From<[T; N]> for Vec<T> {
        fn from(arr: [T; N]) -> Vec<T> {
            let mut v: Vec<T> = Vec::with_capacity(N);
            let elem_sz = crate::mem::size_of::<T>();
            if N > 0 && elem_sz > 0 {
                unsafe {
                    crate::alloc::memcpy(
                        v.__ptr as *mut u8,
                        (&arr as *const [T; N]) as *const u8,
                        N * elem_sz,
                    );
                }
            }
            v.__len = N;
            crate::mem::forget(arr);
            v
        }
    }

    unsafe impl<T> crate::ops::DerefPure for Vec<T> {}
    impl<T> crate::ops::Deref for Vec<T> {
        type Target = [T];
        #[inline]
        fn deref(&self) -> &[T] {
            self.as_slice()
        }
    }

    impl<T> crate::ops::DerefMut for Vec<T> {
        #[inline]
        fn deref_mut(&mut self) -> &mut [T] {
            self.as_mut_slice()
        }
    }

    impl<T> crate::convert::AsRef<Vec<T>> for Vec<T> {
        #[inline]
        fn as_ref(&self) -> &Vec<T> {
            self
        }
    }

    impl<T> crate::convert::AsMut<Vec<T>> for Vec<T> {
        #[inline]
        fn as_mut(&mut self) -> &mut Vec<T> {
            self
        }
    }

    #[cfg(not(badc_next))]
    mod __range_index {
    use super::*;

    impl<T> crate::ops::Index<usize> for Vec<T> {
        type Output = T;
        #[inline]
        fn index(&self, index: usize) -> &T {
            &self.as_slice()[index]
        }
    }

    impl<T> crate::ops::IndexMut<usize> for Vec<T> {
        #[inline]
        fn index_mut(&mut self, index: usize) -> &mut T {
            &mut self.as_mut_slice()[index]
        }
    }

    impl<T> crate::ops::Index<crate::ops::Range<usize>> for Vec<T> {
        type Output = [T];
        fn index(&self, index: crate::ops::Range<usize>) -> &[T] {
            &self.as_slice()[index.start..index.end]
        }
    }

    impl<T> crate::ops::IndexMut<crate::ops::Range<usize>> for Vec<T> {
        fn index_mut(&mut self, index: crate::ops::Range<usize>) -> &mut [T] {
            &mut self.as_mut_slice()[index.start..index.end]
        }
    }

    impl<T> crate::ops::Index<crate::ops::RangeFrom<usize>> for Vec<T> {
        type Output = [T];
        fn index(&self, index: crate::ops::RangeFrom<usize>) -> &[T] {
            &self.as_slice()[index.start..]
        }
    }

    impl<T> crate::ops::IndexMut<crate::ops::RangeFrom<usize>> for Vec<T> {
        fn index_mut(&mut self, index: crate::ops::RangeFrom<usize>) -> &mut [T] {
            &mut self.as_mut_slice()[index.start..]
        }
    }

    impl<T> crate::ops::Index<crate::ops::RangeTo<usize>> for Vec<T> {
        type Output = [T];
        fn index(&self, index: crate::ops::RangeTo<usize>) -> &[T] {
            &self.as_slice()[..index.end]
        }
    }

    impl<T> crate::ops::IndexMut<crate::ops::RangeTo<usize>> for Vec<T> {
        fn index_mut(&mut self, index: crate::ops::RangeTo<usize>) -> &mut [T] {
            &mut self.as_mut_slice()[..index.end]
        }
    }

    impl<T> crate::ops::Index<crate::ops::RangeFull> for Vec<T> {
        type Output = [T];
        fn index(&self, _index: crate::ops::RangeFull) -> &[T] {
            self.as_slice()
        }
    }

    impl<T> crate::ops::IndexMut<crate::ops::RangeFull> for Vec<T> {
        fn index_mut(&mut self, _index: crate::ops::RangeFull) -> &mut [T] {
            self.as_mut_slice()
        }
    }

    impl<T> crate::ops::Index<crate::ops::RangeInclusive<usize>> for Vec<T> {
        type Output = [T];
        fn index(&self, index: crate::ops::RangeInclusive<usize>) -> &[T] {
            if index.exhausted {
                &self.as_slice()[0..0]
            } else {
                &self.as_slice()[index.start..=index.end]
            }
        }
    }

    impl<T> crate::ops::IndexMut<crate::ops::RangeInclusive<usize>> for Vec<T> {
        fn index_mut(&mut self, index: crate::ops::RangeInclusive<usize>) -> &mut [T] {
            if index.exhausted {
                &mut self.as_mut_slice()[0..0]
            } else {
                &mut self.as_mut_slice()[index.start..=index.end]
            }
        }
    }

    impl<T> crate::ops::Index<crate::ops::RangeToInclusive<usize>> for Vec<T> {
        type Output = [T];
        fn index(&self, index: crate::ops::RangeToInclusive<usize>) -> &[T] {
            &self.as_slice()[..=index.end]
        }
    }

    impl<T> crate::ops::IndexMut<crate::ops::RangeToInclusive<usize>> for Vec<T> {
        fn index_mut(&mut self, index: crate::ops::RangeToInclusive<usize>) -> &mut [T] {
            &mut self.as_mut_slice()[..=index.end]
        }
    }

    impl<T> crate::ops::Index<(crate::ops::Bound<usize>, crate::ops::Bound<usize>)> for Vec<T> {
        type Output = [T];
        fn index(&self, index: (crate::ops::Bound<usize>, crate::ops::Bound<usize>)) -> &[T] {
            crate::slice::__index_bounds(self.as_slice(), index)
        }
    }

    impl<T> crate::ops::IndexMut<(crate::ops::Bound<usize>, crate::ops::Bound<usize>)> for Vec<T> {
        fn index_mut(
            &mut self,
            index: (crate::ops::Bound<usize>, crate::ops::Bound<usize>),
        ) -> &mut [T] {
            crate::slice::__index_bounds_mut(self.as_mut_slice(), index)
        }
    }
    }

    impl<T> crate::ops::Drop for VecIntoIter<T> {
        fn drop(&mut self) {
            let elem_sz = crate::mem::size_of::<T>();
            if crate::mem::needs_drop::<T>() {
                while self.__idx < self.__len {
                    let i = self.__idx;
                    self.__idx += 1;
                    let p = ((self.__ptr as usize) + i * elem_sz) as *mut T;
                    unsafe { crate::ptr::drop_in_place(p); }
                }
            } else {
                self.__idx = self.__len;
            }
            if self.__cap > 0 && elem_sz > 0 {
                unsafe { crate::alloc::__dealloc_aligned(self.__ptr as *mut u8, crate::mem::align_of::<T>()); }
            }
        }
    }

    impl<T> crate::iter::IntoIterator for Vec<T> {
        type Item = T;
        type IntoIter = VecIntoIter<T>;
        #[inline]
        fn into_iter(self) -> VecIntoIter<T> {
            let it = VecIntoIter {
                __ptr: self.__ptr,
                __idx: 0,
                __len: self.__len,
                __cap: self.__cap,
            };
            crate::mem::forget(self);
            it
        }
    }

    impl<'a, T> crate::iter::IntoIterator for &'a Vec<T> {
        type Item = &'a T;
        type IntoIter = crate::slice::Iter<'a, T>;
        #[inline]
        fn into_iter(self) -> crate::slice::Iter<'a, T> {
            crate::slice::iter(self.as_slice())
        }
    }

    impl<'a, T> crate::iter::IntoIterator for &'a mut Vec<T> {
        type Item = &'a mut T;
        type IntoIter = crate::slice::IterMut<'a, T>;
        #[inline]
        fn into_iter(self) -> crate::slice::IterMut<'a, T> {
            crate::slice::iter_mut(self.as_mut_slice())
        }
    }

    impl<T> crate::ops::Drop for Vec<T> {
        fn drop(&mut self) {
            self.clear();
            let elem_sz = crate::mem::size_of::<T>();
            if self.__cap > 0 && elem_sz > 0 {
                unsafe { crate::alloc::__dealloc_aligned(self.__ptr as *mut u8, crate::mem::align_of::<T>()); }
            }
        }
    }

    impl<T: crate::clone::Clone> crate::clone::Clone for Vec<T> {
        fn clone(&self) -> Vec<T> {
            let n = self.__len;
            let mut out = Vec::with_capacity(n);
            let elem_sz = crate::mem::size_of::<T>();
            if crate::mem::__is_bitwise_clone::<T>() {
                if n > 0 && elem_sz > 0 {
                    unsafe {
                        crate::alloc::memcpy(
                            out.__ptr as *mut u8,
                            self.__ptr as *const u8,
                            n * elem_sz,
                        );
                    }
                }
                out.__len = n;
                return out;
            }
            let mut i: usize = 0;
            while i < n {
                unsafe {
                    let p = ((self.__ptr as usize) + i * elem_sz) as *const T;
                    let d = ((out.__ptr as usize) + i * elem_sz) as *mut T;
                    crate::ptr::write(d, (*p).clone());
                }
                i += 1;
                out.__len = i;
            }
            out
        }
    }

    const impl<T> crate::default::Default for Vec<T> {
        #[inline]
        fn default() -> Vec<T> {
            Vec::new()
        }
    }

    impl<T, const N: usize> crate::convert::TryFrom<Vec<T>> for [T; N] {
        type Error = Vec<T>;
        fn try_from(v: Vec<T>) -> crate::result::Result<[T; N], Vec<T>> {
            if v.len() != N {
                return crate::result::Result::Err(v);
            }
            let mut out = crate::mem::MaybeUninit::<[T; N]>::uninit();
            let dst = out.as_mut_ptr() as *mut T;
            let elem_sz = crate::mem::size_of::<T>();
            let mut i: usize = 0;
            while i < N {
                unsafe {
                    let src = ((v.__ptr as usize) + i * elem_sz) as *const T;
                    let d = ((dst as usize) + i * elem_sz) as *mut T;
                    crate::ptr::write(d, crate::ptr::read(src));
                }
                i += 1;
            }
            if v.__cap > 0 && elem_sz > 0 {
                unsafe { crate::alloc::__dealloc_aligned(v.__ptr as *mut u8, crate::mem::align_of::<T>()); }
            }
            crate::mem::forget(v);
            crate::result::Result::Ok(unsafe { out.assume_init() })
        }
    }

    impl<T> crate::iter::FromIterator<T> for crate::boxed::Box<[T]> {
        fn from_iter<I: crate::iter::IntoIterator<Item = T>>(iter: I) -> crate::boxed::Box<[T]> {
            let v: Vec<T> = <Vec<T> as crate::iter::FromIterator<T>>::from_iter(iter);
            v.into_boxed_slice()
        }
    }


    impl<T: crate::fmt::Debug> crate::fmt::Debug for Vec<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            let _ = crate::fmt::Write::write_str(f, "[");
            let elem_sz = crate::mem::size_of::<T>();
            let mut i: usize = 0;
            while i < self.__len {
                if i > 0 {
                    let _ = crate::fmt::Write::write_str(f, ", ");
                }
                unsafe {
                    let p = ((self.__ptr as usize) + i * elem_sz) as *const T;
                    let _ = crate::fmt::Debug::fmt(&*p, f);
                }
                i += 1;
            }
            crate::fmt::Write::write_str(f, "]")
        }
    }
}

