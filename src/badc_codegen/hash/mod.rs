//! The hash maps and sets of the compiler, keyed by a deterministic hasher.

mod fx;
mod table;
#[cfg(test)]
mod tests;

pub use fx::{FxBuildHasher, FxHasher};
pub use table::Entry;

pub type HashMap<K, V> = table::HashMap<K, V, FxBuildHasher>;
pub type HashSet<T> = table::HashSet<T, FxBuildHasher>;
