// The hash map and the hash set.

/// Iterators over the entries of a table. A row has the iterator over the entries, the part of an
/// entry `$e` that is given and its type, and the part that `Debug` lists if the parameters `$d`
/// implement `Debug`.
macro_rules! __hash_iterators {
    ($($name:ident<$($a:lifetime,)? $($p:ident),+> = $inner:ty,
        $e:ident => $value:expr, $item:ty, $shown:expr, $($d:ident)+;)*) => { $(
        pub struct $name<$($a,)? $($p),+> {
            pub(super) inner: $inner,
        }

        impl<$($a,)? $($p),+> Iterator for $name<$($a,)? $($p),+> {
            type Item = $item;

            #[inline]
            fn next(&mut self) -> Option<$item> {
                self.inner.next().map(|$e| $value)
            }

            #[inline]
            fn size_hint(&self) -> (usize, Option<usize>) {
                self.inner.size_hint()
            }

            #[inline]
            fn count(self) -> usize {
                self.inner.len()
            }

            #[inline]
            fn fold<B, F>(self, init: B, mut f: F) -> B
            where
                F: FnMut(B, $item) -> B,
            {
                self.inner.fold(init, |acc, $e| f(acc, $value))
            }
        }

        impl<$($a,)? $($p),+> ExactSizeIterator for $name<$($a,)? $($p),+> {
            #[inline]
            fn len(&self) -> usize {
                self.inner.len()
            }
        }

        impl<$($a,)? $($p),+> FusedIterator for $name<$($a,)? $($p),+> {}

        impl<$($a,)? $($p),+> fmt::Debug for $name<$($a,)? $($p),+>
        where
            $($d: fmt::Debug,)+
        {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                let entries = self.inner.as_slice().iter();
                f.debug_list().entries(entries.map(|$e| $shown)).finish()
            }
        }
    )* };
}

/// `Default` for iterators made by `__hash_iterators`, and `Clone` for those after `clone`.
macro_rules! __hash_iterator_traits {
    (default $($name:ident<$($a:lifetime,)? $($p:ident),+>)*) => { $(
        impl<$($a,)? $($p),+> Default for $name<$($a,)? $($p),+> {
            #[inline]
            fn default() -> Self {
                Self { inner: Default::default() }
            }
        }
    )* };
    (clone $($name:ident<$a:lifetime, $($p:ident),+>)*) => { $(
        impl<$a, $($p),+> Clone for $name<$a, $($p),+> {
            #[inline]
            fn clone(&self) -> Self {
                Self { inner: self.inner.clone() }
            }
        }
    )* };
}

mod __hash_table {
    use crate::__raw_vec::RawVec;
    use crate::__try_reserve::{TryReserveError, TryReserveErrorKind};
    use crate::alloc::handle_alloc_error;
    use crate::marker::PhantomData;
    use crate::mem::ManuallyDrop;
    use crate::ptr::{self, NonNull};
    use crate::{slice, vec};

    #[derive(Clone)]
    pub(super) struct Entry<T> {
        /// The hash after `spread`.
        hash: usize,
        pub(super) item: T,
    }

    /// Items that are found by their hash. No function of the item's type runs while the slots
    /// and the entries disagree.
    pub(super) struct Table<T> {
        /// The first `len` entries have values. There is memory for `capacity`.
        entries: NonNull<Entry<T>>,
        len: usize,
        /// The slot of an entry is the first one that was free, starting at the slot that the
        /// upper bits of its hash name. It has the index of the entry in its lower bits, and the
        /// other bits of the hash above them.
        slots: NonNull<usize>,
        /// A power of two, or 0 without memory.
        slot_count: usize,
        owns: PhantomData<T>,
    }
    unsafe impl<T: Send> Send for Table<T> {}
    unsafe impl<T: Sync> Sync for Table<T> {}

    const EMPTY: usize = usize::MAX;
    const MIN_SLOTS: usize = 8;

    /// Makes all bits depend on the hash, which can have equal lower or upper bits.
    #[inline]
    fn spread(hash: u64) -> usize {
        let hash = (hash ^ hash >> 32).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        (hash >> (u64::BITS - usize::BITS)) as usize
    }

    /// How many entries `slots` slots may have.
    #[inline]
    fn max_load(slots: usize) -> usize {
        slots - slots / 4
    }

    impl<T> Table<T> {
        #[inline]
        pub(super) const fn new() -> Self {
            Self {
                entries: NonNull::dangling(),
                len: 0,
                slots: NonNull::dangling(),
                slot_count: 0,
                owns: PhantomData,
            }
        }

        /// The memory of the entries and of the slots.
        unsafe fn buffers(&self) -> (RawVec<Entry<T>>, RawVec<usize>) {
            let entries = unsafe { RawVec::from_parts(self.entries, self.capacity()) };
            (entries, unsafe { RawVec::from_parts(self.slots, self.slot_count) })
        }

        #[inline]
        fn entries(&self) -> &[Entry<T>] {
            unsafe { slice::from_raw_parts(self.entries.as_ptr(), self.len) }
        }

        #[inline]
        fn entries_mut(&mut self) -> &mut [Entry<T>] {
            unsafe { slice::from_raw_parts_mut(self.entries.as_ptr(), self.len) }
        }

        #[inline]
        fn slots(&self) -> &[usize] {
            unsafe { slice::from_raw_parts(self.slots.as_ptr(), self.slot_count) }
        }

        #[inline]
        fn slots_mut(&mut self) -> &mut [usize] {
            unsafe { slice::from_raw_parts_mut(self.slots.as_ptr(), self.slot_count) }
        }

        pub(super) fn with_capacity(capacity: usize) -> Self {
            let mut table = Self::new();
            table.reserve(capacity);
            table
        }

        #[inline]
        pub(super) fn len(&self) -> usize {
            self.len
        }

        #[inline]
        pub(super) fn capacity(&self) -> usize {
            max_load(self.slot_count)
        }

        /// The first slot for the hash.
        #[inline]
        fn home(&self, hash: usize) -> usize {
            hash >> (usize::BITS - self.slot_count.trailing_zeros())
        }

        /// The slot after `at`.
        #[inline]
        fn after(&self, at: usize) -> usize {
            (at + 1) & (self.slot_count - 1)
        }

        /// The index of an item with this hash for which `is_match` holds, and the item.
        #[inline]
        pub(super) fn find(
            &self,
            hash: u64,
            mut is_match: impl FnMut(&T) -> bool,
        ) -> Option<(usize, &T)> {
            if self.len == 0 {
                return None;
            }
            let hash = spread(hash);
            let mask = self.slot_count - 1;
            let tag = hash << self.slot_count.trailing_zeros();
            let mut at = self.home(hash);
            loop {
                // SAFETY: there are entries and thus slots, of which `home` and `after` name one.
                let slot = unsafe { *self.slots.as_ptr().add(at) };
                if slot == EMPTY {
                    return None;
                }
                let index = slot & mask;
                if slot ^ index == tag {
                    // SAFETY: a slot that is not empty has the index of an entry.
                    let item = unsafe { &(*self.entries.as_ptr().add(index)).item };
                    if is_match(item) {
                        return Some((index, item));
                    }
                }
                at = self.after(at);
            }
        }

