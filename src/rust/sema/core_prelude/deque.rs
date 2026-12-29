pub mod __deque {
    use crate::__raw_vec::RawVec;
    use crate::__try_reserve::{TryReserveError, TryReserveErrorKind};
    use crate::cmp::{Ord, Ordering, PartialEq, PartialOrd, max, min};
    use crate::iter::{
        DoubleEndedIterator, ExactSizeIterator, Extend, FromIterator, FusedIterator,
        IntoIterator, Iterator,
    };
    use crate::ops::{Range, RangeBounds};
    use crate::option::Option;
    use crate::ptr;
    use crate::result::Result;
    use crate::slice::{Iter as SliceIter, IterMut as SliceIterMut};
    use crate::vec::Vec;

    /// A ring buffer: element `i` is at position `head + i` modulo the capacity of `buf`.
    #[badc_allocator_parameter]
    pub struct VecDeque<T> {
        buf: RawVec<T>,
        head: usize,
        len: usize,
    }

    struct DropSlice<T>(*mut [T]);

    impl<T> crate::ops::Drop for DropSlice<T> {
        fn drop(&mut self) {
            unsafe { ptr::drop_in_place(self.0) };
        }
    }

    /// Drops two slices, the second one also if a destructor in the first one panics.
    unsafe fn drop_slices<T>((first, second): (*mut [T], *mut [T])) {
        let _second = DropSlice(second);
        unsafe { ptr::drop_in_place(first) };
    }

    impl<T> VecDeque<T> {
        pub const fn new() -> VecDeque<T> {
            VecDeque { buf: RawVec::new(), head: 0, len: 0 }
        }

        pub fn with_capacity(capacity: usize) -> VecDeque<T> {
            VecDeque { buf: RawVec::with_capacity(capacity), head: 0, len: 0 }
        }

        pub fn len(&self) -> usize { self.len }
        pub fn is_empty(&self) -> bool { self.len == 0 }
        pub fn capacity(&self) -> usize { self.buf.capacity() }

        fn ptr(&self) -> *mut T {
            self.buf.as_ptr()
        }

        /// The position `n` elements after position `at`; both are at most the capacity.
        fn wrap_add(&self, at: usize, n: usize) -> usize {
            let (sum, cap) = (at.wrapping_add(n), self.capacity());
            if sum >= cap { sum - cap } else { sum }
        }

        fn wrap_sub(&self, at: usize, n: usize) -> usize {
            self.wrap_add(at, self.capacity() - n)
        }

        fn position(&self, index: usize) -> usize {
            self.wrap_add(self.head, index)
        }

        unsafe fn slot(&self, index: usize) -> *mut T {
            unsafe { self.ptr().add(self.position(index)) }
        }

        /// The elements of `range` as two slices of the buffer, the second one at its start.
        fn parts(&self, range: Range<usize>) -> (*mut [T], *mut [T]) {
            let (at, len) = (self.position(range.start), range.end - range.start);
            let first = min(len, self.capacity() - at);
            let p = self.ptr();
            (
                ptr::slice_from_raw_parts_mut(unsafe { p.add(at) }, first),
                ptr::slice_from_raw_parts_mut(p, len - first),
            )
        }

        /// Copies `len` elements from position `src` to position `dst`; the ranges may
        /// overlap and wrap around the end of the buffer.
        unsafe fn wrap_copy(&mut self, src: usize, dst: usize, len: usize) {
            if crate::mem::size_of::<T>() == 0 || src == dst {
                return;
            }
            let (cap, p) = (self.capacity(), self.ptr());
            let backward = self.wrap_sub(dst, src) < len;
            let mut done: usize = 0;
            while done < len {
                let left = len - done;
                let (s, d, n) = if backward {
                    let s_end = self.wrap_add(src, left - 1) + 1;
                    let d_end = self.wrap_add(dst, left - 1) + 1;
                    let n = min(left, min(s_end, d_end));
                    (s_end - n, d_end - n, n)
                } else {
                    let (s, d) = (self.wrap_add(src, done), self.wrap_add(dst, done));
                    (s, d, min(left, cap - max(s, d)))
                };
                unsafe { ptr::copy(p.add(s) as *const T, p.add(d), n) };
                done += n;
            }
        }

        fn try_grow(&mut self, additional: usize, exact: bool) -> Result<(), TryReserveError> {
            let old = self.capacity();
            if additional <= old - self.len {
                return Result::Ok(());
            }
            let Option::Some(needed) = self.len.checked_add(additional) else {
                return Result::Err(TryReserveErrorKind::CapacityOverflow.into());
            };
            let cap = if exact {
                needed
            } else {
                crate::alloc::__grown_capacity::<T>(old, needed)
            };
            self.buf.resize(cap)?;
            if self.head > old - self.len {
                // The elements wrap around the old end: move the shorter part.
                let (cap, p) = (self.capacity(), self.ptr());
                let head_len = old - self.head;
                let tail_len = self.len - head_len;
                if head_len > tail_len && cap - old >= tail_len {
                    unsafe { ptr::copy_nonoverlapping(p as *const T, p.add(old), tail_len) };
                } else {
                    let head = cap - head_len;
                    unsafe { ptr::copy(p.add(self.head) as *const T, p.add(head), head_len) };
                    self.head = head;
                }
            }
            Result::Ok(())
        }

        pub fn reserve(&mut self, additional: usize) {
            if let Result::Err(e) = self.try_grow(additional, false) {
                crate::alloc::__reserve_failed(e);
            }
        }

        pub fn reserve_exact(&mut self, additional: usize) {
            if let Result::Err(e) = self.try_grow(additional, true) {
                crate::alloc::__reserve_failed(e);
            }
        }

        pub fn try_reserve(&mut self, additional: usize) -> Result<(), TryReserveError> {
            self.try_grow(additional, false)
        }

        pub fn try_reserve_exact(&mut self, additional: usize) -> Result<(), TryReserveError> {
            self.try_grow(additional, true)
        }

        pub fn shrink_to_fit(&mut self) {
            self.shrink_to(0);
        }

        pub fn shrink_to(&mut self, min_capacity: usize) {
            let cap = max(min_capacity, self.len);
            if crate::mem::size_of::<T>() == 0 || self.capacity() <= cap {
                return;
            }
            self.make_contiguous();
            let (p, head) = (self.ptr(), self.head);
            unsafe { ptr::copy(p.add(head) as *const T, p, self.len) };
            self.head = 0;
            if let Result::Err(e) = self.buf.resize(cap) {
                crate::alloc::__reserve_failed(e);
            }
        }

        pub fn truncate(&mut self, len: usize) {
            if len < self.len {
                let dropped = self.parts(len..self.len);
                self.len = len;
                unsafe { drop_slices(dropped) };
            }
        }

        pub fn retain_back(&mut self, len: usize) {
            if len < self.len {
                let n = self.len - len;
                let dropped = self.parts(0..n);
                self.head = self.position(n);
                self.len = len;
                unsafe { drop_slices(dropped) };
            }
        }

        pub fn clear(&mut self) {
            self.truncate(0);
            self.head = 0;
        }

        pub fn resize(&mut self, new_len: usize, value: T)
        where
            T: crate::clone::Clone,
        {
            if new_len > self.len {
                self.extend(crate::iter::repeat_n(value, new_len - self.len));
            } else {
                self.truncate(new_len);
            }
        }

        pub fn resize_with(&mut self, new_len: usize, generator: impl FnMut() -> T) {
            if new_len > self.len {
                let n = new_len - self.len;
                self.extend(crate::iter::repeat_with(generator).take(n));
            } else {
                self.truncate(new_len);
            }
        }

        pub fn push_back(&mut self, value: T) {
            let _ = self.push_back_mut(value);
        }

        pub fn push_back_mut(&mut self, value: T) -> &mut T {
            self.reserve(1);
            unsafe {
                let p = self.slot(self.len);
                self.len += 1;
                ptr::write(p, value);
                &mut *p
            }
        }

        pub fn push_front(&mut self, value: T) {
            let _ = self.push_front_mut(value);
        }

        pub fn push_front_mut(&mut self, value: T) -> &mut T {
            self.reserve(1);
            self.head = self.wrap_sub(self.head, 1);
            self.len += 1;
            unsafe {
                let p = self.slot(0);
                ptr::write(p, value);
                &mut *p
            }
        }

        pub fn pop_front(&mut self) -> Option<T> {
            if self.len == 0 {
                return Option::None;
            }
            let p = unsafe { self.slot(0) };
            self.head = self.position(1);
            self.len -= 1;
            Option::Some(unsafe { ptr::read(p) })
        }

        pub fn pop_back(&mut self) -> Option<T> {
            if self.len == 0 {
                return Option::None;
            }
            self.len -= 1;
            Option::Some(unsafe { ptr::read(self.slot(self.len)) })
        }

        pub fn pop_front_if(&mut self, predicate: impl FnOnce(&mut T) -> bool) -> Option<T> {
            let first = self.front_mut()?;
            if predicate(first) { self.pop_front() } else { Option::None }
        }

        pub fn pop_back_if(&mut self, predicate: impl FnOnce(&mut T) -> bool) -> Option<T> {
            let last = self.back_mut()?;
            if predicate(last) { self.pop_back() } else { Option::None }
        }

        pub fn insert(&mut self, index: usize, value: T) {
            let _ = self.insert_mut(index, value);
        }

        pub fn insert_mut(&mut self, index: usize, value: T) -> &mut T {
            assert!(index <= self.len, "index out of bounds");
            self.reserve(1);
            let after = self.len - index;
            unsafe {
                if after < index {
                    self.wrap_copy(self.position(index), self.position(index + 1), after);
                } else {
                    let head = self.wrap_sub(self.head, 1);
                    self.wrap_copy(self.head, head, index);
                    self.head = head;
                }
                self.len += 1;
                let p = self.slot(index);
                ptr::write(p, value);
                &mut *p
            }
        }

        pub fn remove(&mut self, index: usize) -> Option<T> {
            if index >= self.len {
                return Option::None;
            }
            unsafe {
                let value = ptr::read(self.slot(index));
                let after = self.len - index - 1;
                if after < index {
                    self.wrap_copy(self.position(index + 1), self.position(index), after);
                } else {
                    let head = self.position(1);
                    self.wrap_copy(self.head, head, index);
                    self.head = head;
                }
                self.len -= 1;
                Option::Some(value)
            }
        }

        pub fn swap_remove_front(&mut self, index: usize) -> Option<T> {
            if index >= self.len {
                return Option::None;
            }
            self.swap(index, 0);
            self.pop_front()
        }

        pub fn swap_remove_back(&mut self, index: usize) -> Option<T> {
            if index >= self.len {
                return Option::None;
            }
            self.swap(index, self.len - 1);
            self.pop_back()
        }

        pub fn get(&self, index: usize) -> Option<&T> {
            if index < self.len {
                Option::Some(unsafe { &*self.slot(index) })
            } else {
                Option::None
            }
        }

        pub fn get_mut(&mut self, index: usize) -> Option<&mut T> {
            if index < self.len {
                Option::Some(unsafe { &mut *self.slot(index) })
            } else {
                Option::None
            }
        }

        pub fn front(&self) -> Option<&T> { self.get(0) }
        pub fn front_mut(&mut self) -> Option<&mut T> { self.get_mut(0) }
        pub fn back(&self) -> Option<&T> { self.get(self.len.wrapping_sub(1)) }
        pub fn back_mut(&mut self) -> Option<&mut T> { self.get_mut(self.len.wrapping_sub(1)) }

        pub fn swap(&mut self, i: usize, j: usize) {
            assert!(i < self.len());
            assert!(j < self.len());
            unsafe { ptr::swap(self.slot(i), self.slot(j)) };
        }

        pub fn contains(&self, x: &T) -> bool
        where
            T: PartialEq,
        {
            let (a, b) = self.as_slices();
            a.contains(x) || b.contains(x)
        }

        pub fn binary_search(&self, x: &T) -> Result<usize, usize>
        where
            T: Ord,
        {
            self.binary_search_by(|e| e.cmp(x))
        }

        pub fn binary_search_by<'a, F>(&'a self, mut f: F) -> Result<usize, usize>
        where
            F: FnMut(&'a T) -> Ordering,
        {
            let (front, back) = self.as_slices();
            let n = front.len();
            match back.first().map(|e| f(e)) {
                Option::Some(Ordering::Equal) => Result::Ok(n),
                Option::Some(Ordering::Less) => match back.binary_search_by(f) {
                    Result::Ok(i) => Result::Ok(n + i),
                    Result::Err(i) => Result::Err(n + i),
                },
                _ => front.binary_search_by(f),
            }
        }

        pub fn binary_search_by_key<'a, B, F>(&'a self, b: &B, mut f: F) -> Result<usize, usize>
        where
            F: FnMut(&'a T) -> B,
            B: Ord,
        {
            self.binary_search_by(|k| f(k).cmp(b))
        }

        pub fn partition_point<P>(&self, mut pred: P) -> usize
        where
            P: FnMut(&T) -> bool,
        {
            let (front, back) = self.as_slices();
            match back.first() {
                Option::Some(e) if pred(e) => front.len() + back.partition_point(pred),
                _ => front.partition_point(pred),
            }
        }

        pub fn as_slices(&self) -> (&[T], &[T]) {
            let (a, b) = self.parts(0..self.len);
            unsafe { (&*a, &*b) }
        }

        pub fn as_mut_slices(&mut self) -> (&mut [T], &mut [T]) {
            let (a, b) = self.parts(0..self.len);
            unsafe { (&mut *a, &mut *b) }
        }

        pub fn iter(&self) -> Iter<'_, T> {
            self.range(..)
        }

        pub fn iter_mut(&mut self) -> IterMut<'_, T> {
            self.range_mut(..)
        }

        pub fn range<R: RangeBounds<usize>>(&self, range: R) -> Iter<'_, T> {
            let (a, b) = self.parts(crate::slice::range(range, ..self.len));
            unsafe { Iter { i1: (&*a).iter(), i2: (&*b).iter() } }
        }

        pub fn range_mut<R: RangeBounds<usize>>(&mut self, range: R) -> IterMut<'_, T> {
            let (a, b) = self.parts(crate::slice::range(range, ..self.len));
            unsafe { IterMut { i1: (&mut *a).iter_mut(), i2: (&mut *b).iter_mut() } }
        }

        pub fn drain<R: RangeBounds<usize>>(&mut self, range: R) -> Drain<'_, T> {
            let Range { start, end } = crate::slice::range(range, ..self.len);
            let drained = end - start;
            let new_len = self.len - drained;
            self.len = start;
            Drain {
                deque: ptr::NonNull::from_mut(self),
                next: start,
                left: drained,
                drained,
                new_len,
                marker: crate::marker::PhantomData,
            }
        }

        pub fn split_off(&mut self, at: usize) -> VecDeque<T> {
            assert!(at <= self.len, "`at` out of bounds");
            let len = self.len - at;
            let mut other = VecDeque::with_capacity(len);
            let (a, b) = self.parts(at..self.len);
            unsafe {
                let (a, b) = (&*a, &*b);
                ptr::copy_nonoverlapping(a.as_ptr(), other.ptr(), a.len());
                ptr::copy_nonoverlapping(b.as_ptr(), other.ptr().add(a.len()), b.len());
            }
            self.len = at;
            other.len = len;
            other
        }

        pub fn append(&mut self, other: &mut VecDeque<T>) {
            self.reserve(other.len);
            let (a, b) = other.parts(0..other.len);
            unsafe {
                self.append_slice(a);
                self.append_slice(b);
            }
            other.len = 0;
            other.head = 0;
        }

        /// Moves the elements of `s` to the end; the capacity suffices.
        unsafe fn append_slice(&mut self, s: *mut [T]) {
            let s = unsafe { &*s };
            let n = s.len();
            let (a, b) = self.parts(self.len..self.len + n);
            unsafe {
                let first = (&*a).len();
                ptr::copy_nonoverlapping(s.as_ptr(), a as *mut T, first);
                ptr::copy_nonoverlapping(s.as_ptr().add(first), b as *mut T, n - first);
            }
            self.len += n;
        }

        pub fn retain<F: FnMut(&T) -> bool>(&mut self, mut f: F) {
            self.retain_mut(|elem| f(elem));
        }

        pub fn retain_mut<F: FnMut(&mut T) -> bool>(&mut self, mut f: F) {
            let len = self.len;
            let mut kept: usize = 0;
            let mut cur: usize = 0;
            while cur < len {
                if f(&mut self[cur]) {
                    if kept != cur {
                        self.swap(kept, cur);
                    }
                    kept += 1;
                }
                cur += 1;
            }
            self.truncate(kept);
        }

        pub fn make_contiguous(&mut self) -> &mut [T] {
            let (cap, p) = (self.capacity(), self.ptr());
            if crate::mem::size_of::<T>() == 0 {
                self.head = 0;
            }
            if self.head > cap - self.len {
                // Moves the wrapped elements up to the first ones and exchanges the two parts.
                let free = cap - self.len;
                let wrapped = self.len - (cap - self.head);
                unsafe {
                    ptr::copy(p as *const T, p.add(free), wrapped);
                    crate::slice::from_raw_parts_mut(p.add(free), self.len).rotate_left(wrapped);
                }
                self.head = free;
            }
            unsafe { crate::slice::from_raw_parts_mut(p.add(self.head), self.len) }
        }

        pub fn rotate_left(&mut self, n: usize) {
            assert!(n <= self.len());
            let k = self.len - n;
            unsafe {
                if n <= k { self.rotate_left_by(n) } else { self.rotate_right_by(k) }
            }
        }

        pub fn rotate_right(&mut self, n: usize) {
            assert!(n <= self.len());
            let k = self.len - n;
            unsafe {
                if n <= k { self.rotate_right_by(n) } else { self.rotate_left_by(k) }
            }
        }

        unsafe fn rotate_left_by(&mut self, n: usize) {
            unsafe { self.wrap_copy(self.head, self.position(self.len), n) };
            self.head = self.position(n);
        }

        unsafe fn rotate_right_by(&mut self, n: usize) {
            self.head = self.wrap_sub(self.head, n);
            unsafe { self.wrap_copy(self.position(self.len), self.head, n) };
        }
    }

    unsafe impl<#[may_dangle] T> crate::ops::Drop for VecDeque<T> {
        fn drop(&mut self) {
            unsafe { drop_slices(self.parts(0..self.len)) };
        }
    }

    pub struct Iter<'a, T> {
        i1: SliceIter<'a, T>,
        i2: SliceIter<'a, T>,
    }

    pub struct IterMut<'a, T> {
        i1: SliceIterMut<'a, T>,
        i2: SliceIterMut<'a, T>,
    }

    impl<T> crate::clone::Clone for Iter<'_, T> {
        fn clone(&self) -> Self {
            Iter { i1: self.i1.clone(), i2: self.i2.clone() }
        }
    }

    /// Implements the iterators over the two slices; exhausting one side swaps the slices.
    macro_rules! __deque_iter {
        ($name:ident, $item:ty) => {
            impl<'a, T> Iterator for $name<'a, T> {
                type Item = $item;
                fn next(&mut self) -> Option<$item> {
                    if self.i1.len() == 0 {
                        crate::mem::swap(&mut self.i1, &mut self.i2);
                    }
                    self.i1.next()
                }
                fn size_hint(&self) -> (usize, Option<usize>) {
                    let n = self.i1.len() + self.i2.len();
                    (n, Option::Some(n))
                }
            }
            impl<'a, T> DoubleEndedIterator for $name<'a, T> {
                fn next_back(&mut self) -> Option<$item> {
                    if self.i2.len() == 0 {
                        crate::mem::swap(&mut self.i1, &mut self.i2);
                    }
                    self.i2.next_back()
                }
            }
            impl<T> ExactSizeIterator for $name<'_, T> {}
            impl<T> FusedIterator for $name<'_, T> {}
            impl<T> crate::default::Default for $name<'_, T> {
                fn default() -> Self {
                    $name {
                        i1: crate::default::Default::default(),
                        i2: crate::default::Default::default(),
                    }
                }
            }
            impl<T: crate::fmt::Debug> crate::fmt::Debug for $name<'_, T> {
                fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
                    let (a, b) = (self.i1.as_slice(), self.i2.as_slice());
                    f.debug_tuple(stringify!($name)).field(&a).field(&b).finish()
                }
            }
        };
    }
    __deque_iter!(Iter, &'a T);
    __deque_iter!(IterMut, &'a mut T);

    /// The deque has only the elements before the drained range until the iterator is dropped.
    #[badc_allocator_parameter]
    pub struct Drain<'a, T> {
        deque: ptr::NonNull<VecDeque<T>>,
        next: usize,
        left: usize,
        drained: usize,
        new_len: usize,
        marker: crate::marker::PhantomData<&'a T>,
    }

    impl<T> Iterator for Drain<'_, T> {
        type Item = T;
        fn next(&mut self) -> Option<T> {
            if self.left == 0 {
                return Option::None;
            }
            let at = self.next;
            self.next += 1;
            self.left -= 1;
            Option::Some(unsafe { ptr::read(self.deque.as_ref().slot(at)) })
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            (self.left, Option::Some(self.left))
        }
    }
    impl<T> DoubleEndedIterator for Drain<'_, T> {
        fn next_back(&mut self) -> Option<T> {
            if self.left == 0 {
                return Option::None;
            }
            self.left -= 1;
            Option::Some(unsafe { ptr::read(self.deque.as_ref().slot(self.next + self.left)) })
        }
    }
    impl<T> ExactSizeIterator for Drain<'_, T> {}
    impl<T> FusedIterator for Drain<'_, T> {}
    impl<T: crate::fmt::Debug> crate::fmt::Debug for Drain<'_, T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            let head = unsafe { self.deque.as_ref().len };
            f.debug_tuple("Drain")
                .field(&self.drained)
                .field(&self.next)
                .field(&(self.new_len - head))
                .field(&self.left)
                .finish()
        }
    }

    /// Joins the elements before and after a drained range.
    struct CloseGap<T> {
        deque: *mut VecDeque<T>,
        drained: usize,
        new_len: usize,
    }
    impl<T> crate::ops::Drop for CloseGap<T> {
        fn drop(&mut self) {
            let deque = unsafe { &mut *self.deque };
            let before = deque.len;
            let after = self.new_len - before;
            unsafe {
                if before < after {
                    let head = deque.position(self.drained);
                    deque.wrap_copy(deque.head, head, before);
                    deque.head = head;
                } else {
                    let src = deque.position(before + self.drained);
                    deque.wrap_copy(src, deque.position(before), after);
                }
            }
            deque.len = self.new_len;
            if self.new_len == 0 {
                deque.head = 0;
            }
        }
    }
    impl<T> crate::ops::Drop for Drain<'_, T> {
        fn drop(&mut self) {
            let _gap = CloseGap {
                deque: self.deque.as_ptr(),
                drained: self.drained,
                new_len: self.new_len,
            };
            unsafe { drop_slices(self.deque.as_ref().parts(self.next..self.next + self.left)) };
        }
    }

    #[derive(Clone)]
    #[badc_allocator_parameter]
    pub struct IntoIter<T> {
        inner: VecDeque<T>,
    }
    impl<T> Iterator for IntoIter<T> {
        type Item = T;
        fn next(&mut self) -> Option<T> {
            self.inner.pop_front()
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            (self.inner.len, Option::Some(self.inner.len))
        }
    }
    impl<T> DoubleEndedIterator for IntoIter<T> {
        fn next_back(&mut self) -> Option<T> {
            self.inner.pop_back()
        }
    }
    impl<T> ExactSizeIterator for IntoIter<T> {}
    impl<T> FusedIterator for IntoIter<T> {}
    impl<T: crate::fmt::Debug> crate::fmt::Debug for IntoIter<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            f.debug_tuple("IntoIter").field(&self.inner).finish()
        }
    }
    impl<T> IntoIterator for VecDeque<T> {
        type Item = T;
        type IntoIter = IntoIter<T>;
        fn into_iter(self) -> IntoIter<T> { IntoIter { inner: self } }
    }
    impl<'a, T> IntoIterator for &'a VecDeque<T> {
        type Item = &'a T;
        type IntoIter = Iter<'a, T>;
        fn into_iter(self) -> Iter<'a, T> { self.iter() }
    }
    impl<'a, T> IntoIterator for &'a mut VecDeque<T> {
        type Item = &'a mut T;
        type IntoIter = IterMut<'a, T>;
        fn into_iter(self) -> IterMut<'a, T> { self.iter_mut() }
    }

    impl<T> crate::ops::Index<usize> for VecDeque<T> {
        type Output = T;
        fn index(&self, index: usize) -> &T {
            self.get(index).expect("out of bounds access")
        }
    }
    impl<T> crate::ops::IndexMut<usize> for VecDeque<T> {
        fn index_mut(&mut self, index: usize) -> &mut T {
            self.get_mut(index).expect("out of bounds access")
        }
    }
    impl<T> crate::default::Default for VecDeque<T> {
        fn default() -> VecDeque<T> { VecDeque::new() }
    }
    impl<T: crate::clone::Clone> crate::clone::Clone for VecDeque<T> {
        fn clone(&self) -> VecDeque<T> {
            let mut out = VecDeque::with_capacity(self.len);
            for x in self {
                out.push_back(x.clone());
            }
            out
        }
    }

    fn eq_slice<T: PartialEq<U>, U>(deque: &VecDeque<T>, other: &[U]) -> bool {
        let (a, b) = deque.as_slices();
        deque.len == other.len() && *a == other[..a.len()] && *b == other[a.len()..]
    }
    impl<T: PartialEq> PartialEq for VecDeque<T> {
        fn eq(&self, other: &VecDeque<T>) -> bool {
            self.len == other.len && self.iter().eq(other.iter())
        }
    }
    macro_rules! __deque_eq {
        ($([$($n:tt)*] $rhs:ty;)*) => { $(
            impl<T: PartialEq<U>, U, $($n)*> PartialEq<$rhs> for VecDeque<T> {
                fn eq(&self, other: &$rhs) -> bool { eq_slice(self, &other[..]) }
            }
        )* };
    }
    __deque_eq! {
        [] Vec<U>;
        [] &[U];
        [] &mut [U];
        [const N: usize] [U; N];
        [const N: usize] &[U; N];
        [const N: usize] &mut [U; N];
    }
    impl<T: crate::cmp::Eq> crate::cmp::Eq for VecDeque<T> {}
    impl<T: PartialOrd> PartialOrd for VecDeque<T> {
        fn partial_cmp(&self, other: &VecDeque<T>) -> Option<Ordering> {
            self.iter().partial_cmp(other.iter())
        }
    }
    impl<T: Ord> Ord for VecDeque<T> {
        fn cmp(&self, other: &VecDeque<T>) -> Ordering {
            self.iter().cmp(other.iter())
        }
    }
    impl<T: crate::hash::Hash> crate::hash::Hash for VecDeque<T> {
        fn hash<H: crate::hash::Hasher>(&self, state: &mut H) {
            state.write_usize(self.len);
            for x in self {
                x.hash(state);
            }
        }
    }

    impl<T> crate::convert::From<Vec<T>> for VecDeque<T> {
        fn from(vec: Vec<T>) -> VecDeque<T> {
            let (ptr, len, capacity) = vec.into_parts();
            VecDeque { buf: unsafe { RawVec::from_parts(ptr, capacity) }, head: 0, len }
        }
    }
    impl<T> crate::convert::From<VecDeque<T>> for Vec<T> {
        fn from(mut deque: VecDeque<T>) -> Vec<T> {
            deque.make_contiguous();
            let deque = crate::mem::ManuallyDrop::new(deque);
            let p = deque.ptr();
            unsafe {
                ptr::copy(p.add(deque.head) as *const T, p, deque.len);
                Vec::from_parts(deque.buf.ptr(), deque.len, deque.capacity())
            }
        }
    }
    impl<T, const N: usize> crate::convert::From<[T; N]> for VecDeque<T> {
        fn from(arr: [T; N]) -> VecDeque<T> {
            Vec::from(arr).into()
        }
    }
    impl<T> FromIterator<T> for VecDeque<T> {
        fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> VecDeque<T> {
            Vec::from_iter(iter).into()
        }
    }
    impl<T> Extend<T> for VecDeque<T> {
        fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) {
            let mut iter = iter.into_iter();
            self.reserve(iter.size_hint().0);
            while let Option::Some(x) = iter.next() {
                self.push_back(x);
            }
        }
    }
    impl<'a, T: 'a + crate::marker::Copy> Extend<&'a T> for VecDeque<T> {
        fn extend<I: IntoIterator<Item = &'a T>>(&mut self, iter: I) {
            let mut iter = iter.into_iter();
            self.reserve(iter.size_hint().0);
            while let Option::Some(x) = iter.next() {
                self.push_back(*x);
            }
        }
    }
    impl<T: crate::fmt::Debug> crate::fmt::Debug for VecDeque<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            f.debug_list().entries(self).finish()
        }
    }
}
