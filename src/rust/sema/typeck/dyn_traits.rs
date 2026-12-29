//! Which traits can be the trait of an object, and which of their methods objects have.

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use super::super::{Sema, TraitId};
use super::defs::{Def, DefInfo, Head, Res, Scope};
use super::select::Cx;
use super::ty::{
    AdtId, Arg, Args, DynTy, Folder, HAS_ERROR, HAS_PARAM, Memo, Pred, Principal, Symbol, TraitRef,
    Ty, TyKind, TyTable,
};
use crate::rust::ast::{Bound, FnDecl, GenericParam, TraitItem, TypeExprKind, WherePredicate};

/// What an object can do with a function of its trait.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Dispatch {
    /// Call it by way of its vtable.
    Yes,
    /// Nothing: the function asks for a type with a size.
    No,
    /// The function makes objects of the trait impossible.
    Invalid,
}

/// Looks for the type `Self` of a trait in a signature. The associated types that it has by the
/// trait and its supertraits, which are `of`, do not count: an object type states them.
struct OwnType<'t> {
    of: &'t [TraitRef],
    found: bool,
    memo: Memo,
}

impl Folder for OwnType<'_> {
    fn ty(&mut self, table: &mut TyTable, ty: Ty) -> Option<Ty> {
        let args = match table.kind(ty) {
            TyKind::Param(0, _) => {
                self.found = true;
                return Some(ty);
            }
            TyKind::Proj(id, _, args) => {
                let count = |t: &&TraitRef| t.trait_id == *id && args.starts_with(&t.args);
                match self.of.iter().find(count) {
                    Some(t) => args[t.args.len()..].into(),
                    None => Rc::clone(args),
                }
            }
            _ => return None,
        };
        let _: Args = table.fold_args(&args, self);
        Some(ty)
    }

    fn flags(&self) -> u8 {
        HAS_PARAM
    }

    fn memo(&mut self) -> &mut Memo {
        &mut self.memo
    }
}

impl Sema {
    fn is_own_type(&self, ty: Ty) -> bool {
        matches!(self.tys.kind(ty), TyKind::Param(0, _))
    }

    fn names_own_type(&mut self, types: impl IntoIterator<Item = Ty>, of: &[TraitRef]) -> bool {
        let (found, memo) = (false, Memo::default());
        let mut own = OwnType { of, found, memo };
        for ty in types {
            self.tys.fold(ty, &mut own);
        }
        own.found
    }

    /// The trait and its supertraits, for the parameters that the trait declares.
    pub(super) fn own_traits(&mut self, trait_id: TraitId) -> Res<Vec<TraitRef>> {
        let args = self.trait_info(trait_id)?.generics.identity(&mut self.tys);
        let args = args.into();
        let mut preds = alloc::vec![Pred::Trait(TraitRef { trait_id, args })];
        Cx::new(self, &[]).elaborate(&mut preds);
        let traits = preds.into_iter().filter_map(|p| match p {
            Pred::Trait(t) => Some(t),
            _ => None,
        });
        Ok(traits.collect())
    }

    /// Whether the where clause of the method, which `scope` is of, names `Self` for more than its
    /// associated types and auto traits. A caller proves it for the object type, not for the type
    /// of the value in it.
    fn clause_names_own_type(&mut self, scope: &Rc<Scope>, of: &[TraitRef]) -> Res<bool> {
        if scope.bounds.is_empty() {
            return Ok(false);
        }
        // Those of the trait come first. They can give their meaning to the names in the clause.
        let mut outer = Scope::clone(scope);
        outer.bounds.pop();
        let first = self.preds_of(&Rc::new(outer))?.len();
        let preds = self.preds_of(scope)?;
        Ok(preds[first..].iter().any(|p| match p {
            Pred::Trait(tr) if self.is_own_type(tr.self_ty()) => {
                !self.traits[tr.trait_id.0 as usize].decl.is_auto
            }
            Pred::Trait(tr) => {
                let types: Vec<Ty> = tr.args.iter().filter_map(Arg::ty).collect();
                self.names_own_type(types, of)
            }
            Pred::Proj(proj, ty) => self.names_own_type([*proj, *ty], of),
            Pred::Fn(f) => {
                let types: Vec<Ty> = f
                    .params
                    .iter()
                    .chain([&f.callee, &f.ret])
                    .copied()
                    .collect();
                self.names_own_type(types, of)
            }
        }))
    }

