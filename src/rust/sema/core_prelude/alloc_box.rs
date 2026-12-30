/// The errors of collections that cannot get memory.
mod __try_reserve {
    use crate::alloc::Layout;

    #[derive(Clone, PartialEq, Eq, Debug)]
    pub struct TryReserveError {
        kind: TryReserveErrorKind,
    }
    #[derive(Clone, PartialEq, Eq, Debug)]
    #[unstable(feature = "try_reserve_kind")]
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
}

pub mod alloc {
    use crate::__try_reserve::{TryReserveError, TryReserveErrorKind};
    use crate::boxed::Box;
    use crate::ptr::{self, NonNull};
    use crate::rc::Rc;
    use crate::sync::Arc;

    unsafe extern "C" {
        pub(crate) fn malloc(size: usize) -> *mut u8;
        pub(crate) fn calloc(count: usize, size: usize) -> *mut u8;
        #[link_name = "realloc"]
        pub(crate) fn __c_realloc(ptr: *mut u8, size: usize) -> *mut u8;
        pub(crate) fn free(ptr: *mut u8);
        pub(crate) fn memcpy(dst: *mut u8, src: *const u8, n: usize) -> *mut u8;
        pub(crate) fn memmove(dst: *mut u8, src: *const u8, n: usize) -> *mut u8;
        pub(crate) fn memset(dst: *mut u8, c: i32, n: usize) -> *mut u8;
        pub(crate) fn memcmp(a: *const u8, b: *const u8, n: usize) -> i32;
        #[cfg(not(target_os = "windows"))]
        pub(crate) fn posix_memalign(memptr: *mut *mut u8, alignment: usize, size: usize) -> i32;
    }

