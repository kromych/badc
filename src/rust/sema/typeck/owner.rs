//! The items with bodies, and the types of the bodies.

use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use super::super::constant::Queries;
use super::super::generics::{GenericFnId, GenericTypeId, GenericTypeKind};
use super::super::resolve::has_attr;
use super::super::{Sema, TraitId};
use super::body::{Body, BodyDecl, BodyTypes};
use super::defs::*;
use super::select::Cx;
use super::ty::{AdtId, Args, Ty};
use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::hir::ExternFnId;
use crate::rust::span::Span;

pub(crate) type Bodies = Queries<DefId, Rc<BodyTypes>>;

fn fn_of_item(item: &Item) -> Option<&FnDecl> {
    match &item.kind {
        ItemKind::Fn(f) => Some(f),
        _ => None,
    }
}

fn value_of_item(item: &Item) -> Option<&Rc<Expr>> {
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
            return (f.name.clone(), f.span);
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

    /// The module that declares the function `def`.
    pub(super) fn module_of_fn(&self, def: Def) -> Option<usize> {
        match def {
            Def::Free(g) => Some(self.generic_fns[g.0 as usize].mod_id),
            Def::Extern(id) => Some(self.extern_decls[id.0 as usize].0),
            Def::Inherent(i, _) => Some(self.generic_impls[i].mod_id),
            Def::ImplItem(i, _) => Some(self.trait_impls[i].mod_id),
            Def::Trait(t, _) => Some(self.traits[t.0 as usize].mod_id),
            _ => None,
        }
    }

    /// The expression that gives the constant or static `def` its value.
    fn value_of(&self, def: Def) -> Option<&Rc<Expr>> {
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

    /// The parameters and the body of `def`, if its declaration has a body.
    pub(crate) fn body_of(&self, def: Def) -> Option<(Rc<[FnParam]>, Body)> {
        if let Some(f) = self.fn_decl(def) {
            let body = Body::Block(Rc::clone(f.body.as_ref()?));
            return Some((Rc::clone(&f.params), body));
        }
        let value = Rc::clone(self.value_of(def)?);
        Some((Rc::new([]), Body::Value(value)))
    }

    /// The types of the body of `def`, in the type parameters of its declaration.
    pub(crate) fn body_types(&mut self, def: DefId) -> Res<Rc<BodyTypes>> {
        let cycle = |s: &Self| s.cycle_of(def, "the types in the body of");
        self.query(
            |s| &mut s.bodies,
            def,
            cycle,
            |s| {
                let start = std::time::Instant::now();
                let types = s.make_body_types(def);
                if std::env::var_os("BADC_RUST_TYPECK").is_some() {
                    let us = start.elapsed().as_micros();
                    let name = s.item_name(s.def(def)).0;
                    match &types {
                        Ok(_) => std::eprintln!("typeck: ok {us} `{name}`"),
                        Err(e) => {
                            let place = s.sources.place(e.span).unwrap_or_default();
                            std::eprintln!("typeck: ERR {us} `{name}` {place}: {}", e.message);
                        }
                    }
                }
                types.map(Rc::new)
            },
        )
    }

    fn make_body_types(&mut self, def: DefId) -> Res<BodyTypes> {
        self.with_body(def, |s, decl| s.check_body_types(decl))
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
        let found = self.with_body(owner, |s, decl| {
            let krate = Rc::clone(s.crate_of(decl.scope.mod_id));
            let mut cx = Cx::new(s, &decl.preds);
            cx.krate = Some(krate);
            super::borrows::check(&mut cx, &types, decl).map(|_| ())
        });
        found.ok()?;
        self.defs.closures.get(&id)?.held.clone()
    }

    /// Notes what the closure or coroutine `id` can hold while it waits. The body of an async
    /// closure is that of two futures.
    pub(super) fn set_held(&mut self, id: u32, held: Rc<[Ty]>) {
        let of_closure = match self.defs.unnamed[id as usize].kind {
            UnnamedKind::AsyncBody(closure) => self.defs.closures.get(&closure),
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
    fn with_body<R>(
        &mut self,
        def: DefId,
        f: impl FnOnce(&mut Self, &BodyDecl<'_>) -> Res<R>,
    ) -> Res<R> {
        let Some((params, body)) = self.body_of(self.def(def)) else {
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
            if let Err(e) = checked {
                errors.push(e.or_at(self.item_name(def).1));
            }
            errors.append(&mut self.more_errors);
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

    /// The errors in the types and bounds of this crate's items.
    fn check_own_declarations(&mut self) -> Vec<RustError> {
        let is_own = |s: &Self, mod_id: usize| s.modules[mod_id].crate_root == 0;
        let mut errors = Vec::new();
        let mut defs = Vec::new();
        let mut impls = Vec::new();
        for i in 0..self.trait_impls.len() {
            if is_own(self, self.trait_impls[i].mod_id) {
                impls.push(i);
                match self.trait_impl(i) {
                    Ok(_) => {
                        let items = 0..self.trait_impls[i].block.items.len() as u32;
                        defs.extend(items.map(|k| Def::ImplItem(i, k)));
                    }
                    Err(e) => errors.push(e.or_at(self.trait_impls[i].block.span)),
                }
            }
        }
        for i in 0..self.generic_impls.len() {
            if is_own(self, self.generic_impls[i].mod_id) {
                match self.inherent_impl(i) {
                    Ok(_) => {
                        let items = 0..self.generic_impls[i].block.items.len() as u32;
                        defs.extend(items.map(|k| Def::Inherent(i, k)));
                    }
                    Err(e) => errors.push(e.or_at(self.generic_impls[i].block.span)),
                }
            }
        }
        for i in 0..self.generic_types.len() {
            let gid = GenericTypeId(i as u32);
            let decl = &self.generic_types[i];
            let (is_alias, span) = (matches!(decl.kind, GenericTypeKind::Alias(_)), decl.span);
            if !is_own(self, decl.mod_id) {
                continue;
            }
            match is_alias {
                true => defs.push(Def::Alias(gid)),
                false => {
                    let checked = self.adt_info(AdtId::Generic(gid));
                    errors.extend(checked.err().map(|e| e.or_at(span)));
                }
            }
        }
        for i in 0..self.traits.len() {
            let tid = TraitId(i as u32);
            let (decl, mod_id) = (Rc::clone(&self.traits[i].decl), self.traits[i].mod_id);
            if !is_own(self, mod_id) {
                continue;
            }
            for (_, bound) in decl.self_bounds() {
                if let Bound::Trait(b) = bound
                    && let Some(id) = self.resolve_trait_path(&b.path, mod_id)
                    && self.collect_supertraits(id).contains(&tid)
                {
                    let message = alloc::format!(
                        "cycle detected when computing the super clauses of `{}`",
                        decl.name
                    );
                    errors.push(RustError::new(Phase::Sema, b.span, message));
                }
            }
            match self.trait_info(tid) {
                Ok(_) => {
                    let items = decl.items.iter().enumerate();
                    let items = items.filter(|(_, it)| !matches!(it, TraitItem::Type { .. }));
                    defs.extend(items.map(|(k, _)| Def::Trait(tid, k as u32)));
                }
                Err(e) => errors.push(e.or_at(decl.span)),
            }
        }
        for def in defs {
            let id = self.def_id(def);
            if let Err(e) = self.def_info(id) {
                errors.push(e.or_at(self.item_name(def).1));
            }
        }
        if errors.is_empty() {
            for &i in &impls {
                errors.extend(self.check_impl_items(i));
            }
            errors.extend(self.check_overlaps(Some(&impls)));
            errors.extend(self.check_bounds_of_declarations(is_own));
        }
        if errors.is_empty() {
            errors = self.lay_out_own_types();
        }
        errors
    }

    /// The bounds that the declarations of the crates `of` do not keep.
    pub(super) fn check_bounds_of_declarations(
        &mut self,
        of: fn(&Self, usize) -> bool,
    ) -> Vec<RustError> {
        let checks_lifetimes = self.config.checks_borrows;
        let mut errors = Vec::new();
        let plain = self.plain_types.keys().map(|&id| AdtId::Plain(id));
        let generic =
            (0..self.generic_types.len()).map(|i| AdtId::Generic(GenericTypeId(i as u32)));
        let types: Vec<AdtId> = plain.chain(generic).collect();
        for id in types {
            if self.adt_decl(id).is_ok_and(|d| of(self, d.mod_id)) {
                errors.extend(self.check_type_declaration(id));
                if checks_lifetimes {
                    errors.extend(self.field_lifetime_errors(id));
                }
            }
        }
        for i in 0..self.trait_impls.len() {
            if of(self, self.trait_impls[i].mod_id) {
                errors.extend(self.check_trait_header(i));
                errors.extend(self.check_impl_of_language(i));
                if checks_lifetimes {
                    errors.extend(self.impl_lifetime_errors(i));
                }
            }
        }
        for i in 0..self.generic_impls.len() {
            if of(self, self.generic_impls[i].mod_id) {
                errors.extend(self.check_inherent_header(i));
                if checks_lifetimes {
                    errors.extend(self.inherent_bound_errors(i));
                }
            }
        }
        for i in 0..self.traits.len() {
            if of(self, self.traits[i].mod_id) {
                errors.extend(self.check_trait_declaration(TraitId(i as u32)));
                if checks_lifetimes {
                    errors.extend(self.trait_bound_errors(TraitId(i as u32)));
                }
            }
        }
        for (def, mod_id) in self.all_items() {
            if of(self, mod_id) {
                let id = self.def_id(def);
                errors.extend(self.check_signature(id));
                if checks_lifetimes {
                    errors.extend(self.item_bound_errors(id));
                }
            }
        }
        if checks_lifetimes {
            errors.extend(self.lifetime_errors(of));
        }
        errors.sort_by_key(|e| e.span.start());
        errors.dedup_by(|a, b| (a.span, &a.message) == (b.span, &b.message));
        errors
    }

    /// Checks every body that the program and its libraries declare.
    pub(crate) fn check_all_bodies(&mut self) {
        for (def, _) in self.all_bodies() {
            let id = self.def_id(def);
            let _ = self.body_types(id);
        }
        let mut errors = self.import_errors(false);
        errors.extend(self.check_overlaps(None));
        for i in 0..self.trait_impls.len() {
            errors.extend(self.check_impl_items(i));
        }
        errors.extend(self.check_bounds_of_declarations(|_, _| true));
        for e in errors {
            let place = self.sources.place(e.span).unwrap_or_default();
            std::eprintln!("typeck: ERR 0 `impl` {} ({place})", e.message);
        }
    }

    /// The items with bodies, and the modules that they are in.
    fn all_bodies(&self) -> Vec<(Def, usize)> {
        let mut all = self.all_items();
        // The body of a function that the compiler expands is one for the old type checker.
        all.retain(|&(def, _)| {
            self.body_of(def).is_some() && !has_attr(self.attrs_of(def), "rustc_intrinsic")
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
