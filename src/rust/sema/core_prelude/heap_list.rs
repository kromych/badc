// The binary heap and the doubly linked list.

pub mod __binary_heap {
    use crate::__try_reserve::TryReserveError;
    use crate::fmt;
    use crate::iter::{FusedIterator, TrustedLen};
    use crate::mem::{self, ManuallyDrop};
    use crate::ops::{Deref, DerefMut};
    use crate::ptr;
    use crate::slice;
    use crate::vec::{self, Vec};

    /// A priority queue. The element `i` is not less than those at `2 * i + 1` and `2 * i + 2`.
    #[badc_allocator_parameter]
    pub struct BinaryHeap<T> {
        data: Vec<T>,
    }

    /// An element that is taken out of its place `pos` in `data`. It is put back at the end,
    /// also if a comparison panics.
    struct Hole<'a, T> {
        data: &'a mut [T],
        element: ManuallyDrop<T>,
        pos: usize,
    }

    impl<'a, T> Hole<'a, T> {
        /// `pos` must be less than the length of `data`.
        unsafe fn new(data: &'a mut [T], pos: usize) -> Self {
            let element = ManuallyDrop::new(unsafe { ptr::read(data.as_ptr().add(pos)) });
            Hole { data, element, pos }
        }

        /// `index` must be another place in `data`.
        unsafe fn get(&self, index: usize) -> &T {
            unsafe { &*self.data.as_ptr().add(index) }
        }

        /// Moves the element at `index`, which must be another place in `data`, to the hole.
        unsafe fn move_to(&mut self, index: usize) {
            let data = self.data.as_mut_ptr();
            unsafe { ptr::copy_nonoverlapping(data.add(index), data.add(self.pos), 1) };
            self.pos = index;
        }
    }

    impl<T> Drop for Hole<'_, T> {
        fn drop(&mut self) {
            let to = unsafe { self.data.as_mut_ptr().add(self.pos) };
            unsafe { ptr::copy_nonoverlapping(&*self.element, to, 1) };
        }
    }

    impl<T> BinaryHeap<T> {
        pub const fn new() -> BinaryHeap<T> {
            BinaryHeap { data: Vec::new() }
        }

        pub fn with_capacity(capacity: usize) -> BinaryHeap<T> {
            BinaryHeap { data: Vec::with_capacity(capacity) }
        }

        pub fn iter(&self) -> Iter<'_, T> {
            Iter { iter: self.data.iter() }
        }

        #[unstable(feature = "binary_heap_into_iter_sorted")]
        pub fn into_iter_sorted(self) -> IntoIterSorted<T> {
            IntoIterSorted { inner: self }
        }

        pub fn peek(&self) -> Option<&T> {
            self.data.get(0)
        }

        pub fn capacity(&self) -> usize {
            self.data.capacity()
        }

        pub fn reserve_exact(&mut self, additional: usize) {
            self.data.reserve_exact(additional);
        }

        pub fn reserve(&mut self, additional: usize) {
            self.data.reserve(additional);
        }

        pub fn try_reserve_exact(&mut self, additional: usize) -> Result<(), TryReserveError> {
            self.data.try_reserve_exact(additional)
        }

        pub fn try_reserve(&mut self, additional: usize) -> Result<(), TryReserveError> {
            self.data.try_reserve(additional)
        }

        pub fn shrink_to_fit(&mut self) {
            self.data.shrink_to_fit();
        }

        pub fn shrink_to(&mut self, min_capacity: usize) {
            self.data.shrink_to(min_capacity);
        }

        pub fn as_slice(&self) -> &[T] {
            self.data.as_slice()
        }

        /// The caller must keep the order of the heap.
        #[unstable(feature = "binary_heap_as_mut_slice")]
        pub unsafe fn as_mut_slice(&mut self) -> &mut [T] {
            self.data.as_mut_slice()
        }

        /// The caller must pass elements in the order of a heap.
        #[unstable(feature = "binary_heap_from_raw_vec")]
        pub unsafe fn from_raw_vec(vec: Vec<T>) -> BinaryHeap<T> {
            BinaryHeap { data: vec }
        }

        pub fn into_vec(self) -> Vec<T> {
            self.data
        }

        pub fn len(&self) -> usize {
            self.data.len()
        }

        pub fn is_empty(&self) -> bool {
            self.data.len() == 0
        }

        pub fn drain(&mut self) -> Drain<'_, T> {
            Drain { iter: self.data.drain(..) }
        }

        pub fn clear(&mut self) {
            self.data.clear();
        }
    }

    impl<T: Ord> BinaryHeap<T> {
        pub fn peek_mut(&mut self) -> Option<PeekMut<'_, T>> {
            match self.is_empty() {
                true => None,
                false => Some(PeekMut { heap: self, len: None }),
            }
        }

        pub fn pop(&mut self) -> Option<T> {
            let mut item = self.data.pop()?;
            if let Some(first) = self.data.first_mut() {
                mem::swap(&mut item, first);
                self.sift_down_to_bottom();
            }
            Some(item)
        }

        #[unstable(feature = "binary_heap_pop_if")]
        pub fn pop_if(&mut self, predicate: impl FnOnce(&T) -> bool) -> Option<T> {
            match predicate(self.peek()?) {
                true => self.pop(),
                false => None,
            }
        }

        pub fn push(&mut self, item: T) {
            let pos = self.len();
            self.data.push(item);
            unsafe { self.sift_up(pos) };
        }

        pub fn into_sorted_vec(mut self) -> Vec<T> {
            for end in (1..self.len()).rev() {
                self.data.swap(0, end);
                unsafe { self.sift_down(0, end) };
            }
            self.data
        }

        /// Moves the element at `pos`, which must be in the heap, up to its place.
        unsafe fn sift_up(&mut self, pos: usize) {
            let mut hole = unsafe { Hole::new(&mut self.data, pos) };
            while hole.pos > 0 {
                let parent = (hole.pos - 1) / 2;
                if *hole.element <= *unsafe { hole.get(parent) } {
                    break;
                }
                unsafe { hole.move_to(parent) };
            }
        }

        /// Moves the element at `pos` down to its place among the first `end` ones, of which
        /// there must be more than `pos` and not more than the heap has. Returns that place.
        unsafe fn sift_down(&mut self, pos: usize, end: usize) -> usize {
            let mut hole = unsafe { Hole::new(&mut self.data, pos) };
            loop {
                let mut child = 2 * hole.pos + 1;
                if child >= end {
                    break;
                }
                if child + 1 < end {
                    child += usize::from(unsafe { hole.get(child) <= hole.get(child + 1) });
                }
                if *hole.element >= *unsafe { hole.get(child) } {
                    break;
                }
                unsafe { hole.move_to(child) };
            }
            hole.pos
        }

        /// Moves the first element to its place. As it was one of the last, it goes to the
        /// bottom first and then up.
        fn sift_down_to_bottom(&mut self) {
            let end = self.len();
            let mut hole = unsafe { Hole::new(&mut self.data, 0) };
            loop {
                let mut child = 2 * hole.pos + 1;
                if child >= end {
                    break;
                }
                if child + 1 < end {
                    child += usize::from(unsafe { hole.get(child) <= hole.get(child + 1) });
                }
                unsafe { hole.move_to(child) };
            }
            let pos = hole.pos;
            drop(hole);
            unsafe { self.sift_up(pos) };
        }

        /// Restores the order when only the elements before `start` have it.
        fn rebuild_tail(&mut self, start: usize) {
            let len = self.len();
            if start == len {
                return;
            }
            // Moving `n` elements up takes about `n * log2(start)` comparisons at most, and the
            // other way about `2 * len`. The logarithm is at most 11 where the cache matters.
            let tail = len - start;
            let is_cheaper = match start < tail {
                true => true,
                false if len <= 2048 => 2 * len < tail * start.ilog2() as usize,
                false => 2 * len < tail * 11,
            };
            match is_cheaper {
                true => self.rebuild(),
                false => (start..len).for_each(|i| unsafe { self.sift_up(i) }),
            }
        }

        fn rebuild(&mut self) {
            let len = self.len();
            for pos in (0..len / 2).rev() {
                unsafe { self.sift_down(pos, len) };
            }
        }

        pub fn append(&mut self, other: &mut BinaryHeap<T>) {
            if self.len() < other.len() {
                mem::swap(self, other);
            }
            let start = self.len();
            self.data.append(&mut other.data);
            self.rebuild_tail(start);
        }

        #[unstable(feature = "binary_heap_drain_sorted")]
        pub fn drain_sorted(&mut self) -> DrainSorted<'_, T> {
            DrainSorted { inner: self }
        }

        pub fn retain<F: FnMut(&T) -> bool>(&mut self, mut f: F) {
            let mut rest = Rebuild { from: self.len(), heap: self };
            let mut i = 0;
            rest.heap.data.retain(|e| {
                let keep = f(e);
                if !keep && i < rest.from {
                    rest.from = i;
                }
                i += 1;
                keep
            });
        }
    }

    /// Restores the order of the heap from an index on, also after a panic.
    struct Rebuild<'a, T: Ord> {
        heap: &'a mut BinaryHeap<T>,
        from: usize,
    }

    impl<T: Ord> Drop for Rebuild<'_, T> {
        fn drop(&mut self) {
            self.heap.rebuild_tail(self.from);
        }
    }

    pub struct PeekMut<'a, T: Ord> {
        heap: &'a mut BinaryHeap<T>,
        /// The length of the heap while it is cut to the first element, which can be out of
        /// order. If the value is leaked, the others are leaked and the order is kept.
        len: Option<usize>,
    }

    impl<'a, T: Ord> PeekMut<'a, T> {
        /// Restores the order. Returns whether that has moved the first element.
        #[unstable(feature = "binary_heap_peek_mut_refresh")]
        pub fn refresh(&mut self) -> bool {
            let Some(len) = self.len.take() else {
                return false;
            };
            unsafe { self.heap.data.set_len(len) };
            unsafe { self.heap.sift_down(0, len) != 0 }
        }

        pub fn pop(mut this: PeekMut<'a, T>) -> T {
            if let Some(len) = this.len.take() {
                unsafe { this.heap.data.set_len(len) };
            }
            unsafe { this.heap.pop().unwrap_unchecked() }
        }
    }

    impl<T: Ord> Drop for PeekMut<'_, T> {
        fn drop(&mut self) {
            self.refresh();
        }
    }

    impl<T: Ord> Deref for PeekMut<'_, T> {
        type Target = T;
        fn deref(&self) -> &T {
            &self.heap.data[0]
        }
    }

    impl<T: Ord> DerefMut for PeekMut<'_, T> {
        fn deref_mut(&mut self) -> &mut T {
            let len = self.heap.len();
            if len > 1 {
                self.len = Some(len);
                unsafe { self.heap.data.set_len(1) };
            }
            &mut self.heap.data[0]
        }
    }

    impl<T: Ord + fmt::Debug> fmt::Debug for PeekMut<'_, T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("PeekMut").field(&self.heap.data[0]).finish()
        }
    }

    pub struct Iter<'a, T> {
        iter: slice::Iter<'a, T>,
    }

    impl<T> Clone for Iter<'_, T> {
        fn clone(&self) -> Self {
            Iter { iter: self.iter.clone() }
        }
    }

    impl<T> Default for Iter<'_, T> {
        fn default() -> Self {
            Iter { iter: Default::default() }
        }
    }

    impl<T: fmt::Debug> fmt::Debug for Iter<'_, T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("Iter").field(&self.iter.as_slice()).finish()
        }
    }

    #[derive(Clone)]
    #[badc_allocator_parameter]
    pub struct IntoIter<T> {
        iter: vec::IntoIter<T>,
    }

    impl<T> Default for IntoIter<T> {
        fn default() -> Self {
            IntoIter { iter: Default::default() }
        }
    }

    impl<T: fmt::Debug> fmt::Debug for IntoIter<T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("IntoIter").field(&self.iter.as_slice()).finish()
        }
    }

    #[derive(Debug)]
    #[badc_allocator_parameter]
    pub struct Drain<'a, T> {
        iter: vec::Drain<'a, T>,
    }

    /// The iterators in the order of the array.
    macro_rules! iterators {
        ($($name:ident<$($a:lifetime,)? $t:ident> => $item:ty;)*) => { $(
            impl<$($a,)? $t> Iterator for $name<$($a,)? $t> {
                type Item = $item;
                fn next(&mut self) -> Option<$item> {
                    self.iter.next()
                }
                fn size_hint(&self) -> (usize, Option<usize>) {
                    self.iter.size_hint()
                }
            }
            impl<$($a,)? $t> DoubleEndedIterator for $name<$($a,)? $t> {
                fn next_back(&mut self) -> Option<$item> {
                    self.iter.next_back()
                }
            }
            impl<$($a,)? $t> ExactSizeIterator for $name<$($a,)? $t> {}
            impl<$($a,)? $t> FusedIterator for $name<$($a,)? $t> {}
        )* };
    }

    iterators! {
        Iter<'a, T> => &'a T;
        IntoIter<T> => T;
        Drain<'a, T> => T;
    }

    #[derive(Clone, Debug)]
    #[unstable(feature = "binary_heap_into_iter_sorted")]
    pub struct IntoIterSorted<T> {
        inner: BinaryHeap<T>,
    }

    #[derive(Debug)]
    #[unstable(feature = "binary_heap_drain_sorted")]
    pub struct DrainSorted<'a, T: Ord> {
        inner: &'a mut BinaryHeap<T>,
    }

    /// The iterators from the greatest element to the least.
    macro_rules! sorted_iterators {
        ($($name:ident<$($a:lifetime,)? $t:ident>)*) => { $(
            impl<$($a,)? $t: Ord> Iterator for $name<$($a,)? $t> {
                type Item = $t;
                fn next(&mut self) -> Option<$t> {
                    self.inner.pop()
                }
                fn size_hint(&self) -> (usize, Option<usize>) {
                    let exact = self.inner.len();
                    (exact, Some(exact))
                }
            }
            impl<$($a,)? $t: Ord> ExactSizeIterator for $name<$($a,)? $t> {}
            impl<$($a,)? $t: Ord> FusedIterator for $name<$($a,)? $t> {}
            unsafe impl<$($a,)? $t: Ord> TrustedLen for $name<$($a,)? $t> {}
        )* };
    }

    sorted_iterators! { IntoIterSorted<T> DrainSorted<'a, T> }

    impl<T: Ord> Drop for DrainSorted<'_, T> {
        fn drop(&mut self) {
            struct Rest<'a, 'b, T: Ord>(&'a mut DrainSorted<'b, T>);
            impl<T: Ord> Drop for Rest<'_, '_, T> {
                fn drop(&mut self) {
                    while self.0.inner.pop().is_some() {}
                }
            }
            while let Some(item) = self.inner.pop() {
                let rest = Rest(self);
                drop(item);
                mem::forget(rest);
            }
        }
    }

    impl<T: Clone> Clone for BinaryHeap<T> {
        fn clone(&self) -> Self {
            BinaryHeap { data: self.data.clone() }
        }
        fn clone_from(&mut self, source: &Self) {
            self.data.clone_from(&source.data);
        }
    }

    impl<T> Default for BinaryHeap<T> {
        fn default() -> BinaryHeap<T> {
            BinaryHeap::new()
        }
    }

    impl<T: fmt::Debug> fmt::Debug for BinaryHeap<T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_list().entries(self.iter()).finish()
        }
    }

    impl<T: Ord> From<Vec<T>> for BinaryHeap<T> {
        fn from(vec: Vec<T>) -> BinaryHeap<T> {
            let mut heap = BinaryHeap { data: vec };
            heap.rebuild();
            heap
        }
    }

    impl<T: Ord, const N: usize> From<[T; N]> for BinaryHeap<T> {
        fn from(arr: [T; N]) -> Self {
            Self::from_iter(arr)
        }
    }

    impl<T> From<BinaryHeap<T>> for Vec<T> {
        fn from(heap: BinaryHeap<T>) -> Vec<T> {
            heap.data
        }
    }

    impl<T: Ord> FromIterator<T> for BinaryHeap<T> {
        fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> BinaryHeap<T> {
            BinaryHeap::from(iter.into_iter().collect::<Vec<_>>())
        }
    }

    impl<T> IntoIterator for BinaryHeap<T> {
        type Item = T;
        type IntoIter = IntoIter<T>;
        fn into_iter(self) -> IntoIter<T> {
            IntoIter { iter: self.data.into_iter() }
        }
    }

    impl<'a, T> IntoIterator for &'a BinaryHeap<T> {
        type Item = &'a T;
        type IntoIter = Iter<'a, T>;
        fn into_iter(self) -> Iter<'a, T> {
            self.iter()
        }
    }

    impl<T: Ord> Extend<T> for BinaryHeap<T> {
        fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) {
            let rest = Rebuild { from: self.len(), heap: self };
            rest.heap.data.extend(iter);
        }
    }

    impl<'a, T: 'a + Ord + Copy> Extend<&'a T> for BinaryHeap<T> {
        fn extend<I: IntoIterator<Item = &'a T>>(&mut self, iter: I) {
            self.extend(iter.into_iter().cloned());
        }
    }
}

