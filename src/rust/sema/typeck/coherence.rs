//! Overlapping trait impls. Selection expects at most one impl for a type.

use alloc::collections::BTreeSet;
use alloc::rc::Rc;
use alloc::vec::Vec;

use super::super::{Sema, TraitId};
use super::select::{Cx, Holds};
use super::ty::TraitRef;
use crate::rust::diag::{Phase, RustError};
use crate::rust::span::Span;

/// Two impls that apply to a common type, the later one last.
struct Overlap {
    impls: (usize, usize),
    /// What both implement.
    common: TraitRef,
}

impl Sema {
    /// One error for each impl that overlaps an earlier one, or that one of `among` overlaps.
    pub(crate) fn check_overlaps(&mut self, among: Option<&[usize]>) -> Vec<RustError> {
        let mut errors = Vec::new();
        for Overlap { impls, common } in self.overlapping_impls(among) {
            let block = &self.trait_impls[impls.1].block;
            // An impl of `derive` has only the place of the attribute.
            let is_written = block.span != Span::DUMMY;
            let span = if is_written {
                block.span
            } else {
                block.trait_span
            };
            let (of, name) = (self.show_ty(common.self_ty()), self.show_trait(&common));
            let msg =
                alloc::format!("conflicting implementations of trait `{name}` for type `{of}`");
            errors.push(RustError::new(Phase::Sema, span, msg));
        }
        errors
    }

    /// The pairs of impls of one trait that apply to a common type, which coherence forbids
    /// (E0119), and of which one is in `among`. Of an impl with `default` items and one that
    /// specializes it, none is listed.
    fn overlapping_impls(&mut self, among: Option<&[usize]>) -> Vec<Overlap> {
        let mut found = Vec::new();
        let traits: BTreeSet<TraitId> = match among {
            Some(impls) => {
                let traits = impls.iter().map(|&i| self.trait_impls[i].trait_id);
                traits.flatten().collect()
            }
            None => (0..self.traits.len()).map(|i| TraitId(i as u32)).collect(),
        };
        let is_asked = |i: usize| among.is_none_or(|impls| impls.binary_search(&i).is_ok());
        for trait_id in traits {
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
            pairs.retain(|&(a, b)| is_asked(a) || is_asked(b));
            for impls in pairs {
                let common = self.common_type(trait_id, impls);
                found.extend(common.map(|common| Overlap { impls, common }));
            }
        }
        found.sort_unstable_by_key(|o| o.impls);
        found
    }

    /// What two impls both implement, if they overlap.
    fn common_type(&mut self, trait_id: TraitId, (a, b): (usize, usize)) -> Option<TraitRef> {
        if self.trait_impls[a].block.is_default || self.trait_impls[b].block.is_default {
            return None;
        }
        let mut cx = Cx::new(self, &[]);
        let any = cx.fresh_trait_ref(trait_id);
        let first = cx.match_impl(a, &any)?;
        let args = cx.infer.resolve_args(&mut cx.sema.tys, &any.args).into();
        let common = TraitRef { trait_id, args };
        let second = cx.match_impl(b, &common)?;
        if !cx.is_impl_for(b, &common) {
            return None;
        }
        // A parameter of the first can stand for an unsized type of the second.
        for (idx, args) in [(a, &first), (b, &second)] {
            let generics = Rc::clone(&cx.sema.trait_impl(idx).ok()?.generics);
            if !cx.sized_args(&generics, args) {
                return None;
            }
        }
        if cx.impls_hold(&[(a, first), (b, second)]) == Holds::No {
            return None;
        }
        let args = cx.infer.resolve_args(&mut cx.sema.tys, &common.args).into();
        Some(TraitRef { trait_id, args })
    }
}

#[cfg(test)]
mod tests {
    use alloc::rc::Rc;
    use alloc::vec::Vec;

    use super::Span;
    use crate::rust::sema::{Sema, SemaConfig};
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
            let (_, source) = sema.sources.find(imp.block.span.start()).unwrap();
            let text = &source.text[(imp.block.span.start() - source.start) as usize..];
            let head = text.split(['{', ';']).next().unwrap_or("").trim();
            let place = sema.sources.place(imp.block.span).unwrap_or_default();
            alloc::format!("{head} ({place})")
        };
        let pairs = sema.overlapping_impls(None);
        let overlaps: Vec<_> = pairs
            .iter()
            .map(|o| (header(&sema, o.impls.0), header(&sema, o.impls.1)))
            .collect();
        assert!(
            overlaps.is_empty(),
            "{} pairs: {overlaps:#?}",
            overlaps.len()
        );
    }
}