        /// The slot of the entry at `index`.
        fn slot_of(&self, index: usize) -> usize {
            let mask = self.slot_count - 1;
            let mut at = self.home(self.entries()[index].hash);
            while self.slots()[at] & mask != index {
                at = self.after(at);
            }
            at
        }

        /// Gives the entry at `index` a slot.
        fn link(&mut self, index: usize) {
            let hash = self.entries()[index].hash;
            let mut at = self.home(hash);
            while self.slots()[at] != EMPTY {
                at = self.after(at);
            }
            self.slots_mut()[at] = hash << self.slot_count.trailing_zeros() | index;
        }

        #[inline]
        pub(super) fn get(&self, index: usize) -> &T {
            &self.entries()[index].item
        }

        #[inline]
        pub(super) fn get_mut(&mut self, index: usize) -> &mut T {
            &mut self.entries_mut()[index].item
        }

        /// Adds an item that the table does not have, and returns its index.
        pub(super) fn insert(&mut self, hash: u64, item: T) -> usize {
            let index = self.len;
            if index == self.capacity() {
                self.reserve(1);
            }
            let hash = spread(hash);
            unsafe { self.entries.add(index).write(Entry { hash, item }) };
            self.len += 1;
            self.link(index);
            index
        }

        /// Removes the item at `index`, which the last one takes.
        pub(super) fn remove(&mut self, index: usize) -> T {
            let mask = self.slot_count - 1;
            let mut hole = self.slot_of(index);
            let mut at = hole;
            loop {
                at = self.after(at);
                let slot = self.slots()[at];
                if slot == EMPTY {
                    break;
                }
                // An entry moves into the hole unless its first slot is after the hole.
                let home = self.home(self.entries()[slot & mask].hash);
                if at.wrapping_sub(home) & mask >= at.wrapping_sub(hole) & mask {
                    self.slots_mut()[hole] = slot;
                    hole = at;
                }
            }
            self.slots_mut()[hole] = EMPTY;
            let last = self.len - 1;
            if index != last {
                let at = self.slot_of(last);
                self.slots_mut()[at] ^= last ^ index;
                self.entries_mut().swap(index, last);
            }
            self.len = last;
            unsafe { self.entries.add(last).read() }.item
        }

        /// Gives the table memory for `capacity` entries, or for those that it has.
        fn resize(&mut self, capacity: usize) -> Result<(), TryReserveError> {
            let count = capacity.max(self.len).checked_mul(4).map(|n| n.div_ceil(3));
            let Some(count) = count.and_then(usize::checked_next_power_of_two) else {
                return Err(TryReserveErrorKind::CapacityOverflow.into());
            };
            let count = count.max(MIN_SLOTS);
            let mut slots = RawVec::new();
            slots.resize(count)?;
            let (entries, old_slots) = unsafe { self.buffers() };
            let mut entries = ManuallyDrop::new(entries);
            let old_slots = ManuallyDrop::new(old_slots);
            entries.resize(max_load(count))?;
            drop(ManuallyDrop::into_inner(old_slots));
            self.entries = entries.ptr();
            self.slots = ManuallyDrop::new(slots).ptr();
            self.slot_count = count;
            self.slots_mut().fill(EMPTY);
            for index in 0..self.len {
                self.link(index);
            }
            Ok(())
        }

        pub(super) fn try_reserve(&mut self, additional: usize) -> Result<(), TryReserveError> {
            let Some(needed) = self.len.checked_add(additional) else {
                return Err(TryReserveErrorKind::CapacityOverflow.into());
            };
            match needed <= self.capacity() {
                true => Ok(()),
                false => self.resize(needed.max(self.capacity() + 1)),
            }
        }

        pub(super) fn reserve(&mut self, additional: usize) {
            let Err(e) = self.try_reserve(additional) else {
                return;
            };
            match e.kind() {
                TryReserveErrorKind::CapacityOverflow => panic!("Hash table capacity overflow"),
                TryReserveErrorKind::AllocError { layout, .. } => handle_alloc_error(layout),
            }
        }

        pub(super) fn shrink_to(&mut self, capacity: usize) {
            let capacity = capacity.max(self.len);
            if capacity == 0 {
                *self = Self::new();
            } else if capacity <= self.capacity() / 2 {
                // Without memory for the smaller table, it stays as it is.
                let _ = self.resize(capacity);
            }
        }

        /// Removes all items.
        pub(super) fn drain(&mut self) -> Drain<'_, T> {
            if self.len != 0 {
                self.slots_mut().fill(EMPTY);
            }
            let (entries, len) = (self.entries.as_ptr(), self.len);
            self.len = 0;
            let all = unsafe { Vec::from_raw_parts(entries, len, self.capacity()) };
            Drain {
                items: ManuallyDrop::new(all.into_iter()),
                table: PhantomData,
            }
        }

