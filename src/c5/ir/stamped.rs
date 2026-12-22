//! A body array that tells a table derived from it whether it was written
//! since the table was made, and the holder of such a table.

use alloc::vec::Vec;
#[cfg(not(feature = "std"))]
use core::cell::RefCell;
use core::fmt;
use core::ops::{Deref, DerefMut};
use core::sync::atomic::{AtomicU64, Ordering};

/// The stamps issued so far; none is issued twice.
static ISSUED: AtomicU64 = AtomicU64::new(0);

/// A vector whose every mutable access drops its stamp. Reading the stamp
/// of one that holds none issues a fresh one, so two equal stamps name
/// the same contents: the same array, or a clone of it, unwritten since.
pub(crate) struct Stamped<T> {
    items: Vec<T>,
    /// Zero while none is held.
    stamp: AtomicU64,
}

impl<T> Stamped<T> {
    pub(crate) fn stamp(&self) -> u64 {
        let cur = self.stamp.load(Ordering::Relaxed);
        if cur != 0 {
            return cur;
        }
        let fresh = ISSUED.fetch_add(1, Ordering::Relaxed) + 1;
        match self
            .stamp
            .compare_exchange(0, fresh, Ordering::Relaxed, Ordering::Relaxed)
        {
            Ok(_) => fresh,
            Err(existing) => existing,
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
/// derived from.
#[cfg(feature = "std")]
pub(crate) struct Derived<K, T>(std::sync::Mutex<Option<(K, T)>>);

#[cfg(not(feature = "std"))]
pub(crate) struct Derived<K, T>(RefCell<Option<(K, T)>>);

impl<K, T> Clone for Derived<K, T> {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl<K, T> Derived<K, T> {
    pub(crate) fn clear(&mut self) {
        #[cfg(feature = "std")]
        {
            *self.0.get_mut().unwrap_or_else(|e| e.into_inner()) = None;
        }
        #[cfg(not(feature = "std"))]
        {
            *self.0.get_mut() = None;
        }
    }

    pub(crate) fn clear_shared(&self) {
        #[cfg(feature = "std")]
        {
            *self.0.lock().unwrap_or_else(|e| e.into_inner()) = None;
        }
        #[cfg(not(feature = "std"))]
        {
            *self.0.borrow_mut() = None;
        }
    }
}

impl<K: PartialEq, T: Clone> Derived<K, T> {
    /// The held table, if it was derived at `key`.
    pub(crate) fn held(&self, key: &K) -> Option<T> {
        #[cfg(feature = "std")]
        let guard = self.0.lock().unwrap_or_else(|e| e.into_inner());
        #[cfg(not(feature = "std"))]
        let guard = self.0.borrow();
        match &*guard {
            Some((k, t)) if k == key => Some(t.clone()),
            _ => None,
        }
    }

    pub(crate) fn hold(&self, key: K, table: T) {
        #[cfg(feature = "std")]
        {
            *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Some((key, table));
        }
        #[cfg(not(feature = "std"))]
        {
            *self.0.borrow_mut() = Some((key, table));
        }
    }
}

impl<K, T> Default for Derived<K, T> {
    fn default() -> Self {
        #[cfg(feature = "std")]
        {
            Self(std::sync::Mutex::new(None))
        }
        #[cfg(not(feature = "std"))]
        {
            Self(RefCell::new(None))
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
    use super::Stamped;
    use alloc::vec;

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
}
