//! The items with bodies, and the types of the bodies.

use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use super::super::constant::Queries;
use super::super::generics::{GenericFnId, GenericTypeId, GenericTypeKind};
use super::super::{Sema, TraitId};
use super::body::{Body, BodyDecl, BodyTypes};
use super::defs::*;
use super::select::Cx;
use super::ty::{AdtId, Args, Ty};
use crate::hash::HashSet;
use crate::rust::ast::*;
use crate::rust::diag::RustError;
use crate::rust::hir::ExternFnId;
use crate::rust::span::Span;
use crate::rust::types::TypeId;

pub(crate) type Bodies = Queries<DefId, Rc<BodyTypes>>;

fn fn_of_item(item: &Item) -> Option<&FnDecl> {
    match &item.kind {
        ItemKind::Fn(f) => Some(f),
        _ => None,
    }
}

fn value_of_item(item: &Item) -> Option<&Part<Expr>> {
    match &item.kind {
        ItemKind::Const(c) => Some(&c.init),
        _ => None,
    }
}

impl Sema {
    /// The path of a function, as messages have it.
    pub(crate) fn path_of(&mut self, id: DefId) -> String {
        let def = self.def(id);
        let name = self.item_name(def).0;
        let owner = match def {
            Def::Inherent(idx, _) => self.inherent_impl(idx),
            Def::ImplItem(idx, _) => self.trait_impl(idx),
            Def::Trait(id, _) => {
                let of = &self.traits[id.0 as usize].decl.name;
                return alloc::format!("{of}::{name}");
            }
            _ => return name,
        };
        match owner {
            Ok(info) => alloc::format!("{}::{name}", self.show_ty(info.self_ty)),
            Err(_) => name,
        }
    }

    /// The name and the place of the declaration of `def`.
    pub(crate) fn item_name(&self, def: Def) -> (String, Span) {
        if let Some(f) = self.fn_decl(def) {
            let span = match def {
                Def::ImplItem(i, _) if self.trait_impls[i].block.is_derived => {
                    self.trait_impls[i].block.place()
                }
                _ => f.span,
            };
            return (f.name.clone(), span);
        }
        let of_item = |it: &Item| match &it.kind {
            ItemKind::Const(c) => (c.name.clone(), c.span),
            ItemKind::TypeAlias(a) => (a.name.clone(), it.span),
            _ => (String::new(), it.span),
        };
        match def {
            Def::Alias(gid) => {
                let decl = &self.generic_types[gid.0 as usize];
                (decl.name.clone(), decl.span)
            }
            Def::Const(id) => {
                let decl = &self.constants.item(id).1;
                (decl.name.clone(), decl.span)
            }
            Def::Static(id) => {
                let decl = &self.constants.static_item(id).1;
                (decl.name.clone(), decl.span)
            }
            Def::Inherent(i, k) => of_item(&self.generic_impls[i].block.items[k as usize]),
            Def::ImplItem(i, k) => of_item(&self.trait_impls[i].block.items[k as usize]),
            Def::Trait(t, k) => match &self.traits[t.0 as usize].decl.items[k as usize] {
                TraitItem::Const { name, span, .. } | TraitItem::Type { name, span, .. } => {
                    (name.clone(), *span)
                }
                TraitItem::Fn(f) => (f.name.clone(), f.span),
            },
            Def::Ctor(..) => (String::from("constructor"), Span::DUMMY),
            Def::Extern(_) | Def::Free(_) => (String::new(), Span::DUMMY),
        }
    }

    /// Whether `def` is a constant and not a function.
    pub(crate) fn is_constant(&self, def: DefId) -> bool {
        let is_const = |it: &Item| matches!(it.kind, ItemKind::Const(_));
        match self.def(def) {
            Def::Const(_) => true,
            Def::Inherent(i, k) => is_const(&self.generic_impls[i].block.items[k as usize]),
            Def::ImplItem(i, k) => is_const(&self.trait_impls[i].block.items[k as usize]),
            Def::Trait(t, k) => {
                let items = &self.traits[t.0 as usize].decl.items;
                matches!(items[k as usize], TraitItem::Const { .. })
            }
            _ => false,
        }
    }

