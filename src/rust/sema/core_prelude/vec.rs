/// The memory of collections.
mod __raw_vec {
    use crate::__try_reserve::{TryReserveError, TryReserveErrorKind};
    use crate::alloc::{Allocator, Global, Layout, __reserve_failed};
    use crate::marker::PhantomData;
    use crate::panic::UnwindSafe;
    use crate::ptr::NonNull;

    /// A number of elements that can be in memory, which is never negative as `isize`.
    #[repr(transparent)]
    #[cfg_attr(
        target_pointer_width = "64",
        rustc_layout_scalar_valid_range_end(0x7FFF_FFFF_FFFF_FFFF)
    )]
    #[cfg_attr(target_pointer_width = "32", rustc_layout_scalar_valid_range_end(0x7FFF_FFFF))]
    struct Cap(usize);

    /// Memory with room for elements, which it does not drop. It has no allocation for 0 of
    /// them, nor for those without a size, whose `cap` is 0.
    pub(crate) struct RawVec<T, A: Allocator = Global> {
        ptr: NonNull<T>,
        cap: Cap,
        pub(crate) alloc: A,
        /// The collection that has the memory owns the elements.
        owns: PhantomData<T>,
    }
    unsafe impl<T: Send, A: Allocator + Send> Send for RawVec<T, A> {}
    unsafe impl<T: Sync, A: Allocator + Sync> Sync for RawVec<T, A> {}
    impl<T: UnwindSafe, A: Allocator + UnwindSafe> UnwindSafe for RawVec<T, A> {}

    impl<T> RawVec<T> {
        #[inline]
        pub(crate) const fn new() -> Self {
            RawVec { ptr: NonNull::dangling(), cap: Cap(0), alloc: Global, owns: PhantomData }
        }
        pub(crate) fn with_capacity(capacity: usize) -> Self {
            Self::with_capacity_in(capacity, Global)
        }
        /// # Safety
        /// The global allocator has allocated `ptr` for `capacity` elements.
        #[inline]
        pub(crate) const unsafe fn from_parts(ptr: NonNull<T>, capacity: usize) -> Self {
            unsafe { Self::from_parts_in(ptr, capacity, Global) }
        }
    }

    impl<T, A: Allocator> RawVec<T, A> {
        #[inline]
        pub(crate) const fn new_in(alloc: A) -> Self {
            RawVec { ptr: NonNull::dangling(), cap: Cap(0), alloc, owns: PhantomData }
        }
        pub(crate) fn with_capacity_in(capacity: usize, alloc: A) -> Self {
            let mut buf = Self::new_in(alloc);
            if size_of::<T>() != 0
                && let Err(e) = buf.resize(capacity)
            {
                __reserve_failed(e);
            }
            buf
        }
        /// # Safety
        /// `alloc` has allocated `ptr` for `capacity` elements.
        #[inline]
        pub(crate) const unsafe fn from_parts_in(
            ptr: NonNull<T>,
            capacity: usize,
            alloc: A,
        ) -> Self {
            let cap = if size_of::<T>() == 0 { Cap(0) } else { Cap(capacity) };
            RawVec { ptr, cap, alloc, owns: PhantomData }
        }
        #[inline]
        pub(crate) const fn ptr(&self) -> NonNull<T> { self.ptr }
        #[inline]
        pub(crate) const fn as_ptr(&self) -> *mut T { self.ptr.as_ptr() }
        #[inline]
        pub(crate) const fn capacity(&self) -> usize {
            if size_of::<T>() == 0 { usize::MAX } else { self.cap.0 }
        }
        /// Makes room for `capacity` elements, which have a size, and keeps the first ones.
        pub(crate) fn resize(&mut self, capacity: usize) -> Result<(), TryReserveError> {
            let (ptr, count) = (self.ptr.as_ptr() as *mut u8, (self.cap.0, capacity));
            let ptr = unsafe { resized(&self.alloc, ptr, count, Layout::new::<T>())? };
            self.ptr = unsafe { NonNull::new_unchecked(ptr as *mut T) };
            self.cap = Cap(capacity);
            Ok(())
        }
    }

    /// Resizes the memory `ptr` from `old` to `new` values of the layout `of`.
    unsafe fn resized<A: Allocator>(
        alloc: &A,
        ptr: *mut u8,
        (old, new): (usize, usize),
        of: Layout,
    ) -> Result<*mut u8, TryReserveError> {
        let after = match new.checked_mul(of.size()) {
            Some(size) => Layout::from_size_align(size, of.align()),
            None => return Err(TryReserveErrorKind::CapacityOverflow.into()),
        };
        let Ok(after) = after else {
            return Err(TryReserveErrorKind::CapacityOverflow.into());
        };
        let block = unsafe {
            let before = Layout::from_size_align_unchecked(old * of.size(), of.align());
            let (old, new) = (before.size(), after.size());
            if old == new {
                return Ok(ptr);
            }
            let ptr = NonNull::new_unchecked(ptr);
            if old == 0 {
                alloc.allocate(after)
            } else if new == 0 {
                alloc.deallocate(ptr, before);
                return Ok(after.align() as *mut u8);
            } else if old < new {
                alloc.grow(ptr, before, after)
            } else {
                alloc.shrink(ptr, before, after)
            }
        };
        match block {
            Ok(block) => Ok(block.as_ptr() as *mut u8),
            Err(_) => {
                Err(TryReserveErrorKind::AllocError { layout: after, non_exhaustive: () }.into())
            }
        }
    }

    unsafe impl<#[may_dangle] T, A: Allocator> Drop for RawVec<T, A> {
        #[inline]
        fn drop(&mut self) {
            if self.cap.0 != 0 {
                let size = self.cap.0 * size_of::<T>();
                unsafe {
                    let layout = Layout::from_size_align_unchecked(size, align_of::<T>());
                    self.alloc.deallocate(self.ptr.cast(), layout);
                }
            }
        }
    }
}

/// Vectors: arrays on the heap that can grow.
pub mod vec {
    use crate::__raw_vec::RawVec;
    use crate::__try_reserve::{TryReserveError, TryReserveErrorKind};
    use crate::alloc::{self, Allocator, AllocatorNightly, Global, Layout};
    use crate::boxed::Box;
    use crate::cmp;
    use crate::fmt;
    use crate::iter::{self, FusedIterator, InPlace, TrustedLen, remaining};
    use crate::mem::{self, ManuallyDrop, MaybeUninit};
    use crate::num::NonZero;
    use crate::ops::{Deref, DerefMut, DerefPure, Range, RangeBounds};
    use crate::ptr::{self, NonNull};
    use crate::slice;
    use crate::string::String;

