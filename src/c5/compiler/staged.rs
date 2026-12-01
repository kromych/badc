//! Containers whose writes a rewound parse undoes from a mark.

use alloc::vec::Vec;
use core::hash::Hash;

/// A map that logs the value each write replaced, so that a rewind to a
/// mark restores it as it stood there.
pub(super) struct LoggedMap<K, V> {
    map: hashbrown::HashMap<K, V>,
    log: Vec<(K, Option<V>)>,
}

impl<K, V> Default for LoggedMap<K, V> {
    fn default() -> Self {
        Self {
            map: hashbrown::HashMap::new(),
            log: Vec::new(),
        }
    }
}

impl<K: Hash + Eq + Clone, V> LoggedMap<K, V> {
    pub(super) fn get<Q>(&self, k: &Q) -> Option<&V>
    where
        K: core::borrow::Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        self.map.get(k)
    }

    pub(super) fn insert(&mut self, k: K, v: V) {
        let old = self.map.insert(k.clone(), v);
        self.log.push((k, old));
    }

    /// Empty the map and its log, where no mark is outstanding.
    pub(super) fn clear(&mut self) {
        self.map.clear();
        self.log.clear();
    }

    pub(super) fn mark(&self) -> usize {
        self.log.len()
    }

    /// Undo the writes since `mark`, latest first.
    pub(super) fn rewind(&mut self, mark: usize) {
        for (k, old) in self.log.drain(mark..).rev() {
            match old {
                Some(v) => self.map.insert(k, v),
                None => self.map.remove(&k),
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::LoggedMap;

    #[test]
    fn a_rewind_restores_each_replaced_value_and_drops_each_new_key() {
        let mut m = LoggedMap::default();
        m.insert("a", 1);
        let mark = m.mark();
        m.insert("a", 2);
        m.insert("b", 3);
        m.insert("a", 4);
        m.rewind(mark);
        assert_eq!(m.get("a"), Some(&1));
        assert_eq!(m.get("b"), None);
        assert_eq!(m.mark(), mark);
    }
}