        #[inline]
        pub(super) fn iter(&self) -> slice::Iter<'_, Entry<T>> {
            self.entries().iter()
        }


        pub(super) fn into_iter(self) -> vec::IntoIter<Entry<T>> {
            let this = ManuallyDrop::new(self);
            let (entries, slots) = unsafe { this.buffers() };
            drop(slots);
            let (entries, capacity) = (ManuallyDrop::new(entries).as_ptr(), this.capacity());
            unsafe { Vec::from_raw_parts(entries, this.len, capacity) }.into_iter()
        }

        #[inline]
        pub(super) fn extract(&mut self) -> Extract<'_, T> {
            let left = self.len;
            Extract { table: self, left }
        }
    }

    impl<K, V> Table<(K, V)> {
        #[inline]
        pub(super) fn pairs_mut(&mut self) -> PairsMut<'_, K, V> {
            PairsMut { next: self.entries, left: self.len, pairs: PhantomData }
        }
    }

    unsafe impl<#[may_dangle] T> Drop for Table<T> {
        fn drop(&mut self) {
            let buffers = unsafe { self.buffers() };
            unsafe { ptr::drop_in_place(self.entries_mut()) };
            drop(buffers);
        }
    }

    impl<T: Clone> Clone for Table<T> {
        fn clone(&self) -> Self {
            let mut copy = Self::with_capacity(self.capacity());
            for entry in self.entries() {
                unsafe { copy.entries.add(copy.len).write(entry.clone()) };
                copy.len += 1;
            }
            copy.slots_mut().copy_from_slice(self.slots());
            copy
        }
    }

    /// The items that were in a table, which keeps its memory.
    pub(super) struct Drain<'a, T: 'a> {
        items: ManuallyDrop<vec::IntoIter<Entry<T>>>,
        table: PhantomData<&'a ()>,
    }
    impl<T> Drain<'_, T> {
        pub(super) fn as_slice(&self) -> &[Entry<T>] {
            self.items.as_slice()
        }
    }
    impl<T> Iterator for Drain<'_, T> {
        type Item = Entry<T>;
        #[inline]
        fn next(&mut self) -> Option<Entry<T>> {
            self.items.next()
        }
        #[inline]
        fn size_hint(&self) -> (usize, Option<usize>) {
            self.items.size_hint()
        }
    }
    impl<T> ExactSizeIterator for Drain<'_, T> {}
    impl<T> Drop for Drain<'_, T> {
        fn drop(&mut self) {
            unsafe { ptr::drop_in_place(self.items.as_mut_slice()) };
        }
    }

    /// Goes over a table of pairs, whose values can be changed. Unlike `slice::IterMut` it is
    /// covariant in the type of the keys.
    pub(super) struct PairsMut<'a, K, V> {
        next: NonNull<Entry<(K, V)>>,
        left: usize,
        pairs: PhantomData<(&'a K, &'a mut V)>,
    }
    unsafe impl<K: Send, V: Send> Send for PairsMut<'_, K, V> {}
    unsafe impl<K: Sync, V: Sync> Sync for PairsMut<'_, K, V> {}
    impl<K, V> PairsMut<'_, K, V> {
        pub(super) fn as_slice(&self) -> &[Entry<(K, V)>] {
            unsafe { slice::from_raw_parts(self.next.as_ptr(), self.left) }
        }
    }
    impl<'a, K, V> Iterator for PairsMut<'a, K, V> {
        type Item = (&'a K, &'a mut V);
        #[inline]
        fn next(&mut self) -> Option<Self::Item> {
            self.left = self.left.checked_sub(1)?;
            let entry = self.next;
            unsafe {
                self.next = entry.add(1);
                let (key, value) = &mut (*entry.as_ptr()).item;
                Some((key, value))
            }
        }
        #[inline]
        fn size_hint(&self) -> (usize, Option<usize>) {
            (self.left, Some(self.left))
        }
    }
    impl<K, V> ExactSizeIterator for PairsMut<'_, K, V> {}
    impl<K, V> Default for PairsMut<'_, K, V> {
        fn default() -> Self {
            Self { next: NonNull::dangling(), left: 0, pairs: PhantomData }
        }
    }

    /// Goes from the last item to the first, so an item that takes the place of a removed one has
    /// been seen.
    pub(super) struct Extract<'a, T> {
        table: &'a mut Table<T>,
        pub(super) left: usize,
    }

    impl<T> Extract<'_, T> {
        /// Removes the next item for which `pred` holds.
        pub(super) fn next(&mut self, mut pred: impl FnMut(&mut T) -> bool) -> Option<T> {
            while self.left > 0 {
                self.left -= 1;
                if pred(self.table.get_mut(self.left)) {
                    return Some(self.table.remove(self.left));
                }
            }
            None
        }
    }
}

mod __hash_map {
    use self::Entry::{Occupied, Vacant};
    use crate::__hash_table::{self as table, Table};
    use crate::__try_reserve::TryReserveError;
    use crate::borrow::Borrow;
    use crate::fmt;
    use crate::hash::{BuildHasher, Hash};
    pub use crate::hash::{DefaultHasher, RandomState};
    use crate::iter::FusedIterator;
    use crate::mem;
    use crate::ops::Index;

    #[badc_allocator_parameter]
    pub struct HashMap<K, V, S = RandomState> {
        table: Table<(K, V)>,
        hash_builder: S,
    }

    impl<K, V> HashMap<K, V, RandomState> {
        #[inline]
        pub fn new() -> Self {
            Self::default()
        }

        #[inline]
        pub fn with_capacity(capacity: usize) -> Self {
            Self::with_capacity_and_hasher(capacity, Default::default())
        }
    }

    impl<K, V, S> HashMap<K, V, S> {
        #[inline]
        pub const fn with_hasher(hash_builder: S) -> Self {
            Self {
                table: Table::new(),
                hash_builder,
            }
        }

        #[inline]
        pub fn with_capacity_and_hasher(capacity: usize, hash_builder: S) -> Self {
            Self {
                table: Table::with_capacity(capacity),
                hash_builder,
            }
        }

        #[inline]
        pub fn capacity(&self) -> usize {
            self.table.capacity()
        }

        #[inline]
        pub fn keys(&self) -> Keys<'_, K, V> {
            let inner = self.table.iter();
            Keys { inner }
        }

        #[inline]
        pub fn into_keys(self) -> IntoKeys<K, V> {
            let inner = self.table.into_iter();
            IntoKeys { inner }
        }

