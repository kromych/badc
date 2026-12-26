//! Trait-object supertrait collection, vtable slot layout, and closure/fnptr shims.

use super::*;

impl Sema {
    /// The supertraits of `tid`, each after its own, and `tid` at the end.
    pub(crate) fn collect_supertraits(&self, tid: TraitId) -> Vec<TraitId> {
        let mut out = Vec::new();
        self.add_supertraits(tid, &mut Vec::new(), &mut out);
        out
    }

    fn add_supertraits(&self, tid: TraitId, seen: &mut Vec<TraitId>, out: &mut Vec<TraitId>) {
        if seen.contains(&tid) {
            return;
        }
        seen.push(tid);
        let Some(tr) = self.traits.get(tid.0 as usize) else {
            return;
        };
        for (_, bound) in tr.decl.self_bounds() {
            if let Some(id) = self.trait_of(bound, tr.mod_id) {
                self.add_supertraits(id, seen, out);
            }
        }
        out.push(tid);
    }

    /// The trait that `bound`, which the module `mod_id` writes, names.
    pub(crate) fn trait_of(&self, bound: &Bound, mod_id: usize) -> Option<TraitId> {
        match bound {
            Bound::Trait(b) => self.resolve_trait_path(&b.path, mod_id),
            Bound::Fn(f) => self.resolve_trait_path(&f.path, mod_id),
            Bound::Relaxed(_) | Bound::Outlives(_) | Bound::Captures(..) => None,
        }
    }

    /// Whether the trait that `bound` names or one of its supertraits declares the associated
    /// type `assoc`.
    pub(crate) fn leads_to(&self, bound: &Bound, mod_id: usize, assoc: &str) -> bool {
        let id = self.trait_of(bound, mod_id);
        let traits = id
            .map(|id| self.collect_supertraits(id))
            .unwrap_or_default();
        traits
            .into_iter()
            .any(|t| self.declares_assoc_type(t, assoc))
    }

    pub(crate) fn declares_assoc_type(&self, tid: TraitId, assoc: &str) -> bool {
        let items = self.traits.get(tid.0 as usize).map(|tr| &tr.decl.items[..]);
        items
            .unwrap_or_default()
            .iter()
            .any(|it| matches!(it, TraitItem::Type { name, .. } if name == assoc))
    }
}
