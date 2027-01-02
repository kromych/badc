//! The functions and statics that an object has although nothing in it refers to them: those with a
//! symbol of their own, and what other crates can use of a library.

use alloc::rc::Rc;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use super::generics::GenericFnId;
use super::mangling::{Mangler, first_closure};
use super::resolve::{attr_str, inline_of};
use super::scope::{TypeName, ValueName};
use super::typeck::defs::{AdtKind, Def, Res, UnnamedKind};
use super::typeck::infer::parts;
use super::typeck::ty::{AdtId, Arg, Pred, Principal, Ty, TyKind};
use super::{FnId, GlobalId, HashSet, Sema, TraitId};
use crate::rust::ast::{Attr, ImplBlock, ItemKind, Vis, has_attr};
use crate::rust::hir::{HirGlobal, HirGlobalDef, Inline, LinkName};

pub(super) fn is_exported(attrs: &[Attr]) -> bool {
    has_attr(attrs, "no_mangle") || attr_str(attrs, "export_name").is_some()
}

/// Something to which the names and the types of a library lead.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Part {
    Module(usize),
    Adt(AdtId),
    Trait(TraitId),
    Item(Def),
    Type(Ty),
}

/// What other crates can use.
#[derive(Default)]
struct Public {
    found: HashSet<Part>,
    /// Those whose own parts are not looked at yet.
    open: Vec<Part>,
}

impl Public {
    fn add(&mut self, part: Part) {
        if self.found.insert(part) {
            self.open.push(part);
        }
    }

    fn add_types<'a>(&mut self, types: impl IntoIterator<Item = &'a Ty>) {
        types.into_iter().for_each(|&ty| self.add(Part::Type(ty)));
    }

    fn add_args(&mut self, args: &[Arg]) {
        let types = args.iter().filter_map(Arg::ty);
        types.for_each(|ty| self.add(Part::Type(ty)));
    }

    fn add_bounds(&mut self, bounds: &[Pred]) {
        for bound in bounds {
            match bound {
                Pred::Trait(of) => {
                    self.add(Part::Trait(of.trait_id));
                    self.add_args(&of.args);
                }
                Pred::Proj(of, ty) => self.add_types([of, ty]),
                Pred::Fn(f) => self.add_types(f.params.iter().chain([&f.callee, &f.ret])),
            }
        }
    }
}

impl Sema {
    /// Whether the crate is a library: it has no `main`, and does not say that something else
    /// starts it (Reference, `crate.main` and `crate.no_main`).
    fn is_library_crate(&self) -> bool {
        let is_program = self.crates.get(&0).is_some_and(|own| own.is_no_main);
        self.entry_fn.is_none() && !is_program
    }

    /// Makes the functions and statics that nothing has to refer to. Those of a library that other
    /// crates can use get a symbol, if they have none of their own. The rest of it is made for the
    /// errors in it.
    pub(super) fn instantiate_items(&mut self) -> Res<()> {
        let is_library = self.is_library_crate();
        let public = match is_library && self.config.public_items {
            true => self.public_items(),
            false => HashSet::default(),
        };
        let mangler = Mangler::new(self);
        for def in self.functions_without_users(is_library) {
            // Nothing can call one whose bounds do not hold.
            let id = self.def_id(def);
            let info = self.def_info(id);
            if !info.is_ok_and(|info| self.all_hold(&info.preds)) {
                continue;
            }
            let f = self.plain_instance(def)?;
            self.requests.without_users.push(f);
            if !public.contains(&def) {
                continue;
            }
            let symbol = mangler.symbol(self, def)?;
            if let Some(poll) = self.body_of_async(def, f) {
                self.requests.without_users.push(poll);
                self.set_symbol(poll, first_closure(&symbol));
            }
            self.set_symbol(f, symbol);
        }
        for id in self.statics_without_users(is_library) {
            self.use_static(id)?;
            let def = Def::Static(id);
            if !public.contains(&def) {
                continue;
            }
            let symbol = mangler.symbol(self, def)?;
            if let HirGlobalDef::Here { link_name, .. } = &mut self.globals[id.0 as usize].def
                && !link_name.is_external()
            {
                *link_name = LinkName::Public(symbol);
            }
        }
        Ok(())
    }

    fn set_symbol(&mut self, f: FnId, symbol: String) {
        let sig = &mut self.fn_sigs[f.0 as usize];
        Arc::make_mut(&mut sig.head).link_name = LinkName::Public(symbol);
    }