    /// The first `len` elements for which `buf` has room have values.
    pub struct Vec<T, A: Allocator = Global> {
        buf: RawVec<T, A>,
        len: usize,
    }

    /// `vec![elem; n]`
    pub fn from_elem<T: Clone>(elem: T, n: usize) -> Vec<T> {
        let size = size_of::<T>();
        if size != 0 && n != 0 && mem::__clones_trivially::<T>() {
            let bytes = (&raw const elem).cast::<u8>();
            if (0..size).all(|i| unsafe { *bytes.add(i) } == 0) {
                let Ok(layout) = Layout::array::<T>(n) else {
                    panic!("capacity overflow");
                };
                let Some(ptr) = NonNull::new(unsafe { alloc::alloc_zeroed(layout) }) else {
                    alloc::handle_alloc_error(layout);
                };
                return Vec { buf: unsafe { RawVec::from_parts(ptr.cast(), n) }, len: n };
            }
        }
        let mut all = Vec::with_capacity(n);
        all.resize(n, elem);
        all
    }

    /// `vec![a, b, c]`. The elements are written to the memory of the vector.
    #[rustc_intrinsic]
    pub fn __from_array<T, const N: usize>(elems: [T; N]) -> Vec<T>;

    // What the compiler calls for it.

    #[inline]
    fn __with_room<T, const N: usize>() -> Vec<T> {
        Vec::with_capacity(N)
    }
    #[inline]
    fn __room<T, const N: usize>(all: &mut Vec<T>) -> *mut [T; N] {
        all.as_mut_ptr().cast()
    }
    #[inline]
    fn __full<T, const N: usize>(_written: (), mut all: Vec<T>) -> Vec<T> {
        all.len = N;
        all
    }

    impl<T> Vec<T> {
        #[inline]
        pub const fn new() -> Vec<T> { Vec { buf: RawVec::new(), len: 0 } }

        #[rustc_const_unstable(feature = "const_heap")]
        pub const fn with_capacity(capacity: usize) -> Vec<T> {
            let mut all = Vec::new();
            all.reserve_exact(capacity);
            all
        }
        #[unstable(feature = "try_with_capacity")]
        pub fn try_with_capacity(capacity: usize) -> Result<Vec<T>, TryReserveError> {
            Vec::try_with_capacity_in(capacity, Global)
        }

        #[rustc_const_unstable(feature = "const_heap")]
        #[badc_checked]
        pub const unsafe fn from_raw_parts(ptr: *mut T, length: usize, capacity: usize) -> Vec<T> {
            __requires!(
                length <= capacity,
                "Vec::from_raw_parts_in requires that length <= capacity",
            );
            let ptr = unsafe { NonNull::new_unchecked(ptr) };
            unsafe { Vec::from_parts(ptr, length, capacity) }
        }
        #[rustc_const_unstable(feature = "const_heap")]
        #[badc_checked]
        pub const unsafe fn from_parts(ptr: NonNull<T>, length: usize, capacity: usize) -> Vec<T> {
            __requires!(
                length <= capacity,
                "Vec::from_parts_in requires that length <= capacity",
            );
            Vec { buf: unsafe { RawVec::from_parts(ptr, capacity) }, len: length }
        }
        pub const fn into_raw_parts(self) -> (*mut T, usize, usize) {
            let this = ManuallyDrop::new(self);
            (this.buf.as_ptr(), this.len, this.capacity())
        }
        #[rustc_const_unstable(feature = "const_heap")]
        pub const fn into_parts(self) -> (NonNull<T>, usize, usize) {
            let this = ManuallyDrop::new(self);
            (this.buf.ptr(), this.len, this.capacity())
        }
        pub fn from_fn<F: FnMut(usize) -> T>(length: usize, f: F) -> Vec<T> {
            (0..length).map(f).collect()
        }
    }

    impl<T, A: Allocator> Vec<T, A> {
        #[inline]
        #[rustc_const_unstable(feature = "allocator_ext")]
        pub const fn new_in(alloc: A) -> Self { Vec { buf: RawVec::new_in(alloc), len: 0 } }
        pub fn with_capacity_in(capacity: usize, alloc: A) -> Self {
            Vec { buf: RawVec::with_capacity_in(capacity, alloc), len: 0 }
        }
        #[unstable(feature = "allocator_ext")]
        pub fn try_with_capacity_in(capacity: usize, alloc: A) -> Result<Self, TryReserveError> {
            let mut all = Vec::new_in(alloc);
            all.try_reserve_exact(capacity)?;
            Ok(all)
        }
        #[rustc_const_unstable(feature = "const_heap")]
        #[badc_checked]
        pub const unsafe fn from_raw_parts_in(
            ptr: *mut T,
            length: usize,
            capacity: usize,
            alloc: A,
        ) -> Self {
            __requires!(
                length <= capacity,
                "Vec::from_raw_parts_in requires that length <= capacity",
            );
            let ptr = unsafe { NonNull::new_unchecked(ptr) };
            unsafe { Vec::from_parts_in(ptr, length, capacity, alloc) }
        }
        #[rustc_const_unstable(feature = "const_heap")]
        #[badc_checked]
        pub const unsafe fn from_parts_in(
            ptr: NonNull<T>,
            length: usize,
            capacity: usize,
            alloc: A,
        ) -> Self {
            __requires!(
                length <= capacity,
                "Vec::from_parts_in requires that length <= capacity",
            );
            Vec { buf: unsafe { RawVec::from_parts_in(ptr, capacity, alloc) }, len: length }
        }
        #[rustc_const_unstable(feature = "const_heap")]
        pub const fn into_raw_parts_with_allocator(self) -> (*mut T, usize, usize, A) {
            let (ptr, len, capacity, alloc) = self.into_parts_with_allocator();
            (ptr.as_ptr(), len, capacity, alloc)
        }
        #[rustc_const_unstable(feature = "const_heap")]
        pub const fn into_parts_with_allocator(self) -> (NonNull<T>, usize, usize, A) {
            let this = ManuallyDrop::new(self);
            let alloc = unsafe { ptr::read(&this.buf.alloc) };
            (this.buf.ptr(), this.len, this.capacity(), alloc)
        }
        #[inline]
        #[rustc_const_unstable(feature = "const_heap")]
        pub const fn allocator(&self) -> &A { &self.buf.alloc }

