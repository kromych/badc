/// The tree of the ordered collections: a B-tree whose nodes have 5 to 11 entries. Only the root
/// can have fewer.
mod __btree {
    use crate::borrow::Borrow;
    use crate::boxed::Box;
    use crate::cmp::Ordering;
    use crate::marker::PhantomData;
    use crate::mem::{self, MaybeUninit};
    use crate::ops::{Bound, RangeBounds};
    use crate::ptr::NonNull;

    const CAPACITY: usize = 11;
    const MIN_LEN: usize = 5;

    #[repr(C)]
    struct Leaf<K, V> {
        parent: Option<NonNull<Leaf<K, V>>>,
        /// The number of the parent's edge that leads here.
        edge: u16,
        len: u16,
        keys: [MaybeUninit<K>; CAPACITY],
        values: [MaybeUninit<V>; CAPACITY],
    }
    /// A node with a child before, between, and after its entries.
    #[repr(C)]
    struct Internal<K, V> {
        node: Leaf<K, V>,
        edges: [MaybeUninit<NonNull<Leaf<K, V>>>; CAPACITY + 1],
    }

    /// A node, and the number of levels under it. It is an internal one if that is not zero.
    ///
    /// Nodes, gaps, and slots are used only while the tree that they belong to is borrowed.
    pub struct Node<K, V> {
        ptr: NonNull<Leaf<K, V>>,
        height: usize,
    }
    /// The place between two neighboring entries, which is an edge of a leaf.
    pub struct Gap<K, V> {
        leaf: NonNull<Leaf<K, V>>,
        index: usize,
    }
    /// The place of an entry.
    pub struct Slot<K, V> {
        node: Node<K, V>,
        index: usize,
    }

    macro_rules! copied {
        ($($name:ident)*) => { $(
            impl<K, V> Clone for $name<K, V> {
                fn clone(&self) -> Self {
                    *self
                }
            }
            impl<K, V> Copy for $name<K, V> {}
        )* };
    }
    copied! { Node Gap Slot Span }

    impl<K, V> PartialEq for Gap<K, V> {
        fn eq(&self, other: &Self) -> bool {
            self.leaf == other.leaf && self.index == other.index
        }
    }

    /// Puts `value` at `index` of `len` values, and moves those from there on by one place.
    unsafe fn open<T>(start: *mut T, index: usize, len: usize, value: T) {
        unsafe {
            let at = start.add(index);
            at.copy_to(at.add(1), len - index);
            at.write(value);
        }
    }
    /// Takes the value at `index` of `len` values out, and moves those after it.
    unsafe fn close<T>(start: *mut T, index: usize, len: usize) -> T {
        unsafe {
            let at = start.add(index);
            let value = at.read();
            at.copy_from(at.add(1), len - index - 1);
            value
        }
    }

    impl<K, V> Node<K, V> {
        fn new(height: usize) -> Self {
            let ptr: NonNull<Leaf<K, V>> = match height {
                0 => NonNull::from(Box::leak(Box::<Leaf<K, V>>::new_uninit())).cast(),
                _ => NonNull::from(Box::leak(Box::<Internal<K, V>>::new_uninit())).cast(),
            };
            // SAFETY: both kinds of nodes start with a leaf.
            unsafe {
                (&raw mut (*ptr.as_ptr()).parent).write(None);
                (&raw mut (*ptr.as_ptr()).edge).write(0);
                (&raw mut (*ptr.as_ptr()).len).write(0);
            }
            Node { ptr, height }
        }
        /// A node without entries that has only one child.
        fn above(child: Self) -> Self {
            let node = Node::new(child.height + 1);
            unsafe { node.edges().write(child.ptr) };
            node.adopt(0);
            node
        }
        /// Frees the memory. The entries are not dropped.
        fn free(self) {
            // SAFETY: `new` has made it for the same height.
            unsafe {
                match self.height {
                    0 => drop(Box::from_raw(self.ptr.as_ptr())),
                    _ => drop(Box::from_raw(self.ptr.as_ptr().cast::<Internal<K, V>>())),
                }
            }
        }

        fn len(self) -> usize {
            unsafe { (*self.ptr.as_ptr()).len.into() }
        }
        fn set_len(self, len: usize) {
            unsafe { (*self.ptr.as_ptr()).len = len as u16 };
        }
        fn keys(self) -> *mut K {
            unsafe { (&raw mut (*self.ptr.as_ptr()).keys).cast() }
        }
        fn values(self) -> *mut V {
            unsafe { (&raw mut (*self.ptr.as_ptr()).values).cast() }
        }
        fn edges(self) -> *mut NonNull<Leaf<K, V>> {
            debug_assert!(self.height > 0);
            unsafe { (&raw mut (*self.ptr.cast::<Internal<K, V>>().as_ptr()).edges).cast() }
        }
        fn child(self, edge: usize) -> Self {
            debug_assert!(edge <= self.len());
            Node { ptr: unsafe { self.edges().add(edge).read() }, height: self.height - 1 }
        }
        /// The node above, and the number of its edge that leads here.
        fn parent(self) -> Option<(Self, usize)> {
            unsafe {
                let ptr = (*self.ptr.as_ptr()).parent?;
                Some((Node { ptr, height: self.height + 1 }, (*self.ptr.as_ptr()).edge.into()))
            }
        }
        /// Tells the children from the edge `first` on where they are.
        fn adopt(self, first: usize) {
            for edge in first..=self.len() {
                let child = self.child(edge).ptr.as_ptr();
                unsafe {
                    (*child).parent = Some(self.ptr);
                    (*child).edge = edge as u16;
                }
            }
        }

        fn first_gap(self) -> Gap<K, V> {
            let mut node = self;
            while node.height > 0 {
                node = node.child(0);
            }
            Gap { leaf: node.ptr, index: 0 }
        }
        fn last_gap(self) -> Gap<K, V> {
            let mut node = self;
            while node.height > 0 {
                node = node.child(node.len());
            }
            Gap { leaf: node.ptr, index: node.len() }
        }

        /// The index of the entry with the key, or that of the edge which leads to its place.
        fn find<Q: ?Sized + Ord>(self, key: &Q) -> Result<usize, usize>
        where
            K: Borrow<Q>,
        {
            for index in 0..self.len() {
                let other = unsafe { &*self.keys().add(index) };
                match key.cmp(other.borrow()) {
                    Ordering::Greater => {}
                    Ordering::Equal => return Ok(index),
                    Ordering::Less => return Err(index),
                }
            }
            Err(self.len())
        }

        /// Puts an entry at `index`. An internal node also gets a child for the edge with the
        /// number.
        fn insert(self, index: usize, (key, value): (K, V), child: Option<(usize, Self)>) {
            let len = self.len();
            unsafe {
                open(self.keys(), index, len, key);
                open(self.values(), index, len, value);
                self.set_len(len + 1);
                if let Some((edge, child)) = child {
                    open(self.edges(), edge, len + 1, child.ptr);
                    self.adopt(edge);
                }
            }
        }
        /// Takes the entry at `index` out. An internal node also loses the edge with the number.
        fn take(self, index: usize, edge: usize) -> (K, V) {
            let len = self.len();
            unsafe {
                let entry = (close(self.keys(), index, len), close(self.values(), index, len));
                self.set_len(len - 1);
                if self.height > 0 {
                    close(self.edges(), edge, len + 1);
                    self.adopt(edge);
                }
                entry
            }
        }
        /// Takes the entry at `middle` out, and moves those after it to a new node.
        fn split(self, middle: usize) -> ((K, V), Self) {
            let (new, count) = (Node::<K, V>::new(self.height), self.len() - middle - 1);
            unsafe {
                let entry = (self.keys().add(middle).read(), self.values().add(middle).read());
                new.keys().copy_from_nonoverlapping(self.keys().add(middle + 1), count);
                new.values().copy_from_nonoverlapping(self.values().add(middle + 1), count);
                self.set_len(middle);
                new.set_len(count);
                if self.height > 0 {
                    new.edges().copy_from_nonoverlapping(self.edges().add(middle + 1), count + 1);
                    new.adopt(0);
                }
                (entry, new)
            }
        }

        /// Makes one node of the entry at `index` and the children around it.
        fn merge(self, index: usize) {
            let (left, right) = (self.child(index), self.child(index + 1));
            let (start, count) = (left.len(), right.len());
            let (key, value) = self.take(index, index + 1);
            unsafe {
                left.keys().add(start).write(key);
                left.values().add(start).write(value);
                left.keys().add(start + 1).copy_from_nonoverlapping(right.keys(), count);
                left.values().add(start + 1).copy_from_nonoverlapping(right.values(), count);
                left.set_len(start + 1 + count);
                if left.height > 0 {
                    left.edges().add(start + 1).copy_from_nonoverlapping(right.edges(), count + 1);
                    left.adopt(start + 1);
                }
            }
            right.free();
        }
        /// Moves the entry at `index` to the child after it, and the last one of the child
        /// before it to its place.
        fn rotate_right(self, index: usize) {
            let (left, right) = (self.child(index), self.child(index + 1));
            let last = left.len();
            let child = (left.height > 0).then(|| (0, left.child(last)));
            let entry = Slot { node: self, index }.replace(left.take(last - 1, last));
            right.insert(0, entry, child);
        }
        /// Moves the entry at `index` to the child before it, and the first one of the child
        /// after it to its place.
        fn rotate_left(self, index: usize) {
            let (left, right) = (self.child(index), self.child(index + 1));
            let end = left.len();
            let child = (left.height > 0).then(|| (end + 1, right.child(0)));
            let entry = Slot { node: self, index }.replace(right.take(0, 0));
            left.insert(end, entry, child);
        }
    }

    impl<K, V> Gap<K, V> {
        fn node(self) -> Node<K, V> {
            Node { ptr: self.leaf, height: 0 }
        }
        /// The slot after the gap.
        pub fn next(self) -> Option<Slot<K, V>> {
            let (mut node, mut index) = (self.node(), self.index);
            while index == node.len() {
                (node, index) = node.parent()?;
            }
            Some(Slot { node, index })
        }
        /// The slot before the gap.
        pub fn prev(self) -> Option<Slot<K, V>> {
            let (mut node, mut index) = (self.node(), self.index);
            while index == 0 {
                (node, index) = node.parent()?;
            }
            Some(Slot { node, index: index - 1 })
        }
    }