pub mod __linked_list {
    use crate::cmp::Ordering;
    use crate::fmt;
    use crate::hash::{Hash, Hasher};
    use crate::iter::{FusedIterator, TrustedLen};
    use crate::marker::PhantomData;
    use crate::mem;
    use crate::ptr::NonNull;

    type Link<T> = Option<NonNull<Node<T>>>;

    struct Node<T> {
        next: Link<T>,
        prev: Link<T>,
        element: T,
    }

    #[badc_allocator_parameter]
    pub struct LinkedList<T> {
        head: Link<T>,
        tail: Link<T>,
        len: usize,
        marker: PhantomData<Box<Node<T>>>,
    }

    impl<T> LinkedList<T> {
        pub const fn new() -> Self {
            LinkedList { head: None, tail: None, len: 0, marker: PhantomData }
        }

        /// Puts a new node between two neighbors, or an end and nothing.
        fn insert(&mut self, prev: Link<T>, element: T, next: Link<T>) -> &mut T {
            let node = NonNull::from(Box::leak(Box::new(Node { next, prev, element })));
            match prev {
                Some(prev) => unsafe { (*prev.as_ptr()).next = Some(node) },
                None => self.head = Some(node),
            }
            match next {
                Some(next) => unsafe { (*next.as_ptr()).prev = Some(node) },
                None => self.tail = Some(node),
            }
            self.len += 1;
            unsafe { &mut (*node.as_ptr()).element }
        }