    /// Whether the bound names `Self` outside of its subject.
    fn bound_names_own_type(&mut self, p: &Pred, of: &[TraitRef]) -> bool {
        let types: Vec<Ty> = match p {
            Pred::Trait(tr) => tr.args[1..].iter().filter_map(Arg::ty).collect(),
            // An object type has to state what depends on `Self`.
            Pred::Proj(proj, _) => {
                let TyKind::Proj(_, _, args) = self.tys.kind(*proj) else {
                    return false;
                };
                args[1..].iter().filter_map(Arg::ty).collect()
            }
            Pred::Fn(f) => f.params.iter().chain([&f.ret]).copied().collect(),
        };
        self.names_own_type(types, of)
    }

    /// Whether every type with the trait is `Sized`.
    fn has_size(&mut self, id: TraitId) -> bool {
        let sized = self.lang().sized;
        sized.is_some_and(|sized| self.collect_supertraits(id).contains(&sized))
    }

    /// Whether one of the bounds of an item of a trait is that `Self` is `Sized`, or says so.
    pub(super) fn asks_for_size(&mut self, preds: &[Pred]) -> bool {
        let mut traits = preds.iter().filter_map(|p| match p {
            Pred::Trait(tr) => Some(tr),
            _ => None,
        });
        traits.any(|tr| self.is_own_type(tr.self_ty()) && self.has_size(tr.trait_id))
    }

    fn clause_asks_for_size(&mut self, clause: &[WherePredicate], mod_id: usize) -> bool {
        let mut is_sized = |b: &Bound| match b {
            Bound::Trait(b) => {
                let id = self.resolve_trait_path(&b.path, mod_id);
                id.is_some_and(|id| self.has_size(id))
            }
            _ => false,
        };
        clause.iter().any(|w| {
            let is_own =
                matches!(&w.ty.kind, TypeExprKind::Path { segs, .. } if segs[..] == ["Self"]);
            is_own && w.bounds.iter().any(&mut is_sized)
        })
    }

    /// Whether methods with this type of `self` can be called on objects.
    fn is_dyn_receiver(&self, ty: Ty) -> bool {
        match self.tys.kind(ty) {
            TyKind::Ref(_, t) => self.is_own_type(*t),
            TyKind::Adt(id @ AdtId::Generic(_), args) => {
                let Some(inner) = args.first().and_then(Arg::ty) else {
                    return false;
                };
                let is = |module, name| self.core_adt(module, name) == Some(*id);
                // The function in the vtable takes a pointer, and no other allocator.
                let global = self.core_adt("alloc", "Global").map(Head::Adt);
                let is_global = |a: &Arg| a.ty().is_some_and(|t| self.head_of(t) == global);
                let is_box = is("boxed", "Box") && args.last().is_some_and(is_global);
                let is_pointer = is_box || is("rc", "Rc") || is("sync", "Arc");
                is_pointer && self.is_own_type(inner)
                    || is("pin", "Pin") && self.is_dyn_receiver(inner)
            }
            _ => false,
        }
    }

    fn dispatch_of(
        &mut self,
        info: &DefInfo,
        decl: &FnDecl,
        (of_trait, traits): (usize, &[TraitRef]),
    ) -> Res<Dispatch> {
        let receiver = info.sig.params.first().copied().filter(|_| decl.has_self());
        let by_value = receiver.is_some_and(|ty| self.is_own_type(ty));
        if by_value || self.asks_for_size(&info.preds) {
            return Ok(Dispatch::No);
        }
        let Some(receiver) = receiver else {
            return Ok(Dispatch::Invalid);
        };
        let others = info.sig.params[1..].iter().chain([&info.sig.ret]);
        let others: Vec<Ty> = others.copied().collect();
        let is_valid = info.generics.params.len() == of_trait
            && info.opaques.is_empty()
            && !info.sig.call.is_variadic
            && self.is_dyn_receiver(receiver)
            && !self.names_own_type(others, traits)
            && !self.clause_names_own_type(&info.scope, traits)?;
        Ok(match is_valid {
            true => Dispatch::Yes,
            false => Dispatch::Invalid,
        })
    }

