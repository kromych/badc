//! Containers whose writes a rewound parse undoes from a mark.

use alloc::vec::Vec;
use core::hash::Hash;

/// A map that logs each value a write replaced, for [`Staged`].
pub(super) struct LoggedMap<K, V> {
    map: crate::hash::HashMap<K, V>,
    log: Vec<(K, Option<V>)>,
}

impl<K, V> Default for LoggedMap<K, V> {
    fn default() -> Self {
        Self {
            map: crate::hash::HashMap::default(),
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

/// A field that records its own mark and returns to it.
pub(super) trait Staged {
    type Mark: Clone;
    fn mark(&self) -> Self::Mark;
    fn rewind(&mut self, mark: Self::Mark);
}

impl<K: Hash + Eq + Clone, V> Staged for LoggedMap<K, V> {
    type Mark = usize;
    fn mark(&self) -> usize {
        LoggedMap::mark(self)
    }
    fn rewind(&mut self, mark: usize) {
        LoggedMap::rewind(self, mark);
    }
}

impl Staged for crate::badc_codegen::layout::ZeroRegion {
    type Mark = crate::badc_codegen::layout::ZeroMark;
    fn mark(&self) -> Self::Mark {
        crate::badc_codegen::layout::ZeroRegion::mark(self)
    }
    fn rewind(&mut self, mark: Self::Mark) {
        crate::badc_codegen::layout::ZeroRegion::rewind(self, mark);
    }
}

/// Why a field is not undone when a parse is rewound.
#[allow(dead_code)]
pub(super) enum Kept {
    /// Set from the options or by the preprocessor before the parse.
    Unit,
    /// Raised and lowered in pairs, so a rewind finds it as marked.
    Paired,
    /// Written before it is read; a rewinding caller saves what it reads.
    Transient,
    /// Found by key -- a name, a tag body's offset -- again after a rewind.
    Keyed,
    /// Named by tree nodes: a rewound node's entry is reached by no lookup,
    /// and a scan of the function walks [`super::super::ast::Ast::reachable`].
    Tree,
    /// Written as a definition or file-scope declaration completes.
    Completion,
    /// A counter that only orders, which a gap leaves ordered.
    Sequence,
}

/// Declares `Compiler`, each field naming how a rewound parse undoes it --
/// `@len` truncates, `@copy` copies back, `@mark` is [`Staged`], `frame`
/// adds either to the unevaluated operand's frame mark, `@hand` is
/// `rewind_parse`'s own, `@keep Reason` is not undone -- and the marks.
macro_rules! compiler_state {
    (
        $(#[$meta:meta])*
        $vis:vis struct $name:ident {
            $(
                $(#[$fmeta:meta])*
                @[$disc:ident $($arg:ident)?]
                $fvis:vis $field:ident : $ty:ty,
            )*
        }
    ) => {
        $(#[$meta])*
        $vis struct $name {
            $( $(#[$fmeta])* $fvis $field: $ty, )*
        }

        /// The fields a parse mark returns to, each by its discipline.
        #[derive(Clone)]
        pub(super) struct FieldsMark {
            $( $field: staged_ty!($disc $($arg)?; $ty), )*
        }

        /// The frame an unevaluated operand returns to.
        #[derive(Clone)]
        pub(super) struct FrameMark {
            $( $field: frame_ty!($disc $($arg)?; $ty), )*
        }

        impl $name {
            pub(super) fn mark_fields(&self) -> FieldsMark {
                FieldsMark { $( $field: staged_mark!($disc $($arg)?; self.$field), )* }
            }

            pub(super) fn rewind_fields(&mut self, m: FieldsMark) {
                $( staged_rewind!($disc $($arg)?; self.$field, m.$field); )*
            }

            /// Where the function's frame stands.
            pub(super) fn frame_mark(&self) -> FrameMark {
                FrameMark { $( $field: frame_mark!($disc $($arg)?; self.$field), )* }
            }

            /// Release the frame slots, records and requests since `m`.
            pub(super) fn frame_rewind(&mut self, m: FrameMark) {
                $( frame_rewind!($disc $($arg)?; self.$field, m.$field); )*
            }
        }

        // Each `@keep` names a reason.
        const _: () = { $( keep_reason!($disc $($arg)?); )* };
    };
}

macro_rules! staged_ty {
    (len $($f:ident)?; $t:ty) => {
        usize
    };
    (copy $($f:ident)?; $t:ty) => {
        $t
    };
    (mark; $t:ty) => {
        <$t as $crate::c5::compiler::staged::Staged>::Mark
    };
    (hand; $t:ty) => {
        ()
    };
    (keep $r:ident; $t:ty) => {
        ()
    };
}

macro_rules! frame_ty {
    (len frame; $t:ty) => {
        usize
    };
    (copy frame; $t:ty) => {
        $t
    };
    ($($d:ident)*; $t:ty) => {
        ()
    };
}

macro_rules! staged_mark {
    (len $($f:ident)?; $e:expr) => {
        $e.len()
    };
    (copy $($f:ident)?; $e:expr) => {
        $e.clone()
    };
    (mark; $e:expr) => {
        $crate::c5::compiler::staged::Staged::mark(&$e)
    };
    ($($d:ident)*; $e:expr) => {
        ()
    };
}

macro_rules! staged_rewind {
    (len $($f:ident)?; $e:expr, $m:expr) => {
        $e.truncate($m)
    };
    (copy $($f:ident)?; $e:expr, $m:expr) => {
        $e = $m
    };
    (mark; $e:expr, $m:expr) => {
        $crate::c5::compiler::staged::Staged::rewind(&mut $e, $m)
    };
    ($($d:ident)*; $e:expr, $m:expr) => {
        let () = $m;
    };
}

macro_rules! frame_mark {
    (len frame; $e:expr) => {
        $e.len()
    };
    (copy frame; $e:expr) => {
        $e.clone()
    };
    ($($d:ident)*; $e:expr) => {
        ()
    };
}

macro_rules! frame_rewind {
    (len frame; $e:expr, $m:expr) => {
        $e.truncate($m)
    };
    (copy frame; $e:expr, $m:expr) => {
        $e = $m
    };
    ($($d:ident)*; $e:expr, $m:expr) => {
        let () = $m;
    };
}

macro_rules! keep_reason {
    (keep $r:ident) => {
        let _ = $crate::c5::compiler::staged::Kept::$r;
    };
    ($($d:ident)*) => {};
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
