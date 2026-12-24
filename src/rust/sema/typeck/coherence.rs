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
            let (span, file) = {
                let imp = &self.trait_impls[later];
                (imp.block.span, imp.file.0 as usize)
            };
            let header = self.trait_impl(later).and_then(|i| i.trait_ref.clone());
            let Some(tr) = header else {
                continue;
            };
            let (of, name) = (self.show_ty(tr.self_ty()), self.show_trait(&tr));
            let msg = alloc::format!("conflicting implementations of trait `{name}` for `{of}`");
            let path = self.files[file].path.clone();
            errors.push(RustError::new(Phase::Sema, span, msg).with_file(path));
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