        #[inline]
        pub fn values(&self) -> Values<'_, K, V> {
            let inner = self.table.iter();
            Values { inner }
        }

        #[inline]
        pub fn values_mut(&mut self) -> ValuesMut<'_, K, V> {
            let inner = self.table.pairs_mut();
            ValuesMut { inner }
        }

        #[inline]
        pub fn into_values(self) -> IntoValues<K, V> {
            let inner = self.table.into_iter();
            IntoValues { inner }
        }

        #[inline]
        pub fn iter(&self) -> Iter<'_, K, V> {
            let inner = self.table.iter();
            Iter { inner }
        }

        #[inline]
        pub fn iter_mut(&mut self) -> IterMut<'_, K, V> {
            let inner = self.table.pairs_mut();
            IterMut { inner }
        }

        #[inline]
        pub fn len(&self) -> usize {
            self.table.len()
        }

        #[inline]
        pub fn is_empty(&self) -> bool {
            self.table.len() == 0
        }

        #[inline]
        pub fn drain(&mut self) -> Drain<'_, K, V> {
            let inner = self.table.drain();
            Drain { inner }
        }

        #[inline]
        pub fn extract_if<F>(&mut self, pred: F) -> ExtractIf<'_, K, V, F>
        where
            F: FnMut(&K, &mut V) -> bool,
        {
            let inner = self.table.extract();
            ExtractIf { inner, pred }
        }

        #[inline]
        pub fn retain<F>(&mut self, mut f: F)
        where
            F: FnMut(&K, &mut V) -> bool,
        {
            self.extract_if(|k, v| !f(k, v)).for_each(drop);
        }

        #[inline]
        pub fn clear(&mut self) {
            self.table.drain();
        }

        #[inline]
        pub fn hasher(&self) -> &S {
            &self.hash_builder
        }
    }

    impl<K: Eq + Hash, V, S: BuildHasher> HashMap<K, V, S> {
        #[inline]
        pub fn reserve(&mut self, additional: usize) {
            self.table.reserve(additional);
        }

        #[inline]
        pub fn try_reserve(&mut self, additional: usize) -> Result<(), TryReserveError> {
            self.table.try_reserve(additional)
        }

        #[inline]
        pub fn shrink_to_fit(&mut self) {
            self.table.shrink_to(0);
        }

        #[inline]
        pub fn shrink_to(&mut self, min_capacity: usize) {
            self.table.shrink_to(min_capacity);
        }

        /// The index of the entry with the key, and the entry.
        #[inline]
        fn find<Q>(&self, k: &Q) -> Option<(usize, &(K, V))>
        where
            K: Borrow<Q>,
            Q: ?Sized + Hash + Eq,
        {
            if self.is_empty() {
                return None;
            }
            let hash = self.hash_builder.hash_one(k);
            self.table.find(hash, |(key, _)| k == key.borrow())
        }

        #[inline]
        pub fn entry(&mut self, key: K) -> Entry<'_, K, V> {
            let hash = self.hash_builder.hash_one(&key);
            let table = &mut self.table;
            match table.find(hash, |(k, _)| *k == key) {
                Some((index, _)) => Occupied(OccupiedEntry { table, index }),
                None => Vacant(VacantEntry { table, hash, key }),
            }
        }

        #[inline]
        pub fn get<Q>(&self, k: &Q) -> Option<&V>
        where
            K: Borrow<Q>,
            Q: ?Sized + Hash + Eq,
        {
            let (_, (_, value)) = self.find(k)?;
            Some(value)
        }

        #[inline]
        pub fn get_key_value<Q>(&self, k: &Q) -> Option<(&K, &V)>
        where
            K: Borrow<Q>,
            Q: ?Sized + Hash + Eq,
        {
            let (_, (key, value)) = self.find(k)?;
            Some((key, value))
        }

        pub fn get_disjoint_mut<Q, const N: usize>(&mut self, ks: [&Q; N]) -> [Option<&'_ mut V>; N]
        where
            K: Borrow<Q>,
            Q: ?Sized + Hash + Eq,
        {
            let found = ks.map(|k| self.find(k).map(|(index, _)| index));
            for (i, index) in found.iter().enumerate() {
                if index.is_some() && found[..i].contains(index) {
                    panic!("duplicate keys found");
                }
            }
            // SAFETY: the indexes are different.
            unsafe { self.values_at(found) }
        }

        pub unsafe fn get_disjoint_unchecked_mut<Q, const N: usize>(
            &mut self,
            ks: [&Q; N],
        ) -> [Option<&'_ mut V>; N]
        where
            K: Borrow<Q>,
            Q: ?Sized + Hash + Eq,
        {
            let found = ks.map(|k| self.find(k).map(|(index, _)| index));
            // SAFETY: the caller guarantees that the keys are different.
            unsafe { self.values_at(found) }
        }

        /// The values of the entries, which must be different ones.
        unsafe fn values_at<const N: usize>(
            &mut self,
            found: [Option<usize>; N],
        ) -> [Option<&'_ mut V>; N] {
            let table: *mut Table<(K, V)> = &mut self.table;
            // SAFETY: no two references are to the same entry.
            found.map(|index| index.map(|i| unsafe { &mut (*table).get_mut(i).1 }))
        }

        #[inline]
        pub fn contains_key<Q>(&self, k: &Q) -> bool
        where
            K: Borrow<Q>,
            Q: ?Sized + Hash + Eq,
        {
            self.find(k).is_some()
        }

        #[inline]
        pub fn get_mut<Q>(&mut self, k: &Q) -> Option<&mut V>
        where
            K: Borrow<Q>,
            Q: ?Sized + Hash + Eq,
        {
            let (index, _) = self.find(k)?;
            Some(&mut self.table.get_mut(index).1)
        }

        #[inline]
        pub fn insert(&mut self, k: K, v: V) -> Option<V> {
            let hash = self.hash_builder.hash_one(&k);
            match self.table.find(hash, |(key, _)| k == *key) {
                Some((index, _)) => Some(mem::replace(&mut self.table.get_mut(index).1, v)),
                None => {
                    self.table.insert(hash, (k, v));
                    None
                }
            }
        }

        pub fn try_insert(&mut self, key: K, value: V) -> Result<&mut V, OccupiedError<'_, K, V>> {
            let hash = self.hash_builder.hash_one(&key);
            let table = &mut self.table;
            match table.find(hash, |(k, _)| *k == key) {
                Some((index, _)) => Err(OccupiedError {
                    entry: OccupiedEntry { table, index },
                    key,
                    value,
                }),
                None => {
                    let index = table.insert(hash, (key, value));
                    Ok(&mut table.get_mut(index).1)
                }
            }
        }

        #[inline]
        pub fn remove<Q>(&mut self, k: &Q) -> Option<V>
        where
            K: Borrow<Q>,
            Q: ?Sized + Hash + Eq,
        {
            let (_, value) = self.remove_entry(k)?;
            Some(value)
        }

        #[inline]
        pub fn remove_entry<Q>(&mut self, k: &Q) -> Option<(K, V)>
        where
            K: Borrow<Q>,
            Q: ?Sized + Hash + Eq,
        {
            let (index, _) = self.find(k)?;
            Some(self.table.remove(index))
        }
    }

    impl<K: Clone, V: Clone, S: Clone> Clone for HashMap<K, V, S> {
        #[inline]
        fn clone(&self) -> Self {
            Self {
                table: self.table.clone(),
                hash_builder: self.hash_builder.clone(),
            }
        }
    }

    impl<K: Eq + Hash, V: PartialEq, S: BuildHasher> PartialEq for HashMap<K, V, S> {
        fn eq(&self, other: &Self) -> bool {
            self.len() == other.len()
                && self.iter().all(|(k, v)| other.get(k).is_some_and(|x| *v == *x))
        }
    }

    impl<K: Eq + Hash, V: Eq, S: BuildHasher> Eq for HashMap<K, V, S> {}

    impl<K: fmt::Debug, V: fmt::Debug, S> fmt::Debug for HashMap<K, V, S> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_map().entries(self.iter()).finish()
        }
    }

    const impl<K, V, S: Default> Default for HashMap<K, V, S> {
        #[inline]
        fn default() -> Self {
            Self::with_hasher(Default::default())
        }
    }

    impl<K, Q, V, S> Index<&Q> for HashMap<K, V, S>
    where
        K: Eq + Hash + Borrow<Q>,
        Q: ?Sized + Eq + Hash,
        S: BuildHasher,
    {
        type Output = V;

        #[inline]
        fn index(&self, key: &Q) -> &V {
            self.get(key).expect("no entry found for key")
        }
    }

    impl<K: Eq + Hash, V, const N: usize> From<[(K, V); N]> for HashMap<K, V, RandomState> {
        fn from(arr: [(K, V); N]) -> Self {
            Self::from_iter(arr)
        }
    }

    impl<K: Eq + Hash, V, S: BuildHasher + Default> FromIterator<(K, V)> for HashMap<K, V, S> {
        fn from_iter<I: IntoIterator<Item = (K, V)>>(iter: I) -> Self {
            let mut map = Self::with_hasher(Default::default());
            map.extend(iter);
            map
        }
    }

    impl<K: Eq + Hash, V, S: BuildHasher> Extend<(K, V)> for HashMap<K, V, S> {
        fn extend<I: IntoIterator<Item = (K, V)>>(&mut self, iter: I) {
            let iter = iter.into_iter();
            self.extend_reserve(iter.size_hint().0);
            iter.for_each(|(k, v)| {
                self.insert(k, v);
            });
        }

        #[inline]
        fn extend_one(&mut self, (k, v): (K, V)) {
            self.insert(k, v);
        }

        /// Keys can be there already, or be given more than once.
        #[inline]
        fn extend_reserve(&mut self, additional: usize) {
            self.reserve(match self.is_empty() {
                true => additional,
                false => additional.div_ceil(2),
            });
        }
    }

    impl<'a, K: Eq + Hash + Copy, V: Copy, S: BuildHasher> Extend<(&'a K, &'a V)>
        for HashMap<K, V, S>
    {
        #[inline]
        fn extend<I: IntoIterator<Item = (&'a K, &'a V)>>(&mut self, iter: I) {
            self.extend(iter.into_iter().map(|(&k, &v)| (k, v)));
        }

        #[inline]
        fn extend_one(&mut self, (&k, &v): (&'a K, &'a V)) {
            self.insert(k, v);
        }

        #[inline]
        fn extend_reserve(&mut self, additional: usize) {
            Extend::<(K, V)>::extend_reserve(self, additional);
        }
    }

    type Slice<'a, K, V> = crate::slice::Iter<'a, table::Entry<(K, V)>>;
    type Owned<K, V> = crate::vec::IntoIter<table::Entry<(K, V)>>;

    __hash_iterators! {
        Iter<'a, K, V> = Slice<'a, K, V>,
            e => (&e.item.0, &e.item.1), (&'a K, &'a V), (&e.item.0, &e.item.1), K V;
        IterMut<'a, K, V> = table::PairsMut<'a, K, V>,
            e => e, (&'a K, &'a mut V), (&e.item.0, &e.item.1), K V;
        IntoIter<K, V> = Owned<K, V>, e => e.item, (K, V), (&e.item.0, &e.item.1), K V;
        Keys<'a, K, V> = Slice<'a, K, V>, e => &e.item.0, &'a K, &e.item.0, K;
        Values<'a, K, V> = Slice<'a, K, V>, e => &e.item.1, &'a V, &e.item.1, V;
        ValuesMut<'a, K, V> = table::PairsMut<'a, K, V>, e => e.1, &'a mut V, &e.item.1, V;
        IntoKeys<K, V> = Owned<K, V>, e => e.item.0, K, &e.item.0, K;
        IntoValues<K, V> = Owned<K, V>, e => e.item.1, V, &e.item.1, V;
        Drain<'a, K, V> = table::Drain<'a, (K, V)>,
            e => e.item, (K, V), (&e.item.0, &e.item.1), K V;
    }

    __hash_iterator_traits! {
        default Iter<'a, K, V> IterMut<'a, K, V> IntoIter<K, V> Keys<'a, K, V> Values<'a, K, V>
            ValuesMut<'a, K, V> IntoKeys<K, V> IntoValues<K, V>
    }
    __hash_iterator_traits! { clone Iter<'a, K, V> Keys<'a, K, V> Values<'a, K, V> }

    impl<'a, K, V, S> IntoIterator for &'a HashMap<K, V, S> {
        type Item = (&'a K, &'a V);
        type IntoIter = Iter<'a, K, V>;

        #[inline]
        fn into_iter(self) -> Iter<'a, K, V> {
            self.iter()
        }
    }

    impl<'a, K, V, S> IntoIterator for &'a mut HashMap<K, V, S> {
        type Item = (&'a K, &'a mut V);
        type IntoIter = IterMut<'a, K, V>;

        #[inline]
        fn into_iter(self) -> IterMut<'a, K, V> {
            self.iter_mut()
        }
    }

    impl<K, V, S> IntoIterator for HashMap<K, V, S> {
        type Item = (K, V);
        type IntoIter = IntoIter<K, V>;

        #[inline]
        fn into_iter(self) -> IntoIter<K, V> {
            let inner = self.table.into_iter();
            IntoIter { inner }
        }
    }

    pub struct ExtractIf<'a, K, V, F> {
        inner: table::Extract<'a, (K, V)>,
        pred: F,
    }

    impl<K, V, F: FnMut(&K, &mut V) -> bool> Iterator for ExtractIf<'_, K, V, F> {
        type Item = (K, V);

        fn next(&mut self) -> Option<(K, V)> {
            self.inner.next(|(k, v)| (self.pred)(k, v))
        }

        #[inline]
        fn size_hint(&self) -> (usize, Option<usize>) {
            (0, Some(self.inner.left))
        }
    }

    impl<K, V, F: FnMut(&K, &mut V) -> bool> FusedIterator for ExtractIf<'_, K, V, F> {}

    impl<K: fmt::Debug, V: fmt::Debug, F> fmt::Debug for ExtractIf<'_, K, V, F> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("ExtractIf").finish_non_exhaustive()
        }
    }

    pub enum Entry<'a, K, V> {
        Occupied(OccupiedEntry<'a, K, V>),
        Vacant(VacantEntry<'a, K, V>),
    }

    pub struct OccupiedEntry<'a, K, V> {
        table: &'a mut Table<(K, V)>,
        index: usize,
    }

    pub struct VacantEntry<'a, K, V> {
        table: &'a mut Table<(K, V)>,
        hash: u64,
        key: K,
    }

    /// The error of `try_insert` for a key that the map has.
    #[non_exhaustive]
    #[unstable(feature = "map_try_insert")]
    pub struct OccupiedError<'a, K, V> {
        pub entry: OccupiedEntry<'a, K, V>,
        /// The key that was not inserted.
        pub key: K,
        /// The value that was not inserted.
        pub value: V,
    }

    impl<K: fmt::Debug, V: fmt::Debug> fmt::Debug for Entry<'_, K, V> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Vacant(v) => f.debug_tuple("Entry").field(v).finish(),
                Occupied(o) => f.debug_tuple("Entry").field(o).finish(),
            }
        }
    }

    impl<K: fmt::Debug, V: fmt::Debug> fmt::Debug for OccupiedEntry<'_, K, V> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("OccupiedEntry")
                .field("key", self.key())
                .field("value", self.get())
                .finish_non_exhaustive()
        }
    }

    impl<K: fmt::Debug, V> fmt::Debug for VacantEntry<'_, K, V> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("VacantEntry").field(self.key()).finish()
        }
    }

    impl<K: fmt::Debug, V: fmt::Debug> fmt::Debug for OccupiedError<'_, K, V> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("OccupiedError")
                .field("key", self.entry.key())
                .field("uninserted_key", &self.key)
                .field("old_value", self.entry.get())
                .field("new_value", &self.value)
                .finish_non_exhaustive()
        }
    }

    impl<'a, K, V> Entry<'a, K, V> {
        #[inline]
        pub fn or_insert(self, default: V) -> &'a mut V {
            self.or_insert_with(|| default)
        }

        #[inline]
        pub fn or_insert_with<F: FnOnce() -> V>(self, default: F) -> &'a mut V {
            self.or_insert_with_key(|_| default())
        }

        #[inline]
        pub fn or_insert_with_key<F: FnOnce(&K) -> V>(self, default: F) -> &'a mut V {
            let Ok(value) = self.or_try_insert_with_key(|k| Ok::<V, !>(default(k)));
            value
        }

        #[inline]
        #[unstable(feature = "try_entry")]
        pub fn or_try_insert_with<F, E>(self, default: F) -> Result<&'a mut V, E>
        where
            F: FnOnce() -> Result<V, E>,
        {
            self.or_try_insert_with_key(|_| default())
        }

        #[inline]
        #[unstable(feature = "try_entry")]
        pub fn or_try_insert_with_key<F, E>(self, default: F) -> Result<&'a mut V, E>
        where
            F: FnOnce(&K) -> Result<V, E>,
        {
            match self {
                Occupied(entry) => Ok(entry.into_mut()),
                Vacant(entry) => {
                    let value = default(entry.key())?;
                    Ok(entry.insert(value))
                }
            }
        }

        #[inline]
        pub fn key(&self) -> &K {
            match self {
                Occupied(entry) => entry.key(),
                Vacant(entry) => entry.key(),
            }
        }

        #[inline]
        pub fn and_modify<F: FnOnce(&mut V)>(mut self, f: F) -> Self {
            if let Occupied(entry) = &mut self {
                f(entry.get_mut());
            }
            self
        }

        #[inline]
        pub fn insert_entry(self, value: V) -> OccupiedEntry<'a, K, V> {
            match self {
                Occupied(mut entry) => {
                    entry.insert(value);
                    entry
                }
                Vacant(entry) => entry.insert_entry(value),
            }
        }
    }

    impl<'a, K, V: Default> Entry<'a, K, V> {
        #[inline]
        pub fn or_default(self) -> &'a mut V {
            self.or_insert_with(Default::default)
        }
    }

    impl<'a, K, V> OccupiedEntry<'a, K, V> {
        #[inline]
        pub fn key(&self) -> &K {
            &self.table.get(self.index).0
        }

        #[inline]
        pub fn remove_entry(self) -> (K, V) {
            self.table.remove(self.index)
        }

        #[inline]
        pub fn get(&self) -> &V {
            &self.table.get(self.index).1
        }

        #[inline]
        pub fn get_mut(&mut self) -> &mut V {
            &mut self.table.get_mut(self.index).1
        }

        #[inline]
        pub fn into_mut(self) -> &'a mut V {
            &mut self.table.get_mut(self.index).1
        }

        #[inline]
        pub fn insert(&mut self, value: V) -> V {
            mem::replace(self.get_mut(), value)
        }

        #[inline]
        pub fn remove(self) -> V {
            self.remove_entry().1
        }
    }

    impl<'a, K, V> VacantEntry<'a, K, V> {
        #[inline]
        pub fn key(&self) -> &K {
            &self.key
        }

        #[inline]
        pub fn into_key(self) -> K {
            self.key
        }

        #[inline]
        pub fn insert(self, value: V) -> &'a mut V {
            self.insert_entry(value).into_mut()
        }

        #[inline]
        pub fn insert_entry(self, value: V) -> OccupiedEntry<'a, K, V> {
            let index = self.table.insert(self.hash, (self.key, value));
            OccupiedEntry {
                table: self.table,
                index,
            }
        }
    }
}

