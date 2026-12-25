//! A body array that tells a table derived from it whether it was written
//! since the table was made, and the holder of such a table. Both may be
//! read from several threads at once.

use alloc::vec::Vec;
use core::cell::UnsafeCell;
use core::fmt;
use core::ops::{Deref, DerefMut};
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// The stamps issued so far; none is issued twice.
static ISSUED: AtomicU64 = AtomicU64::new(0);

/// A vector whose every mutable access drops its stamp. Reading the stamp
/// of one that holds none issues a fresh one, so two equal stamps name
/// the same contents: the same array, or a clone of it, unwritten since.
pub(crate) struct Stamped<T> {
    items: Vec<T>,
    /// Zero while none is held. Readers that race to issue one keep the
    /// first that lands.
    stamp: AtomicU64,
}

impl<T> Stamped<T> {
    pub(crate) fn stamp(&self) -> u64 {
        match self.stamp.load(Ordering::Relaxed) {
            0 => {
                let s = ISSUED.fetch_add(1, Ordering::Relaxed) + 1;
                (self.stamp)
                    .compare_exchange(0, s, Ordering::Relaxed, Ordering::Relaxed)
                    .map_or_else(|held| held, |_| s)
            }
            s => s,
        }
    }
}

impl<T> Deref for Stamped<T> {
    type Target = Vec<T>;
    fn deref(&self) -> &Vec<T> {
        &self.items
    }
}

impl<T> DerefMut for Stamped<T> {
    fn deref_mut(&mut self) -> &mut Vec<T> {
        *self.stamp.get_mut() = 0;
        &mut self.items
    }
}

impl<T> Default for Stamped<T> {
    fn default() -> Self {
        Vec::new().into()
    }
}

impl<T: Clone> Clone for Stamped<T> {
    fn clone(&self) -> Self {
        Self {
            items: self.items.clone(),
            stamp: AtomicU64::new(self.stamp.load(Ordering::Relaxed)),
        }
    }
}

impl<T: fmt::Debug> fmt::Debug for Stamped<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.items.fmt(f)
    }
}

impl<T> From<Vec<T>> for Stamped<T> {
    fn from(items: Vec<T>) -> Self {
        Self {
            items,
            stamp: AtomicU64::new(0),
        }
    }
}

impl<T> FromIterator<T> for Stamped<T> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        Vec::from_iter(iter).into()
    }
}

impl<T> IntoIterator for Stamped<T> {
    type Item = T;
    type IntoIter = alloc::vec::IntoIter<T>;
    fn into_iter(self) -> Self::IntoIter {
        self.items.into_iter()
    }
}

impl<'a, T> IntoIterator for &'a Stamped<T> {
    type Item = &'a T;
    type IntoIter = core::slice::Iter<'a, T>;
    fn into_iter(self) -> Self::IntoIter {
        self.items.iter()
    }
}

impl<'a, T> IntoIterator for &'a mut Stamped<T> {
    type Item = &'a mut T;
    type IntoIter = core::slice::IterMut<'a, T>;
    fn into_iter(self) -> Self::IntoIter {
        self.deref_mut().iter_mut()
    }
}

/// A table derived from a body, held with the key of the body state it was
/// derived from. Each access holds a lock for a key comparison and a clone.
pub(crate) struct Derived<K, T> {
    locked: AtomicBool,
    slot: UnsafeCell<Option<(K, T)>>,
}

// SAFETY: `slot` is reached only through `with`, which holds `locked`, so
// it is shared as a `Mutex` shares its value.
unsafe impl<K: Send, T: Send> Sync for Derived<K, T> {}

impl<K, T> Derived<K, T> {
    #[cfg(feature = "codegen_test")]
    pub(crate) fn peek<R>(&self, f: impl FnOnce(Option<&T>) -> R) -> R {
        self.with(|slot| f(slot.as_ref().map(|(_, t)| t)))
    }

    fn with<R>(&self, f: impl FnOnce(&mut Option<(K, T)>) -> R) -> R {
        let mut spins = 0u32;
        while (self.locked)
            .compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
        {
            spins = spins.saturating_add(1);
            if spins < 64 {
                core::hint::spin_loop();
            } else {
                // A holder that lost its core needs one to finish.
                #[cfg(feature = "std")]
                std::thread::yield_now();
                #[cfg(not(feature = "std"))]
                core::hint::spin_loop();
            }
        }
        struct Unlock<'a>(&'a AtomicBool);
        impl Drop for Unlock<'_> {
            fn drop(&mut self) {
                self.0.store(false, Ordering::Release);
            }
        }
        let _unlock = Unlock(&self.locked);
        // SAFETY: `locked` is held until `_unlock` drops.
        f(unsafe { &mut *self.slot.get() })
    }
}