    #[non_exhaustive]
    #[derive(Clone, PartialEq, Eq, Debug)]
    pub struct LayoutError;
    pub type LayoutErr = LayoutError;
    impl crate::fmt::Display for LayoutError {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Write::write_str(f, "invalid parameters to Layout::from_size_align")
        }
    }
    impl crate::error::Error for LayoutError {}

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
        match e.kind() {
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

    #[derive(Copy, Clone, PartialEq, Eq)]
    pub struct Layout {
        size_: usize,
        align_: usize,
    }

    impl Layout {
        #[inline(always)]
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
        #[inline(always)]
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
        #[badc_checked]
        pub const unsafe fn from_size_align_unchecked(size: usize, align: usize) -> Layout {
            __requires!(
                Self::from_size_align(size, align).is_ok(),
                "Layout::from_size_align_unchecked requires that align is a power of 2 \
                 and the rounded-up allocation size does not exceed isize::MAX",
            );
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
        #[inline(always)]
        pub const fn size(&self) -> usize { self.size_ }
        #[inline(always)]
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
        /// The alignment of `next` has no effect, as there is no padding before it.
        pub const fn extend_packed(&self, next: Layout) -> crate::result::Result<Layout, LayoutError> {
            match self.size_.checked_add(next.size_) {
                crate::option::Option::Some(size) => Layout::from_size_align(size, self.align_),
                crate::option::Option::None => crate::result::Result::Err(LayoutError),
            }
        }
        /// There is padding between the values, and none behind the last one.
        pub const fn repeat(&self, n: usize) -> crate::result::Result<(Layout, usize), LayoutError> {
            let padded = self.pad_to_align();
            let all = match n.checked_sub(1) {
                crate::option::Option::Some(before) => match padded.repeat_packed(before) {
                    crate::result::Result::Ok(before) => before.extend_packed(*self),
                    e => e,
                },
                crate::option::Option::None => self.repeat_packed(0),
            };
            match all {
                crate::result::Result::Ok(all) => crate::result::Result::Ok((all, padded.size_)),
                crate::result::Result::Err(e) => crate::result::Result::Err(e),
            }
        }
        pub const fn dangling_ptr(&self) -> crate::ptr::NonNull<u8> {
            unsafe { crate::ptr::NonNull::new_unchecked(self.align_ as *mut u8) }
        }
        pub const fn dangling(&self) -> crate::ptr::NonNull<u8> {
            unsafe { crate::ptr::NonNull::new_unchecked(self.align_ as *mut u8) }
        }
    }

    // The methods of the static with `#[global_allocator]`: that of the program, or `__SYSTEM`.
    #[rustc_intrinsic]
    unsafe fn __global_alloc(layout: Layout) -> *mut u8;
    #[rustc_intrinsic]
    unsafe fn __global_alloc_zeroed(layout: Layout) -> *mut u8;
    #[rustc_intrinsic]
    unsafe fn __global_realloc(ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8;
    #[rustc_intrinsic]
    unsafe fn __global_dealloc(ptr: *mut u8, layout: Layout);

    #[global_allocator]
    static __SYSTEM: System = System;

    #[inline]
    pub unsafe fn alloc(layout: Layout) -> *mut u8 {
        unsafe { __global_alloc(layout) }
    }
    #[inline]
    pub unsafe fn alloc_zeroed(layout: Layout) -> *mut u8 {
        unsafe { __global_alloc_zeroed(layout) }
    }
    #[inline]
    pub unsafe fn realloc(ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        unsafe { __global_realloc(ptr, layout, new_size) }
    }
    #[inline(always)]
    pub unsafe fn dealloc(ptr: *mut u8, layout: Layout) {
        unsafe { __global_dealloc(ptr, layout) }
    }

    /// The alignment of all memory of `malloc`.
    const __LEAST_ALIGN: usize = 16;

    unsafe fn __system_alloc(layout: Layout) -> *mut u8 {
        let (size, align) = (layout.size().max(1), layout.align());
        if align <= __LEAST_ALIGN {
            return unsafe { malloc(size) };
        }
        #[cfg(not(windows))]
        {
            let mut ptr = ptr::null_mut();
            match unsafe { posix_memalign(&mut ptr, align, size) } {
                0 => ptr,
                _ => ptr::null_mut(),
            }
        }
        #[cfg(windows)]
        {
            let all = unsafe { malloc(size + align) };
            if all.is_null() {
                return all;
            }
            // The address of all memory is in front of the aligned part.
            let ptr = all.wrapping_add(align - all.addr() % align);
            unsafe { ptr.cast::<*mut u8>().sub(1).write(all) };
            ptr
        }
    }
    unsafe fn __system_alloc_zeroed(layout: Layout) -> *mut u8 {
        if layout.align() <= __LEAST_ALIGN {
            return unsafe { calloc(1, layout.size().max(1)) };
        }
        unsafe { __zeroed(__system_alloc(layout), layout.size()) }
    }
    unsafe fn __system_realloc(ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        if layout.align() <= __LEAST_ALIGN {
            return unsafe { __c_realloc(ptr, new_size.max(1)) };
        }
        unsafe { __moved(&System, ptr, layout, new_size) }
    }
    unsafe fn __system_dealloc(ptr: *mut u8, layout: Layout) {
        #[cfg(windows)]
        if layout.align() > __LEAST_ALIGN {
            return unsafe { free(ptr.cast::<*mut u8>().sub(1).read()) };
        }
        let _ = layout;
        unsafe { free(ptr) }
    }

    unsafe fn __zeroed(ptr: *mut u8, size: usize) -> *mut u8 {
        if !ptr.is_null() {
            unsafe { memset(ptr, 0, size) };
        }
        ptr
    }

    /// Moves what is at `ptr` to new memory of the allocator `of`.
    unsafe fn __moved<A: GlobalAlloc + ?Sized>(
        of: &A,
        ptr: *mut u8,
        layout: Layout,
        new_size: usize,
    ) -> *mut u8 {
        unsafe {
            let new = of.alloc(Layout::from_size_align_unchecked(new_size, layout.align()));
            if !new.is_null() {
                memcpy(new, ptr, layout.size().min(new_size));
                of.dealloc(ptr, layout);
            }
            new
        }
    }

    /// Memory for `layout`. The address for size 0 is only aligned.
    pub fn __allocate(layout: Layout) -> *mut u8 {
        match __try_allocate(layout) {
            crate::result::Result::Ok(ptr) => ptr,
            crate::result::Result::Err(_) => handle_alloc_error(layout),
        }
    }

    /// Memory for a value that is not there yet. It is freed unless it is kept.
    pub(crate) struct __Memory<A: Allocator> {
        pub ptr: *mut u8,
        layout: Layout,
        alloc: A,
    }
    impl<A: Allocator> __Memory<A> {
        pub fn new(layout: Layout, alloc: A) -> Result<Self, AllocError> {
            let ptr = match layout.size() {
                0 => layout.dangling_ptr(),
                _ => alloc.allocate(layout)?.cast(),
            };
            Ok(__Memory { ptr: ptr.as_ptr(), layout, alloc })
        }
        pub fn keep(self) -> (*mut u8, A) {
            let this = crate::mem::ManuallyDrop::new(self);
            (this.ptr, unsafe { ptr::read(&this.alloc) })
        }
    }
    impl<A: Allocator> crate::ops::Drop for __Memory<A> {
        fn drop(&mut self) {
            if self.layout.size() > 0 {
                unsafe { self.alloc.deallocate(NonNull::new_unchecked(self.ptr), self.layout) }
            }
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

    #[rustc_const_unstable(feature = "const_alloc_error")]
    pub const fn handle_alloc_error(layout: Layout) -> ! {
        crate::panicking::panic_out_of_memory(layout.size())
    }

    pub unsafe trait GlobalAlloc {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8;
        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout);
        unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
            unsafe { __zeroed(self.alloc(layout), layout.size()) }
        }
        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
            unsafe { __moved(self, ptr, layout, new_size) }
        }
    }

    #[derive(Copy, Clone, Default, Debug)]
    pub struct System;

    unsafe impl GlobalAlloc for System {
        #[inline]
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            unsafe { __system_alloc(layout) }
        }
        #[inline]
        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            unsafe { __system_dealloc(ptr, layout) }
        }
        #[inline]
        unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
            unsafe { __system_alloc_zeroed(layout) }
        }
        #[inline]
        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
            unsafe { __system_realloc(ptr, layout, new_size) }
        }
    }

    pub unsafe trait Allocator {
        fn allocate(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError>;
        fn allocate_zeroed(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
            let block = self.allocate(layout)?;
            unsafe { block.cast::<u8>().write_bytes(0, block.len()) };
            Ok(block)
        }
        unsafe fn deallocate(&self, ptr: NonNull<u8>, layout: Layout);
        unsafe fn grow(
            &self,
            ptr: NonNull<u8>,
            old_layout: Layout,
            new_layout: Layout,
        ) -> Result<NonNull<[u8]>, AllocError> {
            let block = self.allocate(new_layout)?;
            unsafe { __move_block(self, (ptr, old_layout), block, old_layout.size()) }
        }
        unsafe fn grow_zeroed(
            &self,
            ptr: NonNull<u8>,
            old_layout: Layout,
            new_layout: Layout,
        ) -> Result<NonNull<[u8]>, AllocError> {
            let block = self.allocate_zeroed(new_layout)?;
            unsafe { __move_block(self, (ptr, old_layout), block, old_layout.size()) }
        }
        unsafe fn shrink(
            &self,
            ptr: NonNull<u8>,
            old_layout: Layout,
            new_layout: Layout,
        ) -> Result<NonNull<[u8]>, AllocError> {
            let block = self.allocate(new_layout)?;
            unsafe { __move_block(self, (ptr, old_layout), block, new_layout.size()) }
        }
    }

    /// Moves the first `count` bytes of the block `old` to `new`.
    unsafe fn __move_block<A: Allocator + ?Sized>(
        of: &A,
        old: (NonNull<u8>, Layout),
        new: NonNull<[u8]>,
        count: usize,
    ) -> Result<NonNull<[u8]>, AllocError> {
        unsafe {
            memcpy(new.as_ptr() as *mut u8, old.0.as_ptr(), count);
            of.deallocate(old.0, old.1);
        }
        Ok(new)
    }

    /// An allocator whose clones can free what it allocated.
    #[unstable(feature = "allocator_ext")]
    pub unsafe trait AllocatorClone: Allocator + Clone {}
    /// An allocator whose memory stays there until it is freed, also after the allocator has ended.
    #[unstable(feature = "allocator_ext")]
    pub unsafe trait StaticAllocator: Allocator {}
    /// An allocator for functions that only take the global one in a stable program.
    #[unstable(feature = "allocator_ext")]
    pub trait AllocatorNightly: Allocator {}

    unsafe impl<A: Allocator + ?Sized> AllocatorClone for &A {}
    unsafe impl<T: Allocator + ?Sized> AllocatorClone for Rc<T> {}
    unsafe impl<T: Allocator + ?Sized> AllocatorClone for Arc<T> {}
    unsafe impl<A: StaticAllocator + ?Sized> StaticAllocator for &A {}
    unsafe impl<A: StaticAllocator + ?Sized> StaticAllocator for &mut A {}

    /// Lets the pointer use the allocator that it points to.
    macro_rules! points_to_allocator {
        ($([$($params:tt)*] $pointer:ty, $($qualifiers:ident)+;)+) => {$(
            impl<$($params)*> AllocatorNightly for $pointer {}
            $($qualifiers)+ impl<$($params)*> Allocator for $pointer {
                fn allocate(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
                    (**self).allocate(layout)
                }
                fn allocate_zeroed(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
                    (**self).allocate_zeroed(layout)
                }
                unsafe fn deallocate(&self, ptr: NonNull<u8>, layout: Layout) {
                    unsafe { (**self).deallocate(ptr, layout) }
                }
                unsafe fn grow(
                    &self,
                    ptr: NonNull<u8>,
                    old_layout: Layout,
                    new_layout: Layout,
                ) -> Result<NonNull<[u8]>, AllocError> {
                    unsafe { (**self).grow(ptr, old_layout, new_layout) }
                }
                unsafe fn grow_zeroed(
                    &self,
                    ptr: NonNull<u8>,
                    old_layout: Layout,
                    new_layout: Layout,
                ) -> Result<NonNull<[u8]>, AllocError> {
                    unsafe { (**self).grow_zeroed(ptr, old_layout, new_layout) }
                }
                unsafe fn shrink(
                    &self,
                    ptr: NonNull<u8>,
                    old_layout: Layout,
                    new_layout: Layout,
                ) -> Result<NonNull<[u8]>, AllocError> {
                    unsafe { (**self).shrink(ptr, old_layout, new_layout) }
                }
            }
        )+};
    }
    points_to_allocator! {
        [A: Allocator + ?Sized] &A, const unsafe;
        [A: Allocator + ?Sized] &mut A, const unsafe;
        [T: Allocator + ?Sized, A: Allocator] Box<T, A>, unsafe;
        [T: Allocator + ?Sized] Rc<T>, unsafe;
        [T: Allocator + ?Sized] Arc<T>, unsafe;
    }

    #[derive(Copy, Clone, Default, Debug)]
    pub struct Global;

    /// The `size` bytes at `ptr`, which is null if there is no memory.
    #[inline]
    fn __block(ptr: *mut u8, size: usize) -> Result<NonNull<[u8]>, AllocError> {
        if ptr.is_null() {
            return Err(AllocError);
        }
        Ok(unsafe { NonNull::new_unchecked(ptr::slice_from_raw_parts_mut(ptr, size)) })
    }

    /// Allocates with four functions, which never get a layout of size 0.
    macro_rules! allocates {
        ($($ty:ty: $alloc:path, $alloc_zeroed:path, $realloc:path, $dealloc:path;)+) => {$(
            unsafe impl AllocatorClone for $ty {}
            unsafe impl StaticAllocator for $ty {}
            impl AllocatorNightly for $ty {}
            impl $ty {
                /// Resizes the block at `ptr`, whose first `count` bytes stay.
                unsafe fn __resize(
                    &self,
                    ptr: NonNull<u8>,
                    old: Layout,
                    new: Layout,
                    count: usize,
                ) -> Result<NonNull<[u8]>, AllocError> {
                    if count != 0 && old.align() == new.align() {
                        let ptr = unsafe { $realloc(ptr.as_ptr(), old, new.size()) };
                        return __block(ptr, new.size());
                    }
                    let block = self.allocate(new)?;
                    unsafe { __move_block(self, (ptr, old), block, count) }
                }
            }
            const unsafe impl Allocator for $ty {
                #[inline]
                fn allocate(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
                    let ptr = match layout.size() {
                        0 => layout.align() as *mut u8,
                        _ => unsafe { $alloc(layout) },
                    };
                    __block(ptr, layout.size())
                }
                #[inline]
                fn allocate_zeroed(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
                    let ptr = match layout.size() {
                        0 => layout.align() as *mut u8,
                        _ => unsafe { $alloc_zeroed(layout) },
                    };
                    __block(ptr, layout.size())
                }
                #[inline]
                unsafe fn deallocate(&self, ptr: NonNull<u8>, layout: Layout) {
                    if layout.size() != 0 {
                        unsafe { $dealloc(ptr.as_ptr(), layout) };
                    }
                }
                unsafe fn grow(
                    &self,
                    ptr: NonNull<u8>,
                    old_layout: Layout,
                    new_layout: Layout,
                ) -> Result<NonNull<[u8]>, AllocError> {
                    unsafe { self.__resize(ptr, old_layout, new_layout, old_layout.size()) }
                }
                unsafe fn grow_zeroed(
                    &self,
                    ptr: NonNull<u8>,
                    old_layout: Layout,
                    new_layout: Layout,
                ) -> Result<NonNull<[u8]>, AllocError> {
                    let (old, new) = (old_layout.size(), new_layout.size());
                    let block = unsafe { self.grow(ptr, old_layout, new_layout)? };
                    unsafe { block.cast::<u8>().add(old).write_bytes(0, new - old) };
                    Ok(block)
                }
                unsafe fn shrink(
                    &self,
                    ptr: NonNull<u8>,
                    old_layout: Layout,
                    new_layout: Layout,
                ) -> Result<NonNull<[u8]>, AllocError> {
                    unsafe { self.__resize(ptr, old_layout, new_layout, new_layout.size()) }
                }
            }
        )+};
    }
    allocates! {
        Global: alloc, alloc_zeroed, realloc, dealloc;
        System: __system_alloc, __system_alloc_zeroed, __system_realloc, __system_dealloc;
    }
}

