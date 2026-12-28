pub mod collections {
    pub use crate::__try_reserve::{TryReserveError, TryReserveErrorKind};
    pub use crate::ops::Bound;

    pub mod binary_heap {
        pub use crate::__binary_heap::*;
    }
    pub mod btree_map {
        pub use crate::__btree_map::*;
    }
    pub mod btree_set {
        pub use crate::__btree_set::*;
    }
    #[cfg(any(unix, windows))]
    pub mod hash_map {
        pub use crate::__hash_map::*;
    }
    #[cfg(any(unix, windows))]
    pub mod hash_set {
        pub use crate::__hash_set::*;
    }
    pub mod linked_list {
        pub use crate::__linked_list::*;
    }
    pub mod vec_deque {
        pub use crate::__deque::*;
    }

    pub use self::binary_heap::BinaryHeap;
    pub use self::btree_map::BTreeMap;
    pub use self::btree_set::BTreeSet;
    #[cfg(any(unix, windows))]
    pub use self::hash_map::HashMap;
    #[cfg(any(unix, windows))]
    pub use self::hash_set::HashSet;
    pub use self::linked_list::LinkedList;
    pub use self::vec_deque::VecDeque;
}