        #[inline]
        pub const fn len(&self) -> usize { self.len }
        #[inline]
        pub const fn is_empty(&self) -> bool { self.len == 0 }
        #[inline]
        pub const fn capacity(&self) -> usize { self.buf.capacity() }
        #[inline]
        #[rustc_const_unstable(feature = "const_heap")]
        #[badc_checked]
        pub const unsafe fn set_len(&mut self, new_len: usize) {
            __requires!(
                new_len <= self.capacity(),
                "Vec::set_len requires that new_len <= capacity()",
            );
            self.len = new_len;
        }

        #[inline]
        pub const fn as_ptr(&self) -> *const T { self.buf.as_ptr() }
        #[inline]
        pub const fn as_mut_ptr(&mut self) -> *mut T { self.buf.as_ptr() }
        #[unstable(feature = "vec_as_non_null")]
        #[inline]
        pub const fn as_non_null(&mut self) -> NonNull<T> { self.buf.ptr() }
        #[inline]
        pub const fn as_slice(&self) -> &[T] {
            unsafe { slice::from_raw_parts(self.buf.as_ptr(), self.len) }
        }
        #[inline]
        pub const fn as_mut_slice(&mut self) -> &mut [T] {
            unsafe { slice::from_raw_parts_mut(self.buf.as_ptr(), self.len) }
        }

        #[rustc_const_unstable(feature = "const_heap")]
        pub const fn spare_capacity_mut(&mut self) -> &mut [MaybeUninit<T>] {
            let room = self.capacity() - self.len;
            unsafe { slice::from_raw_parts_mut(self.buf.as_ptr().add(self.len).cast(), room) }
        }
        #[unstable(feature = "vec_split_at_spare")]
        pub fn split_at_spare_mut(&mut self) -> (&mut [T], &mut [MaybeUninit<T>]) {
            let (start, len, room) = (self.buf.as_ptr(), self.len, self.capacity() - self.len);
            unsafe {
                let spare = slice::from_raw_parts_mut(start.add(len).cast(), room);
                (slice::from_raw_parts_mut(start, len), spare)
            }
        }

        fn grow(&mut self, additional: usize, is_exact: bool) -> Result<(), TryReserveError> {
            if additional <= self.capacity() - self.len {
                return Ok(());
            }
            match self.len.checked_add(additional) {
                Some(needed) if size_of::<T>() != 0 => self.buf.resize(match is_exact {
                    true => needed,
                    false => alloc::__grown_capacity::<T>(self.capacity(), needed),
                }),
                _ => Err(TryReserveErrorKind::CapacityOverflow.into()),
            }
        }
        #[inline]
        pub fn reserve(&mut self, additional: usize) {
            if let Err(e) = self.grow(additional, false) {
                alloc::__reserve_failed(e);
            }
        }
        pub fn reserve_exact(&mut self, additional: usize) {
            if let Err(e) = self.grow(additional, true) {
                alloc::__reserve_failed(e);
            }
        }
        pub fn try_reserve(&mut self, additional: usize) -> Result<(), TryReserveError> {
            self.grow(additional, false)
        }
        pub fn try_reserve_exact(&mut self, additional: usize) -> Result<(), TryReserveError> {
            self.grow(additional, true)
        }
        #[unstable(feature = "vec_fallible_shrink")]
        pub fn try_shrink_to(&mut self, min_capacity: usize) -> Result<(), TryReserveError> {
            let cap = cmp::max(self.len, min_capacity);
            let is_less = size_of::<T>() != 0 && cap < self.capacity();
            if is_less { self.buf.resize(cap) } else { Ok(()) }
        }
        #[unstable(feature = "vec_fallible_shrink")]
        pub fn try_shrink_to_fit(&mut self) -> Result<(), TryReserveError> { self.try_shrink_to(0) }
        pub fn shrink_to(&mut self, min_capacity: usize) {
            if let Err(e) = self.try_shrink_to(min_capacity) {
                alloc::__reserve_failed(e);
            }
        }
        #[inline]
        pub fn shrink_to_fit(&mut self) {
            if self.len < self.capacity() {
                self.shrink_to(0);
            }
        }

        #[cold]
        #[inline(never)]
        fn grow_for_one(&mut self) { self.reserve(1); }

        #[inline]
        pub fn push(&mut self, value: T) {
            if self.len == self.capacity() {
                self.grow_for_one();
            }
            unsafe { self.buf.as_ptr().add(self.len).write(value) };
            self.len += 1;
        }
        #[inline]
        pub fn push_mut(&mut self, value: T) -> &mut T {
            self.push(value);
            unsafe { &mut *self.buf.as_ptr().add(self.len - 1) }
        }
        #[unstable(feature = "vec_push_within_capacity")]
        pub fn push_within_capacity(&mut self, value: T) -> Result<&mut T, T> {
            if self.len == self.capacity() { Err(value) } else { Ok(self.push_mut(value)) }
        }

        #[inline]
        pub fn pop(&mut self) -> Option<T> {
            if self.len == 0 {
                return None;
            }
            self.len -= 1;
            Some(unsafe { self.buf.as_ptr().add(self.len).read() })
        }
        pub fn pop_if(&mut self, predicate: impl FnOnce(&mut T) -> bool) -> Option<T> {
            if predicate(self.last_mut()?) { self.pop() } else { None }
        }
        #[unstable(feature = "vec_peek_mut")]
        pub fn peek_mut(&mut self) -> Option<PeekMut<'_, T, A>>
        where
            A: AllocatorNightly,
        {
            if self.is_empty() { None } else { Some(PeekMut { vec: self }) }
        }

        pub fn truncate(&mut self, len: usize) {
            if len < self.len {
                let rest = self.len - len;
                // An element whose destructor panics is not dropped again.
                self.len = len;
                unsafe {
                    let rest = ptr::slice_from_raw_parts_mut(self.buf.as_ptr().add(len), rest);
                    ptr::drop_in_place(rest);
                }
            }
        }
        pub fn clear(&mut self) { self.truncate(0); }