pub mod boxed {
    pub use crate::__impls::BoxedArrayIntoIter;

    use crate::__try_reserve::TryReserveErrorKind;
    use crate::alloc::{
        self, __Memory, AllocError, Allocator, Global, Layout, StaticAllocator, handle_alloc_error,
    };
    use crate::borrow::Cow;
    use crate::clone::CloneToUninit;
    use crate::error::Error;
    use crate::fmt;
    use crate::iter::FusedIterator;
    use crate::marker::Unsize;
    use crate::mem::{self, ManuallyDrop, MaybeUninit};
    use crate::ops::{CoerceUnsized, Deref, DerefMut, DerefPure, LegacyReceiver};
    use crate::pin::Pin;
    use crate::ptr::{self, NonNull};
    use crate::slice;
    use crate::string::String;
    use crate::vec::{self, Vec};

    /// The value is behind the first field: the compiler drops it before the box, and lets
    /// programs move out of it.
    #[badc_transparent]
    #[rustc_layout_scalar_valid_range_start(1)]
    #[fundamental]
    pub struct Box<T: ?Sized, A: Allocator = Global> {
        ptr: *mut T,
        alloc: A,
    }

    impl<T: ?Sized + Unsize<U>, U: ?Sized, A: Allocator> CoerceUnsized<Box<U, A>> for Box<T, A> {}
    unsafe impl<T: ?Sized, A: StaticAllocator> crate::pin::PinSafePointer for Box<T, A> {}