        /// Takes out `node`, which must be in the list.
        unsafe fn unlink(&mut self, node: NonNull<Node<T>>) -> T {
            let node = *unsafe { Box::from_raw(node.as_ptr()) };
            match node.prev {
                Some(prev) => unsafe { (*prev.as_ptr()).next = node.next },
                None => self.head = node.next,
            }
            match node.next {
                Some(next) => unsafe { (*next.as_ptr()).prev = node.prev },
                None => self.tail = node.prev,
            }
            self.len -= 1;
            node.element
        }

        pub fn append(&mut self, other: &mut Self) {
            let Some(tail) = self.tail else {
                return mem::swap(self, other);
            };
            if let Some(head) = other.head.take() {
                unsafe { (*tail.as_ptr()).next = Some(head) };
                unsafe { (*head.as_ptr()).prev = Some(tail) };
                self.tail = other.tail.take();
                self.len += mem::replace(&mut other.len, 0);
            }
        }

        pub fn iter(&self) -> Iter<'_, T> {
            Iter { head: self.head, tail: self.tail, len: self.len, marker: PhantomData }
        }

        pub fn iter_mut(&mut self) -> IterMut<'_, T> {
            IterMut { head: self.head, tail: self.tail, len: self.len, marker: PhantomData }
        }

        pub fn is_empty(&self) -> bool {
            self.head.is_none()
        }

        pub fn len(&self) -> usize {
            self.len
        }

        pub fn clear(&mut self) {
            drop(mem::take(self));
        }

        pub fn contains(&self, x: &T) -> bool
        where
            T: PartialEq<T>,
        {
            self.iter().any(|e| e == x)
        }

        pub fn front(&self) -> Option<&T> {
            self.head.map(|node| unsafe { &(*node.as_ptr()).element })
        }

        pub fn front_mut(&mut self) -> Option<&mut T> {
            self.head.map(|node| unsafe { &mut (*node.as_ptr()).element })
        }

        pub fn back(&self) -> Option<&T> {
            self.tail.map(|node| unsafe { &(*node.as_ptr()).element })
        }

        pub fn back_mut(&mut self) -> Option<&mut T> {
            self.tail.map(|node| unsafe { &mut (*node.as_ptr()).element })
        }

        pub fn push_front(&mut self, elt: T) {
            let _ = self.push_front_mut(elt);
        }

        pub fn push_front_mut(&mut self, elt: T) -> &mut T {
            self.insert(None, elt, self.head)
        }

        pub fn pop_front(&mut self) -> Option<T> {
            self.head.map(|node| unsafe { self.unlink(node) })
        }

        pub fn push_back(&mut self, elt: T) {
            let _ = self.push_back_mut(elt);
        }

        pub fn push_back_mut(&mut self, elt: T) -> &mut T {
            self.insert(self.tail, elt, None)
        }

        pub fn pop_back(&mut self) -> Option<T> {
            self.tail.map(|node| unsafe { self.unlink(node) })
        }

        /// The node `at`, which must be less than the length, found from the nearer end.
        fn node(&self, at: usize) -> Link<T> {
            let (mut node, from_tail) = match at < self.len / 2 {
                true => (self.head, None),
                false => (self.tail, Some(self.len - 1 - at)),
            };
            for _ in 0..from_tail.unwrap_or(at) {
                node = node.and_then(|n| unsafe {
                    match from_tail {
                        Some(_) => (*n.as_ptr()).prev,
                        None => (*n.as_ptr()).next,
                    }
                });
            }
            node
        }

        pub fn split_off(&mut self, at: usize) -> LinkedList<T> {
            assert!(at <= self.len, "Cannot split off at a nonexistent index");
            if at == 0 {
                return mem::take(self);
            }
            let last = self.node(at - 1);
            let Some(head) = last.and_then(|n| unsafe { (*n.as_ptr()).next.take() }) else {
                return Self::new();
            };
            unsafe { (*head.as_ptr()).prev = None };
            let len = self.len - at;
            self.len = at;
            let tail = mem::replace(&mut self.tail, last);
            LinkedList { head: Some(head), tail, len, marker: PhantomData }
        }

        #[unstable(feature = "linked_list_remove")]
        pub fn remove(&mut self, at: usize) -> T {
            assert!(at < self.len, "Cannot remove at an index outside of the list bounds");
            match self.node(at) {
                Some(node) => unsafe { self.unlink(node) },
                None => unreachable!(),
            }
        }

        #[unstable(feature = "linked_list_retain")]
        pub fn retain<F: FnMut(&mut T) -> bool>(&mut self, mut f: F) {
            let mut next = self.head;
            while let Some(node) = next {
                next = unsafe { (*node.as_ptr()).next };
                if !f(unsafe { &mut (*node.as_ptr()).element }) {
                    drop(unsafe { self.unlink(node) });
                }
            }
        }

        pub fn extract_if<F: FnMut(&mut T) -> bool>(&mut self, filter: F) -> ExtractIf<'_, T, F> {
            ExtractIf { next: self.head, idx: 0, old_len: self.len, list: self, pred: filter }
        }
    }

    unsafe impl<#[may_dangle] T> Drop for LinkedList<T> {
        fn drop(&mut self) {
            /// Drops the rest if a destructor panics.
            struct Rest<'a, T>(&'a mut LinkedList<T>);
            impl<T> Drop for Rest<'_, T> {
                fn drop(&mut self) {
                    while self.0.pop_front().is_some() {}
                }
            }
            let rest = Rest(self);
            while rest.0.pop_front().is_some() {}
            mem::forget(rest);
        }
    }

    pub struct Iter<'a, T> {
        head: Link<T>,
        tail: Link<T>,
        len: usize,
        marker: PhantomData<&'a Node<T>>,
    }

    pub struct IterMut<'a, T> {
        head: Link<T>,
        tail: Link<T>,
        len: usize,
        marker: PhantomData<&'a mut Node<T>>,
    }

    impl<T> Clone for Iter<'_, T> {
        fn clone(&self) -> Self {
            Iter { ..*self }
        }
    }

    macro_rules! iterators {
        ($($name:ident: $item:ty, $text:literal, ($($by:tt)+);)*) => { $(
            impl<'a, T> Iterator for $name<'a, T> {
                type Item = $item;
                fn next(&mut self) -> Option<$item> {
                    let node = self.head.filter(|_| self.len > 0)?.as_ptr();
                    self.len -= 1;
                    self.head = unsafe { (*node).next };
                    Some(unsafe { $($by)+ (*node).element })
                }
                fn size_hint(&self) -> (usize, Option<usize>) {
                    (self.len, Some(self.len))
                }
                fn last(mut self) -> Option<$item> {
                    self.next_back()
                }
            }
            impl<'a, T> DoubleEndedIterator for $name<'a, T> {
                fn next_back(&mut self) -> Option<$item> {
                    let node = self.tail.filter(|_| self.len > 0)?.as_ptr();
                    self.len -= 1;
                    self.tail = unsafe { (*node).prev };
                    Some(unsafe { $($by)+ (*node).element })
                }
            }
            impl<T> ExactSizeIterator for $name<'_, T> {}
            impl<T> FusedIterator for $name<'_, T> {}
            unsafe impl<T> TrustedLen for $name<'_, T> {}
            impl<T> Default for $name<'_, T> {
                fn default() -> Self {
                    $name { head: None, tail: None, len: 0, marker: PhantomData }
                }
            }
            impl<T: fmt::Debug> fmt::Debug for $name<'_, T> {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    let rest = Iter { head: self.head, tail: self.tail, len: self.len, marker: PhantomData };
                    let rest = Rest(rest);
                    f.debug_tuple($text).field(&rest).field(&self.len).finish()
                }
            }
        )* };
    }

    iterators! {
        Iter: &'a T, "Iter", (&);
        IterMut: &'a mut T, "IterMut", (&mut);
    }

    /// The elements that an iterator has left, as a list.
    struct Rest<'a, T>(Iter<'a, T>);

    impl<T: fmt::Debug> fmt::Debug for Rest<'_, T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_list().entries(self.0.clone()).finish()
        }
    }

    #[derive(Clone)]
    #[badc_allocator_parameter]
    pub struct IntoIter<T> {
        list: LinkedList<T>,
    }

    impl<T> Iterator for IntoIter<T> {
        type Item = T;
        fn next(&mut self) -> Option<T> {
            self.list.pop_front()
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            (self.list.len, Some(self.list.len))
        }
    }

    impl<T> DoubleEndedIterator for IntoIter<T> {
        fn next_back(&mut self) -> Option<T> {
            self.list.pop_back()
        }
    }

    impl<T> ExactSizeIterator for IntoIter<T> {}
    impl<T> FusedIterator for IntoIter<T> {}
    unsafe impl<T> TrustedLen for IntoIter<T> {}

    impl<T> Default for IntoIter<T> {
        fn default() -> Self {
            LinkedList::new().into_iter()
        }
    }

    impl<T: fmt::Debug> fmt::Debug for IntoIter<T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("IntoIter").field(&self.list).finish()
        }
    }

    pub struct ExtractIf<'a, T, F: 'a> {
        list: &'a mut LinkedList<T>,
        next: Link<T>,
        pred: F,
        idx: usize,
        old_len: usize,
    }

    impl<T, F: FnMut(&mut T) -> bool> Iterator for ExtractIf<'_, T, F> {
        type Item = T;
        fn next(&mut self) -> Option<T> {
            while let Some(node) = self.next {
                self.next = unsafe { (*node.as_ptr()).next };
                self.idx += 1;
                if (self.pred)(unsafe { &mut (*node.as_ptr()).element }) {
                    return Some(unsafe { self.list.unlink(node) });
                }
            }
            None
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            (0, Some(self.old_len - self.idx))
        }
    }

    impl<T: fmt::Debug, F> fmt::Debug for ExtractIf<'_, T, F> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let peek = self.next.map(|node| unsafe { &(*node.as_ptr()).element });
            f.debug_struct("ExtractIf").field("peek", &peek).finish_non_exhaustive()
        }
    }

    impl<T> Default for LinkedList<T> {
        fn default() -> Self {
            Self::new()
        }
    }

    impl<T> FromIterator<T> for LinkedList<T> {
        fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
            let mut list = Self::new();
            list.extend(iter);
            list
        }
    }

    impl<T> IntoIterator for LinkedList<T> {
        type Item = T;
        type IntoIter = IntoIter<T>;
        fn into_iter(self) -> IntoIter<T> {
            IntoIter { list: self }
        }
    }

    impl<'a, T> IntoIterator for &'a LinkedList<T> {
        type Item = &'a T;
        type IntoIter = Iter<'a, T>;
        fn into_iter(self) -> Iter<'a, T> {
            self.iter()
        }
    }

    impl<'a, T> IntoIterator for &'a mut LinkedList<T> {
        type Item = &'a mut T;
        type IntoIter = IterMut<'a, T>;
        fn into_iter(self) -> IterMut<'a, T> {
            self.iter_mut()
        }
    }

    impl<T> Extend<T> for LinkedList<T> {
        fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) {
            iter.into_iter().for_each(|elt| self.push_back(elt));
        }
    }

    impl<'a, T: 'a + Copy> Extend<&'a T> for LinkedList<T> {
        fn extend<I: IntoIterator<Item = &'a T>>(&mut self, iter: I) {
            self.extend(iter.into_iter().cloned());
        }
    }

    impl<T: PartialEq> PartialEq for LinkedList<T> {
        fn eq(&self, other: &Self) -> bool {
            self.len == other.len && self.iter().eq(other)
        }
        fn ne(&self, other: &Self) -> bool {
            self.len != other.len || self.iter().ne(other)
        }
    }

    impl<T: Eq> Eq for LinkedList<T> {}

    impl<T: PartialOrd> PartialOrd for LinkedList<T> {
        fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
            self.iter().partial_cmp(other)
        }
    }

    impl<T: Ord> Ord for LinkedList<T> {
        fn cmp(&self, other: &Self) -> Ordering {
            self.iter().cmp(other)
        }
    }

    impl<T: Clone> Clone for LinkedList<T> {
        fn clone(&self) -> Self {
            self.iter().cloned().collect()
        }

        /// Keeps the nodes that both lists have.
        fn clone_from(&mut self, source: &Self) {
            let mut source_iter = source.iter();
            if self.len() > source.len() {
                self.split_off(source.len());
            }
            for (elem, source_elem) in self.iter_mut().zip(&mut source_iter) {
                elem.clone_from(source_elem);
            }
            self.extend(source_iter.cloned());
        }
    }

    impl<T: fmt::Debug> fmt::Debug for LinkedList<T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_list().entries(self).finish()
        }
    }

    impl<T: Hash> Hash for LinkedList<T> {
        fn hash<H: Hasher>(&self, state: &mut H) {
            state.write_length_prefix(self.len());
            self.iter().for_each(|elt| elt.hash(state));
        }
    }

    impl<T, const N: usize> From<[T; N]> for LinkedList<T> {
        fn from(arr: [T; N]) -> Self {
            Self::from_iter(arr)
        }
    }

    unsafe impl<T: Send> Send for LinkedList<T> {}
    unsafe impl<T: Sync> Sync for LinkedList<T> {}
    unsafe impl<T: Sync> Send for Iter<'_, T> {}
    unsafe impl<T: Sync> Sync for Iter<'_, T> {}
    unsafe impl<T: Send> Send for IterMut<'_, T> {}
    unsafe impl<T: Sync> Sync for IterMut<'_, T> {}
}
