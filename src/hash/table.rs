//! The map and set behind `badc::hash`. The entries sit in a vector with the
//! low 32 bits of their hash, in insertion order until a removal moves the last
//! entry into the freed place. An open-addressing index over the vector holds
//! per slot an entry's position plus one in the bits below the slot count and
//! the entry's hash bits above them, zero marking a free slot. A lookup probes
//! the slots linearly from the one the hash selects and compares keys only
//! where those hash bits match. A removal moves the later slots of its run
//! back, so a free slot ends every probe. The index is at most half full and is
//! rebuilt from the entries' hash bits: a stored key is not hashed again.

use alloc::vec::{self, Vec};
use core::borrow::Borrow;
use core::fmt;
use core::hash::{BuildHasher, Hash};
use core::mem;
use core::ops::Index;
use core::slice;

#[derive(Clone)]
struct Bucket<K, V> {
    key: K,
    value: V,
    hash: u32,
}

#[derive(Clone)]
pub struct HashMap<K, V, S> {
    entries: Vec<Bucket<K, V>>,
    /// Per slot, `position + 1` in the bits of `mask` and the hash bits above
    /// them, 0 when free; 0 or a power of two slots, at most 2^32.
    slots: Vec<u32>,
    hasher: S,
}

/// The slot count that keeps `n` entries at most half full.
fn slots_for(n: usize) -> usize {
    assert!(n <= 1 << 31, "hash table capacity overflow");
    (2 * n).next_power_of_two().max(8)
}

fn slot(mask: usize, hash: u32, pos: usize) -> u32 {
    hash & !(mask as u32) | (pos as u32 + 1)
}

impl<K, V, S> HashMap<K, V, S> {
    pub fn with_capacity_and_hasher(capacity: usize, hasher: S) -> Self {
        let slots = match capacity {
            0 => Vec::new(),
            n => alloc::vec![0; slots_for(n)],
        };
        HashMap {
            entries: Vec::with_capacity(capacity),
            slots,
            hasher,
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.slots.fill(0);
    }

    pub fn iter(&self) -> Iter<'_, K, V> {
        Iter(self.entries.iter())
    }

    pub fn iter_mut(&mut self) -> IterMut<'_, K, V> {
        IterMut(self.entries.iter_mut())
    }

    pub fn keys(&self) -> Keys<'_, K, V> {
        Keys(self.entries.iter())
    }

    pub fn values(&self) -> Values<'_, K, V> {
        Values(self.entries.iter())
    }

    pub fn values_mut(&mut self) -> ValuesMut<'_, K, V> {
        ValuesMut(self.entries.iter_mut())
    }

    pub fn into_values(self) -> IntoValues<K, V> {
        IntoValues(self.entries.into_iter())
    }

    pub fn retain<F: FnMut(&K, &mut V) -> bool>(&mut self, mut f: F) {
        let len = self.entries.len();
        self.entries.retain_mut(|b| f(&b.key, &mut b.value));
        if self.entries.len() != len {
            self.reindex(self.slots.len());
        }
    }

    /// Refills the index, `n` slots, from the entries' stored hash bits.
    fn reindex(&mut self, n: usize) {
        self.slots.clear();
        self.slots.resize(n, 0);
        for pos in 0..self.entries.len() {
            let hash = self.entries[pos].hash;
            let s = self.free_slot(hash);
            self.slots[s] = slot(n - 1, hash, pos);
        }
    }

    fn mask(&self) -> usize {
        self.slots.len().wrapping_sub(1)
    }

    fn free_slot(&self, hash: u32) -> usize {
        let mask = self.mask();
        let mut s = hash as usize & mask;
        while self.slots[s] != 0 {
            s = (s + 1) & mask;
        }
        s
    }

    /// Appends an entry for a key the map lacks; `s` is the free slot that
    /// ended the key's probe. Returns the entry's position.
    fn push(&mut self, hash: u32, mut s: usize, key: K, value: V) -> usize {
        let pos = self.entries.len();
        if 2 * (pos + 1) > self.slots.len() {
            self.reindex(slots_for(pos + 1));
            s = self.free_slot(hash);
        }
        self.slots[s] = slot(self.mask(), hash, pos);
        self.entries.push(Bucket { key, value, hash });
        pos
    }

    /// Removes the entry at `pos`, which slot `s` indexes; the last entry
    /// takes its place.
    fn take(&mut self, s: usize, pos: usize) -> (K, V) {
        self.unlink(s);
        let last = self.entries.len() - 1;
        if pos != last {
            let (mask, hash) = (self.mask(), self.entries[last].hash);
            let mut t = hash as usize & mask;
            while self.slots[t] & mask as u32 != last as u32 + 1 {
                t = (t + 1) & mask;
            }
            self.slots[t] = slot(mask, hash, pos);
        }
        let b = self.entries.swap_remove(pos);
        (b.key, b.value)
    }

    /// Frees slot `hole`, moving into it each later slot of the run whose probe
    /// passes the hole.
    fn unlink(&mut self, mut hole: usize) {
        let mask = self.mask();
        let mut s = hole;
        loop {
            s = (s + 1) & mask;
            let at = self.slots[s];
            if at == 0 {
                break;
            }
            let home = self.entries[(at & mask as u32) as usize - 1].hash as usize & mask;
            if s.wrapping_sub(home) & mask >= s.wrapping_sub(hole) & mask {
                self.slots[hole] = at;
                hole = s;
            }
        }
        self.slots[hole] = 0;
    }
}

