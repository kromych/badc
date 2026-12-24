//! The declarations that function bodies belong to, and the types of checked bodies.

use alloc::rc::Rc;
use alloc::vec::Vec;
use core::hash::{Hash, Hasher};

use hashbrown::HashMap;

use super::super::generics::GenericFnId;
use super::super::{FnId, PendingFn, Sema, TraitId};
use super::body::{BodyDecl, BodyTypes};
use super::defs::*;
use crate::rust::ast::*;
use crate::rust::diag::RustError;

/// The body itself, which all instances of its function share, and not an equal one. The types
/// of its expressions are found by their addresses, so it must live as long as they do.
struct BodyKey(Rc<Block>);

impl PartialEq for BodyKey {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for BodyKey {}

impl Hash for BodyKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        Rc::as_ptr(&self.0).hash(state);
    }
}

fn body_key(body: &Rc<Block>) -> BodyKey {
    BodyKey(Rc::clone(body))
}

#[derive(Default)]
pub(crate) struct Bodies {
    owners: HashMap<BodyKey, Def>,
    /// How many items of each table are in `owners`.
    free: usize,
    inherent: usize,
    impls: usize,
    traits: usize,
    types: HashMap<BodyKey, Res<Rc<BodyTypes>>>,
}

impl Sema {
    /// The declaration with this body, if it has type parameters or belongs to a trait.
    fn body_owner(&mut self, body: &Rc<Block>) -> Option<Def> {
        let mut out = core::mem::take(&mut self.bodies);
        let mut add = |f: &FnDecl, def: Def| {
            if let Some(b) = &f.body {
                out.owners.insert(body_key(b), def);
            }
        };
        for (i, f) in self.generic_fns.iter().enumerate().skip(out.free) {
            add(&f.decl, Def::Free(GenericFnId(i as u32)));
        }
        for (i, imp) in self.generic_impls.iter().enumerate().skip(out.inherent) {
            for (n, f) in fns_of(&imp.block) {
                add(f, Def::Inherent(i, n));
            }
        }
        for (i, imp) in self.trait_impls.iter().enumerate().skip(out.impls) {
            for (n, f) in fns_of(&imp.block) {
                add(f, Def::ImplMethod(i, n));
            }
        }
        for (i, t) in self.traits.iter().enumerate().skip(out.traits) {
            for (n, item) in t.decl.items.iter().enumerate() {
                if let TraitItem::Fn(f) = item {
                    add(f, Def::Trait(TraitId(i as u32), n as u32));
                }
            }
        }
        out.free = self.generic_fns.len();
        out.inherent = self.generic_impls.len();
        out.impls = self.trait_impls.len();
        out.traits = self.traits.len();
        let found = out.owners.get(&body_key(body)).copied();
        self.bodies = out;
        found
    }

    /// The types of the body of `pf`, in the type parameters of its declaration.
    pub(crate) fn body_types(&mut self, pf: &PendingFn) -> Res<Rc<BodyTypes>> {
        let Some(body) = &pf.decl.body else {
            return Err(self.type_error("the function has no body", self.tys.error));
        };
        if let Some(r) = self.bodies.types.get(&body_key(body)) {
            return r.clone();
        }
        let owner = self.body_owner(body);
        let start = std::time::Instant::now();
        // Names in the body must not mean the arguments of the instance.
        self.push_subst(Default::default());
        let types = self.make_body_types(pf, owner, body).map(Rc::new);
        self.pop_subst();
        if std::env::var_os("BADC_RUST_TYPECK").is_some() {
            let us = start.elapsed().as_micros();
            let file = &self.files[pf.file.0 as usize];
            let name = &pf.decl.name;
            match &types {
                Ok(_) => std::eprintln!("typeck: ok {us} `{name}`"),
                Err(e) => {
                    let at = file.line_map.line_col(e.span.start);
                    let (path, msg) = (&file.path, &e.message);
                    let (line, col) = (at.line, at.col);
                    std::eprintln!("typeck: ERR {us} `{name}` {path}:{line}:{col}: {msg}");
                }
            }
        }
        self.bodies.types.insert(body_key(body), types.clone());
        types
    }

    /// Checks every body that the crate being compiled declares, used or not.
    pub(crate) fn check_own_bodies(&mut self) -> Vec<RustError> {
        let mut errors = Vec::new();
        for pf in self.all_bodies() {
            if self.modules[pf.mod_id].crate_root == 0
                && let Err(e) = self.body_types(&pf)
            {
                errors.push(e.or_in(&self.files[pf.file.0 as usize].path));
            }
        }
        errors
    }

    /// Checks every body that the program and its libraries declare.
    pub(crate) fn check_all_bodies(&mut self) {
        for pf in self.all_bodies() {
            let _ = self.body_types(&pf);
        }
        for e in self.check_overlaps() {
            std::eprintln!("typeck: ERR 0 `impl` {}", e.message);
        }
    }

    fn all_bodies(&self) -> Vec<PendingFn> {
        let mut all = self.pending_fns.clone();
        let mut add = |mod_id, file, decl: &FnDecl| {
            all.push(PendingFn {
                mod_id,
                file,
                origin_file: None,
                self_ty: None,
                impl_trait_id: None,
                fn_id: FnId(0),
                decl: decl.clone(),
                subst: None,
                enclosing_generics: alloc::vec::Vec::new(),
                instance: None,
            });
        };
        for f in &self.generic_fns {
            add(f.mod_id, f.file, &f.decl);
        }
        for i in &self.generic_impls {
            fns_of(&i.block).for_each(|(_, f)| add(i.mod_id, i.file, f));
        }
        for i in &self.trait_impls {
            fns_of(&i.block).for_each(|(_, f)| add(i.mod_id, i.file, f));
        }
        for t in &self.traits {
            for item in &t.decl.items {
                if let TraitItem::Fn(f) = item {
                    add(t.mod_id, t.file, f);
                }
            }
        }
        all.retain(|pf| pf.decl.body.is_some());
        all
    }

    fn make_body_types(
        &mut self,
        pf: &PendingFn,
        owner: Option<Def>,
        body: &Rc<Block>,
    ) -> Res<BodyTypes> {
        let def = self.def_id(owner.unwrap_or(Def::Fn(pf.fn_id)));
        let info = self.def_info(def)?;
        let mut scope = Rc::clone(&info.scope);
        if owner.is_none() {
            scope = Rc::new(Scope {
                mod_id: pf.mod_id,
                self_ty: pf.self_ty.map(|t| self.ty_of(t)),
                ..Scope::default()
            });
        }
        self.check_body_types(&BodyDecl {
            scope,
            preds: Rc::clone(&info.preds),
            def: Some(def),
            params: &pf.decl.params,
            sig: info.sig.clone(),
            opaques: info.opaques.clone(),
            body,
        })
    }
}

fn fns_of(block: &ImplBlock) -> impl Iterator<Item = (u32, &FnDecl)> {
    let items = block.items.iter().enumerate();
    items.filter_map(|(n, it)| match &it.kind {
        ItemKind::Fn(f) => Some((n as u32, &**f)),
        _ => None,
    })
}
