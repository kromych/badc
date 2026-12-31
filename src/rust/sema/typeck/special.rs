//! Impls that specialize others: those for a part of the types that another one is for. Each item
//! that they do not have is that of the nearest impl which has it.

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::cmp::Reverse;

use super::super::Sema;
use super::select::{Binders, Cx, Holds};
use super::ty::{Arg, Symbol, TraitRef};
use crate::rust::ast::{Item, ItemKind};
use crate::rust::diag::{Phase, RustError};

/// The features that turn specialization on.
const FEATURES: [&str; 2] = ["specialization", "min_specialization"];

fn name_of(item: &Item) -> Option<&str> {
    match &item.kind {
        ItemKind::Fn(f) => Some(&f.name),
        ItemKind::Const(c) => Some(&c.name),
        ItemKind::TypeAlias(a) => Some(&a.name),
        _ => None,
    }
}

impl Sema {
    /// The impls that the impl `idx` specializes, the nearest first.
    pub(super) fn specialized(&mut self, idx: usize) -> Rc<[usize]> {
        if let Some(known) = self.defs.specialized.get(&idx) {
            return Rc::clone(known);
        }
        // None is a parent of itself.
        self.defs.specialized.insert(idx, Rc::new([]));
        let mut found = self.find_specialized(idx);
        found.sort_by_key(|&parent| Reverse(self.specialized(parent).len()));
        let found: Rc<[usize]> = found.into();
        self.defs.specialized.insert(idx, Rc::clone(&found));
        found
    }

    fn find_specialized(&mut self, idx: usize) -> Vec<usize> {
        let krate = self.crate_of(self.trait_impls[idx].mod_id);
        let is_on = FEATURES.iter().any(|&f| krate.features.contains(f));
        if !is_on && !self.is_library(krate) {
            return Vec::new();
        }
        let Ok(info) = self.trait_impl(idx) else {
            return Vec::new();
        };
        let Some(tr) = &info.trait_ref else {
            return Vec::new();
        };
        let head = self.head_of(tr.self_ty());
        let mut others = self.impls_for(tr.trait_id, head, false);
        // The library does not turn features on, and marks what it specializes.
        others.retain(|&i| i != idx && (is_on || self.trait_impls[i].block.has_defaults()));
        others.retain(|&other| {
            let mut cx = Cx::new(self, &info.preds);
            cx.binders = Binders::Compared;
            cx.impl_holds(other, tr, 0) == Holds::Yes
        });
        others
    }

    /// Whether one of the two impls specializes the other, but not both do.
    pub(super) fn are_ordered(&mut self, a: usize, b: usize) -> bool {
        self.specialized(a).contains(&b) != self.specialized(b).contains(&a)
    }

    /// The nearest impl that has the item `name` which the impl `idx` lacks, and the number of
    /// the item there.
    pub(super) fn inherited(&mut self, idx: usize, name: &str) -> Option<(usize, u32)> {
        self.specialized(idx).iter().find_map(|&parent| {
            let items = &self.trait_impls[parent].block.items;
            let k = items.iter().position(|it| name_of(it) == Some(name))?;
            Some((parent, k as u32))
        })
    }

    /// Whether other impls can have their own form of the item `k` of the impl `idx`.
    fn is_open(&self, (idx, k): (usize, u32)) -> bool {
        let block = &self.trait_impls[idx].block;
        block.is_default || block.items[k as usize].is_default
    }

    /// Whether the impl `idx` can have its own form of the item `name`. An impl that leaves the
    /// item out has that of its parent for good, unless it is a `default impl`.
    fn can_replace(&mut self, idx: usize, name: &str) -> bool {
        for &parent in &*self.specialized(idx) {
            let block = &self.trait_impls[parent].block;
            match block.items.iter().position(|it| name_of(it) == Some(name)) {
                Some(k) => return self.is_open((parent, k as u32)),
                None if block.is_default => {}
                None => return false,
            }
        }
        true
    }

    /// The errors for the items of the impl `idx` that replace one which is not `default` (E0520).
    pub(super) fn check_replaced(&mut self, idx: usize) -> Vec<RustError> {
        let block = Rc::clone(&self.trait_impls[idx].block);
        let mut errors = Vec::new();
        for item in &block.items {
            let Some(name) = name_of(item) else { continue };
            if !self.can_replace(idx, name) {
                let message = format!(
                    "`{name}` specializes an item from a parent `impl`, but that item is not \
                     marked `default`"
                );
                errors.push(RustError::new(Phase::Sema, item.span, message));
            }
        }
        errors
    }
}

impl Cx<'_> {
    /// The impl among those that apply to a type which specializes all others.
    pub(super) fn most_special(&mut self, impls: &[usize]) -> Option<usize> {
        impls.iter().copied().find(|&idx| {
            let parents = self.sema.specialized(idx);
            impls.iter().all(|i| *i == idx || parents.contains(i))
        })
    }

    /// The impl that says what the associated type `name` is for the types of `tr`, to which the
    /// impl `idx` with the arguments `args` applies, and its arguments. There is none if other
    /// impls can say something else for a part of the types.
    pub(super) fn assoc_owner(
        &mut self,
        (idx, args): (usize, Vec<Arg>),
        name: Symbol,
        tr: &TraitRef,
    ) -> Option<(usize, Vec<Arg>)> {
        let text = String::from(self.sema.tys.name(name));
        let items = &self.sema.trait_impls[idx].block.items;
        if let Some(k) = items.iter().position(|it| name_of(it) == Some(&text)) {
            let is_known = self.reveals || !self.sema.is_open((idx, k as u32));
            return is_known.then_some((idx, args));
        }
        // An impl without the item has that of its parent for good.
        match self.sema.inherited(idx, &text) {
            Some((parent, _)) => Some((parent, self.match_impl(parent, tr)?)),
            None => Some((idx, args)),
        }
    }
}