    impl<K, V> Slot<K, V> {
        pub fn after(self) -> Gap<K, V> {
            match self.node.height {
                0 => Gap { leaf: self.node.ptr, index: self.index + 1 },
                _ => self.node.child(self.index + 1).first_gap(),
            }
        }
        pub fn before(self) -> Gap<K, V> {
            match self.node.height {
                0 => Gap { leaf: self.node.ptr, index: self.index },
                _ => self.node.child(self.index).last_gap(),
            }
        }
        /// # Safety
        /// The tree is borrowed for `'a`.
        pub unsafe fn entry<'a>(self) -> (&'a K, &'a V) {
            let (key, value) = unsafe { self.entry_mut() };
            (key, value)
        }
        /// # Safety
        /// The tree is borrowed mutably for `'a`, and nothing else has a reference to the entry.
        pub unsafe fn entry_mut<'a>(self) -> (&'a mut K, &'a mut V) {
            let (keys, values) = (self.node.keys(), self.node.values());
            unsafe { (&mut *keys.add(self.index), &mut *values.add(self.index)) }
        }
        fn replace(self, (new_key, new_value): (K, V)) -> (K, V) {
            let (key, value) = unsafe { self.entry_mut() };
            (mem::replace(key, new_key), mem::replace(value, new_value))
        }
    }

    pub struct Tree<K, V> {
        root: Option<Node<K, V>>,
        len: usize,
        of: PhantomData<Box<(K, V)>>,
    }
    unsafe impl<K: Send, V: Send> Send for Tree<K, V> {}
    unsafe impl<K: Sync, V: Sync> Sync for Tree<K, V> {}

    impl<K, V> Tree<K, V> {
        pub const fn new() -> Self {
            Tree { root: None, len: 0, of: PhantomData }
        }
        pub const fn len(&self) -> usize {
            self.len
        }
        pub fn all(&self) -> Span<K, V> {
            Span { ends: self.root.map(|root| (root.first_gap(), root.last_gap())) }
        }
        pub fn first(&self) -> Option<Slot<K, V>> {
            self.root?.first_gap().next()
        }
        pub fn last(&self) -> Option<Slot<K, V>> {
            self.root?.last_gap().prev()
        }

        /// The slot of the key, or else the gap where it belongs. An empty tree can have none.
        pub fn search<Q: ?Sized + Ord>(&self, key: &Q) -> Result<Slot<K, V>, Option<Gap<K, V>>>
        where
            K: Borrow<Q>,
        {
            let mut node = self.root.ok_or(None)?;
            loop {
                match node.find(key) {
                    Ok(index) => return Ok(Slot { node, index }),
                    Err(index) if node.height == 0 => {
                        return Err(Some(Gap { leaf: node.ptr, index }));
                    }
                    Err(edge) => node = node.child(edge),
                }
            }
        }
        /// The gap where a range starts or ends.
        fn limit<Q: ?Sized + Ord>(&self, bound: Bound<&Q>, is_start: bool) -> Option<Gap<K, V>>
        where
            K: Borrow<Q>,
        {
            let (key, is_included) = match bound {
                Bound::Included(key) => (key, true),
                Bound::Excluded(key) => (key, false),
                Bound::Unbounded if is_start => return Some(self.root?.first_gap()),
                Bound::Unbounded => return Some(self.root?.last_gap()),
            };
            match self.search(key) {
                Ok(slot) if is_included == is_start => Some(slot.before()),
                Ok(slot) => Some(slot.after()),
                Err(gap) => gap,
            }
        }
        pub fn start<Q: ?Sized + Ord>(&self, range: &impl RangeBounds<Q>) -> Option<Gap<K, V>>
        where
            K: Borrow<Q>,
        {
            self.limit(range.start_bound(), true)
        }
        /// The slots in the range. `name` is that of the collection.
        pub fn range<Q: ?Sized + Ord>(&self, range: &impl RangeBounds<Q>, name: &str) -> Span<K, V>
        where
            K: Borrow<Q>,
        {
            use Bound::{Excluded, Included};
            if self.root.is_none() {
                return Span { ends: None };
            }
            match (range.start_bound(), range.end_bound()) {
                (Excluded(start), Excluded(end)) if start == end => {
                    panic!("range start and end are equal and excluded in {name}")
                }
                (Included(start) | Excluded(start), Included(end) | Excluded(end))
                    if start > end =>
                {
                    panic!("range start is greater than range end in {name}")
                }
                _ => {}
            }
            let end = self.limit(range.end_bound(), false);
            Span { ends: self.start(range).zip(end) }
        }

        /// Puts an entry into the gap, which `search` has returned for its key.
        pub fn insert(&mut self, gap: Option<Gap<K, V>>, key: K, value: V) -> Slot<K, V> {
            self.len += 1;
            let gap = gap.unwrap_or_else(|| {
                let root = Node::new(0);
                self.root = Some(root);
                root.first_gap()
            });
            let (mut node, mut index) = (gap.node(), gap.index);
            let (mut entry, mut child, mut slot) = ((key, value), None, None);
            while node.len() == CAPACITY {
                // The entry goes to the half that is smaller.
                let (middle, half) = match index {
                    0..5 => (4, Ok(index)),
                    5 => (5, Ok(5)),
                    6 => (5, Err(0)),
                    _ => (6, Err(index - 7)),
                };
                let (up, right) = node.split(middle);
                let (target, place) = match half {
                    Ok(place) => (node, place),
                    Err(place) => (right, place),
                };
                target.insert(place, entry, child.map(|child| (place + 1, child)));
                slot.get_or_insert(Slot { node: target, index: place });
                (entry, child) = (up, Some(right));
                (node, index) = node.parent().unwrap_or_else(|| {
                    let root = Node::above(node);
                    self.root = Some(root);
                    (root, 0)
                });
            }
            node.insert(index, entry, child.map(|child| (index + 1, child)));
            slot.unwrap_or(Slot { node, index })
        }

        /// Takes the entry out, and returns the gap that is left.
        pub fn remove(&mut self, slot: Slot<K, V>) -> ((K, V), Gap<K, V>) {
            self.len -= 1;
            if slot.node.height == 0 {
                return self.remove_from_leaf(slot);
            }
            // The entry in front of it, which is in a leaf, takes its place.
            let gap = slot.before();
            let last = Slot { node: gap.node(), index: gap.index - 1 };
            let (entry, gap) = self.remove_from_leaf(last);
            // The entry can be in another node now, but still comes next.
            let Some(slot) = gap.next() else { unreachable!() };
            (slot.replace(entry), slot.after())
        }
        fn remove_from_leaf(&mut self, slot: Slot<K, V>) -> ((K, V), Gap<K, V>) {
            let Slot { mut node, index } = slot;
            let entry = node.take(index, 0);
            let mut gap = Gap { leaf: node.ptr, index };
            while node.len() < MIN_LEN {
                let Some((parent, edge)) = node.parent() else {
                    if node.height > 0 && node.len() == 0 {
                        // The only child is the new root.
                        let root = node.child(0);
                        unsafe { (*root.ptr.as_ptr()).parent = None };
                        self.root = Some(root);
                        node.free();
                    }
                    break;
                };
                // The neighbor in front helps, or the one behind if there is none.
                let between = edge.saturating_sub(1);
                let (left, right) = (parent.child(between), parent.child(between + 1));
                if left.len() + 1 + right.len() <= CAPACITY {
                    if gap.leaf == right.ptr {
                        gap = Gap { leaf: left.ptr, index: left.len() + 1 + gap.index };
                    }
                    parent.merge(between);
                    node = parent;
                    continue;
                }
                if edge > 0 {
                    parent.rotate_right(between);
                    if gap.leaf == node.ptr {
                        gap.index += 1;
                    }
                } else {
                    parent.rotate_left(between);
                }
                break;
            }
            (entry, gap)
        }

        /// Builds a tree of entries that are in order. All nodes but the last ones are full.
        pub fn from_sorted(entries: impl Iterator<Item = (K, V)>) -> Self {
            /// Drops the entries if there is a panic before the last one.
            struct Unfinished<K, V>(Tree<K, V>);
            impl<K, V> Drop for Unfinished<K, V> {
                fn drop(&mut self) {
                    drop(crate::mem::replace(&mut self.0, Tree::new()).into_dying());
                }
            }
            let mut leaf = Node::new(0);
            let mut unfinished = Unfinished(Tree { root: Some(leaf), len: 0, of: PhantomData });
            let tree = &mut unfinished.0;
            for entry in entries {
                tree.len += 1;
                let mut open = leaf;
                while open.len() == CAPACITY {
                    open = match open.parent() {
                        Some((parent, _)) => parent,
                        None => {
                            let root = Node::above(open);
                            tree.root = Some(root);
                            root
                        }
                    };
                }
                let end = open.len();
                if open.height == 0 {
                    open.insert(end, entry, None);
                    continue;
                }
                leaf = Node::new(0);
                let mut child = leaf;
                while child.height + 1 < open.height {
                    child = Node::above(child);
                }
                open.insert(end, entry, Some((end + 1, child)));
            }
            // The last nodes can have too few entries. Their neighbors are full.
            let mut last = tree.root;
            while let Some(node) = last.filter(|node| node.height > 0) {
                let end = node.len();
                while node.child(end).len() < MIN_LEN {
                    node.rotate_right(end - 1);
                }
                last = Some(node.child(end));
            }
            crate::mem::replace(tree, Tree::new())
        }

        /// Moves the entries from the gap on to a new tree.
        pub fn split_off(&mut self, gap: Option<Gap<K, V>>) -> Self {
            let end = self.root.map(Node::last_gap);
            let mut rest = Span { ends: gap.zip(end) };
            let mut count = 0;
            while rest.next().is_some() {
                count += 1;
            }
            let mut entries = crate::vec::Vec::with_capacity(count);
            for _ in 0..count {
                let Some(last) = self.last() else { unreachable!() };
                entries.push(self.remove(last).0);
            }
            Tree::from_sorted(entries.into_iter().rev())
        }

        pub fn into_dying(self) -> Dying<K, V> {
            Dying { ends: self.all().ends, len: self.len, of: PhantomData }
        }
    }

    /// The slots between two gaps.
    pub struct Span<K, V> {
        ends: Option<(Gap<K, V>, Gap<K, V>)>,
    }
    impl<K, V> Span<K, V> {
        pub const EMPTY: Self = Span { ends: None };

        pub fn next(&mut self) -> Option<Slot<K, V>> {
            let (front, back) = self.ends.as_mut()?;
            if front == back {
                return None;
            }
            let slot = front.next()?;
            *front = slot.after();
            Some(slot)
        }
        pub fn next_back(&mut self) -> Option<Slot<K, V>> {
            let (front, back) = self.ends.as_mut()?;
            if front == back {
                return None;
            }
            let slot = back.prev()?;
            *back = slot.before();
            Some(slot)
        }
    }

    /// What is left of a tree whose entries are taken out from both ends. A node is freed when
    /// the last entry has left it.
    pub struct Dying<K, V> {
        ends: Option<(Gap<K, V>, Gap<K, V>)>,
        len: usize,
        of: PhantomData<Box<(K, V)>>,
    }
    unsafe impl<K: Send, V: Send> Send for Dying<K, V> {}
    unsafe impl<K: Sync, V: Sync> Sync for Dying<K, V> {}

    impl<K, V> Dying<K, V> {
        pub const EMPTY: Self = Dying { ends: None, len: 0, of: PhantomData };

        pub fn len(&self) -> usize {
            self.len
        }
        pub fn span(&self) -> Span<K, V> {
            Span { ends: self.ends }
        }
        pub fn next(&mut self) -> Option<(K, V)> {
            if self.len == 0 {
                self.free();
                return None;
            }
            self.len -= 1;
            let (front, _) = self.ends.as_mut()?;
            let (mut node, mut index) = (front.node(), front.index);
            while index == node.len() {
                let up = node.parent()?;
                node.free();
                (node, index) = up;
            }
            let slot = Slot { node, index };
            *front = slot.after();
            // SAFETY: nothing comes back to the slot.
            Some(unsafe { (node.keys().add(index).read(), node.values().add(index).read()) })
        }
        pub fn next_back(&mut self) -> Option<(K, V)> {
            if self.len == 0 {
                self.free();
                return None;
            }
            self.len -= 1;
            let (_, back) = self.ends.as_mut()?;
            let (mut node, mut index) = (back.node(), back.index);
            while index == 0 {
                let up = node.parent()?;
                node.free();
                (node, index) = up;
            }
            index -= 1;
            *back = Slot { node, index }.before();
            // SAFETY: nothing comes back to the slot.
            Some(unsafe { (node.keys().add(index).read(), node.values().add(index).read()) })
        }
        /// Frees the nodes that are left when all entries are gone: a leaf and those above it.
        fn free(&mut self) {
            let mut node = self.ends.take().map(|(front, _)| front.node());
            while let Some(last) = node {
                node = last.parent().map(|(parent, _)| parent);
                last.free();
            }
        }
    }
    impl<K, V> Drop for Dying<K, V> {
        fn drop(&mut self) {
            /// Goes on behind an entry in whose destructor there is a panic.
            struct Rest<'a, K, V>(&'a mut Dying<K, V>);
            impl<K, V> Drop for Rest<'_, K, V> {
                fn drop(&mut self) {
                    while let Some(entry) = self.0.next() {
                        drop(entry);
                    }
                }
            }
            while let Some(entry) = self.next() {
                let rest = Rest(&mut *self);
                drop(entry);
                crate::mem::forget(rest);
            }
        }
    }

    /// Leaves only the last one of neighboring entries with equal keys.
    pub fn without_duplicates<K: Eq, V>(
        entries: impl Iterator<Item = (K, V)>,
    ) -> impl Iterator<Item = (K, V)> {
        let mut entries = entries.peekable();
        crate::iter::from_fn(move || {
            loop {
                let entry = entries.next()?;
                if entries.peek().is_none_or(|next| entry.0 != next.0) {
                    return Some(entry);
                }
            }
        })
    }
}