    /// The declaration of the function `def`.
    pub(crate) fn fn_decl(&self, def: Def) -> Option<&FnDecl> {
        match def {
            Def::Free(g) => Some(&self.generic_fns[g.0 as usize].decl),
            Def::Extern(id) => Some(&self.extern_decls[id.0 as usize].1),
            Def::Inherent(i, k) => fn_of_item(&self.generic_impls[i].block.items[k as usize]),
            Def::ImplItem(i, k) => fn_of_item(&self.trait_impls[i].block.items[k as usize]),
            Def::Trait(t, k) => match &self.traits[t.0 as usize].decl.items[k as usize] {
                TraitItem::Fn(f) => Some(f),
                _ => None,
            },
            _ => None,
        }
    }

    /// The module that declares the function or static `def`.
    pub(crate) fn module_of_item(&self, def: Def) -> Option<usize> {
        match def {
            Def::Static(id) => self.constants.module_of_static(id),
            Def::Free(g) => Some(self.generic_fns[g.0 as usize].mod_id),
            Def::Extern(id) => Some(self.extern_decls[id.0 as usize].0),
            Def::Inherent(i, _) => Some(self.generic_impls[i].mod_id),
            Def::ImplItem(i, _) => Some(self.trait_impls[i].mod_id),
            Def::Trait(t, _) => Some(self.traits[t.0 as usize].mod_id),
            _ => None,
        }
    }

    /// The expression that gives the constant or static `def` its value.
    fn value_of(&self, def: Def) -> Option<&Part<Expr>> {
        match def {
            Def::Const(id) => Some(&self.constants.item(id).1.init),
            Def::Static(id) => self.constants.static_item(id).1.init.as_ref(),
            Def::Inherent(i, k) => value_of_item(&self.generic_impls[i].block.items[k as usize]),
            Def::ImplItem(i, k) => value_of_item(&self.trait_impls[i].block.items[k as usize]),
            Def::Trait(t, k) => match &self.traits[t.0 as usize].decl.items[k as usize] {
                TraitItem::Const { default, .. } => default.as_ref(),
                _ => None,
            },
            _ => None,
        }
    }

