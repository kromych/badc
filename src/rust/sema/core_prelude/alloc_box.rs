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
    use crate::ptr::{self, NonNull};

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
    #[inline]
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
    pub(crate) struct __Memory {
        pub ptr: *mut u8,
        layout: Layout,
    }
    impl __Memory {
        pub fn new(layout: Layout) -> Self {
            __Memory { ptr: __allocate(layout), layout }
        }
        pub fn keep(self) -> *mut u8 {
            crate::mem::ManuallyDrop::new(self).ptr
        }
    }
    impl crate::ops::Drop for __Memory {
        fn drop(&mut self) {
            if self.layout.size() > 0 {
                unsafe { dealloc(self.ptr, self.layout) }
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
        #[inline]
        fn by_ref(&self) -> &Self
        where
            Self: Sized,
        {
            self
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
            new.cast::<u8>().copy_from_nonoverlapping(old.0, count);
            of.deallocate(old.0, old.1);
        }
        Ok(new)
    }

    /// An allocator whose clones can free what it allocated.
    #[unstable(feature = "allocator_ext")]
    pub unsafe trait AllocatorClone: Allocator + Clone {}
    unsafe impl<A: Allocator + ?Sized> AllocatorClone for &A {}
    unsafe impl AllocatorClone for Global {}
    unsafe impl AllocatorClone for System {}

    const unsafe impl<A: Allocator + ?Sized> Allocator for &A {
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

    #[derive(Copy, Clone, Default, Debug)]
    pub struct Global;

    /// The allocator of the program.
    struct __Program;

    unsafe impl GlobalAlloc for __Program {
        #[inline]
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            unsafe { alloc(layout) }
        }
        #[inline]
        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            unsafe { dealloc(ptr, layout) }
        }
        #[inline]
        unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
            unsafe { alloc_zeroed(layout) }
        }
        #[inline]
        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
            unsafe { realloc(ptr, layout, new_size) }
        }
    }

    /// `size` bytes at `ptr`, which is null if there is no memory.
    fn __block(ptr: *mut u8, size: usize) -> Result<NonNull<[u8]>, AllocError> {
        let ptr = NonNull::new(ptr).ok_or(AllocError)?;
        Ok(NonNull::slice_from_raw_parts(ptr, size))
    }

    // Blocks of size 0 have no memory of the functions `of`.

    #[inline]
    fn __new_block<A: GlobalAlloc>(
        of: &A,
        layout: Layout,
        is_zeroed: bool,
    ) -> Result<NonNull<[u8]>, AllocError> {
        let ptr = match (layout.size(), is_zeroed) {
            (0, _) => layout.dangling_ptr().as_ptr(),
            (_, false) => unsafe { of.alloc(layout) },
            (_, true) => unsafe { of.alloc_zeroed(layout) },
        };
        __block(ptr, layout.size())
    }

    #[inline]
    unsafe fn __free_block<A: GlobalAlloc>(of: &A, ptr: NonNull<u8>, layout: Layout) {
        if layout.size() > 0 {
            unsafe { of.dealloc(ptr.as_ptr(), layout) };
        }
    }

    unsafe fn __resized_block<A: GlobalAlloc>(
        of: &A,
        ptr: NonNull<u8>,
        old: Layout,
        new: Layout,
    ) -> Result<NonNull<[u8]>, AllocError> {
        unsafe {
            if old.size() > 0 && new.size() > 0 && old.align() == new.align() {
                return __block(of.realloc(ptr.as_ptr(), old, new.size()), new.size());
            }
            let block = __new_block(of, new, false)?;
            let count = old.size().min(new.size());
            block.cast::<u8>().copy_from_nonoverlapping(ptr, count);
            __free_block(of, ptr, old);
            Ok(block)
        }
    }

    macro_rules! allocates {
        ($($ty:ty: $functions:expr,)+) => {$(
            const unsafe impl Allocator for $ty {
                #[inline]
                fn allocate(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
                    __new_block(&$functions, layout, false)
                }
                #[inline]
                fn allocate_zeroed(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
                    __new_block(&$functions, layout, true)
                }
                #[inline]
                unsafe fn deallocate(&self, ptr: NonNull<u8>, layout: Layout) {
                    unsafe { __free_block(&$functions, ptr, layout) }
                }
                unsafe fn grow(
                    &self,
                    ptr: NonNull<u8>,
                    old_layout: Layout,
                    new_layout: Layout,
                ) -> Result<NonNull<[u8]>, AllocError> {
                    unsafe { __resized_block(&$functions, ptr, old_layout, new_layout) }
                }
                unsafe fn grow_zeroed(
                    &self,
                    ptr: NonNull<u8>,
                    old_layout: Layout,
                    new_layout: Layout,
                ) -> Result<NonNull<[u8]>, AllocError> {
                    unsafe {
                        let block = __resized_block(&$functions, ptr, old_layout, new_layout)?;
                        let (start, end) = (old_layout.size(), new_layout.size());
                        block.cast::<u8>().add(start).write_bytes(0, end - start);
                        Ok(block)
                    }
                }
                unsafe fn shrink(
                    &self,
                    ptr: NonNull<u8>,
                    old_layout: Layout,
                    new_layout: Layout,
                ) -> Result<NonNull<[u8]>, AllocError> {
                    unsafe { __resized_block(&$functions, ptr, old_layout, new_layout) }
                }
            }
        )+};
    }
    allocates! {
        Global: __Program,
        System: System,
    }
}