    /// What objects of the trait can do with its item number `item`.
    fn dispatch(&mut self, trait_id: TraitId, item: u32) -> Res<Dispatch> {
        let def = self.def_id(Def::Trait(trait_id, item));
        if let Some(&known) = self.defs.dispatch.get(&def) {
            return Ok(known);
        }
        let decl = Rc::clone(&self.traits[trait_id.0 as usize].decl);
        let TraitItem::Fn(decl) = &decl.items[item as usize] else {
            return Ok(Dispatch::No);
        };
        let info = self.def_info(def)?;
        let of_trait = self.trait_info(trait_id)?.generics.params.len();
        let traits = self.own_traits(trait_id)?;
        let found = self.dispatch_of(&info, decl, (of_trait, &traits))?;
        self.defs.dispatch.insert(def, found);
        Ok(found)
    }

    /// Whether objects of the trait have the method in their vtable.
    pub(crate) fn is_dispatchable(&mut self, trait_id: TraitId, item: u32) -> Res<bool> {
        Ok(self.dispatch(trait_id, item)? == Dispatch::Yes)
    }

    /// What is wrong with an object type, except for the arguments of its trait.
    pub(super) fn object_error(&mut self, object: &DynTy) -> Res<Option<String>> {
        let Principal::Trait(id, _) = &object.principal else {
            return Ok(None);
        };
        let decl = Rc::clone(&self.traits[id.0 as usize].decl);
        if !self.is_dyn_compatible(*id)? {
            let message = format!("the trait `{}` is not dyn compatible", decl.name);
            return Ok(Some(message));
        }
        self.unstated_in_object(object)
    }

    /// What the object type does not state, but has to.
    pub(super) fn unstated_in_object(&mut self, object: &DynTy) -> Res<Option<String>> {
        let Principal::Trait(id, args) = &object.principal else {
            return Ok(None);
        };
        let decl = Rc::clone(&self.traits[id.0 as usize].decl);
        // The default of a parameter can name `Self`, for which the type has no name.
        let is_open = |arg: &Arg| arg.ty().is_some_and(|ty| self.tys.has(ty, HAS_ERROR));
        if let Some(GenericParam::Type(p)) = args
            .iter()
            .position(is_open)
            .and_then(|i| decl.generics.get(i))
        {
            let message = format!(
                "the type parameter `{}` must be explicitly specified",
                p.name
            );
            return Ok(Some(message));
        }
        let open = self.open_types(*id)?;
        // The object type names those of the trait itself before those of its supertraits.
        let is_missing = |(i, (of, name)): &(usize, &(TraitId, Symbol))| {
            let mut before = open[..*i].iter();
            let is_hidden = before.any(|(other, same)| same == name && other != of);
            is_hidden || !object.assocs.iter().any(|(stated, _)| stated == name)
        };
        let missing = open.iter().enumerate().filter(is_missing);
        let missing = missing.map(|(_, (of, name))| {
            let of = &self.traits[of.0 as usize].decl.name;
            format!("`{}` in `{of}`", self.tys.name(*name))
        });
        let missing: Vec<String> = missing.collect();
        let types = match missing.len() {
            0 => return Ok(None),
            1 => "type",
            _ => "types",
        };
        let missing = missing.join(", ");
        let message = format!("the value of the associated {types} {missing} must be specified");
        Ok(Some(message))
    }