        #[track_caller]
        pub fn insert(&mut self, index: usize, element: T) { let _ = self.insert_mut(index, element); }
        #[track_caller]
        pub fn insert_mut(&mut self, index: usize, element: T) -> &mut T {
            let len = self.len;
            assert!(index <= len, "insertion index (is {index}) should be <= len (is {len})");
            self.reserve(1);
            self.len = len + 1;
            unsafe {
                let at = self.buf.as_ptr().add(index);
                ptr::copy(at, at.add(1), len - index);
                at.write(element);
                &mut *at
            }
        }
        #[track_caller]
        pub fn remove(&mut self, index: usize) -> T {
            let len = self.len;
            match self.take(index) {
                Some(element) => element,
                None => panic!("removal index (is {index}) should be < len (is {len})"),
            }
        }
        #[unstable(feature = "vec_try_remove")]
        pub fn try_remove(&mut self, index: usize) -> Option<T> { self.take(index) }
        fn take(&mut self, index: usize) -> Option<T> {
            if index >= self.len {
                return None;
            }
            self.len -= 1;
            unsafe {
                let at = self.buf.as_ptr().add(index);
                let element = at.read();
                ptr::copy(at.add(1), at, self.len - index);
                Some(element)
            }
        }
        pub fn swap_remove(&mut self, index: usize) -> T {
            let len = self.len;
            assert!(index < len, "swap_remove index (is {index}) should be < len (is {len})");
            self.len = len - 1;
            unsafe {
                let start = self.buf.as_ptr();
                let element = start.add(index).read();
                ptr::copy(start.add(len - 1), start.add(index), 1);
                element
            }
        }

        pub fn append(&mut self, other: &mut Self) {
            let count = mem::take(&mut other.len);
            self.reserve(count);
            unsafe {
                let end = self.buf.as_ptr().add(self.len);
                ptr::copy_nonoverlapping(other.buf.as_ptr(), end, count);
            }
            self.len += count;
        }
        #[track_caller]
        pub fn split_off(&mut self, at: usize) -> Self
        where
            A: Clone,
        {
            let len = self.len;
            assert!(at <= len, "`at` split index (is {at}) should be <= len (is {len})");
            let mut other = Vec::with_capacity_in(len - at, self.allocator().clone());
            self.len = at;
            other.len = len - at;
            unsafe {
                ptr::copy_nonoverlapping(self.buf.as_ptr().add(at), other.buf.as_ptr(), len - at);
            }
            other
        }
        pub fn resize_with<F: FnMut() -> T>(&mut self, new_len: usize, f: F) {
            match new_len.checked_sub(self.len) {
                Some(more) => self.extend(iter::repeat_with(f).take(more)),
                None => self.truncate(new_len),
            }
        }
        pub fn leak<'a>(self) -> &'a mut [T]
        where
            A: 'a,
        {
            let this = ManuallyDrop::new(self);
            unsafe { slice::from_raw_parts_mut(this.buf.as_ptr(), this.len) }
        }
        pub fn into_boxed_slice(mut self) -> Box<[T], A> {
            self.shrink_to_fit();
            let this = ManuallyDrop::new(self);
            let all = ptr::slice_from_raw_parts_mut(this.buf.as_ptr(), this.len);
            unsafe { Box::from_raw_in(all, ptr::read(&this.buf.alloc)) }
        }
        #[unstable(feature = "alloc_slice_into_array")]
        pub fn into_array<const N: usize>(self) -> Result<Box<[T; N], A>, Self> { self.try_into() }

        pub fn retain<F: FnMut(&T) -> bool>(&mut self, mut f: F) { self.retain_mut(|x| f(x)); }
        pub fn retain_mut<F: FnMut(&mut T) -> bool>(&mut self, mut f: F) {
            let len = mem::take(&mut self.len);
            let mut gap = Gap { vec: self, read: 0, write: 0, len };
            while gap.read < len {
                let current = unsafe { gap.vec.buf.as_ptr().add(gap.read) };
                if f(unsafe { &mut *current }) {
                    unsafe { gap.keep() };
                } else {
                    gap.read += 1;
                    unsafe { ptr::drop_in_place(current) };
                }
            }
        }
        pub fn dedup_by<F: FnMut(&mut T, &mut T) -> bool>(&mut self, mut same_bucket: F) {
            if self.len < 2 {
                return;
            }
            let len = mem::take(&mut self.len);
            let mut gap = Gap { vec: self, read: 1, write: 1, len };
            while gap.read < len {
                let start = gap.vec.buf.as_ptr();
                let (current, last) = unsafe { (start.add(gap.read), start.add(gap.write - 1)) };
                if same_bucket(unsafe { &mut *current }, unsafe { &mut *last }) {
                    gap.read += 1;
                    unsafe { ptr::drop_in_place(current) };
                } else {
                    unsafe { gap.keep() };
                }
            }
        }
        pub fn dedup_by_key<F: FnMut(&mut T) -> K, K: PartialEq>(&mut self, mut key: F) {
            self.dedup_by(|a, b| key(a) == key(b));
        }

        pub fn drain<R: RangeBounds<usize>>(&mut self, range: R) -> Drain<'_, T, A>
        where
            A: AllocatorNightly,
        {
            let Range { start, end } = slice::range(range, ..self.len);
            let tail_len = self.len - end;
            // The rest is not a part of the vector if the iterator is leaked.
            self.len = start;
            let iter = unsafe { slice::from_raw_parts(self.buf.as_ptr().add(start), end - start) };
            Drain { tail_start: end, tail_len, iter: iter.iter(), vec: NonNull::from(self) }
        }
        pub fn splice<R, I>(&mut self, range: R, replace_with: I) -> Splice<'_, I::IntoIter, A>
        where
            A: AllocatorNightly,
            R: RangeBounds<usize>,
            I: IntoIterator<Item = T>,
        {
            Splice { drain: self.drain(range), replace_with: replace_with.into_iter() }
        }
        #[track_caller]
        pub fn extract_if<F, R>(&mut self, range: R, filter: F) -> ExtractIf<'_, T, F, A>
        where
            A: AllocatorNightly,
            F: FnMut(&mut T) -> bool,
            R: RangeBounds<usize>,
        {
            let old_len = self.len;
            let Range { start, end } = slice::range(range, ..old_len);
            self.len = 0;
            ExtractIf { vec: self, idx: start, end, del: 0, old_len, pred: filter }
        }
    }

