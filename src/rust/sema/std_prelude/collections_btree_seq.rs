    #[cfg(badc_next)]
    pub mod btree_map {
        pub use crate::__btree_map::*;
    }
    #[cfg(badc_next)]
    pub mod btree_set {
        pub use crate::__btree_set::*;
    }

    #[cfg(not(badc_next))]
    pub mod btree_map {
        use crate::borrow::Borrow;
        use crate::cmp::{Eq, Ord, Ordering, PartialEq, PartialOrd};
        use crate::option::Option;
        use crate::result::Result;
        use crate::vec::Vec;

        pub type IntoIter<K, V> = crate::vec::VecIntoIter<(K, V)>;

        const BTREE_B: usize = 16;
        const BTREE_MIN_KEYS: usize = 15;
        const BTREE_MAX_KEYS: usize = 31;
        const BTREE_MAX_DEPTH: usize = 8;

        pub struct BTreeNode<K, V> {
            entries: Vec<(K, V)>,
            children: Vec<*mut BTreeNode<K, V>>,
        }

        fn new_node<K, V>() -> *mut BTreeNode<K, V> {
            crate::boxed::Box::into_raw(crate::boxed::Box::new(BTreeNode {
                entries: Vec::new(),
                children: Vec::new(),
            }))
        }

        unsafe fn drop_node<K, V>(node: *mut BTreeNode<K, V>) {
            if (node as usize) == 0 {
                return;
            }
            unsafe {
                let mut boxed = crate::boxed::Box::from_raw(node);
                let mut i: usize = 0;
                while i < boxed.children.len() {
                    drop_node(boxed.children[i]);
                    i += 1;
                }
                boxed.children.clear();
            }
        }

        unsafe fn clone_node<K: crate::clone::Clone, V: crate::clone::Clone>(
            node: *mut BTreeNode<K, V>,
        ) -> *mut BTreeNode<K, V> {
            if (node as usize) == 0 {
                return 0 as *mut BTreeNode<K, V>;
            }
            unsafe {
                let entries = (*node).entries.clone();
                let nc = (*node).children.len();
                let mut children: Vec<*mut BTreeNode<K, V>> = Vec::with_capacity(nc);
                let mut i: usize = 0;
                while i < nc {
                    children.push(clone_node((*node).children[i]));
                    i += 1;
                }
                crate::boxed::Box::into_raw(crate::boxed::Box::new(BTreeNode {
                    entries,
                    children,
                }))
            }
        }

        unsafe fn flatten_node<K, V>(node: *mut BTreeNode<K, V>, out: &mut Vec<(K, V)>) {
            if (node as usize) == 0 {
                return;
            }
            unsafe {
                let mut boxed = crate::boxed::Box::from_raw(node);
                let mut entries = Vec::new();
                crate::mem::swap(&mut boxed.entries, &mut entries);
                let mut children = Vec::new();
                crate::mem::swap(&mut boxed.children, &mut children);
                if children.is_empty() {
                    out.append(&mut entries);
                } else {
                    let mut it = entries.into_iter();
                    let mut i: usize = 0;
                    while let Option::Some(kv) = it.next() {
                        flatten_node(children[i], out);
                        out.push(kv);
                        i += 1;
                    }
                    flatten_node(children[i], out);
                }
            }
        }

        unsafe fn merge_children<K, V>(parent: *mut BTreeNode<K, V>, idx: usize) {
            unsafe {
                let sep = (*parent).entries.remove(idx);
                let right = (*parent).children.remove(idx + 1);
                let left = (*parent).children[idx];
                let mut right_box = crate::boxed::Box::from_raw(right);
                (*left).entries.push(sep);
                (*left).entries.append(&mut right_box.entries);
                (*left).children.append(&mut right_box.children);
            }
        }

        fn build_from_sorted<K, V>(items: Vec<(K, V)>) -> BTreeMap<K, V> {
            let total = items.len();
            if total == 0 {
                return BTreeMap::new();
            }
            if total <= BTREE_MAX_KEYS {
                let root = crate::boxed::Box::into_raw(crate::boxed::Box::new(BTreeNode {
                    entries: items,
                    children: Vec::new(),
                }));
                return BTreeMap { root, len: total };
            }
            let mut nodes: Vec<*mut BTreeNode<K, V>> = Vec::new();
            let mut seps: Vec<(K, V)> = Vec::new();
            let mut cur_entries: Vec<(K, V)> = Vec::with_capacity(BTREE_B);
            let mut rem = total;
            let mut it = items.into_iter();
            while let Option::Some(kv) = it.next() {
                rem -= 1;
                if cur_entries.len() == BTREE_B && rem >= BTREE_MIN_KEYS {
                    nodes.push(crate::boxed::Box::into_raw(crate::boxed::Box::new(BTreeNode {
                        entries: cur_entries,
                        children: Vec::new(),
                    })));
                    seps.push(kv);
                    cur_entries = Vec::with_capacity(BTREE_B);
                } else {
                    cur_entries.push(kv);
                }
            }
            nodes.push(crate::boxed::Box::into_raw(crate::boxed::Box::new(BTreeNode {
                entries: cur_entries,
                children: Vec::new(),
            })));
            while nodes.len() > 1 {
                let mut next_nodes: Vec<*mut BTreeNode<K, V>> = Vec::new();
                let mut next_seps: Vec<(K, V)> = Vec::new();
                let mut cur_e: Vec<(K, V)> = Vec::with_capacity(BTREE_B);
                let mut cur_c: Vec<*mut BTreeNode<K, V>> = Vec::with_capacity(BTREE_B + 1);
                let mut rem_s = seps.len();
                let mut sit = seps.into_iter();
                let mut ni: usize = 0;
                cur_c.push(nodes[ni]);
                ni += 1;
                while let Option::Some(s) = sit.next() {
                    rem_s -= 1;
                    if cur_e.len() == BTREE_B && rem_s >= BTREE_MIN_KEYS {
                        next_nodes.push(crate::boxed::Box::into_raw(crate::boxed::Box::new(
                            BTreeNode {
                                entries: cur_e,
                                children: cur_c,
                            },
                        )));
                        next_seps.push(s);
                        cur_e = Vec::with_capacity(BTREE_B);
                        cur_c = Vec::with_capacity(BTREE_B + 1);
                        cur_c.push(nodes[ni]);
                        ni += 1;
                    } else {
                        cur_e.push(s);
                        cur_c.push(nodes[ni]);
                        ni += 1;
                    }
                }
                next_nodes.push(crate::boxed::Box::into_raw(crate::boxed::Box::new(BTreeNode {
                    entries: cur_e,
                    children: cur_c,
                })));
                nodes = next_nodes;
                seps = next_seps;
            }
            BTreeMap {
                root: nodes[0],
                len: total,
            }
        }

        impl<K: Ord, V> BTreeNode<K, V> {
            #[inline]
            fn search<Q: Ord>(&self, key: &Q) -> Result<usize, usize>
            where
                K: Borrow<Q>,
            {
                let mut lo: usize = 0;
                let mut hi: usize = self.entries.len();
                let ptr = self.entries.as_ptr();
                while lo < hi {
                    let mid = lo + ((hi - lo) >> 1);
                    let entry_k = unsafe { &(*ptr.add(mid)).0 };
                    match <Q as crate::cmp::Ord>::cmp(<K as Borrow<Q>>::borrow(entry_k), key) {
                        Ordering::Less => lo = mid + 1,
                        Ordering::Greater => hi = mid,
                        Ordering::Equal => return Result::Ok(mid),
                    }
                }
                Result::Err(lo)
            }
        }

        pub struct BTreeMap<K, V> {
            root: *mut BTreeNode<K, V>,
            len: usize,
        }

        impl<K, V> crate::ops::Drop for BTreeMap<K, V> {
            fn drop(&mut self) {
                unsafe {
                    drop_node(self.root);
                }
                self.root = 0 as *mut BTreeNode<K, V>;
                self.len = 0;
            }
        }

        impl<K, V> BTreeMap<K, V> {
            pub const fn new() -> BTreeMap<K, V> {
                BTreeMap {
                    root: 0 as *mut BTreeNode<K, V>,
                    len: 0,
                }
            }
            #[inline]
            pub const fn len(&self) -> usize {
                self.len
            }
            #[inline]
            pub const fn is_empty(&self) -> bool {
                self.len == 0
            }
            pub fn clear(&mut self) {
                unsafe {
                    drop_node(self.root);
                }
                self.root = 0 as *mut BTreeNode<K, V>;
                self.len = 0;
            }
            pub fn first_key_value(&self) -> Option<(&K, &V)> {
                let mut cur = self.root;
                if (cur as usize) == 0 {
                    return Option::None;
                }
                unsafe {
                    while !(*cur).children.is_empty() {
                        cur = (*cur).children[0];
                    }
                    Option::Some((&(*cur).entries[0].0, &(*cur).entries[0].1))
                }
            }
            pub fn last_key_value(&self) -> Option<(&K, &V)> {
                let mut cur = self.root;
                if (cur as usize) == 0 {
                    return Option::None;
                }
                unsafe {
                    while !(*cur).children.is_empty() {
                        let last_c = (*cur).entries.len();
                        cur = (*cur).children[last_c];
                    }
                    let last = (*cur).entries.len() - 1;
                    Option::Some((&(*cur).entries[last].0, &(*cur).entries[last].1))
                }
            }

            unsafe fn insert_at_path_loc(
                &mut self,
                path: [(*mut BTreeNode<K, V>, usize); BTREE_MAX_DEPTH],
                depth: usize,
                key: K,
                value: V,
            ) -> (*mut BTreeNode<K, V>, usize) {
                unsafe {
                    if (self.root as usize) == 0 {
                        let r = new_node::<K, V>();
                        (*r).entries.push((key, value));
                        self.root = r;
                        self.len = 1;
                        return (r, 0);
                    }
                    let mut lvl = depth - 1;
                    let leaf = path[lvl].0;
                    let pos = path[lvl].1;
                    (*leaf).entries.insert(pos, (key, value));
                    self.len += 1;
                    let mut ret_node = leaf;
                    let mut ret_idx = pos;
                    let mut cur = leaf;
                    while (*cur).entries.len() > BTREE_MAX_KEYS {
                        let right = new_node::<K, V>();
                        (*right).entries = (*cur).entries.split_off(BTREE_B);
                        let median = (*cur).entries.pop().unwrap();
                        if !(*cur).children.is_empty() {
                            (*right).children = (*cur).children.split_off(BTREE_B);
                        }
                        if lvl == 0 {
                            let new_root = new_node::<K, V>();
                            (*new_root).entries.push(median);
                            (*new_root).children.push(cur);
                            (*new_root).children.push(right);
                            self.root = new_root;
                            if (ret_node as usize) == (cur as usize) {
                                if ret_idx == BTREE_MIN_KEYS {
                                    ret_node = new_root;
                                    ret_idx = 0;
                                } else if ret_idx > BTREE_MIN_KEYS {
                                    ret_node = right;
                                    ret_idx -= BTREE_B;
                                }
                            }
                            break;
                        } else {
                            lvl -= 1;
                            let parent = path[lvl].0;
                            let p_idx = path[lvl].1;
                            (*parent).entries.insert(p_idx, median);
                            (*parent).children.insert(p_idx + 1, right);
                            if (ret_node as usize) == (cur as usize) {
                                if ret_idx == BTREE_MIN_KEYS {
                                    ret_node = parent;
                                    ret_idx = p_idx;
                                } else if ret_idx > BTREE_MIN_KEYS {
                                    ret_node = right;
                                    ret_idx -= BTREE_B;
                                }
                            }
                            cur = parent;
                        }
                    }
                    (ret_node, ret_idx)
                }
            }

            unsafe fn insert_at_path(
                &mut self,
                path: [(*mut BTreeNode<K, V>, usize); BTREE_MAX_DEPTH],
                depth: usize,
                key: K,
                value: V,
            ) -> &mut V {
                unsafe {
                    let (ret_node, ret_idx) = self.insert_at_path_loc(path, depth, key, value);
                    &mut (*ret_node).entries[ret_idx].1
                }
            }

            unsafe fn remove_at_path(
                &mut self,
                mut path: [(*mut BTreeNode<K, V>, usize); BTREE_MAX_DEPTH],
                mut depth: usize,
            ) -> (K, V) {
                unsafe {
                    let target = path[depth - 1].0;
                    let target_idx = path[depth - 1].1;
                    let removed: (K, V);
                    if !(*target).children.is_empty() {
                        let mut cur = (*target).children[target_idx];
                        while !(*cur).children.is_empty() {
                            let last_c = (*cur).entries.len();
                            path[depth] = (cur, last_c);
                            depth += 1;
                            cur = (*cur).children[last_c];
                        }
                        let pred = (*cur).entries.pop().unwrap();
                        removed = crate::mem::replace(&mut (*target).entries[target_idx], pred);
                    } else {
                        removed = (*target).entries.remove(target_idx);
                        depth -= 1;
                    }
                    let mut lvl = depth;
                    while lvl > 0 {
                        lvl -= 1;
                        let parent = path[lvl].0;
                        let cidx = path[lvl].1;
                        let child = (*parent).children[cidx];
                        if (*child).entries.len() >= BTREE_MIN_KEYS {
                            break;
                        }
                        if cidx > 0 && (*(*parent).children[cidx - 1]).entries.len() > BTREE_MIN_KEYS {
                            let left = (*parent).children[cidx - 1];
                            let sep = crate::mem::replace(
                                &mut (*parent).entries[cidx - 1],
                                (*left).entries.pop().unwrap(),
                            );
                            (*child).entries.insert(0, sep);
                            if !(*left).children.is_empty() {
                                (*child).children.insert(0, (*left).children.pop().unwrap());
                            }
                            break;
                        } else if cidx + 1 < (*parent).children.len()
                            && (*(*parent).children[cidx + 1]).entries.len() > BTREE_MIN_KEYS
                        {
                            let right = (*parent).children[cidx + 1];
                            let sep = crate::mem::replace(
                                &mut (*parent).entries[cidx],
                                (*right).entries.remove(0),
                            );
                            (*child).entries.push(sep);
                            if !(*right).children.is_empty() {
                                (*child).children.push((*right).children.remove(0));
                            }
                            break;
                        } else if cidx + 1 < (*parent).children.len() {
                            merge_children(parent, cidx);
                        } else {
                            merge_children(parent, cidx - 1);
                        }
                    }
                    if (*self.root).entries.is_empty() {
                        let old_root = self.root;
                        if (*old_root).children.is_empty() {
                            self.root = 0 as *mut BTreeNode<K, V>;
                        } else {
                            self.root = (*old_root).children.remove(0);
                        }
                        let _ = crate::boxed::Box::from_raw(old_root);
                    }
                    self.len -= 1;
                    removed
                }
            }

            pub fn pop_first(&mut self) -> Option<(K, V)> {
                let mut cur = self.root;
                if (cur as usize) == 0 {
                    return Option::None;
                }
                let mut path: [(*mut BTreeNode<K, V>, usize); BTREE_MAX_DEPTH] =
                    [(0 as *mut BTreeNode<K, V>, 0usize); BTREE_MAX_DEPTH];
                let mut depth: usize = 0;
                unsafe {
                    while !(*cur).children.is_empty() {
                        path[depth] = (cur, 0);
                        depth += 1;
                        cur = (*cur).children[0];
                    }
                    path[depth] = (cur, 0);
                    depth += 1;
                    Option::Some(self.remove_at_path(path, depth))
                }
            }

            pub fn pop_last(&mut self) -> Option<(K, V)> {
                let mut cur = self.root;
                if (cur as usize) == 0 {
                    return Option::None;
                }
                let mut path: [(*mut BTreeNode<K, V>, usize); BTREE_MAX_DEPTH] =
                    [(0 as *mut BTreeNode<K, V>, 0usize); BTREE_MAX_DEPTH];
                let mut depth: usize = 0;
                unsafe {
                    while !(*cur).children.is_empty() {
                        let last_c = (*cur).entries.len();
                        path[depth] = (cur, last_c);
                        depth += 1;
                        cur = (*cur).children[last_c];
                    }
                    let last = (*cur).entries.len() - 1;
                    path[depth] = (cur, last);
                    depth += 1;
                    Option::Some(self.remove_at_path(path, depth))
                }
            }

            pub fn retain<F: FnMut(&K, &mut V) -> bool>(&mut self, mut f: F) {
                if self.len == 0 {
                    return;
                }
                let root = self.root;
                let cap = self.len;
                self.root = 0 as *mut BTreeNode<K, V>;
                self.len = 0;
                let mut all: Vec<(K, V)> = Vec::with_capacity(cap);
                unsafe {
                    flatten_node(root, &mut all);
                }
                all.retain_mut(|kv| f(&kv.0, &mut kv.1));
                let rebuilt = build_from_sorted(all);
                self.root = rebuilt.root;
                self.len = rebuilt.len;
                crate::mem::forget(rebuilt);
            }

            fn into_sorted_vec(mut self) -> Vec<(K, V)> {
                let root = self.root;
                let cap = self.len;
                self.root = 0 as *mut BTreeNode<K, V>;
                self.len = 0;
                let mut out: Vec<(K, V)> = Vec::with_capacity(cap);
                unsafe {
                    flatten_node(root, &mut out);
                }
                out
            }

            pub fn iter(&self) -> Iter<K, V> {
                Iter::new_full(self.root, self.len)
            }
            pub fn iter_mut(&mut self) -> IterMut<K, V> {
                IterMut {
                    inner: Iter::new_full(self.root, self.len),
                }
            }
            pub fn keys(&self) -> Keys<K, V> {
                Keys {
                    inner: self.iter(),
                }
            }
            pub fn values(&self) -> Values<K, V> {
                Values {
                    inner: self.iter(),
                }
            }
            pub fn values_mut(&mut self) -> ValuesMut<K, V> {
                ValuesMut {
                    inner: self.iter_mut(),
                }
            }
            pub fn into_keys(self) -> IntoKeys<K, V> {
                IntoKeys {
                    inner: self.into_sorted_vec().into_iter(),
                }
            }
            pub fn into_values(self) -> IntoValues<K, V> {
                IntoValues {
                    inner: self.into_sorted_vec().into_iter(),
                }
            }
        }

        owned_parts!(IntoKeys<K, V>, (K, V), (k, _) => k: K);
        owned_parts_back!(IntoKeys<K, V>, (k, _) => k: K);
        owned_parts!(IntoValues<K, V>, (K, V), (_, v) => v: V);
        owned_parts_back!(IntoValues<K, V>, (_, v) => v: V);

        pub struct Iter<K, V> {
            root: *mut BTreeNode<K, V>,
            front: [(*mut BTreeNode<K, V>, usize); BTREE_MAX_DEPTH],
            fdepth: u8,
            back: [(*mut BTreeNode<K, V>, usize); BTREE_MAX_DEPTH],
            bdepth: u8,
            len: usize,
        }

        impl<K, V> Iter<K, V> {
            fn empty() -> Iter<K, V> {
                Iter {
                    root: 0 as *mut BTreeNode<K, V>,
                    front: [(0 as *mut BTreeNode<K, V>, 0usize); BTREE_MAX_DEPTH],
                    fdepth: 0,
                    back: [(0 as *mut BTreeNode<K, V>, 0usize); BTREE_MAX_DEPTH],
                    bdepth: 0,
                    len: 0,
                }
            }

            fn new_full(root: *mut BTreeNode<K, V>, len: usize) -> Iter<K, V> {
                let mut it = Iter::empty();
                if (root as usize) == 0 {
                    return it;
                }
                it.root = root;
                it.len = len;
                unsafe {
                    let mut cur = root;
                    while !(*cur).children.is_empty() {
                        it.front[it.fdepth as usize] = (cur, 0);
                        it.fdepth += 1;
                        cur = (*cur).children[0];
                    }
                    it.front[it.fdepth as usize] = (cur, 0);
                    it.fdepth += 1;
                }
                it
            }

            #[inline]
            fn next_ptr(&mut self) -> Option<*mut (K, V)> {
                if self.fdepth == 0 {
                    return Option::None;
                }
                unsafe {
                    let top = (self.fdepth - 1) as usize;
                    let (n, i) = self.front[top];
                    let elem_ptr = (*n).entries.as_mut_ptr().add(i);
                    if self.bdepth > 0 {
                        let btop = (self.bdepth - 1) as usize;
                        if (n as usize) == (self.back[btop].0 as usize) && i == self.back[btop].1 {
                            self.fdepth = 0;
                            self.bdepth = 0;
                            if self.len > 0 {
                                self.len -= 1;
                            }
                            return Option::Some(elem_ptr);
                        }
                    }
                    if !(*n).children.is_empty() {
                        self.front[top].1 = i + 1;
                        let mut cur = *(*n).children.as_ptr().add(i + 1);
                        while !(*cur).children.is_empty() {
                            self.front[self.fdepth as usize] = (cur, 0);
                            self.fdepth += 1;
                            cur = *(*cur).children.as_ptr();
                        }
                        self.front[self.fdepth as usize] = (cur, 0);
                        self.fdepth += 1;
                    } else if i + 1 < (*n).entries.len() {
                        self.front[top].1 = i + 1;
                    } else {
                        self.fdepth -= 1;
                        while self.fdepth > 0 {
                            let pt = (self.fdepth - 1) as usize;
                            if self.front[pt].1 < (*self.front[pt].0).entries.len() {
                                break;
                            }
                            self.fdepth -= 1;
                        }
                    }
                    if self.len > 0 {
                        self.len -= 1;
                    }
                    Option::Some(elem_ptr)
                }
            }

            #[inline]
            fn next_back_ptr(&mut self) -> Option<*mut (K, V)> {
                if self.fdepth == 0 {
                    return Option::None;
                }
                unsafe {
                    if self.bdepth == 0 {
                        let mut rcur = self.root;
                        if (rcur as usize) == 0 {
                            self.fdepth = 0;
                            return Option::None;
                        }
                        while !(*rcur).children.is_empty() {
                            let last_c = (*rcur).entries.len();
                            self.back[self.bdepth as usize] = (rcur, last_c);
                            self.bdepth += 1;
                            rcur = *(*rcur).children.as_ptr().add(last_c);
                        }
                        self.back[self.bdepth as usize] = (rcur, (*rcur).entries.len() - 1);
                        self.bdepth += 1;
                    }
                    let btop = (self.bdepth - 1) as usize;
                    let (n, i) = self.back[btop];
                    let elem_ptr = (*n).entries.as_mut_ptr().add(i);
                    let ftop = (self.fdepth - 1) as usize;
                    if (n as usize) == (self.front[ftop].0 as usize) && i == self.front[ftop].1 {
                        self.fdepth = 0;
                        self.bdepth = 0;
                        if self.len > 0 {
                            self.len -= 1;
                        }
                        return Option::Some(elem_ptr);
                    }
                    if !(*n).children.is_empty() {
                        let mut cur = *(*n).children.as_ptr().add(i);
                        while !(*cur).children.is_empty() {
                            let last_c = (*cur).entries.len();
                            self.back[self.bdepth as usize] = (cur, last_c);
                            self.bdepth += 1;
                            cur = *(*cur).children.as_ptr().add(last_c);
                        }
                        self.back[self.bdepth as usize] = (cur, (*cur).entries.len() - 1);
                        self.bdepth += 1;
                    } else if i > 0 {
                        self.back[btop].1 = i - 1;
                    } else {
                        self.bdepth -= 1;
                        while self.bdepth > 0 {
                            let pt = (self.bdepth - 1) as usize;
                            if self.back[pt].1 > 0 {
                                self.back[pt].1 -= 1;
                                break;
                            }
                            self.bdepth -= 1;
                        }
                    }
                    if self.len > 0 {
                        self.len -= 1;
                    }
                    Option::Some(elem_ptr)
                }
            }
        }

        impl<K, V> crate::clone::Clone for Iter<K, V> {
            fn clone(&self) -> Iter<K, V> {
                Iter {
                    root: self.root,
                    front: self.front,
                    fdepth: self.fdepth,
                    back: self.back,
                    bdepth: self.bdepth,
                    len: self.len,
                }
            }
        }
        impl<K, V> crate::iter::Iterator for Iter<K, V> {
            type Item = (&K, &V);
            #[inline]
            fn next(&mut self) -> Option<(&K, &V)> {
                match self.next_ptr() {
                    Option::Some(p) => unsafe { Option::Some((&(*p).0, &(*p).1)) },
                    Option::None => Option::None,
                }
            }
            #[inline]
            fn size_hint(&self) -> (usize, Option<usize>) {
                (self.len, Option::Some(self.len))
            }
        }
        impl<K, V> crate::iter::ExactSizeIterator for Iter<K, V> {
            #[inline]
            fn len(&self) -> usize {
                self.len
            }
        }
        impl<K, V> crate::iter::DoubleEndedIterator for Iter<K, V> {
            #[inline]
            fn next_back(&mut self) -> Option<(&K, &V)> {
                match self.next_back_ptr() {
                    Option::Some(p) => unsafe { Option::Some((&(*p).0, &(*p).1)) },
                    Option::None => Option::None,
                }
            }
        }

        pub struct IterMut<K, V> {
            inner: Iter<K, V>,
        }
        impl<K, V> crate::iter::Iterator for IterMut<K, V> {
            type Item = (&K, &mut V);
            #[inline]
            fn next(&mut self) -> Option<(&K, &mut V)> {
                match self.inner.next_ptr() {
                    Option::Some(p) => unsafe { Option::Some((&(*p).0, &mut (*p).1)) },
                    Option::None => Option::None,
                }
            }
            #[inline]
            fn size_hint(&self) -> (usize, Option<usize>) {
                self.inner.size_hint()
            }
        }
        impl<K, V> crate::iter::ExactSizeIterator for IterMut<K, V> {
            #[inline]
            fn len(&self) -> usize {
                self.inner.len
            }
        }
        impl<K, V> crate::iter::DoubleEndedIterator for IterMut<K, V> {
            #[inline]
            fn next_back(&mut self) -> Option<(&K, &mut V)> {
                match self.inner.next_back_ptr() {
                    Option::Some(p) => unsafe { Option::Some((&(*p).0, &mut (*p).1)) },
                    Option::None => Option::None,
                }
            }
        }

        pub struct Keys<K, V> {
            inner: Iter<K, V>,
        }
        impl<K, V> crate::clone::Clone for Keys<K, V> {
            fn clone(&self) -> Keys<K, V> {
                Keys {
                    inner: self.inner.clone(),
                }
            }
        }
        impl<K, V> crate::iter::Iterator for Keys<K, V> {
            type Item = &K;
            #[inline]
            fn next(&mut self) -> Option<&K> {
                match self.inner.next() {
                    Option::Some((k, _)) => Option::Some(k),
                    Option::None => Option::None,
                }
            }
            #[inline]
            fn size_hint(&self) -> (usize, Option<usize>) {
                self.inner.size_hint()
            }
        }
        impl<K, V> crate::iter::ExactSizeIterator for Keys<K, V> {
            #[inline]
            fn len(&self) -> usize {
                self.inner.len
            }
        }
        impl<K, V> crate::iter::DoubleEndedIterator for Keys<K, V> {
            #[inline]
            fn next_back(&mut self) -> Option<&K> {
                match self.inner.next_back() {
                    Option::Some((k, _)) => Option::Some(k),
                    Option::None => Option::None,
                }
            }
        }

        pub struct Values<K, V> {
            inner: Iter<K, V>,
        }
        impl<K, V> crate::clone::Clone for Values<K, V> {
            fn clone(&self) -> Values<K, V> {
                Values {
                    inner: self.inner.clone(),
                }
            }
        }
        impl<K, V> crate::iter::Iterator for Values<K, V> {
            type Item = &V;
            #[inline]
            fn next(&mut self) -> Option<&V> {
                match self.inner.next() {
                    Option::Some((_, v)) => Option::Some(v),
                    Option::None => Option::None,
                }
            }
            #[inline]
            fn size_hint(&self) -> (usize, Option<usize>) {
                self.inner.size_hint()
            }
        }
        impl<K, V> crate::iter::ExactSizeIterator for Values<K, V> {
            #[inline]
            fn len(&self) -> usize {
                self.inner.len
            }
        }
        impl<K, V> crate::iter::DoubleEndedIterator for Values<K, V> {
            #[inline]
            fn next_back(&mut self) -> Option<&V> {
                match self.inner.next_back() {
                    Option::Some((_, v)) => Option::Some(v),
                    Option::None => Option::None,
                }
            }
        }

        pub struct ValuesMut<K, V> {
            inner: IterMut<K, V>,
        }
        impl<K, V> crate::iter::Iterator for ValuesMut<K, V> {
            type Item = &mut V;
            #[inline]
            fn next(&mut self) -> Option<&mut V> {
                match self.inner.next() {
                    Option::Some((_, v)) => Option::Some(v),
                    Option::None => Option::None,
                }
            }
            #[inline]
            fn size_hint(&self) -> (usize, Option<usize>) {
                self.inner.size_hint()
            }
        }
        impl<K, V> crate::iter::ExactSizeIterator for ValuesMut<K, V> {
            #[inline]
            fn len(&self) -> usize {
                self.inner.inner.len
            }
        }
        impl<K, V> crate::iter::DoubleEndedIterator for ValuesMut<K, V> {
            #[inline]
            fn next_back(&mut self) -> Option<&mut V> {
                match self.inner.next_back() {
                    Option::Some((_, v)) => Option::Some(v),
                    Option::None => Option::None,
                }
            }
        }

        /// The bounds of a range must be in order.
        pub(super) fn __check_range<T: ?Sized + Ord, R: crate::ops::RangeBounds<T>>(range: &R, collection: &str) {
            use crate::ops::Bound::{Excluded, Included};
            match (range.start_bound(), range.end_bound()) {
                (Excluded(s), Excluded(e)) if s == e => {
                    panic!("range start and end are equal and excluded in {}", collection)
                }
                (Included(s) | Excluded(s), Included(e) | Excluded(e)) if s > e => {
                    panic!("range start is greater than range end in {}", collection)
                }
                _ => {}
            }
        }

        pub struct Range<K, V> {
            inner: Iter<K, V>,
        }
        impl<K, V> crate::clone::Clone for Range<K, V> {
            fn clone(&self) -> Range<K, V> {
                Range {
                    inner: self.inner.clone(),
                }
            }
        }
        impl<K, V> crate::iter::Iterator for Range<K, V> {
            type Item = (&K, &V);
            #[inline]
            fn next(&mut self) -> Option<(&K, &V)> {
                self.inner.next()
            }
        }
        impl<K, V> crate::iter::DoubleEndedIterator for Range<K, V> {
            #[inline]
            fn next_back(&mut self) -> Option<(&K, &V)> {
                self.inner.next_back()
            }
        }

        pub struct RangeMut<K, V> {
            inner: IterMut<K, V>,
        }
        impl<K, V> crate::iter::Iterator for RangeMut<K, V> {
            type Item = (&K, &mut V);
            #[inline]
            fn next(&mut self) -> Option<(&K, &mut V)> {
                self.inner.next()
            }
        }
        impl<K, V> crate::iter::DoubleEndedIterator for RangeMut<K, V> {
            #[inline]
            fn next_back(&mut self) -> Option<(&K, &mut V)> {
                self.inner.next_back()
            }
        }

        impl<K: Ord, V> BTreeMap<K, V> {
            fn search_path<Q: Ord>(
                &self,
                key: &Q,
            ) -> (
                bool,
                [(*mut BTreeNode<K, V>, usize); BTREE_MAX_DEPTH],
                usize,
            )
            where
                K: Borrow<Q>,
            {
                let mut path: [(*mut BTreeNode<K, V>, usize); BTREE_MAX_DEPTH] =
                    [(0 as *mut BTreeNode<K, V>, 0usize); BTREE_MAX_DEPTH];
                let mut depth: usize = 0;
                let mut cur = self.root;
                while (cur as usize) != 0 {
                    unsafe {
                        match (*cur).search(key) {
                            Result::Ok(i) => {
                                path[depth] = (cur, i);
                                depth += 1;
                                return (true, path, depth);
                            }
                            Result::Err(i) => {
                                path[depth] = (cur, i);
                                depth += 1;
                                if (*cur).children.is_empty() {
                                    return (false, path, depth);
                                }
                                cur = (*cur).children[i];
                            }
                        }
                    }
                }
                (false, path, depth)
            }

            #[inline]
            pub fn get<Q: Ord>(&self, key: &Q) -> Option<&V>
            where
                K: Borrow<Q>,
            {
                let mut cur = self.root;
                while (cur as usize) != 0 {
                    unsafe {
                        match (*cur).search(key) {
                            Result::Ok(i) => return Option::Some(&(*cur).entries[i].1),
                            Result::Err(i) => {
                                if (*cur).children.is_empty() {
                                    return Option::None;
                                }
                                cur = (*cur).children[i];
                            }
                        }
                    }
                }
                Option::None
            }

            pub fn get_key_value<Q: Ord>(&self, key: &Q) -> Option<(&K, &V)>
            where
                K: Borrow<Q>,
            {
                let mut cur = self.root;
                while (cur as usize) != 0 {
                    unsafe {
                        match (*cur).search(key) {
                            Result::Ok(i) => {
                                return Option::Some((&(*cur).entries[i].0, &(*cur).entries[i].1));
                            }
                            Result::Err(i) => {
                                if (*cur).children.is_empty() {
                                    return Option::None;
                                }
                                cur = (*cur).children[i];
                            }
                        }
                    }
                }
                Option::None
            }

            #[inline]
            pub fn get_mut<Q: Ord>(&mut self, key: &Q) -> Option<&mut V>
            where
                K: Borrow<Q>,
            {
                let mut cur = self.root;
                while (cur as usize) != 0 {
                    unsafe {
                        match (*cur).search(key) {
                            Result::Ok(i) => return Option::Some(&mut (*cur).entries[i].1),
                            Result::Err(i) => {
                                if (*cur).children.is_empty() {
                                    return Option::None;
                                }
                                cur = (*cur).children[i];
                            }
                        }
                    }
                }
                Option::None
            }

            #[inline]
            pub fn contains_key<Q: Ord>(&self, key: &Q) -> bool
            where
                K: Borrow<Q>,
            {
                self.get(key).is_some()
            }

            pub fn insert(&mut self, key: K, value: V) -> Option<V> {
                let (found, path, depth) = self.search_path(&key);
                if found {
                    let (node, idx) = path[depth - 1];
                    unsafe {
                        return Option::Some(crate::mem::replace(&mut (*node).entries[idx].1, value));
                    }
                }
                unsafe {
                    let _ = self.insert_at_path(path, depth, key, value);
                }
                Option::None
            }

            pub fn remove_entry<Q: Ord>(&mut self, key: &Q) -> Option<(K, V)>
            where
                K: Borrow<Q>,
            {
                let (found, path, depth) = self.search_path(key);
                if !found {
                    return Option::None;
                }
                unsafe { Option::Some(self.remove_at_path(path, depth)) }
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
                let (found, path, depth) = self.search_path(&key);
                if found {
                    Entry::Occupied(OccupiedEntry {
                        map: self as *mut BTreeMap<K, V>,
                        path,
                        depth: depth as u8,
                    })
                } else {
                    Entry::Vacant(VacantEntry {
                        map: self as *mut BTreeMap<K, V>,
                        path,
                        depth: depth as u8,
                        key,
                    })
                }
            }

            pub fn append(&mut self, other: &mut BTreeMap<K, V>) {
                if other.len == 0 {
                    return;
                }
                let root = other.root;
                let cap = other.len;
                other.root = 0 as *mut BTreeNode<K, V>;
                other.len = 0;
                let mut taken: Vec<(K, V)> = Vec::with_capacity(cap);
                unsafe {
                    flatten_node(root, &mut taken);
                }
                let mut it = taken.into_iter();
                while let Option::Some((k, v)) = it.next() {
                    let _ = self.insert(k, v);
                }
            }

            pub fn split_off<Q: Ord>(&mut self, key: &Q) -> BTreeMap<K, V>
            where
                K: Borrow<Q>,
            {
                let mut rev: Vec<(K, V)> = Vec::new();
                loop {
                    let take = match self.last_key_value() {
                        Option::Some((k, _)) => {
                            <Q as crate::cmp::Ord>::cmp(<K as Borrow<Q>>::borrow(k), key)
                                != Ordering::Less
                        }
                        Option::None => false,
                    };
                    if !take {
                        break;
                    }
                    if let Option::Some(kv) = self.pop_last() {
                        rev.push(kv);
                    }
                }
                rev.reverse();
                build_from_sorted(rev)
            }

            pub fn extract_if<F: FnMut(&K, &mut V) -> bool, R: crate::ops::RangeBounds<K>>(
                &mut self,
                range: R,
                mut pred: F,
            ) -> crate::vec::VecIntoIter<(K, V)> {
                let mut extracted: Vec<(K, V)> = Vec::new();
                if self.len == 0 {
                    return extracted.into_iter();
                }
                let root = self.root;
                let cap = self.len;
                self.root = 0 as *mut BTreeNode<K, V>;
                self.len = 0;
                let mut all: Vec<(K, V)> = Vec::with_capacity(cap);
                unsafe {
                    flatten_node(root, &mut all);
                }
                let mut kept: Vec<(K, V)> = Vec::with_capacity(all.len());
                for (k, mut v) in all {
                    let in_start = match range.start_bound() {
                        crate::ops::Bound::Unbounded => true,
                        crate::ops::Bound::Included(s) => Ord::cmp(&k, s) != Ordering::Less,
                        crate::ops::Bound::Excluded(s) => Ord::cmp(&k, s) == Ordering::Greater,
                    };
                    let in_end = match range.end_bound() {
                        crate::ops::Bound::Unbounded => true,
                        crate::ops::Bound::Included(e) => Ord::cmp(&k, e) != Ordering::Greater,
                        crate::ops::Bound::Excluded(e) => Ord::cmp(&k, e) == Ordering::Less,
                    };
                    if in_start && in_end && pred(&k, &mut v) {
                        extracted.push((k, v));
                    } else {
                        kept.push((k, v));
                    }
                }
                let rebuilt = build_from_sorted(kept);
                self.root = rebuilt.root;
                self.len = rebuilt.len;
                crate::mem::forget(rebuilt);
                extracted.into_iter()
            }

            pub fn range<T: ?Sized + Ord, R: crate::ops::RangeBounds<T>>(&self, range: R) -> Range<K, V>
            where
                K: Borrow<T>,
            {
                __check_range(&range, "BTreeMap");
                self.__ordered_range(range)
            }

            pub(super) fn __ordered_range<T: ?Sized + Ord, R: crate::ops::RangeBounds<T>>(&self, range: R) -> Range<K, V>
            where
                K: Borrow<T>,
            {
                let mut it = Iter::empty();
                if (self.root as usize) == 0 {
                    return Range { inner: it };
                }
                unsafe {
                    match range.start_bound() {
                        crate::ops::Bound::Unbounded => {
                            let mut cur = self.root;
                            while !(*cur).children.is_empty() {
                                it.front[it.fdepth as usize] = (cur, 0);
                                it.fdepth += 1;
                                cur = (*cur).children[0];
                            }
                            it.front[it.fdepth as usize] = (cur, 0);
                            it.fdepth += 1;
                        }
                        crate::ops::Bound::Included(k) => {
                            let mut cur = self.root;
                            while (cur as usize) != 0 {
                                match (*cur).search(k) {
                                    Result::Ok(i) => {
                                        it.front[it.fdepth as usize] = (cur, i);
                                        it.fdepth += 1;
                                        break;
                                    }
                                    Result::Err(pos) => {
                                        if (*cur).children.is_empty() {
                                            if pos < (*cur).entries.len() {
                                                it.front[it.fdepth as usize] = (cur, pos);
                                                it.fdepth += 1;
                                            } else {
                                                while it.fdepth > 0 {
                                                    let pt = (it.fdepth - 1) as usize;
                                                    if it.front[pt].1
                                                        < (*it.front[pt].0).entries.len()
                                                    {
                                                        break;
                                                    }
                                                    it.fdepth -= 1;
                                                }
                                            }
                                            break;
                                        }
                                        it.front[it.fdepth as usize] = (cur, pos);
                                        it.fdepth += 1;
                                        cur = (*cur).children[pos];
                                    }
                                }
                            }
                        }
                        crate::ops::Bound::Excluded(k) => {
                            let mut cur = self.root;
                            while (cur as usize) != 0 {
                                let pos = match (*cur).search(k) {
                                    Result::Ok(i) => i + 1,
                                    Result::Err(i) => i,
                                };
                                if (*cur).children.is_empty() {
                                    if pos < (*cur).entries.len() {
                                        it.front[it.fdepth as usize] = (cur, pos);
                                        it.fdepth += 1;
                                    } else {
                                        while it.fdepth > 0 {
                                            let pt = (it.fdepth - 1) as usize;
                                            if it.front[pt].1 < (*it.front[pt].0).entries.len() {
                                                break;
                                            }
                                            it.fdepth -= 1;
                                        }
                                    }
                                    break;
                                }
                                it.front[it.fdepth as usize] = (cur, pos);
                                it.fdepth += 1;
                                cur = (*cur).children[pos];
                            }
                        }
                    }

                    if it.fdepth == 0 {
                        return Range { inner: Iter::empty() };
                    }

                    match range.end_bound() {
                        crate::ops::Bound::Unbounded => {
                            let mut cur = self.root;
                            while !(*cur).children.is_empty() {
                                let last_c = (*cur).entries.len();
                                it.back[it.bdepth as usize] = (cur, last_c);
                                it.bdepth += 1;
                                cur = (*cur).children[last_c];
                            }
                            it.back[it.bdepth as usize] = (cur, (*cur).entries.len() - 1);
                            it.bdepth += 1;
                        }
                        crate::ops::Bound::Included(k) => {
                            let mut cur = self.root;
                            while (cur as usize) != 0 {
                                match (*cur).search(k) {
                                    Result::Ok(i) => {
                                        it.back[it.bdepth as usize] = (cur, i);
                                        it.bdepth += 1;
                                        break;
                                    }
                                    Result::Err(pos) => {
                                        if (*cur).children.is_empty() {
                                            if pos > 0 {
                                                it.back[it.bdepth as usize] = (cur, pos - 1);
                                                it.bdepth += 1;
                                            } else {
                                                while it.bdepth > 0 {
                                                    let pt = (it.bdepth - 1) as usize;
                                                    if it.back[pt].1 > 0 {
                                                        it.back[pt].1 -= 1;
                                                        break;
                                                    }
                                                    it.bdepth -= 1;
                                                }
                                            }
                                            break;
                                        }
                                        it.back[it.bdepth as usize] = (cur, pos);
                                        it.bdepth += 1;
                                        cur = (*cur).children[pos];
                                    }
                                }
                            }
                        }
                        crate::ops::Bound::Excluded(k) => {
                            let mut cur = self.root;
                            while (cur as usize) != 0 {
                                let pos = match (*cur).search(k) {
                                    Result::Ok(i) => i,
                                    Result::Err(i) => i,
                                };
                                if (*cur).children.is_empty() {
                                    if pos > 0 {
                                        it.back[it.bdepth as usize] = (cur, pos - 1);
                                        it.bdepth += 1;
                                    } else {
                                        while it.bdepth > 0 {
                                            let pt = (it.bdepth - 1) as usize;
                                            if it.back[pt].1 > 0 {
                                                it.back[pt].1 -= 1;
                                                break;
                                            }
                                            it.bdepth -= 1;
                                        }
                                    }
                                    break;
                                }
                                it.back[it.bdepth as usize] = (cur, pos);
                                it.bdepth += 1;
                                cur = (*cur).children[pos];
                            }
                        }
                    }

                    if it.bdepth == 0 {
                        return Range { inner: Iter::empty() };
                    }
                    let (fn_, fi) = it.front[(it.fdepth - 1) as usize];
                    let (bn_, bi) = it.back[(it.bdepth - 1) as usize];
                    if crate::cmp::Ord::cmp(&(*fn_).entries[fi].0, &(*bn_).entries[bi].0)
                        == Ordering::Greater
                    {
                        return Range { inner: Iter::empty() };
                    }
                }
                Range { inner: it }
            }

            pub fn range_mut<T: ?Sized + Ord, R: crate::ops::RangeBounds<T>>(
                &mut self,
                range: R,
            ) -> RangeMut<K, V>
            where
                K: Borrow<T>,
            {
                let r = self.range(range);
                RangeMut {
                    inner: IterMut { inner: r.inner },
                }
            }
        }

        pub struct OccupiedEntry<K, V> {
            map: *mut BTreeMap<K, V>,
            path: [(*mut BTreeNode<K, V>, usize); BTREE_MAX_DEPTH],
            depth: u8,
        }
        impl<K: core::fmt::Debug, V: core::fmt::Debug> core::fmt::Debug for OccupiedEntry<K, V> {
            fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
                f.write_str("OccupiedEntry")
            }
        }
        impl<K, V> OccupiedEntry<K, V> {
            pub fn key(&self) -> &K {
                let (n, i) = self.path[(self.depth - 1) as usize];
                unsafe { &(*n).entries[i].0 }
            }
            pub fn get(&self) -> &V {
                let (n, i) = self.path[(self.depth - 1) as usize];
                unsafe { &(*n).entries[i].1 }
            }
            pub fn get_mut(&mut self) -> &mut V {
                let (n, i) = self.path[(self.depth - 1) as usize];
                unsafe { &mut (*n).entries[i].1 }
            }
            pub fn into_mut(self) -> &mut V {
                let (n, i) = self.path[(self.depth - 1) as usize];
                unsafe { &mut (*n).entries[i].1 }
            }
            pub fn insert(&mut self, value: V) -> V {
                let (n, i) = self.path[(self.depth - 1) as usize];
                unsafe { crate::mem::replace(&mut (*n).entries[i].1, value) }
            }
            pub fn remove(self) -> V {
                unsafe { (*self.map).remove_at_path(self.path, self.depth as usize).1 }
            }
            pub fn remove_entry(self) -> (K, V) {
                unsafe { (*self.map).remove_at_path(self.path, self.depth as usize) }
            }
        }

        pub struct VacantEntry<K, V> {
            map: *mut BTreeMap<K, V>,
            path: [(*mut BTreeNode<K, V>, usize); BTREE_MAX_DEPTH],
            depth: u8,
            key: K,
        }
        impl<K, V> VacantEntry<K, V> {
            pub fn key(&self) -> &K {
                &self.key
            }
            pub fn into_key(self) -> K {
                self.key
            }
            pub fn insert(self, value: V) -> &mut V {
                unsafe { (*self.map).insert_at_path(self.path, self.depth as usize, self.key, value) }
            }
        }
        impl<K: Ord, V> VacantEntry<K, V> {
            pub fn insert_entry(self, value: V) -> OccupiedEntry<K, V> {
                unsafe {
                    let (ret_node, ret_idx) =
                        (*self.map).insert_at_path_loc(self.path, self.depth as usize, self.key, value);
                    let (_, new_path, new_depth) = (*self.map).search_path(&(*ret_node).entries[ret_idx].0);
                    OccupiedEntry {
                        map: self.map,
                        path: new_path,
                        depth: new_depth as u8,
                    }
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
        impl<K: Ord, V> Entry<K, V> {
            pub fn insert_entry(self, value: V) -> OccupiedEntry<K, V> {
                match self {
                    Entry::Occupied(mut e) => {
                        let _ = e.insert(value);
                        e
                    }
                    Entry::Vacant(e) => e.insert_entry(value),
                }
            }
        }

        impl<K, V> crate::iter::IntoIterator for BTreeMap<K, V> {
            type Item = (K, V);
            type IntoIter = IntoIter<K, V>;
            fn into_iter(self) -> IntoIter<K, V> {
                self.into_sorted_vec().into_iter()
            }
        }
        impl<K, V> crate::iter::IntoIterator for &BTreeMap<K, V> {
            type Item = (&K, &V);
            type IntoIter = Iter<K, V>;
            fn into_iter(self) -> Iter<K, V> {
                self.iter()
            }
        }
        impl<K, V> crate::iter::IntoIterator for &mut BTreeMap<K, V> {
            type Item = (&K, &mut V);
            type IntoIter = IterMut<K, V>;
            fn into_iter(self) -> IterMut<K, V> {
                self.iter_mut()
            }
        }
        impl<K: crate::hash::Hash, V: crate::hash::Hash> crate::hash::Hash for BTreeMap<K, V> {
            fn hash<H: crate::hash::Hasher>(&self, state: &mut H) {
                crate::hash::Hash::hash(&self.len, state);
                let mut it = self.iter();
                while let Option::Some((k, v)) = it.next() {
                    crate::hash::Hash::hash(k, state);
                    crate::hash::Hash::hash(v, state);
                }
            }
        }
        const impl<K, V> crate::default::Default for BTreeMap<K, V> {
            fn default() -> BTreeMap<K, V> {
                BTreeMap::new()
            }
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
        impl<K: Ord, V, const N: usize> crate::convert::From<[(K, V); N]> for BTreeMap<K, V> {
            fn from(arr: [(K, V); N]) -> BTreeMap<K, V> {
                let mut m = BTreeMap::new();
                for (k, v) in arr {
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
        impl<'a, K: Ord + crate::marker::Copy, V: crate::marker::Copy>
            crate::iter::Extend<(&'a K, &'a V)> for BTreeMap<K, V>
        {
            fn extend<I: crate::iter::IntoIterator<Item = (&'a K, &'a V)>>(&mut self, iter: I) {
                let mut it = iter.into_iter();
                while let Option::Some((k, v)) = it.next() {
                    let _ = self.insert(*k, *v);
                }
            }
        }
        impl<K: crate::clone::Clone, V: crate::clone::Clone> crate::clone::Clone for BTreeMap<K, V> {
            fn clone(&self) -> BTreeMap<K, V> {
                BTreeMap {
                    root: unsafe { clone_node(self.root) },
                    len: self.len,
                }
            }
        }
        impl<K: PartialEq, V: PartialEq> PartialEq for BTreeMap<K, V> {
            fn eq(&self, other: &BTreeMap<K, V>) -> bool {
                if self.len != other.len {
                    return false;
                }
                let mut ia = self.iter();
                let mut ib = other.iter();
                while let Option::Some((ka, va)) = ia.next() {
                    match ib.next() {
                        Option::Some((kb, vb)) => {
                            if !PartialEq::eq(ka, kb) || !PartialEq::eq(va, vb) {
                                return false;
                            }
                        }
                        Option::None => return false,
                    }
                }
                true
            }
        }
        impl<K: Eq, V: Eq> Eq for BTreeMap<K, V> {}
        impl<K: PartialOrd, V: PartialOrd> PartialOrd for BTreeMap<K, V> {
            fn partial_cmp(&self, other: &BTreeMap<K, V>) -> Option<crate::cmp::Ordering> {
                let mut ia = self.iter();
                let mut ib = other.iter();
                loop {
                    match (ia.next(), ib.next()) {
                        (Option::Some((ka, va)), Option::Some((kb, vb))) => {
                            match PartialOrd::partial_cmp(ka, kb) {
                                Option::Some(crate::cmp::Ordering::Equal) => {}
                                ord => return ord,
                            }
                            match PartialOrd::partial_cmp(va, vb) {
                                Option::Some(crate::cmp::Ordering::Equal) => {}
                                ord => return ord,
                            }
                        }
                        (Option::None, Option::None) => {
                            return Option::Some(crate::cmp::Ordering::Equal);
                        }
                        (Option::None, Option::Some(_)) => {
                            return Option::Some(crate::cmp::Ordering::Less);
                        }
                        (Option::Some(_), Option::None) => {
                            return Option::Some(crate::cmp::Ordering::Greater);
                        }
                    }
                }
            }
        }
        impl<K: Ord, V: Ord> Ord for BTreeMap<K, V> {
            fn cmp(&self, other: &BTreeMap<K, V>) -> crate::cmp::Ordering {
                let mut ia = self.iter();
                let mut ib = other.iter();
                loop {
                    match (ia.next(), ib.next()) {
                        (Option::Some((ka, va)), Option::Some((kb, vb))) => {
                            match Ord::cmp(ka, kb) {
                                crate::cmp::Ordering::Equal => {}
                                ord => return ord,
                            }
                            match Ord::cmp(va, vb) {
                                crate::cmp::Ordering::Equal => {}
                                ord => return ord,
                            }
                        }
                        (Option::None, Option::None) => return crate::cmp::Ordering::Equal,
                        (Option::None, Option::Some(_)) => return crate::cmp::Ordering::Less,
                        (Option::Some(_), Option::None) => return crate::cmp::Ordering::Greater,
                    }
                }
            }
        }
        impl<K: Ord, V, Q: Ord + ?Sized> crate::ops::Index<&Q> for BTreeMap<K, V>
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
                let mut it = self.iter();
                while let Option::Some((k, v)) = it.next() {
                    m.entry(k, v);
                }
                m.finish()
            }
        }
    }

    #[cfg(not(badc_next))]
    pub mod btree_set {
        use crate::borrow::Borrow;
        use crate::cmp::{Eq, Ord, PartialEq};
        use crate::option::Option;

        pub type Iter<T> = super::btree_map::Keys<T, ()>;
        owned_parts!(IntoIter<T>, (T, ()), (k, _) => k: T);
        owned_parts_back!(IntoIter<T>, (k, _) => k: T);

        pub struct BTreeSet<T> {
            map: super::btree_map::BTreeMap<T, ()>,
        }
        impl<T> BTreeSet<T> {
            pub const fn new() -> BTreeSet<T> {
                BTreeSet { map: super::btree_map::BTreeMap::new() }
            }
            #[inline]
            pub const fn len(&self) -> usize { self.map.len() }
            #[inline]
            pub const fn is_empty(&self) -> bool { self.map.is_empty() }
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
            pub fn iter(&self) -> Iter<T> { self.map.keys() }
            pub fn retain<F: FnMut(&T) -> bool>(&mut self, mut f: F) {
                self.map.retain(|k, _| f(k));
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
            a: Iter<T>,
            b: &BTreeSet<T>,
        }
        impl<T: Ord> crate::iter::Iterator for Difference<T> {
            type Item = &T;
            fn next(&mut self) -> Option<&T> {
                while let Option::Some(k) = self.a.next() {
                    if !self.b.contains(k) {
                        return Option::Some(k);
                    }
                }
                Option::None
            }
        }

        pub struct Intersection<T> {
            a: Iter<T>,
            b: &BTreeSet<T>,
        }
        impl<T: Ord> crate::iter::Iterator for Intersection<T> {
            type Item = &T;
            fn next(&mut self) -> Option<&T> {
                while let Option::Some(k) = self.a.next() {
                    if self.b.contains(k) {
                        return Option::Some(k);
                    }
                }
                Option::None
            }
        }

        pub struct Union<T> {
            a: Iter<T>,
            b: Iter<T>,
            pa: Option<&T>,
            pb: Option<&T>,
        }
        impl<T: Ord> crate::iter::Iterator for Union<T> {
            type Item = &T;
            fn next(&mut self) -> Option<&T> {
                if self.pa.is_none() {
                    self.pa = self.a.next();
                }
                if self.pb.is_none() {
                    self.pb = self.b.next();
                }
                match (self.pa, self.pb) {
                    (Option::Some(ka), Option::Some(kb)) => match crate::cmp::Ord::cmp(ka, kb) {
                        crate::cmp::Ordering::Less => {
                            self.pa = Option::None;
                            Option::Some(ka)
                        }
                        crate::cmp::Ordering::Greater => {
                            self.pb = Option::None;
                            Option::Some(kb)
                        }
                        crate::cmp::Ordering::Equal => {
                            self.pa = Option::None;
                            self.pb = Option::None;
                            Option::Some(ka)
                        }
                    },
                    (Option::Some(ka), Option::None) => {
                        self.pa = Option::None;
                        Option::Some(ka)
                    }
                    (Option::None, Option::Some(kb)) => {
                        self.pb = Option::None;
                        Option::Some(kb)
                    }
                    (Option::None, Option::None) => Option::None,
                }
            }
        }

        pub struct SymmetricDifference<T> {
            a: Iter<T>,
            b: Iter<T>,
            pa: Option<&T>,
            pb: Option<&T>,
        }
        impl<T: Ord> crate::iter::Iterator for SymmetricDifference<T> {
            type Item = &T;
            fn next(&mut self) -> Option<&T> {
                loop {
                    if self.pa.is_none() {
                        self.pa = self.a.next();
                    }
                    if self.pb.is_none() {
                        self.pb = self.b.next();
                    }
                    match (self.pa, self.pb) {
                        (Option::Some(ka), Option::Some(kb)) => match crate::cmp::Ord::cmp(ka, kb) {
                            crate::cmp::Ordering::Less => {
                                self.pa = Option::None;
                                return Option::Some(ka);
                            }
                            crate::cmp::Ordering::Greater => {
                                self.pb = Option::None;
                                return Option::Some(kb);
                            }
                            crate::cmp::Ordering::Equal => {
                                self.pa = Option::None;
                                self.pb = Option::None;
                            }
                        },
                        (Option::Some(ka), Option::None) => {
                            self.pa = Option::None;
                            return Option::Some(ka);
                        }
                        (Option::None, Option::Some(kb)) => {
                            self.pb = Option::None;
                            return Option::Some(kb);
                        }
                        (Option::None, Option::None) => return Option::None,
                    }
                }
            }
        }

        impl<T: Ord> BTreeSet<T> {
            pub fn insert(&mut self, value: T) -> bool { self.map.insert(value, ()).is_none() }
            pub fn contains<Q: Ord + ?Sized>(&self, value: &Q) -> bool where T: Borrow<Q> {
                self.map.contains_key(value)
            }
            pub fn get<Q: Ord + ?Sized>(&self, value: &Q) -> Option<&T> where T: Borrow<Q> {
                match self.map.get_key_value(value) {
                    Option::Some((k, _)) => Option::Some(k),
                    Option::None => Option::None,
                }
            }
            pub fn remove<Q: Ord + ?Sized>(&mut self, value: &Q) -> bool where T: Borrow<Q> {
                self.map.remove(value).is_some()
            }
            pub fn take<Q: Ord + ?Sized>(&mut self, value: &Q) -> Option<T> where T: Borrow<Q> {
                match self.map.remove_entry(value) {
                    Option::Some((k, _)) => Option::Some(k),
                    Option::None => Option::None,
                }
            }
            pub fn split_off<Q: Ord>(&mut self, key: &Q) -> BTreeSet<T> where T: Borrow<Q> {
                BTreeSet { map: self.map.split_off(key) }
            }
            pub fn append(&mut self, other: &mut BTreeSet<T>) {
                self.map.append(&mut other.map);
            }
            pub fn range<K: ?Sized + Ord, R: crate::ops::RangeBounds<K>>(&self, range: R) -> Range<T>
            where
                T: Borrow<K>,
            {
                super::btree_map::__check_range(&range, "BTreeSet");
                Range { inner: self.map.__ordered_range(range) }
            }
            pub fn difference(&self, other: &BTreeSet<T>) -> Difference<T> {
                Difference { a: self.iter(), b: other }
            }
            pub fn intersection(&self, other: &BTreeSet<T>) -> Intersection<T> {
                Intersection { a: self.iter(), b: other }
            }
            pub fn union(&self, other: &BTreeSet<T>) -> Union<T> {
                Union { a: self.iter(), b: other.iter(), pa: Option::None, pb: Option::None }
            }
            pub fn symmetric_difference(&self, other: &BTreeSet<T>) -> SymmetricDifference<T> {
                SymmetricDifference { a: self.iter(), b: other.iter(), pa: Option::None, pb: Option::None }
            }
            pub fn is_subset(&self, other: &BTreeSet<T>) -> bool {
                for v in self.iter() {
                    if !other.contains(v) {
                        return false;
                    }
                }
                true
            }
            pub fn is_superset(&self, other: &BTreeSet<T>) -> bool {
                other.is_subset(self)
            }
            pub fn is_disjoint(&self, other: &BTreeSet<T>) -> bool {
                for v in self.iter() {
                    if other.contains(v) {
                        return false;
                    }
                }
                true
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
            type IntoIter = IntoIter<T>;
            fn into_iter(self) -> IntoIter<T> {
                IntoIter { inner: self.map.into_iter() }
            }
        }
        impl<T> crate::iter::IntoIterator for &BTreeSet<T> {
            type Item = &T;
            type IntoIter = Iter<T>;
            fn into_iter(self) -> Iter<T> { self.iter() }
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
        impl<T: PartialOrd> PartialOrd for BTreeSet<T> {
            fn partial_cmp(&self, other: &BTreeSet<T>) -> Option<crate::cmp::Ordering> {
                let mut ia = self.iter();
                let mut ib = other.iter();
                loop {
                    match (ia.next(), ib.next()) {
                        (Option::Some(a), Option::Some(b)) => match PartialOrd::partial_cmp(a, b) {
                            Option::Some(crate::cmp::Ordering::Equal) => {}
                            ord => return ord,
                        },
                        (Option::None, Option::None) => {
                            return Option::Some(crate::cmp::Ordering::Equal);
                        }
                        (Option::None, Option::Some(_)) => {
                            return Option::Some(crate::cmp::Ordering::Less);
                        }
                        (Option::Some(_), Option::None) => {
                            return Option::Some(crate::cmp::Ordering::Greater);
                        }
                    }
                }
            }
        }
        impl<T: Ord> Ord for BTreeSet<T> {
            fn cmp(&self, other: &BTreeSet<T>) -> crate::cmp::Ordering {
                let mut ia = self.iter();
                let mut ib = other.iter();
                loop {
                    match (ia.next(), ib.next()) {
                        (Option::Some(a), Option::Some(b)) => match Ord::cmp(a, b) {
                            crate::cmp::Ordering::Equal => {}
                            ord => return ord,
                        },
                        (Option::None, Option::None) => return crate::cmp::Ordering::Equal,
                        (Option::None, Option::Some(_)) => return crate::cmp::Ordering::Less,
                        (Option::Some(_), Option::None) => return crate::cmp::Ordering::Greater,
                    }
                }
            }
        }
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
                let mut it = self.iter();
                while let Option::Some(k) = it.next() {
                    s.entry(k);
                }
                s.finish()
            }
        }
    }

    pub mod vec_deque {
        use crate::alloc::{TryReserveError, TryReserveErrorKind};
        use crate::cmp::{Ord, Ordering, PartialEq, PartialOrd, max, min};
        use crate::iter::{
            DoubleEndedIterator, ExactSizeIterator, Extend, FromIterator, FusedIterator,
            IntoIterator, Iterator,
        };
        use crate::ops::{Range, RangeBounds};
        use crate::option::Option;
        use crate::ptr;
        use crate::result::Result;
        use crate::slice::{Iter as SliceIter, IterMut as SliceIterMut};
        use crate::vec::Vec;

        /// A ring buffer: element `i` is at position `head + i` modulo the capacity of `buf`,
        /// which owns the allocation and has length 0 as a vector.
        pub struct VecDeque<T> {
            buf: Vec<T>,
            head: usize,
            len: usize,
        }

        struct DropSlice<T>(*mut [T]);

        impl<T> crate::ops::Drop for DropSlice<T> {
            fn drop(&mut self) {
                unsafe { ptr::drop_in_place(self.0) };
            }
        }

        /// Drops two slices, the second one also if a destructor in the first one panics.
        unsafe fn drop_slices<T>((first, second): (*mut [T], *mut [T])) {
            let _second = DropSlice(second);
            unsafe { ptr::drop_in_place(first) };
        }

        impl<T> VecDeque<T> {
            pub const fn new() -> VecDeque<T> {
                VecDeque { buf: Vec::new(), head: 0, len: 0 }
            }

            pub fn with_capacity(capacity: usize) -> VecDeque<T> {
                VecDeque { buf: Vec::with_capacity(capacity), head: 0, len: 0 }
            }

            pub const fn len(&self) -> usize { self.len }
            pub const fn is_empty(&self) -> bool { self.len == 0 }
            pub fn capacity(&self) -> usize { self.buf.capacity() }

            fn ptr(&self) -> *mut T {
                self.buf.as_ptr() as *mut T
            }

            /// The position `n` elements after position `at`; both are at most the capacity.
            fn wrap_add(&self, at: usize, n: usize) -> usize {
                let (sum, cap) = (at.wrapping_add(n), self.capacity());
                if sum >= cap { sum - cap } else { sum }
            }

            fn wrap_sub(&self, at: usize, n: usize) -> usize {
                self.wrap_add(at, self.capacity() - n)
            }

            fn position(&self, index: usize) -> usize {
                self.wrap_add(self.head, index)
            }

            unsafe fn slot(&self, index: usize) -> *mut T {
                unsafe { self.ptr().add(self.position(index)) }
            }

            /// The elements of `range` as two slices of the buffer, the second one at its start.
            fn parts(&self, range: Range<usize>) -> (*mut [T], *mut [T]) {
                let (at, len) = (self.position(range.start), range.end - range.start);
                let first = min(len, self.capacity() - at);
                let p = self.ptr();
                (
                    ptr::slice_from_raw_parts_mut(unsafe { p.add(at) }, first),
                    ptr::slice_from_raw_parts_mut(p, len - first),
                )
            }

            /// Copies `len` elements from position `src` to position `dst`; the ranges may
            /// overlap and wrap around the end of the buffer.
            unsafe fn wrap_copy(&mut self, src: usize, dst: usize, len: usize) {
                if crate::mem::size_of::<T>() == 0 || src == dst {
                    return;
                }
                let (cap, p) = (self.capacity(), self.ptr());
                let backward = self.wrap_sub(dst, src) < len;
                let mut done: usize = 0;
                while done < len {
                    let left = len - done;
                    let (s, d, n) = if backward {
                        let s_end = self.wrap_add(src, left - 1) + 1;
                        let d_end = self.wrap_add(dst, left - 1) + 1;
                        let n = min(left, min(s_end, d_end));
                        (s_end - n, d_end - n, n)
                    } else {
                        let (s, d) = (self.wrap_add(src, done), self.wrap_add(dst, done));
                        (s, d, min(left, cap - max(s, d)))
                    };
                    unsafe { ptr::copy(p.add(s) as *const T, p.add(d), n) };
                    done += n;
                }
            }

            fn try_grow(&mut self, additional: usize, exact: bool) -> Result<(), TryReserveError> {
                let old = self.capacity();
                if additional <= old - self.len {
                    return Result::Ok(());
                }
                let Option::Some(needed) = self.len.checked_add(additional) else {
                    return Result::Err(TryReserveErrorKind::CapacityOverflow.into());
                };
                let cap = if exact {
                    needed
                } else {
                    crate::alloc::__grown_capacity::<T>(old, needed)
                };
                self.buf.try_reserve_exact(cap)?;
                if self.head > old - self.len {
                    // The elements wrap around the old end: move the shorter part.
                    let (cap, p) = (self.capacity(), self.ptr());
                    let head_len = old - self.head;
                    let tail_len = self.len - head_len;
                    if head_len > tail_len && cap - old >= tail_len {
                        unsafe { ptr::copy_nonoverlapping(p as *const T, p.add(old), tail_len) };
                    } else {
                        let head = cap - head_len;
                        unsafe { ptr::copy(p.add(self.head) as *const T, p.add(head), head_len) };
                        self.head = head;
                    }
                }
                Result::Ok(())
            }

            pub fn reserve(&mut self, additional: usize) {
                if let Result::Err(e) = self.try_grow(additional, false) {
                    crate::alloc::__reserve_failed(e);
                }
            }

            pub fn reserve_exact(&mut self, additional: usize) {
                if let Result::Err(e) = self.try_grow(additional, true) {
                    crate::alloc::__reserve_failed(e);
                }
            }

            pub fn try_reserve(&mut self, additional: usize) -> Result<(), TryReserveError> {
                self.try_grow(additional, false)
            }

            pub fn try_reserve_exact(&mut self, additional: usize) -> Result<(), TryReserveError> {
                self.try_grow(additional, true)
            }

            pub fn shrink_to_fit(&mut self) {
                self.shrink_to(0);
            }

            pub fn shrink_to(&mut self, min_capacity: usize) {
                let cap = max(min_capacity, self.len);
                if crate::mem::size_of::<T>() == 0 || self.capacity() <= cap {
                    return;
                }
                self.make_contiguous();
                let (p, head) = (self.ptr(), self.head);
                unsafe { ptr::copy(p.add(head) as *const T, p, self.len) };
                self.head = 0;
                self.buf.shrink_to(cap);
            }

            pub fn truncate(&mut self, len: usize) {
                if len < self.len {
                    let dropped = self.parts(len..self.len);
                    self.len = len;
                    unsafe { drop_slices(dropped) };
                }
            }

            pub fn retain_back(&mut self, len: usize) {
                if len < self.len {
                    let n = self.len - len;
                    let dropped = self.parts(0..n);
                    self.head = self.position(n);
                    self.len = len;
                    unsafe { drop_slices(dropped) };
                }
            }

            pub fn clear(&mut self) {
                self.truncate(0);
                self.head = 0;
            }

            pub fn resize(&mut self, new_len: usize, value: T)
            where
                T: crate::clone::Clone,
            {
                if new_len > self.len {
                    self.extend(crate::iter::repeat_n(value, new_len - self.len));
                } else {
                    self.truncate(new_len);
                }
            }

            pub fn resize_with(&mut self, new_len: usize, generator: impl FnMut() -> T) {
                if new_len > self.len {
                    let n = new_len - self.len;
                    self.extend(crate::iter::repeat_with(generator).take(n));
                } else {
                    self.truncate(new_len);
                }
            }

            pub fn push_back(&mut self, value: T) {
                let _ = self.push_back_mut(value);
            }

            pub fn push_back_mut(&mut self, value: T) -> &mut T {
                self.reserve(1);
                unsafe {
                    let p = self.slot(self.len);
                    self.len += 1;
                    ptr::write(p, value);
                    &mut *p
                }
            }

            pub fn push_front(&mut self, value: T) {
                let _ = self.push_front_mut(value);
            }

            pub fn push_front_mut(&mut self, value: T) -> &mut T {
                self.reserve(1);
                self.head = self.wrap_sub(self.head, 1);
                self.len += 1;
                unsafe {
                    let p = self.slot(0);
                    ptr::write(p, value);
                    &mut *p
                }
            }

            pub fn pop_front(&mut self) -> Option<T> {
                if self.len == 0 {
                    return Option::None;
                }
                let p = unsafe { self.slot(0) };
                self.head = self.position(1);
                self.len -= 1;
                Option::Some(unsafe { ptr::read(p) })
            }

            pub fn pop_back(&mut self) -> Option<T> {
                if self.len == 0 {
                    return Option::None;
                }
                self.len -= 1;
                Option::Some(unsafe { ptr::read(self.slot(self.len)) })
            }

            pub fn pop_front_if(&mut self, predicate: impl FnOnce(&mut T) -> bool) -> Option<T> {
                let first = self.front_mut()?;
                if predicate(first) { self.pop_front() } else { Option::None }
            }

            pub fn pop_back_if(&mut self, predicate: impl FnOnce(&mut T) -> bool) -> Option<T> {
                let last = self.back_mut()?;
                if predicate(last) { self.pop_back() } else { Option::None }
            }

            pub fn insert(&mut self, index: usize, value: T) {
                let _ = self.insert_mut(index, value);
            }

            pub fn insert_mut(&mut self, index: usize, value: T) -> &mut T {
                assert!(index <= self.len, "index out of bounds");
                self.reserve(1);
                let after = self.len - index;
                unsafe {
                    if after < index {
                        self.wrap_copy(self.position(index), self.position(index + 1), after);
                    } else {
                        let head = self.wrap_sub(self.head, 1);
                        self.wrap_copy(self.head, head, index);
                        self.head = head;
                    }
                    self.len += 1;
                    let p = self.slot(index);
                    ptr::write(p, value);
                    &mut *p
                }
            }

            pub fn remove(&mut self, index: usize) -> Option<T> {
                if index >= self.len {
                    return Option::None;
                }
                unsafe {
                    let value = ptr::read(self.slot(index));
                    let after = self.len - index - 1;
                    if after < index {
                        self.wrap_copy(self.position(index + 1), self.position(index), after);
                    } else {
                        let head = self.position(1);
                        self.wrap_copy(self.head, head, index);
                        self.head = head;
                    }
                    self.len -= 1;
                    Option::Some(value)
                }
            }

            pub fn swap_remove_front(&mut self, index: usize) -> Option<T> {
                if index >= self.len {
                    return Option::None;
                }
                self.swap(index, 0);
                self.pop_front()
            }

            pub fn swap_remove_back(&mut self, index: usize) -> Option<T> {
                if index >= self.len {
                    return Option::None;
                }
                self.swap(index, self.len - 1);
                self.pop_back()
            }

            pub fn get(&self, index: usize) -> Option<&T> {
                if index < self.len {
                    Option::Some(unsafe { &*self.slot(index) })
                } else {
                    Option::None
                }
            }

            pub fn get_mut(&mut self, index: usize) -> Option<&mut T> {
                if index < self.len {
                    Option::Some(unsafe { &mut *self.slot(index) })
                } else {
                    Option::None
                }
            }

            pub fn front(&self) -> Option<&T> { self.get(0) }
            pub fn front_mut(&mut self) -> Option<&mut T> { self.get_mut(0) }
            pub fn back(&self) -> Option<&T> { self.get(self.len.wrapping_sub(1)) }
            pub fn back_mut(&mut self) -> Option<&mut T> { self.get_mut(self.len.wrapping_sub(1)) }

            pub fn swap(&mut self, i: usize, j: usize) {
                assert!(i < self.len);
                assert!(j < self.len);
                unsafe { ptr::swap(self.slot(i), self.slot(j)) };
            }

            pub fn contains(&self, x: &T) -> bool
            where
                T: PartialEq,
            {
                let (a, b) = self.as_slices();
                a.contains(x) || b.contains(x)
            }

            pub fn binary_search(&self, x: &T) -> Result<usize, usize>
            where
                T: Ord,
            {
                self.binary_search_by(|e| e.cmp(x))
            }

            pub fn binary_search_by<'a, F>(&'a self, mut f: F) -> Result<usize, usize>
            where
                F: FnMut(&'a T) -> Ordering,
            {
                let (front, back) = self.as_slices();
                let n = front.len();
                match back.first().map(|e| f(e)) {
                    Option::Some(Ordering::Equal) => Result::Ok(n),
                    Option::Some(Ordering::Less) => match back.binary_search_by(f) {
                        Result::Ok(i) => Result::Ok(n + i),
                        Result::Err(i) => Result::Err(n + i),
                    },
                    _ => front.binary_search_by(f),
                }
            }

            pub fn binary_search_by_key<'a, B, F>(&'a self, b: &B, mut f: F) -> Result<usize, usize>
            where
                F: FnMut(&'a T) -> B,
                B: Ord,
            {
                self.binary_search_by(|k| f(k).cmp(b))
            }

            pub fn partition_point<P>(&self, mut pred: P) -> usize
            where
                P: FnMut(&T) -> bool,
            {
                let (front, back) = self.as_slices();
                match back.first() {
                    Option::Some(e) if pred(e) => front.len() + back.partition_point(pred),
                    _ => front.partition_point(pred),
                }
            }

            pub fn as_slices(&self) -> (&[T], &[T]) {
                let (a, b) = self.parts(0..self.len);
                unsafe { (&*a, &*b) }
            }

            pub fn as_mut_slices(&mut self) -> (&mut [T], &mut [T]) {
                let (a, b) = self.parts(0..self.len);
                unsafe { (&mut *a, &mut *b) }
            }

            pub fn iter(&self) -> Iter<'_, T> {
                self.range(..)
            }

            pub fn iter_mut(&mut self) -> IterMut<'_, T> {
                self.range_mut(..)
            }

            pub fn range<R: RangeBounds<usize>>(&self, range: R) -> Iter<'_, T> {
                let (a, b) = self.parts(crate::slice::range(range, ..self.len));
                unsafe { Iter { i1: (&*a).iter(), i2: (&*b).iter() } }
            }

            pub fn range_mut<R: RangeBounds<usize>>(&mut self, range: R) -> IterMut<'_, T> {
                let (a, b) = self.parts(crate::slice::range(range, ..self.len));
                unsafe { IterMut { i1: (&mut *a).iter_mut(), i2: (&mut *b).iter_mut() } }
            }

            pub fn drain<R: RangeBounds<usize>>(&mut self, range: R) -> Drain<'_, T> {
                let Range { start, end } = crate::slice::range(range, ..self.len);
                let drained = end - start;
                let new_len = self.len - drained;
                self.len = start;
                Drain {
                    deque: self as *mut VecDeque<T>,
                    next: start,
                    left: drained,
                    drained,
                    new_len,
                    marker: crate::marker::PhantomData,
                }
            }

            pub fn split_off(&mut self, at: usize) -> VecDeque<T> {
                assert!(at <= self.len, "`at` out of bounds");
                let len = self.len - at;
                let mut other = VecDeque::with_capacity(len);
                let (a, b) = self.parts(at..self.len);
                unsafe {
                    let (a, b) = (&*a, &*b);
                    ptr::copy_nonoverlapping(a.as_ptr(), other.ptr(), a.len());
                    ptr::copy_nonoverlapping(b.as_ptr(), other.ptr().add(a.len()), b.len());
                }
                self.len = at;
                other.len = len;
                other
            }

            pub fn append(&mut self, other: &mut VecDeque<T>) {
                self.reserve(other.len);
                let (a, b) = other.parts(0..other.len);
                unsafe {
                    self.append_slice(a);
                    self.append_slice(b);
                }
                other.len = 0;
                other.head = 0;
            }

            /// Moves the elements of `s` to the end; the capacity suffices.
            unsafe fn append_slice(&mut self, s: *mut [T]) {
                let s = unsafe { &*s };
                let n = s.len();
                let (a, b) = self.parts(self.len..self.len + n);
                unsafe {
                    let first = (&*a).len();
                    ptr::copy_nonoverlapping(s.as_ptr(), a as *mut T, first);
                    ptr::copy_nonoverlapping(s.as_ptr().add(first), b as *mut T, n - first);
                }
                self.len += n;
            }

            pub fn retain<F: FnMut(&T) -> bool>(&mut self, mut f: F) {
                self.retain_mut(|elem| f(elem));
            }

            pub fn retain_mut<F: FnMut(&mut T) -> bool>(&mut self, mut f: F) {
                let len = self.len;
                let mut kept: usize = 0;
                let mut cur: usize = 0;
                while cur < len {
                    if f(&mut self[cur]) {
                        if kept != cur {
                            self.swap(kept, cur);
                        }
                        kept += 1;
                    }
                    cur += 1;
                }
                self.truncate(kept);
            }

            pub fn make_contiguous(&mut self) -> &mut [T] {
                let (cap, p) = (self.capacity(), self.ptr());
                if crate::mem::size_of::<T>() == 0 {
                    self.head = 0;
                }
                if self.head > cap - self.len {
                    // Moves the wrapped elements up to the first ones and exchanges the two parts.
                    let free = cap - self.len;
                    let wrapped = self.len - (cap - self.head);
                    unsafe {
                        ptr::copy(p as *const T, p.add(free), wrapped);
                        crate::slice::from_raw_parts_mut(p.add(free), self.len).rotate_left(wrapped);
                    }
                    self.head = free;
                }
                unsafe { crate::slice::from_raw_parts_mut(p.add(self.head), self.len) }
            }

            pub fn rotate_left(&mut self, n: usize) {
                assert!(n <= self.len);
                let k = self.len - n;
                unsafe {
                    if n <= k { self.rotate_left_by(n) } else { self.rotate_right_by(k) }
                }
            }

            pub fn rotate_right(&mut self, n: usize) {
                assert!(n <= self.len);
                let k = self.len - n;
                unsafe {
                    if n <= k { self.rotate_right_by(n) } else { self.rotate_left_by(k) }
                }
            }

            unsafe fn rotate_left_by(&mut self, n: usize) {
                unsafe { self.wrap_copy(self.head, self.position(self.len), n) };
                self.head = self.position(n);
            }

            unsafe fn rotate_right_by(&mut self, n: usize) {
                self.head = self.wrap_sub(self.head, n);
                unsafe { self.wrap_copy(self.position(self.len), self.head, n) };
            }
        }

        impl<T> crate::ops::Drop for VecDeque<T> {
            fn drop(&mut self) {
                unsafe { drop_slices(self.parts(0..self.len)) };
            }
        }

        pub struct Iter<'a, T> {
            i1: SliceIter<'a, T>,
            i2: SliceIter<'a, T>,
        }

        pub struct IterMut<'a, T> {
            i1: SliceIterMut<'a, T>,
            i2: SliceIterMut<'a, T>,
        }

        impl<T> crate::clone::Clone for Iter<'_, T> {
            fn clone(&self) -> Self {
                Iter { i1: self.i1.clone(), i2: self.i2.clone() }
            }
        }

        /// Implements the iterators over the two slices; exhausting one side swaps the slices.
        macro_rules! __deque_iter {
            ($name:ident, $item:ty) => {
                impl<'a, T> Iterator for $name<'a, T> {
                    type Item = $item;
                    fn next(&mut self) -> Option<$item> {
                        if self.i1.len() == 0 {
                            crate::mem::swap(&mut self.i1, &mut self.i2);
                        }
                        self.i1.next()
                    }
                    fn size_hint(&self) -> (usize, Option<usize>) {
                        let n = self.i1.len() + self.i2.len();
                        (n, Option::Some(n))
                    }
                }
                impl<'a, T> DoubleEndedIterator for $name<'a, T> {
                    fn next_back(&mut self) -> Option<$item> {
                        if self.i2.len() == 0 {
                            crate::mem::swap(&mut self.i1, &mut self.i2);
                        }
                        self.i2.next_back()
                    }
                }
                impl<T> ExactSizeIterator for $name<'_, T> {}
                impl<T> FusedIterator for $name<'_, T> {}
                impl<T> crate::default::Default for $name<'_, T> {
                    fn default() -> Self {
                        $name {
                            i1: crate::default::Default::default(),
                            i2: crate::default::Default::default(),
                        }
                    }
                }
                impl<T: crate::fmt::Debug> crate::fmt::Debug for $name<'_, T> {
                    fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
                        let (a, b) = (self.i1.as_slice(), self.i2.as_slice());
                        f.debug_tuple(stringify!($name)).field(&a).field(&b).finish()
                    }
                }
            };
        }
        __deque_iter!(Iter, &'a T);
        __deque_iter!(IterMut, &'a mut T);

        /// The deque has only the elements before the drained range until the iterator is dropped.
        pub struct Drain<'a, T> {
            deque: *mut VecDeque<T>,
            next: usize,
            left: usize,
            drained: usize,
            new_len: usize,
            marker: crate::marker::PhantomData<&'a mut T>,
        }

        impl<T> Iterator for Drain<'_, T> {
            type Item = T;
            fn next(&mut self) -> Option<T> {
                if self.left == 0 {
                    return Option::None;
                }
                let at = self.next;
                self.next += 1;
                self.left -= 1;
                Option::Some(unsafe { ptr::read((*self.deque).slot(at)) })
            }
            fn size_hint(&self) -> (usize, Option<usize>) {
                (self.left, Option::Some(self.left))
            }
        }
        impl<T> DoubleEndedIterator for Drain<'_, T> {
            fn next_back(&mut self) -> Option<T> {
                if self.left == 0 {
                    return Option::None;
                }
                self.left -= 1;
                Option::Some(unsafe { ptr::read((*self.deque).slot(self.next + self.left)) })
            }
        }
        impl<T> ExactSizeIterator for Drain<'_, T> {}
        impl<T> FusedIterator for Drain<'_, T> {}
        impl<T: crate::fmt::Debug> crate::fmt::Debug for Drain<'_, T> {
            fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
                let head = unsafe { (*self.deque).len };
                f.debug_tuple("Drain")
                    .field(&self.drained)
                    .field(&self.next)
                    .field(&(self.new_len - head))
                    .field(&self.left)
                    .finish()
            }
        }

        /// Joins the elements before and after a drained range.
        struct CloseGap<T> {
            deque: *mut VecDeque<T>,
            drained: usize,
            new_len: usize,
        }
        impl<T> crate::ops::Drop for CloseGap<T> {
            fn drop(&mut self) {
                let deque = unsafe { &mut *self.deque };
                let before = deque.len;
                let after = self.new_len - before;
                unsafe {
                    if before < after {
                        let head = deque.position(self.drained);
                        deque.wrap_copy(deque.head, head, before);
                        deque.head = head;
                    } else {
                        let src = deque.position(before + self.drained);
                        deque.wrap_copy(src, deque.position(before), after);
                    }
                }
                deque.len = self.new_len;
                if self.new_len == 0 {
                    deque.head = 0;
                }
            }
        }
        impl<T> crate::ops::Drop for Drain<'_, T> {
            fn drop(&mut self) {
                let _gap = CloseGap {
                    deque: self.deque,
                    drained: self.drained,
                    new_len: self.new_len,
                };
                unsafe { drop_slices((*self.deque).parts(self.next..self.next + self.left)) };
            }
        }

        #[derive(Clone)]
        pub struct IntoIter<T> {
            inner: VecDeque<T>,
        }
        impl<T> Iterator for IntoIter<T> {
            type Item = T;
            fn next(&mut self) -> Option<T> {
                self.inner.pop_front()
            }
            fn size_hint(&self) -> (usize, Option<usize>) {
                (self.inner.len, Option::Some(self.inner.len))
            }
        }
        impl<T> DoubleEndedIterator for IntoIter<T> {
            fn next_back(&mut self) -> Option<T> {
                self.inner.pop_back()
            }
        }
        impl<T> ExactSizeIterator for IntoIter<T> {}
        impl<T> FusedIterator for IntoIter<T> {}
        impl<T: crate::fmt::Debug> crate::fmt::Debug for IntoIter<T> {
            fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
                f.debug_tuple("IntoIter").field(&self.inner).finish()
            }
        }
        impl<T> IntoIterator for VecDeque<T> {
            type Item = T;
            type IntoIter = IntoIter<T>;
            fn into_iter(self) -> IntoIter<T> { IntoIter { inner: self } }
        }
        impl<'a, T> IntoIterator for &'a VecDeque<T> {
            type Item = &'a T;
            type IntoIter = Iter<'a, T>;
            fn into_iter(self) -> Iter<'a, T> { self.iter() }
        }
        impl<'a, T> IntoIterator for &'a mut VecDeque<T> {
            type Item = &'a mut T;
            type IntoIter = IterMut<'a, T>;
            fn into_iter(self) -> IterMut<'a, T> { self.iter_mut() }
        }

        impl<T> crate::ops::Index<usize> for VecDeque<T> {
            type Output = T;
            fn index(&self, index: usize) -> &T {
                self.get(index).expect("Out of bounds access")
            }
        }
        impl<T> crate::ops::IndexMut<usize> for VecDeque<T> {
            fn index_mut(&mut self, index: usize) -> &mut T {
                self.get_mut(index).expect("Out of bounds access")
            }
        }
        impl<T> crate::default::Default for VecDeque<T> {
            fn default() -> VecDeque<T> { VecDeque::new() }
        }
        impl<T: crate::clone::Clone> crate::clone::Clone for VecDeque<T> {
            fn clone(&self) -> VecDeque<T> {
                let mut out = VecDeque::with_capacity(self.len);
                for x in self {
                    out.push_back(x.clone());
                }
                out
            }
        }

        fn eq_slice<T: PartialEq<U>, U>(deque: &VecDeque<T>, other: &[U]) -> bool {
            let (a, b) = deque.as_slices();
            deque.len == other.len() && *a == other[..a.len()] && *b == other[a.len()..]
        }
        impl<T: PartialEq> PartialEq for VecDeque<T> {
            fn eq(&self, other: &VecDeque<T>) -> bool {
                self.len == other.len && self.iter().eq(other.iter())
            }
        }
        macro_rules! __deque_eq {
            ($([$($n:tt)*] $rhs:ty;)*) => { $(
                impl<T: PartialEq<U>, U, $($n)*> PartialEq<$rhs> for VecDeque<T> {
                    fn eq(&self, other: &$rhs) -> bool { eq_slice(self, &other[..]) }
                }
            )* };
        }
        __deque_eq! {
            [] Vec<U>;
            [] &[U];
            [] &mut [U];
            [const N: usize] [U; N];
            [const N: usize] &[U; N];
            [const N: usize] &mut [U; N];
        }
        impl<T: crate::cmp::Eq> crate::cmp::Eq for VecDeque<T> {}
        impl<T: PartialOrd> PartialOrd for VecDeque<T> {
            fn partial_cmp(&self, other: &VecDeque<T>) -> Option<Ordering> {
                self.iter().partial_cmp(other.iter())
            }
        }
        impl<T: Ord> Ord for VecDeque<T> {
            fn cmp(&self, other: &VecDeque<T>) -> Ordering {
                self.iter().cmp(other.iter())
            }
        }
        impl<T: crate::hash::Hash> crate::hash::Hash for VecDeque<T> {
            fn hash<H: crate::hash::Hasher>(&self, state: &mut H) {
                state.write_usize(self.len);
                for x in self {
                    x.hash(state);
                }
            }
        }

        impl<T> crate::convert::From<Vec<T>> for VecDeque<T> {
            fn from(mut buf: Vec<T>) -> VecDeque<T> {
                let len = buf.len();
                unsafe { buf.set_len(0) };
                VecDeque { buf, head: 0, len }
            }
        }
        impl<T> crate::convert::From<VecDeque<T>> for Vec<T> {
            fn from(mut deque: VecDeque<T>) -> Vec<T> {
                deque.make_contiguous();
                let deque = crate::mem::ManuallyDrop::new(deque);
                let p = deque.ptr();
                unsafe {
                    ptr::copy(p.add(deque.head) as *const T, p, deque.len);
                    let mut buf = ptr::read(&deque.buf);
                    buf.set_len(deque.len);
                    buf
                }
            }
        }
        impl<T, const N: usize> crate::convert::From<[T; N]> for VecDeque<T> {
            fn from(arr: [T; N]) -> VecDeque<T> {
                Vec::from(arr).into()
            }
        }
        impl<T> FromIterator<T> for VecDeque<T> {
            fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> VecDeque<T> {
                Vec::from_iter(iter).into()
            }
        }
        impl<T> Extend<T> for VecDeque<T> {
            fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) {
                let mut iter = iter.into_iter();
                self.reserve(iter.size_hint().0);
                while let Option::Some(x) = iter.next() {
                    self.push_back(x);
                }
            }
        }
        impl<'a, T: 'a + crate::marker::Copy> Extend<&'a T> for VecDeque<T> {
            fn extend<I: IntoIterator<Item = &'a T>>(&mut self, iter: I) {
                let mut iter = iter.into_iter();
                self.reserve(iter.size_hint().0);
                while let Option::Some(x) = iter.next() {
                    self.push_back(*x);
                }
            }
        }
        impl<T: crate::fmt::Debug> crate::fmt::Debug for VecDeque<T> {
            fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
                f.debug_list().entries(self).finish()
            }
        }
    }

    #[cfg(badc_next)]
    pub mod binary_heap {
        pub use crate::__binary_heap::*;
    }

    #[cfg(badc_next)]
    pub mod linked_list {
        pub use crate::__linked_list::*;
    }

    #[cfg(not(badc_next))]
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
            pub const fn len(&self) -> usize { self.data.len() }
            pub const fn is_empty(&self) -> bool { self.data.is_empty() }
            pub fn clear(&mut self) { self.data.clear(); }
            pub fn drain(&mut self) -> crate::vec::IntoIter<T> {
                let v = crate::mem::replace(&mut self.data, Vec::new());
                v.into_iter()
            }
            pub fn peek(&self) -> Option<&T> { self.data.get(0) }
            pub fn into_vec(self) -> Vec<T> { self.data }
            pub fn iter(&self) -> crate::slice::Iter<'_, T> { self.data.iter() }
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

            pub fn peek_mut(&mut self) -> Option<PeekMut<'_, T>> {
                if self.data.is_empty() {
                    Option::None
                } else {
                    Option::Some(PeekMut { heap: self, sift: true })
                }
            }
        }

        pub struct PeekMut<'a, T: Ord> {
            heap: &'a mut BinaryHeap<T>,
            sift: bool,
        }

        impl<'a, T: Ord> PeekMut<'a, T> {
            pub fn pop(mut this: PeekMut<'a, T>) -> T {
                this.sift = false;
                let item = this.heap.pop();
                match item {
                    Option::Some(v) => v,
                    Option::None => crate::panic!("empty BinaryHeap"),
                }
            }
        }

        impl<'a, T: Ord> crate::ops::Deref for PeekMut<'a, T> {
            type Target = T;
            fn deref(&self) -> &T {
                &self.heap.data[0]
            }
        }

        impl<'a, T: Ord> crate::ops::DerefMut for PeekMut<'a, T> {
            fn deref_mut(&mut self) -> &mut T {
                &mut self.heap.data[0]
            }
        }

        impl<'a, T: Ord> crate::ops::Drop for PeekMut<'a, T> {
            fn drop(&mut self) {
                if self.sift && !self.heap.data.is_empty() {
                    self.heap.sift_down(0);
                }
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
        impl<T: Ord, const N: usize> crate::convert::From<[T; N]> for BinaryHeap<T> {
            fn from(arr: [T; N]) -> BinaryHeap<T> { crate::iter::FromIterator::from_iter(arr) }
        }
        impl<T> crate::iter::IntoIterator for BinaryHeap<T> {
            type Item = T;
            type IntoIter = crate::vec::IntoIter<T>;
            fn into_iter(self) -> crate::vec::IntoIter<T> { self.data.into_iter() }
        }
        impl<T> crate::iter::IntoIterator for &BinaryHeap<T> {
            type Item = &T;
            type IntoIter = crate::slice::Iter<T>;
            fn into_iter(self) -> crate::slice::Iter<T> { self.data.iter() }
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

    #[cfg(not(badc_next))]
    pub mod linked_list {
        use crate::option::Option;

        pub struct LinkedList<T> {
            inner: super::vec_deque::VecDeque<T>,
        }
        impl<T> LinkedList<T> {
            pub const fn new() -> LinkedList<T> { LinkedList { inner: super::vec_deque::VecDeque::new() } }
            pub const fn len(&self) -> usize { self.inner.len() }
            pub const fn is_empty(&self) -> bool { self.inner.is_empty() }
            pub fn clear(&mut self) { self.inner.clear(); }
            pub fn push_back(&mut self, elt: T) { self.inner.push_back(elt); }
            pub fn push_front(&mut self, elt: T) { self.inner.push_front(elt); }
            pub fn pop_back(&mut self) -> Option<T> { self.inner.pop_back() }
            pub fn pop_front(&mut self) -> Option<T> { self.inner.pop_front() }
            pub fn front(&self) -> Option<&T> { self.inner.front() }
            pub fn back(&self) -> Option<&T> { self.inner.back() }
            pub fn front_mut(&mut self) -> Option<&mut T> { self.inner.front_mut() }
            pub fn back_mut(&mut self) -> Option<&mut T> { self.inner.back_mut() }
            pub fn append(&mut self, other: &mut LinkedList<T>) {
                while let Option::Some(elt) = other.pop_front() {
                    self.push_back(elt);
                }
            }
            pub fn iter(&self) -> super::vec_deque::Iter<T> { self.inner.iter() }
            pub fn iter_mut(&mut self) -> super::vec_deque::IterMut<T> { self.inner.iter_mut() }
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
        impl<T> crate::iter::IntoIterator for &LinkedList<T> {
            type Item = &T;
            type IntoIter = super::vec_deque::Iter<T>;
            fn into_iter(self) -> super::vec_deque::Iter<T> { self.inner.iter() }
        }
        impl<T> crate::iter::IntoIterator for &mut LinkedList<T> {
            type Item = &mut T;
            type IntoIter = super::vec_deque::IterMut<T>;
            fn into_iter(self) -> super::vec_deque::IterMut<T> { self.inner.iter_mut() }
        }
        impl<T, const N: usize> crate::convert::From<[T; N]> for LinkedList<T> {
            fn from(arr: [T; N]) -> LinkedList<T> { crate::iter::FromIterator::from_iter(arr) }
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