mod __hash_set {
    use self::Entry::{Occupied, Vacant};
    use crate::__hash_table::{self as table, Table};
    use crate::__try_reserve::TryReserveError;
    use crate::borrow::Borrow;
    use crate::fmt;
    use crate::hash::{BuildHasher, Hash, RandomState};
    use crate::iter::{Chain, FusedIterator};
    use crate::mem;
    use crate::ops::{BitAnd, BitOr, BitXor, Sub};

    #[badc_allocator_parameter]
    pub struct HashSet<T, S = RandomState> {
        table: Table<T>,
        hash_builder: S,
    }

    impl<T> HashSet<T, RandomState> {
        #[inline]
        pub fn new() -> Self {
            Self::default()
        }

        #[inline]
        pub fn with_capacity(capacity: usize) -> Self {
            Self::with_capacity_and_hasher(capacity, Default::default())
        }
    }

    impl<T, S> HashSet<T, S> {
        #[inline]
        pub const fn with_hasher(hasher: S) -> Self {
            Self {
                table: Table::new(),
                hash_builder: hasher,
            }
        }

        #[inline]
        pub fn with_capacity_and_hasher(capacity: usize, hasher: S) -> Self {
            Self {
                table: Table::with_capacity(capacity),
                hash_builder: hasher,
            }
        }

