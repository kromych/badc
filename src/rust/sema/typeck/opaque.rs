//! `impl Trait` types that aliases and associated types name. The functions that define such a
//! type give it the type that they infer for it.

use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use hashbrown::HashMap;

use super::super::Sema;
use super::super::generics::{GenericFnId, GenericTypeId, GenericTypeKind, GenericTypeTemplate};
use super::defs::*;
use super::select::Cx;
use super::ty::*;
use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};

/// An alias whose `impl Trait` types the body that is checked defines.
pub(crate) struct Defining {
    pub alias: DefId,
    /// The arguments of the alias where the body names it.
    pub args: Option<Args>,
    /// The variables for its types.
    pub types: Vec<Ty>,
}

/// The aliases with `impl Trait` types and the functions that define them, by each other.
#[derive(Default)]
pub(crate) struct Definers {
    pub of_alias: HashMap<DefId, Vec<DefId>>,
    pub of_fn: HashMap<DefId, Vec<DefId>>,
}

impl Definers {
    fn add(&mut self, alias: DefId, function: DefId) {
        self.of_alias.entry(alias).or_default().push(function);
        self.of_fn.entry(function).or_default().push(alias);
    }
}

fn is_opaque(ty: &TypeExpr) -> bool {
    matches!(
        ty.kind,
        TypeExprKind::ImplTrait(_) | TypeExprKind::ImplFn(_)
    )
}

impl Sema {
    pub(super) fn definers(&mut self) -> Rc<Definers> {
        if let Some(d) = &self.defs.definers {
            return Rc::clone(d);
        }
        let mut found = Definers::default();
        for i in 0..self.generic_fns.len() {
            let f = &self.generic_fns[i];
            self.add_defined(&mut found, Def::Free(GenericFnId(i as u32)), f.mod_id);
        }
        for i in 0..self.generic_impls.len() {
            let (mod_id, items) = {
                let imp = &self.generic_impls[i];
                (imp.mod_id, imp.block.items.len() as u32)
            };
            for k in 0..items {
                self.add_defined(&mut found, Def::Inherent(i, k), mod_id);
            }
        }
        for i in 0..self.trait_impls.len() {
            let block = Rc::clone(&self.trait_impls[i].block);
            let is_opaque = |it: &Item| match &it.kind {
                ItemKind::TypeAlias(a) => super::super::type_expr_has_impl_trait(&a.ty),
                _ => false,
            };
            let of = |k: usize| Def::ImplItem(i, k as u32);
            for (a, _) in block
                .items
                .iter()
                .enumerate()
                .filter(|(_, it)| is_opaque(it))
            {
                let functions = block.items.iter().enumerate();
                for (f, _) in functions.filter(|(_, it)| matches!(it.kind, ItemKind::Fn(_))) {
                    let (alias, function) = (self.def_id(of(a)), self.def_id(of(f)));
                    found.add(alias, function);
                }
            }
        }
        let found = Rc::new(found);
        self.defs.definers = Some(Rc::clone(&found));
        found
    }

    /// Adds the aliases that `#[define_opaque(..)]` of the function `def` lists.
    fn add_defined(&mut self, found: &mut Definers, def: Def, mod_id: usize) {
        let attrs = self.attrs_of(def);
        let listed = attrs.iter().find(|a| a.path == ["define_opaque"]);
        let Some(AttrArgs::Raw(listed)) = listed.map(|a| a.args.clone()) else {
            return;
        };
        for path in listed.split(',') {
            let segs: Vec<String> = path.split("::").map(|s| s.trim().into()).collect();
            if let Some(gid) = self.resolve_generic_type_path(&segs, mod_id) {
                let (alias, function) = (self.def_id(Def::Alias(gid)), self.def_id(def));
                found.add(alias, function);
            }
        }
    }