pub mod __btree_map {
    use self::Entry::{Occupied, Vacant};
    use crate::__btree::{Dying, Gap, Slot, Span, Tree, without_duplicates};
    use crate::borrow::Borrow;
    use crate::cmp::Ordering;
    use crate::fmt::{self, Debug};
    use crate::hash::{Hash, Hasher};
    use crate::iter::{FusedIterator, TrustedLen};
    use crate::marker::PhantomData;
    use crate::mem;
    use crate::ops::{Bound, Index, RangeBounds};
    use crate::panic::{RefUnwindSafe, UnwindSafe};

    #[badc_allocator_parameter]
    pub struct BTreeMap<K, V> {
        tree: Tree<K, V>,
    }

    impl<K, V> BTreeMap<K, V> {
        pub const fn new() -> BTreeMap<K, V> {
            BTreeMap { tree: Tree::new() }
        }
        pub fn clear(&mut self) {
            drop(mem::take(self));
        }
        pub fn iter(&self) -> Iter<'_, K, V> {
            Iter { span: self.tree.all(), len: self.len(), of: PhantomData }
        }
        pub fn iter_mut(&mut self) -> IterMut<'_, K, V> {
            IterMut { span: self.tree.all(), len: self.len(), of: PhantomData }
        }
        pub fn keys(&self) -> Keys<'_, K, V> {
            Keys { inner: self.iter() }
        }
        pub fn values(&self) -> Values<'_, K, V> {
            Values { inner: self.iter() }
        }
        pub fn values_mut(&mut self) -> ValuesMut<'_, K, V> {
            ValuesMut { inner: self.iter_mut() }
        }
        pub fn into_keys(self) -> IntoKeys<K, V> {
            IntoKeys { inner: self.into_iter() }
        }
        pub fn into_values(self) -> IntoValues<K, V> {
            IntoValues { inner: self.into_iter() }
        }
        #[rustc_const_unstable(feature = "const_btree_len")]
        pub const fn len(&self) -> usize {
            self.tree.len()
        }
        #[rustc_const_unstable(feature = "const_btree_len")]
        pub const fn is_empty(&self) -> bool {
            self.len() == 0
        }

        fn slot<Q: ?Sized + Ord>(&self, key: &Q) -> Option<Slot<K, V>>
        where
            K: Borrow<Q>,
        {
            self.tree.search(key).ok()
        }
        fn occupied(&mut self, slot: Slot<K, V>) -> OccupiedEntry<'_, K, V> {
            OccupiedEntry { slot, tree: &mut self.tree }
        }
        pub fn get<Q: ?Sized>(&self, key: &Q) -> Option<&V>
        where
            K: Borrow<Q> + Ord,
            Q: Ord,
        {
            self.get_key_value(key).map(|(_, value)| value)
        }
        pub fn get_key_value<Q: ?Sized>(&self, k: &Q) -> Option<(&K, &V)>
        where
            K: Borrow<Q> + Ord,
            Q: Ord,
        {
            // SAFETY: the result borrows the map.
            self.slot(k).map(|slot| unsafe { slot.entry() })
        }
        pub fn get_mut<Q: ?Sized>(&mut self, key: &Q) -> Option<&mut V>
        where
            K: Borrow<Q> + Ord,
            Q: Ord,
        {
            // SAFETY: the result borrows the map mutably.
            self.slot(key).map(|slot| unsafe { slot.entry_mut() }.1)
        }
        pub fn contains_key<Q: ?Sized>(&self, key: &Q) -> bool
        where
            K: Borrow<Q> + Ord,
            Q: Ord,
        {
            self.slot(key).is_some()
        }
        pub fn first_key_value(&self) -> Option<(&K, &V)>
        where
            K: Ord,
        {
            self.iter().next()
        }
        pub fn last_key_value(&self) -> Option<(&K, &V)>
        where
            K: Ord,
        {
            self.iter().next_back()
        }
        pub fn first_entry(&mut self) -> Option<OccupiedEntry<'_, K, V>>
        where
            K: Ord,
        {
            self.tree.first().map(|slot| self.occupied(slot))
        }
        pub fn last_entry(&mut self) -> Option<OccupiedEntry<'_, K, V>>
        where
            K: Ord,
        {
            self.tree.last().map(|slot| self.occupied(slot))
        }
        pub fn pop_first(&mut self) -> Option<(K, V)>
        where
            K: Ord,
        {
            self.first_entry().map(OccupiedEntry::remove_entry)
        }
        pub fn pop_last(&mut self) -> Option<(K, V)>
        where
            K: Ord,
        {
            self.last_entry().map(OccupiedEntry::remove_entry)
        }

        pub fn insert(&mut self, key: K, value: V) -> Option<V>
        where
            K: Ord,
        {
            match self.entry(key) {
                Occupied(mut entry) => Some(entry.insert(value)),
                Vacant(entry) => {
                    entry.insert(value);
                    None
                }
            }
        }
        #[unstable(feature = "map_try_insert")]
        pub fn try_insert(&mut self, key: K, value: V) -> Result<&mut V, OccupiedError<'_, K, V>>
        where
            K: Ord,
        {
            match self.tree.search(&key) {
                Ok(slot) => Err(OccupiedError { entry: self.occupied(slot), key, value }),
                Err(gap) => Ok(VacantEntry { key, gap, tree: &mut self.tree }.insert(value)),
            }
        }
        pub fn entry(&mut self, key: K) -> Entry<'_, K, V>
        where
            K: Ord,
        {
            match self.tree.search(&key) {
                Ok(slot) => Occupied(self.occupied(slot)),
                Err(gap) => Vacant(VacantEntry { key, gap, tree: &mut self.tree }),
            }
        }
        /// Puts another key in the place of an equal one.
        pub(crate) fn __replace_key(&mut self, key: K, value: V) -> Option<K>
        where
            K: Ord,
        {
            match self.tree.search(&key) {
                // SAFETY: the map is borrowed mutably.
                Ok(slot) => Some(mem::replace(unsafe { slot.entry_mut() }.0, key)),
                Err(gap) => {
                    self.tree.insert(gap, key, value);
                    None
                }
            }
        }
        pub fn remove<Q: ?Sized>(&mut self, key: &Q) -> Option<V>
        where
            K: Borrow<Q> + Ord,
            Q: Ord,
        {
            self.remove_entry(key).map(|(_, value)| value)
        }
        pub fn remove_entry<Q: ?Sized>(&mut self, key: &Q) -> Option<(K, V)>
        where
            K: Borrow<Q> + Ord,
            Q: Ord,
        {
            self.slot(key).map(|slot| self.occupied(slot).remove_entry())
        }
        pub fn retain<F>(&mut self, mut f: F)
        where
            K: Ord,
            F: FnMut(&K, &mut V) -> bool,
        {
            self.extract_if(.., |k, v| !f(k, v)).for_each(drop);
        }
        pub fn append(&mut self, other: &mut Self)
        where
            K: Ord,
        {
            if self.is_empty() {
                mem::swap(self, other);
                other.clear();
            } else {
                self.extend(mem::take(other));
            }
        }
        pub fn split_off<Q: ?Sized + Ord>(&mut self, key: &Q) -> Self
        where
            K: Borrow<Q> + Ord,
        {
            let gap = self.tree.start(&(Bound::Included(key), Bound::Unbounded));
            BTreeMap { tree: self.tree.split_off(gap) }
        }
        pub fn range<T: ?Sized, R>(&self, range: R) -> Range<'_, K, V>
        where
            T: Ord,
            K: Borrow<T> + Ord,
            R: RangeBounds<T>,
        {
            self.__range(range, "BTreeMap")
        }
        pub(crate) fn __range<T: ?Sized, R>(&self, range: R, name: &str) -> Range<'_, K, V>
        where
            T: Ord,
            K: Borrow<T> + Ord,
            R: RangeBounds<T>,
        {
            Range { span: self.tree.range(&range, name), of: PhantomData }
        }
        pub fn range_mut<T: ?Sized, R>(&mut self, range: R) -> RangeMut<'_, K, V>
        where
            T: Ord,
            K: Borrow<T> + Ord,
            R: RangeBounds<T>,
        {
            RangeMut { span: self.tree.range(&range, "BTreeMap"), of: PhantomData }
        }
        pub fn extract_if<F, R>(&mut self, range: R, pred: F) -> ExtractIf<'_, K, V, R, F>
        where
            K: Ord,
            R: RangeBounds<K>,
            F: FnMut(&K, &mut V) -> bool,
        {
            ExtractIf { pred, gap: self.tree.start(&range), tree: &mut self.tree, range }
        }
        /// Builds a map of entries that are in order. Of those with equal keys the last one stays.
        pub(crate) fn __from_sorted(entries: impl Iterator<Item = (K, V)>) -> Self
        where
            K: Ord,
        {
            BTreeMap { tree: Tree::from_sorted(without_duplicates(entries)) }
        }
    }

    unsafe impl<#[may_dangle] K, #[may_dangle] V> Drop for BTreeMap<K, V> {
        fn drop(&mut self) {
            drop(mem::replace(&mut self.tree, Tree::new()).into_dying());
        }
    }
    impl<K: RefUnwindSafe, V: RefUnwindSafe> UnwindSafe for BTreeMap<K, V> {}
    impl<K: RefUnwindSafe, V: RefUnwindSafe> RefUnwindSafe for BTreeMap<K, V> {}

    const impl<K, V> Default for BTreeMap<K, V> {
        fn default() -> BTreeMap<K, V> {
            BTreeMap::new()
        }
    }
    impl<K: Clone, V: Clone> Clone for BTreeMap<K, V> {
        fn clone(&self) -> BTreeMap<K, V> {
            if self.is_empty() {
                return BTreeMap::new();
            }
            let entries = self.iter().map(|(key, value)| (key.clone(), value.clone()));
            BTreeMap { tree: Tree::from_sorted(entries) }
        }
    }
    impl<K: PartialEq, V: PartialEq> PartialEq for BTreeMap<K, V> {
        fn eq(&self, other: &BTreeMap<K, V>) -> bool {
            self.len() == other.len() && self.iter().zip(other).all(|(a, b)| a == b)
        }
    }
    impl<K: Eq, V: Eq> Eq for BTreeMap<K, V> {}
    impl<K: PartialOrd, V: PartialOrd> PartialOrd for BTreeMap<K, V> {
        fn partial_cmp(&self, other: &BTreeMap<K, V>) -> Option<Ordering> {
            self.iter().partial_cmp(other.iter())
        }
    }
    impl<K: Ord, V: Ord> Ord for BTreeMap<K, V> {
        fn cmp(&self, other: &BTreeMap<K, V>) -> Ordering {
            self.iter().cmp(other.iter())
        }
    }
    impl<K: Hash, V: Hash> Hash for BTreeMap<K, V> {
        fn hash<H: Hasher>(&self, state: &mut H) {
            state.write_length_prefix(self.len());
            for entry in self {
                entry.hash(state);
            }
        }
    }
    impl<K: Debug, V: Debug> Debug for BTreeMap<K, V> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_map().entries(self.iter()).finish()
        }
    }
    impl<K, Q: ?Sized, V> Index<&Q> for BTreeMap<K, V>
    where
        K: Borrow<Q> + Ord,
        Q: Ord,
    {
        type Output = V;
        fn index(&self, key: &Q) -> &V {
            self.get(key).expect("no entry found for key")
        }
    }
    impl<K: Ord, V> FromIterator<(K, V)> for BTreeMap<K, V> {
        fn from_iter<I: IntoIterator<Item = (K, V)>>(iter: I) -> BTreeMap<K, V> {
            let mut entries: Vec<_> = iter.into_iter().collect();
            if entries.is_empty() {
                return BTreeMap::new();
            }
            entries.sort_by(|a, b| a.0.cmp(&b.0));
            BTreeMap::__from_sorted(entries.into_iter())
        }
    }
    impl<K: Ord, V, const N: usize> From<[(K, V); N]> for BTreeMap<K, V> {
        fn from(mut entries: [(K, V); N]) -> Self {
            if N == 0 {
                return BTreeMap::new();
            }
            entries.sort_by(|a, b| a.0.cmp(&b.0));
            BTreeMap::__from_sorted(entries.into_iter())
        }
    }
    impl<K: Ord, V> Extend<(K, V)> for BTreeMap<K, V> {
        fn extend<I: IntoIterator<Item = (K, V)>>(&mut self, iter: I) {
            iter.into_iter().for_each(move |(key, value)| {
                self.insert(key, value);
            });
        }
        fn extend_one(&mut self, (key, value): (K, V)) {
            self.insert(key, value);
        }
    }
    impl<'a, K: Ord + Copy, V: Copy> Extend<(&'a K, &'a V)> for BTreeMap<K, V> {
        fn extend<I: IntoIterator<Item = (&'a K, &'a V)>>(&mut self, iter: I) {
            self.extend(iter.into_iter().map(|(&key, &value)| (key, value)));
        }
        fn extend_one(&mut self, (&key, &value): (&'a K, &'a V)) {
            self.insert(key, value);
        }
    }

    pub struct Iter<'a, K: 'a, V: 'a> {
        span: Span<K, V>,
        len: usize,
        of: PhantomData<&'a (K, V)>,
    }
    pub struct IterMut<'a, K: 'a, V: 'a> {
        span: Span<K, V>,
        len: usize,
        of: PhantomData<&'a mut (K, V)>,
    }
    pub struct Range<'a, K: 'a, V: 'a> {
        span: Span<K, V>,
        of: PhantomData<&'a (K, V)>,
    }
    pub struct RangeMut<'a, K: 'a, V: 'a> {
        span: Span<K, V>,
        of: PhantomData<&'a mut (K, V)>,
    }
    pub struct Keys<'a, K, V> {
        inner: Iter<'a, K, V>,
    }
    pub struct Values<'a, K, V> {
        inner: Iter<'a, K, V>,
    }
    pub struct ValuesMut<'a, K, V> {
        inner: IterMut<'a, K, V>,
    }
    #[badc_allocator_parameter]
    pub struct IntoIter<K, V> {
        rest: Dying<K, V>,
    }
    pub struct IntoKeys<K, V> {
        inner: IntoIter<K, V>,
    }
    pub struct IntoValues<K, V> {
        inner: IntoIter<K, V>,
    }

    // SAFETY: they are references to the entries.
    unsafe impl<K: Sync, V: Sync> Send for Iter<'_, K, V> {}
    unsafe impl<K: Sync, V: Sync> Sync for Iter<'_, K, V> {}
    unsafe impl<K: Sync, V: Sync> Send for Range<'_, K, V> {}
    unsafe impl<K: Sync, V: Sync> Sync for Range<'_, K, V> {}
    unsafe impl<K: Send, V: Send> Send for IterMut<'_, K, V> {}
    unsafe impl<K: Sync, V: Sync> Sync for IterMut<'_, K, V> {}
    unsafe impl<K: Send, V: Send> Send for RangeMut<'_, K, V> {}
    unsafe impl<K: Sync, V: Sync> Sync for RangeMut<'_, K, V> {}
    impl<K: RefUnwindSafe, V: RefUnwindSafe> UnwindSafe for Iter<'_, K, V> {}
    impl<K: RefUnwindSafe, V: RefUnwindSafe> UnwindSafe for Range<'_, K, V> {}
    impl<K: RefUnwindSafe, V: RefUnwindSafe> UnwindSafe for IntoIter<K, V> {}

    impl<K, V> Clone for Iter<'_, K, V> {
        fn clone(&self) -> Self {
            Iter { ..*self }
        }
    }
    impl<K, V> Clone for Range<'_, K, V> {
        fn clone(&self) -> Self {
            Range { ..*self }
        }
    }
    impl<K, V> Clone for Keys<'_, K, V> {
        fn clone(&self) -> Self {
            Keys { inner: self.inner.clone() }
        }
    }
    impl<K, V> Clone for Values<'_, K, V> {
        fn clone(&self) -> Self {
            Values { inner: self.inner.clone() }
        }
    }

    macro_rules! defaults {
        ($(($($of:tt)*) $t:ident<$($arg:tt),*> { $($part:tt)* })*) => { $(
            impl<$($of)*> Default for $t<$($arg),*> {
                fn default() -> Self {
                    $t { $($part)* }
                }
            }
        )* };
    }
    defaults! {
        ('a, K: 'a, V: 'a) Iter<'a, K, V> { span: Span::EMPTY, len: 0, of: PhantomData }
        ('a, K: 'a, V: 'a) IterMut<'a, K, V> { span: Span::EMPTY, len: 0, of: PhantomData }
        ('a, K, V) Range<'a, K, V> { span: Span::EMPTY, of: PhantomData }
        ('a, K, V) RangeMut<'a, K, V> { span: Span::EMPTY, of: PhantomData }
        ('a, K, V) Keys<'a, K, V> { inner: Default::default() }
        ('a, K, V) Values<'a, K, V> { inner: Default::default() }
        ('a, K, V) ValuesMut<'a, K, V> { inner: Default::default() }
        (K, V) IntoIter<K, V> { rest: Dying::EMPTY }
        (K, V) IntoKeys<K, V> { inner: Default::default() }
        (K, V) IntoValues<K, V> { inner: Default::default() }
    }

    impl<K, V> IterMut<'_, K, V> {
        fn iter(&self) -> Iter<'_, K, V> {
            Iter { span: self.span, len: self.len, of: PhantomData }
        }
    }
    impl<K, V> IntoIter<K, V> {
        fn iter(&self) -> Iter<'_, K, V> {
            Iter { span: self.rest.span(), len: self.rest.len(), of: PhantomData }
        }
    }
    macro_rules! shown {
        ($(($($of:tt)*) $t:ty: $this:ident => $entries:expr;)*) => { $(
            impl<$($of)*> Debug for $t {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    let $this = self;
                    f.debug_list().entries($entries).finish()
                }
            }
        )* };
    }
    shown! {
        (K: Debug, V: Debug) Iter<'_, K, V>: this => this.clone();
        (K: Debug, V: Debug) IterMut<'_, K, V>: this => this.iter();
        (K: Debug, V: Debug) Range<'_, K, V>: this => this.clone();
        (K: Debug, V: Debug) RangeMut<'_, K, V>: this => Range { span: this.span, of: PhantomData };
        (K: Debug, V) Keys<'_, K, V>: this => this.clone();
        (K, V: Debug) Values<'_, K, V>: this => this.clone();
        (K, V: Debug) ValuesMut<'_, K, V>: this => this.inner.iter().map(|(_, value)| value);
        (K: Debug, V: Debug) IntoIter<K, V>: this => this.iter();
        (K: Debug, V) IntoKeys<K, V>: this => this.inner.iter().map(|(key, _)| key);
        (K, V: Debug) IntoValues<K, V>: this => this.inner.iter().map(|(_, value)| value);
    }

    /// Iterators by what gives them the next item from either end.
    macro_rules! iterators {
        ($($(sized $len:ident)? ($($of:tt)*) $t:ty => $item:ty: $part:ident $map:expr;)*) => { $(
            impl<$($of)*> Iterator for $t {
                type Item = $item;
                fn next(&mut self) -> Option<$item> {
                    self.$part.next().map($map)
                }
                $(fn size_hint(&self) -> (usize, Option<usize>) {
                    (self.$len(), Some(self.$len()))
                })?
                fn last(mut self) -> Option<$item> {
                    self.next_back()
                }
            }
            impl<$($of)*> DoubleEndedIterator for $t {
                fn next_back(&mut self) -> Option<$item> {
                    self.$part.next_back().map($map)
                }
            }
            impl<$($of)*> FusedIterator for $t {}
        )* };
    }
    /// The length of those iterators that know it.
    macro_rules! sized {
        ($(($($of:tt)*) $t:ty: $part:ident;)*) => { $(
            impl<$($of)*> ExactSizeIterator for $t {
                fn len(&self) -> usize {
                    self.$part.len()
                }
            }
            unsafe impl<$($of)*> TrustedLen for $t {}
        )* };
    }
    pub(crate) use {iterators as __iterators, sized as __sized};

    macro_rules! borrowed {
        ($($name:ident: $ty:ty, $entry:ident;)*) => { $(
            impl<'a, K, V> Iterator for $name<'a, K, V> {
                type Item = (&'a K, $ty);
                fn next(&mut self) -> Option<Self::Item> {
                    let slot = self.span.next()?;
                    self.len -= 1;
                    // SAFETY: the map is borrowed, and no slot comes twice.
                    let (key, value) = unsafe { slot.$entry() };
                    Some((key, value))
                }
                fn size_hint(&self) -> (usize, Option<usize>) {
                    (self.len, Some(self.len))
                }
                fn last(mut self) -> Option<Self::Item> {
                    self.next_back()
                }
                fn min(mut self) -> Option<Self::Item>
                where
                    Self::Item: Ord,
                {
                    self.next()
                }
                fn max(mut self) -> Option<Self::Item>
                where
                    Self::Item: Ord,
                {
                    self.next_back()
                }
            }
            impl<K, V> DoubleEndedIterator for $name<'_, K, V> {
                fn next_back(&mut self) -> Option<Self::Item> {
                    let slot = self.span.next_back()?;
                    self.len -= 1;
                    // SAFETY: the map is borrowed, and no slot comes twice.
                    let (key, value) = unsafe { slot.$entry() };
                    Some((key, value))
                }
            }
            impl<K, V> ExactSizeIterator for $name<'_, K, V> {
                fn len(&self) -> usize {
                    self.len
                }
            }
            impl<K, V> FusedIterator for $name<'_, K, V> {}
            unsafe impl<K, V> TrustedLen for $name<'_, K, V> {}
        )* };
    }
    borrowed! {
        Iter: &'a V, entry;
        IterMut: &'a mut V, entry_mut;
    }
    macro_rules! ranges {
        ($($name:ident: $ty:ty, $entry:ident;)*) => { $(
            impl<'a, K, V> Iterator for $name<'a, K, V> {
                type Item = (&'a K, $ty);
                fn next(&mut self) -> Option<Self::Item> {
                    // SAFETY: the map is borrowed, and no slot comes twice.
                    let (key, value) = unsafe { self.span.next()?.$entry() };
                    Some((key, value))
                }
                fn last(mut self) -> Option<Self::Item> {
                    self.next_back()
                }
                fn min(mut self) -> Option<Self::Item>
                where
                    Self::Item: Ord,
                {
                    self.next()
                }
                fn max(mut self) -> Option<Self::Item>
                where
                    Self::Item: Ord,
                {
                    self.next_back()
                }
            }
            impl<K, V> DoubleEndedIterator for $name<'_, K, V> {
                fn next_back(&mut self) -> Option<Self::Item> {
                    // SAFETY: the map is borrowed, and no slot comes twice.
                    let (key, value) = unsafe { self.span.next_back()?.$entry() };
                    Some((key, value))
                }
            }
            impl<K, V> FusedIterator for $name<'_, K, V> {}
        )* };
    }
    ranges! {
        Range: &'a V, entry;
        RangeMut: &'a mut V, entry_mut;
    }
    iterators! {
        sized len (K, V) IntoIter<K, V> => (K, V): rest |entry| entry;
        sized len ('a, K, V) Keys<'a, K, V> => &'a K: inner |(key, _)| key;
        sized len ('a, K, V) Values<'a, K, V> => &'a V: inner |(_, value)| value;
        sized len ('a, K, V) ValuesMut<'a, K, V> => &'a mut V: inner |(_, value)| value;
        sized len (K, V) IntoKeys<K, V> => K: inner |(key, _)| key;
        sized len (K, V) IntoValues<K, V> => V: inner |(_, value)| value;
    }
    sized! {
        (K, V) IntoIter<K, V>: rest;
        (K, V) Keys<'_, K, V>: inner;
        (K, V) Values<'_, K, V>: inner;
        (K, V) ValuesMut<'_, K, V>: inner;
        (K, V) IntoKeys<K, V>: inner;
        (K, V) IntoValues<K, V>: inner;
    }

    impl<K, V> IntoIterator for BTreeMap<K, V> {
        type Item = (K, V);
        type IntoIter = IntoIter<K, V>;
        fn into_iter(mut self) -> IntoIter<K, V> {
            IntoIter { rest: mem::replace(&mut self.tree, Tree::new()).into_dying() }
        }
    }
    impl<'a, K, V> IntoIterator for &'a BTreeMap<K, V> {
        type Item = (&'a K, &'a V);
        type IntoIter = Iter<'a, K, V>;
        fn into_iter(self) -> Iter<'a, K, V> {
            self.iter()
        }
    }
    impl<'a, K, V> IntoIterator for &'a mut BTreeMap<K, V> {
        type Item = (&'a K, &'a mut V);
        type IntoIter = IterMut<'a, K, V>;
        fn into_iter(self) -> IterMut<'a, K, V> {
            self.iter_mut()
        }
    }

    #[must_use = "iterators are lazy and do nothing unless consumed"]
    pub struct ExtractIf<'a, K, V, R, F> {
        pred: F,
        tree: &'a mut Tree<K, V>,
        gap: Option<Gap<K, V>>,
        range: R,
    }
    unsafe impl<K: Send, V: Send, R: Send, F: Send> Send for ExtractIf<'_, K, V, R, F> {}
    unsafe impl<K: Sync, V: Sync, R: Sync, F: Sync> Sync for ExtractIf<'_, K, V, R, F> {}

    impl<K, V, R, F> ExtractIf<'_, K, V, R, F> {
        pub(crate) fn __peek(&self) -> Option<(&K, &V)> {
            // SAFETY: the map is borrowed.
            self.gap?.next().map(|slot| unsafe { slot.entry() })
        }
    }
    impl<K, V, R, F> Iterator for ExtractIf<'_, K, V, R, F>
    where
        K: PartialOrd,
        R: RangeBounds<K>,
        F: FnMut(&K, &mut V) -> bool,
    {
        type Item = (K, V);
        fn next(&mut self) -> Option<(K, V)> {
            loop {
                let slot = self.gap.take()?.next()?;
                // SAFETY: the map is borrowed mutably.
                let (key, value) = unsafe { slot.entry_mut() };
                let is_inside = match self.range.end_bound() {
                    Bound::Included(end) => *key <= *end,
                    Bound::Excluded(end) => *key < *end,
                    Bound::Unbounded => true,
                };
                if !is_inside {
                    return None;
                }
                if (self.pred)(key, value) {
                    let (entry, gap) = self.tree.remove(slot);
                    self.gap = Some(gap);
                    return Some(entry);
                }
                self.gap = Some(slot.after());
            }
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            (0, Some(self.tree.len()))
        }
    }
    impl<K, V, R, F> FusedIterator for ExtractIf<'_, K, V, R, F>
    where
        K: PartialOrd,
        R: RangeBounds<K>,
        F: FnMut(&K, &mut V) -> bool,
    {
    }
    impl<K: Debug, V: Debug, R, F> Debug for ExtractIf<'_, K, V, R, F> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("ExtractIf").field("peek", &self.__peek()).finish_non_exhaustive()
        }
    }

    pub enum Entry<'a, K: 'a, V: 'a> {
        Vacant(VacantEntry<'a, K, V>),
        Occupied(OccupiedEntry<'a, K, V>),
    }
    pub struct VacantEntry<'a, K, V> {
        key: K,
        gap: Option<Gap<K, V>>,
        tree: &'a mut Tree<K, V>,
    }
    pub struct OccupiedEntry<'a, K, V> {
        slot: Slot<K, V>,
        tree: &'a mut Tree<K, V>,
    }
    unsafe impl<K: Send, V: Send> Send for VacantEntry<'_, K, V> {}
    unsafe impl<K: Sync, V: Sync> Sync for VacantEntry<'_, K, V> {}
    unsafe impl<K: Send, V: Send> Send for OccupiedEntry<'_, K, V> {}
    unsafe impl<K: Sync, V: Sync> Sync for OccupiedEntry<'_, K, V> {}

    impl<'a, K: Ord, V> Entry<'a, K, V> {
        pub fn or_insert(self, default: V) -> &'a mut V {
            self.or_insert_with(|| default)
        }
        pub fn or_insert_with<F: FnOnce() -> V>(self, default: F) -> &'a mut V {
            self.or_insert_with_key(|_| default())
        }
        pub fn or_insert_with_key<F: FnOnce(&K) -> V>(self, default: F) -> &'a mut V {
            match self {
                Occupied(entry) => entry.into_mut(),
                Vacant(entry) => {
                    let value = default(entry.key());
                    entry.insert(value)
                }
            }
        }
        #[unstable(feature = "try_entry")]
        pub fn or_try_insert_with<F: FnOnce() -> Result<V, E>, E>(
            self,
            default: F,
        ) -> Result<&'a mut V, E> {
            self.or_try_insert_with_key(|_| default())
        }
        #[unstable(feature = "try_entry")]
        pub fn or_try_insert_with_key<F: FnOnce(&K) -> Result<V, E>, E>(
            self,
            default: F,
        ) -> Result<&'a mut V, E> {
            match self {
                Occupied(entry) => Ok(entry.into_mut()),
                Vacant(entry) => {
                    let value = default(entry.key())?;
                    Ok(entry.insert(value))
                }
            }
        }
        pub fn or_default(self) -> &'a mut V
        where
            V: Default,
        {
            self.or_insert_with(V::default)
        }
        pub fn key(&self) -> &K {
            match self {
                Occupied(entry) => entry.key(),
                Vacant(entry) => entry.key(),
            }
        }
        pub fn and_modify<F>(mut self, f: F) -> Self
        where
            F: FnOnce(&mut V),
        {
            if let Occupied(entry) = &mut self {
                f(entry.get_mut());
            }
            self
        }
        pub fn insert_entry(self, value: V) -> OccupiedEntry<'a, K, V> {
            match self {
                Occupied(mut entry) => {
                    entry.insert(value);
                    entry
                }
                Vacant(entry) => entry.insert_entry(value),
            }
        }
    }
    impl<'a, K: Ord, V> VacantEntry<'a, K, V> {
        pub fn key(&self) -> &K {
            &self.key
        }
        pub fn into_key(self) -> K {
            self.key
        }
        pub fn insert(self, value: V) -> &'a mut V {
            self.insert_entry(value).into_mut()
        }
        pub fn insert_entry(self, value: V) -> OccupiedEntry<'a, K, V> {
            let slot = self.tree.insert(self.gap, self.key, value);
            OccupiedEntry { slot, tree: self.tree }
        }
    }
    impl<'a, K: Ord, V> OccupiedEntry<'a, K, V> {
        fn entry(&self) -> (&K, &V) {
            // SAFETY: the entry borrows the map.
            unsafe { self.slot.entry() }
        }
        pub fn key(&self) -> &K {
            self.entry().0
        }
        pub fn get(&self) -> &V {
            self.entry().1
        }
        pub fn get_mut(&mut self) -> &mut V {
            // SAFETY: the entry borrows the map mutably.
            unsafe { self.slot.entry_mut() }.1
        }
        pub fn into_mut(self) -> &'a mut V {
            // SAFETY: the entry borrows the map mutably for `'a`.
            unsafe { self.slot.entry_mut() }.1
        }
        pub fn insert(&mut self, value: V) -> V {
            mem::replace(self.get_mut(), value)
        }
        pub fn remove(self) -> V {
            self.remove_entry().1
        }
        pub fn remove_entry(self) -> (K, V) {
            self.tree.remove(self.slot).0
        }
    }
    impl<K: Debug + Ord, V: Debug> Debug for Entry<'_, K, V> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let mut shown = f.debug_tuple("Entry");
            match self {
                Vacant(entry) => shown.field(entry),
                Occupied(entry) => shown.field(entry),
            };
            shown.finish()
        }
    }
    impl<K: Debug + Ord, V> Debug for VacantEntry<'_, K, V> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("VacantEntry").field(self.key()).finish()
        }
    }
    impl<K: Debug + Ord, V: Debug> Debug for OccupiedEntry<'_, K, V> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let (key, value) = self.entry();
            f.debug_struct("OccupiedEntry").field("key", key).field("value", value).finish()
        }
    }

    #[non_exhaustive]
    #[unstable(feature = "map_try_insert")]
    pub struct OccupiedError<'a, K: 'a, V: 'a> {
        pub entry: OccupiedEntry<'a, K, V>,
        pub key: K,
        pub value: V,
    }
    impl<K: Debug + Ord, V: Debug> Debug for OccupiedError<'_, K, V> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("OccupiedError")
                .field("key", self.entry.key())
                .field("uninserted_key", &self.key)
                .field("old_value", self.entry.get())
                .field("new_value", &self.value)
                .finish()
        }
    }
    impl<K: Debug + Ord, V: Debug> fmt::Display for OccupiedError<'_, K, V> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let (new, key, old) = (&self.value, self.entry.key(), self.entry.get());
            write!(f, "failed to insert {new:?}, key {key:?} already exists with value {old:?}")
        }
    }
    impl<K: Debug + Ord, V: Debug> crate::error::Error for OccupiedError<'_, K, V> {}
}

