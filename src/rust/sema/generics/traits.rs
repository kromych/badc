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
            if let Bound::Trait(b) = bound
                && let Some(id) = self.resolve_trait_path(&b.path, tr.mod_id)
            {
                self.add_supertraits(id, seen, out);
            }
        }
        out.push(tid);
    }

    pub(crate) fn declares_assoc_type(&self, tid: TraitId, assoc: &str) -> bool {
        let items = self.traits.get(tid.0 as usize).map(|tr| &tr.decl.items[..]);
        items
            .unwrap_or_default()
            .iter()
            .any(|it| matches!(it, TraitItem::Type { name, .. } if name == assoc))
    }
}