    /// What messages call the function `def`.
    pub(super) fn kind_of_fn(&self, def: DefId) -> &'static str {
        let def = self.def(def);
        let first = self.fn_decl(def).and_then(|f| f.params.first());
        match (def, first) {
            (Def::Free(_) | Def::Extern(_), _) => "function",
            (_, Some(FnParam::SelfParam { .. })) => "method",
            _ => "associated function",
        }
    }

    /// Whether the declaration of `def` has a body.
    pub(crate) fn has_body(&self, def: Def) -> bool {
        match self.fn_decl(def) {
            Some(f) => f.body.is_some(),
            None => self.value_of(def).is_some(),
        }
    }

    /// The parameters and the body of `def`, if its declaration has a body.
    pub(crate) fn body_of(&self, def: Def) -> Res<Option<(Rc<[FnParam]>, Body)>> {
        if let Some(f) = self.fn_decl(def) {
            let Some(body) = &f.body else {
                return Ok(None);
            };
            return Ok(Some((Rc::clone(&f.params), Body::of(body)?)));
        }
        let value = self.value_of(def).map(Part::get).transpose()?;
        Ok(value.map(|value| (Rc::from([]), Body::Value(Rc::clone(value)))))
    }

    /// The types of the body of `def`, in the type parameters of its declaration.
    pub(crate) fn body_types(&mut self, def: DefId) -> Res<Rc<BodyTypes>> {
        let cycle = |s: &Self| s.cycle_of(def, "the types in the body of");
        self.query(
            |s| &mut s.bodies,
            def,
            cycle,
            |s| {
                s.with_body(def, |s, decl| s.check_body_types(decl))
                    .map(Rc::new)
            },
        )
    }

    /// The types of the values that the coroutine `id` can hold while it waits. None if the body
    /// that makes it is being checked, and they are not known yet.
    pub(super) fn held_by(&mut self, id: u32) -> Option<Rc<[Ty]>> {
        let def = self.defs.closures.get(&id)?;
        if let Some(held) = &def.held {
            return Some(Rc::clone(held));
        }
        let owner = def.owner?;
        let types = self.body_types(owner).ok()?;
        if self.defs.searched.contains(&owner) {
            return None;
        }
        self.defs.searched.push(owner);
        let found = self.with_body(owner, |s, decl| {
            let krate = Rc::clone(s.crate_of(decl.scope.mod_id));
            let mut cx = Cx::new(s, &decl.preds);
            cx.krate = Some(krate);
            super::borrows::check(&mut cx, &types, decl).map(|_| ())
        });
        self.defs.searched.pop();
        found.ok()?;
        self.defs.closures.get(&id)?.held.clone()
    }

    /// Notes what the closure or coroutine `id` can hold while it waits. The body of an async
    /// closure is that of two futures.
    pub(super) fn set_held(&mut self, id: u32, held: Rc<[Ty]>) {
        let of_closure = match self.defs.unnamed[id as usize].kind {
            UnnamedKind::AsyncBody { of: closure, .. } => self.defs.closures.get(&closure),
            _ => None,
        };
        let futures = of_closure.and_then(|c| c.futures);
        let ids = futures.map_or([id; 2], |f| [f.lent, f.owned]);
        for id in ids {
            if let Some(def) = self.defs.closures.get_mut(&id) {
                Rc::make_mut(def).held = Some(Rc::clone(&held));
            }
        }
    }

    /// Calls `f` with the declaration of `def` and its body.
    pub(super) fn with_body<R>(
        &mut self,
        def: DefId,
        f: impl FnOnce(&mut Self, &BodyDecl<'_>) -> Res<R>,
    ) -> Res<R> {
        let Some((params, body)) = self.body_of(self.def(def))? else {
            let (name, span) = self.item_name(self.def(def));
            let message = alloc::format!("`{name}` has no body");
            return Err(RustError::new(
                crate::rust::diag::Phase::Sema,
                span,
                message,
            ));
        };
        let info = self.def_info(def)?;
        let decl = BodyDecl {
            scope: Rc::clone(&info.scope),
            preds: Rc::clone(&info.preds),
            def: Some(def),
            params: &params,
            sig: info.sig.clone(),
            opaques: info.opaques.clone(),
            body: &body,
        };
        f(self, &decl)
    }

    /// Checks every body that the crate being compiled declares, used or not, and evaluates its
    /// constants and statics.
    pub(crate) fn check_own_bodies(&mut self) -> Vec<RustError> {
        let mut errors = self.check_own_declarations();
        errors.extend(self.check_own_aliases());
        let mut own = Vec::new();
        for (def, mod_id) in self.all_bodies() {
            if self.modules[mod_id].crate_root != 0 {
                continue;
            }
            let id = self.def_id(def);
            let checked = match def {
                Def::Const(_) | Def::Static(_) => {
                    self.const_value(id, &Args::default()).map(|_| ())
                }
                _ => self.body_types(id).map(|_| ()),
            };
            self.found(&mut errors, checked.err(), |s| s.item_name(def).1);
            own.push(id);
        }
        if errors.is_empty() {
            errors = self.check_recursive_results(&own);
        }
        for e in self.check_type_constants() {
            let is_same = |f: &RustError| (f.span, &f.message) == (e.span, &e.message);
            if !errors.iter().any(is_same) {
                errors.push(e);
            }
        }
        errors
    }

    /// Adds the errors of an item and those that its check met on the way. What has no place
    /// gets that of the item.
    fn found(
        &mut self,
        errors: &mut Vec<RustError>,
        own: impl IntoIterator<Item = RustError>,
        place: impl FnOnce(&Self) -> Span,
    ) {
        let others = core::mem::take(&mut self.more_errors);
        let all = own.into_iter().chain(others);
        let (follow, mut all): (Vec<_>, Vec<_>) = all.partition(|e| e.is_consequence);
        if !follow.is_empty() || !all.is_empty() {
            let span = place(self);
            let first = follow.into_iter().next().map(|e| e.or_at(span));
            self.left_out = self.left_out.take().or(first);
            errors.extend(all.drain(..).map(|e| e.or_at(span)));
        }
    }

    /// The errors in the types and bounds of this crate's items.
    fn check_own_declarations(&mut self) -> Vec<RustError> {
        let is_own = |s: &Self, mod_id: usize| s.modules[mod_id].crate_root == 0;
        let mut errors = Vec::new();
        let mut defs = Vec::new();
        let mut impls = Vec::new();
        for i in 0..self.trait_impls.len() {
            if is_own(self, self.trait_impls[i].mod_id) {
                impls.push(i);
                let known = self.trait_impl(i);
                if known.is_ok() {
                    let items = 0..self.trait_impls[i].block.items.len() as u32;
                    defs.extend(items.map(|k| Def::ImplItem(i, k)));
                }
                self.found(&mut errors, known.err(), |s| s.trait_impls[i].block.place());
            }
        }
        for i in 0..self.generic_impls.len() {
            if is_own(self, self.generic_impls[i].mod_id) {
                let known = self.inherent_impl(i);
                if known.is_ok() {
                    let items = 0..self.generic_impls[i].block.items.len() as u32;
                    defs.extend(items.map(|k| Def::Inherent(i, k)));
                }
                self.found(&mut errors, known.err(), |s| {
                    s.generic_impls[i].block.place()
                });
            }
        }
        let mut plain: Vec<TypeId> = self.plain_types.keys().copied().collect();
        plain.sort_unstable();
        for id in plain.into_iter().map(AdtId::Plain) {
            if self.is_own(id) {
                let error = self.adt_info(id).and(self.adt_preds(id)).err();
                self.found(&mut errors, error, |s| s.place_of_type(id));
            }
        }
        for i in 0..self.generic_types.len() {
            let gid = GenericTypeId(i as u32);
            let decl = &self.generic_types[i];
            let (is_alias, span) = (
                matches!(decl.kind, GenericTypeKind::Alias { .. }),
                decl.span,
            );
            if !is_own(self, decl.mod_id) {
                continue;
            }
            match is_alias {
                true => defs.push(Def::Alias(gid)),
                false => {
                    let id = AdtId::Generic(gid);
                    let error = self.adt_info(id).and(self.adt_preds(id)).err();
                    self.found(&mut errors, error, |_| span);
                }
            }
        }
        for i in 0..self.traits.len() {
            let tid = TraitId(i as u32);
            let decl = Rc::clone(&self.traits[i].decl);
            if !is_own(self, self.traits[i].mod_id) {
                continue;
            }
            let known = self.trait_info(tid);
            if known.is_ok() {
                let items = decl.items.iter().enumerate();
                let items = items.filter(|(_, it)| !matches!(it, TraitItem::Type { .. }));
                defs.extend(items.map(|(k, _)| Def::Trait(tid, k as u32)));
            }
            self.found(&mut errors, known.err(), |_| decl.span);
        }
        // Nothing else looks at the types of foreign statics, which have no values.
        let foreign = self.constants.all().filter(|&(def, mod_id)| {
            matches!(def, Def::Static(_)) && is_own(self, mod_id) && !self.has_body(def)
        });
        let mut foreign: Vec<Def> = foreign.map(|(def, _)| def).collect();
        foreign.sort_by_key(|&def| self.item_name(def).1.start());
        defs.extend(foreign);
        for def in defs {
            let id = self.def_id(def);
            let error = self.def_info(id).err();
            self.found(&mut errors, error, |s| s.item_name(def).1);
        }
        let first = errors.len();
        for &i in &impls {
            let own = self.check_impl_items(i);
            self.found(&mut errors, own, |s| s.trait_impls[i].block.place());
        }
        // Without errors, the items of an impl can be used as those of its trait.
        self.defs.has_wrong_items = errors.len() > first;
        if !self.defs.has_wrong_items {
            errors.extend(self.check_bounds_of_declarations(is_own));
        }
        impls.retain(|&i| {
            let of = &self.trait_impls[i];
            errors.extend(self.safety_error(of.trait_id, &of.block));
            let error = self
                .orphan_error(i)
                .or_else(|| self.automatic_impl_error(i));
            let is_allowed = error.is_none();
            errors.extend(error);
            is_allowed
        });
        for i in 0..self.generic_impls.len() {
            if is_own(self, self.generic_impls[i].mod_id) {
                errors.extend(self.safety_error(None, &self.generic_impls[i].block));
                errors.extend(self.foreign_impl_error(i));
            }
        }
        errors.extend(self.check_overlaps(Some(&impls)));
        errors.extend(self.check_inherent_overlaps(is_own));
        if errors.is_empty() {
            return self.lay_out_own_types();
        }
        // Whatever uses an item that has an error gets the same one.
        errors.sort_by_key(|e| e.span.start());
        let mut seen = HashSet::default();
        errors.retain(|e| seen.insert((e.span, e.message.clone())));
        errors
    }

    fn place_of_type(&self, id: AdtId) -> Span {
        self.adt_decl(id).map_or(Span::DUMMY, |d| d.span)
    }

    /// The bounds that the declarations of the crates `of` do not keep.
    pub(super) fn check_bounds_of_declarations(
        &mut self,
        of: fn(&Self, usize) -> bool,
    ) -> Vec<RustError> {
        let mut errors = Vec::new();
        let plain = self.plain_types.keys().map(|&id| AdtId::Plain(id));
        let generic =
            (0..self.generic_types.len()).map(|i| AdtId::Generic(GenericTypeId(i as u32)));
        let types: Vec<AdtId> = plain.chain(generic).collect();
        for id in types {
            if self.adt_decl(id).is_ok_and(|d| of(self, d.mod_id)) {
                let mut own = self.check_type_declaration(id);
                own.extend(self.field_lifetime_errors(id));
                self.found(&mut errors, own, |s| s.place_of_type(id));
            }
        }
        for i in 0..self.generic_types.len() {
            let decl = &self.generic_types[i];
            if matches!(decl.kind, GenericTypeKind::Alias { .. }) && of(self, decl.mod_id) {
                let own = self.check_alias(GenericTypeId(i as u32));
                self.found(&mut errors, own, |s| s.generic_types[i].span);
            }
        }
        for i in 0..self.trait_impls.len() {
            if of(self, self.trait_impls[i].mod_id) {
                let mut own = self.check_trait_header(i);
                own.extend(self.check_impl_of_language(i));
                own.extend(self.impl_lifetime_errors(i));
                self.found(&mut errors, own, |s| s.trait_impls[i].block.place());
            }
        }
        for i in 0..self.generic_impls.len() {
            if of(self, self.generic_impls[i].mod_id) {
                let mut own = self.check_inherent_header(i);
                own.extend(self.inherent_bound_errors(i));
                self.found(&mut errors, own, |s| s.generic_impls[i].block.place());
            }
        }
        for i in 0..self.traits.len() {
            if of(self, self.traits[i].mod_id) {
                let mut own = self.check_trait_declaration(TraitId(i as u32));
                own.extend(self.trait_bound_errors(TraitId(i as u32)));
                own.extend(self.missing_clause_errors(TraitId(i as u32)));
                self.found(&mut errors, own, |s| s.traits[i].decl.span);
            }
        }
        for (def, mod_id) in self.all_items() {
            if of(self, mod_id) {
                let id = self.def_id(def);
                let mut own = self.check_signature(id);
                own.extend(self.item_bound_errors(id));
                self.found(&mut errors, own, |s| s.item_name(def).1);
            }
        }
        errors.extend(self.lifetime_errors(of));
        errors.sort_by_key(|e| e.span.start());
        errors.dedup_by(|a, b| (a.span, &a.message) == (b.span, &b.message));
        errors
    }

    /// The items with bodies, and the modules that they are in.
    pub(super) fn all_bodies(&self) -> Vec<(Def, usize)> {
        let mut all = self.all_items();
        // The body of a function that the compiler expands is one for the old type checker.
        all.retain(|&(def, _)| {
            self.has_body(def) && !has_attr(self.attrs_of(def), "rustc_intrinsic")
        });
        all
    }

    /// The functions, constants, and statics, and the modules that they are in.
    pub(super) fn all_items(&self) -> Vec<(Def, usize)> {
        let mut all: Vec<(Def, usize)> = self.constants.all().collect();
        for (i, (mod_id, _)) in self.extern_decls.iter().enumerate() {
            all.push((Def::Extern(ExternFnId(i as u32)), *mod_id));
        }
        for (i, f) in self.generic_fns.iter().enumerate() {
            all.push((Def::Free(GenericFnId(i as u32)), f.mod_id));
        }
        for (i, imp) in self.generic_impls.iter().enumerate() {
            let items = 0..imp.block.items.len() as u32;
            all.extend(items.map(|k| (Def::Inherent(i, k), imp.mod_id)));
        }
        for (i, imp) in self.trait_impls.iter().enumerate() {
            let items = 0..imp.block.items.len() as u32;
            all.extend(items.map(|k| (Def::ImplItem(i, k), imp.mod_id)));
        }
        for (i, t) in self.traits.iter().enumerate() {
            let id = TraitId(i as u32);
            let items = 0..t.decl.items.len() as u32;
            all.extend(items.map(|k| (Def::Trait(id, k), t.mod_id)));
        }
        all
    }
}