    impl<T: Clone, A: Allocator> Vec<T, A> {
        pub fn resize(&mut self, new_len: usize, value: T) {
            let Some(more) = new_len.checked_sub(self.len) else {
                return self.truncate(new_len);
            };
            self.reserve(more);
            if more > 0 && mem::__clones_trivially::<T>() {
                unsafe {
                    let end = self.buf.as_ptr().add(self.len);
                    end.write(value);
                    ptr::__repeat(end, 1, more);
                }
                self.len = new_len;
                return;
            }
            for _ in 1..more {
                self.push(value.clone());
            }
            if more > 0 {
                self.push(value);
            }
        }
        #[inline]
        pub fn extend_from_slice(&mut self, other: &[T]) {
            self.reserve(other.len());
            if mem::__clones_trivially::<T>() {
                unsafe {
                    let end = self.buf.as_ptr().add(self.len);
                    ptr::copy_nonoverlapping(other.as_ptr(), end, other.len());
                }
                self.len += other.len();
                return;
            }
            for element in other {
                self.push(element.clone());
            }
        }
        pub fn extend_from_within<R: RangeBounds<usize>>(&mut self, src: R) {
            let range = slice::range(src, ..self.len);
            self.reserve(range.len());
            for i in range {
                let element = self[i].clone();
                self.push(element);
            }
        }
    }

    impl<T: PartialEq, A: Allocator> Vec<T, A> {
        pub fn dedup(&mut self) { self.dedup_by(|a, b| a == b); }
    }

    impl<T, const N: usize, A: Allocator> Vec<[T; N], A> {
        pub fn into_flattened(self) -> Vec<T, A> {
            let (ptr, len, cap, alloc) = self.into_parts_with_allocator();
            let (len, cap) = if size_of::<T>() == 0 {
                let len = len.checked_mul(N);
                (len.expect("the product of vec len and N shouldn't overflow"), usize::MAX)
            } else {
                (len * N, cap * N)
            };
            unsafe { Vec::from_parts_in(ptr.cast(), len, cap, alloc) }
        }
    }