pub mod __btree_set {
    use crate::__btree_map::{self as map, __iterators, __sized, BTreeMap};
    use crate::borrow::Borrow;
    use crate::cmp::Ordering::{self, Equal, Greater, Less};
    use crate::fmt::{self, Debug};
    use crate::iter::{FusedIterator, Peekable, TrustedLen};
    use crate::ops::{BitAnd, BitOr, BitXor, RangeBounds, Sub};

    /// The value of all entries of the map under a set.
    #[derive(Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Clone, Copy, Default)]
    pub(crate) struct SetValZST;

    #[derive(Hash, PartialEq, Eq, Ord, PartialOrd)]
    #[badc_allocator_parameter]
    pub struct BTreeSet<T> {
        map: BTreeMap<T, SetValZST>,
    }

    /// One of the sets is searched if the other one is that many times larger.
    const TIPPING_SIZE_RATIO: usize = 16;

    impl<T> BTreeSet<T> {
        pub const fn new() -> BTreeSet<T> {
            BTreeSet { map: BTreeMap::new() }
        }
        pub fn clear(&mut self) {
            self.map.clear();
        }
        pub fn iter(&self) -> Iter<'_, T> {
            Iter { iter: self.map.keys() }
        }
        #[rustc_const_unstable(feature = "const_btree_len")]
        pub const fn len(&self) -> usize {
            self.map.len()
        }
        #[rustc_const_unstable(feature = "const_btree_len")]
        pub const fn is_empty(&self) -> bool {
            self.len() == 0
        }
        pub fn range<K: ?Sized, R>(&self, range: R) -> Range<'_, T>
        where
            K: Ord,
            T: Borrow<K> + Ord,
            R: RangeBounds<K>,
        {
            Range { iter: self.map.__range(range, "BTreeSet") }
        }
        pub fn contains<Q: ?Sized>(&self, value: &Q) -> bool
        where
            T: Borrow<Q> + Ord,
            Q: Ord,
        {
            self.map.contains_key(value)
        }
        pub fn get<Q: ?Sized>(&self, value: &Q) -> Option<&T>
        where
            T: Borrow<Q> + Ord,
            Q: Ord,
        {
            self.map.get_key_value(value).map(|(value, _)| value)
        }
        pub fn first(&self) -> Option<&T>
        where
            T: Ord,
        {
            self.iter().next()
        }
        pub fn last(&self) -> Option<&T>
        where
            T: Ord,
        {
            self.iter().next_back()
        }
        pub fn pop_first(&mut self) -> Option<T>
        where
            T: Ord,
        {
            self.map.pop_first().map(|(value, _)| value)
        }
        pub fn pop_last(&mut self) -> Option<T>
        where
            T: Ord,
        {
            self.map.pop_last().map(|(value, _)| value)
        }
        pub fn insert(&mut self, value: T) -> bool
        where
            T: Ord,
        {
            self.map.insert(value, SetValZST).is_none()
        }
        pub fn replace(&mut self, value: T) -> Option<T>
        where
            T: Ord,
        {
            self.map.__replace_key(value, SetValZST)
        }
        pub fn remove<Q: ?Sized>(&mut self, value: &Q) -> bool
        where
            T: Borrow<Q> + Ord,
            Q: Ord,
        {
            self.take(value).is_some()
        }
        pub fn take<Q: ?Sized>(&mut self, value: &Q) -> Option<T>
        where
            T: Borrow<Q> + Ord,
            Q: Ord,
        {
            self.map.remove_entry(value).map(|(value, _)| value)
        }
        pub fn retain<F>(&mut self, mut f: F)
        where
            T: Ord,
            F: FnMut(&T) -> bool,
        {
            self.extract_if(.., |value| !f(value)).for_each(drop);
        }
        pub fn append(&mut self, other: &mut Self)
        where
            T: Ord,
        {
            self.map.append(&mut other.map);
        }
        pub fn split_off<Q: ?Sized + Ord>(&mut self, value: &Q) -> Self
        where
            T: Borrow<Q> + Ord,
        {
            BTreeSet { map: self.map.split_off(value) }
        }
        pub fn extract_if<F, R>(&mut self, range: R, pred: F) -> ExtractIf<'_, T, R, F>
        where
            T: Ord,
            R: RangeBounds<T>,
            F: FnMut(&T) -> bool,
        {
            ExtractIf { inner: self.map.extract_if(range, Unvalued(pred)) }
        }