    /// The types that the `impl Trait` types of `alias` stand for, in its parameters.
    pub(super) fn defined_types(&mut self, alias: DefId) -> Res<Rc<[Ty]>> {
        let definers = self.definers();
        for &function in definers.of_alias.get(&alias).into_iter().flatten() {
            if self.body_of(self.def(function)).is_none() {
                continue;
            }
            let types = self.body_types(function)?;
            if let Some(types) = types.defined.get(&alias) {
                return Ok(Rc::clone(types));
            }
        }
        let mut span = self.item_name(self.def(alias)).1;
        if let Def::Alias(gid) = self.def(alias)
            && let GenericTypeKind::Alias(ty) = &self.generic_types[gid.0 as usize].kind
        {
            ty.any(&mut |part| match part {
                TypePart::Type(t) if is_opaque(t) => {
                    span = t.span;
                    true
                }
                _ => false,
            });
        }
        let message = "unconstrained opaque type";
        Err(RustError::new(Phase::Sema, span, message))
    }

    /// An error for each opaque type of an alias of this crate that no function defines.
    pub(super) fn check_own_aliases(&mut self) -> Vec<RustError> {
        let is_own = |a: &GenericTypeTemplate| {
            let has_opaque =
                |t: &TypeExpr| t.any(&mut |part| matches!(part, TypePart::Type(t) if is_opaque(t)));
            self.modules[a.mod_id].crate_root == 0
                && matches!(&a.kind, GenericTypeKind::Alias(t) if has_opaque(t))
        };
        let own = self.generic_types.iter().enumerate();
        let own: Vec<usize> = own.filter(|(_, a)| is_own(a)).map(|(i, _)| i).collect();
        let check = |i: usize| {
            let alias = self.def_id(Def::Alias(GenericTypeId(i as u32)));
            self.defined_types(alias).err()
        };
        own.into_iter().filter_map(check).collect()
    }
}

/// Replaces the parameters of a function by those of the alias that stand for them.
struct ToAlias {
    params: HashMap<Ty, Ty>,
    memo: HashMap<Ty, Ty>,
}

impl Folder for ToAlias {
    fn ty(&mut self, _: &mut TyTable, ty: Ty) -> Option<Ty> {
        self.params.get(&ty).copied()
    }
    fn flags(&self) -> u8 {
        HAS_PARAM
    }
    fn memo(&mut self) -> &mut HashMap<Ty, Ty> {
        &mut self.memo
    }
}

impl Cx<'_> {
    /// Makes variables for the opaque types that the function `def` defines.
    pub(super) fn start_defining(&mut self, def: DefId) -> Res<()> {
        let definers = self.sema.definers();
        for &alias in definers.of_fn.get(&def).into_iter().flatten() {
            let count = self.sema.def_info(alias)?.opaques.len();
            let types = (0..count).map(|_| self.fresh()).collect();
            self.defining.push(Defining {
                alias,
                args: None,
                types,
            });
        }
        Ok(())
    }

    /// Requires the bounds of the opaque types that the signature names.
    pub(super) fn require_defined(&mut self) -> Res<()> {
        for i in 0..self.defining.len() {
            let Some(args) = self.defining[i].args.clone() else {
                continue;
            };
            let info = self.sema.def_info(self.defining[i].alias)?;
            for preds in &info.opaques {
                self.require_all(preds, &args);
            }
        }
        Ok(())
    }

    /// The types that the body has given the opaque types of aliases.
    pub(super) fn defined(&mut self) -> Res<HashMap<DefId, Rc<[Ty]>>> {
        let mut out = HashMap::new();
        for d in core::mem::take(&mut self.defining) {
            let types: Vec<Ty> = d.types.iter().map(|&t| self.resolve(t)).collect();
            let is_open = types.iter().any(|&t| self.sema.tys.has(t, HAS_VAR));
            let Some(args) = d.args.filter(|_| !is_open) else {
                continue;
            };
            let own = self
                .sema
                .def_info(d.alias)?
                .generics
                .identity(&mut self.sema.tys);
            let pairs = args.iter().zip(&own);
            let params = pairs.filter_map(|(given, own)| Some((given.ty()?, own.ty()?)));
            let mut fold = ToAlias {
                params: params.collect(),
                memo: HashMap::new(),
            };
            let table = &mut self.sema.tys;
            let types = types.iter().map(|&t| table.fold(t, &mut fold)).collect();
            out.insert(d.alias, types);
        }
        Ok(out)
    }
}