    impl<T> Box<T> {
        pub fn new(x: T) -> Box<T> {
            let ptr = alloc::__allocate(Layout::new::<T>()) as *mut T;
            unsafe { ptr::write(ptr, x) };
            Box { ptr, alloc: Global }
        }
        pub fn pin(x: T) -> Pin<Box<T>> { Box::into_pin(Box::new(x)) }
        #[rustc_const_unstable(feature = "const_heap")]
        pub const fn new_uninit() -> Box<MaybeUninit<T>> {
            let ptr = alloc::__allocate(Layout::new::<T>()) as *mut MaybeUninit<T>;
            Box { ptr, alloc: Global }
        }
        pub fn new_zeroed() -> Box<MaybeUninit<T>> {
            let b = Box::<T>::new_uninit();
            unsafe { ptr::write_bytes(b.ptr, 0, 1) };
            b
        }
        #[unstable(feature = "allocator_ext")]
        pub fn try_new(x: T) -> Result<Box<T>, AllocError> { Box::try_new_in(x, Global) }
        #[unstable(feature = "allocator_ext")]
        pub fn try_new_uninit() -> Result<Box<MaybeUninit<T>>, AllocError> {
            Box::try_new_uninit_in(Global)
        }
        #[unstable(feature = "allocator_ext")]
        pub fn try_new_zeroed() -> Result<Box<MaybeUninit<T>>, AllocError> {
            Box::try_new_zeroed_in(Global)
        }
    }

