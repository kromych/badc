pub mod collections {
    pub use crate::alloc::TryReserveError;
    pub use crate::ops::Bound;

    pub mod hash_map {
        use crate::borrow::Borrow;
        use crate::cmp::{Eq, PartialEq};
        use crate::hash::{BuildHasher, Hash, Hasher};
        use crate::option::Option;
        use crate::vec::Vec;

        pub use crate::hash::{DefaultHasher, RandomState};

        const EMPTY_BUCKET: usize = 0;
        const TOMBSTONE: usize = usize::MAX;

        pub struct HashMap<K, V, S = crate::hash::RandomState> {
            pub entries: Vec<(K, V)>,
            pub hashes: Vec<u64>,
            pub buckets: Vec<usize>,
            pub hasher: S,
        }

        impl<K, V> HashMap<K, V, RandomState> {
            pub fn new() -> HashMap<K, V, RandomState> {
                HashMap {
                    entries: Vec::new(),
                    hashes: Vec::new(),
                    buckets: Vec::new(),
                    hasher: RandomState::new(),
                }
            }

            pub fn with_capacity(capacity: usize) -> HashMap<K, V, RandomState> {
                HashMap::with_capacity_and_hasher(capacity, RandomState::new())
            }
        }

        impl<K, V, S> HashMap<K, V, S> {
            pub fn with_hasher(hash_builder: S) -> HashMap<K, V, S> {
                HashMap {
                    entries: Vec::new(),
                    hashes: Vec::new(),
                    buckets: Vec::new(),
                    hasher: hash_builder,
                }
            }

            pub fn with_capacity_and_hasher(capacity: usize, hash_builder: S) -> HashMap<K, V, S> {
                let mut m = HashMap {
                    entries: Vec::with_capacity(capacity),
                    hashes: Vec::with_capacity(capacity),
                    buckets: Vec::new(),
                    hasher: hash_builder,
                };
                if capacity > 0 {
                    let mut cap: usize = 8;
                    while cap < capacity * 2 {
                        cap *= 2;
                    }
                    m.buckets.resize(cap, EMPTY_BUCKET);
                }
                m
            }

            #[inline]
            pub fn len(&self) -> usize {
                self.entries.len()
            }

            #[inline]
            pub fn hasher(&self) -> &S {
                &self.hasher
            }

            #[inline]
            pub fn is_empty(&self) -> bool {
                self.entries.is_empty()
            }

            pub fn capacity(&self) -> usize {
                self.entries.capacity()
            }

            pub fn clear(&mut self) {
                self.entries.clear();
                self.hashes.clear();
                let mut i: usize = 0;
                while i < self.buckets.len() {
                    self.buckets[i] = EMPTY_BUCKET;
                    i += 1;
                }
            }

            pub fn drain(&mut self) -> crate::vec::IntoIter<(K, V)> {
                self.hashes.clear();
                let mut i: usize = 0;
                while i < self.buckets.len() {
                    self.buckets[i] = EMPTY_BUCKET;
                    i += 1;
                }
                crate::mem::replace(&mut self.entries, Vec::new()).into_iter()
            }

            pub fn retain<F: FnMut(&K, &mut V) -> bool>(&mut self, mut f: F) {
                let mut write: usize = 0;
                let n = self.entries.len();
                let mut read: usize = 0;
                while read < n {
                    let keep = {
                        let pair = &mut self.entries[read];
                        f(&pair.0, &mut pair.1)
                    };
                    if keep {
                        if write != read {
                            self.entries.swap(write, read);
                            self.hashes.swap(write, read);
                        }
                        write += 1;
                    }
                    read += 1;
                }
                self.entries.truncate(write);
                self.hashes.truncate(write);
                let bcap = self.buckets.len();
                if bcap > 0 {
                    let mut i: usize = 0;
                    while i < bcap {
                        self.buckets[i] = EMPTY_BUCKET;
                        i += 1;
                    }
                    let mask = bcap - 1;
                    let mut idx: usize = 0;
                    while idx < self.entries.len() {
                        let mut slot = (self.hashes[idx] as usize) & mask;
                        while self.buckets[slot] != EMPTY_BUCKET {
                            slot = (slot + 1) & mask;
                        }
                        self.buckets[slot] = idx + 1;
                        idx += 1;
                    }
                }
            }

            pub fn iter(&self) -> Iter<K, V> {
                Iter {
                    entries: self.entries.as_slice(),
                    idx: 0,
                }
            }

            pub fn iter_mut(&mut self) -> IterMut<K, V> {
                IterMut {
                    ptr: self.entries.as_mut_ptr(),
                    idx: 0,
                    len: self.entries.len(),
                }
            }

            pub fn keys(&self) -> Keys<K, V> {
                Keys {
                    entries: self.entries.as_slice(),
                    idx: 0,
                }
            }

            pub fn values(&self) -> Values<K, V> {
                Values {
                    entries: self.entries.as_slice(),
                    idx: 0,
                }
            }

            pub fn values_mut(&mut self) -> ValuesMut<K, V> {
                ValuesMut {
                    ptr: self.entries.as_mut_ptr(),
                    idx: 0,
                    len: self.entries.len(),
                }
            }

            pub fn into_keys(self) -> IntoKeys<K, V> {
                IntoKeys { inner: self.entries.into_iter() }
            }

            pub fn into_values(self) -> IntoValues<K, V> {
                IntoValues { inner: self.entries.into_iter() }
            }
        }

        impl<K: Eq + Hash, V, S: BuildHasher> HashMap<K, V, S> {
            #[inline]
            fn make_hash<Q: Hash>(&self, key: &Q) -> u64 {
                let mut h = BuildHasher::build_hasher(&self.hasher);
                Hash::hash(key, &mut h);
                Hasher::finish(&h)
            }

            fn rehash(&mut self, new_buckets: usize) {
                let mut cap: usize = 8;
                while cap < new_buckets {
                    cap *= 2;
                }
                let mut table = Vec::with_capacity(cap);
                table.resize(cap, EMPTY_BUCKET);
                let mask = cap - 1;
                let mut i: usize = 0;
                while i < self.entries.len() {
                    let h = self.hashes[i];
                    let mut slot = (h as usize) & mask;
                    while table[slot] != EMPTY_BUCKET {
                        slot = (slot + 1) & mask;
                    }
                    table[slot] = i + 1;
                    i += 1;
                }
                self.buckets = table;
            }

            pub fn reserve(&mut self, additional: usize) {
                let needed = self.entries.len().saturating_add(additional);
                if needed * 2 > self.buckets.len() {
                    self.rehash(needed.saturating_mul(2).max(8));
                }
            }

            pub fn try_reserve(
                &mut self,
                additional: usize,
            ) -> crate::result::Result<(), crate::alloc::TryReserveError> {
                self.reserve(additional);
                crate::result::Result::Ok(())
            }

            pub fn shrink_to_fit(&mut self) {}

            fn find_entry<Q: Hash + Eq>(&self, key: &Q) -> Option<(usize, usize)>
            where
                K: Borrow<Q>,
            {
                let bcap = self.buckets.len();
                if bcap == 0 {
                    return Option::None;
                }
                let h = self.make_hash(key);
                let mask = bcap - 1;
                let mut slot = (h as usize) & mask;
                let mut probes: usize = 0;
                while probes < bcap {
                    let b = self.buckets[slot];
                    if b == EMPTY_BUCKET {
                        return Option::None;
                    }
                    if b != TOMBSTONE {
                        let idx = b - 1;
                        if self.hashes[idx] == h && PartialEq::eq(<K as Borrow<Q>>::borrow(&self.entries[idx].0), key) {
                            return Option::Some((idx, slot));
                        }
                    }
                    slot = (slot + 1) & mask;
                    probes += 1;
                }
                Option::None
            }

            #[inline]
            pub fn get<Q: Hash + Eq>(&self, k: &Q) -> Option<&V>
            where
                K: Borrow<Q>,
            {
                match self.find_entry(k) {
                    Option::Some((idx, _)) => Option::Some(&self.entries[idx].1),
                    Option::None => Option::None,
                }
            }

            pub fn get_key_value<Q: Hash + Eq>(&self, k: &Q) -> Option<(&K, &V)>
            where
                K: Borrow<Q>,
            {
                match self.find_entry(k) {
                    Option::Some((idx, _)) => Option::Some((&self.entries[idx].0, &self.entries[idx].1)),
                    Option::None => Option::None,
                }
            }

            #[inline]
            pub fn get_mut<Q: Hash + Eq>(&mut self, k: &Q) -> Option<&mut V>
            where
                K: Borrow<Q>,
            {
                match self.find_entry(k) {
                    Option::Some((idx, _)) => Option::Some(&mut self.entries[idx].1),
                    Option::None => Option::None,
                }
            }

            pub fn get_disjoint_mut<Q: Hash + Eq, const N: usize>(
                &mut self,
                ks: [&Q; N],
            ) -> [Option<&mut V>; N]
            where
                K: Borrow<Q>,
            {
                let mut out = crate::mem::MaybeUninit::<[Option<&mut V>; N]>::uninit();
                let dst = out.as_mut_ptr() as *mut Option<&mut V>;
                let mut i: usize = 0;
                while i < N {
                    let val = match self.find_entry(ks[i]) {
                        Option::Some((idx, _)) => {
                            let mut j: usize = 0;
                            while j < i {
                                if let Option::Some((prev_idx, _)) = self.find_entry(ks[j]) {
                                    if prev_idx == idx {
                                        panic!("HashMap::get_disjoint_mut: duplicate keys");
                                    }
                                }
                                j += 1;
                            }
                            let ptr = unsafe { self.entries.as_mut_ptr().add(idx) };
                            Option::Some(unsafe { &mut (*ptr).1 })
                        }
                        Option::None => Option::None,
                    };
                    unsafe {
                        crate::ptr::write(dst.add(i), val);
                    }
                    i += 1;
                }
                unsafe { out.assume_init() }
            }

            #[inline]
            pub fn contains_key<Q: Hash + Eq>(&self, k: &Q) -> bool
            where
                K: Borrow<Q>,
            {
                self.find_entry(k).is_some()
            }

            pub fn insert(&mut self, k: K, v: V) -> Option<V> {
                if (self.entries.len() + 1) * 2 >= self.buckets.len() {
                    let next = if self.buckets.is_empty() { 8 } else { self.buckets.len() * 2 };
                    self.rehash(next);
                }
                let h = self.make_hash(&k);
                let bcap = self.buckets.len();
                let mask = bcap - 1;
                let mut slot = (h as usize) & mask;
                let mut first_tomb: Option<usize> = Option::None;
                let mut probes: usize = 0;
                while probes < bcap {
                    let b = self.buckets[slot];
                    if b == EMPTY_BUCKET {
                        let dst = match first_tomb {
                            Option::Some(t) => t,
                            Option::None => slot,
                        };
                        let idx = self.entries.len();
                        self.entries.push((k, v));
                        self.hashes.push(h);
                        self.buckets[dst] = idx + 1;
                        return Option::None;
                    }
                    if b == TOMBSTONE {
                        if first_tomb.is_none() {
                            first_tomb = Option::Some(slot);
                        }
                    } else {
                        let idx = b - 1;
                        if self.hashes[idx] == h && PartialEq::eq(&self.entries[idx].0, &k) {
                            return Option::Some(crate::mem::replace(&mut self.entries[idx].1, v));
                        }
                    }
                    slot = (slot + 1) & mask;
                    probes += 1;
                }
                self.rehash(bcap * 2);
                self.insert(k, v)
            }

            pub fn remove_entry<Q: Hash + Eq>(&mut self, k: &Q) -> Option<(K, V)>
            where
                K: Borrow<Q>,
            {
                let (idx, slot) = match self.find_entry(k) {
                    Option::Some(pair) => pair,
                    Option::None => return Option::None,
                };
                self.buckets[slot] = TOMBSTONE;
                let last = self.entries.len() - 1;
                let removed = self.entries.swap_remove(idx);
                let _ = self.hashes.swap_remove(idx);
                if idx != last {
                    let moved_h = self.hashes[idx];
                    let bcap = self.buckets.len();
                    let mask = bcap - 1;
                    let mut s = (moved_h as usize) & mask;
                    let mut probes: usize = 0;
                    while probes < bcap {
                        if self.buckets[s] == last + 1 {
                            self.buckets[s] = idx + 1;
                            break;
                        }
                        s = (s + 1) & mask;
                        probes += 1;
                    }
                }
                Option::Some(removed)
            }

            pub fn remove<Q: Hash + Eq>(&mut self, k: &Q) -> Option<V>
            where
                K: Borrow<Q>,
            {
                match self.remove_entry(k) {
                    Option::Some((_, v)) => Option::Some(v),
                    Option::None => Option::None,
                }
            }

            pub fn extract_if<F: FnMut(&K, &mut V) -> bool>(
                &mut self,
                mut pred: F,
            ) -> ExtractIf<K, V> {
                let mut extracted: Vec<(K, V)> = Vec::new();
                let mut i: usize = 0;
                while i < self.entries.len() {
                    let take = pred(&self.entries[i].0, &mut self.entries[i].1);
                    if take {
                        let last = self.entries.len() - 1;
                        let h = self.hashes[i];
                        let bcap = self.buckets.len();
                        if bcap > 0 {
                            let mask = bcap - 1;
                            let mut s = (h as usize) & mask;
                            let mut probes: usize = 0;
                            while probes < bcap {
                                if self.buckets[s] == i + 1 {
                                    self.buckets[s] = TOMBSTONE;
                                    break;
                                }
                                s = (s + 1) & mask;
                                probes += 1;
                            }
                        }
                        let removed = self.entries.swap_remove(i);
                        let _ = self.hashes.swap_remove(i);
                        if i != last && bcap > 0 {
                            let moved_h = self.hashes[i];
                            let mask = bcap - 1;
                            let mut s = (moved_h as usize) & mask;
                            let mut probes: usize = 0;
                            while probes < bcap {
                                if self.buckets[s] == last + 1 {
                                    self.buckets[s] = i + 1;
                                    break;
                                }
                                s = (s + 1) & mask;
                                probes += 1;
                            }
                        }
                        extracted.push(removed);
                    } else {
                        i += 1;
                    }
                }
                ExtractIf {
                    inner: extracted.into_iter(),
                }
            }

            fn __vacant_insert(raw: *mut u8, key: K, value: V) -> &mut V {
                unsafe {
                    let m = &mut *(raw as *mut HashMap<K, V, S>);
                    let _ = m.insert(key, value);
                    let idx = m.entries.len() - 1;
                    &mut m.entries[idx].1
                }
            }

            fn __vacant_insert_entry(raw: *mut u8, key: K, value: V) -> OccupiedEntry<K, V> {
                unsafe {
                    let m = &mut *(raw as *mut HashMap<K, V, S>);
                    let _ = m.insert(key, value);
                    let idx = m.entries.len() - 1;
                    let mut slot: usize = 0;
                    let bcap = m.buckets.len();
                    let mut s: usize = 0;
                    while s < bcap {
                        if m.buckets[s] == idx + 1 {
                            slot = s;
                            break;
                        }
                        s += 1;
                    }
                    OccupiedEntry {
                        entries: &mut m.entries as *mut Vec<(K, V)>,
                        hashes: &mut m.hashes as *mut Vec<u64>,
                        buckets: &mut m.buckets as *mut Vec<usize>,
                        idx,
                        slot,
                    }
                }
            }

            pub fn entry(&mut self, key: K) -> Entry<K, V> {
                match self.find_entry(&key) {
                    Option::Some((idx, slot)) => Entry::Occupied(OccupiedEntry {
                        entries: &mut self.entries as *mut Vec<(K, V)>,
                        hashes: &mut self.hashes as *mut Vec<u64>,
                        buckets: &mut self.buckets as *mut Vec<usize>,
                        idx,
                        slot,
                    }),
                    Option::None => Entry::Vacant(VacantEntry {
                        map: self as *mut HashMap<K, V, S> as *mut u8,
                        insert_fn: HashMap::<K, V, S>::__vacant_insert,
                        insert_entry_fn: HashMap::<K, V, S>::__vacant_insert_entry,
                        key,
                    }),
                }
            }

            pub fn try_insert(&mut self, key: K, value: V) -> Result<&mut V, OccupiedError<K, V>> {
                match self.entry(key) {
                    Entry::Occupied(entry) => Result::Err(OccupiedError { entry, value }),
                    Entry::Vacant(entry) => Result::Ok(entry.insert(value)),
                }
            }
        }

        pub struct ExtractIf<K, V> {
            inner: crate::vec::VecIntoIter<(K, V)>,
        }
        impl<K, V> crate::iter::Iterator for ExtractIf<K, V> {
            type Item = (K, V);
            fn next(&mut self) -> Option<(K, V)> {
                self.inner.next()
            }
            fn size_hint(&self) -> (usize, Option<usize>) {
                self.inner.size_hint()
            }
        }

        pub struct OccupiedEntry<K, V> {
            entries: *mut Vec<(K, V)>,
            hashes: *mut Vec<u64>,
            buckets: *mut Vec<usize>,
            idx: usize,
            slot: usize,
        }
        impl<K: core::fmt::Debug, V: core::fmt::Debug> core::fmt::Debug for OccupiedEntry<K, V> {
            fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
                f.write_str("OccupiedEntry")
            }
        }

        impl<K, V> OccupiedEntry<K, V> {
            pub fn key(&self) -> &K {
                unsafe { &(*self.entries)[self.idx].0 }
            }
            pub fn get(&self) -> &V {
                unsafe { &(*self.entries)[self.idx].1 }
            }
            pub fn get_mut(&mut self) -> &mut V {
                unsafe { &mut (*self.entries)[self.idx].1 }
            }
            pub fn into_mut(self) -> &mut V {
                unsafe { &mut (*self.entries)[self.idx].1 }
            }
            pub fn insert(&mut self, value: V) -> V {
                unsafe { crate::mem::replace(&mut (*self.entries)[self.idx].1, value) }
            }
            pub fn remove_entry(self) -> (K, V) {
                unsafe {
                    let entries = &mut *self.entries;
                    let hashes = &mut *self.hashes;
                    let buckets = &mut *self.buckets;
                    buckets[self.slot] = TOMBSTONE;
                    let last = entries.len() - 1;
                    let removed = entries.swap_remove(self.idx);
                    let _ = hashes.swap_remove(self.idx);
                    if self.idx != last {
                        let moved_h = hashes[self.idx];
                        let bcap = buckets.len();
                        let mask = bcap - 1;
                        let mut s = (moved_h as usize) & mask;
                        let mut probes: usize = 0;
                        while probes < bcap {
                            if buckets[s] == last + 1 {
                                buckets[s] = self.idx + 1;
                                break;
                            }
                            s = (s + 1) & mask;
                            probes += 1;
                        }
                    }
                    removed
                }
            }
            pub fn remove(self) -> V {
                self.remove_entry().1
            }
        }

        pub struct VacantEntry<K, V> {
            map: *mut u8,
            insert_fn: fn(*mut u8, K, V) -> &mut V,
            insert_entry_fn: fn(*mut u8, K, V) -> OccupiedEntry<K, V>,
            key: K,
        }

        impl<K, V> VacantEntry<K, V> {
            pub fn key(&self) -> &K {
                &self.key
            }
            pub fn into_key(self) -> K {
                self.key
            }
            pub fn insert(self, value: V) -> &mut V {
                (self.insert_fn)(self.map, self.key, value)
            }
            pub fn insert_entry(self, value: V) -> OccupiedEntry<K, V> {
                (self.insert_entry_fn)(self.map, self.key, value)
            }
        }

        #[non_exhaustive]
        pub struct OccupiedError<K, V> {
            pub entry: OccupiedEntry<K, V>,
            pub value: V,
        }

        pub enum Entry<K, V> {
            Occupied(OccupiedEntry<K, V>),
            Vacant(VacantEntry<K, V>),
        }

        impl<K, V> Entry<K, V> {
            pub fn or_insert(self, default: V) -> &mut V {
                match self {
                    Entry::Occupied(e) => e.into_mut(),
                    Entry::Vacant(e) => e.insert(default),
                }
            }
            pub fn or_insert_with<F: FnOnce() -> V>(self, default: F) -> &mut V {
                match self {
                    Entry::Occupied(e) => e.into_mut(),
                    Entry::Vacant(e) => e.insert(default()),
                }
            }
            pub fn or_insert_with_key<F: FnOnce(&K) -> V>(self, default: F) -> &mut V {
                match self {
                    Entry::Occupied(e) => e.into_mut(),
                    Entry::Vacant(e) => {
                        let v = default(e.key());
                        e.insert(v)
                    }
                }
            }
            pub fn or_default(self) -> &mut V
            where
                V: crate::default::Default,
            {
                match self {
                    Entry::Occupied(e) => e.into_mut(),
                    Entry::Vacant(e) => e.insert(V::default()),
                }
            }
            pub fn and_modify<F: FnOnce(&mut V)>(mut self, f: F) -> Entry<K, V> {
                match &mut self {
                    Entry::Occupied(e) => f(e.get_mut()),
                    Entry::Vacant(_) => {}
                }
                self
            }
            pub fn key(&self) -> &K {
                match self {
                    Entry::Occupied(e) => e.key(),
                    Entry::Vacant(e) => e.key(),
                }
            }
            pub fn insert_entry(self, value: V) -> OccupiedEntry<K, V> {
                match self {
                    Entry::Occupied(mut e) => {
                        let _ = e.insert(value);
                        e
                    }
                    Entry::Vacant(e) => e.insert_entry(value),
                }
            }
        }

        pub struct Iter<K, V> {
            entries: &[(K, V)],
            idx: usize,
        }
        impl<K, V> crate::clone::Clone for Iter<K, V> {
            fn clone(&self) -> Iter<K, V> {
                Iter { entries: self.entries, idx: self.idx }
            }
        }
        impl<K, V> crate::iter::Iterator for Iter<K, V> {
            type Item = (&K, &V);
            fn next(&mut self) -> Option<(&K, &V)> {
                if self.idx < self.entries.len() {
                    let i = self.idx;
                    self.idx += 1;
                    Option::Some((&self.entries[i].0, &self.entries[i].1))
                } else {
                    Option::None
                }
            }
            fn size_hint(&self) -> (usize, Option<usize>) {
                let rem = self.entries.len() - self.idx;
                (rem, Option::Some(rem))
            }
        }
        impl<K, V> crate::iter::ExactSizeIterator for Iter<K, V> {
            fn len(&self) -> usize {
                self.entries.len() - self.idx
            }
        }

        pub struct IterMut<K, V> {
            ptr: *mut (K, V),
            idx: usize,
            len: usize,
        }
        impl<K, V> crate::iter::Iterator for IterMut<K, V> {
            type Item = (&K, &mut V);
            fn next(&mut self) -> Option<(&K, &mut V)> {
                if self.idx < self.len {
                    let i = self.idx;
                    self.idx += 1;
                    let elem_sz = crate::mem::size_of::<(K, V)>();
                    let p = ((self.ptr as usize) + i * elem_sz) as *mut (K, V);
                    unsafe { Option::Some((&(*p).0, &mut (*p).1)) }
                } else {
                    Option::None
                }
            }
            fn size_hint(&self) -> (usize, Option<usize>) {
                let rem = self.len - self.idx;
                (rem, Option::Some(rem))
            }
        }
        impl<K, V> crate::iter::ExactSizeIterator for IterMut<K, V> {
            fn len(&self) -> usize {
                self.len - self.idx
            }
        }

        pub struct Keys<K, V> {
            entries: &[(K, V)],
            idx: usize,
        }
        impl<K, V> crate::clone::Clone for Keys<K, V> {
            fn clone(&self) -> Keys<K, V> {
                Keys { entries: self.entries, idx: self.idx }
            }
        }
        impl<K, V> crate::iter::Iterator for Keys<K, V> {
            type Item = &K;
            fn next(&mut self) -> Option<&K> {
                if self.idx < self.entries.len() {
                    let i = self.idx;
                    self.idx += 1;
                    Option::Some(&self.entries[i].0)
                } else {
                    Option::None
                }
            }
            fn size_hint(&self) -> (usize, Option<usize>) {
                let rem = self.entries.len() - self.idx;
                (rem, Option::Some(rem))
            }
        }
        impl<K, V> crate::iter::ExactSizeIterator for Keys<K, V> {
            fn len(&self) -> usize {
                self.entries.len() - self.idx
            }
        }

        pub struct Values<K, V> {
            entries: &[(K, V)],
            idx: usize,
        }
        impl<K, V> crate::clone::Clone for Values<K, V> {
            fn clone(&self) -> Values<K, V> {
                Values { entries: self.entries, idx: self.idx }
            }
        }
        impl<K, V> crate::iter::Iterator for Values<K, V> {
            type Item = &V;
            fn next(&mut self) -> Option<&V> {
                if self.idx < self.entries.len() {
                    let i = self.idx;
                    self.idx += 1;
                    Option::Some(&self.entries[i].1)
                } else {
                    Option::None
                }
            }
            fn size_hint(&self) -> (usize, Option<usize>) {
                let rem = self.entries.len() - self.idx;
                (rem, Option::Some(rem))
            }
        }
        impl<K, V> crate::iter::ExactSizeIterator for Values<K, V> {
            fn len(&self) -> usize {
                self.entries.len() - self.idx
            }
        }

        pub struct ValuesMut<K, V> {
            ptr: *mut (K, V),
            idx: usize,
            len: usize,
        }
        impl<K, V> crate::iter::Iterator for ValuesMut<K, V> {
            type Item = &mut V;
            fn next(&mut self) -> Option<&mut V> {
                if self.idx < self.len {
                    let i = self.idx;
                    self.idx += 1;
                    let elem_sz = crate::mem::size_of::<(K, V)>();
                    let p = ((self.ptr as usize) + i * elem_sz) as *mut (K, V);
                    unsafe { Option::Some(&mut (*p).1) }
                } else {
                    Option::None
                }
            }
            fn size_hint(&self) -> (usize, Option<usize>) {
                let rem = self.len - self.idx;
                (rem, Option::Some(rem))
            }
        }
        impl<K, V> crate::iter::ExactSizeIterator for ValuesMut<K, V> {
            fn len(&self) -> usize {
                self.len - self.idx
            }
        }

        pub struct IntoKeys<K, V> {
            inner: crate::vec::VecIntoIter<(K, V)>,
        }
        impl<K, V> crate::iter::Iterator for IntoKeys<K, V> {
            type Item = K;
            fn next(&mut self) -> Option<K> {
                match self.inner.next() {
                    Option::Some((k, _)) => Option::Some(k),
                    Option::None => Option::None,
                }
            }
        }
        impl<K, V> crate::iter::DoubleEndedIterator for IntoKeys<K, V> {
            fn next_back(&mut self) -> Option<K> {
                match self.inner.next_back() {
                    Option::Some((k, _)) => Option::Some(k),
                    Option::None => Option::None,
                }
            }
        }
        impl<K, V> crate::iter::ExactSizeIterator for IntoKeys<K, V> {
            fn len(&self) -> usize {
                self.inner.len()
            }
        }

        pub struct IntoValues<K, V> {
            inner: crate::vec::VecIntoIter<(K, V)>,
        }
        impl<K, V> crate::iter::Iterator for IntoValues<K, V> {
            type Item = V;
            fn next(&mut self) -> Option<V> {
                match self.inner.next() {
                    Option::Some((_, v)) => Option::Some(v),
                    Option::None => Option::None,
                }
            }
        }
        impl<K, V> crate::iter::DoubleEndedIterator for IntoValues<K, V> {
            fn next_back(&mut self) -> Option<V> {
                match self.inner.next_back() {
                    Option::Some((_, v)) => Option::Some(v),
                    Option::None => Option::None,
                }
            }
        }
        impl<K, V> crate::iter::ExactSizeIterator for IntoValues<K, V> {
            fn len(&self) -> usize {
                self.inner.len()
            }
        }

        pub type IntoIter<K, V> = crate::vec::VecIntoIter<(K, V)>;

        impl<K, V, S> crate::iter::IntoIterator for HashMap<K, V, S> {
            type Item = (K, V);
            type IntoIter = crate::vec::VecIntoIter<(K, V)>;
            fn into_iter(self) -> crate::vec::VecIntoIter<(K, V)> {
                self.entries.into_iter()
            }
        }

        impl<K, V, S> crate::iter::IntoIterator for &HashMap<K, V, S> {
            type Item = (&K, &V);
            type IntoIter = Iter<K, V>;
            fn into_iter(self) -> Iter<K, V> {
                self.iter()
            }
        }

        impl<K, V, S> crate::iter::IntoIterator for &mut HashMap<K, V, S> {
            type Item = (&K, &mut V);
            type IntoIter = IterMut<K, V>;
            fn into_iter(self) -> IterMut<K, V> {
                self.iter_mut()
            }
        }

        impl<K, V, S: crate::default::Default> crate::default::Default for HashMap<K, V, S> {
            fn default() -> HashMap<K, V, S> {
                HashMap::with_hasher(S::default())
            }
        }

        impl<K: crate::clone::Clone, V: crate::clone::Clone, S: crate::clone::Clone> crate::clone::Clone
            for HashMap<K, V, S>
        {
            fn clone(&self) -> HashMap<K, V, S> {
                HashMap {
                    entries: self.entries.clone(),
                    hashes: self.hashes.clone(),
                    buckets: self.buckets.clone(),
                    hasher: self.hasher.clone(),
                }
            }
        }

        impl<K: Eq + Hash, V: PartialEq, S: BuildHasher> PartialEq for HashMap<K, V, S> {
            fn eq(&self, other: &HashMap<K, V, S>) -> bool {
                if self.len() != other.len() {
                    return false;
                }
                let mut i: usize = 0;
                while i < self.entries.len() {
                    match other.get(&self.entries[i].0) {
                        Option::Some(v) => {
                            if !PartialEq::eq(&self.entries[i].1, v) {
                                return false;
                            }
                        }
                        Option::None => return false,
                    }
                    i += 1;
                }
                true
            }
        }
        impl<K: Eq + Hash, V: Eq, S: BuildHasher> Eq for HashMap<K, V, S> {}

        impl<K: Eq + Hash, V, S: BuildHasher + crate::default::Default> crate::iter::FromIterator<(K, V)>
            for HashMap<K, V, S>
        {
            fn from_iter<I: crate::iter::IntoIterator<Item = (K, V)>>(iter: I) -> HashMap<K, V, S> {
                let mut m = HashMap::with_hasher(S::default());
                let mut it = iter.into_iter();
                while let Option::Some((k, v)) = it.next() {
                    let _ = m.insert(k, v);
                }
                m
            }
        }

        impl<K: Eq + Hash, V, S: BuildHasher> crate::iter::Extend<(K, V)> for HashMap<K, V, S> {
            fn extend<I: crate::iter::IntoIterator<Item = (K, V)>>(&mut self, iter: I) {
                let mut it = iter.into_iter();
                while let Option::Some((k, v)) = it.next() {
                    let _ = self.insert(k, v);
                }
            }
        }
        impl<'a, K: Eq + Hash + crate::marker::Copy, V: crate::marker::Copy, S: BuildHasher>
            crate::iter::Extend<(&'a K, &'a V)> for HashMap<K, V, S>
        {
            fn extend<I: crate::iter::IntoIterator<Item = (&'a K, &'a V)>>(&mut self, iter: I) {
                let mut it = iter.into_iter();
                while let Option::Some((k, v)) = it.next() {
                    let _ = self.insert(*k, *v);
                }
            }
        }

        impl<K: Eq + Hash, V, const N: usize> crate::convert::From<[(K, V); N]>
            for HashMap<K, V, RandomState>
        {
            fn from(arr: [(K, V); N]) -> HashMap<K, V, RandomState> {
                let mut m = HashMap::with_capacity(N);
                let mut it = arr.into_iter();
                while let Option::Some((k, v)) = it.next() {
                    let _ = m.insert(k, v);
                }
                m
            }
        }

        impl<K: Eq + Hash, V, S: BuildHasher, Q: Hash + Eq + ?Sized> crate::ops::Index<&Q> for HashMap<K, V, S>
        where
            K: Borrow<Q>,
        {
            type Output = V;
            fn index(&self, key: &Q) -> &V {
                self.get(key).expect("no entry found for key")
            }
        }

        impl<K: crate::fmt::Debug, V: crate::fmt::Debug, S> crate::fmt::Debug for HashMap<K, V, S> {
            fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
                let mut m = f.debug_map();
                let mut i: usize = 0;
                while i < self.entries.len() {
                    m.entry(&self.entries[i].0, &self.entries[i].1);
                    i += 1;
                }
                m.finish()
            }
        }
    }

    pub mod hash_set {
        use crate::borrow::Borrow;
        use crate::cmp::{Eq, PartialEq};
        use crate::hash::{BuildHasher, Hash, RandomState};
        use crate::option::Option;

        pub struct HashSet<T, S = RandomState> {
            map: super::hash_map::HashMap<T, (), S>,
        }

        impl<T> HashSet<T, RandomState> {
            pub fn new() -> HashSet<T, RandomState> {
                HashSet {
                    map: super::hash_map::HashMap::new(),
                }
            }
            pub fn with_capacity(capacity: usize) -> HashSet<T, RandomState> {
                HashSet {
                    map: super::hash_map::HashMap::with_capacity(capacity),
                }
            }
        }

        impl<T, S> HashSet<T, S> {
            pub fn with_hasher(hasher: S) -> HashSet<T, S> {
                HashSet {
                    map: super::hash_map::HashMap::with_hasher(hasher),
                }
            }
            pub fn with_capacity_and_hasher(capacity: usize, hasher: S) -> HashSet<T, S> {
                HashSet {
                    map: super::hash_map::HashMap::with_capacity_and_hasher(capacity, hasher),
                }
            }
            pub fn len(&self) -> usize { self.map.len() }
            pub fn is_empty(&self) -> bool { self.map.is_empty() }
            pub fn clear(&mut self) { self.map.clear(); }
            pub fn shrink_to_fit(&mut self) {}
            pub fn drain(&mut self) -> crate::vec::IntoIter<T> {
                let mut out: Vec<T> = Vec::new();
                for (k, _) in self.map.drain() {
                    out.push(k);
                }
                out.into_iter()
            }
            pub fn iter(&self) -> super::hash_map::Keys<T, ()> { self.map.keys() }
            pub fn retain<F: FnMut(&T) -> bool>(&mut self, mut f: F) {
                self.map.retain(|k, _| f(k));
            }
        }

        impl<T: Eq + Hash, S: BuildHasher> HashSet<T, S> {
            pub fn reserve(&mut self, additional: usize) {
                self.map.reserve(additional);
            }
            pub fn try_reserve(
                &mut self,
                additional: usize,
            ) -> crate::result::Result<(), crate::alloc::TryReserveError> {
                self.map.try_reserve(additional)
            }
            pub fn entry(&mut self, value: T) -> Entry<T> {
                match self.map.entry(value) {
                    super::hash_map::Entry::Occupied(inner) => Entry::Occupied(OccupiedEntry { inner }),
                    super::hash_map::Entry::Vacant(inner) => Entry::Vacant(VacantEntry { inner }),
                }
            }
            pub fn insert(&mut self, value: T) -> bool {
                self.map.insert(value, ()).is_none()
            }
            pub fn replace(&mut self, value: T) -> Option<T> {
                let prev = self.take(&value);
                let _ = self.map.insert(value, ());
                prev
            }
            pub fn contains<Q: Hash + Eq>(&self, value: &Q) -> bool
            where
                T: Borrow<Q>,
            {
                self.map.contains_key(value)
            }
            pub fn get<Q: Hash + Eq>(&self, value: &Q) -> Option<&T>
            where
                T: Borrow<Q>,
            {
                match self.map.get_key_value(value) {
                    Option::Some((k, _)) => Option::Some(k),
                    Option::None => Option::None,
                }
            }
            pub fn remove<Q: Hash + Eq>(&mut self, value: &Q) -> bool
            where
                T: Borrow<Q>,
            {
                self.map.remove(value).is_some()
            }
            pub fn take<Q: Hash + Eq>(&mut self, value: &Q) -> Option<T>
            where
                T: Borrow<Q>,
            {
                match self.map.remove_entry(value) {
                    Option::Some((k, _)) => Option::Some(k),
                    Option::None => Option::None,
                }
            }
            pub fn is_subset(&self, other: &HashSet<T, S>) -> bool {
                if self.len() > other.len() { return false; }
                let mut i: usize = 0;
                while i < self.map.entries.len() {
                    if !other.contains(&self.map.entries[i].0) { return false; }
                    i += 1;
                }
                true
            }
            pub fn is_superset(&self, other: &HashSet<T, S>) -> bool {
                other.is_subset(self)
            }
            pub fn is_disjoint(&self, other: &HashSet<T, S>) -> bool {
                let mut i: usize = 0;
                while i < self.map.entries.len() {
                    if other.contains(&self.map.entries[i].0) { return false; }
                    i += 1;
                }
                true
            }
            pub fn extract_if<F: FnMut(&T) -> bool>(&mut self, mut pred: F) -> ExtractIf<T> {
                let inner = self.map.extract_if(|k, _| pred(k));
                ExtractIf { inner }
            }
            pub fn difference(&self, other: &HashSet<T, S>) -> Difference<T, S> {
                Difference { a: self.iter(), b: other }
            }
            pub fn intersection(&self, other: &HashSet<T, S>) -> Intersection<T, S> {
                Intersection { a: self.iter(), b: other }
            }
            pub fn union(&self, other: &HashSet<T, S>) -> Union<T, S> {
                Union { a: self.iter(), b: other.iter(), other_ref: self }
            }
            pub fn symmetric_difference(&self, other: &HashSet<T, S>) -> SymmetricDifference<T, S> {
                SymmetricDifference {
                    a: self.difference(other),
                    b: other.difference(self),
                }
            }
        }

        impl<T: Eq + Hash, const N: usize> crate::convert::From<[T; N]>
            for HashSet<T, RandomState>
        {
            fn from(arr: [T; N]) -> HashSet<T, RandomState> {
                let mut s = HashSet::with_capacity(N);
                let mut it = arr.into_iter();
                while let Option::Some(v) = it.next() {
                    let _ = s.insert(v);
                }
                s
            }
        }

        pub struct OccupiedEntry<T> {
            inner: super::hash_map::OccupiedEntry<T, ()>,
        }
        impl<T: core::fmt::Debug> core::fmt::Debug for OccupiedEntry<T> {
            fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
                f.write_str("OccupiedEntry")
            }
        }
        impl<T> OccupiedEntry<T> {
            pub fn get(&self) -> &T {
                self.inner.key()
            }
            pub fn remove(self) -> T {
                self.inner.remove_entry().0
            }
        }

        pub struct VacantEntry<T> {
            inner: super::hash_map::VacantEntry<T, ()>,
        }
        impl<T> VacantEntry<T> {
            pub fn get(&self) -> &T {
                self.inner.key()
            }
            pub fn into_value(self) -> T {
                self.inner.into_key()
            }
            pub fn insert(self) {
                let _ = self.inner.insert(());
            }
        }

        pub enum Entry<T> {
            Occupied(OccupiedEntry<T>),
            Vacant(VacantEntry<T>),
        }
        impl<T> Entry<T> {
            pub fn get(&self) -> &T {
                match self {
                    Entry::Occupied(e) => e.get(),
                    Entry::Vacant(e) => e.get(),
                }
            }
            pub fn insert(self) {
                match self {
                    Entry::Occupied(_) => {}
                    Entry::Vacant(e) => e.insert(),
                }
            }
            pub fn or_insert(self) {
                self.insert();
            }
        }

        pub struct Difference<T, S = RandomState> {
            a: super::hash_map::Keys<T, ()>,
            b: &HashSet<T, S>,
        }
        impl<T: Eq + Hash, S: BuildHasher> crate::iter::Iterator for Difference<T, S> {
            type Item = &T;
            fn next(&mut self) -> Option<&T> {
                while let Option::Some(k) = self.a.next() {
                    if !self.b.contains(k) {
                        return Option::Some(k);
                    }
                }
                Option::None
            }
        }

        pub struct Intersection<T, S = RandomState> {
            a: super::hash_map::Keys<T, ()>,
            b: &HashSet<T, S>,
        }
        impl<T: Eq + Hash, S: BuildHasher> crate::iter::Iterator for Intersection<T, S> {
            type Item = &T;
            fn next(&mut self) -> Option<&T> {
                while let Option::Some(k) = self.a.next() {
                    if self.b.contains(k) {
                        return Option::Some(k);
                    }
                }
                Option::None
            }
        }

        pub struct Union<T, S = RandomState> {
            a: super::hash_map::Keys<T, ()>,
            b: super::hash_map::Keys<T, ()>,
            other_ref: &HashSet<T, S>,
        }
        impl<T: Eq + Hash, S: BuildHasher> crate::iter::Iterator for Union<T, S> {
            type Item = &T;
            fn next(&mut self) -> Option<&T> {
                if let Option::Some(k) = self.a.next() {
                    return Option::Some(k);
                }
                while let Option::Some(k) = self.b.next() {
                    if !self.other_ref.contains(k) {
                        return Option::Some(k);
                    }
                }
                Option::None
            }
        }

        pub struct SymmetricDifference<T, S = RandomState> {
            a: Difference<T, S>,
            b: Difference<T, S>,
        }
        impl<T: Eq + Hash, S: BuildHasher> crate::iter::Iterator for SymmetricDifference<T, S> {
            type Item = &T;
            fn next(&mut self) -> Option<&T> {
                if let Option::Some(k) = self.a.next() {
                    return Option::Some(k);
                }
                self.b.next()
            }
        }

        pub struct ExtractIf<T> {
            inner: super::hash_map::ExtractIf<T, ()>,
        }
        impl<T> crate::iter::Iterator for ExtractIf<T> {
            type Item = T;
            fn next(&mut self) -> Option<T> {
                match self.inner.next() {
                    Option::Some((k, _)) => Option::Some(k),
                    Option::None => Option::None,
                }
            }
            fn size_hint(&self) -> (usize, Option<usize>) {
                self.inner.size_hint()
            }
        }

        pub struct IntoIter<T> {
            inner: crate::vec::VecIntoIter<(T, ())>,
        }
        impl<T> crate::iter::Iterator for IntoIter<T> {
            type Item = T;
            fn next(&mut self) -> Option<T> {
                match self.inner.next() {
                    Option::Some((k, _)) => Option::Some(k),
                    Option::None => Option::None,
                }
            }
            fn size_hint(&self) -> (usize, Option<usize>) {
                self.inner.size_hint()
            }
        }
        impl<T> crate::iter::DoubleEndedIterator for IntoIter<T> {
            fn next_back(&mut self) -> Option<T> {
                match self.inner.next_back() {
                    Option::Some((k, _)) => Option::Some(k),
                    Option::None => Option::None,
                }
            }
        }
        impl<T> crate::iter::ExactSizeIterator for IntoIter<T> {
            fn len(&self) -> usize {
                self.inner.len()
            }
        }
        impl<T, S> crate::iter::IntoIterator for HashSet<T, S> {
            type Item = T;
            type IntoIter = IntoIter<T>;
            fn into_iter(self) -> IntoIter<T> {
                IntoIter { inner: self.map.entries.into_iter() }
            }
        }
        impl<T, S> crate::iter::IntoIterator for &HashSet<T, S> {
            type Item = &T;
            type IntoIter = super::hash_map::Keys<T, ()>;
            fn into_iter(self) -> super::hash_map::Keys<T, ()> { self.iter() }
        }
        impl<T, S: crate::default::Default> crate::default::Default for HashSet<T, S> {
            fn default() -> HashSet<T, S> { HashSet::with_hasher(S::default()) }
        }
        impl<T: crate::clone::Clone, S: crate::clone::Clone> crate::clone::Clone for HashSet<T, S> {
            fn clone(&self) -> HashSet<T, S> { HashSet { map: self.map.clone() } }
        }
        impl<T: Eq + Hash, S: BuildHasher> PartialEq for HashSet<T, S> {
            fn eq(&self, other: &HashSet<T, S>) -> bool {
                self.len() == other.len() && self.is_subset(other)
            }
        }
        impl<T: Eq + Hash, S: BuildHasher> Eq for HashSet<T, S> {}
        impl<T: Eq + Hash, S: BuildHasher + crate::default::Default> crate::iter::FromIterator<T>
            for HashSet<T, S>
        {
            fn from_iter<I: crate::iter::IntoIterator<Item = T>>(iter: I) -> HashSet<T, S> {
                let mut s = HashSet::with_hasher(S::default());
                let mut it = iter.into_iter();
                while let Option::Some(v) = it.next() {
                    let _ = s.insert(v);
                }
                s
            }
        }
        impl<T: Eq + Hash, S: BuildHasher> crate::iter::Extend<T> for HashSet<T, S> {
            fn extend<I: crate::iter::IntoIterator<Item = T>>(&mut self, iter: I) {
                let mut it = iter.into_iter();
                while let Option::Some(v) = it.next() {
                    let _ = self.insert(v);
                }
            }
        }
        impl<'a, T: Eq + Hash + crate::marker::Copy, S: BuildHasher> crate::iter::Extend<&'a T>
            for HashSet<T, S>
        {
            fn extend<I: crate::iter::IntoIterator<Item = &'a T>>(&mut self, iter: I) {
                let mut it = iter.into_iter();
                while let Option::Some(v) = it.next() {
                    let _ = self.insert(*v);
                }
            }
        }
        impl<T: crate::fmt::Debug, S> crate::fmt::Debug for HashSet<T, S> {
            fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
                let mut s = f.debug_set();
                let mut i: usize = 0;
                while i < self.map.entries.len() {
                    s.entry(&self.map.entries[i].0);
                    i += 1;
                }
                s.finish()
            }
        }
    }