    /// A vector from which elements are removed. Those before `write` stay, and those from `read`
    /// on are still to be looked at. When this is dropped, also by a panic, the gap between them
    /// is closed.
    struct Gap<'a, T, A: Allocator> {
        vec: &'a mut Vec<T, A>,
        read: usize,
        write: usize,
        len: usize,
    }
    impl<T, A: Allocator> Gap<'_, T, A> {
        /// Keeps the next element.
        #[inline]
        unsafe fn keep(&mut self) {
            if self.read != self.write {
                let start = self.vec.buf.as_ptr();
                unsafe { ptr::copy_nonoverlapping(start.add(self.read), start.add(self.write), 1) };
            }
            self.read += 1;
            self.write += 1;
        }
    }
    impl<T, A: Allocator> Drop for Gap<'_, T, A> {
        fn drop(&mut self) {
            let rest = self.len - self.read;
            if self.read != self.write {
                let start = self.vec.buf.as_ptr();
                unsafe { ptr::copy(start.add(self.read), start.add(self.write), rest) };
            }
            self.vec.len = self.write + rest;
        }
    }

    unsafe impl<#[may_dangle] T, A: Allocator> Drop for Vec<T, A> {
        fn drop(&mut self) {
            unsafe { ptr::drop_in_place(self.as_mut_slice()) };
        }
    }

    impl<T: Clone, A: Allocator + Clone> Clone for Vec<T, A> {
        fn clone(&self) -> Self { self.to_vec_in(self.allocator().clone()) }
        fn clone_from(&mut self, source: &Self) {
            self.truncate(source.len);
            let (both, more) = source.split_at(self.len);
            self.clone_from_slice(both);
            self.extend_from_slice(more);
        }
    }
    const impl<T> Default for Vec<T> {
        fn default() -> Vec<T> { Vec::new() }
    }
    impl<T: fmt::Debug, A: Allocator> fmt::Debug for Vec<T, A> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { fmt::Debug::fmt(&**self, f) }
    }

    unsafe impl<T, A: Allocator> DerefPure for Vec<T, A> {}
    impl<T, A: Allocator> Deref for Vec<T, A> {
        type Target = [T];
        #[inline]
        fn deref(&self) -> &[T] { self.as_slice() }
    }
    impl<T, A: Allocator> DerefMut for Vec<T, A> {
        #[inline]
        fn deref_mut(&mut self) -> &mut [T] { self.as_mut_slice() }
    }
    impl<T, A: Allocator> AsRef<Vec<T, A>> for Vec<T, A> {
        fn as_ref(&self) -> &Vec<T, A> { self }
    }
    impl<T, A: Allocator> AsMut<Vec<T, A>> for Vec<T, A> {
        fn as_mut(&mut self) -> &mut Vec<T, A> { self }
    }

    impl<T, A: Allocator> Extend<T> for Vec<T, A> {
        #[inline]
        fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) {
            let mut iter = iter.into_iter();
            while let Some(element) = iter.next() {
                if self.len == self.capacity() {
                    self.reserve(iter.size_hint().0.saturating_add(1));
                }
                unsafe { self.buf.as_ptr().add(self.len).write(element) };
                self.len += 1;
            }
        }
        #[unstable(feature = "extend_one")]
        fn extend_one(&mut self, item: T) { self.push(item); }
        #[unstable(feature = "extend_one")]
        fn extend_reserve(&mut self, additional: usize) { self.reserve(additional); }
    }
    impl<'a, T: Copy, A: Allocator> Extend<&'a T> for Vec<T, A> {
        #[inline]
        fn extend<I: IntoIterator<Item = &'a T>>(&mut self, iter: I) {
            self.extend(iter.into_iter().copied());
        }
        #[unstable(feature = "extend_one")]
        fn extend_one(&mut self, item: &'a T) { self.push(*item); }
        #[unstable(feature = "extend_one")]
        fn extend_reserve(&mut self, additional: usize) { self.reserve(additional); }
    }
    impl<T> FromIterator<T> for Vec<T> {
        #[inline]
        fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Vec<T> {
            iter.into_iter().into_vec()
        }
    }

    /// How a vector collects the items.
    trait IntoVec: Iterator {
        fn into_vec(self) -> Vec<Self::Item>;
    }
    impl<I: Iterator> IntoVec for I {
        #[inline]
        default fn into_vec(self) -> Vec<I::Item> { collect(self) }
    }
    impl<I: InPlace> IntoVec for I {
        #[inline]
        fn into_vec(self) -> Vec<I::Item> {
            let (item, element) = (size_of::<I::Item>(), size_of::<I::Element>());
            let fits = item != 0 && item <= element && align_of::<I::Item>() == align_of::<I::Element>();
            if fits { collect_in_place(self) } else { collect(self) }
        }
    }

    #[inline]
    fn collect<I: Iterator>(iter: I) -> Vec<I::Item> {
        let mut all = Vec::new();
        // Of an exact number, no part is allocated twice.
        if let (least, Some(most)) = iter.size_hint()
            && least == most
        {
            all.reserve_exact(least);
        }
        all.extend(iter);
        all
    }

    /// Collects the items in the memory of the elements of which the iterator makes them. An
    /// item has the alignment of an element, and at most its size.
    fn collect_in_place<I: InPlace>(mut iter: I) -> Vec<I::Item> {
        let source = iter.source();
        let at = source.buf.as_ptr().cast::<I::Item>();
        let bytes = source.buf.capacity() * size_of::<I::Element>();
        let mut items = unsafe { mem::__Written::at(at) };
        while let Some(item) = iter.next() {
            // The iterator has read at least one more element than there are items before.
            unsafe { items.push(item) };
        }
        // Drops the elements that are left, before the buffer leaves the iterator.
        let source = iter.source();
        let rest = ptr::from_mut(source.as_mut_slice());
        (source.start, source.end) = (0, 0);
        unsafe { ptr::drop_in_place(rest) };
        let len = items.keep();
        mem::forget(mem::replace(&mut source.buf, RawVec::new()));

        let (size, align) = (size_of::<I::Item>(), align_of::<I::Item>());
        let (capacity, mut buf) = (bytes / size, at);
        if bytes % size != 0 {
            let used = capacity * size;
            unsafe {
                let layout = Layout::from_size_align_unchecked(bytes, align);
                buf = alloc::realloc(at.cast(), layout, used).cast();
                if buf.is_null() {
                    alloc::handle_alloc_error(Layout::from_size_align_unchecked(used, align));
                }
            }
        }
        let buf = unsafe { RawVec::from_parts(NonNull::new_unchecked(buf), capacity) };
        Vec { buf, len }
    }
    impl<T> FromIterator<T> for Box<[T]> {
        fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Box<[T]> {
            Vec::from_iter(iter).into_boxed_slice()
        }
    }

    impl From<&str> for Vec<u8> {
        fn from(s: &str) -> Vec<u8> { s.as_bytes().into() }
    }
    impl From<String> for Vec<u8> {
        fn from(s: String) -> Vec<u8> { s.into_bytes() }
    }
    impl<T: Clone> From<&[T]> for Vec<T> {
        fn from(s: &[T]) -> Vec<T> { s.to_vec() }
    }
    impl<T: Clone> From<&mut [T]> for Vec<T> {
        fn from(s: &mut [T]) -> Vec<T> { s.to_vec() }
    }
    impl<T, const N: usize> From<[T; N]> for Vec<T> {
        fn from(elems: [T; N]) -> Vec<T> {
            let elems = ManuallyDrop::new(elems);
            let mut all = Vec::with_capacity(N);
            unsafe { ptr::copy_nonoverlapping(elems.as_ptr(), all.as_mut_ptr(), N) };
            all.len = N;
            all
        }
    }
    impl<T, A: Allocator, const N: usize> TryFrom<Vec<T, A>> for [T; N] {
        type Error = Vec<T, A>;
        fn try_from(mut vec: Vec<T, A>) -> Result<[T; N], Vec<T, A>> {
            if vec.len != N {
                return Err(vec);
            }
            vec.len = 0;
            Ok(unsafe { vec.buf.as_ptr().cast::<[T; N]>().read() })
        }
    }

    impl<T, A: Allocator> IntoIterator for Vec<T, A> {
        type Item = T;
        type IntoIter = IntoIter<T, A>;
        #[inline]
        fn into_iter(self) -> IntoIter<T, A> {
            let this = ManuallyDrop::new(self);
            IntoIter { buf: unsafe { ptr::read(&this.buf) }, start: 0, end: this.len }
        }
    }
    impl<'a, T, A: Allocator> IntoIterator for &'a Vec<T, A> {
        type Item = &'a T;
        type IntoIter = slice::Iter<'a, T>;
        #[inline]
        fn into_iter(self) -> slice::Iter<'a, T> { self.iter() }
    }
    impl<'a, T, A: Allocator> IntoIterator for &'a mut Vec<T, A> {
        type Item = &'a mut T;
        type IntoIter = slice::IterMut<'a, T>;
        #[inline]
        fn into_iter(self) -> slice::IterMut<'a, T> { self.iter_mut() }
    }

    /// The buffer of a vector, of which the elements from `start` to `end` are left.
    pub struct IntoIter<T, #[unstable(feature = "allocator_ext")] A: Allocator = Global> {
        buf: RawVec<T, A>,
        start: usize,
        end: usize,
    }
    impl<T, A: Allocator> IntoIter<T, A> {
        #[unstable(feature = "allocator_ext")]
        #[inline]
        pub fn allocator(&self) -> &A { &self.buf.alloc }
        pub fn as_slice(&self) -> &[T] {
            let len = self.end - self.start;
            unsafe { slice::from_raw_parts(self.buf.as_ptr().add(self.start), len) }
        }
        pub fn as_mut_slice(&mut self) -> &mut [T] {
            let len = self.end - self.start;
            unsafe { slice::from_raw_parts_mut(self.buf.as_ptr().add(self.start), len) }
        }
    }
    impl<T, A: Allocator> Iterator for IntoIter<T, A> {
        type Item = T;
        #[inline]
        fn next(&mut self) -> Option<T> {
            if self.start == self.end {
                return None;
            }
            self.start += 1;
            Some(unsafe { self.buf.as_ptr().add(self.start - 1).read() })
        }
        #[inline]
        fn size_hint(&self) -> (usize, Option<usize>) {
            let len = self.end - self.start;
            (len, Some(len))
        }
        fn count(self) -> usize { self.len() }
        fn advance_by(&mut self, n: usize) -> Result<(), NonZero<usize>> {
            let there = n.min(self.len());
            let gone = ptr::from_mut(&mut self.as_mut_slice()[..there]);
            self.start += there;
            unsafe { gone.drop_in_place() };
            remaining(n - there)
        }
    }
    impl<T, A: Allocator> DoubleEndedIterator for IntoIter<T, A> {
        #[inline]
        fn next_back(&mut self) -> Option<T> {
            if self.start == self.end {
                return None;
            }
            self.end -= 1;
            Some(unsafe { self.buf.as_ptr().add(self.end).read() })
        }
        fn advance_back_by(&mut self, n: usize) -> Result<(), NonZero<usize>> {
            let there = n.min(self.len());
            let kept = self.len() - there;
            let gone = ptr::from_mut(&mut self.as_mut_slice()[kept..]);
            self.end -= there;
            unsafe { gone.drop_in_place() };
            remaining(n - there)
        }
    }
    impl<T, A: Allocator> ExactSizeIterator for IntoIter<T, A> {}
    impl<T, A: Allocator> FusedIterator for IntoIter<T, A> {}
    unsafe impl<T, A: Allocator> TrustedLen for IntoIter<T, A> {}
    unsafe impl<T> InPlace for IntoIter<T> {
        type Element = T;
        #[inline]
        fn source(&mut self) -> &mut IntoIter<T> { self }
    }
    unsafe impl<#[may_dangle] T, A: Allocator> Drop for IntoIter<T, A> {
        fn drop(&mut self) {
            unsafe { ptr::drop_in_place(self.as_mut_slice()) };
        }
    }
    impl<T, A: Allocator> AsRef<[T]> for IntoIter<T, A> {
        fn as_ref(&self) -> &[T] { self.as_slice() }
    }
    impl<T: Clone, A: Allocator + Clone> Clone for IntoIter<T, A> {
        fn clone(&self) -> Self {
            self.as_slice().to_vec_in(self.allocator().clone()).into_iter()
        }
    }
    impl<T, A: Allocator + Default> Default for IntoIter<T, A> {
        fn default() -> Self { Vec::new_in(A::default()).into_iter() }
    }
    impl<T: fmt::Debug, A: Allocator> fmt::Debug for IntoIter<T, A> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("IntoIter").field(&self.as_slice()).finish()
        }
    }

    /// The elements of a range that leave a vector. The elements after them follow the rest when
    /// this is dropped.
    pub struct Drain<'a, T, #[unstable(feature = "allocator_ext")] A: Allocator + 'a = Global> {
        tail_start: usize,
        tail_len: usize,
        iter: slice::Iter<'a, T>,
        vec: NonNull<Vec<T, A>>,
    }
    unsafe impl<T: Send, A: Allocator + Send> Send for Drain<'_, T, A> {}
    unsafe impl<T: Sync, A: Allocator + Sync> Sync for Drain<'_, T, A> {}
    impl<'a, T, A: Allocator> Drain<'a, T, A> {
        pub fn as_slice(&self) -> &[T] { self.iter.as_slice() }
        #[unstable(feature = "allocator_ext")]
        pub fn allocator(&self) -> &A { unsafe { self.vec.as_ref() }.allocator() }

        /// Leaves the elements that are left in the vector.
        #[unstable(feature = "drain_keep_rest")]
        pub fn keep_rest(self) {
            let mut this = ManuallyDrop::new(self);
            let (rest, count) = (this.iter.as_slice().as_ptr(), this.iter.len());
            unsafe {
                let vec = this.vec.as_mut();
                let start = vec.buf.as_ptr().add(vec.len);
                ptr::copy(rest, start, count);
                ptr::copy(vec.buf.as_ptr().add(this.tail_start), start.add(count), this.tail_len);
                vec.len += count + this.tail_len;
            }
        }

        /// Fills the hole before the tail with elements of `from`. Returns whether it is full.
        unsafe fn fill<I: Iterator<Item = T>>(&mut self, from: &mut I) -> bool {
            let vec = unsafe { self.vec.as_mut() };
            while vec.len < self.tail_start {
                let Some(element) = from.next() else {
                    return false;
                };
                vec.push(element);
            }
            true
        }
        /// Makes the hole before the tail larger.
        unsafe fn move_tail(&mut self, additional: usize) {
            let vec = unsafe { self.vec.as_mut() };
            // The buffer grows as if all of it had values.
            let len = mem::replace(&mut vec.len, self.tail_start + self.tail_len);
            vec.reserve(additional);
            vec.len = len;
            unsafe {
                let tail = vec.buf.as_ptr().add(self.tail_start);
                ptr::copy(tail, tail.add(additional), self.tail_len);
            }
            self.tail_start += additional;
        }
    }
    impl<T, A: Allocator> Iterator for Drain<'_, T, A> {
        type Item = T;
        #[inline]
        fn next(&mut self) -> Option<T> { self.iter.next().map(|x| unsafe { ptr::read(x) }) }
        #[inline]
        fn size_hint(&self) -> (usize, Option<usize>) { self.iter.size_hint() }
    }
    impl<T, A: Allocator> DoubleEndedIterator for Drain<'_, T, A> {
        #[inline]
        fn next_back(&mut self) -> Option<T> {
            self.iter.next_back().map(|x| unsafe { ptr::read(x) })
        }
    }
    impl<T, A: Allocator> ExactSizeIterator for Drain<'_, T, A> {}
    impl<T, A: Allocator> FusedIterator for Drain<'_, T, A> {}
    unsafe impl<T, A: Allocator> TrustedLen for Drain<'_, T, A> {}
    impl<T, A: Allocator> Drop for Drain<'_, T, A> {
        fn drop(&mut self) {
            /// Moves the tail, also if a destructor panics.
            struct Tail<'r, 'a, T, A: Allocator>(&'r mut Drain<'a, T, A>);
            impl<T, A: Allocator> Drop for Tail<'_, '_, T, A> {
                fn drop(&mut self) {
                    unsafe {
                        let vec = self.0.vec.as_mut();
                        let (from, to) = (self.0.tail_start, vec.len);
                        if from != to {
                            let start = vec.buf.as_ptr();
                            ptr::copy(start.add(from), start.add(to), self.0.tail_len);
                        }
                        vec.len += self.0.tail_len;
                    }
                }
            }
            let rest = mem::take(&mut self.iter);
            let _tail = Tail(self);
            let rest = rest.as_slice();
            unsafe {
                let rest = ptr::slice_from_raw_parts_mut(rest.as_ptr().cast_mut(), rest.len());
                ptr::drop_in_place(rest);
            }
        }
    }
    impl<T, A: Allocator> AsRef<[T]> for Drain<'_, T, A> {
        fn as_ref(&self) -> &[T] { self.as_slice() }
    }
    impl<T: fmt::Debug, A: Allocator> fmt::Debug for Drain<'_, T, A> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("Drain").field(&self.iter.as_slice()).finish()
        }
    }

    /// The elements of a range that leave a vector. Others take their place when this is dropped.
    #[derive(Debug)]
    pub struct Splice<
        'a,
        I: Iterator + 'a,
        #[unstable(feature = "allocator_ext")] A: Allocator + 'a = Global,
    > {
        drain: Drain<'a, I::Item, A>,
        replace_with: I,
    }
    impl<I: Iterator, A: Allocator> Iterator for Splice<'_, I, A> {
        type Item = I::Item;
        fn next(&mut self) -> Option<I::Item> { self.drain.next() }
        fn size_hint(&self) -> (usize, Option<usize>) { self.drain.size_hint() }
    }
    impl<I: Iterator, A: Allocator> DoubleEndedIterator for Splice<'_, I, A> {
        fn next_back(&mut self) -> Option<I::Item> { self.drain.next_back() }
    }
    impl<I: Iterator, A: Allocator> ExactSizeIterator for Splice<'_, I, A> {}
    impl<I: Iterator, A: Allocator> Drop for Splice<'_, I, A> {
        fn drop(&mut self) {
            self.drain.by_ref().for_each(drop);
            // The iterator of the drain does not point to what comes into the hole.
            self.drain.iter = Default::default();
            unsafe {
                if self.drain.tail_len == 0 {
                    self.drain.vec.as_mut().extend(self.replace_with.by_ref());
                    return;
                }
                if !self.drain.fill(&mut self.replace_with) {
                    return;
                }
                let least = self.replace_with.size_hint().0;
                if least > 0 {
                    self.drain.move_tail(least);
                    if !self.drain.fill(&mut self.replace_with) {
                        return;
                    }
                }
                let mut rest = self.replace_with.by_ref().collect::<Vec<_>>().into_iter();
                if rest.len() > 0 {
                    self.drain.move_tail(rest.len());
                    self.drain.fill(&mut rest);
                }
            }
        }
    }

    /// The elements of a range for which `pred` holds. They leave the vector as they are taken.
    pub struct ExtractIf<'a, T, F, #[unstable(feature = "allocator_ext")] A: Allocator = Global> {
        vec: &'a mut Vec<T, A>,
        /// The next element to look at, and the end of the range.
        idx: usize,
        end: usize,
        /// The number of elements that left.
        del: usize,
        old_len: usize,
        pred: F,
    }
    impl<T, F, A: Allocator> ExtractIf<'_, T, F, A> {
        #[unstable(feature = "allocator_ext")]
        pub fn allocator(&self) -> &A { self.vec.allocator() }
    }
    impl<T, F: FnMut(&mut T) -> bool, A: Allocator> Iterator for ExtractIf<'_, T, F, A> {
        type Item = T;
        fn next(&mut self) -> Option<T> {
            while self.idx < self.end {
                let current = unsafe { self.vec.buf.as_ptr().add(self.idx) };
                let leaves = (self.pred)(unsafe { &mut *current });
                self.idx += 1;
                if leaves {
                    self.del += 1;
                    return Some(unsafe { current.read() });
                }
                if self.del > 0 {
                    unsafe { ptr::copy_nonoverlapping(current, current.sub(self.del), 1) };
                }
            }
            None
        }
        fn size_hint(&self) -> (usize, Option<usize>) { (0, Some(self.end - self.idx)) }
    }
    impl<T, F, A: Allocator> Drop for ExtractIf<'_, T, F, A> {
        fn drop(&mut self) {
            if self.del > 0 {
                unsafe {
                    let rest = self.vec.buf.as_ptr().add(self.idx);
                    ptr::copy(rest, rest.sub(self.del), self.old_len - self.idx);
                }
            }
            self.vec.len = self.old_len - self.del;
        }
    }
    impl<T: fmt::Debug, F, A: Allocator> fmt::Debug for ExtractIf<'_, T, F, A> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let part = |from: usize, to: usize| unsafe {
                slice::from_raw_parts(self.vec.buf.as_ptr().add(from), to - from)
            };
            f.debug_struct("ExtractIf")
                .field("retained", &part(0, self.idx - self.del))
                .field("remainder", &part(self.idx, self.end))
                .field("skipped_tail", &part(self.end, self.old_len))
                .finish_non_exhaustive()
        }
    }

    /// The last element of a vector, which can be taken.
    #[unstable(feature = "vec_peek_mut")]
    pub struct PeekMut<'a, T, #[unstable(feature = "allocator_ext")] A: Allocator = Global> {
        vec: &'a mut Vec<T, A>,
    }
    impl<T, A: Allocator> PeekMut<'_, T, A> {
        pub fn pop(this: Self) -> T { unsafe { this.vec.pop().unwrap_unchecked() } }
    }
    impl<T, A: Allocator> Deref for PeekMut<'_, T, A> {
        type Target = T;
        fn deref(&self) -> &T { &self.vec[self.vec.len - 1] }
    }
    impl<T, A: Allocator> DerefMut for PeekMut<'_, T, A> {
        fn deref_mut(&mut self) -> &mut T {
            let last = self.vec.len - 1;
            &mut self.vec[last]
        }
    }
    impl<T: fmt::Debug, A: Allocator> fmt::Debug for PeekMut<'_, T, A> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("PeekMut").field(&**self).finish()
        }
    }
}