    /// Memory of `alloc` for `layout`; for a layout of size 0, a dangling pointer.
    fn memory<A: Allocator>(
        alloc: &A,
        layout: Layout,
        is_zeroed: bool,
    ) -> Result<*mut u8, AllocError> {
        Ok(match (layout.size(), is_zeroed) {
            (0, _) => layout.dangling_ptr(),
            (_, false) => alloc.allocate(layout)?.cast(),
            (_, true) => alloc.allocate_zeroed(layout)?.cast(),
        }
        .as_ptr())
    }

    impl<T, A: Allocator> Box<T, A> {
        pub fn new_in(x: T, alloc: A) -> Box<T, A> { Box::write(Box::new_uninit_in(alloc), x) }
        #[unstable(feature = "allocator_ext")]
        pub fn try_new_in(x: T, alloc: A) -> Result<Box<T, A>, AllocError> {
            Ok(Box::write(Box::try_new_uninit_in(alloc)?, x))
        }
        #[unstable(feature = "allocator_ext")]
        pub fn new_uninit_in(alloc: A) -> Box<MaybeUninit<T>, A> {
            match Box::try_new_uninit_in(alloc) {
                Ok(b) => b,
                Err(_) => handle_alloc_error(Layout::new::<T>()),
            }
        }
        #[unstable(feature = "allocator_ext")]
        pub fn try_new_uninit_in(alloc: A) -> Result<Box<MaybeUninit<T>, A>, AllocError> {
            let ptr = memory(&alloc, Layout::new::<T>(), false)?.cast();
            Ok(Box { ptr, alloc })
        }
        #[unstable(feature = "allocator_ext")]
        pub fn new_zeroed_in(alloc: A) -> Box<MaybeUninit<T>, A> {
            match Box::try_new_zeroed_in(alloc) {
                Ok(b) => b,
                Err(_) => handle_alloc_error(Layout::new::<T>()),
            }
        }
        #[unstable(feature = "allocator_ext")]
        pub fn try_new_zeroed_in(alloc: A) -> Result<Box<MaybeUninit<T>, A>, AllocError> {
            let ptr = memory(&alloc, Layout::new::<T>(), true)?.cast();
            Ok(Box { ptr, alloc })
        }
        #[unstable(feature = "allocator_ext")]
        pub fn pin_in(x: T, alloc: A) -> Pin<Box<T, A>>
        where
            A: StaticAllocator,
        {
            Box::into_pin(Box::new_in(x, alloc))
        }

        #[unstable(feature = "box_into_inner")]
        pub fn into_inner(boxed: Box<T, A>) -> T { *boxed }
        #[unstable(feature = "box_into_boxed_slice")]
        pub fn into_boxed_slice(boxed: Self) -> Box<[T], A> {
            let ptr = boxed.ptr as *mut [T; 1];
            boxed.with(ptr)
        }
        pub fn take(boxed: Self) -> (T, Box<MaybeUninit<T>, A>) {
            let ptr = boxed.ptr;
            (unsafe { ptr.read() }, boxed.with(ptr.cast()))
        }
        /// The result takes the allocation of the argument if its value fits.
        pub fn map<U>(this: Self, f: impl FnOnce(T) -> U) -> Box<U, A> {
            let (value, room) = Box::take(this);
            if Layout::new::<T>() == Layout::new::<U>() {
                let ptr = room.ptr;
                let room: Box<MaybeUninit<U>, A> = room.with(ptr.cast());
                return Box::write(room, f(value));
            }
            let (ptr, alloc) = Box::into_non_null_with_allocator(room);
            if size_of::<T>() != 0 {
                unsafe { alloc.deallocate(ptr.cast(), Layout::new::<T>()) };
            }
            Box::new_in(f(value), alloc)
        }
    }

