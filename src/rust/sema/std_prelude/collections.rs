pub mod collections {
    pub use crate::alloc::TryReserveError;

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
        }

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

    pub mod btree_map {
        use crate::borrow::Borrow;
        use crate::cmp::{Eq, Ord, Ordering, PartialEq, PartialOrd};
        use crate::option::Option;
        use crate::result::Result;
        use crate::vec::Vec;

        pub use super::hash_map::{IntoKeys, IntoValues};
        pub type IntoIter<K, V> = crate::vec::VecIntoIter<(K, V)>;

        const BTREE_B: usize = 16;
        const BTREE_MIN_KEYS: usize = 15;
        const BTREE_MAX_KEYS: usize = 31;
        const BTREE_MAX_DEPTH: usize = 8;

        pub struct BTreeNode<K, V> {
            entries: Vec<(K, V)>,
            children: Vec<*mut BTreeNode<K, V>>,
        }

        fn new_node<K, V>() -> *mut BTreeNode<K, V> {
            crate::boxed::Box::into_raw(crate::boxed::Box::new(BTreeNode {
                entries: Vec::new(),
                children: Vec::new(),
            }))
        }

        unsafe fn drop_node<K, V>(node: *mut BTreeNode<K, V>) {
            if (node as usize) == 0 {
                return;
            }
            unsafe {
                let mut boxed = crate::boxed::Box::from_raw(node);
                let mut i: usize = 0;
                while i < boxed.children.len() {
                    drop_node(boxed.children[i]);
                    i += 1;
                }
                boxed.children.clear();
            }
        }

        unsafe fn clone_node<K: crate::clone::Clone, V: crate::clone::Clone>(
            node: *mut BTreeNode<K, V>,
        ) -> *mut BTreeNode<K, V> {
            if (node as usize) == 0 {
                return 0 as *mut BTreeNode<K, V>;
            }
            unsafe {
                let entries = (*node).entries.clone();
                let nc = (*node).children.len();
                let mut children: Vec<*mut BTreeNode<K, V>> = Vec::with_capacity(nc);
                let mut i: usize = 0;
                while i < nc {
                    children.push(clone_node((*node).children[i]));
                    i += 1;
                }
                crate::boxed::Box::into_raw(crate::boxed::Box::new(BTreeNode {
                    entries,
                    children,
                }))
            }
        }

        unsafe fn flatten_node<K, V>(node: *mut BTreeNode<K, V>, out: &mut Vec<(K, V)>) {
            if (node as usize) == 0 {
                return;
            }
            unsafe {
                let mut boxed = crate::boxed::Box::from_raw(node);
                let mut entries = Vec::new();
                crate::mem::swap(&mut boxed.entries, &mut entries);
                let mut children = Vec::new();
                crate::mem::swap(&mut boxed.children, &mut children);
                if children.is_empty() {
                    out.append(&mut entries);
                } else {
                    let mut it = entries.into_iter();
                    let mut i: usize = 0;
                    while let Option::Some(kv) = it.next() {
                        flatten_node(children[i], out);
                        out.push(kv);
                        i += 1;
                    }
                    flatten_node(children[i], out);
                }
            }
        }

        unsafe fn merge_children<K, V>(parent: *mut BTreeNode<K, V>, idx: usize) {
            unsafe {
                let sep = (*parent).entries.remove(idx);
                let right = (*parent).children.remove(idx + 1);
                let left = (*parent).children[idx];
                let mut right_box = crate::boxed::Box::from_raw(right);
                (*left).entries.push(sep);
                (*left).entries.append(&mut right_box.entries);
                (*left).children.append(&mut right_box.children);
            }
        }

        fn build_from_sorted<K, V>(items: Vec<(K, V)>) -> BTreeMap<K, V> {
            let total = items.len();
            if total == 0 {
                return BTreeMap::new();
            }
            if total <= BTREE_MAX_KEYS {
                let root = crate::boxed::Box::into_raw(crate::boxed::Box::new(BTreeNode {
                    entries: items,
                    children: Vec::new(),
                }));
                return BTreeMap { root, len: total };
            }
            let mut nodes: Vec<*mut BTreeNode<K, V>> = Vec::new();
            let mut seps: Vec<(K, V)> = Vec::new();
            let mut cur_entries: Vec<(K, V)> = Vec::with_capacity(BTREE_B);
            let mut rem = total;
            let mut it = items.into_iter();
            while let Option::Some(kv) = it.next() {
                rem -= 1;
                if cur_entries.len() == BTREE_B && rem >= BTREE_MIN_KEYS {
                    nodes.push(crate::boxed::Box::into_raw(crate::boxed::Box::new(BTreeNode {
                        entries: cur_entries,
                        children: Vec::new(),
                    })));
                    seps.push(kv);
                    cur_entries = Vec::with_capacity(BTREE_B);
                } else {
                    cur_entries.push(kv);
                }
            }
            nodes.push(crate::boxed::Box::into_raw(crate::boxed::Box::new(BTreeNode {
                entries: cur_entries,
                children: Vec::new(),
            })));
            while nodes.len() > 1 {
                let mut next_nodes: Vec<*mut BTreeNode<K, V>> = Vec::new();
                let mut next_seps: Vec<(K, V)> = Vec::new();
                let mut cur_e: Vec<(K, V)> = Vec::with_capacity(BTREE_B);
                let mut cur_c: Vec<*mut BTreeNode<K, V>> = Vec::with_capacity(BTREE_B + 1);
                let mut rem_s = seps.len();
                let mut sit = seps.into_iter();
                let mut ni: usize = 0;
                cur_c.push(nodes[ni]);
                ni += 1;
                while let Option::Some(s) = sit.next() {
                    rem_s -= 1;
                    if cur_e.len() == BTREE_B && rem_s >= BTREE_MIN_KEYS {
                        next_nodes.push(crate::boxed::Box::into_raw(crate::boxed::Box::new(
                            BTreeNode {
                                entries: cur_e,
                                children: cur_c,
                            },
                        )));
                        next_seps.push(s);
                        cur_e = Vec::with_capacity(BTREE_B);
                        cur_c = Vec::with_capacity(BTREE_B + 1);
                        cur_c.push(nodes[ni]);
                        ni += 1;
                    } else {
                        cur_e.push(s);
                        cur_c.push(nodes[ni]);
                        ni += 1;
                    }
                }
                next_nodes.push(crate::boxed::Box::into_raw(crate::boxed::Box::new(BTreeNode {
                    entries: cur_e,
                    children: cur_c,
                })));
                nodes = next_nodes;
                seps = next_seps;
            }
            BTreeMap {
                root: nodes[0],
                len: total,
            }
        }

        impl<K: Ord, V> BTreeNode<K, V> {
            #[inline]
            fn search<Q: Ord>(&self, key: &Q) -> Result<usize, usize>
            where
                K: Borrow<Q>,
            {
                let mut lo: usize = 0;
                let mut hi: usize = self.entries.len();
                let ptr = self.entries.as_ptr();
                while lo < hi {
                    let mid = lo + ((hi - lo) >> 1);
                    let entry_k = unsafe { &(*ptr.add(mid)).0 };
                    match <Q as crate::cmp::Ord>::cmp(<K as Borrow<Q>>::borrow(entry_k), key) {
                        Ordering::Less => lo = mid + 1,
                        Ordering::Greater => hi = mid,
                        Ordering::Equal => return Result::Ok(mid),
                    }
                }
                Result::Err(lo)
            }
        }

        pub struct BTreeMap<K, V> {
            root: *mut BTreeNode<K, V>,
            len: usize,
        }

        impl<K, V> crate::ops::Drop for BTreeMap<K, V> {
            fn drop(&mut self) {
                unsafe {
                    drop_node(self.root);
                }
                self.root = 0 as *mut BTreeNode<K, V>;
                self.len = 0;
            }
        }

        impl<K, V> BTreeMap<K, V> {
            pub const fn new() -> BTreeMap<K, V> {
                BTreeMap {
                    root: 0 as *mut BTreeNode<K, V>,
                    len: 0,
                }
            }
            #[inline]
            pub fn len(&self) -> usize {
                self.len
            }
            #[inline]
            pub fn is_empty(&self) -> bool {
                self.len == 0
            }
            pub fn clear(&mut self) {
                unsafe {
                    drop_node(self.root);
                }
                self.root = 0 as *mut BTreeNode<K, V>;
                self.len = 0;
            }
            pub fn first_key_value(&self) -> Option<(&K, &V)> {
                let mut cur = self.root;
                if (cur as usize) == 0 {
                    return Option::None;
                }
                unsafe {
                    while !(*cur).children.is_empty() {
                        cur = (*cur).children[0];
                    }
                    Option::Some((&(*cur).entries[0].0, &(*cur).entries[0].1))
                }
            }
            pub fn last_key_value(&self) -> Option<(&K, &V)> {
                let mut cur = self.root;
                if (cur as usize) == 0 {
                    return Option::None;
                }
                unsafe {
                    while !(*cur).children.is_empty() {
                        let last_c = (*cur).entries.len();
                        cur = (*cur).children[last_c];
                    }
                    let last = (*cur).entries.len() - 1;
                    Option::Some((&(*cur).entries[last].0, &(*cur).entries[last].1))
                }
            }

            unsafe fn insert_at_path(
                &mut self,
                path: [(*mut BTreeNode<K, V>, usize); BTREE_MAX_DEPTH],
                depth: usize,
                key: K,
                value: V,
            ) -> &mut V {
                unsafe {
                    if (self.root as usize) == 0 {
                        let r = new_node::<K, V>();
                        (*r).entries.push((key, value));
                        self.root = r;
                        self.len = 1;
                        return &mut (*r).entries[0].1;
                    }
                    let mut lvl = depth - 1;
                    let leaf = path[lvl].0;
                    let pos = path[lvl].1;
                    (*leaf).entries.insert(pos, (key, value));
                    self.len += 1;
                    let mut ret_node = leaf;
                    let mut ret_idx = pos;
                    let mut cur = leaf;
                    while (*cur).entries.len() > BTREE_MAX_KEYS {
                        let right = new_node::<K, V>();
                        (*right).entries = (*cur).entries.split_off(BTREE_B);
                        let median = (*cur).entries.pop().unwrap();
                        if !(*cur).children.is_empty() {
                            (*right).children = (*cur).children.split_off(BTREE_B);
                        }
                        if lvl == 0 {
                            let new_root = new_node::<K, V>();
                            (*new_root).entries.push(median);
                            (*new_root).children.push(cur);
                            (*new_root).children.push(right);
                            self.root = new_root;
                            if (ret_node as usize) == (cur as usize) {
                                if ret_idx == BTREE_MIN_KEYS {
                                    ret_node = new_root;
                                    ret_idx = 0;
                                } else if ret_idx > BTREE_MIN_KEYS {
                                    ret_node = right;
                                    ret_idx -= BTREE_B;
                                }
                            }
                            break;
                        } else {
                            lvl -= 1;
                            let parent = path[lvl].0;
                            let p_idx = path[lvl].1;
                            (*parent).entries.insert(p_idx, median);
                            (*parent).children.insert(p_idx + 1, right);
                            if (ret_node as usize) == (cur as usize) {
                                if ret_idx == BTREE_MIN_KEYS {
                                    ret_node = parent;
                                    ret_idx = p_idx;
                                } else if ret_idx > BTREE_MIN_KEYS {
                                    ret_node = right;
                                    ret_idx -= BTREE_B;
                                }
                            }
                            cur = parent;
                        }
                    }
                    &mut (*ret_node).entries[ret_idx].1
                }
            }

            unsafe fn remove_at_path(
                &mut self,
                mut path: [(*mut BTreeNode<K, V>, usize); BTREE_MAX_DEPTH],
                mut depth: usize,
            ) -> (K, V) {
                unsafe {
                    let target = path[depth - 1].0;
                    let target_idx = path[depth - 1].1;
                    let removed: (K, V);
                    if !(*target).children.is_empty() {
                        let mut cur = (*target).children[target_idx];
                        while !(*cur).children.is_empty() {
                            let last_c = (*cur).entries.len();
                            path[depth] = (cur, last_c);
                            depth += 1;
                            cur = (*cur).children[last_c];
                        }
                        let pred = (*cur).entries.pop().unwrap();
                        removed = crate::mem::replace(&mut (*target).entries[target_idx], pred);
                    } else {
                        removed = (*target).entries.remove(target_idx);
                        depth -= 1;
                    }
                    let mut lvl = depth;
                    while lvl > 0 {
                        lvl -= 1;
                        let parent = path[lvl].0;
                        let cidx = path[lvl].1;
                        let child = (*parent).children[cidx];
                        if (*child).entries.len() >= BTREE_MIN_KEYS {
                            break;
                        }
                        if cidx > 0 && (*(*parent).children[cidx - 1]).entries.len() > BTREE_MIN_KEYS {
                            let left = (*parent).children[cidx - 1];
                            let sep = crate::mem::replace(
                                &mut (*parent).entries[cidx - 1],
                                (*left).entries.pop().unwrap(),
                            );
                            (*child).entries.insert(0, sep);
                            if !(*left).children.is_empty() {
                                (*child).children.insert(0, (*left).children.pop().unwrap());
                            }
                            break;
                        } else if cidx + 1 < (*parent).children.len()
                            && (*(*parent).children[cidx + 1]).entries.len() > BTREE_MIN_KEYS
                        {
                            let right = (*parent).children[cidx + 1];
                            let sep = crate::mem::replace(
                                &mut (*parent).entries[cidx],
                                (*right).entries.remove(0),
                            );
                            (*child).entries.push(sep);
                            if !(*right).children.is_empty() {
                                (*child).children.push((*right).children.remove(0));
                            }
                            break;
                        } else if cidx + 1 < (*parent).children.len() {
                            merge_children(parent, cidx);
                        } else {
                            merge_children(parent, cidx - 1);
                        }
                    }
                    if (*self.root).entries.is_empty() {
                        let old_root = self.root;
                        if (*old_root).children.is_empty() {
                            self.root = 0 as *mut BTreeNode<K, V>;
                        } else {
                            self.root = (*old_root).children.remove(0);
                        }
                        let _ = crate::boxed::Box::from_raw(old_root);
                    }
                    self.len -= 1;
                    removed
                }
            }

            pub fn pop_first(&mut self) -> Option<(K, V)> {
                let mut cur = self.root;
                if (cur as usize) == 0 {
                    return Option::None;
                }
                let mut path: [(*mut BTreeNode<K, V>, usize); BTREE_MAX_DEPTH] =
                    [(0 as *mut BTreeNode<K, V>, 0usize); BTREE_MAX_DEPTH];
                let mut depth: usize = 0;
                unsafe {
                    while !(*cur).children.is_empty() {
                        path[depth] = (cur, 0);
                        depth += 1;
                        cur = (*cur).children[0];
                    }
                    path[depth] = (cur, 0);
                    depth += 1;
                    Option::Some(self.remove_at_path(path, depth))
                }
            }

            pub fn pop_last(&mut self) -> Option<(K, V)> {
                let mut cur = self.root;
                if (cur as usize) == 0 {
                    return Option::None;
                }
                let mut path: [(*mut BTreeNode<K, V>, usize); BTREE_MAX_DEPTH] =
                    [(0 as *mut BTreeNode<K, V>, 0usize); BTREE_MAX_DEPTH];
                let mut depth: usize = 0;
                unsafe {
                    while !(*cur).children.is_empty() {
                        let last_c = (*cur).entries.len();
                        path[depth] = (cur, last_c);
                        depth += 1;
                        cur = (*cur).children[last_c];
                    }
                    let last = (*cur).entries.len() - 1;
                    path[depth] = (cur, last);
                    depth += 1;
                    Option::Some(self.remove_at_path(path, depth))
                }
            }

            pub fn retain<F: FnMut(&K, &mut V) -> bool>(&mut self, mut f: F) {
                if self.len == 0 {
                    return;
                }
                let root = self.root;
                let cap = self.len;
                self.root = 0 as *mut BTreeNode<K, V>;
                self.len = 0;
                let mut all: Vec<(K, V)> = Vec::with_capacity(cap);
                unsafe {
                    flatten_node(root, &mut all);
                }
                all.retain_mut(|kv| f(&kv.0, &mut kv.1));
                let rebuilt = build_from_sorted(all);
                self.root = rebuilt.root;
                self.len = rebuilt.len;
                crate::mem::forget(rebuilt);
            }

            fn into_sorted_vec(mut self) -> Vec<(K, V)> {
                let root = self.root;
                let cap = self.len;
                self.root = 0 as *mut BTreeNode<K, V>;
                self.len = 0;
                let mut out: Vec<(K, V)> = Vec::with_capacity(cap);
                unsafe {
                    flatten_node(root, &mut out);
                }
                out
            }

            pub fn iter(&self) -> Iter<K, V> {
                Iter::new_full(self.root, self.len)
            }
            pub fn iter_mut(&mut self) -> IterMut<K, V> {
                IterMut {
                    inner: Iter::new_full(self.root, self.len),
                }
            }
            pub fn keys(&self) -> Keys<K, V> {
                Keys {
                    inner: self.iter(),
                }
            }
            pub fn values(&self) -> Values<K, V> {
                Values {
                    inner: self.iter(),
                }
            }
            pub fn values_mut(&mut self) -> ValuesMut<K, V> {
                ValuesMut {
                    inner: self.iter_mut(),
                }
            }
            pub fn into_keys(self) -> super::hash_map::IntoKeys<K, V> {
                super::hash_map::IntoKeys {
                    inner: self.into_sorted_vec().into_iter(),
                }
            }
            pub fn into_values(self) -> super::hash_map::IntoValues<K, V> {
                super::hash_map::IntoValues {
                    inner: self.into_sorted_vec().into_iter(),
                }
            }
        }

        pub struct Iter<K, V> {
            root: *mut BTreeNode<K, V>,
            front: [(*mut BTreeNode<K, V>, usize); BTREE_MAX_DEPTH],
            fdepth: u8,
            back: [(*mut BTreeNode<K, V>, usize); BTREE_MAX_DEPTH],
            bdepth: u8,
            len: usize,
        }

        impl<K, V> Iter<K, V> {
            fn empty() -> Iter<K, V> {
                Iter {
                    root: 0 as *mut BTreeNode<K, V>,
                    front: [(0 as *mut BTreeNode<K, V>, 0usize); BTREE_MAX_DEPTH],
                    fdepth: 0,
                    back: [(0 as *mut BTreeNode<K, V>, 0usize); BTREE_MAX_DEPTH],
                    bdepth: 0,
                    len: 0,
                }
            }

            fn new_full(root: *mut BTreeNode<K, V>, len: usize) -> Iter<K, V> {
                let mut it = Iter::empty();
                if (root as usize) == 0 {
                    return it;
                }
                it.root = root;
                it.len = len;
                unsafe {
                    let mut cur = root;
                    while !(*cur).children.is_empty() {
                        it.front[it.fdepth as usize] = (cur, 0);
                        it.fdepth += 1;
                        cur = (*cur).children[0];
                    }
                    it.front[it.fdepth as usize] = (cur, 0);
                    it.fdepth += 1;
                }
                it
            }

            #[inline]
            fn next_ptr(&mut self) -> Option<*mut (K, V)> {
                if self.fdepth == 0 {
                    return Option::None;
                }
                unsafe {
                    let top = (self.fdepth - 1) as usize;
                    let (n, i) = self.front[top];
                    let elem_ptr = (*n).entries.as_mut_ptr().add(i);
                    if self.bdepth > 0 {
                        let btop = (self.bdepth - 1) as usize;
                        if (n as usize) == (self.back[btop].0 as usize) && i == self.back[btop].1 {
                            self.fdepth = 0;
                            self.bdepth = 0;
                            if self.len > 0 {
                                self.len -= 1;
                            }
                            return Option::Some(elem_ptr);
                        }
                    }
                    if !(*n).children.is_empty() {
                        self.front[top].1 = i + 1;
                        let mut cur = *(*n).children.as_ptr().add(i + 1);
                        while !(*cur).children.is_empty() {
                            self.front[self.fdepth as usize] = (cur, 0);
                            self.fdepth += 1;
                            cur = *(*cur).children.as_ptr();
                        }
                        self.front[self.fdepth as usize] = (cur, 0);
                        self.fdepth += 1;
                    } else if i + 1 < (*n).entries.len() {
                        self.front[top].1 = i + 1;
                    } else {
                        self.fdepth -= 1;
                        while self.fdepth > 0 {
                            let pt = (self.fdepth - 1) as usize;
                            if self.front[pt].1 < (*self.front[pt].0).entries.len() {
                                break;
                            }
                            self.fdepth -= 1;
                        }
                    }
                    if self.len > 0 {
                        self.len -= 1;
                    }
                    Option::Some(elem_ptr)
                }
            }

            #[inline]
            fn next_back_ptr(&mut self) -> Option<*mut (K, V)> {
                if self.fdepth == 0 {
                    return Option::None;
                }
                unsafe {
                    if self.bdepth == 0 {
                        let mut rcur = self.root;
                        if (rcur as usize) == 0 {
                            self.fdepth = 0;
                            return Option::None;
                        }
                        while !(*rcur).children.is_empty() {
                            let last_c = (*rcur).entries.len();
                            self.back[self.bdepth as usize] = (rcur, last_c);
                            self.bdepth += 1;
                            rcur = *(*rcur).children.as_ptr().add(last_c);
                        }
                        self.back[self.bdepth as usize] = (rcur, (*rcur).entries.len() - 1);
                        self.bdepth += 1;
                    }
                    let btop = (self.bdepth - 1) as usize;
                    let (n, i) = self.back[btop];
                    let elem_ptr = (*n).entries.as_mut_ptr().add(i);
                    let ftop = (self.fdepth - 1) as usize;
                    if (n as usize) == (self.front[ftop].0 as usize) && i == self.front[ftop].1 {
                        self.fdepth = 0;
                        self.bdepth = 0;
                        if self.len > 0 {
                            self.len -= 1;
                        }
                        return Option::Some(elem_ptr);
                    }
                    if !(*n).children.is_empty() {
                        let mut cur = *(*n).children.as_ptr().add(i);
                        while !(*cur).children.is_empty() {
                            let last_c = (*cur).entries.len();
                            self.back[self.bdepth as usize] = (cur, last_c);
                            self.bdepth += 1;
                            cur = *(*cur).children.as_ptr().add(last_c);
                        }
                        self.back[self.bdepth as usize] = (cur, (*cur).entries.len() - 1);
                        self.bdepth += 1;
                    } else if i > 0 {
                        self.back[btop].1 = i - 1;
                    } else {
                        self.bdepth -= 1;
                        while self.bdepth > 0 {
                            let pt = (self.bdepth - 1) as usize;
                            if self.back[pt].1 > 0 {
                                self.back[pt].1 -= 1;
                                break;
                            }
                            self.bdepth -= 1;
                        }
                    }
                    if self.len > 0 {
                        self.len -= 1;
                    }
                    Option::Some(elem_ptr)
                }
            }
        }

        impl<K, V> crate::clone::Clone for Iter<K, V> {
            fn clone(&self) -> Iter<K, V> {
                Iter {
                    root: self.root,
                    front: self.front,
                    fdepth: self.fdepth,
                    back: self.back,
                    bdepth: self.bdepth,
                    len: self.len,
                }
            }
        }
        impl<K, V> crate::iter::Iterator for Iter<K, V> {
            type Item = (&K, &V);
            #[inline]
            fn next(&mut self) -> Option<(&K, &V)> {
                match self.next_ptr() {
                    Option::Some(p) => unsafe { Option::Some((&(*p).0, &(*p).1)) },
                    Option::None => Option::None,
                }
            }
            #[inline]
            fn size_hint(&self) -> (usize, Option<usize>) {
                (self.len, Option::Some(self.len))
            }
        }
        impl<K, V> crate::iter::ExactSizeIterator for Iter<K, V> {
            #[inline]
            fn len(&self) -> usize {
                self.len
            }
        }
        impl<K, V> crate::iter::DoubleEndedIterator for Iter<K, V> {
            #[inline]
            fn next_back(&mut self) -> Option<(&K, &V)> {
                match self.next_back_ptr() {
                    Option::Some(p) => unsafe { Option::Some((&(*p).0, &(*p).1)) },
                    Option::None => Option::None,
                }
            }
        }

        pub struct IterMut<K, V> {
            inner: Iter<K, V>,
        }
        impl<K, V> crate::iter::Iterator for IterMut<K, V> {
            type Item = (&K, &mut V);
            #[inline]
            fn next(&mut self) -> Option<(&K, &mut V)> {
                match self.inner.next_ptr() {
                    Option::Some(p) => unsafe { Option::Some((&(*p).0, &mut (*p).1)) },
                    Option::None => Option::None,
                }
            }
            #[inline]
            fn size_hint(&self) -> (usize, Option<usize>) {
                self.inner.size_hint()
            }
        }
        impl<K, V> crate::iter::ExactSizeIterator for IterMut<K, V> {
            #[inline]
            fn len(&self) -> usize {
                self.inner.len
            }
        }
        impl<K, V> crate::iter::DoubleEndedIterator for IterMut<K, V> {
            #[inline]
            fn next_back(&mut self) -> Option<(&K, &mut V)> {
                match self.inner.next_back_ptr() {
                    Option::Some(p) => unsafe { Option::Some((&(*p).0, &mut (*p).1)) },
                    Option::None => Option::None,
                }
            }
        }

        pub struct Keys<K, V> {
            inner: Iter<K, V>,
        }
        impl<K, V> crate::clone::Clone for Keys<K, V> {
            fn clone(&self) -> Keys<K, V> {
                Keys {
                    inner: self.inner.clone(),
                }
            }
        }
        impl<K, V> crate::iter::Iterator for Keys<K, V> {
            type Item = &K;
            #[inline]
            fn next(&mut self) -> Option<&K> {
                match self.inner.next() {
                    Option::Some((k, _)) => Option::Some(k),
                    Option::None => Option::None,
                }
            }
            #[inline]
            fn size_hint(&self) -> (usize, Option<usize>) {
                self.inner.size_hint()
            }
        }
        impl<K, V> crate::iter::ExactSizeIterator for Keys<K, V> {
            #[inline]
            fn len(&self) -> usize {
                self.inner.len
            }
        }
        impl<K, V> crate::iter::DoubleEndedIterator for Keys<K, V> {
            #[inline]
            fn next_back(&mut self) -> Option<&K> {
                match self.inner.next_back() {
                    Option::Some((k, _)) => Option::Some(k),
                    Option::None => Option::None,
                }
            }
        }

        pub struct Values<K, V> {
            inner: Iter<K, V>,
        }
        impl<K, V> crate::clone::Clone for Values<K, V> {
            fn clone(&self) -> Values<K, V> {
                Values {
                    inner: self.inner.clone(),
                }
            }
        }
        impl<K, V> crate::iter::Iterator for Values<K, V> {
            type Item = &V;
            #[inline]
            fn next(&mut self) -> Option<&V> {
                match self.inner.next() {
                    Option::Some((_, v)) => Option::Some(v),
                    Option::None => Option::None,
                }
            }
            #[inline]
            fn size_hint(&self) -> (usize, Option<usize>) {
                self.inner.size_hint()
            }
        }
        impl<K, V> crate::iter::ExactSizeIterator for Values<K, V> {
            #[inline]
            fn len(&self) -> usize {
                self.inner.len
            }
        }
        impl<K, V> crate::iter::DoubleEndedIterator for Values<K, V> {
            #[inline]
            fn next_back(&mut self) -> Option<&V> {
                match self.inner.next_back() {
                    Option::Some((_, v)) => Option::Some(v),
                    Option::None => Option::None,
                }
            }
        }

        pub struct ValuesMut<K, V> {
            inner: IterMut<K, V>,
        }
        impl<K, V> crate::iter::Iterator for ValuesMut<K, V> {
            type Item = &mut V;
            #[inline]
            fn next(&mut self) -> Option<&mut V> {
                match self.inner.next() {
                    Option::Some((_, v)) => Option::Some(v),
                    Option::None => Option::None,
                }
            }
            #[inline]
            fn size_hint(&self) -> (usize, Option<usize>) {
                self.inner.size_hint()
            }
        }
        impl<K, V> crate::iter::ExactSizeIterator for ValuesMut<K, V> {
            #[inline]
            fn len(&self) -> usize {
                self.inner.inner.len
            }
        }
        impl<K, V> crate::iter::DoubleEndedIterator for ValuesMut<K, V> {
            #[inline]
            fn next_back(&mut self) -> Option<&mut V> {
                match self.inner.next_back() {
                    Option::Some((_, v)) => Option::Some(v),
                    Option::None => Option::None,
                }
            }
        }

        pub struct Range<K, V> {
            inner: Iter<K, V>,
        }
        impl<K, V> crate::clone::Clone for Range<K, V> {
            fn clone(&self) -> Range<K, V> {
                Range {
                    inner: self.inner.clone(),
                }
            }
        }
        impl<K, V> crate::iter::Iterator for Range<K, V> {
            type Item = (&K, &V);
            #[inline]
            fn next(&mut self) -> Option<(&K, &V)> {
                self.inner.next()
            }
        }
        impl<K, V> crate::iter::DoubleEndedIterator for Range<K, V> {
            #[inline]
            fn next_back(&mut self) -> Option<(&K, &V)> {
                self.inner.next_back()
            }
        }

        pub struct RangeMut<K, V> {
            inner: IterMut<K, V>,
        }
        impl<K, V> crate::iter::Iterator for RangeMut<K, V> {
            type Item = (&K, &mut V);
            #[inline]
            fn next(&mut self) -> Option<(&K, &mut V)> {
                self.inner.next()
            }
        }
        impl<K, V> crate::iter::DoubleEndedIterator for RangeMut<K, V> {
            #[inline]
            fn next_back(&mut self) -> Option<(&K, &mut V)> {
                self.inner.next_back()
            }
        }

        impl<K: Ord, V> BTreeMap<K, V> {
            fn search_path<Q: Ord>(
                &self,
                key: &Q,
            ) -> (
                bool,
                [(*mut BTreeNode<K, V>, usize); BTREE_MAX_DEPTH],
                usize,
            )
            where
                K: Borrow<Q>,
            {
                let mut path: [(*mut BTreeNode<K, V>, usize); BTREE_MAX_DEPTH] =
                    [(0 as *mut BTreeNode<K, V>, 0usize); BTREE_MAX_DEPTH];
                let mut depth: usize = 0;
                let mut cur = self.root;
                while (cur as usize) != 0 {
                    unsafe {
                        match (*cur).search(key) {
                            Result::Ok(i) => {
                                path[depth] = (cur, i);
                                depth += 1;
                                return (true, path, depth);
                            }
                            Result::Err(i) => {
                                path[depth] = (cur, i);
                                depth += 1;
                                if (*cur).children.is_empty() {
                                    return (false, path, depth);
                                }
                                cur = (*cur).children[i];
                            }
                        }
                    }
                }
                (false, path, depth)
            }

            #[inline]
            pub fn get<Q: Ord>(&self, key: &Q) -> Option<&V>
            where
                K: Borrow<Q>,
            {
                let mut cur = self.root;
                while (cur as usize) != 0 {
                    unsafe {
                        match (*cur).search(key) {
                            Result::Ok(i) => return Option::Some(&(*cur).entries[i].1),
                            Result::Err(i) => {
                                if (*cur).children.is_empty() {
                                    return Option::None;
                                }
                                cur = (*cur).children[i];
                            }
                        }
                    }
                }
                Option::None
            }

            pub fn get_key_value<Q: Ord>(&self, key: &Q) -> Option<(&K, &V)>
            where
                K: Borrow<Q>,
            {
                let mut cur = self.root;
                while (cur as usize) != 0 {
                    unsafe {
                        match (*cur).search(key) {
                            Result::Ok(i) => {
                                return Option::Some((&(*cur).entries[i].0, &(*cur).entries[i].1));
                            }
                            Result::Err(i) => {
                                if (*cur).children.is_empty() {
                                    return Option::None;
                                }
                                cur = (*cur).children[i];
                            }
                        }
                    }
                }
                Option::None
            }

            #[inline]
            pub fn get_mut<Q: Ord>(&mut self, key: &Q) -> Option<&mut V>
            where
                K: Borrow<Q>,
            {
                let mut cur = self.root;
                while (cur as usize) != 0 {
                    unsafe {
                        match (*cur).search(key) {
                            Result::Ok(i) => return Option::Some(&mut (*cur).entries[i].1),
                            Result::Err(i) => {
                                if (*cur).children.is_empty() {
                                    return Option::None;
                                }
                                cur = (*cur).children[i];
                            }
                        }
                    }
                }
                Option::None
            }

            #[inline]
            pub fn contains_key<Q: Ord>(&self, key: &Q) -> bool
            where
                K: Borrow<Q>,
            {
                self.get(key).is_some()
            }

            pub fn insert(&mut self, key: K, value: V) -> Option<V> {
                let (found, path, depth) = self.search_path(&key);
                if found {
                    let (node, idx) = path[depth - 1];
                    unsafe {
                        return Option::Some(crate::mem::replace(&mut (*node).entries[idx].1, value));
                    }
                }
                unsafe {
                    let _ = self.insert_at_path(path, depth, key, value);
                }
                Option::None
            }

            pub fn remove_entry<Q: Ord>(&mut self, key: &Q) -> Option<(K, V)>
            where
                K: Borrow<Q>,
            {
                let (found, path, depth) = self.search_path(key);
                if !found {
                    return Option::None;
                }
                unsafe { Option::Some(self.remove_at_path(path, depth)) }
            }

            pub fn remove<Q: Ord>(&mut self, key: &Q) -> Option<V>
            where
                K: Borrow<Q>,
            {
                match self.remove_entry(key) {
                    Option::Some((_, v)) => Option::Some(v),
                    Option::None => Option::None,
                }
            }

            pub fn entry(&mut self, key: K) -> Entry<K, V> {
                let (found, path, depth) = self.search_path(&key);
                if found {
                    Entry::Occupied(OccupiedEntry {
                        map: self as *mut BTreeMap<K, V>,
                        path,
                        depth: depth as u8,
                    })
                } else {
                    Entry::Vacant(VacantEntry {
                        map: self as *mut BTreeMap<K, V>,
                        path,
                        depth: depth as u8,
                        key,
                    })
                }
            }

            pub fn append(&mut self, other: &mut BTreeMap<K, V>) {
                if other.len == 0 {
                    return;
                }
                let root = other.root;
                let cap = other.len;
                other.root = 0 as *mut BTreeNode<K, V>;
                other.len = 0;
                let mut taken: Vec<(K, V)> = Vec::with_capacity(cap);
                unsafe {
                    flatten_node(root, &mut taken);
                }
                let mut it = taken.into_iter();
                while let Option::Some((k, v)) = it.next() {
                    let _ = self.insert(k, v);
                }
            }

            pub fn split_off<Q: Ord>(&mut self, key: &Q) -> BTreeMap<K, V>
            where
                K: Borrow<Q>,
            {
                let mut rev: Vec<(K, V)> = Vec::new();
                loop {
                    let take = match self.last_key_value() {
                        Option::Some((k, _)) => {
                            <Q as crate::cmp::Ord>::cmp(<K as Borrow<Q>>::borrow(k), key)
                                != Ordering::Less
                        }
                        Option::None => false,
                    };
                    if !take {
                        break;
                    }
                    if let Option::Some(kv) = self.pop_last() {
                        rev.push(kv);
                    }
                }
                rev.reverse();
                build_from_sorted(rev)
            }

            pub fn extract_if<F: FnMut(&K, &mut V) -> bool, R: crate::ops::RangeBounds<K>>(
                &mut self,
                range: R,
                mut pred: F,
            ) -> crate::vec::VecIntoIter<(K, V)> {
                let mut extracted: Vec<(K, V)> = Vec::new();
                if self.len == 0 {
                    return extracted.into_iter();
                }
                let root = self.root;
                let cap = self.len;
                self.root = 0 as *mut BTreeNode<K, V>;
                self.len = 0;
                let mut all: Vec<(K, V)> = Vec::with_capacity(cap);
                unsafe {
                    flatten_node(root, &mut all);
                }
                let mut kept: Vec<(K, V)> = Vec::with_capacity(all.len());
                for (k, mut v) in all {
                    let in_start = match range.start_bound() {
                        crate::ops::Bound::Unbounded => true,
                        crate::ops::Bound::Included(s) => Ord::cmp(&k, s) != Ordering::Less,
                        crate::ops::Bound::Excluded(s) => Ord::cmp(&k, s) == Ordering::Greater,
                    };
                    let in_end = match range.end_bound() {
                        crate::ops::Bound::Unbounded => true,
                        crate::ops::Bound::Included(e) => Ord::cmp(&k, e) != Ordering::Greater,
                        crate::ops::Bound::Excluded(e) => Ord::cmp(&k, e) == Ordering::Less,
                    };
                    if in_start && in_end && pred(&k, &mut v) {
                        extracted.push((k, v));
                    } else {
                        kept.push((k, v));
                    }
                }
                let rebuilt = build_from_sorted(kept);
                self.root = rebuilt.root;
                self.len = rebuilt.len;
                crate::mem::forget(rebuilt);
                extracted.into_iter()
            }

            pub fn range<T: Ord, R: crate::ops::RangeBounds<T>>(&self, range: R) -> Range<K, V>
            where
                K: Borrow<T>,
            {
                let mut it = Iter::empty();
                if (self.root as usize) == 0 {
                    return Range { inner: it };
                }
                unsafe {
                    match range.start_bound() {
                        crate::ops::Bound::Unbounded => {
                            let mut cur = self.root;
                            while !(*cur).children.is_empty() {
                                it.front[it.fdepth as usize] = (cur, 0);
                                it.fdepth += 1;
                                cur = (*cur).children[0];
                            }
                            it.front[it.fdepth as usize] = (cur, 0);
                            it.fdepth += 1;
                        }
                        crate::ops::Bound::Included(k) => {
                            let mut cur = self.root;
                            while (cur as usize) != 0 {
                                match (*cur).search(k) {
                                    Result::Ok(i) => {
                                        it.front[it.fdepth as usize] = (cur, i);
                                        it.fdepth += 1;
                                        break;
                                    }
                                    Result::Err(pos) => {
                                        if (*cur).children.is_empty() {
                                            if pos < (*cur).entries.len() {
                                                it.front[it.fdepth as usize] = (cur, pos);
                                                it.fdepth += 1;
                                            } else {
                                                while it.fdepth > 0 {
                                                    let pt = (it.fdepth - 1) as usize;
                                                    if it.front[pt].1
                                                        < (*it.front[pt].0).entries.len()
                                                    {
                                                        break;
                                                    }
                                                    it.fdepth -= 1;
                                                }
                                            }
                                            break;
                                        }
                                        it.front[it.fdepth as usize] = (cur, pos);
                                        it.fdepth += 1;
                                        cur = (*cur).children[pos];
                                    }
                                }
                            }
                        }
                        crate::ops::Bound::Excluded(k) => {
                            let mut cur = self.root;
                            while (cur as usize) != 0 {
                                let pos = match (*cur).search(k) {
                                    Result::Ok(i) => i + 1,
                                    Result::Err(i) => i,
                                };
                                if (*cur).children.is_empty() {
                                    if pos < (*cur).entries.len() {
                                        it.front[it.fdepth as usize] = (cur, pos);
                                        it.fdepth += 1;
                                    } else {
                                        while it.fdepth > 0 {
                                            let pt = (it.fdepth - 1) as usize;
                                            if it.front[pt].1 < (*it.front[pt].0).entries.len() {
                                                break;
                                            }
                                            it.fdepth -= 1;
                                        }
                                    }
                                    break;
                                }
                                it.front[it.fdepth as usize] = (cur, pos);
                                it.fdepth += 1;
                                cur = (*cur).children[pos];
                            }
                        }
                    }

                    if it.fdepth == 0 {
                        return Range { inner: Iter::empty() };
                    }

                    match range.end_bound() {
                        crate::ops::Bound::Unbounded => {
                            let mut cur = self.root;
                            while !(*cur).children.is_empty() {
                                let last_c = (*cur).entries.len();
                                it.back[it.bdepth as usize] = (cur, last_c);
                                it.bdepth += 1;
                                cur = (*cur).children[last_c];
                            }
                            it.back[it.bdepth as usize] = (cur, (*cur).entries.len() - 1);
                            it.bdepth += 1;
                        }
                        crate::ops::Bound::Included(k) => {
                            let mut cur = self.root;
                            while (cur as usize) != 0 {
                                match (*cur).search(k) {
                                    Result::Ok(i) => {
                                        it.back[it.bdepth as usize] = (cur, i);
                                        it.bdepth += 1;
                                        break;
                                    }
                                    Result::Err(pos) => {
                                        if (*cur).children.is_empty() {
                                            if pos > 0 {
                                                it.back[it.bdepth as usize] = (cur, pos - 1);
                                                it.bdepth += 1;
                                            } else {
                                                while it.bdepth > 0 {
                                                    let pt = (it.bdepth - 1) as usize;
                                                    if it.back[pt].1 > 0 {
                                                        it.back[pt].1 -= 1;
                                                        break;
                                                    }
                                                    it.bdepth -= 1;
                                                }
                                            }
                                            break;
                                        }
                                        it.back[it.bdepth as usize] = (cur, pos);
                                        it.bdepth += 1;
                                        cur = (*cur).children[pos];
                                    }
                                }
                            }
                        }
                        crate::ops::Bound::Excluded(k) => {
                            let mut cur = self.root;
                            while (cur as usize) != 0 {
                                let pos = match (*cur).search(k) {
                                    Result::Ok(i) => i,
                                    Result::Err(i) => i,
                                };
                                if (*cur).children.is_empty() {
                                    if pos > 0 {
                                        it.back[it.bdepth as usize] = (cur, pos - 1);
                                        it.bdepth += 1;
                                    } else {
                                        while it.bdepth > 0 {
                                            let pt = (it.bdepth - 1) as usize;
                                            if it.back[pt].1 > 0 {
                                                it.back[pt].1 -= 1;
                                                break;
                                            }
                                            it.bdepth -= 1;
                                        }
                                    }
                                    break;
                                }
                                it.back[it.bdepth as usize] = (cur, pos);
                                it.bdepth += 1;
                                cur = (*cur).children[pos];
                            }
                        }
                    }

                    if it.bdepth == 0 {
                        return Range { inner: Iter::empty() };
                    }
                    let (fn_, fi) = it.front[(it.fdepth - 1) as usize];
                    let (bn_, bi) = it.back[(it.bdepth - 1) as usize];
                    if crate::cmp::Ord::cmp(&(*fn_).entries[fi].0, &(*bn_).entries[bi].0)
                        == Ordering::Greater
                    {
                        return Range { inner: Iter::empty() };
                    }
                }
                Range { inner: it }
            }

            pub fn range_mut<T: Ord, R: crate::ops::RangeBounds<T>>(
                &mut self,
                range: R,
            ) -> RangeMut<K, V>
            where
                K: Borrow<T>,
            {
                let r = self.range(range);
                RangeMut {
                    inner: IterMut { inner: r.inner },
                }
            }
        }

        pub struct OccupiedEntry<K, V> {
            map: *mut BTreeMap<K, V>,
            path: [(*mut BTreeNode<K, V>, usize); BTREE_MAX_DEPTH],
            depth: u8,
        }
        impl<K: core::fmt::Debug, V: core::fmt::Debug> core::fmt::Debug for OccupiedEntry<K, V> {
            fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
                f.write_str("OccupiedEntry")
            }
        }
        impl<K, V> OccupiedEntry<K, V> {
            pub fn key(&self) -> &K {
                let (n, i) = self.path[(self.depth - 1) as usize];
                unsafe { &(*n).entries[i].0 }
            }
            pub fn get(&self) -> &V {
                let (n, i) = self.path[(self.depth - 1) as usize];
                unsafe { &(*n).entries[i].1 }
            }
            pub fn get_mut(&mut self) -> &mut V {
                let (n, i) = self.path[(self.depth - 1) as usize];
                unsafe { &mut (*n).entries[i].1 }
            }
            pub fn into_mut(self) -> &mut V {
                let (n, i) = self.path[(self.depth - 1) as usize];
                unsafe { &mut (*n).entries[i].1 }
            }
            pub fn insert(&mut self, value: V) -> V {
                let (n, i) = self.path[(self.depth - 1) as usize];
                unsafe { crate::mem::replace(&mut (*n).entries[i].1, value) }
            }
            pub fn remove(self) -> V {
                unsafe { (*self.map).remove_at_path(self.path, self.depth as usize).1 }
            }
            pub fn remove_entry(self) -> (K, V) {
                unsafe { (*self.map).remove_at_path(self.path, self.depth as usize) }
            }
        }

        pub struct VacantEntry<K, V> {
            map: *mut BTreeMap<K, V>,
            path: [(*mut BTreeNode<K, V>, usize); BTREE_MAX_DEPTH],
            depth: u8,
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
                unsafe { (*self.map).insert_at_path(self.path, self.depth as usize, self.key, value) }
            }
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
            pub fn or_default(self) -> &mut V where V: crate::default::Default {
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
        }

        impl<K, V> crate::iter::IntoIterator for BTreeMap<K, V> {
            type Item = (K, V);
            type IntoIter = IntoIter<K, V>;
            fn into_iter(self) -> IntoIter<K, V> {
                self.into_sorted_vec().into_iter()
            }
        }
        impl<K, V> crate::iter::IntoIterator for &BTreeMap<K, V> {
            type Item = (&K, &V);
            type IntoIter = Iter<K, V>;
            fn into_iter(self) -> Iter<K, V> {
                self.iter()
            }
        }
        impl<K, V> crate::iter::IntoIterator for &mut BTreeMap<K, V> {
            type Item = (&K, &mut V);
            type IntoIter = IterMut<K, V>;
            fn into_iter(self) -> IterMut<K, V> {
                self.iter_mut()
            }
        }
        impl<K: crate::hash::Hash, V: crate::hash::Hash> crate::hash::Hash for BTreeMap<K, V> {
            fn hash<H: crate::hash::Hasher>(&self, state: &mut H) {
                crate::hash::Hash::hash(&self.len, state);
                let mut it = self.iter();
                while let Option::Some((k, v)) = it.next() {
                    crate::hash::Hash::hash(k, state);
                    crate::hash::Hash::hash(v, state);
                }
            }
        }
        impl<K, V> crate::default::Default for BTreeMap<K, V> {
            fn default() -> BTreeMap<K, V> {
                BTreeMap::new()
            }
        }
        impl<K: Ord, V> crate::iter::FromIterator<(K, V)> for BTreeMap<K, V> {
            fn from_iter<I: crate::iter::IntoIterator<Item = (K, V)>>(iter: I) -> BTreeMap<K, V> {
                let mut m = BTreeMap::new();
                let mut it = iter.into_iter();
                while let Option::Some((k, v)) = it.next() {
                    let _ = m.insert(k, v);
                }
                m
            }
        }
        impl<K: Ord, V, const N: usize> crate::convert::From<[(K, V); N]> for BTreeMap<K, V> {
            fn from(arr: [(K, V); N]) -> BTreeMap<K, V> {
                let mut m = BTreeMap::new();
                for (k, v) in arr {
                    let _ = m.insert(k, v);
                }
                m
            }
        }
        impl<K: Ord, V> crate::iter::Extend<(K, V)> for BTreeMap<K, V> {
            fn extend<I: crate::iter::IntoIterator<Item = (K, V)>>(&mut self, iter: I) {
                let mut it = iter.into_iter();
                while let Option::Some((k, v)) = it.next() {
                    let _ = self.insert(k, v);
                }
            }
        }
        impl<'a, K: Ord + crate::marker::Copy, V: crate::marker::Copy>
            crate::iter::Extend<(&'a K, &'a V)> for BTreeMap<K, V>
        {
            fn extend<I: crate::iter::IntoIterator<Item = (&'a K, &'a V)>>(&mut self, iter: I) {
                let mut it = iter.into_iter();
                while let Option::Some((k, v)) = it.next() {
                    let _ = self.insert(*k, *v);
                }
            }
        }
        impl<K: crate::clone::Clone, V: crate::clone::Clone> crate::clone::Clone for BTreeMap<K, V> {
            fn clone(&self) -> BTreeMap<K, V> {
                BTreeMap {
                    root: unsafe { clone_node(self.root) },
                    len: self.len,
                }
            }
        }
        impl<K: PartialEq, V: PartialEq> PartialEq for BTreeMap<K, V> {
            fn eq(&self, other: &BTreeMap<K, V>) -> bool {
                if self.len != other.len {
                    return false;
                }
                let mut ia = self.iter();
                let mut ib = other.iter();
                while let Option::Some((ka, va)) = ia.next() {
                    match ib.next() {
                        Option::Some((kb, vb)) => {
                            if !PartialEq::eq(ka, kb) || !PartialEq::eq(va, vb) {
                                return false;
                            }
                        }
                        Option::None => return false,
                    }
                }
                true
            }
        }
        impl<K: Eq, V: Eq> Eq for BTreeMap<K, V> {}
        impl<K: PartialOrd, V: PartialOrd> PartialOrd for BTreeMap<K, V> {
            fn partial_cmp(&self, other: &BTreeMap<K, V>) -> Option<crate::cmp::Ordering> {
                let mut ia = self.iter();
                let mut ib = other.iter();
                loop {
                    match (ia.next(), ib.next()) {
                        (Option::Some((ka, va)), Option::Some((kb, vb))) => {
                            match PartialOrd::partial_cmp(ka, kb) {
                                Option::Some(crate::cmp::Ordering::Equal) => {}
                                ord => return ord,
                            }
                            match PartialOrd::partial_cmp(va, vb) {
                                Option::Some(crate::cmp::Ordering::Equal) => {}
                                ord => return ord,
                            }
                        }
                        (Option::None, Option::None) => {
                            return Option::Some(crate::cmp::Ordering::Equal);
                        }
                        (Option::None, Option::Some(_)) => {
                            return Option::Some(crate::cmp::Ordering::Less);
                        }
                        (Option::Some(_), Option::None) => {
                            return Option::Some(crate::cmp::Ordering::Greater);
                        }
                    }
                }
            }
        }
        impl<K: Ord, V: Ord> Ord for BTreeMap<K, V> {
            fn cmp(&self, other: &BTreeMap<K, V>) -> crate::cmp::Ordering {
                let mut ia = self.iter();
                let mut ib = other.iter();
                loop {
                    match (ia.next(), ib.next()) {
                        (Option::Some((ka, va)), Option::Some((kb, vb))) => {
                            match Ord::cmp(ka, kb) {
                                crate::cmp::Ordering::Equal => {}
                                ord => return ord,
                            }
                            match Ord::cmp(va, vb) {
                                crate::cmp::Ordering::Equal => {}
                                ord => return ord,
                            }
                        }
                        (Option::None, Option::None) => return crate::cmp::Ordering::Equal,
                        (Option::None, Option::Some(_)) => return crate::cmp::Ordering::Less,
                        (Option::Some(_), Option::None) => return crate::cmp::Ordering::Greater,
                    }
                }
            }
        }
        impl<K: Ord, V, Q: Ord + ?Sized> crate::ops::Index<&Q> for BTreeMap<K, V>
        where
            K: Borrow<Q>,
        {
            type Output = V;
            fn index(&self, key: &Q) -> &V {
                self.get(key).expect("no entry found for key")
            }
        }
        impl<K: crate::fmt::Debug, V: crate::fmt::Debug> crate::fmt::Debug for BTreeMap<K, V> {
            fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
                let mut m = f.debug_map();
                let mut it = self.iter();
                while let Option::Some((k, v)) = it.next() {
                    m.entry(k, v);
                }
                m.finish()
            }
        }
    }

    pub mod btree_set {
        use crate::borrow::Borrow;
        use crate::cmp::{Eq, Ord, PartialEq};
        use crate::option::Option;

        pub type Iter<T> = super::btree_map::Keys<T, ()>;
        pub type IntoIter<T> = super::hash_set::IntoIter<T>;

        pub struct BTreeSet<T> {
            map: super::btree_map::BTreeMap<T, ()>,
        }
        impl<T> BTreeSet<T> {
            pub const fn new() -> BTreeSet<T> {
                BTreeSet { map: super::btree_map::BTreeMap::new() }
            }
            #[inline]
            pub fn len(&self) -> usize { self.map.len() }
            #[inline]
            pub fn is_empty(&self) -> bool { self.map.is_empty() }
            pub fn clear(&mut self) { self.map.clear(); }
            pub fn first(&self) -> Option<&T> {
                match self.map.first_key_value() {
                    Option::Some((k, _)) => Option::Some(k),
                    Option::None => Option::None,
                }
            }
            pub fn last(&self) -> Option<&T> {
                match self.map.last_key_value() {
                    Option::Some((k, _)) => Option::Some(k),
                    Option::None => Option::None,
                }
            }
            pub fn pop_first(&mut self) -> Option<T> {
                match self.map.pop_first() {
                    Option::Some((k, _)) => Option::Some(k),
                    Option::None => Option::None,
                }
            }
            pub fn pop_last(&mut self) -> Option<T> {
                match self.map.pop_last() {
                    Option::Some((k, _)) => Option::Some(k),
                    Option::None => Option::None,
                }
            }
            pub fn iter(&self) -> Iter<T> { self.map.keys() }
            pub fn retain<F: FnMut(&T) -> bool>(&mut self, mut f: F) {
                self.map.retain(|k, _| f(k));
            }
        }

        pub struct Range<T> {
            inner: super::btree_map::Range<T, ()>,
        }
        impl<T> crate::clone::Clone for Range<T> {
            fn clone(&self) -> Range<T> { Range { inner: self.inner.clone() } }
        }
        impl<T> crate::iter::Iterator for Range<T> {
            type Item = &T;
            fn next(&mut self) -> Option<&T> {
                match self.inner.next() {
                    Option::Some((k, _)) => Option::Some(k),
                    Option::None => Option::None,
                }
            }
        }
        impl<T> crate::iter::DoubleEndedIterator for Range<T> {
            fn next_back(&mut self) -> Option<&T> {
                match self.inner.next_back() {
                    Option::Some((k, _)) => Option::Some(k),
                    Option::None => Option::None,
                }
            }
        }

        pub struct Difference<T> {
            a: Iter<T>,
            b: &BTreeSet<T>,
        }
        impl<T: Ord> crate::iter::Iterator for Difference<T> {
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

        pub struct Intersection<T> {
            a: Iter<T>,
            b: &BTreeSet<T>,
        }
        impl<T: Ord> crate::iter::Iterator for Intersection<T> {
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

        pub struct Union<T> {
            a: Iter<T>,
            b: Iter<T>,
            pa: Option<&T>,
            pb: Option<&T>,
        }
        impl<T: Ord> crate::iter::Iterator for Union<T> {
            type Item = &T;
            fn next(&mut self) -> Option<&T> {
                if self.pa.is_none() {
                    self.pa = self.a.next();
                }
                if self.pb.is_none() {
                    self.pb = self.b.next();
                }
                match (self.pa, self.pb) {
                    (Option::Some(ka), Option::Some(kb)) => match crate::cmp::Ord::cmp(ka, kb) {
                        crate::cmp::Ordering::Less => {
                            self.pa = Option::None;
                            Option::Some(ka)
                        }
                        crate::cmp::Ordering::Greater => {
                            self.pb = Option::None;
                            Option::Some(kb)
                        }
                        crate::cmp::Ordering::Equal => {
                            self.pa = Option::None;
                            self.pb = Option::None;
                            Option::Some(ka)
                        }
                    },
                    (Option::Some(ka), Option::None) => {
                        self.pa = Option::None;
                        Option::Some(ka)
                    }
                    (Option::None, Option::Some(kb)) => {
                        self.pb = Option::None;
                        Option::Some(kb)
                    }
                    (Option::None, Option::None) => Option::None,
                }
            }
        }

        pub struct SymmetricDifference<T> {
            a: Iter<T>,
            b: Iter<T>,
            pa: Option<&T>,
            pb: Option<&T>,
        }
        impl<T: Ord> crate::iter::Iterator for SymmetricDifference<T> {
            type Item = &T;
            fn next(&mut self) -> Option<&T> {
                loop {
                    if self.pa.is_none() {
                        self.pa = self.a.next();
                    }
                    if self.pb.is_none() {
                        self.pb = self.b.next();
                    }
                    match (self.pa, self.pb) {
                        (Option::Some(ka), Option::Some(kb)) => match crate::cmp::Ord::cmp(ka, kb) {
                            crate::cmp::Ordering::Less => {
                                self.pa = Option::None;
                                return Option::Some(ka);
                            }
                            crate::cmp::Ordering::Greater => {
                                self.pb = Option::None;
                                return Option::Some(kb);
                            }
                            crate::cmp::Ordering::Equal => {
                                self.pa = Option::None;
                                self.pb = Option::None;
                            }
                        },
                        (Option::Some(ka), Option::None) => {
                            self.pa = Option::None;
                            return Option::Some(ka);
                        }
                        (Option::None, Option::Some(kb)) => {
                            self.pb = Option::None;
                            return Option::Some(kb);
                        }
                        (Option::None, Option::None) => return Option::None,
                    }
                }
            }
        }

        impl<T: Ord> BTreeSet<T> {
            pub fn insert(&mut self, value: T) -> bool { self.map.insert(value, ()).is_none() }
            pub fn contains<Q: Ord + ?Sized>(&self, value: &Q) -> bool where T: Borrow<Q> {
                self.map.contains_key(value)
            }
            pub fn get<Q: Ord + ?Sized>(&self, value: &Q) -> Option<&T> where T: Borrow<Q> {
                match self.map.get_key_value(value) {
                    Option::Some((k, _)) => Option::Some(k),
                    Option::None => Option::None,
                }
            }
            pub fn remove<Q: Ord + ?Sized>(&mut self, value: &Q) -> bool where T: Borrow<Q> {
                self.map.remove(value).is_some()
            }
            pub fn take<Q: Ord + ?Sized>(&mut self, value: &Q) -> Option<T> where T: Borrow<Q> {
                match self.map.remove_entry(value) {
                    Option::Some((k, _)) => Option::Some(k),
                    Option::None => Option::None,
                }
            }
            pub fn split_off<Q: Ord>(&mut self, key: &Q) -> BTreeSet<T> where T: Borrow<Q> {
                BTreeSet { map: self.map.split_off(key) }
            }
            pub fn append(&mut self, other: &mut BTreeSet<T>) {
                self.map.append(&mut other.map);
            }
            pub fn range<K: Ord, R: crate::ops::RangeBounds<K>>(&self, range: R) -> Range<T>
            where
                T: Borrow<K>,
            {
                Range { inner: self.map.range(range) }
            }
            pub fn difference(&self, other: &BTreeSet<T>) -> Difference<T> {
                Difference { a: self.iter(), b: other }
            }
            pub fn intersection(&self, other: &BTreeSet<T>) -> Intersection<T> {
                Intersection { a: self.iter(), b: other }
            }
            pub fn union(&self, other: &BTreeSet<T>) -> Union<T> {
                Union { a: self.iter(), b: other.iter(), pa: Option::None, pb: Option::None }
            }
            pub fn symmetric_difference(&self, other: &BTreeSet<T>) -> SymmetricDifference<T> {
                SymmetricDifference { a: self.iter(), b: other.iter(), pa: Option::None, pb: Option::None }
            }
            pub fn is_subset(&self, other: &BTreeSet<T>) -> bool {
                for v in self.iter() {
                    if !other.contains(v) {
                        return false;
                    }
                }
                true
            }
            pub fn is_superset(&self, other: &BTreeSet<T>) -> bool {
                other.is_subset(self)
            }
            pub fn is_disjoint(&self, other: &BTreeSet<T>) -> bool {
                for v in self.iter() {
                    if other.contains(v) {
                        return false;
                    }
                }
                true
            }
        }
        impl<T: Ord, const N: usize> crate::convert::From<[T; N]> for BTreeSet<T> {
            fn from(arr: [T; N]) -> BTreeSet<T> {
                let mut s = BTreeSet::new();
                for v in arr {
                    let _ = s.insert(v);
                }
                s
            }
        }
        impl<T> crate::iter::IntoIterator for BTreeSet<T> {
            type Item = T;
            type IntoIter = super::hash_set::IntoIter<T>;
            fn into_iter(self) -> super::hash_set::IntoIter<T> {
                super::hash_set::IntoIter { inner: self.map.into_iter() }
            }
        }
        impl<T> crate::iter::IntoIterator for &BTreeSet<T> {
            type Item = &T;
            type IntoIter = Iter<T>;
            fn into_iter(self) -> Iter<T> { self.iter() }
        }
        impl<T> crate::default::Default for BTreeSet<T> {
            fn default() -> BTreeSet<T> { BTreeSet::new() }
        }
        impl<T: crate::clone::Clone> crate::clone::Clone for BTreeSet<T> {
            fn clone(&self) -> BTreeSet<T> { BTreeSet { map: self.map.clone() } }
        }
        impl<T: PartialEq> PartialEq for BTreeSet<T> {
            fn eq(&self, other: &BTreeSet<T>) -> bool { self.map == other.map }
        }
        impl<T: Eq> Eq for BTreeSet<T> {}
        impl<T: PartialOrd> PartialOrd for BTreeSet<T> {
            fn partial_cmp(&self, other: &BTreeSet<T>) -> Option<crate::cmp::Ordering> {
                let mut ia = self.iter();
                let mut ib = other.iter();
                loop {
                    match (ia.next(), ib.next()) {
                        (Option::Some(a), Option::Some(b)) => match PartialOrd::partial_cmp(a, b) {
                            Option::Some(crate::cmp::Ordering::Equal) => {}
                            ord => return ord,
                        },
                        (Option::None, Option::None) => {
                            return Option::Some(crate::cmp::Ordering::Equal);
                        }
                        (Option::None, Option::Some(_)) => {
                            return Option::Some(crate::cmp::Ordering::Less);
                        }
                        (Option::Some(_), Option::None) => {
                            return Option::Some(crate::cmp::Ordering::Greater);
                        }
                    }
                }
            }
        }
        impl<T: Ord> Ord for BTreeSet<T> {
            fn cmp(&self, other: &BTreeSet<T>) -> crate::cmp::Ordering {
                let mut ia = self.iter();
                let mut ib = other.iter();
                loop {
                    match (ia.next(), ib.next()) {
                        (Option::Some(a), Option::Some(b)) => match Ord::cmp(a, b) {
                            crate::cmp::Ordering::Equal => {}
                            ord => return ord,
                        },
                        (Option::None, Option::None) => return crate::cmp::Ordering::Equal,
                        (Option::None, Option::Some(_)) => return crate::cmp::Ordering::Less,
                        (Option::Some(_), Option::None) => return crate::cmp::Ordering::Greater,
                    }
                }
            }
        }
        impl<T: Ord> crate::iter::FromIterator<T> for BTreeSet<T> {
            fn from_iter<I: crate::iter::IntoIterator<Item = T>>(iter: I) -> BTreeSet<T> {
                let mut s = BTreeSet::new();
                let mut it = iter.into_iter();
                while let Option::Some(v) = it.next() {
                    let _ = s.insert(v);
                }
                s
            }
        }
        impl<T: Ord> crate::iter::Extend<T> for BTreeSet<T> {
            fn extend<I: crate::iter::IntoIterator<Item = T>>(&mut self, iter: I) {
                let mut it = iter.into_iter();
                while let Option::Some(v) = it.next() {
                    let _ = self.insert(v);
                }
            }
        }
        impl<T: Ord + crate::marker::Copy> crate::iter::Extend<&T> for BTreeSet<T> {
            fn extend<I: crate::iter::IntoIterator<Item = &T>>(&mut self, iter: I) {
                let mut it = iter.into_iter();
                while let Option::Some(v) = it.next() {
                    let _ = self.insert(*v);
                }
            }
        }
        impl<T: crate::fmt::Debug> crate::fmt::Debug for BTreeSet<T> {
            fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
                let mut s = f.debug_set();
                let mut it = self.iter();
                while let Option::Some(k) = it.next() {
                    s.entry(k);
                }
                s.finish()
            }
        }
    }

    pub mod vec_deque {
        use crate::option::Option;
        use crate::vec::Vec;

        pub struct VecDeque<T> {
            buf: *mut T,
            head: usize,
            len: usize,
            cap: usize,
        }

        impl<T> VecDeque<T> {
            pub const fn new() -> VecDeque<T> {
                VecDeque {
                    buf: 8 as *mut T,
                    head: 0,
                    len: 0,
                    cap: 0,
                }
            }

            pub fn with_capacity(capacity: usize) -> VecDeque<T> {
                if capacity == 0 {
                    return VecDeque::new();
                }
                let mut c: usize = 4;
                while c < capacity {
                    c *= 2;
                }
                let elem_sz = crate::mem::size_of::<T>();
                let align = crate::mem::align_of::<T>();
                let ptr = if elem_sz == 0 {
                    align as *mut T
                } else if align > 16 {
                    unsafe {
                        crate::alloc::alloc(crate::alloc::Layout::from_size_align_unchecked(
                            c * elem_sz,
                            align,
                        )) as *mut T
                    }
                } else {
                    unsafe { crate::alloc::malloc(c * elem_sz) as *mut T }
                };
                VecDeque {
                    buf: ptr,
                    head: 0,
                    len: 0,
                    cap: c,
                }
            }

            pub fn len(&self) -> usize { self.len }
            pub fn is_empty(&self) -> bool { self.len == 0 }
            pub fn capacity(&self) -> usize { self.cap }

            pub fn reserve(&mut self, additional: usize) {
                let needed = self.len + additional;
                while self.cap < needed {
                    self.grow();
                }
            }

            pub fn reserve_exact(&mut self, additional: usize) {
                self.reserve(additional);
            }

            pub fn shrink_to_fit(&mut self) {}

            pub fn resize(&mut self, new_len: usize, value: T)
            where
                T: crate::clone::Clone,
            {
                while self.len > new_len {
                    self.pop_back();
                }
                while self.len < new_len {
                    self.push_back(value.clone());
                }
            }

            fn phys(&self, idx: usize) -> usize {
                (self.head + idx) & (self.cap - 1)
            }

            fn grow(&mut self) {
                let new_cap = if self.cap == 0 { 4 } else { self.cap * 2 };
                let elem_sz = crate::mem::size_of::<T>();
                if elem_sz == 0 {
                    self.cap = new_cap;
                    return;
                }
                let align = crate::mem::align_of::<T>();
                let new_buf = if align > 16 {
                    unsafe {
                        crate::alloc::alloc(crate::alloc::Layout::from_size_align_unchecked(
                            new_cap * elem_sz,
                            align,
                        )) as *mut T
                    }
                } else {
                    unsafe { crate::alloc::malloc(new_cap * elem_sz) as *mut T }
                };
                let mut i: usize = 0;
                while i < self.len {
                    let src_idx = self.phys(i);
                    let src = ((self.buf as usize) + src_idx * elem_sz) as *const T;
                    let dst = ((new_buf as usize) + i * elem_sz) as *mut T;
                    unsafe {
                        let v = crate::ptr::read(src);
                        crate::ptr::write(dst, v);
                    }
                    i += 1;
                }
                if self.cap > 0 {
                    unsafe { crate::alloc::__dealloc_aligned(self.buf as *mut u8, align); }
                }
                self.buf = new_buf;
                self.head = 0;
                self.cap = new_cap;
            }

            pub fn push_back(&mut self, value: T) {
                if self.len == self.cap {
                    self.grow();
                }
                let idx = self.phys(self.len);
                let elem_sz = crate::mem::size_of::<T>();
                let p = ((self.buf as usize) + idx * elem_sz) as *mut T;
                unsafe { crate::ptr::write(p, value); }
                self.len += 1;
            }

            pub fn push_front(&mut self, value: T) {
                if self.len == self.cap {
                    self.grow();
                }
                self.head = self.head.wrapping_sub(1) & (self.cap - 1);
                let elem_sz = crate::mem::size_of::<T>();
                let p = ((self.buf as usize) + self.head * elem_sz) as *mut T;
                unsafe { crate::ptr::write(p, value); }
                self.len += 1;
            }

            pub fn insert(&mut self, index: usize, value: T) {
                if index > self.len {
                    panic!("index out of bounds");
                }
                if self.len == self.cap {
                    self.grow();
                }
                let elem_sz = crate::mem::size_of::<T>();
                let mut i = self.len;
                while i > index {
                    let src_idx = self.phys(i - 1);
                    let dst_idx = self.phys(i);
                    unsafe {
                        let src = ((self.buf as usize) + src_idx * elem_sz) as *const T;
                        let dst = ((self.buf as usize) + dst_idx * elem_sz) as *mut T;
                        let v = crate::ptr::read(src);
                        crate::ptr::write(dst, v);
                    }
                    i -= 1;
                }
                let dst_idx = self.phys(index);
                unsafe {
                    let dst = ((self.buf as usize) + dst_idx * elem_sz) as *mut T;
                    crate::ptr::write(dst, value);
                }
                self.len += 1;
            }

            pub fn pop_back(&mut self) -> Option<T> {
                if self.len == 0 {
                    return Option::None;
                }
                self.len -= 1;
                let idx = self.phys(self.len);
                let elem_sz = crate::mem::size_of::<T>();
                let p = ((self.buf as usize) + idx * elem_sz) as *const T;
                Option::Some(unsafe { crate::ptr::read(p) })
            }

            pub fn truncate(&mut self, len: usize) {
                while self.len > len {
                    let _ = self.pop_back();
                }
            }

            pub fn pop_front(&mut self) -> Option<T> {
                if self.len == 0 {
                    return Option::None;
                }
                let elem_sz = crate::mem::size_of::<T>();
                let p = ((self.buf as usize) + self.head * elem_sz) as *const T;
                let v = unsafe { crate::ptr::read(p) };
                self.head = (self.head + 1) & (self.cap - 1);
                self.len -= 1;
                Option::Some(v)
            }

            pub fn pop_front_if<F: FnOnce(&mut T) -> bool>(&mut self, predicate: F) -> Option<T> {
                match self.front_mut() {
                    Option::Some(first) => {
                        if predicate(first) {
                            self.pop_front()
                        } else {
                            Option::None
                        }
                    }
                    Option::None => Option::None,
                }
            }

            pub fn pop_back_if<F: FnOnce(&mut T) -> bool>(&mut self, predicate: F) -> Option<T> {
                match self.back_mut() {
                    Option::Some(last) => {
                        if predicate(last) {
                            self.pop_back()
                        } else {
                            Option::None
                        }
                    }
                    Option::None => Option::None,
                }
            }

            pub fn get(&self, index: usize) -> Option<&T> {
                if index >= self.len {
                    return Option::None;
                }
                let idx = self.phys(index);
                let elem_sz = crate::mem::size_of::<T>();
                let p = ((self.buf as usize) + idx * elem_sz) as *const T;
                Option::Some(unsafe { &*p })
            }

            pub fn get_mut(&mut self, index: usize) -> Option<&mut T> {
                if index >= self.len {
                    return Option::None;
                }
                let idx = self.phys(index);
                let elem_sz = crate::mem::size_of::<T>();
                let p = ((self.buf as usize) + idx * elem_sz) as *mut T;
                Option::Some(unsafe { &mut *p })
            }

            pub fn front(&self) -> Option<&T> { self.get(0) }
            pub fn front_mut(&mut self) -> Option<&mut T> { self.get_mut(0) }
            pub fn back(&self) -> Option<&T> {
                if self.len == 0 { Option::None } else { self.get(self.len - 1) }
            }
            pub fn back_mut(&mut self) -> Option<&mut T> {
                if self.len == 0 { Option::None } else { self.get_mut(self.len - 1) }
            }

            pub fn binary_search(&self, x: &T) -> crate::result::Result<usize, usize>
            where
                T: crate::cmp::Ord,
            {
                self.binary_search_by(|p| crate::cmp::Ord::cmp(p, x))
            }

            pub fn binary_search_by<F>(&self, mut f: F) -> crate::result::Result<usize, usize>
            where
                F: FnMut(&T) -> crate::cmp::Ordering,
            {
                let mut size = self.len;
                let mut left: usize = 0;
                let mut right = size;
                while left < right {
                    let mid = left + size / 2;
                    let elem = self.get(mid).unwrap();
                    let cmp = f(elem);
                    if cmp == crate::cmp::Ordering::Less {
                        left = mid + 1;
                    } else if cmp == crate::cmp::Ordering::Greater {
                        right = mid;
                    } else {
                        return crate::result::Result::Ok(mid);
                    }
                    size = right - left;
                }
                crate::result::Result::Err(left)
            }

            pub fn binary_search_by_key<B, F>(&self, b: &B, mut f: F) -> crate::result::Result<usize, usize>
            where
                F: FnMut(&T) -> B,
                B: crate::cmp::Ord,
            {
                self.binary_search_by(|k| crate::cmp::Ord::cmp(&f(k), b))
            }

            pub fn partition_point<P>(&self, mut pred: P) -> usize
            where
                P: FnMut(&T) -> bool,
            {
                let mut left: usize = 0;
                let mut right = self.len;
                while left < right {
                    let mid = left + (right - left) / 2;
                    if pred(self.get(mid).unwrap()) {
                        left = mid + 1;
                    } else {
                        right = mid;
                    }
                }
                left
            }

            pub fn clear(&mut self) {
                if crate::mem::needs_drop::<T>() {
                    while let Option::Some(_) = self.pop_front() {}
                } else {
                    self.head = 0;
                    self.len = 0;
                }
            }

            pub fn drain<R: crate::ops::RangeBounds<usize>>(&mut self, range: R) -> crate::vec::VecIntoIter<T> {
                let start = match range.start_bound() {
                    crate::ops::Bound::Included(&s) => s,
                    crate::ops::Bound::Excluded(&s) => s + 1,
                    crate::ops::Bound::Unbounded => 0,
                };
                let end = match range.end_bound() {
                    crate::ops::Bound::Included(&e) => e + 1,
                    crate::ops::Bound::Excluded(&e) => e,
                    crate::ops::Bound::Unbounded => self.len,
                };
                let mut drained: crate::vec::Vec<T> = crate::vec::Vec::new();
                if start >= end || start >= self.len {
                    return drained.into_iter();
                }
                let end = if end > self.len { self.len } else { end };
                if start == 0 {
                    let mut i: usize = 0;
                    while i < end {
                        if let Option::Some(v) = self.pop_front() {
                            drained.push(v);
                        }
                        i += 1;
                    }
                    return drained.into_iter();
                }
                let count = end - start;
                let mut i: usize = 0;
                while i < count {
                    let p = self.phys(start + i);
                    drained.push(unsafe { crate::ptr::read(self.buf.add(p)) });
                    i += 1;
                }
                let mut j: usize = end;
                while j < self.len {
                    let src = self.phys(j);
                    let dst = self.phys(j - count);
                    unsafe {
                        let v = crate::ptr::read(self.buf.add(src));
                        crate::ptr::write(self.buf.add(dst), v);
                    }
                    j += 1;
                }
                self.len -= count;
                drained.into_iter()
            }

            pub fn append(&mut self, other: &mut VecDeque<T>) {
                while let Option::Some(v) = other.pop_front() {
                    self.push_back(v);
                }
            }

            pub fn retain<F: FnMut(&T) -> bool>(&mut self, mut f: F) {
                let n = self.len;
                let mut i: usize = 0;
                while i < n {
                    if let Option::Some(v) = self.pop_front() {
                        if f(&v) {
                            self.push_back(v);
                        }
                    }
                    i += 1;
                }
            }

            pub fn retain_mut<F: FnMut(&mut T) -> bool>(&mut self, mut f: F) {
                let n = self.len;
                let mut i: usize = 0;
                while i < n {
                    if let Option::Some(mut v) = self.pop_front() {
                        if f(&mut v) {
                            self.push_back(v);
                        }
                    }
                    i += 1;
                }
            }

            pub fn iter(&self) -> Iter<T> {
                Iter { deque: self as *const VecDeque<T>, idx: 0, end: self.len }
            }

            pub fn iter_mut(&mut self) -> IterMut<T> {
                IterMut { deque: self as *mut VecDeque<T>, idx: 0, end: self.len }
            }

            pub fn range<R: crate::ops::RangeBounds<usize>>(&self, range: R) -> Iter<T> {
                let start = match range.start_bound() {
                    crate::ops::Bound::Included(n) => *n,
                    crate::ops::Bound::Excluded(n) => *n + 1,
                    crate::ops::Bound::Unbounded => 0,
                };
                let end = match range.end_bound() {
                    crate::ops::Bound::Included(n) => *n + 1,
                    crate::ops::Bound::Excluded(n) => *n,
                    crate::ops::Bound::Unbounded => self.len,
                };
                if start > end || end > self.len {
                    panic!("VecDeque::range out of bounds");
                }
                Iter { deque: self as *const VecDeque<T>, idx: start, end }
            }

            pub fn range_mut<R: crate::ops::RangeBounds<usize>>(&mut self, range: R) -> IterMut<T> {
                let start = match range.start_bound() {
                    crate::ops::Bound::Included(n) => *n,
                    crate::ops::Bound::Excluded(n) => *n + 1,
                    crate::ops::Bound::Unbounded => 0,
                };
                let end = match range.end_bound() {
                    crate::ops::Bound::Included(n) => *n + 1,
                    crate::ops::Bound::Excluded(n) => *n,
                    crate::ops::Bound::Unbounded => self.len,
                };
                if start > end || end > self.len {
                    panic!("VecDeque::range_mut out of bounds");
                }
                IterMut { deque: self as *mut VecDeque<T>, idx: start, end }
            }

            pub fn swap(&mut self, i: usize, j: usize) {
                if i >= self.len || j >= self.len {
                    panic!("VecDeque::swap index out of bounds");
                }
                if i == j {
                    return;
                }
                let elem_sz = crate::mem::size_of::<T>();
                if elem_sz == 0 {
                    return;
                }
                let pi = ((self.buf as usize) + self.phys(i) * elem_sz) as *mut T;
                let pj = ((self.buf as usize) + self.phys(j) * elem_sz) as *mut T;
                unsafe {
                    let a = crate::ptr::read(pi);
                    let b = crate::ptr::read(pj);
                    crate::ptr::write(pi, b);
                    crate::ptr::write(pj, a);
                }
            }

            pub fn rotate_left(&mut self, mid: usize) {
                if mid > self.len {
                    panic!("VecDeque::rotate_left out of bounds");
                }
                if self.len <= 1 || mid == 0 || mid == self.len {
                    return;
                }
                let mut i: usize = 0;
                while i < mid {
                    if let Option::Some(v) = self.pop_front() {
                        self.push_back(v);
                    }
                    i += 1;
                }
            }

            pub fn rotate_right(&mut self, k: usize) {
                if k > self.len {
                    panic!("VecDeque::rotate_right out of bounds");
                }
                if self.len <= 1 || k == 0 || k == self.len {
                    return;
                }
                let mut i: usize = 0;
                while i < k {
                    if let Option::Some(v) = self.pop_back() {
                        self.push_front(v);
                    }
                    i += 1;
                }
            }

            pub fn remove(&mut self, index: usize) -> Option<T> {
                if index >= self.len {
                    return Option::None;
                }
                if index == 0 {
                    return self.pop_front();
                }
                if index + 1 == self.len {
                    return self.pop_back();
                }
                let elem_sz = crate::mem::size_of::<T>();
                let p = ((self.buf as usize) + self.phys(index) * elem_sz) as *mut T;
                let val = unsafe { crate::ptr::read(p) };
                let mut i = index;
                while i + 1 < self.len {
                    let dst = ((self.buf as usize) + self.phys(i) * elem_sz) as *mut T;
                    let src = ((self.buf as usize) + self.phys(i + 1) * elem_sz) as *const T;
                    unsafe {
                        let v = crate::ptr::read(src);
                        crate::ptr::write(dst, v);
                    }
                    i += 1;
                }
                self.len -= 1;
                Option::Some(val)
            }

            pub fn swap_remove_front(&mut self, index: usize) -> Option<T> {
                if index >= self.len {
                    return Option::None;
                }
                if index != 0 {
                    self.swap(0, index);
                }
                self.pop_front()
            }

            pub fn swap_remove_back(&mut self, index: usize) -> Option<T> {
                if index >= self.len {
                    return Option::None;
                }
                let last = self.len - 1;
                if index != last {
                    self.swap(index, last);
                }
                self.pop_back()
            }

            pub fn as_slices(&self) -> (&[T], &[T]) {
                if self.len == 0 || self.cap == 0 {
                    let empty = unsafe { crate::slice::from_raw_parts(1 as *const T, 0) };
                    return (empty, empty);
                }
                let head = self.head;
                let end = head + self.len;
                if end <= self.cap {
                    let a = unsafe { crate::slice::from_raw_parts(self.buf.add(head) as *const T, self.len) };
                    let b = unsafe { crate::slice::from_raw_parts(1 as *const T, 0) };
                    (a, b)
                } else {
                    let first_len = self.cap - head;
                    let second_len = self.len - first_len;
                    let a = unsafe { crate::slice::from_raw_parts(self.buf.add(head) as *const T, first_len) };
                    let b = unsafe { crate::slice::from_raw_parts(self.buf as *const T, second_len) };
                    (a, b)
                }
            }
        }

        impl<T> crate::ops::Drop for VecDeque<T> {
            fn drop(&mut self) {
                self.clear();
                if self.cap > 0 && crate::mem::size_of::<T>() > 0 {
                    unsafe {
                        crate::alloc::__dealloc_aligned(
                            self.buf as *mut u8,
                            crate::mem::align_of::<T>(),
                        );
                    }
                }
            }
        }

        pub struct Iter<T> {
            deque: *const VecDeque<T>,
            idx: usize,
            end: usize,
        }
        impl<T> crate::iter::Iterator for Iter<T> {
            type Item = &T;
            fn next(&mut self) -> Option<&T> {
                let d = unsafe { &*self.deque };
                if self.idx < self.end {
                    let i = self.idx;
                    self.idx += 1;
                    d.get(i)
                } else {
                    Option::None
                }
            }
            fn size_hint(&self) -> (usize, Option<usize>) {
                let n = self.end - self.idx;
                (n, Option::Some(n))
            }
        }
        pub struct IterMut<T> {
            deque: *mut VecDeque<T>,
            idx: usize,
            end: usize,
        }
        impl<T> crate::iter::Iterator for IterMut<T> {
            type Item = &mut T;
            fn next(&mut self) -> Option<&mut T> {
                let d = unsafe { &mut *self.deque };
                if self.idx < self.end {
                    let i = self.idx;
                    self.idx += 1;
                    d.get_mut(i)
                } else {
                    Option::None
                }
            }
            fn size_hint(&self) -> (usize, Option<usize>) {
                let n = self.end - self.idx;
                (n, Option::Some(n))
            }
        }
        impl<T> crate::iter::DoubleEndedIterator for Iter<T> {
            fn next_back(&mut self) -> Option<&T> {
                let d = unsafe { &*self.deque };
                if self.idx < self.end {
                    self.end -= 1;
                    d.get(self.end)
                } else {
                    Option::None
                }
            }
        }
        impl<T> crate::iter::ExactSizeIterator for Iter<T> {
            fn len(&self) -> usize {
                self.end - self.idx
            }
        }
        impl<T> crate::iter::DoubleEndedIterator for IterMut<T> {
            fn next_back(&mut self) -> Option<&mut T> {
                let d = unsafe { &mut *self.deque };
                if self.idx < self.end {
                    self.end -= 1;
                    d.get_mut(self.end)
                } else {
                    Option::None
                }
            }
        }
        impl<T> crate::iter::ExactSizeIterator for IterMut<T> {
            fn len(&self) -> usize {
                self.end - self.idx
            }
        }

        pub struct IntoIter<T> {
            deque: VecDeque<T>,
        }
        impl<T> crate::iter::Iterator for IntoIter<T> {
            type Item = T;
            fn next(&mut self) -> Option<T> {
                self.deque.pop_front()
            }
            fn size_hint(&self) -> (usize, Option<usize>) {
                let n = self.deque.len();
                (n, Option::Some(n))
            }
        }
        impl<T> crate::iter::DoubleEndedIterator for IntoIter<T> {
            fn next_back(&mut self) -> Option<T> {
                self.deque.pop_back()
            }
        }
        impl<T> crate::iter::ExactSizeIterator for IntoIter<T> {
            fn len(&self) -> usize {
                self.deque.len()
            }
        }
        impl<T> crate::iter::IntoIterator for VecDeque<T> {
            type Item = T;
            type IntoIter = IntoIter<T>;
            fn into_iter(self) -> IntoIter<T> { IntoIter { deque: self } }
        }
        impl<T> crate::iter::IntoIterator for &VecDeque<T> {
            type Item = &T;
            type IntoIter = Iter<T>;
            fn into_iter(self) -> Iter<T> { self.iter() }
        }
        impl<T> crate::ops::Index<usize> for VecDeque<T> {
            type Output = T;
            fn index(&self, index: usize) -> &T {
                self.get(index).expect("index out of bounds")
            }
        }
        impl<T> crate::ops::IndexMut<usize> for VecDeque<T> {
            fn index_mut(&mut self, index: usize) -> &mut T {
                self.get_mut(index).expect("index out of bounds")
            }
        }
        impl<T> crate::default::Default for VecDeque<T> {
            fn default() -> VecDeque<T> { VecDeque::new() }
        }
        impl<T: crate::clone::Clone> crate::clone::Clone for VecDeque<T> {
            fn clone(&self) -> VecDeque<T> {
                let mut out = VecDeque::with_capacity(self.len);
                let mut i: usize = 0;
                while i < self.len {
                    out.push_back(self[i].clone());
                    i += 1;
                }
                out
            }
        }
        impl<T: crate::cmp::PartialEq> crate::cmp::PartialEq for VecDeque<T> {
            fn eq(&self, other: &VecDeque<T>) -> bool {
                if self.len != other.len { return false; }
                let mut i: usize = 0;
                while i < self.len {
                    if !crate::cmp::PartialEq::eq(&self[i], &other[i]) { return false; }
                    i += 1;
                }
                true
            }
        }
        impl<T: crate::cmp::Eq> crate::cmp::Eq for VecDeque<T> {}
        impl<T> crate::convert::From<Vec<T>> for VecDeque<T> {
            fn from(v: Vec<T>) -> VecDeque<T> {
                let mut d = VecDeque::with_capacity(v.len());
                let mut it = v.into_iter();
                while let Option::Some(x) = it.next() {
                    d.push_back(x);
                }
                d
            }
        }
        impl<T> crate::convert::From<VecDeque<T>> for Vec<T> {
            fn from(mut d: VecDeque<T>) -> Vec<T> {
                let mut v = Vec::with_capacity(d.len());
                while let Option::Some(x) = d.pop_front() {
                    v.push(x);
                }
                v
            }
        }
        impl<T, const N: usize> crate::convert::From<[T; N]> for VecDeque<T> {
            fn from(arr: [T; N]) -> VecDeque<T> {
                let mut d = VecDeque::with_capacity(N);
                for x in arr {
                    d.push_back(x);
                }
                d
            }
        }
        impl<T> crate::iter::FromIterator<T> for VecDeque<T> {
            fn from_iter<I: crate::iter::IntoIterator<Item = T>>(iter: I) -> VecDeque<T> {
                let mut d = VecDeque::new();
                let mut it = iter.into_iter();
                while let Option::Some(x) = it.next() {
                    d.push_back(x);
                }
                d
            }
        }
        impl<T> crate::iter::Extend<T> for VecDeque<T> {
            fn extend<I: crate::iter::IntoIterator<Item = T>>(&mut self, iter: I) {
                let mut it = iter.into_iter();
                while let Option::Some(x) = it.next() {
                    self.push_back(x);
                }
            }
        }
        impl<'a, T: crate::marker::Copy> crate::iter::Extend<&'a T> for VecDeque<T> {
            fn extend<I: crate::iter::IntoIterator<Item = &'a T>>(&mut self, iter: I) {
                let mut it = iter.into_iter();
                while let Option::Some(x) = it.next() {
                    self.push_back(*x);
                }
            }
        }
        impl<T: crate::fmt::Debug> crate::fmt::Debug for VecDeque<T> {
            fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
                let mut l = f.debug_list();
                let mut i: usize = 0;
                while i < self.len {
                    l.entry(&self[i]);
                    i += 1;
                }
                l.finish()
            }
        }
    }

    pub mod binary_heap {
        use crate::cmp::Ord;
        use crate::option::Option;
        use crate::vec::Vec;

        pub struct BinaryHeap<T> {
            data: Vec<T>,
        }

        impl<T> BinaryHeap<T> {
            pub const fn new() -> BinaryHeap<T> { BinaryHeap { data: Vec::new() } }
            pub fn with_capacity(capacity: usize) -> BinaryHeap<T> {
                BinaryHeap { data: Vec::with_capacity(capacity) }
            }
            pub fn len(&self) -> usize { self.data.len() }
            pub fn is_empty(&self) -> bool { self.data.is_empty() }
            pub fn clear(&mut self) { self.data.clear(); }
            pub fn drain(&mut self) -> crate::vec::IntoIter<T> {
                let v = crate::mem::replace(&mut self.data, Vec::new());
                v.into_iter()
            }
            pub fn peek(&self) -> Option<&T> { self.data.get(0) }
            pub fn into_vec(self) -> Vec<T> { self.data }
            pub fn iter(&self) -> crate::slice::SliceIter<T> { self.data.iter() }
        }

        impl<T: Ord> BinaryHeap<T> {
            fn sift_up(&mut self, mut pos: usize) {
                while pos > 0 {
                    let parent = (pos - 1) / 2;
                    if Ord::cmp(&self.data[pos], &self.data[parent]).is_gt() {
                        self.data.as_mut_slice().swap(pos, parent);
                        pos = parent;
                    } else {
                        break;
                    }
                }
            }

            fn sift_down(&mut self, mut pos: usize) {
                let n = self.data.len();
                loop {
                    let left = 2 * pos + 1;
                    let right = left + 1;
                    let mut largest = pos;
                    if left < n && Ord::cmp(&self.data[left], &self.data[largest]).is_gt() {
                        largest = left;
                    }
                    if right < n && Ord::cmp(&self.data[right], &self.data[largest]).is_gt() {
                        largest = right;
                    }
                    if largest != pos {
                        self.data.as_mut_slice().swap(pos, largest);
                        pos = largest;
                    } else {
                        break;
                    }
                }
            }

            pub fn push(&mut self, item: T) {
                let idx = self.data.len();
                self.data.push(item);
                self.sift_up(idx);
            }

            pub fn pop(&mut self) -> Option<T> {
                if self.data.is_empty() {
                    return Option::None;
                }
                let item = self.data.swap_remove(0);
                if !self.data.is_empty() {
                    self.sift_down(0);
                }
                Option::Some(item)
            }

            pub fn into_sorted_vec(mut self) -> Vec<T> {
                let mut out = Vec::with_capacity(self.data.len());
                while let Option::Some(v) = self.pop() {
                    out.push(v);
                }
                out.as_mut_slice().reverse();
                out
            }

            pub fn peek_mut(&mut self) -> Option<PeekMut<'_, T>> {
                if self.data.is_empty() {
                    Option::None
                } else {
                    Option::Some(PeekMut { heap: self, sift: true })
                }
            }
        }

        pub struct PeekMut<'a, T: Ord> {
            heap: &'a mut BinaryHeap<T>,
            sift: bool,
        }

        impl<'a, T: Ord> PeekMut<'a, T> {
            pub fn pop(mut this: PeekMut<'a, T>) -> T {
                this.sift = false;
                let item = this.heap.pop();
                match item {
                    Option::Some(v) => v,
                    Option::None => crate::panic!("empty BinaryHeap"),
                }
            }
        }

        impl<'a, T: Ord> crate::ops::Deref for PeekMut<'a, T> {
            type Target = T;
            fn deref(&self) -> &T {
                &self.heap.data[0]
            }
        }

        impl<'a, T: Ord> crate::ops::DerefMut for PeekMut<'a, T> {
            fn deref_mut(&mut self) -> &mut T {
                &mut self.heap.data[0]
            }
        }

        impl<'a, T: Ord> crate::ops::Drop for PeekMut<'a, T> {
            fn drop(&mut self) {
                if self.sift && !self.heap.data.is_empty() {
                    self.heap.sift_down(0);
                }
            }
        }

        impl<T> crate::default::Default for BinaryHeap<T> {
            fn default() -> BinaryHeap<T> { BinaryHeap::new() }
        }
        impl<T: crate::clone::Clone> crate::clone::Clone for BinaryHeap<T> {
            fn clone(&self) -> BinaryHeap<T> { BinaryHeap { data: self.data.clone() } }
        }
        impl<T: Ord> crate::convert::From<Vec<T>> for BinaryHeap<T> {
            fn from(vec: Vec<T>) -> BinaryHeap<T> {
                let mut h = BinaryHeap { data: vec };
                let mut i = h.data.len() / 2;
                while i > 0 {
                    i -= 1;
                    h.sift_down(i);
                }
                h
            }
        }
        impl<T: Ord> crate::iter::FromIterator<T> for BinaryHeap<T> {
            fn from_iter<I: crate::iter::IntoIterator<Item = T>>(iter: I) -> BinaryHeap<T> {
                let mut h = BinaryHeap::new();
                let mut it = iter.into_iter();
                while let Option::Some(v) = it.next() {
                    h.push(v);
                }
                h
            }
        }
        impl<T: crate::fmt::Debug> crate::fmt::Debug for BinaryHeap<T> {
            fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
                crate::fmt::Debug::fmt(&self.data, f)
            }
        }
    }

    pub mod linked_list {
        use crate::option::Option;

        pub struct LinkedList<T> {
            inner: super::vec_deque::VecDeque<T>,
        }
        impl<T> LinkedList<T> {
            pub const fn new() -> LinkedList<T> { LinkedList { inner: super::vec_deque::VecDeque::new() } }
            pub fn len(&self) -> usize { self.inner.len() }
            pub fn is_empty(&self) -> bool { self.inner.is_empty() }
            pub fn clear(&mut self) { self.inner.clear(); }
            pub fn push_back(&mut self, elt: T) { self.inner.push_back(elt); }
            pub fn push_front(&mut self, elt: T) { self.inner.push_front(elt); }
            pub fn pop_back(&mut self) -> Option<T> { self.inner.pop_back() }
            pub fn pop_front(&mut self) -> Option<T> { self.inner.pop_front() }
            pub fn front(&self) -> Option<&T> { self.inner.front() }
            pub fn back(&self) -> Option<&T> { self.inner.back() }
            pub fn front_mut(&mut self) -> Option<&mut T> { self.inner.front_mut() }
            pub fn back_mut(&mut self) -> Option<&mut T> { self.inner.back_mut() }
            pub fn append(&mut self, other: &mut LinkedList<T>) {
                while let Option::Some(elt) = other.pop_front() {
                    self.push_back(elt);
                }
            }
            pub fn iter(&self) -> super::vec_deque::Iter<T> { self.inner.iter() }
        }
        impl<T> crate::default::Default for LinkedList<T> {
            fn default() -> LinkedList<T> { LinkedList::new() }
        }
        impl<T: crate::clone::Clone> crate::clone::Clone for LinkedList<T> {
            fn clone(&self) -> LinkedList<T> { LinkedList { inner: self.inner.clone() } }
        }
        impl<T: crate::cmp::PartialEq> crate::cmp::PartialEq for LinkedList<T> {
            fn eq(&self, other: &LinkedList<T>) -> bool { self.inner == other.inner }
        }
        impl<T: crate::cmp::Eq> crate::cmp::Eq for LinkedList<T> {}
        impl<T> crate::iter::IntoIterator for LinkedList<T> {
            type Item = T;
            type IntoIter = super::vec_deque::IntoIter<T>;
            fn into_iter(self) -> super::vec_deque::IntoIter<T> { self.inner.into_iter() }
        }
        impl<T> crate::iter::FromIterator<T> for LinkedList<T> {
            fn from_iter<I: crate::iter::IntoIterator<Item = T>>(iter: I) -> LinkedList<T> {
                LinkedList { inner: super::vec_deque::VecDeque::from_iter(iter) }
            }
        }
        impl<T: crate::fmt::Debug> crate::fmt::Debug for LinkedList<T> {
            fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
                crate::fmt::Debug::fmt(&self.inner, f)
            }
        }
    }

    pub use self::binary_heap::BinaryHeap;
    pub use self::btree_map::BTreeMap;
    pub use self::btree_set::BTreeSet;
    pub use self::hash_map::HashMap;
    pub use self::hash_set::HashSet;
    pub use self::linked_list::LinkedList;
    pub use self::vec_deque::VecDeque;
}