impl<K: Eq + Hash, V, S: BuildHasher> HashMap<K, V, S> {
    fn hash<Q: Hash + ?Sized>(&self, q: &Q) -> u32 {
        self.hasher.hash_one(q) as u32
    }

    /// `Ok((slot, position))` of `key`, or `Err` of the free slot ending its
    /// probe.
    fn find<Q>(&self, hash: u32, key: &Q) -> Result<(usize, usize), usize>
    where
        K: Borrow<Q>,
        Q: Eq + ?Sized,
    {
        if self.slots.is_empty() {
            return Err(0);
        }
        let mask = self.mask();
        let mut s = hash as usize & mask;
        loop {
            let at = self.slots[s];
            if at == 0 {
                return Err(s);
            }
            if (at ^ hash) & !(mask as u32) == 0 {
                let pos = (at & mask as u32) as usize - 1;
                if self.entries[pos].key.borrow() == key {
                    return Ok((s, pos));
                }
            }
            s = (s + 1) & mask;
        }
    }

    pub fn reserve(&mut self, additional: usize) {
        let n = self.entries.len() + additional;
        self.entries.reserve(additional);
        if 2 * n > self.slots.len() {
            self.reindex(slots_for(n));
        }
    }

    pub fn entry(&mut self, key: K) -> Entry<'_, K, V, S> {
        let hash = self.hash(&key);
        match self.find(hash, &key) {
            Ok((slot, pos)) => Entry::Occupied(OccupiedEntry {
                map: self,
                slot,
                pos,
            }),
            Err(slot) => Entry::Vacant(VacantEntry {
                map: self,
                hash,
                slot,
                key,
            }),
        }
    }

    pub fn entry_ref<'a, 'b, Q>(&'a mut self, key: &'b Q) -> EntryRef<'a, 'b, K, Q, V, S>
    where
        K: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        let hash = self.hash(key);
        match self.find(hash, key) {
            Ok((slot, pos)) => EntryRef::Occupied(OccupiedEntry {
                map: self,
                slot,
                pos,
            }),
            Err(slot) => EntryRef::Vacant(VacantEntryRef {
                map: self,
                hash,
                slot,
                key,
            }),
        }
    }

    pub fn get<Q>(&self, k: &Q) -> Option<&V>
    where
        K: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        let (_, pos) = self.find(self.hash(k), k).ok()?;
        Some(&self.entries[pos].value)
    }

    pub fn contains_key<Q>(&self, k: &Q) -> bool
    where
        K: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        self.find(self.hash(k), k).is_ok()
    }

    pub fn get_mut<Q>(&mut self, k: &Q) -> Option<&mut V>
    where
        K: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        let (_, pos) = self.find(self.hash(k), k).ok()?;
        Some(&mut self.entries[pos].value)
    }

    pub fn insert(&mut self, k: K, v: V) -> Option<V> {
        let hash = self.hash(&k);
        match self.find(hash, &k) {
            Ok((_, pos)) => Some(mem::replace(&mut self.entries[pos].value, v)),
            Err(s) => {
                self.push(hash, s, k, v);
                None
            }
        }
    }

    pub fn remove<Q>(&mut self, k: &Q) -> Option<V>
    where
        K: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        self.remove_entry(k).map(|(_, v)| v)
    }

    pub fn remove_entry<Q>(&mut self, k: &Q) -> Option<(K, V)>
    where
        K: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        let (s, pos) = self.find(self.hash(k), k).ok()?;
        Some(self.take(s, pos))
    }
}

