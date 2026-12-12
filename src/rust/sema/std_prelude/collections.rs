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

            pub fn len(&self) -> usize {
                self.entries.len()
            }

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

            pub fn get_mut<Q: Hash + Eq>(&mut self, k: &Q) -> Option<&mut V>
            where
                K: Borrow<Q>,
            {
                match self.find_entry(k) {
                    Option::Some((idx, _)) => Option::Some(&mut self.entries[idx].1),
                    Option::None => Option::None,
                }
            }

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

            pub fn entry(&mut self, key: K) -> Entry<K, V, S> {
                match self.find_entry(&key) {
                    Option::Some((idx, slot)) => Entry::Occupied(OccupiedEntry {
                        map: self as *mut HashMap<K, V, S>,
                        idx,
                        slot,
                    }),
                    Option::None => Entry::Vacant(VacantEntry {
                        map: self as *mut HashMap<K, V, S>,
                        key,
                    }),
                }
            }
        }

        pub struct OccupiedEntry<K, V, S = RandomState> {
            map: *mut HashMap<K, V, S>,
            idx: usize,
            slot: usize,
        }

        impl<K, V, S> OccupiedEntry<K, V, S> {
            pub fn key(&self) -> &K {
                unsafe { &(*self.map).entries[self.idx].0 }
            }
            pub fn get(&self) -> &V {
                unsafe { &(*self.map).entries[self.idx].1 }
            }
            pub fn get_mut(&mut self) -> &mut V {
                unsafe { &mut (*self.map).entries[self.idx].1 }
            }
            pub fn into_mut(self) -> &mut V {
                unsafe { &mut (*self.map).entries[self.idx].1 }
            }
            pub fn insert(&mut self, value: V) -> V {
                unsafe { crate::mem::replace(&mut (*self.map).entries[self.idx].1, value) }
            }
        }

        pub struct VacantEntry<K, V, S = RandomState> {
            map: *mut HashMap<K, V, S>,
            key: K,
        }

        impl<K: Eq + Hash, V, S: BuildHasher> VacantEntry<K, V, S> {
            pub fn key(&self) -> &K {
                &self.key
            }
            pub fn into_key(self) -> K {
                self.key
            }
            pub fn insert(self, value: V) -> &mut V {
                unsafe {
                    let m = &mut *self.map;
                    let _ = m.insert(self.key, value);
                    let idx = m.entries.len() - 1;
                    &mut m.entries[idx].1
                }
            }
        }

        pub enum Entry<K, V, S = RandomState> {
            Occupied(OccupiedEntry<K, V, S>),
            Vacant(VacantEntry<K, V, S>),
        }

        impl<K: Eq + Hash, V, S: BuildHasher> Entry<K, V, S> {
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
            pub fn and_modify<F: FnOnce(&mut V)>(mut self, f: F) -> Entry<K, V, S> {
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
        }

        pub struct Keys<K, V> {
            entries: &[(K, V)],
            idx: usize,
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
        }

        pub struct Values<K, V> {
            entries: &[(K, V)],
            idx: usize,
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

        impl<K: Eq + Hash, V, S: BuildHasher, Q: Hash + Eq> crate::ops::Index<&Q> for HashMap<K, V, S>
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
            pub fn len(&self) -> usize { self.map.len() }
            pub fn is_empty(&self) -> bool { self.map.is_empty() }
            pub fn clear(&mut self) { self.map.clear(); }
            pub fn iter(&self) -> super::hash_map::Keys<T, ()> { self.map.keys() }
        }

        impl<T: Eq + Hash, S: BuildHasher> HashSet<T, S> {
            pub fn insert(&mut self, value: T) -> bool {
                self.map.insert(value, ()).is_none()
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
        pub use super::hash_map::{IntoKeys, IntoValues, Iter, IterMut, Keys, Values, ValuesMut};

        pub type IntoIter<K, V> = crate::vec::VecIntoIter<(K, V)>;
        use crate::vec::Vec;

        pub struct BTreeMap<K, V> {
            pub entries: Vec<(K, V)>,
        }

        impl<K, V> BTreeMap<K, V> {
            pub const fn new() -> BTreeMap<K, V> {
                BTreeMap { entries: Vec::new() }
            }
            pub fn len(&self) -> usize { self.entries.len() }
            pub fn is_empty(&self) -> bool { self.entries.is_empty() }
            pub fn clear(&mut self) { self.entries.clear(); }
            pub fn first_key_value(&self) -> Option<(&K, &V)> {
                if self.entries.is_empty() { Option::None } else { Option::Some((&self.entries[0].0, &self.entries[0].1)) }
            }
            pub fn last_key_value(&self) -> Option<(&K, &V)> {
                if self.entries.is_empty() {
                    Option::None
                } else {
                    let last = self.entries.len() - 1;
                    Option::Some((&self.entries[last].0, &self.entries[last].1))
                }
            }
            pub fn pop_first(&mut self) -> Option<(K, V)> {
                if self.entries.is_empty() { Option::None } else { Option::Some(self.entries.remove(0)) }
            }
            pub fn pop_last(&mut self) -> Option<(K, V)> {
                self.entries.pop()
            }
            pub fn iter(&self) -> super::hash_map::Iter<K, V> {
                super::hash_map::Iter { entries: self.entries.as_slice(), idx: 0 }
            }
            pub fn iter_mut(&mut self) -> super::hash_map::IterMut<K, V> {
                super::hash_map::IterMut { ptr: self.entries.as_mut_ptr(), idx: 0, len: self.entries.len() }
            }
            pub fn keys(&self) -> super::hash_map::Keys<K, V> {
                super::hash_map::Keys { entries: self.entries.as_slice(), idx: 0 }
            }
            pub fn values(&self) -> super::hash_map::Values<K, V> {
                super::hash_map::Values { entries: self.entries.as_slice(), idx: 0 }
            }
            pub fn values_mut(&mut self) -> super::hash_map::ValuesMut<K, V> {
                super::hash_map::ValuesMut { ptr: self.entries.as_mut_ptr(), idx: 0, len: self.entries.len() }
            }
            pub fn into_keys(self) -> super::hash_map::IntoKeys<K, V> {
                super::hash_map::IntoKeys { inner: self.entries.into_iter() }
            }
            pub fn into_values(self) -> super::hash_map::IntoValues<K, V> {
                super::hash_map::IntoValues { inner: self.entries.into_iter() }
            }
        }

        pub struct Range<K, V> {
            entries: &[(K, V)],
            front: usize,
            back: usize,
        }
        impl<K, V> crate::clone::Clone for Range<K, V> {
            fn clone(&self) -> Range<K, V> {
                Range { entries: self.entries, front: self.front, back: self.back }
            }
        }
        impl<K, V> crate::iter::Iterator for Range<K, V> {
            type Item = (&K, &V);
            fn next(&mut self) -> Option<(&K, &V)> {
                if self.front < self.back {
                    let i = self.front;
                    self.front += 1;
                    Option::Some((&self.entries[i].0, &self.entries[i].1))
                } else {
                    Option::None
                }
            }
        }
        impl<K, V> crate::iter::DoubleEndedIterator for Range<K, V> {
            fn next_back(&mut self) -> Option<(&K, &V)> {
                if self.front < self.back {
                    self.back -= 1;
                    let i = self.back;
                    Option::Some((&self.entries[i].0, &self.entries[i].1))
                } else {
                    Option::None
                }
            }
        }

        impl<K: Ord, V> BTreeMap<K, V> {
            pub fn split_off<Q: Ord>(&mut self, key: &Q) -> BTreeMap<K, V>
            where
                K: Borrow<Q>,
            {
                let at = match self.search(key) {
                    Result::Ok(i) => i,
                    Result::Err(i) => i,
                };
                BTreeMap { entries: self.entries.split_off(at) }
            }
            pub fn range<T: Ord, R: crate::ops::RangeBounds<T>>(&self, range: R) -> Range<K, V>
            where
                K: Borrow<T>,
            {
                let start = match range.start_bound() {
                    crate::ops::Bound::Unbounded => 0,
                    crate::ops::Bound::Included(k) => match self.search(k) {
                        Result::Ok(i) => i,
                        Result::Err(i) => i,
                    },
                    crate::ops::Bound::Excluded(k) => match self.search(k) {
                        Result::Ok(i) => i + 1,
                        Result::Err(i) => i,
                    },
                };
                let end = match range.end_bound() {
                    crate::ops::Bound::Unbounded => self.entries.len(),
                    crate::ops::Bound::Included(k) => match self.search(k) {
                        Result::Ok(i) => i + 1,
                        Result::Err(i) => i,
                    },
                    crate::ops::Bound::Excluded(k) => match self.search(k) {
                        Result::Ok(i) => i,
                        Result::Err(i) => i,
                    },
                };
                let b = if end < start { start } else { end };
                Range {
                    entries: self.entries.as_slice(),
                    front: start,
                    back: b,
                }
            }
        }

        impl<K: Ord, V> BTreeMap<K, V> {
            fn search<Q: Ord>(&self, key: &Q) -> Result<usize, usize>
            where
                K: Borrow<Q>,
            {
                let mut lo: usize = 0;
                let mut hi: usize = self.entries.len();
                while lo < hi {
                    let mid = lo + (hi - lo) / 2;
                    match <Q as crate::cmp::Ord>::cmp(<K as Borrow<Q>>::borrow(&self.entries[mid].0), key) {
                        Ordering::Less => lo = mid + 1,
                        Ordering::Greater => hi = mid,
                        Ordering::Equal => return Result::Ok(mid),
                    }
                }
                Result::Err(lo)
            }

            pub fn get<Q: Ord>(&self, key: &Q) -> Option<&V>
            where
                K: Borrow<Q>,
            {
                match self.search(key) {
                    Result::Ok(i) => Option::Some(&self.entries[i].1),
                    Result::Err(_) => Option::None,
                }
            }

            pub fn get_key_value<Q: Ord>(&self, key: &Q) -> Option<(&K, &V)>
            where
                K: Borrow<Q>,
            {
                match self.search(key) {
                    Result::Ok(i) => Option::Some((&self.entries[i].0, &self.entries[i].1)),
                    Result::Err(_) => Option::None,
                }
            }

            pub fn get_mut<Q: Ord>(&mut self, key: &Q) -> Option<&mut V>
            where
                K: Borrow<Q>,
            {
                match self.search(key) {
                    Result::Ok(i) => Option::Some(&mut self.entries[i].1),
                    Result::Err(_) => Option::None,
                }
            }

            pub fn contains_key<Q: Ord>(&self, key: &Q) -> bool
            where
                K: Borrow<Q>,
            {
                self.search(key).is_ok()
            }

            pub fn insert(&mut self, key: K, value: V) -> Option<V> {
                match self.search(&key) {
                    Result::Ok(i) => Option::Some(crate::mem::replace(&mut self.entries[i].1, value)),
                    Result::Err(pos) => {
                        self.entries.insert(pos, (key, value));
                        Option::None
                    }
                }
            }

            pub fn remove_entry<Q: Ord>(&mut self, key: &Q) -> Option<(K, V)>
            where
                K: Borrow<Q>,
            {
                match self.search(key) {
                    Result::Ok(i) => Option::Some(self.entries.remove(i)),
                    Result::Err(_) => Option::None,
                }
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
                match self.search(&key) {
                    Result::Ok(idx) => Entry::Occupied(OccupiedEntry {
                        map: self as *mut BTreeMap<K, V>,
                        idx,
                    }),
                    Result::Err(pos) => Entry::Vacant(VacantEntry {
                        map: self as *mut BTreeMap<K, V>,
                        pos,
                        key,
                    }),
                }
            }

            pub fn append(&mut self, other: &mut BTreeMap<K, V>) {
                let mut taken: Vec<(K, V)> = Vec::new();
                crate::mem::swap(&mut other.entries, &mut taken);
                let mut it = taken.into_iter();
                while let Option::Some((k, v)) = it.next() {
                    let _ = self.insert(k, v);
                }
            }

            pub fn retain<F: FnMut(&K, &mut V) -> bool>(&mut self, mut f: F) {
                let mut i: usize = 0;
                while i < self.entries.len() {
                    let keep = f(&self.entries[i].0, &mut self.entries[i].1);
                    if keep {
                        i += 1;
                    } else {
                        let _ = self.entries.remove(i);
                    }
                }
            }
        }

        pub struct OccupiedEntry<K, V> {
            map: *mut BTreeMap<K, V>,
            idx: usize,
        }
        impl<K, V> OccupiedEntry<K, V> {
            pub fn key(&self) -> &K { unsafe { &(*self.map).entries[self.idx].0 } }
            pub fn get(&self) -> &V { unsafe { &(*self.map).entries[self.idx].1 } }
            pub fn get_mut(&mut self) -> &mut V { unsafe { &mut (*self.map).entries[self.idx].1 } }
            pub fn into_mut(self) -> &mut V { unsafe { &mut (*self.map).entries[self.idx].1 } }
            pub fn insert(&mut self, value: V) -> V {
                unsafe { crate::mem::replace(&mut (*self.map).entries[self.idx].1, value) }
            }
            pub fn remove(self) -> V {
                unsafe { (*self.map).entries.remove(self.idx).1 }
            }
            pub fn remove_entry(self) -> (K, V) {
                unsafe { (*self.map).entries.remove(self.idx) }
            }
        }

        pub struct VacantEntry<K, V> {
            map: *mut BTreeMap<K, V>,
            pos: usize,
            key: K,
        }
        impl<K, V> VacantEntry<K, V> {
            pub fn key(&self) -> &K { &self.key }
            pub fn into_key(self) -> K { self.key }
            pub fn insert(self, value: V) -> &mut V {
                unsafe {
                    let m = &mut *self.map;
                    m.entries.insert(self.pos, (self.key, value));
                    &mut m.entries[self.pos].1
                }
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
            fn into_iter(self) -> IntoIter<K, V> { self.entries.into_iter() }
        }
        impl<K, V> crate::iter::IntoIterator for &BTreeMap<K, V> {
            type Item = (&K, &V);
            type IntoIter = super::hash_map::Iter<K, V>;
            fn into_iter(self) -> super::hash_map::Iter<K, V> { self.iter() }
        }
        impl<K, V> crate::iter::IntoIterator for &mut BTreeMap<K, V> {
            type Item = (&K, &mut V);
            type IntoIter = super::hash_map::IterMut<K, V>;
            fn into_iter(self) -> super::hash_map::IterMut<K, V> { self.iter_mut() }
        }
        impl<K: crate::hash::Hash, V: crate::hash::Hash> crate::hash::Hash for BTreeMap<K, V> {
            fn hash<H: crate::hash::Hasher>(&self, state: &mut H) {
                crate::hash::Hash::hash(&self.entries.len(), state);
                let mut i: usize = 0;
                while i < self.entries.len() {
                    crate::hash::Hash::hash(&self.entries[i].0, state);
                    crate::hash::Hash::hash(&self.entries[i].1, state);
                    i += 1;
                }
            }
        }
        impl<K, V> crate::default::Default for BTreeMap<K, V> {
            fn default() -> BTreeMap<K, V> { BTreeMap::new() }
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
        impl<K: Ord, V> crate::iter::Extend<(K, V)> for BTreeMap<K, V> {
            fn extend<I: crate::iter::IntoIterator<Item = (K, V)>>(&mut self, iter: I) {
                let mut it = iter.into_iter();
                while let Option::Some((k, v)) = it.next() {
                    let _ = self.insert(k, v);
                }
            }
        }
        impl<K: crate::clone::Clone, V: crate::clone::Clone> crate::clone::Clone for BTreeMap<K, V> {
            fn clone(&self) -> BTreeMap<K, V> { BTreeMap { entries: self.entries.clone() } }
        }
        impl<K: PartialEq, V: PartialEq> PartialEq for BTreeMap<K, V> {
            fn eq(&self, other: &BTreeMap<K, V>) -> bool {
                if self.entries.len() != other.entries.len() { return false; }
                let mut i: usize = 0;
                while i < self.entries.len() {
                    if !PartialEq::eq(&self.entries[i].0, &other.entries[i].0)
                        || !PartialEq::eq(&self.entries[i].1, &other.entries[i].1)
                    {
                        return false;
                    }
                    i += 1;
                }
                true
            }
        }
        impl<K: Eq, V: Eq> Eq for BTreeMap<K, V> {}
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
        impl<K: Ord, V> crate::iter::Extend<(K, V)> for BTreeMap<K, V> {
            fn extend<I: crate::iter::IntoIterator<Item = (K, V)>>(&mut self, iter: I) {
                let mut it = iter.into_iter();
                while let Option::Some((k, v)) = it.next() {
                    let _ = self.insert(k, v);
                }
            }
        }
        impl<K: Ord, V, Q: Ord> crate::ops::Index<&Q> for BTreeMap<K, V>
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
                let mut i: usize = 0;
                while i < self.entries.len() {
                    m.entry(&self.entries[i].0, &self.entries[i].1);
                    i += 1;
                }
                m.finish()
            }
        }
    }

    pub mod btree_set {
        use crate::borrow::Borrow;
        use crate::cmp::{Eq, Ord, PartialEq};
        use crate::option::Option;

        pub type Iter<T> = super::hash_map::Keys<T, ()>;
        pub type IntoIter<T> = super::hash_set::IntoIter<T>;

        pub struct BTreeSet<T> {
            map: super::btree_map::BTreeMap<T, ()>,
        }
        impl<T> BTreeSet<T> {
            pub const fn new() -> BTreeSet<T> {
                BTreeSet { map: super::btree_map::BTreeMap::new() }
            }
            pub fn len(&self) -> usize { self.map.len() }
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
            pub fn iter(&self) -> super::hash_map::Keys<T, ()> { self.map.keys() }
            pub fn retain<F: FnMut(&T) -> bool>(&mut self, mut f: F) {
                let mut i: usize = 0;
                while i < self.map.entries.len() {
                    if !f(&self.map.entries[i].0) {
                        let _ = self.map.entries.remove(i);
                    } else {
                        i += 1;
                    }
                }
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
            a: &BTreeSet<T>,
            b: &BTreeSet<T>,
            idx: usize,
        }
        impl<T: Ord> crate::iter::Iterator for Difference<T> {
            type Item = &T;
            fn next(&mut self) -> Option<&T> {
                while self.idx < self.a.map.entries.len() {
                    let k = &self.a.map.entries[self.idx].0;
                    self.idx += 1;
                    if !self.b.contains(k) {
                        return Option::Some(k);
                    }
                }
                Option::None
            }
        }

        pub struct Intersection<T> {
            a: &BTreeSet<T>,
            b: &BTreeSet<T>,
            idx: usize,
        }
        impl<T: Ord> crate::iter::Iterator for Intersection<T> {
            type Item = &T;
            fn next(&mut self) -> Option<&T> {
                while self.idx < self.a.map.entries.len() {
                    let k = &self.a.map.entries[self.idx].0;
                    self.idx += 1;
                    if self.b.contains(k) {
                        return Option::Some(k);
                    }
                }
                Option::None
            }
        }

        pub struct SymmetricDifference<T> {
            a: &BTreeSet<T>,
            b: &BTreeSet<T>,
            ia: usize,
            ib: usize,
        }
        impl<T: Ord> crate::iter::Iterator for SymmetricDifference<T> {
            type Item = &T;
            fn next(&mut self) -> Option<&T> {
                while self.ia < self.a.map.entries.len() && self.ib < self.b.map.entries.len() {
                    let ka = &self.a.map.entries[self.ia].0;
                    let kb = &self.b.map.entries[self.ib].0;
                    match crate::cmp::Ord::cmp(ka, kb) {
                        crate::cmp::Ordering::Less => {
                            self.ia += 1;
                            return Option::Some(ka);
                        }
                        crate::cmp::Ordering::Greater => {
                            self.ib += 1;
                            return Option::Some(kb);
                        }
                        crate::cmp::Ordering::Equal => {
                            self.ia += 1;
                            self.ib += 1;
                        }
                    }
                }
                if self.ia < self.a.map.entries.len() {
                    let ka = &self.a.map.entries[self.ia].0;
                    self.ia += 1;
                    return Option::Some(ka);
                }
                if self.ib < self.b.map.entries.len() {
                    let kb = &self.b.map.entries[self.ib].0;
                    self.ib += 1;
                    return Option::Some(kb);
                }
                Option::None
            }
        }

        impl<T: Ord> BTreeSet<T> {
            pub fn insert(&mut self, value: T) -> bool { self.map.insert(value, ()).is_none() }
            pub fn contains<Q: Ord>(&self, value: &Q) -> bool where T: Borrow<Q> {
                self.map.contains_key(value)
            }
            pub fn remove<Q: Ord>(&mut self, value: &Q) -> bool where T: Borrow<Q> {
                self.map.remove(value).is_some()
            }
            pub fn take<Q: Ord>(&mut self, value: &Q) -> Option<T> where T: Borrow<Q> {
                match self.map.remove_entry(value) {
                    Option::Some((k, _)) => Option::Some(k),
                    Option::None => Option::None,
                }
            }
            pub fn split_off<Q: Ord>(&mut self, key: &Q) -> BTreeSet<T> where T: Borrow<Q> {
                BTreeSet { map: self.map.split_off(key) }
            }
            pub fn append(&mut self, other: &mut BTreeSet<T>) {
                while let Option::Some(v) = other.pop_first() {
                    let _ = self.insert(v);
                }
            }
            pub fn range<K: Ord, R: crate::ops::RangeBounds<K>>(&self, range: R) -> Range<T>
            where
                T: Borrow<K>,
            {
                Range { inner: self.map.range(range) }
            }
            pub fn difference(&self, other: &BTreeSet<T>) -> Difference<T> {
                Difference { a: self, b: other, idx: 0 }
            }
            pub fn intersection(&self, other: &BTreeSet<T>) -> Intersection<T> {
                Intersection { a: self, b: other, idx: 0 }
            }
            pub fn symmetric_difference(&self, other: &BTreeSet<T>) -> SymmetricDifference<T> {
                SymmetricDifference { a: self, b: other, ia: 0, ib: 0 }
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
                super::hash_set::IntoIter { inner: self.map.entries.into_iter() }
            }
        }
        impl<T> crate::iter::IntoIterator for &BTreeSet<T> {
            type Item = &T;
            type IntoIter = super::hash_map::Keys<T, ()>;
            fn into_iter(self) -> super::hash_map::Keys<T, ()> { self.iter() }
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
                let mut i: usize = 0;
                while i < self.map.entries.len() {
                    s.entry(&self.map.entries[i].0);
                    i += 1;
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
                let ptr = if elem_sz == 0 {
                    crate::mem::align_of::<T>() as *mut T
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
                let new_buf = unsafe { crate::alloc::malloc(new_cap * elem_sz) as *mut T };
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
                    unsafe { crate::alloc::free(self.buf as *mut u8); }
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

            pub fn clear(&mut self) {
                while let Option::Some(_) = self.pop_front() {}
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

            pub fn iter(&self) -> Iter<T> {
                Iter { deque: self as *const VecDeque<T>, idx: 0 }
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
                    unsafe { crate::alloc::free(self.buf as *mut u8); }
                }
            }
        }

        pub struct Iter<T> {
            deque: *const VecDeque<T>,
            idx: usize,
        }
        impl<T> crate::iter::Iterator for Iter<T> {
            type Item = &T;
            fn next(&mut self) -> Option<&T> {
                let d = unsafe { &*self.deque };
                if self.idx < d.len {
                    let i = self.idx;
                    self.idx += 1;
                    d.get(i)
                } else {
                    Option::None
                }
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

