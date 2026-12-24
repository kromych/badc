//! Overlapping trait impls. Selection expects at most one impl for a type.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use crate::rust::sema::{ImplTargetHead, Sema, TraitId};

use super::InferCx;
use super::traits::TraitPredicate;

impl Sema {
    /// The pairs of impls of one trait that apply to a common type, which coherence forbids
    /// (E0119). Of an impl with `default` items and one that specializes it, none is listed.
    pub(crate) fn overlapping_impls(&mut self) -> Vec<(usize, usize)> {
        self.sync_trait_impl_index();
        let mut by_trait: BTreeMap<TraitId, Vec<(usize, ImplTargetHead, Option<ImplTargetHead>)>> =
            BTreeMap::new();
        for (&(tid, head), impls) in &self.trait_impls_by_trait_head {
            let shape = match head {
                ImplTargetHead::Concrete(ty) => self.secondary_head_for_ty(ty),
                _ => None,
            };
            let entries = by_trait.entry(tid).or_default();
            entries.extend(impls.iter().map(|&idx| (idx, head, shape)));
        }
        let mut found = Vec::new();
        for (tid, impls) in by_trait {
            for (i, &(a, head_a, shape_a)) in impls.iter().enumerate() {
                for &(b, head_b, shape_b) in &impls[..i] {
                    let may_meet = head_a == head_b
                        || head_a == ImplTargetHead::Blanket
                        || head_b == ImplTargetHead::Blanket
                        || shape_a == Some(head_b)
                        || shape_b == Some(head_a);
                    if may_meet && self.impls_overlap(tid, a, b) {
                        found.push((a.min(b), a.max(b)));
                    }
                }
            }
        }
        found.sort_unstable();
        found
    }

    fn impls_overlap(&mut self, trait_id: TraitId, a: usize, b: usize) -> bool {
        if self.trait_impls[a].block.is_default || self.trait_impls[b].block.is_default {
            return false;
        }
        let mut cx = InferCx::new();
        let self_ty = cx.fresh_ty_var();
        let any = TraitPredicate::new(self_ty, trait_id, Vec::new());
        let Some(first) = cx.try_match_impl(self, a, &any) else {
            return false;
        };
        let common =
            TraitPredicate::new(first.self_ty, trait_id, first.subst.self_trait_args.clone());
        let Some(second) = cx.try_match_impl(self, b, &common) else {
            return false;
        };
        // The bounds of both are checked with what the other's header binds.
        cx.impl_bounds_may_hold(self, a, &first) && cx.impl_bounds_may_hold(self, b, &second)
    }
}

#[cfg(test)]
mod tests {
    use alloc::vec::Vec;

    use crate::rust::sema::{Sema, SemaConfig};
    use crate::rust::span::Span;

    #[test]
    fn no_two_impls_of_the_bundled_library_overlap() {
        let graph = crate::rust::root_graph("fn main() {}", &Default::default()).unwrap();
        let mut sema = Sema::new(graph.files, SemaConfig::default());
        sema.declare_items().unwrap();
        assert!(sema.trait_impls.len() > 1000, "the impls are present");
        let library = sema.config.library.clone();
        let header = |sema: &Sema, idx: usize| {
            let imp = &sema.trait_impls[idx];
            let text = match sema.files[imp.file.0 as usize].path.as_str() {
                "<core>" => &library.core,
                _ => &library.std,
            };
            if imp.block.span == Span::DUMMY {
                return alloc::format!(
                    "derived {:?} for {:?}",
                    imp.block.trait_path,
                    imp.block.target.kind
                );
            }
            let start = imp.block.span.start as usize;
            let line = text[..start].matches('\n').count() + 1;
            let head = text[start..].split(['{', ';']).next().unwrap_or("").trim();
            alloc::format!("{head} (line {line})")
        };
        let pairs = sema.overlapping_impls();
        let overlaps: Vec<_> = pairs
            .iter()
            .map(|&(a, b)| (header(&sema, a), header(&sema, b)))
            .collect();
        assert!(
            overlaps.is_empty(),
            "{} pairs: {overlaps:#?}",
            overlaps.len()
        );
    }
}