pub enum Entry<'a, K, V, S> {
    Occupied(OccupiedEntry<'a, K, V, S>),
    Vacant(VacantEntry<'a, K, V, S>),
}

pub struct OccupiedEntry<'a, K, V, S> {
    map: &'a mut HashMap<K, V, S>,
    slot: usize,
    pos: usize,
}

pub struct VacantEntry<'a, K, V, S> {
    map: &'a mut HashMap<K, V, S>,
    hash: u32,
    slot: usize,
    key: K,
}

pub enum EntryRef<'a, 'b, K, Q: ?Sized, V, S> {
    Occupied(OccupiedEntry<'a, K, V, S>),
    Vacant(VacantEntryRef<'a, 'b, K, Q, V, S>),
}

pub struct VacantEntryRef<'a, 'b, K, Q: ?Sized, V, S> {
    map: &'a mut HashMap<K, V, S>,
    hash: u32,
    slot: usize,
    key: &'b Q,
}

impl<'a, K, V, S> Entry<'a, K, V, S> {
    pub fn or_insert(self, default: V) -> &'a mut V {
        self.or_insert_with(|| default)
    }

    pub fn or_insert_with<F: FnOnce() -> V>(self, default: F) -> &'a mut V {
        match self {
            Entry::Occupied(e) => e.into_mut(),
            Entry::Vacant(e) => e.insert(default()),
        }
    }

    pub fn or_default(self) -> &'a mut V
    where
        V: Default,
    {
        self.or_insert_with(V::default)
    }
}

impl<'a, K, V, S> OccupiedEntry<'a, K, V, S> {
    pub fn get(&self) -> &V {
        &self.map.entries[self.pos].value
    }

    pub fn get_mut(&mut self) -> &mut V {
        &mut self.map.entries[self.pos].value
    }

    pub fn into_mut(self) -> &'a mut V {
        &mut self.map.entries[self.pos].value
    }

    pub fn remove(self) -> V {
        self.remove_entry().1
    }

    pub fn remove_entry(self) -> (K, V) {
        self.map.take(self.slot, self.pos)
    }
}

impl<'a, K, V, S> VacantEntry<'a, K, V, S> {
    pub fn insert(self, value: V) -> &'a mut V {
        let pos = self.map.push(self.hash, self.slot, self.key, value);
        &mut self.map.entries[pos].value
    }
}

impl<'a, 'b, K: From<&'b Q>, Q: ?Sized, V, S> EntryRef<'a, 'b, K, Q, V, S> {
    pub fn or_insert(self, default: V) -> &'a mut V {
        match self {
            EntryRef::Occupied(e) => e.into_mut(),
            EntryRef::Vacant(e) => e.insert(default),
        }
    }

    pub fn or_default(self) -> &'a mut V
    where
        V: Default,
    {
        match self {
            EntryRef::Occupied(e) => e.into_mut(),
            EntryRef::Vacant(e) => e.insert(V::default()),
        }
    }
}

impl<'a, 'b, K: From<&'b Q>, Q: ?Sized, V, S> VacantEntryRef<'a, 'b, K, Q, V, S> {
    pub fn insert(self, value: V) -> &'a mut V {
        let key = K::from(self.key);
        let pos = self.map.push(self.hash, self.slot, key, value);
        &mut self.map.entries[pos].value
    }
}

macro_rules! adapter {
    ($name:ident<$($lt:lifetime,)? $($t:ident),*>, $inner:ty, $item:ty, |$b:ident| $f:expr) => {
        pub struct $name<$($lt,)? $($t),*>($inner);

        impl<$($lt,)? $($t),*> Iterator for $name<$($lt,)? $($t),*> {
            type Item = $item;

            fn next(&mut self) -> Option<$item> {
                self.0.next().map(|$b| $f)
            }

            fn size_hint(&self) -> (usize, Option<usize>) {
                self.0.size_hint()
            }
        }
    };
}

adapter!(
    Iter<'a, K, V>,
    slice::Iter<'a, Bucket<K, V>>,
    (&'a K, &'a V),
    |b| (&b.key, &b.value)
);
adapter!(
    IterMut<'a, K, V>,
    slice::IterMut<'a, Bucket<K, V>>,
    (&'a K, &'a mut V),
    |b| (&b.key, &mut b.value)
);
adapter!(Keys<'a, K, V>, slice::Iter<'a, Bucket<K, V>>, &'a K, |b| &b
    .key);
