//! Overlapping trait impls. Selection expects at most one impl for a type.

use alloc::collections::BTreeSet;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use super::super::{Sema, TraitId};
use super::defs::Head;
use super::select::{Binders, Cx, Holds};
use super::ty::{AdtId, Arg, Args, Principal, TraitRef, Ty, TyKind};
use crate::hash::HashMap;
use crate::rust::ast::{GenericParam, ImplBlock, Implementers, ItemKind};
use crate::rust::diag::{Phase, RustError};
use crate::rust::span::Span;

fn is_primitive(kind: &TyKind) -> bool {
    matches!(
        kind,
        TyKind::Never
            | TyKind::Bool
            | TyKind::Char
            | TyKind::Int(_)
            | TyKind::Float(_)
            | TyKind::Str
    )
}

/// Whose a type in the header of an impl is.
enum Place {
    /// This crate declares the type.
    Local,
    /// Any type can be there: the parameter with this number, or an associated type of it.
    Uncovered(u32),
    /// Nothing tells yet which type it is.
    Open,
    Foreign,
}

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
            let is_negative = |i: usize| self.trait_impls[i].block.is_negative;
            let msg = if is_negative(impls.0) == is_negative(impls.1) {
                alloc::format!("conflicting implementations of trait `{name}` for type `{of}`")
            } else {
                alloc::format!(
                    "found both positive and negative implementation of trait `{name}` for type \
                     `{of}`"
                )
            };
            errors.push(RustError::new(Phase::Sema, span, msg));
        }
        errors
    }

    fn declares_trait(&self, root: usize, tid: TraitId) -> bool {
        self.modules[self.traits[tid.0 as usize].mod_id].crate_root == root
    }

    fn declares_type(&self, root: usize, id: AdtId) -> bool {
        let decl = self.adt_decl(id);
        decl.is_ok_and(|decl| self.modules[decl.mod_id].crate_root == root)
    }

    /// What `ty` is for the orphan rules in the crate `root`. A reference, a `Box`, and a `Pin` are
    /// what they point to (Reference, `items.impl.trait.fundamental`).
    fn place_of(&self, root: usize, mut ty: Ty) -> Place {
        loop {
            ty = match self.tys.kind(ty) {
                TyKind::Ref(_, t) => *t,
                TyKind::Adt(id, args) => match args.first().and_then(Arg::ty) {
                    Some(t) if self.fundamental.contains(id) => t,
                    _ if self.declares_type(root, *id) => return Place::Local,
                    _ => return Place::Foreign,
                },
                TyKind::Dyn(d) => match &d.principal {
                    Principal::Trait(t, _) if self.declares_trait(root, *t) => {
                        return Place::Local;
                    }
                    _ => return Place::Foreign,
                },
                TyKind::Param(..) | TyKind::Proj(..) => {
                    let mut params = Vec::new();
                    self.tys.params_of(ty, &mut params);
                    return params.first().map_or(Place::Open, |&i| Place::Uncovered(i));
                }
                TyKind::Var(_) => return Place::Open,
                _ => return Place::Foreign,
            };
        }
    }

    /// Whether the crate `root` can tell that `tr` has no impl. A crate that uses it can add one
    /// for a type of its own, and a later version of the crate with the trait can add one that
    /// this crate cannot have.
    pub(super) fn is_knowable(&self, root: usize, tr: &TraitRef) -> bool {
        let places = tr.args.iter().filter_map(Arg::ty);
        let places: Vec<Place> = places.map(|ty| self.place_of(root, ty)).collect();
        if places.iter().any(|p| matches!(p, Place::Open)) {
            return false;
        }
        self.declares_trait(root, tr.trait_id) || places.iter().any(|p| matches!(p, Place::Local))
    }

    /// The crate that sees both impls: the one that depends on the other.
    fn crate_with_both(&self, (a, b): (usize, usize)) -> usize {
        let of = |i: usize| self.trait_impls[i].mod_id;
        let root = |m: usize| self.modules[m].crate_root;
        match self.crate_of(of(a)).dependencies.contains(&root(of(b))) {
            true => root(of(a)),
            false => root(of(b)),
        }
    }

    /// The error for an impl that is `unsafe` and its trait is not, or the other way around
    /// (Reference, `items.impl.trait.safety`).
    pub(super) fn safety_error(
        &self,
        trait_id: Option<TraitId>,
        of: &ImplBlock,
    ) -> Option<RustError> {
        let decl = trait_id.map(|t| &self.traits[t.0 as usize].decl);
        let is_promise = |g: &GenericParam| matches!(g, GenericParam::Type(p) if p.may_dangle);
        let promises = of.generics.iter().any(is_promise)
            || of.generics.lifetimes.iter().any(|p| p.may_dangle);
        let message: String = match (decl, of.is_unsafe) {
            (None, true) => "inherent impls cannot be unsafe".into(),
            (Some(_), true) if of.is_negative => "negative impls cannot be unsafe".into(),
            (Some(t), true) if !t.is_unsafe && !promises => {
                format!("implementing the trait `{}` is not unsafe", t.name)
            }
            (Some(t), false) if t.is_unsafe && !of.is_negative => {
                format!(
                    "the trait `{}` requires an `unsafe impl` declaration",
                    t.name
                )
            }
            (Some(t), false) if promises => format!(
                "the trait `{}` requires an `unsafe impl` declaration because of \
                 `#[may_dangle]`",
                t.name
            ),
            _ => return None,
        };
        Some(RustError::new(Phase::Sema, of.place(), message))
    }

    /// The error if only another crate can have the trait impl `idx` (Reference,
    /// `items.impl.trait.orphan-rule`).
    pub(super) fn orphan_error(&mut self, idx: usize) -> Option<RustError> {
        let info = self.trait_impl(idx).ok()?;
        let tr = info.trait_ref.clone()?;
        let block = Rc::clone(&self.trait_impls[idx].block);
        let root = self.modules[self.trait_impls[idx].mod_id].crate_root;
        let error = |message| Some(RustError::new(Phase::Sema, block.trait_span, message));
        let name = self.traits[tr.trait_id.0 as usize].decl.name.clone();
        let of = &self.traits[tr.trait_id.0 as usize];
        let why = match of.decl.implementers {
            Implementers::Anyone => None,
            Implementers::Within(vis) => {
                let place =
                    self.outside_of(self.reach_of(of.mod_id, vis), self.trait_impls[idx].mod_id);
                place.map(|place| alloc::format!("trait cannot be implemented outside `{place}`"))
            }
            Implementers::Compiler => Some(alloc::format!(
                "explicit impls for the `{name}` trait are not permitted"
            )),
        };
        if let Some(why) = why {
            return Some(RustError::new(Phase::Sema, block.span, why));
        }
        if self.declares_trait(root, tr.trait_id) {
            return None;
        }
        let mut cx = Cx::new(self, &info.preds);
        let types = tr.args.iter().filter_map(Arg::ty);
        let types: Vec<Ty> = types.map(|ty| cx.normalize(ty)).collect();
        let mut uncovered = None;
        let mut local = None;
        for &ty in &types {
            match self.place_of(root, ty) {
                Place::Local => {
                    local = Some(ty);
                    break;
                }
                Place::Uncovered(param) => uncovered = uncovered.or(Some(param)),
                Place::Open | Place::Foreign => {}
            }
        }
        let self_ty = types[0];
        let is_adt =
            matches!(self.tys.kind(self_ty), TyKind::Adt(id, _) if self.declares_type(root, *id));
        let at_param = |param: &str, message| {
            let declared = block.generics.iter().find(|p| p.name() == param);
            let span = declared.map_or(block.trait_span, GenericParam::span);
            Some(RustError::new(Phase::Sema, span, message))
        };
        let name_of = |i: u32| String::from(self.tys.name(info.generics.params[i as usize].name));
        let uncovered = uncovered.map(name_of);
        match (uncovered, local) {
            (Some(param), Some(local)) => {
                let hidden = Arg::Ty(self.tys.mk(TyKind::Var(0)));
                let hidden = alloc::vec![hidden; info.generics.params.len()];
                let local = self.tys.subst(local, &hidden);
                let local = self.show_ty(local);
                let message = alloc::format!(
                    "type parameter `{param}` must be covered by another type when it appears \
                     before the first local type (`{local}`)"
                );
                at_param(&param, message)
            }
            (Some(param), None) => {
                let message = alloc::format!(
                    "type parameter `{param}` must be used as an argument to some local type \
                     (e.g., `MyStruct<{param}>`)"
                );
                at_param(&param, message)
            }
            (None, None) => {
                let what = match self.tys.kind(self_ty) {
                    TyKind::Adt(..) | TyKind::Dyn(_) => "types defined outside of the crate",
                    kind if is_primitive(kind) => "primitive types",
                    _ => "arbitrary types",
                };
                error(alloc::format!(
                    "only traits defined in the current crate can be implemented for {what}"
                ))
            }
            // An auto trait holds for other types by their parts.
            (None, Some(_)) if self.traits[tr.trait_id.0 as usize].decl.is_auto && !is_adt => {
                let ty = self.show_ty(self_ty);
                error(alloc::format!(
                    "cross-crate traits with a default impl, like `{name}`, can only be \
                     implemented for a struct/enum type, not `{ty}`"
                ))
            }
            (None, Some(_)) => None,
        }
    }

    /// Reports the impls of other crates that selection has seen and that their crates cannot
    /// have. Two such impls can be for one type without a crate that sees both.
    pub(crate) fn check_known_impls(&mut self) {
        let mut known = self.defs.known_trait_impls();
        known.retain(|&i| !self.is_library(self.crate_of(self.trait_impls[i].mod_id)));
        known.sort_unstable();
        for i in known {
            let error = self.orphan_error(i);
            self.errors.extend(error);
        }
    }

    /// The error if the trait impl `idx` is for objects that implement the trait by themselves
    /// (Reference, `type.trait-object.impls`).
    pub(super) fn automatic_impl_error(&mut self, idx: usize) -> Option<RustError> {
        let tr = self.trait_impl(idx).ok()?.trait_ref.clone()?;
        let TyKind::Dyn(object) = self.tys.kind(tr.self_ty()) else {
            return None;
        };
        let Principal::Trait(base, _) = object.principal else {
            return None;
        };
        let mut automatic = self.own_traits(base).ok()?.into_iter();
        if !automatic.any(|t| t.trait_id == tr.trait_id) || !self.is_dyn_compatible(base).ok()? {
            return None;
        }
        let message = alloc::format!(
            "the object type `{}` automatically implements the trait `{}`",
            self.show_ty(tr.self_ty()),
            self.traits[tr.trait_id.0 as usize].decl.name
        );
        let span = self.trait_impls[idx].block.place();
        Some(RustError::new(Phase::Sema, span, message))
    }

    /// The error if the inherent impl `idx` is not one for a type of this crate.
    pub(super) fn foreign_impl_error(&mut self, idx: usize) -> Option<RustError> {
        let info = self.inherent_impl(idx).ok()?;
        let root = self.modules[self.generic_impls[idx].mod_id].crate_root;
        let message = match self.tys.kind(info.self_ty) {
            TyKind::Adt(id, _) if self.declares_type(root, *id) => return None,
            TyKind::Dyn(d) if matches!(&d.principal, Principal::Trait(t, _) if self.declares_trait(root, *t)) =>
            {
                return None;
            }
            TyKind::Error => return None,
            TyKind::Adt(..) | TyKind::Dyn(_) => {
                "cannot define inherent `impl` for a type outside of the crate where the type is \
                 defined"
            }
            TyKind::Param(..) | TyKind::Proj(..) | TyKind::Opaque(..) => {
                "no nominal type found for inherent implementation"
            }
            _ => "cannot define inherent `impl` for primitive types",
        };
        let span = self.generic_impls[idx].block.target.span;
        Some(RustError::new(Phase::Sema, span, message))
    }

    /// One error for each item of an inherent impl of the crates `of` whose name one of another
    /// impl for a common type has, too.
    pub(super) fn check_inherent_overlaps(
        &mut self,
        of: fn(&Self, usize) -> bool,
    ) -> Vec<RustError> {
        let mut by_name: HashMap<(Head, bool, String), Vec<(usize, Span)>> = HashMap::default();
        for i in 0..self.generic_impls.len() {
            if !of(self, self.generic_impls[i].mod_id) {
                continue;
            }
            let Some(head) = self
                .inherent_impl(i)
                .ok()
                .and_then(|x| self.head_of(x.self_ty))
            else {
                continue;
            };
            for item in &self.generic_impls[i].block.items {
                let (is_type, name) = match &item.kind {
                    ItemKind::Fn(f) => (false, &f.name),
                    ItemKind::Const(c) => (false, &c.name),
                    ItemKind::TypeAlias(a) => (true, &a.name),
                    _ => continue,
                };
                let key = (head, is_type, name.clone());
                by_name.entry(key).or_default().push((i, item.span));
            }
        }
        let mut known: HashMap<(usize, usize), bool> = HashMap::default();
        let mut errors = Vec::new();
        for ((_, _, name), items) in by_name {
            for (n, &(a, span)) in items.iter().enumerate() {
                let has_common = |s: &mut Self, b: usize| {
                    let found = known.get(&(a, b)).copied();
                    found.unwrap_or_else(|| {
                        let found = s.have_common_type(a, b);
                        known.insert((a, b), found);
                        found
                    })
                };
                let mut has_common = has_common;
                let others = items[n + 1..].iter().filter(|(b, _)| *b != a);
                if others.into_iter().any(|&(b, _)| has_common(self, b)) {
                    let message = alloc::format!("duplicate definitions with name `{name}`");
                    errors.push(RustError::new(Phase::Sema, span, message));
                    break;
                }
            }
        }
        errors.sort_by_key(|e| e.span.start());
        errors
    }

    /// The rules by which the crate `root` finds out whether impls overlap.
    fn comparing_impls(&mut self, root: usize) -> Cx<'_> {
        let mut cx = Cx::new(self, &[]);
        cx.coherence_of = Some(root);
        cx.binders = Binders::Compared;
        cx
    }

    /// Whether the two inherent impls apply to a common type.
    fn have_common_type(&mut self, a: usize, b: usize) -> bool {
        let (Ok(first), Ok(second)) = (self.inherent_impl(a), self.inherent_impl(b)) else {
            return false;
        };
        let root = self.modules[self.generic_impls[a].mod_id].crate_root;
        let mut cx = self.comparing_impls(root);
        let mut goals = Vec::new();
        let [first, second] = [first, second].map(|info| {
            let args = cx.fresh_args(&info.generics);
            let preds = info.preds.iter();
            goals.extend(preds.map(|p| p.subst(&mut cx.sema.tys, &args)));
            let ty = cx.sema.tys.subst(info.self_ty, &args);
            cx.normalize(ty)
        });
        let fits = cx.unify(first, second);
        let [first, second] =
            [first, second].map(|t| -> Args { Rc::new([Arg::Ty(cx.resolve(t))]) });
        fits && cx.can_be_exact(&first, &second) && cx.can_all_hold(goals)
    }

    /// The pairs of impls of one trait that apply to a common type, which coherence forbids
    /// (E0119), and of which one is in `among`. Those of which one specializes the other are not
    /// listed.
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
            for a in self.negative_impls(trait_id) {
                let others = blanket.iter().chain(heads.iter().flatten());
                pairs.extend(others.map(|&b| (a.min(b), a.max(b))));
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
        // A `default impl` makes no type implement the trait.
        let is_default = |i: usize| self.trait_impls[i].block.is_default;
        if is_default(a) || is_default(b) || self.are_ordered(a, b) {
            return None;
        }
        let root = self.crate_with_both((a, b));
        let mut cx = self.comparing_impls(root);
        let any = cx.fresh_trait_ref(trait_id);
        let first = cx.match_impl(a, &any)?;
        let args = cx.infer.resolve_args(&mut cx.sema.tys, &any.args).into();
        let common = TraitRef { trait_id, args };
        let second = cx.match_impl(b, &common)?;
        if !cx.probe(|cx| cx.is_impl_for(b, &common)) {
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
