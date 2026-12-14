use super::{Entry, HashMap, HashSet};
use alloc::collections::BTreeMap;
use alloc::rc::Rc;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::hash::{BuildHasherDefault, Hasher};

/// Inserts, overwrites, removals, and a retain across many growths agree
/// with an ordered map.
#[test]
fn map_matches_an_ordered_map_through_growth_and_removal() {
    let mut map = HashMap::default();
    let mut model = BTreeMap::new();
    let mut x: u64 = 1;
    for step in 0..40_000u32 {
        x = x
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let key = (x >> 40) as u32 % 5_000;
        if step % 3 == 2 {
            assert_eq!(map.remove(&key), model.remove(&key));
        } else {
            assert_eq!(map.insert(key, step), model.insert(key, step));
        }
        if step == 20_000 {
            map.retain(|k, _| !k.is_multiple_of(7));
            model.retain(|k, _| !k.is_multiple_of(7));
        }
        assert_eq!(map.len(), model.len());
    }
    for (k, v) in &model {
        assert_eq!(map.get(k), Some(v));
    }
    let mut pairs: Vec<_> = map.iter().map(|(k, v)| (*k, *v)).collect();
    pairs.sort_unstable();
    assert_eq!(pairs, model.into_iter().collect::<Vec<_>>());
}

#[test]
fn entry_inserts_once_and_updates_in_place() {
    let mut map: HashMap<String, u32> = HashMap::default();
    for word in ["a", "b", "a", "c", "a", "b"] {
        *map.entry(word.to_string()).or_insert(0) += 1;
    }
    assert_eq!((map["a"], map["b"], map["c"]), (3, 2, 1));
    match map.entry("b".to_string()) {
        Entry::Occupied(e) => assert_eq!(e.remove(), 2),
        Entry::Vacant(_) => panic!("`b` is present"),
    }
    assert!(matches!(map.entry("b".to_string()), Entry::Vacant(_)));
    *map.entry_ref("d").or_default() += 5;
    assert_eq!(map.get("d"), Some(&5));
}

/// Every value is dropped once: by `remove`, `retain`, `clear`, a
/// replacing `insert`, and the map's own drop, across a resize.
#[test]
fn values_drop_exactly_once() {
    let live = Rc::new(());
    let mut map = HashMap::default();
    for i in 0..1_000u32 {
        map.insert(i, Rc::clone(&live));
    }
    map.insert(0, Rc::clone(&live));
    map.remove(&1);
    map.retain(|k, _| k % 2 == 0);
    assert_eq!(Rc::strong_count(&live), 1 + map.len());
    let copy = map.clone();
    assert_eq!(Rc::strong_count(&live), 1 + 2 * map.len());
    map.clear();
    drop(copy);
    assert_eq!(Rc::strong_count(&live), 1);
}

/// The hasher is unseeded: the same operations give the same iteration
/// order in every table and every process.
#[test]
fn iteration_order_follows_the_operations_alone() {
    let build = || {
        let mut set = HashSet::default();
        for i in 0..500u64 {
            set.insert(i.wrapping_mul(0x9e37_79b9_7f4a_7c15));
        }
        set.into_iter().collect::<Vec<_>>()
    };
    assert_eq!(build(), build());
}

/// Hashes a `u32` key to one of two values whose low bits select the index's
/// last two slots.
#[derive(Default)]
struct Colliding(u64);

impl Hasher for Colliding {
    fn write(&mut self, bytes: &[u8]) {
        self.0 = bytes.len() as u64;
    }

    fn write_u32(&mut self, n: u32) {
        self.0 = n.into();
    }

    fn finish(&self) -> u64 {
        0xffff_fffe | (self.0 & 1)
    }
}

/// Keys sharing their stored hash bits form one probe run that wraps
/// around the index; removals and a retain keep every other key reachable.
#[test]
fn colliding_keys_stay_reachable_through_removal() {
    let mut map: super::table::HashMap<u32, u32, BuildHasherDefault<Colliding>> =
        Default::default();
    for k in 0..64 {
        map.insert(k, k);
    }
    for k in (0..64).step_by(3) {
        assert_eq!(map.remove(&k), Some(k));
    }
    map.retain(|k, _| !k.is_multiple_of(5));
    let kept = |k: u32| !k.is_multiple_of(3) && !k.is_multiple_of(5);
    for k in 0..64 {
        assert_eq!(map.get(&k), kept(k).then_some(&k));
    }
    assert_eq!(map.len(), (0..64).filter(|&k| kept(k)).count());
}