    /// The function with the body of `def` if that is an `async fn`. The function `f` itself only
    /// makes the future. An error in the body is one of the crate, which reports it.
    fn body_of_async(&mut self, def: Def, f: FnId) -> Option<FnId> {
        let def = self.def_id(def);
        let state = self.fn_sigs[f.0 as usize].ret;
        let ty = self.ty_of(state);
        let TyKind::Coroutine(id, _) = *self.tys.kind(ty) else {
            return None;
        };
        match self.defs.unnamed[id as usize].kind {
            UnnamedKind::AsyncFn(Some(of)) if of == def => Some(self.future_fns(state).ok()?.poll),
            _ => None,
        }
    }

    /// The exported functions, and all of a library, without those that have type parameters.
    fn functions_without_users(&self, is_library: bool) -> Vec<Def> {
        let is_root = |def: Def, attrs: &[Attr]| {
            self.fn_decl(def)
                .is_some_and(|f| f.generics.is_empty() && f.body.is_some())
                && (is_exported(attrs) || is_library && self.is_own_item(def))
        };
        let mut found = Vec::new();
        for (i, f) in self.generic_fns.iter().enumerate() {
            let def = Def::Free(GenericFnId(i as u32));
            found.extend(Some(def).filter(|&def| is_root(def, &f.attrs)));
        }
        let mut of_impl = |block: &ImplBlock, def: &dyn Fn(u32) -> Def| {
            let items = block.items.iter().filter(|_| block.generics.is_empty());
            let defs = items.zip(0..).map(|(item, k)| (def(k), item));
            let defs = defs.filter(|(def, item)| is_root(*def, &item.attrs));
            found.extend(defs.map(|(def, _)| def));
        };
        for (i, imp) in self.generic_impls.iter().enumerate() {
            of_impl(&imp.block, &|k| Def::Inherent(i, k));
        }
        for (i, imp) in self.trait_impls.iter().enumerate() {
            of_impl(&imp.block, &|k| Def::ImplItem(i, k));
        }
        found
    }

    /// The exported statics, those with `#[used]`, and all of a library.
    fn statics_without_users(&self, is_library: bool) -> Vec<GlobalId> {
        let is_own = |g: &HirGlobal| !g.is_extern() && self.is_own_item(Def::Static(g.id));
        let found = self.globals.iter();
        let found = found.filter(|&g| g.is_root() || is_library && is_own(g));
        found.map(|g| g.id).collect()
    }

    fn is_own_item(&self, def: Def) -> bool {
        let module = self.module_of_item(def);
        module.is_some_and(|m| self.modules[m].crate_root == 0)
    }

    /// The functions and statics of this crate that get a symbol because others can use them:
    /// those that others can name, the methods of types of which they can have a value, and the
    /// functions of the impls of traits, which a use of the trait can reach whatever the type is.
    /// Another crate has instances of its own of what has `#[inline]`, as derived code has.
    fn public_items(&mut self) -> HashSet<Def> {
        let mut public = Public::default();
        public.add(Part::Module(0));
        while !public.open.is_empty() {
            while let Some(part) = public.open.pop() {
                // What is wrong with an item is an error of the crate, used or not.
                let _ = self.add_parts(part, &mut public);
            }
            self.add_impls(&mut public);
        }
        let named = public.found.into_iter().filter_map(|part| match part {
            Part::Item(def) => Some(def),
            _ => None,
        });
        let of_impls = self.trait_impls.iter().enumerate().flat_map(|(i, imp)| {
            let items = imp.block.items.iter().filter(|_| !imp.block.is_derived);
            (0..).zip(items).map(move |(k, _)| Def::ImplItem(i, k))
        });
        let has_symbol = |&def: &Def| {
            let attrs = self.attrs_of(def);
            let is_inline = matches!(inline_of(attrs), Inline::Hint | Inline::Always);
            self.is_own_item(def) && !is_inline && !is_exported(attrs)
        };
        named.chain(of_impls).filter(has_symbol).collect()
    }