pub mod boxed {
    pub use crate::__impls::BoxedArrayIntoIter;

    #[repr(transparent)]
    #[rustc_layout_scalar_valid_range_start(1)]
    #[badc_allocator_parameter]
    #[fundamental]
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

        #[rustc_const_unstable(feature = "const_heap")]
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
                    crate::__try_reserve::TryReserveErrorKind::CapacityOverflow.into(),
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

    /// Frees the allocation of a box whose value is gone.
    #[inline]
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
            let memory = crate::alloc::__Memory::new(crate::alloc::Layout::for_value(value));
            unsafe {
                value.clone_to_uninit(memory.ptr);
                Box { __ptr: crate::ptr::__with_metadata_of(memory.keep(), value as *const T) }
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

        pub fn leak<'a>(b: Box<T>) -> &'a mut T
        where
            T: 'a,
        {
            unsafe { &mut *Box::into_raw(b) }
        }

        pub fn into_pin(boxed: Box<T>) -> crate::pin::Pin<Box<T>> {
            unsafe { crate::pin::Pin::new_unchecked(boxed) }
        }
    }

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

    impl str {
        #[inline]
        pub fn into_boxed_bytes(self: Box<str>) -> Box<[u8]> {
            let raw = Box::into_raw(self) as *mut [u8];
            unsafe { Box::from_raw(raw) }
        }
        #[inline]
        pub fn into_string(self: Box<str>) -> crate::string::String {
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
            (**self).iter()
        }
    }

    impl<'a, T> crate::iter::IntoIterator for &'a mut Box<[T]> {
        type Item = &'a mut T;
        type IntoIter = crate::slice::IterMut<'a, T>;
        fn into_iter(self) -> crate::slice::IterMut<'a, T> {
            (**self).iter_mut()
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

    impl<T: crate::clone::Clone> crate::convert::From<crate::borrow::Cow<'_, [T]>> for Box<[T]> {
        fn from(c: crate::borrow::Cow<'_, [T]>) -> Box<[T]> {
            match c {
                crate::borrow::Cow::Borrowed(s) => <Box<[T]> as crate::convert::From<&[T]>>::from(s),
                crate::borrow::Cow::Owned(v) => v.into_boxed_slice(),
            }
        }
    }

    impl crate::convert::From<crate::borrow::Cow<'_, str>> for Box<str> {
        fn from(c: crate::borrow::Cow<'_, str>) -> Box<str> {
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

    unsafe impl<#[may_dangle] T: ?Sized> crate::ops::Drop for Box<T> {
        /// The compiler drops the value before this, unless that is moved out.
        #[inline]
        fn drop(&mut self) {
            unsafe { __free(self.__ptr) }
        }
    }

    impl<T: crate::clone::Clone> crate::clone::Clone for Box<T> {
        fn clone(&self) -> Box<T> {
            let mut room = Box::<T>::new_uninit();
            unsafe {
                crate::ptr::__construct(room.__ptr as *mut T, T::clone(&**self));
                room.assume_init()
            }
        }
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
            let mut room = Box::<T>::new_uninit();
            unsafe {
                crate::ptr::__construct(room.__ptr as *mut T, crate::default::Default::default());
                room.assume_init()
            }
        }
    }



    impl<T: ?Sized> crate::fmt::Pointer for Box<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Pointer::fmt(&(self.__ptr as *const ()), f)
        }
    }

    impl<T: crate::error::Error> crate::error::Error for Box<T> {
        fn source(&self) -> crate::option::Option<&(dyn crate::error::Error + 'static)> {
            (**self).source()
        }
        fn cause(&self) -> crate::option::Option<&dyn crate::error::Error> {
            (**self).cause()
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
        #[inline]
        fn nth(&mut self, n: usize) -> crate::option::Option<I::Item> {
            unsafe { (&mut *self.__ptr).nth(n) }
        }
    }

    impl<I: crate::iter::DoubleEndedIterator + ?Sized> crate::iter::DoubleEndedIterator for Box<I> {
        #[inline]
        fn next_back(&mut self) -> crate::option::Option<I::Item> {
            unsafe { (&mut *self.__ptr).next_back() }
        }
        #[inline]
        fn nth_back(&mut self, n: usize) -> crate::option::Option<I::Item> {
            unsafe { (&mut *self.__ptr).nth_back(n) }
        }
    }

    impl<I: crate::iter::FusedIterator + ?Sized> crate::iter::FusedIterator for Box<I> {}
    impl<I: crate::iter::ExactSizeIterator + ?Sized> crate::iter::ExactSizeIterator for Box<I> {
        #[inline]
        fn len(&self) -> usize {
            unsafe { (&*self.__ptr).len() }
        }
    }

    impl<T: ?Sized> crate::ops::LegacyReceiver for Box<T> {}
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

    #[derive(Clone)]
    pub struct __StringError(pub crate::string::String);
    impl crate::fmt::Debug for __StringError {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Debug::fmt(&self.0, f)
        }
    }
    impl crate::fmt::Display for __StringError {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Write::write_str(f, self.0.as_str())
        }
    }
    impl crate::error::Error for __StringError {}

    /// The conversions to the objects of `Error`, whose types differ in their auto traits.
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

    __error_objects! {
        dyn crate::error::Error + 'a, ();
        dyn crate::error::Error + Send + Sync + 'a, (+ Send + Sync);
    }

}
