//! The items with bodies, and the types of the bodies.

use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use super::super::Sema;
use super::super::constant::Queries;
use super::super::generics::GenericFnId;
use super::body::{Body, BodyDecl, BodyTypes};
use super::defs::*;
use super::ty::Args;
use crate::rust::ast::*;
use crate::rust::diag::RustError;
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
            Def::Builtin(class, _) => (alloc::format!("{class:?}"), Span::DUMMY),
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
        self.check_body_types(&BodyDecl {
            scope: Rc::clone(&info.scope),
            preds: Rc::clone(&info.preds),
            def: Some(def),
            params: &params,
            sig: info.sig.clone(),
            opaques: info.opaques.clone(),
            body: &body,
        })
    }

    /// Checks every body that the crate being compiled declares, used or not, and evaluates its
    /// constants and statics.
    pub(crate) fn check_own_bodies(&mut self) -> Vec<RustError> {
        let mut errors = self.check_own_aliases();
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
        }
        errors
    }

    /// Checks every body that the program and its libraries declare.
    pub(crate) fn check_all_bodies(&mut self) {
        for (def, _) in self.all_bodies() {
            let id = self.def_id(def);
            let _ = self.body_types(id);
        }
        for e in self.check_overlaps() {
            std::eprintln!("typeck: ERR 0 `impl` {}", e.message);
        }
    }

    /// The items with bodies, and the modules that they are in.
    fn all_bodies(&self) -> Vec<(Def, usize)> {
        let mut all: Vec<(Def, usize)> = self.constants.all().collect();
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
            let id = super::super::TraitId(i as u32);
            let items = 0..t.decl.items.len() as u32;
            all.extend(items.map(|k| (Def::Trait(id, k), t.mod_id)));
        }
        all.retain(|&(def, _)| self.body_of(def).is_some());
        all
    }
}