    impl<T> Box<[T]> {
        pub fn new_uninit_slice(len: usize) -> Box<[MaybeUninit<T>]> {
            Box::new_uninit_slice_in(len, Global)
        }
        pub fn new_zeroed_slice(len: usize) -> Box<[MaybeUninit<T>]> {
            Box::new_zeroed_slice_in(len, Global)
        }
        #[unstable(feature = "allocator_ext")]
        pub fn try_new_uninit_slice(len: usize) -> Result<Box<[MaybeUninit<T>]>, AllocError> {
            Box::try_new_uninit_slice_in(len, Global)
        }
        #[unstable(feature = "allocator_ext")]
        pub fn try_new_zeroed_slice(len: usize) -> Result<Box<[MaybeUninit<T>]>, AllocError> {
            Box::try_new_zeroed_slice_in(len, Global)
        }
    }
    impl<T, A: Allocator> Box<[T], A> {
        fn room(len: usize, alloc: A, is_zeroed: bool) -> Box<[MaybeUninit<T>], A> {
            let Ok(layout) = Layout::array::<T>(len) else {
                alloc::__reserve_failed(TryReserveErrorKind::CapacityOverflow.into())
            };
            match memory(&alloc, layout, is_zeroed) {
                Ok(ptr) => Box { ptr: ptr::slice_from_raw_parts_mut(ptr.cast(), len), alloc },
                Err(_) => handle_alloc_error(layout),
            }
        }
        fn try_room(
            len: usize,
            alloc: A,
            is_zeroed: bool,
        ) -> Result<Box<[MaybeUninit<T>], A>, AllocError> {
            let layout = Layout::array::<T>(len).map_err(|_| AllocError)?;
            let ptr = memory(&alloc, layout, is_zeroed)?;
            Ok(Box { ptr: ptr::slice_from_raw_parts_mut(ptr.cast(), len), alloc })
        }
        #[unstable(feature = "allocator_ext")]
        pub fn new_uninit_slice_in(len: usize, alloc: A) -> Box<[MaybeUninit<T>], A> {
            Self::room(len, alloc, false)
        }
        #[unstable(feature = "allocator_ext")]
        pub fn new_zeroed_slice_in(len: usize, alloc: A) -> Box<[MaybeUninit<T>], A> {
            Self::room(len, alloc, true)
        }
        #[unstable(feature = "allocator_ext")]
        pub fn try_new_uninit_slice_in(
            len: usize,
            alloc: A,
        ) -> Result<Box<[MaybeUninit<T>], A>, AllocError> {
            Self::try_room(len, alloc, false)
        }
        #[unstable(feature = "allocator_ext")]
        pub fn try_new_zeroed_slice_in(
            len: usize,
            alloc: A,
        ) -> Result<Box<[MaybeUninit<T>], A>, AllocError> {
            Self::try_room(len, alloc, true)
        }
        #[unstable(feature = "alloc_slice_into_array")]
        pub fn into_array<const N: usize>(self) -> Result<Box<[T; N], A>, Self> { self.try_into() }
    }

    impl<T, A: Allocator> Box<MaybeUninit<T>, A> {
        pub fn write(boxed: Self, value: T) -> Box<T, A> {
            unsafe {
                boxed.ptr.cast::<T>().write(value);
                boxed.assume_init()
            }
        }
        #[rustc_const_unstable(feature = "const_heap")]
        pub const unsafe fn assume_init(self) -> Box<T, A> {
            let ptr = self.ptr as *mut T;
            self.with(ptr)
        }
    }
    impl<T, A: Allocator> Box<[MaybeUninit<T>], A> {
        pub unsafe fn assume_init(self) -> Box<[T], A> {
            let ptr = self.ptr as *mut [T];
            self.with(ptr)
        }
    }

    impl<T: ?Sized + CloneToUninit> Box<T> {
        #[unstable(feature = "clone_from_ref")]
        pub fn clone_from_ref(value: &T) -> Box<T> { Box::clone_from_ref_in(value, Global) }
        #[unstable(feature = "clone_from_ref")]
        pub fn try_clone_from_ref(value: &T) -> Result<Box<T>, AllocError> {
            Box::try_clone_from_ref_in(value, Global)
        }
    }
    impl<T: ?Sized + CloneToUninit, A: Allocator> Box<T, A> {
        #[unstable(feature = "clone_from_ref")]
        pub fn clone_from_ref_in(value: &T, alloc: A) -> Box<T, A> {
            match Box::try_clone_from_ref_in(value, alloc) {
                Ok(b) => b,
                Err(_) => handle_alloc_error(Layout::for_value(value)),
            }
        }
        #[unstable(feature = "clone_from_ref")]
        pub fn try_clone_from_ref_in(value: &T, alloc: A) -> Result<Box<T, A>, AllocError> {
            let memory = __Memory::new(Layout::for_value(value), alloc)?;
            unsafe { value.clone_to_uninit(memory.ptr) };
            let (data, alloc) = memory.keep();
            Ok(Box { ptr: unsafe { ptr::__with_metadata_of(data, value) }, alloc })
        }
    }

    impl<T: ?Sized> Box<T> {
        pub unsafe fn from_raw(raw: *mut T) -> Box<T> { Box { ptr: raw, alloc: Global } }
        pub unsafe fn from_non_null(ptr: NonNull<T>) -> Box<T> {
            Box { ptr: ptr.as_ptr(), alloc: Global }
        }
        pub fn into_raw(b: Box<T>) -> *mut T {
            let ptr = b.ptr;
            mem::forget(b);
            ptr
        }
        pub fn into_non_null(b: Box<T>) -> NonNull<T> {
            unsafe { NonNull::new_unchecked(Box::into_raw(b)) }
        }
    }
    impl<T: ?Sized, A: Allocator> Box<T, A> {
        /// The same box with another pointer to its memory.
        #[inline]
        const fn with<U: ?Sized>(self, ptr: *mut U) -> Box<U, A> {
            let this = ManuallyDrop::new(self);
            Box { ptr, alloc: unsafe { ptr::read(&this.alloc) } }
        }
        pub unsafe fn from_raw_in(raw: *mut T, alloc: A) -> Self { Box { ptr: raw, alloc } }
        pub unsafe fn from_non_null_in(raw: NonNull<T>, alloc: A) -> Self {
            Box { ptr: raw.as_ptr(), alloc }
        }
        #[rustc_const_unstable(feature = "const_heap")]
        pub const fn into_raw_with_allocator(b: Self) -> (*mut T, A) {
            let this = ManuallyDrop::new(b);
            (this.ptr, unsafe { ptr::read(&this.alloc) })
        }
        pub fn into_non_null_with_allocator(b: Self) -> (NonNull<T>, A) {
            let (ptr, alloc) = Box::into_raw_with_allocator(b);
            (unsafe { NonNull::new_unchecked(ptr) }, alloc)
        }
        #[inline]
        pub fn allocator(b: &Self) -> &A { &b.alloc }
        #[inline]
        pub fn as_ptr(b: &Self) -> *const T { b.ptr }
        #[inline]
        pub fn as_mut_ptr(b: &mut Self) -> *mut T { b.ptr }
        #[inline]
        #[unstable(feature = "box_as_non_null")]
        pub fn as_non_null(b: &mut Self) -> NonNull<T> { unsafe { NonNull::new_unchecked(b.ptr) } }
        pub fn leak<'a>(b: Self) -> &'a mut T
        where
            A: 'a,
        {
            unsafe { &mut *ManuallyDrop::new(b).ptr }
        }
        pub fn into_pin(boxed: Self) -> Pin<Self>
        where
            A: StaticAllocator,
        {
            unsafe { Pin::new_unchecked(boxed) }
        }
    }