        /// The first and the last value of both sets, if both have some.
        fn ends<'a>(&'a self, other: &'a BTreeSet<T>) -> Option<[&'a T; 4]>
        where
            T: Ord,
        {
            Some([self.first()?, self.last()?, other.first()?, other.last()?])
        }
        pub fn difference<'a>(&'a self, other: &'a BTreeSet<T>) -> Difference<'a, T>
        where
            T: Ord,
        {
            let (mut self_iter, other_iter) = (self.iter(), other.iter());
            let ends = self.ends(other).map(|[self_min, self_max, other_min, other_max]| {
                (self_min.cmp(other_max), self_max.cmp(other_min))
            });
            let inner = match ends {
                None | Some((Greater, _) | (_, Less)) => DifferenceInner::Iterate(self_iter),
                Some((Equal, _)) => {
                    self_iter.next();
                    DifferenceInner::Iterate(self_iter)
                }
                Some((_, Equal)) => {
                    self_iter.next_back();
                    DifferenceInner::Iterate(self_iter)
                }
                _ if self.len() <= other.len() / TIPPING_SIZE_RATIO => {
                    DifferenceInner::Search { self_iter, other_set: other }
                }
                _ => DifferenceInner::Stitch { self_iter, other_iter: other_iter.peekable() },
            };
            Difference { inner }
        }
        pub fn symmetric_difference<'a>(
            &'a self,
            other: &'a BTreeSet<T>,
        ) -> SymmetricDifference<'a, T>
        where
            T: Ord,
        {
            SymmetricDifference(MergeIterInner::new(self.iter(), other.iter()))
        }
        pub fn intersection<'a>(&'a self, other: &'a BTreeSet<T>) -> Intersection<'a, T>
        where
            T: Ord,
        {
            let Some([self_min, self_max, other_min, other_max]) = self.ends(other) else {
                return Intersection { inner: IntersectionInner::Answer(None) };
            };
            let inner = match (self_min.cmp(other_max), self_max.cmp(other_min)) {
                (Greater, _) | (_, Less) => IntersectionInner::Answer(None),
                (Equal, _) => IntersectionInner::Answer(Some(self_min)),
                (_, Equal) => IntersectionInner::Answer(Some(self_max)),
                _ if self.len() <= other.len() / TIPPING_SIZE_RATIO => {
                    IntersectionInner::Search { small_iter: self.iter(), large_set: other }
                }
                _ if other.len() <= self.len() / TIPPING_SIZE_RATIO => {
                    IntersectionInner::Search { small_iter: other.iter(), large_set: self }
                }
                _ => IntersectionInner::Stitch { a: self.iter(), b: other.iter() },
            };
            Intersection { inner }
        }
        pub fn union<'a>(&'a self, other: &'a BTreeSet<T>) -> Union<'a, T>
        where
            T: Ord,
        {
            Union(MergeIterInner::new(self.iter(), other.iter()))
        }
        pub fn is_disjoint(&self, other: &BTreeSet<T>) -> bool
        where
            T: Ord,
        {
            self.intersection(other).next().is_none()
        }
        pub fn is_superset(&self, other: &BTreeSet<T>) -> bool
        where
            T: Ord,
        {
            other.is_subset(self)
        }
        pub fn is_subset(&self, other: &BTreeSet<T>) -> bool
        where
            T: Ord,
        {
            if self.len() > other.len() {
                return false;
            }
            let Some([self_min, self_max, other_min, other_max]) = self.ends(other) else {
                return self.is_empty();
            };
            let mut rest = self.iter();
            match self_min.cmp(other_min) {
                Less => return false,
                Equal => drop(rest.next()),
                Greater => {}
            }
            match self_max.cmp(other_max) {
                Greater => return false,
                Equal => drop(rest.next_back()),
                Less => {}
            }
            if rest.len() <= other.len() / TIPPING_SIZE_RATIO {
                return rest.all(|value| other.contains(value));
            }
            // The ends of `other` were compared.
            let mut others = other.iter();
            others.next();
            others.next_back();
            rest.all(|value| others.by_ref().find_map(|other| match other.cmp(value) {
                Less => None,
                order => Some(order == Equal),
            }) == Some(true))
        }

        fn from_sorted(values: impl Iterator<Item = T>) -> Self
        where
            T: Ord,
        {
            BTreeSet { map: BTreeMap::__from_sorted(values.map(|value| (value, SetValZST))) }
        }
    }

    impl<T> Default for BTreeSet<T> {
        fn default() -> BTreeSet<T> {
            BTreeSet::new()
        }
    }
    impl<T: Clone> Clone for BTreeSet<T> {
        fn clone(&self) -> Self {
            BTreeSet { map: self.map.clone() }
        }
        fn clone_from(&mut self, source: &Self) {
            self.map.clone_from(&source.map);
        }
    }
    impl<T: Debug> Debug for BTreeSet<T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_set().entries(self.iter()).finish()
        }
    }
    impl<T: Ord> FromIterator<T> for BTreeSet<T> {
        fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> BTreeSet<T> {
            let mut values: Vec<_> = iter.into_iter().collect();
            if values.is_empty() {
                return BTreeSet::new();
            }
            values.sort();
            BTreeSet::from_sorted(values.into_iter())
        }
    }
    impl<T: Ord, const N: usize> From<[T; N]> for BTreeSet<T> {
        fn from(mut values: [T; N]) -> Self {
            if N == 0 {
                return BTreeSet::new();
            }
            values.sort();
            BTreeSet::from_sorted(values.into_iter())
        }
    }
    impl<T: Ord> Extend<T> for BTreeSet<T> {
        fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) {
            iter.into_iter().for_each(move |value| {
                self.insert(value);
            });
        }
        fn extend_one(&mut self, value: T) {
            self.insert(value);
        }
    }
    impl<'a, T: 'a + Ord + Copy> Extend<&'a T> for BTreeSet<T> {
        fn extend<I: IntoIterator<Item = &'a T>>(&mut self, iter: I) {
            self.extend(iter.into_iter().cloned());
        }
        fn extend_one(&mut self, &value: &'a T) {
            self.insert(value);
        }
    }
    macro_rules! operators {
        ($($Op:ident $op:ident $method:ident;)*) => { $(
            impl<T: Ord + Clone> $Op<&BTreeSet<T>> for &BTreeSet<T> {
                type Output = BTreeSet<T>;
                fn $op(self, rhs: &BTreeSet<T>) -> BTreeSet<T> {
                    BTreeSet::from_sorted(self.$method(rhs).cloned())
                }
            }
        )* };
    }
    operators! {
        Sub sub difference;
        BitXor bitxor symmetric_difference;
        BitAnd bitand intersection;
        BitOr bitor union;
    }

    pub struct Iter<'a, T: 'a> {
        iter: map::Keys<'a, T, SetValZST>,
    }
    #[derive(Debug)]
    #[badc_allocator_parameter]
    pub struct IntoIter<T> {
        iter: map::IntoIter<T, SetValZST>,
    }
    #[derive(Debug)]
    pub struct Range<'a, T: 'a> {
        iter: map::Range<'a, T, SetValZST>,
    }
    impl<T: Debug> Debug for Iter<'_, T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("Iter").field(&self.iter).finish()
        }
    }
    impl<T> Clone for Iter<'_, T> {
        fn clone(&self) -> Self {
            Iter { iter: self.iter.clone() }
        }
    }
    impl<T> Clone for Range<'_, T> {
        fn clone(&self) -> Self {
            Range { iter: self.iter.clone() }
        }
    }
    impl<T> Default for Iter<'_, T> {
        fn default() -> Self {
            Iter { iter: Default::default() }
        }
    }
    impl<T> Default for IntoIter<T> {
        fn default() -> Self {
            IntoIter { iter: Default::default() }
        }
    }
    impl<T> Default for Range<'_, T> {
        fn default() -> Self {
            Range { iter: Default::default() }
        }
    }
    __iterators! {
        sized len ('a, T) Iter<'a, T> => &'a T: iter |value| value;
        sized len (T) IntoIter<T> => T: iter |(value, _)| value;
        ('a, T) Range<'a, T> => &'a T: iter |(value, _)| value;
    }
    __sized! {
        (T) Iter<'_, T>: iter;
        (T) IntoIter<T>: iter;
    }
    impl<T> IntoIterator for BTreeSet<T> {
        type Item = T;
        type IntoIter = IntoIter<T>;
        fn into_iter(self) -> IntoIter<T> {
            IntoIter { iter: self.map.into_iter() }
        }
    }
    impl<'a, T> IntoIterator for &'a BTreeSet<T> {
        type Item = &'a T;
        type IntoIter = Iter<'a, T>;
        fn into_iter(self) -> Iter<'a, T> {
            self.iter()
        }
    }

    /// A predicate on values as one on the entries of the map.
    struct Unvalued<F>(F);
    impl<T, F: FnMut(&T) -> bool> FnOnce<(&T, &mut SetValZST)> for Unvalued<F> {
        type Output = bool;
        extern "rust-call" fn call_once(mut self, (value, _): (&T, &mut SetValZST)) -> bool {
            (self.0)(value)
        }
    }
    impl<T, F: FnMut(&T) -> bool> FnMut<(&T, &mut SetValZST)> for Unvalued<F> {
        extern "rust-call" fn call_mut(&mut self, (value, _): (&T, &mut SetValZST)) -> bool {
            (self.0)(value)
        }
    }

    #[must_use = "iterators are lazy and do nothing unless consumed"]
    pub struct ExtractIf<'a, T, R, F> {
        inner: map::ExtractIf<'a, T, SetValZST, R, Unvalued<F>>,
    }
    impl<T, R, F> Iterator for ExtractIf<'_, T, R, F>
    where
        T: PartialOrd,
        R: RangeBounds<T>,
        F: FnMut(&T) -> bool,
    {
        type Item = T;
        fn next(&mut self) -> Option<T> {
            self.inner.next().map(|(value, _)| value)
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            self.inner.size_hint()
        }
    }
    impl<T, R, F> FusedIterator for ExtractIf<'_, T, R, F>
    where
        T: PartialOrd,
        R: RangeBounds<T>,
        F: FnMut(&T) -> bool,
    {
    }
    impl<T: Debug, R, F> Debug for ExtractIf<'_, T, R, F> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let peek = self.inner.__peek().map(|(value, _)| value);
            f.debug_struct("ExtractIf").field("peek", &peek).finish_non_exhaustive()
        }
    }

    /// Goes through two iterators in order together.
    struct MergeIterInner<I: Iterator> {
        a: I,
        b: I,
        peeked: Option<Peeked<I>>,
    }
    #[derive(Clone, Debug)]
    enum Peeked<I: Iterator> {
        A(I::Item),
        B(I::Item),
    }
    impl<I: Iterator> MergeIterInner<I> {
        fn new(a: I, b: I) -> Self {
            MergeIterInner { a, b, peeked: None }
        }
        /// The smaller one of the next items, or both if they are equal.
        fn nexts(&mut self) -> (Option<I::Item>, Option<I::Item>)
        where
            I::Item: Ord,
        {
            let (mut a, mut b) = match self.peeked.take() {
                Some(Peeked::A(a)) => (Some(a), self.b.next()),
                Some(Peeked::B(b)) => (self.a.next(), Some(b)),
                None => (self.a.next(), self.b.next()),
            };
            if let (Some(next_a), Some(next_b)) = (&a, &b) {
                match next_a.cmp(next_b) {
                    Less => self.peeked = b.take().map(Peeked::B),
                    Greater => self.peeked = a.take().map(Peeked::A),
                    Equal => {}
                }
            }
            (a, b)
        }
        fn lens(&self) -> (usize, usize)
        where
            I: ExactSizeIterator,
        {
            match self.peeked {
                Some(Peeked::A(_)) => (1 + self.a.len(), self.b.len()),
                Some(Peeked::B(_)) => (self.a.len(), 1 + self.b.len()),
                None => (self.a.len(), self.b.len()),
            }
        }
    }
    impl<I: Iterator + Clone> Clone for MergeIterInner<I>
    where
        I::Item: Clone,
    {
        fn clone(&self) -> Self {
            MergeIterInner { a: self.a.clone(), b: self.b.clone(), peeked: self.peeked.clone() }
        }
    }
    impl<I: Iterator + Debug> Debug for MergeIterInner<I>
    where
        I::Item: Debug,
    {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let mut shown = f.debug_tuple("MergeIterInner");
            shown.field(&self.a).field(&self.b).field(&self.peeked).finish()
        }
    }

    #[must_use = "this returns the difference as an iterator, without modifying either input set"]
    pub struct Difference<'a, T: 'a> {
        inner: DifferenceInner<'a, T>,
    }
    enum DifferenceInner<'a, T: 'a> {
        /// Goes through both sets.
        Stitch { self_iter: Iter<'a, T>, other_iter: Peekable<Iter<'a, T>> },
        /// Searches the other one, which is much larger.
        Search { self_iter: Iter<'a, T>, other_set: &'a BTreeSet<T> },
        /// The sets have no other values in common.
        Iterate(Iter<'a, T>),
    }
    #[must_use = "this returns the intersection as an iterator, without modifying either input set"]
    pub struct Intersection<'a, T: 'a> {
        inner: IntersectionInner<'a, T>,
    }
    enum IntersectionInner<'a, T: 'a> {
        Stitch { a: Iter<'a, T>, b: Iter<'a, T> },
        Search { small_iter: Iter<'a, T>, large_set: &'a BTreeSet<T> },
        /// The only value that can be in both sets.
        Answer(Option<&'a T>),
    }
    #[must_use = "this returns the difference as an iterator, without modifying either input set"]
    pub struct SymmetricDifference<'a, T: 'a>(MergeIterInner<Iter<'a, T>>);
    #[must_use = "this returns the union as an iterator, without modifying either input set"]
    pub struct Union<'a, T: 'a>(MergeIterInner<Iter<'a, T>>);

    impl<T> Clone for Difference<'_, T> {
        fn clone(&self) -> Self {
            let inner = match &self.inner {
                DifferenceInner::Stitch { self_iter, other_iter } => DifferenceInner::Stitch {
                    self_iter: self_iter.clone(),
                    other_iter: other_iter.clone(),
                },
                DifferenceInner::Search { self_iter, other_set } => {
                    DifferenceInner::Search { self_iter: self_iter.clone(), other_set }
                }
                DifferenceInner::Iterate(iter) => DifferenceInner::Iterate(iter.clone()),
            };
            Difference { inner }
        }
    }
    impl<T> Clone for Intersection<'_, T> {
        fn clone(&self) -> Self {
            let inner = match &self.inner {
                IntersectionInner::Stitch { a, b } => {
                    IntersectionInner::Stitch { a: a.clone(), b: b.clone() }
                }
                IntersectionInner::Search { small_iter, large_set } => {
                    IntersectionInner::Search { small_iter: small_iter.clone(), large_set }
                }
                IntersectionInner::Answer(answer) => IntersectionInner::Answer(*answer),
            };
            Intersection { inner }
        }
    }
    impl<T> Clone for SymmetricDifference<'_, T> {
        fn clone(&self) -> Self {
            SymmetricDifference(self.0.clone())
        }
    }
    impl<T> Clone for Union<'_, T> {
        fn clone(&self) -> Self {
            Union(self.0.clone())
        }
    }

    impl<T: Debug> Debug for DifferenceInner<'_, T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let (name, self_iter, other): (_, _, &dyn Debug) = match self {
                DifferenceInner::Stitch { self_iter, other_iter } => {
                    ("Stitch", self_iter, other_iter)
                }
                DifferenceInner::Search { self_iter, other_set } => {
                    ("Search", self_iter, other_set)
                }
                DifferenceInner::Iterate(iter) => {
                    return f.debug_tuple("Iterate").field(iter).finish();
                }
            };
            f.debug_struct(name).field("self_iter", self_iter).field("other_iter", other).finish()
        }
    }
    impl<T: Debug> Debug for IntersectionInner<'_, T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                IntersectionInner::Stitch { a, b } => {
                    f.debug_struct("Stitch").field("a", a).field("b", b).finish()
                }
                IntersectionInner::Search { small_iter, large_set } => f
                    .debug_struct("Search")
                    .field("small_iter", small_iter)
                    .field("large_set", large_set)
                    .finish(),
                IntersectionInner::Answer(answer) => {
                    f.debug_tuple("Answer").field(answer).finish()
                }
            }
        }
    }
    impl<T: Debug> Debug for Difference<'_, T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("Difference").field(&self.inner).finish()
        }
    }
    impl<T: Debug> Debug for Intersection<'_, T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("Intersection").field(&self.inner).finish()
        }
    }
    impl<T: Debug> Debug for SymmetricDifference<'_, T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("SymmetricDifference").field(&self.0).finish()
        }
    }
    impl<T: Debug> Debug for Union<'_, T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("Union").field(&self.0).finish()
        }
    }

    impl<'a, T: Ord> Iterator for Difference<'a, T> {
        type Item = &'a T;
        fn next(&mut self) -> Option<&'a T> {
            match &mut self.inner {
                DifferenceInner::Stitch { self_iter, other_iter } => {
                    let mut value = self_iter.next()?;
                    loop {
                        match other_iter.peek().map_or(Less, |other| value.cmp(other)) {
                            Less => return Some(value),
                            Equal => {
                                value = self_iter.next()?;
                                other_iter.next();
                            }
                            Greater => drop(other_iter.next()),
                        }
                    }
                }
                DifferenceInner::Search { self_iter, other_set } => {
                    self_iter.find(|value| !other_set.contains(value))
                }
                DifferenceInner::Iterate(iter) => iter.next(),
            }
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            let (len, other_len) = match &self.inner {
                DifferenceInner::Stitch { self_iter, other_iter } => {
                    (self_iter.len(), other_iter.len())
                }
                DifferenceInner::Search { self_iter, other_set } => {
                    (self_iter.len(), other_set.len())
                }
                DifferenceInner::Iterate(iter) => (iter.len(), 0),
            };
            (len.saturating_sub(other_len), Some(len))
        }
        fn min(mut self) -> Option<&'a T> {
            self.next()
        }
    }
    impl<'a, T: Ord> Iterator for Intersection<'a, T> {
        type Item = &'a T;
        fn next(&mut self) -> Option<&'a T> {
            match &mut self.inner {
                IntersectionInner::Stitch { a, b } => {
                    let (mut next_a, mut next_b) = (a.next()?, b.next()?);
                    loop {
                        match next_a.cmp(next_b) {
                            Less => next_a = a.next()?,
                            Greater => next_b = b.next()?,
                            Equal => return Some(next_a),
                        }
                    }
                }
                IntersectionInner::Search { small_iter, large_set } => {
                    small_iter.find(|value| large_set.contains(value))
                }
                IntersectionInner::Answer(answer) => answer.take(),
            }
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            match &self.inner {
                IntersectionInner::Stitch { a, b } => (0, Some(a.len().min(b.len()))),
                IntersectionInner::Search { small_iter, .. } => (0, Some(small_iter.len())),
                IntersectionInner::Answer(answer) => {
                    let len = usize::from(answer.is_some());
                    (len, Some(len))
                }
            }
        }
        fn min(mut self) -> Option<&'a T> {
            self.next()
        }
    }
    impl<'a, T: Ord> Iterator for SymmetricDifference<'a, T> {
        type Item = &'a T;
        fn next(&mut self) -> Option<&'a T> {
            loop {
                let (a, b) = self.0.nexts();
                if a.is_none() || b.is_none() {
                    return a.or(b);
                }
            }
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            let (a, b) = self.0.lens();
            (0, Some(a + b))
        }
        fn min(mut self) -> Option<&'a T> {
            self.next()
        }
    }
    impl<'a, T: Ord> Iterator for Union<'a, T> {
        type Item = &'a T;
        fn next(&mut self) -> Option<&'a T> {
            let (a, b) = self.0.nexts();
            a.or(b)
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            let (a, b) = self.0.lens();
            (a.max(b), Some(a + b))
        }
        fn min(mut self) -> Option<&'a T> {
            self.next()
        }
    }
    impl<T: Ord> FusedIterator for Difference<'_, T> {}
    impl<T: Ord> FusedIterator for Intersection<'_, T> {}
    impl<T: Ord> FusedIterator for SymmetricDifference<'_, T> {}
    impl<T: Ord> FusedIterator for Union<'_, T> {}
}