        #[inline]
        pub fn capacity(&self) -> usize {
            self.table.capacity()
        }

        #[inline]
        pub fn iter(&self) -> Iter<'_, T> {
            let inner = self.table.iter();
            Iter { inner }
        }

        #[inline]
        pub fn len(&self) -> usize {
            self.table.len()
        }

        #[inline]
        pub fn is_empty(&self) -> bool {
            self.table.len() == 0
        }

        #[inline]
        pub fn drain(&mut self) -> Drain<'_, T> {
            let inner = self.table.drain();
            Drain { inner }
        }

        #[inline]
        pub fn extract_if<F>(&mut self, pred: F) -> ExtractIf<'_, T, F>
        where
            F: FnMut(&T) -> bool,
        {
            let inner = self.table.extract();
            ExtractIf { inner, pred }
        }

        #[inline]
        pub fn retain<F>(&mut self, mut f: F)
        where
            F: FnMut(&T) -> bool,
        {
            self.extract_if(|x| !f(x)).for_each(drop);
        }

        #[inline]
        pub fn clear(&mut self) {
            self.table.drain();
        }

        #[inline]
        pub fn hasher(&self) -> &S {
            &self.hash_builder
        }
    }

    impl<T: Eq + Hash, S: BuildHasher> HashSet<T, S> {
        #[inline]
        pub fn reserve(&mut self, additional: usize) {
            self.table.reserve(additional);
        }

        #[inline]
        pub fn try_reserve(&mut self, additional: usize) -> Result<(), TryReserveError> {
            self.table.try_reserve(additional)
        }

        #[inline]
        pub fn shrink_to_fit(&mut self) {
            self.table.shrink_to(0);
        }

        #[inline]
        pub fn shrink_to(&mut self, min_capacity: usize) {
            self.table.shrink_to(min_capacity);
        }

        #[inline]
        pub fn difference<'a>(&'a self, other: &'a HashSet<T, S>) -> Difference<'a, T, S> {
            let iter = self.iter();
            Difference { iter, other }
        }

        #[inline]
        pub fn symmetric_difference<'a>(
            &'a self,
            other: &'a HashSet<T, S>,
        ) -> SymmetricDifference<'a, T, S> {
            let iter = self.difference(other).chain(other.difference(self));
            SymmetricDifference { iter }
        }

        #[inline]
        pub fn intersection<'a>(&'a self, other: &'a HashSet<T, S>) -> Intersection<'a, T, S> {
            let (smaller, other) = match self.len() <= other.len() {
                true => (self, other),
                false => (other, self),
            };
            let iter = smaller.iter();
            Intersection { iter, other }
        }

        #[inline]
        pub fn union<'a>(&'a self, other: &'a HashSet<T, S>) -> Union<'a, T, S> {
            let (larger, other) = match self.len() >= other.len() {
                true => (self, other),
                false => (other, self),
            };
            let iter = larger.iter().chain(other.difference(larger));
            Union { iter }
        }

        /// The index of the entry with the value, and the value.
        #[inline]
        fn find<Q>(&self, value: &Q) -> Option<(usize, &T)>
        where
            T: Borrow<Q>,
            Q: ?Sized + Hash + Eq,
        {
            if self.is_empty() {
                return None;
            }
            let hash = self.hash_builder.hash_one(value);
            self.table.find(hash, |x| value == x.borrow())
        }

        #[inline]
        pub fn contains<Q>(&self, value: &Q) -> bool
        where
            T: Borrow<Q>,
            Q: ?Sized + Hash + Eq,
        {
            self.find(value).is_some()
        }

        #[inline]
        pub fn get<Q>(&self, value: &Q) -> Option<&T>
        where
            T: Borrow<Q>,
            Q: ?Sized + Hash + Eq,
        {
            let (_, found) = self.find(value)?;
            Some(found)
        }

        #[inline]
        pub fn get_or_insert(&mut self, value: T) -> &T {
            let hash = self.hash_builder.hash_one(&value);
            let index = match self.table.find(hash, |x| value == *x) {
                Some((index, _)) => index,
                None => self.table.insert(hash, value),
            };
            self.table.get(index)
        }

        #[inline]
        pub fn get_or_insert_with<Q, F>(&mut self, value: &Q, f: F) -> &T
        where
            T: Borrow<Q>,
            Q: ?Sized + Hash + Eq,
            F: FnOnce(&Q) -> T,
        {
            let hash = self.hash_builder.hash_one(value);
            let index = match self.table.find(hash, |x| value == x.borrow()) {
                Some((index, _)) => index,
                None => {
                    let new = f(value);
                    assert!(
                        value == new.borrow(),
                        "key used for Entry creation is not equivalent to the one used for \
                         insertion"
                    );
                    self.table.insert(hash, new)
                }
            };
            self.table.get(index)
        }

        #[inline]
        pub fn entry(&mut self, value: T) -> Entry<'_, T, S> {
            let hash = self.hash_builder.hash_one(&value);
            match self.table.find(hash, |x| value == *x) {
                Some((index, _)) => Occupied(OccupiedEntry { set: self, index }),
                None => Vacant(VacantEntry {
                    set: self,
                    hash,
                    value,
                }),
            }
        }

        pub fn is_disjoint(&self, other: &HashSet<T, S>) -> bool {
            self.intersection(other).next().is_none()
        }

        pub fn is_subset(&self, other: &HashSet<T, S>) -> bool {
            self.len() <= other.len() && self.iter().all(|x| other.contains(x))
        }

        #[inline]
        pub fn is_superset(&self, other: &HashSet<T, S>) -> bool {
            other.is_subset(self)
        }

        #[inline]
        pub fn insert(&mut self, value: T) -> bool {
            let hash = self.hash_builder.hash_one(&value);
            let is_new = self.table.find(hash, |x| value == *x).is_none();
            if is_new {
                self.table.insert(hash, value);
            }
            is_new
        }

        #[inline]
        pub fn replace(&mut self, value: T) -> Option<T> {
            let hash = self.hash_builder.hash_one(&value);
            match self.table.find(hash, |x| value == *x) {
                Some((index, _)) => Some(mem::replace(self.table.get_mut(index), value)),
                None => {
                    self.table.insert(hash, value);
                    None
                }
            }
        }

        #[inline]
        pub fn remove<Q>(&mut self, value: &Q) -> bool
        where
            T: Borrow<Q>,
            Q: ?Sized + Hash + Eq,
        {
            self.take(value).is_some()
        }

        #[inline]
        pub fn take<Q>(&mut self, value: &Q) -> Option<T>
        where
            T: Borrow<Q>,
            Q: ?Sized + Hash + Eq,
        {
            let (index, _) = self.find(value)?;
            Some(self.table.remove(index))
        }
    }

    impl<T: Clone, S: Clone> Clone for HashSet<T, S> {
        #[inline]
        fn clone(&self) -> Self {
            Self {
                table: self.table.clone(),
                hash_builder: self.hash_builder.clone(),
            }
        }
    }

    impl<T: Eq + Hash, S: BuildHasher> PartialEq for HashSet<T, S> {
        fn eq(&self, other: &Self) -> bool {
            self.len() == other.len() && self.is_subset(other)
        }
    }

    impl<T: Eq + Hash, S: BuildHasher> Eq for HashSet<T, S> {}

    impl<T: fmt::Debug, S> fmt::Debug for HashSet<T, S> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_set().entries(self.iter()).finish()
        }
    }

    const impl<T, S: Default> Default for HashSet<T, S> {
        #[inline]
        fn default() -> Self {
            Self::with_hasher(Default::default())
        }
    }

    impl<T: Eq + Hash, const N: usize> From<[T; N]> for HashSet<T, RandomState> {
        fn from(arr: [T; N]) -> Self {
            Self::from_iter(arr)
        }
    }

    impl<T: Eq + Hash, S: BuildHasher + Default> FromIterator<T> for HashSet<T, S> {
        #[inline]
        fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
            let mut set = Self::with_hasher(Default::default());
            set.extend(iter);
            set
        }
    }

    impl<T: Eq + Hash, S: BuildHasher> Extend<T> for HashSet<T, S> {
        fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) {
            let iter = iter.into_iter();
            self.extend_reserve(iter.size_hint().0);
            iter.for_each(|x| {
                self.insert(x);
            });
        }

        #[inline]
        fn extend_one(&mut self, item: T) {
            self.insert(item);
        }

        /// Values can be there already, or be given more than once.
        #[inline]
        fn extend_reserve(&mut self, additional: usize) {
            self.reserve(match self.is_empty() {
                true => additional,
                false => additional.div_ceil(2),
            });
        }
    }

    impl<'a, T: 'a + Eq + Hash + Copy, S: BuildHasher> Extend<&'a T> for HashSet<T, S> {
        #[inline]
        fn extend<I: IntoIterator<Item = &'a T>>(&mut self, iter: I) {
            self.extend(iter.into_iter().copied());
        }

        #[inline]
        fn extend_one(&mut self, &item: &'a T) {
            self.insert(item);
        }

        #[inline]
        fn extend_reserve(&mut self, additional: usize) {
            Extend::<T>::extend_reserve(self, additional);
        }
    }

    macro_rules! operators {
        ($($trait:ident $method:ident = $operation:ident;)*) => { $(
            impl<T, S> $trait<&HashSet<T, S>> for &HashSet<T, S>
            where
                T: Eq + Hash + Clone,
                S: BuildHasher + Default,
            {
                type Output = HashSet<T, S>;

                fn $method(self, rhs: &HashSet<T, S>) -> HashSet<T, S> {
                    self.$operation(rhs).cloned().collect()
                }
            }
        )* };
    }

    operators! {
        BitOr bitor = union;
        BitAnd bitand = intersection;
        BitXor bitxor = symmetric_difference;
        Sub sub = difference;
    }

    __hash_iterators! {
        Iter<'a, K> = crate::slice::Iter<'a, table::Entry<K>>, e => &e.item, &'a K, &e.item, K;
        IntoIter<K> = crate::vec::IntoIter<table::Entry<K>>, e => e.item, K, &e.item, K;
        Drain<'a, K> = table::Drain<'a, K>, e => e.item, K, &e.item, K;
    }

    __hash_iterator_traits! { default Iter<'a, K> IntoIter<K> }
    __hash_iterator_traits! { clone Iter<'a, K> }

    impl<'a, T, S> IntoIterator for &'a HashSet<T, S> {
        type Item = &'a T;
        type IntoIter = Iter<'a, T>;

        #[inline]
        fn into_iter(self) -> Iter<'a, T> {
            self.iter()
        }
    }

    impl<T, S> IntoIterator for HashSet<T, S> {
        type Item = T;
        type IntoIter = IntoIter<T>;

        #[inline]
        fn into_iter(self) -> IntoIter<T> {
            let inner = self.table.into_iter();
            IntoIter { inner }
        }
    }

    pub struct ExtractIf<'a, T, F> {
        inner: table::Extract<'a, T>,
        pred: F,
    }

    impl<T, F: FnMut(&T) -> bool> Iterator for ExtractIf<'_, T, F> {
        type Item = T;

        fn next(&mut self) -> Option<T> {
            self.inner.next(|x| (self.pred)(x))
        }

        #[inline]
        fn size_hint(&self) -> (usize, Option<usize>) {
            (0, Some(self.inner.left))
        }
    }

    impl<T, F: FnMut(&T) -> bool> FusedIterator for ExtractIf<'_, T, F> {}

    impl<T: fmt::Debug, F> fmt::Debug for ExtractIf<'_, T, F> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("ExtractIf").finish_non_exhaustive()
        }
    }

    pub struct Intersection<'a, T, S> {
        iter: Iter<'a, T>,
        other: &'a HashSet<T, S>,
    }

    pub struct Difference<'a, T, S> {
        iter: Iter<'a, T>,
        other: &'a HashSet<T, S>,
    }

    pub struct SymmetricDifference<'a, T, S> {
        iter: Chain<Difference<'a, T, S>, Difference<'a, T, S>>,
    }

    pub struct Union<'a, T, S> {
        iter: Chain<Iter<'a, T>, Difference<'a, T, S>>,
    }

    /// The values of `iter` that `other` has, or those that it does not have.
    macro_rules! filters {
        ($($name:ident: $has:literal;)*) => { $(
            impl<'a, T: Eq + Hash, S: BuildHasher> Iterator for $name<'a, T, S> {
                type Item = &'a T;

                #[inline]
                fn next(&mut self) -> Option<&'a T> {
                    self.iter.find(|x| self.other.contains(*x) == $has)
                }

                #[inline]
                fn size_hint(&self) -> (usize, Option<usize>) {
                    (0, Some(self.iter.len()))
                }

                #[inline]
                fn fold<B, F>(self, init: B, mut f: F) -> B
                where
                    F: FnMut(B, &'a T) -> B,
                {
                    self.iter.fold(init, |acc, x| match self.other.contains(x) == $has {
                        true => f(acc, x),
                        false => acc,
                    })
                }
            }
        )* };
    }

    filters! {
        Intersection: true;
        Difference: false;
    }

    /// The operations that are the iterator in their field `iter`.
    macro_rules! chains {
        ($($name:ident)*) => { $(
            impl<'a, T: Eq + Hash, S: BuildHasher> Iterator for $name<'a, T, S> {
                type Item = &'a T;

                #[inline]
                fn next(&mut self) -> Option<&'a T> {
                    self.iter.next()
                }

                #[inline]
                fn size_hint(&self) -> (usize, Option<usize>) {
                    self.iter.size_hint()
                }

                #[inline]
                fn fold<B, F>(self, init: B, f: F) -> B
                where
                    F: FnMut(B, &'a T) -> B,
                {
                    self.iter.fold(init, f)
                }
            }
        )* };
    }

    chains!(SymmetricDifference Union);

    macro_rules! operations {
        ($($name:ident { $($field:ident),+ })*) => { $(
            impl<T, S> Clone for $name<'_, T, S> {
                #[inline]
                fn clone(&self) -> Self {
                    Self { $($field: self.$field.clone()),+ }
                }
            }

            impl<T: Eq + Hash, S: BuildHasher> FusedIterator for $name<'_, T, S> {}

            impl<T, S> fmt::Debug for $name<'_, T, S>
            where
                T: fmt::Debug + Eq + Hash,
                S: BuildHasher,
            {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    f.debug_list().entries(self.clone()).finish()
                }
            }
        )* };
    }

    operations! {
        Intersection { iter, other }
        Difference { iter, other }
        SymmetricDifference { iter }
        Union { iter }
    }

    #[unstable(feature = "hash_set_entry")]
    pub enum Entry<'a, T, S> {
        Occupied(OccupiedEntry<'a, T, S>),
        Vacant(VacantEntry<'a, T, S>),
    }

    #[unstable(feature = "hash_set_entry")]
    pub struct OccupiedEntry<'a, T, S> {
        set: &'a mut HashSet<T, S>,
        index: usize,
    }

    #[unstable(feature = "hash_set_entry")]
    pub struct VacantEntry<'a, T, S> {
        set: &'a mut HashSet<T, S>,
        hash: u64,
        value: T,
    }

    impl<T: fmt::Debug, S> fmt::Debug for Entry<'_, T, S> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Vacant(v) => f.debug_tuple("Entry").field(v).finish(),
                Occupied(o) => f.debug_tuple("Entry").field(o).finish(),
            }
        }
    }

    impl<T: fmt::Debug, S> fmt::Debug for OccupiedEntry<'_, T, S> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("OccupiedEntry")
                .field("value", self.get())
                .finish()
        }
    }

    impl<T: fmt::Debug, S> fmt::Debug for VacantEntry<'_, T, S> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("VacantEntry").field(self.get()).finish()
        }
    }

    impl<'a, T, S> Entry<'a, T, S> {
        #[inline]
        pub fn insert(self) -> OccupiedEntry<'a, T, S>
        where
            T: Hash,
            S: BuildHasher,
        {
            match self {
                Occupied(entry) => entry,
                Vacant(entry) => entry.insert_entry(),
            }
        }

        #[inline]
        pub fn or_insert(self)
        where
            T: Hash,
            S: BuildHasher,
        {
            self.insert();
        }

        #[inline]
        pub fn get(&self) -> &T {
            match self {
                Occupied(entry) => entry.get(),
                Vacant(entry) => entry.get(),
            }
        }
    }

    impl<T, S> OccupiedEntry<'_, T, S> {
        #[inline]
        pub fn get(&self) -> &T {
            self.set.table.get(self.index)
        }

        #[inline]
        pub fn remove(self) -> T {
            self.set.table.remove(self.index)
        }
    }

    impl<'a, T, S> VacantEntry<'a, T, S> {
        #[inline]
        pub fn get(&self) -> &T {
            &self.value
        }

        #[inline]
        pub fn into_value(self) -> T {
            self.value
        }

        #[inline]
        pub fn insert(self)
        where
            T: Hash,
            S: BuildHasher,
        {
            self.insert_entry();
        }

        #[inline]
        fn insert_entry(self) -> OccupiedEntry<'a, T, S>
        where
            T: Hash,
            S: BuildHasher,
        {
            let index = self.set.table.insert(self.hash, self.value);
            OccupiedEntry {
                set: self.set,
                index,
            }
        }
    }
}