    impl str {
        #[inline]
        pub fn into_boxed_bytes(self: Box<str>) -> Box<[u8]> { self.into() }
        #[inline]
        pub fn into_string(self: Box<str>) -> String { self.into() }
    }

    unsafe impl<#[may_dangle] T: ?Sized, A: Allocator> Drop for Box<T, A> {
        /// The compiler drops the value before this, unless that is moved out, and the allocator
        /// after it.
        #[inline]
        fn drop(&mut self) {
            unsafe {
                let layout = Layout::for_value_raw(self.ptr);
                if layout.size() != 0 {
                    // No call here can panic, so that a type without destructors needs no cleanup.
                    self.alloc.deallocate(NonNull::from_mut(&mut *(self.ptr as *mut u8)), layout);
                }
            }
        }
    }

    impl<T: ?Sized, A: Allocator> LegacyReceiver for Box<T, A> {}
    unsafe impl<T: ?Sized, A: Allocator> DerefPure for Box<T, A> {}
    impl<T: ?Sized, A: Allocator> Deref for Box<T, A> {
        type Target = T;
        #[inline]
        fn deref(&self) -> &T { unsafe { &*self.ptr } }
    }
    impl<T: ?Sized, A: Allocator> DerefMut for Box<T, A> {
        #[inline]
        fn deref_mut(&mut self) -> &mut T { unsafe { &mut *self.ptr } }
    }
    impl<T: ?Sized, A: Allocator> AsRef<T> for Box<T, A> {
        #[inline]
        fn as_ref(&self) -> &T { unsafe { &*self.ptr } }
    }
    impl<T: ?Sized, A: Allocator> AsMut<T> for Box<T, A> {
        #[inline]
        fn as_mut(&mut self) -> &mut T { unsafe { &mut *self.ptr } }
    }

    impl<T: Clone, A: Allocator + Clone> Clone for Box<T, A> {
        fn clone(&self) -> Self {
            let room: Box<MaybeUninit<T>, A> = Box::new_uninit_in(self.alloc.clone());
            unsafe {
                ptr::__construct(room.ptr as *mut T, T::clone(&**self));
                room.assume_init()
            }
        }
        fn clone_from(&mut self, source: &Self) { (**self).clone_from(&**source); }
    }
    impl<T: Clone, A: Allocator + Clone> Clone for Box<[T], A> {
        fn clone(&self) -> Self { Box::clone_from_ref_in(&**self, self.alloc.clone()) }
        fn clone_from(&mut self, source: &Self) {
            if self.len() == source.len() {
                self.clone_from_slice(source);
            } else {
                *self = source.clone();
            }
        }
    }
    impl<A: Allocator + Clone> Clone for Box<str, A> {
        fn clone(&self) -> Self { Box::clone_from_ref_in(&**self, self.alloc.clone()) }
    }

    impl<T: Default> Default for Box<T> {
        fn default() -> Box<T> {
            let room = Box::<T>::new_uninit();
            unsafe {
                ptr::__construct(room.ptr as *mut T, T::default());
                room.assume_init()
            }
        }
    }
    impl<T> Default for Box<[T]> {
        fn default() -> Box<[T]> { Vec::new().into_boxed_slice() }
    }
    impl Default for Box<str> {
        fn default() -> Box<str> { Box::from("") }
    }

    impl<T> From<T> for Box<T> {
        fn from(x: T) -> Box<T> { Box::new(x) }
    }
    impl<T: ?Sized, A: StaticAllocator> From<Box<T, A>> for Pin<Box<T, A>> {
        fn from(boxed: Box<T, A>) -> Self { Box::into_pin(boxed) }
    }
    impl<T: Clone> From<&[T]> for Box<[T]> {
        fn from(s: &[T]) -> Box<[T]> { Box::clone_from_ref(s) }
    }
    impl<T: Clone> From<&mut [T]> for Box<[T]> {
        fn from(s: &mut [T]) -> Box<[T]> { Box::clone_from_ref(s) }
    }
    impl<T, const N: usize> From<[T; N]> for Box<[T]> {
        fn from(array: [T; N]) -> Box<[T]> { Box::new(array) }
    }
    impl<T, A: Allocator> From<Vec<T, A>> for Box<[T], A> {
        fn from(v: Vec<T, A>) -> Self { v.into_boxed_slice() }
    }
    impl<T, A: Allocator> From<Box<[T], A>> for Vec<T, A> {
        fn from(b: Box<[T], A>) -> Self { b.into_vec() }
    }
    impl<T: Clone> From<Cow<'_, [T]>> for Box<[T]> {
        fn from(c: Cow<'_, [T]>) -> Box<[T]> {
            match c {
                Cow::Borrowed(s) => s.into(),
                Cow::Owned(v) => v.into_boxed_slice(),
            }
        }
    }
    impl From<Cow<'_, str>> for Box<str> {
        fn from(c: Cow<'_, str>) -> Box<str> {
            match c {
                Cow::Borrowed(s) => s.into(),
                Cow::Owned(s) => s.into_boxed_str(),
            }
        }
    }
    impl<T, const N: usize, A: Allocator> TryFrom<Box<[T], A>> for Box<[T; N], A> {
        type Error = Box<[T], A>;
        fn try_from(boxed: Box<[T], A>) -> Result<Self, Box<[T], A>> {
            if boxed.len() != N {
                return Err(boxed);
            }
            let ptr = boxed.ptr as *mut [T; N];
            Ok(boxed.with(ptr))
        }
    }
    impl From<&str> for Box<str> {
        fn from(s: &str) -> Box<str> { Box::clone_from_ref(s) }
    }
    impl From<&mut str> for Box<str> {
        fn from(s: &mut str) -> Box<str> { Box::clone_from_ref(s) }
    }
    impl<A: Allocator> From<Box<str, A>> for Box<[u8], A> {
        fn from(s: Box<str, A>) -> Self {
            let ptr = s.ptr as *mut [u8];
            s.with(ptr)
        }
    }
    impl From<String> for Box<str> {
        fn from(s: String) -> Box<str> { s.into_boxed_str() }
    }

    impl<T, A: Allocator> IntoIterator for Box<[T], A> {
        type Item = T;
        type IntoIter = vec::IntoIter<T, A>;
        fn into_iter(self) -> vec::IntoIter<T, A> { self.into_vec().into_iter() }
    }
    impl<'a, T, A: Allocator> IntoIterator for &'a Box<[T], A> {
        type Item = &'a T;
        type IntoIter = slice::Iter<'a, T>;
        fn into_iter(self) -> slice::Iter<'a, T> { self.iter() }
    }
    impl<'a, T, A: Allocator> IntoIterator for &'a mut Box<[T], A> {
        type Item = &'a mut T;
        type IntoIter = slice::IterMut<'a, T>;
        fn into_iter(self) -> slice::IterMut<'a, T> { self.iter_mut() }
    }

    impl<I: Iterator + ?Sized, A: Allocator> Iterator for Box<I, A> {
        type Item = I::Item;
        #[inline]
        fn next(&mut self) -> Option<I::Item> { (**self).next() }
        #[inline]
        fn size_hint(&self) -> (usize, Option<usize>) { (**self).size_hint() }
        #[inline]
        fn nth(&mut self, n: usize) -> Option<I::Item> { (**self).nth(n) }
    }
    impl<I: DoubleEndedIterator + ?Sized, A: Allocator> DoubleEndedIterator for Box<I, A> {
        #[inline]
        fn next_back(&mut self) -> Option<I::Item> { (**self).next_back() }
        #[inline]
        fn nth_back(&mut self, n: usize) -> Option<I::Item> { (**self).nth_back(n) }
    }
    impl<I: ExactSizeIterator + ?Sized, A: Allocator> ExactSizeIterator for Box<I, A> {
        #[inline]
        fn len(&self) -> usize { (**self).len() }
    }
    impl<I: FusedIterator + ?Sized, A: Allocator> FusedIterator for Box<I, A> {}

    impl<T: ?Sized, A: Allocator> fmt::Pointer for Box<T, A> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            fmt::Pointer::fmt(&(self.ptr as *const ()), f)
        }
    }

    impl<E: Error, A: Allocator> Error for Box<E, A> {
        fn source(&self) -> Option<&(dyn Error + 'static)> { (**self).source() }
        fn cause(&self) -> Option<&dyn Error> { (**self).cause() }
    }

    #[derive(Clone)]
    pub struct __StringError(pub String);
    impl fmt::Debug for __StringError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { fmt::Debug::fmt(&self.0, f) }
    }
    impl fmt::Display for __StringError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str(&self.0) }
    }
    impl Error for __StringError {}

    /// The conversions to the objects of `Error`, whose types differ in their auto traits.
    macro_rules! __error_objects {
        ($($object:ty, ($($auto:tt)*);)*) => { $(
            impl<'a, E: Error $($auto)* + 'a> From<E> for Box<$object> {
                fn from(err: E) -> Box<$object> { Box::new(err) }
            }
            impl<'a> From<String> for Box<$object> {
                fn from(err: String) -> Box<$object> { Box::new(__StringError(err)) }
            }
            impl<'a> From<&str> for Box<$object> {
                fn from(err: &str) -> Box<$object> { From::from(String::from(err)) }
            }
            impl<'a, 'b> From<Cow<'b, str>> for Box<$object> {
                fn from(err: Cow<'b, str>) -> Box<$object> { From::from(err.into_owned()) }
            }
        )* };
    }

    __error_objects! {
        dyn Error + 'a, ();
        dyn Error + Send + Sync + 'a, (+ Send + Sync);
    }
}