impl<K: PartialEq, T: Clone> Derived<K, T> {
    /// The held table, if it was derived at `key`.
    pub(crate) fn held(&self, key: &K) -> Option<T> {
        self.with(|slot| match slot {
            Some((k, t)) if k == key => Some(t.clone()),
            _ => None,
        })
    }

    #[cfg(feature = "codegen_test")]
    pub(crate) fn retained(&self, size: impl FnOnce(&T) -> usize) -> usize {
        self.with(|slot| slot.as_ref().map_or(0, |(_, t)| size(t)))
    }

    pub(crate) fn hold(&self, key: K, table: T) {
        // The old table is freed once the lock is released.
        let old = self.with(|slot| slot.replace((key, table)));
        drop(old);
    }
}

impl<K: Clone, T: Clone> Clone for Derived<K, T> {
    fn clone(&self) -> Self {
        Self {
            locked: AtomicBool::new(false),
            slot: UnsafeCell::new(self.with(|slot| slot.clone())),
        }
    }
}

impl<K, T> Default for Derived<K, T> {
    fn default() -> Self {
        Self {
            locked: AtomicBool::new(false),
            slot: UnsafeCell::new(None),
        }
    }
}

impl<K, T> fmt::Debug for Derived<K, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Derived")
    }
}

#[cfg(test)]
mod tests {
    use super::{Derived, Stamped};
    use alloc::sync::Arc;
    use alloc::vec;
    use alloc::vec::Vec;

    #[test]
    fn a_write_drops_the_stamp_and_a_read_keeps_it() {
        let mut a: Stamped<u32> = vec![1, 2].into();
        let s = a.stamp();
        assert_eq!(a.len(), 2);
        assert_eq!(a.stamp(), s);
        let b = a.clone();
        a[0] = 1;
        assert_ne!(a.stamp(), s);
        assert_eq!(b.stamp(), s);
        for x in &mut a {
            *x += 0;
        }
        let t = a.stamp();
        assert_ne!(t, s);
        a.push(3);
        assert_ne!(a.stamp(), t);
        let fresh: Stamped<u32> = vec![1, 2].into();
        assert_ne!(fresh.stamp(), s);
    }

    /// Threads that read the stamp of one unstamped array at once all get
    /// the one stamp that landed.
    #[test]
    fn readers_racing_for_a_stamp_share_one() {
        for _ in 0..200 {
            let a: Stamped<u32> = vec![1].into();
            let start = std::sync::Barrier::new(8);
            let seen: Vec<u64> = std::thread::scope(|s| {
                let read = || {
                    start.wait();
                    a.stamp()
                };
                let readers: Vec<_> = (0..8).map(|_| s.spawn(read)).collect();
                readers.into_iter().map(|r| r.join().unwrap()).collect()
            });
            assert!(seen.iter().all(|&s| s == a.stamp()), "{seen:?}");
        }
    }

    /// Eight threads query one slot and replace its table under keys of
    /// their own; a query answers only with the table held for its key.
    #[test]
    fn a_derived_slot_shared_by_threads_answers_for_its_key() {
        let slot: Derived<u64, Arc<Vec<u64>>> = Derived::default();
        let table = |k: u64| Arc::new((0..64).map(|i| k * 1000 + i).collect::<Vec<_>>());
        let (hits, misses) = std::thread::scope(|s| {
            let threads: Vec<_> = (0..8u64)
                .map(|t| {
                    let slot = &slot;
                    s.spawn(move || {
                        let (mut hits, mut misses) = (0, 0);
                        for i in 0..20_000u64 {
                            let k = (t + i) % 3;
                            match slot.held(&k) {
                                Some(held) => {
                                    assert_eq!(*held, *table(k));
                                    hits += 1;
                                }
                                None => {
                                    slot.hold(k, table(k));
                                    misses += 1;
                                }
                            }
                        }
                        (hits, misses)
                    })
                })
                .collect();
            (threads.into_iter().map(|t| t.join().unwrap()))
                .fold((0, 0), |(h, m), (th, tm)| (h + th, m + tm))
        });
        assert!(hits > 0 && misses > 0, "{hits} hits, {misses} misses");
        let copy = slot.clone();
        assert_eq!((0..3).filter(|k| slot.held(k).is_some()).count(), 1);
        assert!((0..3).all(|k| copy.held(&k) == slot.held(&k)));
    }
}