    /// The associated types of the trait and its supertraits that an object type has to state.
    fn open_types(&mut self, trait_id: TraitId) -> Res<Rc<[(TraitId, Symbol)]>> {
        if let Some(known) = self.defs.open_types.get(&trait_id) {
            return Ok(Rc::clone(known));
        }
        let args = self.trait_info(trait_id)?.generics.identity(&mut self.tys);
        let mut other_self = args.clone();
        other_self[0] = Arg::Ty(self.tys.unit);
        let args = args.into();
        let mut preds = alloc::vec![Pred::Trait(TraitRef { trait_id, args })];
        Cx::new(self, &[]).elaborate(&mut preds);
        let (mut open, mut fixed) = (Vec::new(), Vec::new());
        for p in &preds {
            match p {
                Pred::Trait(tr) => {
                    let of = &self.traits[tr.trait_id.0 as usize];
                    let (mod_id, decl) = (of.mod_id, Rc::clone(&of.decl));
                    for item in &decl.items {
                        if let TraitItem::Type {
                            name, where_clause, ..
                        } = item
                            && !self.clause_asks_for_size(where_clause, mod_id)
                        {
                            open.push((tr.trait_id, self.tys.symbol(name)));
                        }
                    }
                }
                // A type that depends on `Self` is not known for an object.
                Pred::Proj(ty, value) if self.tys.subst(*value, &other_self) == *value => {
                    if let TyKind::Proj(of, name, _) = self.tys.kind(*ty) {
                        fixed.push((*of, *name));
                    }
                }
                Pred::Proj(..) => {}
                Pred::Fn(_) => {}
            }
        }
        open.retain(|part| !fixed.contains(part));
        open.dedup();
        let open: Rc<[_]> = open.into();
        self.defs.open_types.insert(trait_id, Rc::clone(&open));
        Ok(open)
    }

    /// Whether there can be objects of the trait.
    pub(super) fn is_dyn_compatible(&mut self, trait_id: TraitId) -> Res<bool> {
        if let Some(&known) = self.defs.dyn_compatible.get(&trait_id) {
            return Ok(known);
        }
        // A supertrait that leads back to the trait is an error of its own.
        self.defs.dyn_compatible.insert(trait_id, true);
        let found = self.find_dyn_compatible(trait_id)?;
        self.defs.dyn_compatible.insert(trait_id, found);
        Ok(found)
    }

    fn find_dyn_compatible(&mut self, trait_id: TraitId) -> Res<bool> {
        let info = self.trait_info(trait_id)?;
        let mut preds = self.preds_of(&info.scope)?.to_vec();
        preds.extend(info.supers.iter().cloned());
        let is_own = |p: &Pred| matches!(p, Pred::Trait(tr) if tr.trait_id == trait_id);
        preds.retain(|p| !is_own(p));
        let traits = self.own_traits(trait_id)?;
        if Some(trait_id) == self.lang().sized
            || self.asks_for_size(&preds)
            || preds.iter().any(|p| self.bound_names_own_type(p, &traits))
        {
            return Ok(false);
        }
        for p in info.supers.iter() {
            if let Pred::Trait(tr) = p
                && self.is_own_type(tr.self_ty())
                && !self.is_dyn_compatible(tr.trait_id)?
            {
                return Ok(false);
            }
        }
        let decl = Rc::clone(&self.traits[trait_id.0 as usize].decl);
        for (i, item) in decl.items.iter().enumerate() {
            let is_valid = match item {
                TraitItem::Fn(_) => self.dispatch(trait_id, i as u32)? != Dispatch::Invalid,
                TraitItem::Const { .. } => false,
                TraitItem::Type {
                    name,
                    generics,
                    where_clause,
                    ..
                } => {
                    let name = self.tys.symbol(name);
                    let bounds = self.assoc_bounds(trait_id, name)?;
                    self.clause_asks_for_size(where_clause, info.scope.mod_id)
                        || generics.is_absent()
                            && !bounds.iter().any(|p| self.bound_names_own_type(p, &traits))
                }
            };
            if !is_valid {
                return Ok(false);
            }
        }
        Ok(true)
    }
}
