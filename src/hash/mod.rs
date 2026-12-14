//! The hash maps and sets of the compiler, keyed by a deterministic hasher.

mod fx;

pub use fx::{FxBuildHasher, FxHasher};
pub use hashbrown::hash_map::Entry;

pub type HashMap<K, V> = hashbrown::HashMap<K, V, FxBuildHasher>;
pub type HashSet<T> = hashbrown::HashSet<T, FxBuildHasher>;