adapter!(
    Values<'a, K, V>,
    slice::Iter<'a, Bucket<K, V>>,
    &'a V,
    |b| &b.value
);
adapter!(
    ValuesMut<'a, K, V>,
    slice::IterMut<'a, Bucket<K, V>>,
    &'a mut V,
    |b| &mut b.value
);
adapter!(IntoIter<K, V>, vec::IntoIter<Bucket<K, V>>, (K, V), |b| (b.key, b.value));
adapter!(IntoValues<K, V>, vec::IntoIter<Bucket<K, V>>, V, |b| b.value);
adapter!(IntoKeys<K, V>, vec::IntoIter<Bucket<K, V>>, K, |b| b.key);

impl<'a, K, V, S> IntoIterator for &'a HashMap<K, V, S> {
    type Item = (&'a K, &'a V);
    type IntoIter = Iter<'a, K, V>;

    fn into_iter(self) -> Iter<'a, K, V> {
        self.iter()
    }
}

impl<K, V, S> IntoIterator for HashMap<K, V, S> {
    type Item = (K, V);
    type IntoIter = IntoIter<K, V>;

    fn into_iter(self) -> IntoIter<K, V> {
        IntoIter(self.entries.into_iter())
    }
}

impl<K, V, S: Default> Default for HashMap<K, V, S> {
    fn default() -> Self {
        Self::with_capacity_and_hasher(0, S::default())
    }
}

impl<K: fmt::Debug, V: fmt::Debug, S> fmt::Debug for HashMap<K, V, S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_map().entries(self.iter()).finish()
    }
}

impl<K, Q, V, S> Index<&Q> for HashMap<K, V, S>
where
    K: Eq + Hash + Borrow<Q>,
    Q: Eq + Hash + ?Sized,
    S: BuildHasher,
{
    type Output = V;

    fn index(&self, key: &Q) -> &V {
        self.get(key).expect("no entry found for key")
    }
}

impl<K: Eq + Hash, V, S: BuildHasher> Extend<(K, V)> for HashMap<K, V, S> {
    fn extend<I: IntoIterator<Item = (K, V)>>(&mut self, iter: I) {
        let iter = iter.into_iter();
        let hint = iter.size_hint().0;
        self.reserve(if self.is_empty() {
            hint
        } else {
            hint.div_ceil(2)
        });
        for (k, v) in iter {
            self.insert(k, v);
        }
    }
}

impl<K: Eq + Hash, V, S: BuildHasher + Default> FromIterator<(K, V)> for HashMap<K, V, S> {
    fn from_iter<I: IntoIterator<Item = (K, V)>>(iter: I) -> Self {
        let mut map = Self::default();
        map.extend(iter);
        map
    }
}

#[derive(Clone)]
pub struct HashSet<T, S> {
    map: HashMap<T, (), S>,
}

impl<T, S> HashSet<T, S> {
    pub fn iter(&self) -> Keys<'_, T, ()> {
        self.map.keys()
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    pub fn clear(&mut self) {
        self.map.clear();
    }
}

impl<T: Eq + Hash, S: BuildHasher> HashSet<T, S> {
    pub fn contains<Q>(&self, value: &Q) -> bool
    where
        T: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        self.map.contains_key(value)
    }

    pub fn insert(&mut self, value: T) -> bool {
        let hash = self.map.hash(&value);
        match self.map.find(hash, &value) {
            Ok(_) => false,
            Err(s) => {
                self.map.push(hash, s, value, ());
                true
            }
        }
    }

    pub fn remove<Q>(&mut self, value: &Q) -> bool
    where
        T: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        self.map.remove_entry(value).is_some()
    }
}

impl<'a, T, S> IntoIterator for &'a HashSet<T, S> {
    type Item = &'a T;
    type IntoIter = Keys<'a, T, ()>;

    fn into_iter(self) -> Keys<'a, T, ()> {
        self.iter()
    }
}

impl<T, S> IntoIterator for HashSet<T, S> {
    type Item = T;
    type IntoIter = IntoKeys<T, ()>;

    fn into_iter(self) -> IntoKeys<T, ()> {
        IntoKeys(self.map.entries.into_iter())
    }
}

impl<T, S: Default> Default for HashSet<T, S> {
    fn default() -> Self {
        HashSet {
            map: HashMap::default(),
        }
    }
}

impl<T: fmt::Debug, S> fmt::Debug for HashSet<T, S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_set().entries(self.iter()).finish()
    }
}

impl<T: Eq + Hash, S: BuildHasher> Extend<T> for HashSet<T, S> {
    fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) {
        self.map.extend(iter.into_iter().map(|t| (t, ())));
    }
}

impl<T: Eq + Hash, S: BuildHasher + Default> FromIterator<T> for HashSet<T, S> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        let mut set = Self::default();
        set.extend(iter);
        set
    }
}