    fn add_parts(&mut self, part: Part, to: &mut Public) -> Res<()> {
        match part {
            Part::Module(m) if self.modules[m].crate_root == 0 => {
                let (types, values) = (self.public_names(m), self.public_names(m));
                for name in types {
                    match name {
                        TypeName::Module(m) => to.add(Part::Module(m)),
                        TypeName::Adt(id) | TypeName::Variant(id, _) => to.add(Part::Adt(id)),
                        TypeName::Alias(id) => to.add(Part::Item(Def::Alias(id))),
                        TypeName::Trait(id) => to.add(Part::Trait(id)),
                        TypeName::Primitive(_) => {}
                    }
                }
                for name in values {
                    to.add(match name {
                        ValueName::Const(id) => Part::Item(Def::Const(id)),
                        ValueName::Static(id) => Part::Item(Def::Static(id)),
                        ValueName::Fn(def) => Part::Item(def),
                        ValueName::Ctor(id, _) => Part::Adt(id),
                    });
                }
            }
            Part::Adt(id) if self.is_own(id) => {
                to.add_bounds(&self.adt_preds(id)?);
                let info = self.adt_info(id)?;
                let fields = info.variants.iter().flat_map(|v| &v.fields);
                let is_enum = info.kind == AdtKind::Enum;
                let fields = fields.filter(|f| is_enum || f.vis == Vis::Pub);
                to.add_types(fields.map(|f| &f.ty));
            }
            Part::Trait(id) if self.is_own_trait(id) => {
                to.add_bounds(&self.trait_info(id)?.supers);
                let items = self.traits[id.0 as usize].decl.items.len();
                (0..items as u32).for_each(|k| to.add(Part::Item(Def::Trait(id, k))));
            }
            Part::Item(def) => {
                let id = self.def_id(def);
                let info = self.def_info(id)?;
                to.add_types(info.sig.params.iter().chain([&info.sig.ret]));
                to.add_bounds(&info.preds);
                info.opaques.iter().for_each(|bounds| to.add_bounds(bounds));
            }
            Part::Type(ty) => {
                match self.tys.kind(ty) {
                    TyKind::Adt(id, _) => to.add(Part::Adt(*id)),
                    TyKind::Proj(id, ..) => to.add(Part::Trait(*id)),
                    TyKind::Dyn(d) => {
                        if let Principal::Trait(id, _) = d.principal {
                            to.add(Part::Trait(id));
                        }
                    }
                    _ => {}
                }
                parts(self.tys.kind(ty), &mut |part| to.add(Part::Type(part)));
            }
            Part::Module(_) | Part::Adt(_) | Part::Trait(_) => {}
        }
        Ok(())
    }

    fn is_own_trait(&self, id: TraitId) -> bool {
        self.modules[self.traits[id.0 as usize].mod_id].crate_root == 0
    }

    /// Adds the items of the impls for the types that are public: functions and constants that
    /// are so themselves, and the associated types of public traits.
    fn add_impls(&mut self, to: &mut Public) {
        for i in 0..self.generic_impls.len() {
            let imp = &self.generic_impls[i];
            if self.modules[imp.mod_id].crate_root != 0 {
                continue;
            }
            let (mod_id, block) = (imp.mod_id, Rc::clone(&imp.block));
            let Ok(info) = self.inherent_impl(i) else {
                continue;
            };
            if self.is_public(info.self_ty, to) {
                let items = block.items.iter().zip(0..);
                let items = items.filter(|(item, _)| self.is_public_name(mod_id, item.vis));
                items.for_each(|(_, k)| to.add(Part::Item(Def::Inherent(i, k))));
            }
        }
        for i in 0..self.trait_impls.len() {
            let imp = &self.trait_impls[i];
            if self.modules[imp.mod_id].crate_root != 0 || imp.trait_id.is_none() {
                continue;
            }
            let block = Rc::clone(&imp.block);
            let Ok(info) = self.trait_impl(i) else {
                continue;
            };
            let of = info.trait_ref.as_ref().map(|of| of.trait_id);
            let is_public = |id| !self.is_own_trait(id) || to.found.contains(&Part::Trait(id));
            if of.is_some_and(is_public) && self.is_public(info.self_ty, to) {
                for (item, k) in block.items.iter().zip(0..) {
                    if let ItemKind::TypeAlias(_) = item.kind {
                        to.add(Part::Item(Def::ImplItem(i, k)));
                    }
                }
            }
        }
    }

    /// Whether other crates can have the types of this one that `ty` consists of.
    fn is_public(&self, ty: Ty, found: &Public) -> bool {
        let kind = self.tys.kind(ty);
        if let TyKind::Adt(id, _) = kind
            && self.is_own(*id)
            && !found.found.contains(&Part::Adt(*id))
        {
            return false;
        }
        let mut is_public = true;
        parts(kind, &mut |part| {
            is_public = is_public && self.is_public(part, found);
        });
        is_public
    }
}
