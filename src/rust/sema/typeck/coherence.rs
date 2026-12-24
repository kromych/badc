//! Overlapping trait impls. Selection expects at most one impl for a type.

use alloc::vec::Vec;

use super::super::{Sema, TraitId};
use super::select::{Cx, Holds};
use super::ty::TraitRef;
use crate::rust::diag::{Phase, RustError};

impl Sema {
    /// One error for each impl that overlaps an earlier one.
    pub(crate) fn check_overlaps(&mut self) -> Vec<RustError> {
        let mut errors = Vec::new();
        for (_, later) in self.overlapping_impls() {
            let span = self.trait_impls[later].block.span;
            let header = self
                .trait_impl(later)
                .ok()
                .and_then(|i| i.trait_ref.clone());
            let Some(tr) = header else {
                continue;
            };
            let (of, name) = (self.show_ty(tr.self_ty()), self.show_trait(&tr));
            let msg = alloc::format!("conflicting implementations of trait `{name}` for `{of}`");
            errors.push(RustError::new(Phase::Sema, span, msg));
        }
        errors
    }

    /// The pairs of impls of one trait that apply to a common type, which coherence forbids
    /// (E0119). Of an impl with `default` items and one that specializes it, none is listed.
    pub(crate) fn overlapping_impls(&mut self) -> Vec<(usize, usize)> {
        let mut found = Vec::new();
        for i in 0..self.traits.len() {
            let trait_id = TraitId(i as u32);
            let (blanket, heads) = self.impls_by_head(trait_id);
            let mut pairs = Vec::new();
            for (n, &a) in blanket.iter().enumerate() {
                let others = blanket[..n].iter().chain(heads.iter().flatten());
                pairs.extend(others.map(|&b| (a.min(b), a.max(b))));
            }
            for impls in &heads {
                for (n, &a) in impls.iter().enumerate() {
                    pairs.extend(impls[..n].iter().map(|&b| (a.min(b), a.max(b))));
                }
            }
            pairs.retain(|&(a, b)| self.impls_overlap(trait_id, a, b));
            found.extend(pairs);
        }
        found.sort_unstable();
        found
    }

    fn impls_overlap(&mut self, trait_id: TraitId, a: usize, b: usize) -> bool {
        if self.trait_impls[a].block.is_default || self.trait_impls[b].block.is_default {
            return false;
        }
        let mut cx = Cx::new(self, &[]);
        let any = cx.fresh_trait_ref(trait_id);
        let Some(first) = cx.match_impl(a, &any) else {
            return false;
        };
        let args = cx.infer.resolve_args(&mut cx.sema.tys, &any.args).into();
        let Some(second) = cx.match_impl(b, &TraitRef { trait_id, args }) else {
            return false;
        };
        cx.impls_hold(&[(a, first), (b, second)]) != Holds::No
    }
}

#[cfg(test)]
mod tests {
    use alloc::rc::Rc;
    use alloc::vec::Vec;

    use crate::rust::sema::{Sema, SemaConfig};
    use crate::rust::span::Span;
    use crate::rust::{CompileOptions, parse_source};

    #[test]
    fn no_two_impls_of_the_bundled_library_overlap() {
        let graph = parse_source("fn main() {}", &CompileOptions::default()).unwrap();
        let mut sema = Sema::new(Rc::clone(&graph.sources), SemaConfig::default());
        sema.declare_items(graph).unwrap();
        assert!(sema.trait_impls.len() > 1000, "the impls are present");
        let header = |sema: &Sema, idx: usize| {
            let imp = &sema.trait_impls[idx];
            if imp.block.span == Span::DUMMY {
                return alloc::format!(
                    "derived {:?} for {:?}",
                    imp.block.trait_path,
                    imp.block.target.kind
                );
            }
            let (_, source) = sema.sources.find(imp.block.span.start).unwrap();
            let text = &source.text[(imp.block.span.start - source.start) as usize..];
            let head = text.split(['{', ';']).next().unwrap_or("").trim();
            let place = sema.sources.place(imp.block.span).unwrap_or_default();
            alloc::format!("{head} ({place})")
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
