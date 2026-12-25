//! Instances: the types of a body for concrete arguments of its function, and the functions
//! that trait methods are for them.

use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use crate::hash::HashMap;

use super::super::lower::ObjectLayout;
use super::super::{FnId, Sema, TraitId};
use super::body::{CallBy, RevealOpaque};
use super::defs::*;
use super::select::*;
use super::ty::*;
use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::span::Span;
use crate::rust::types::TypeId;

/// The nesting of types that need each other beyond which an instance is an error.
const MAX_DEPTH: u32 = 256;

/// What provides the items of a trait for a type.
#[derive(Debug, Clone)]
pub(crate) enum Provider {
    /// The trait impl with this index, for these arguments.
    Impl(usize, Args),
    /// The type is an object of the trait.
    Object,
    /// The compiler, for a type that no impl can name.
    Builtin,
}

/// What a function item is in an instance.
#[derive(Debug, Clone)]
pub(crate) enum Resolved {
    Def(DefId, Args),
    /// The method with this index, called through the object that is its receiver.
    Virtual(TraitRef, u32),
    Builtin(TraitRef, u32),
}

/// A function of a closure or a coroutine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Entry {
    /// Calls the closure, which it takes by the trait that the use of the captures allows. The
    /// result of an async closure is the future that can borrow from it.
    Call,
    /// Calls the closure, which it takes by value. The result of an async closure is the future
    /// that never borrows from it, as it is of the next one.
    Once,
    /// Calls an async closure for `Fn` and `FnMut`.
    Shared,
    /// Calls a closure that captures nothing without taking it.
    Pointer,
    /// Polls the future.
    Poll,
    /// Drops the state of the future.
    Drop,
}

impl Entry {
    /// The one that `by` calls for a closure, which is accessed as the trait of `kind` does.
    pub fn of(closure: &ClosureDef, by: CallBy, kind: FnKind) -> Self {
        let is_once = kind == FnKind::FnOnce;
        match by {
            CallBy::Trait(_) if is_once && closure.futures.is_some() => Entry::Once,
            CallBy::Trait(Family::Plain) if closure.futures.is_some() => Entry::Shared,
            _ if is_once && closure.kind != FnKind::FnOnce => Entry::Once,
            _ => Entry::Call,
        }
    }
}

#[derive(Default)]
pub(crate) struct Instances {
    types: HashMap<Ty, Ty>,
    providers: HashMap<TraitRef, Provider>,
    holds: HashMap<TraitRef, Holds>,
    depth: u32,
    pub(crate) fns: HashMap<(DefId, Args), FnId>,
    /// What the functions in `fns` are.
    pub(crate) keys: HashMap<FnId, (DefId, Args)>,
    /// The functions of closures and coroutines.
    pub(crate) closures: HashMap<(Ty, Entry), FnId>,
    /// The functions that coerce a struct to another.
    pub(crate) coercions: HashMap<(TypeId, TypeId), FnId>,
    /// The methods that the compiler implements.
    pub(crate) builtins: HashMap<(TraitRef, u32), FnId>,
    pub(crate) objects: HashMap<TypeId, Rc<ObjectLayout>>,
    /// Whether the methods of traits are in the vtables of objects.
    dispatchable: HashMap<DefId, bool>,
    /// The call operators in vtables, by whether they consume the callee.
    pub(crate) call_slots: HashMap<(Ty, bool), FnId>,
}

/// Looks for the type `Self` of a trait in a signature. Its associated types do not count: an
/// object type states them.
#[derive(Default)]
struct OwnType {
    found: bool,
    memo: Memo,
}

impl Folder for OwnType {
    fn ty(&mut self, table: &mut TyTable, ty: Ty) -> Option<Ty> {
        let args = match table.kind(ty) {
            TyKind::Param(0, _) => {
                self.found = true;
                return Some(ty);
            }
            TyKind::Proj(_, _, args) => Rc::clone(args),
            _ => return None,
        };
        let of_self = matches!(args[0], Arg::Ty(t) if matches!(table.kind(t), TyKind::Param(0, _)));
        let _: Args = table.fold_args(&args[usize::from(of_self)..], self);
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
    /// Runs `f` with the rules between concrete types, whose `impl Trait` types are revealed.
    pub(crate) fn in_instance<R>(&mut self, f: impl FnOnce(&mut Cx<'_>) -> Res<R>) -> Res<R> {
        let holds = core::mem::take(&mut self.defs.instances.holds);
        let mut cx = Cx::new(self, &[]);
        cx.reveals = true;
        cx.holds_cache = holds;
        let r = f(&mut cx);
        let mut holds = core::mem::take(&mut cx.holds_cache);
        let inner = core::mem::take(&mut self.defs.instances.holds);
        holds.extend(inner);
        self.defs.instances.holds = holds;
        r
    }

    /// `ty` for the concrete arguments `args` of its parameters.
    pub(crate) fn instance_ty(&mut self, ty: Ty, args: &[Arg]) -> Res<Ty> {
        let ty = self.tys.subst(ty, args);
        self.concrete(ty)
    }

    pub(crate) fn instance_args(&mut self, list: &[Arg], args: &[Arg]) -> Res<Args> {
        let list: Args = self.tys.subst_args(list, args);
        self.concrete_args(&list)
    }

    pub(crate) fn concrete_args(&mut self, args: &[Arg]) -> Res<Args> {
        args.iter()
            .map(|a| match a {
                Arg::Ty(t) => Ok(Arg::Ty(self.concrete(*t)?)),
                Arg::Const(c) => Ok(Arg::Const(self.evaluated(*c)?)),
            })
            .collect()
    }

    /// `ty`, which has no parameters, with its projections and `impl Trait` types replaced by
    /// what they stand for.
    pub(crate) fn concrete(&mut self, ty: Ty) -> Res<Ty> {
        if !self.tys.has(ty, HAS_PROJ | HAS_OPAQUE) {
            return Ok(ty);
        }
        if let Some(&t) = self.defs.instances.types.get(&ty) {
            return Ok(t);
        }
        if self.defs.instances.depth > MAX_DEPTH {
            return Err(self.type_error("overflow evaluating the type", ty));
        }
        self.defs.instances.depth += 1;
        let t = self.make_concrete(ty);
        self.defs.instances.depth -= 1;
        let t = t?;
        self.defs.instances.types.insert(ty, t);
        Ok(t)
    }

    fn make_concrete(&mut self, ty: Ty) -> Res<Ty> {
        let kind = self.tys.kind(ty).clone();
        let mut replace = Replace::parts_of(&kind);
        for (from, to) in replace.types.iter_mut() {
            *to = self.concrete(*from)?;
        }
        for (from, to) in replace.consts.iter_mut() {
            *to = self.evaluated(*from)?;
        }
        let ty = self.tys.fold_parts(ty, &mut replace);
        let t = match self.tys.kind(ty).clone() {
            TyKind::Proj(..) => self.in_instance(|cx| {
                let Projected::Ty(t) = cx.project(ty, 0) else {
                    return Err(cx.sema.type_error("cannot resolve the associated type", ty));
                };
                cx.solve()?;
                Ok(cx.resolve(t))
            })?,
            TyKind::Opaque(def, i, args) => self.opaque_ty(def, i, &args)?,
            _ => return Ok(ty),
        };
        match self.tys.has(t, HAS_VAR) || t == ty {
            true => Err(self.type_error("cannot resolve the type", ty)),
            false => self.concrete(t),
        }
    }

    /// The type that the `impl Trait` type `i` in the signature of `def` stands for.
    pub(crate) fn opaque_ty(&mut self, def: DefId, i: u32, args: &Args) -> Res<Ty> {
        let (mut owner, mut own) = (def, Rc::clone(args));
        if let Def::Trait(..) = self.def(def) {
            match self.resolve_def(def, args)? {
                Resolved::Def(d, a) => (owner, own) = (d, a),
                _ => return Err(self.type_error("the type is not known", self.tys.error)),
            }
        }
        if owner != def {
            return self.implied_opaque(def, i, args, owner, &own);
        }
        let ty = self.hidden_types(owner)?[i as usize];
        Ok(self.tys.subst(ty, &own))
    }

    fn is_fn_of_impl(&self, idx: usize, item: u32) -> bool {
        let item = &self.trait_impls[idx].block.items[item as usize];
        matches!(item.kind, ItemKind::Fn(_))
    }

    /// The types of the `impl Trait` types in the signature of `def`, in its parameters.
    fn hidden_types(&mut self, def: DefId) -> Res<Rc<[Ty]>> {
        if let Some(h) = self.defs.hidden.get(&def) {
            return Ok(Rc::clone(h));
        }
        let hidden: Rc<[Ty]> = match self.def(def) {
            Def::Alias(_) => self.defined_types(def)?,
            Def::ImplItem(i, k) if !self.is_fn_of_impl(i, k) => self.defined_types(def)?,
            _ => self.body_types(def)?.opaques.clone().into(),
        };
        self.defs.hidden.insert(def, Rc::clone(&hidden));
        Ok(hidden)
    }

    /// The type that the impl's method `owner` gives an `impl Trait` type of the trait's `def`.
    fn implied_opaque(
        &mut self,
        def: DefId,
        i: u32,
        args: &Args,
        owner: DefId,
        own: &Args,
    ) -> Res<Ty> {
        let (declared, given) = (self.def_info(def)?, self.def_info(owner)?);
        let given = self.instance_ty(given.sig.ret, own)?;
        let declared_ret = self.tys.subst(declared.sig.ret, args);
        self.in_instance(|cx| {
            let vars: Vec<Ty> = declared.opaques.iter().map(|_| cx.fresh()).collect();
            let mut reveal = RevealOpaque::new(def, vars.clone());
            let ret = cx.sema.tys.fold(declared_ret, &mut reveal);
            let ret = cx.normalize(ret);
            cx.unify(ret, given);
            cx.solve()?;
            Ok(cx.resolve(vars[i as usize]))
        })
    }

    /// What provides the items of `tr`, whose arguments are concrete.
    pub(crate) fn provider(&mut self, tr: &TraitRef) -> Res<Provider> {
        if let Some(p) = self.defs.instances.providers.get(tr) {
            return Ok(p.clone());
        }
        let found = self.in_instance(|cx| {
            let idx = match cx.select(tr, 0) {
                Answer::Yes(Selection::Impl(idx)) => idx,
                Answer::Yes(Selection::Bound(_)) => return Ok(Provider::Object),
                Answer::Yes(Selection::Builtin(_)) => return Ok(Provider::Builtin),
                _ => return Err(cx.unsatisfied(tr)),
            };
            let Some(args) = cx.match_impl(idx, tr) else {
                return Err(cx.unsatisfied(tr));
            };
            let open = cx.infer.resolve_args(&mut cx.sema.tys, &args);
            if cx.sema.tys.args_have(&open, HAS_VAR) || !cx.pending.is_empty() {
                // The bounds determine the parameters that the header does not mention.
                for p in cx.impl_bounds(idx, &args) {
                    cx.require(p, 0);
                }
                cx.solve()?;
            }
            let args = cx.infer.resolve_args(&mut cx.sema.tys, &args);
            Ok(Provider::Impl(idx, args.into()))
        })?;
        let found = match found {
            Provider::Impl(idx, args) => Provider::Impl(idx, self.concrete_args(&args)?),
            p => p,
        };
        let providers = &mut self.defs.instances.providers;
        providers.insert(tr.clone(), found.clone());
        Ok(found)
    }

    /// Whether clones of values of the type are copies of them.
    pub(crate) fn clones_trivially(&mut self, ty: TypeId) -> bool {
        self.has_marker(ty, |lang| lang.trivial_clone)
    }

    /// Whether using a value of the type copies it instead of moving it.
    pub(crate) fn is_copy(&mut self, ty: TypeId) -> bool {
        if let Some(&known) = self.copy_cache.get(&ty) {
            return known;
        }
        let is_copy = self.has_marker(ty, |lang| lang.copy);
        self.copy_cache.insert(ty, is_copy);
        is_copy
    }

    fn has_marker(&mut self, ty: TypeId, marker: fn(&Lang) -> Option<TraitId>) -> bool {
        let args: Args = Rc::new([Arg::Ty(self.ty_of(ty))]);
        let holds = self.in_instance(|cx| {
            Ok(marker(&cx.lang).is_some_and(|trait_id| {
                let goal = Pred::Trait(TraitRef { trait_id, args });
                cx.holds(&goal, 0) == Holds::Yes
            }))
        });
        holds == Ok(true)
    }

    /// The impls of the trait for the struct, enum, or union `ty`, whatever its arguments are.
    pub(crate) fn declared_impls(&mut self, trait_id: TraitId, ty: TypeId) -> Vec<usize> {
        let ty = self.ty_of(ty);
        match self.head_of(ty) {
            Some(head @ Head::Adt(_)) => self.impls_for(trait_id, Some(head), false),
            _ => Vec::new(),
        }
    }

    /// The method of a trait of `core`, by the names of the module, the trait, and the method.
    pub(crate) fn core_method(&mut self, path: (&str, &str, &str)) -> Res<DefId> {
        let (module, name, method) = path;
        let found = self.core_trait_id(module, name);
        let Some((t, item)) = found.and_then(|t| Some((t, self.trait_item(t, method)?))) else {
            let message = format!("missing `core::{module}::{name}::{method}`");
            return Err(RustError::new(Phase::Sema, Span::DUMMY, message));
        };
        Ok(self.def_id(Def::Trait(t, item)))
    }

    /// The function that is this method of a trait of `core` for the type `ty`.
    pub(crate) fn core_method_of(&mut self, path: (&str, &str, &str), ty: TypeId) -> Res<FnId> {
        let def = self.core_method(path)?;
        let args: Args = Rc::new([Arg::Ty(self.ty_of(ty))]);
        self.fn_value(def, &args)
    }

    /// The function or the constant that `def` is for the concrete arguments `args`.
    pub(crate) fn resolve_def(&mut self, def: DefId, args: &Args) -> Res<Resolved> {
        let Def::Trait(trait_id, item) = self.def(def) else {
            return Ok(Resolved::Def(def, Rc::clone(args)));
        };
        let count = self.trait_info(trait_id)?.generics.params.len();
        let tr = TraitRef {
            trait_id,
            args: args[..count].into(),
        };
        let (idx, impl_args) = match self.provider(&tr)? {
            Provider::Impl(idx, args) => (idx, args),
            Provider::Object if self.is_dispatchable(trait_id, item)? => {
                return Ok(Resolved::Virtual(tr, item));
            }
            Provider::Builtin if !self.has_default_body(trait_id, item) => {
                return Ok(Resolved::Builtin(tr, item));
            }
            _ => return Ok(Resolved::Def(def, Rc::clone(args))),
        };
        let name = self.trait_item_name(trait_id, item);
        let own = |found: &Args| found.iter().chain(&args[count..]).copied().collect();
        if let Some(k) = self.impl_item(idx, &name) {
            let d = self.def_id(Def::ImplItem(idx, k));
            return Ok(Resolved::Def(d, own(&impl_args)));
        }
        if let Some((parent, args, k)) = self.specialized_item(&tr, idx, &name) {
            let d = self.def_id(Def::ImplItem(parent, k));
            return Ok(Resolved::Def(d, own(&args)));
        }
        Ok(Resolved::Def(def, Rc::clone(args)))
    }

    pub(super) fn trait_item_name(&self, trait_id: TraitId, item: u32) -> String {
        match &self.traits[trait_id.0 as usize].decl.items[item as usize] {
            TraitItem::Fn(f) => f.name.clone(),
            TraitItem::Const { name, .. } | TraitItem::Type { name, .. } => name.clone(),
        }
    }

    fn has_default_body(&self, trait_id: TraitId, item: u32) -> bool {
        let item = &self.traits[trait_id.0 as usize].decl.items[item as usize];
        matches!(item, TraitItem::Fn(f) if f.body.is_some())
    }

    /// Whether objects of the trait have the method in their vtable.
    pub(crate) fn is_dispatchable(&mut self, trait_id: TraitId, item: u32) -> Res<bool> {
        let decl = &self.traits[trait_id.0 as usize].decl.items[item as usize];
        if !matches!(decl, TraitItem::Fn(f) if f.has_self()) {
            return Ok(false);
        }
        let def = self.def_id(Def::Trait(trait_id, item));
        if let Some(&known) = self.defs.instances.dispatchable.get(&def) {
            return Ok(known);
        }
        let info = self.def_info(def)?;
        let of_trait = self.trait_info(trait_id)?.generics.params.len();
        let sized = self.lang().sized;
        let is_self = |table: &TyTable, ty: Ty| matches!(table.kind(ty), TyKind::Param(0, _));
        let needs_size = info.preds.iter().any(|p| {
            matches!(p, Pred::Trait(t) if Some(t.trait_id) == sized && is_self(&self.tys, t.self_ty()))
        });
        let mut own = OwnType::default();
        for &ty in info.sig.params[1..].iter().chain([&info.sig.ret]) {
            self.tys.fold(ty, &mut own);
        }
        let is_plain = info.generics.params.len() == of_trait && info.opaques.is_empty();
        let by_value = is_self(&self.tys, info.sig.params[0]);
        let found = is_plain && !needs_size && !own.found && !by_value;
        self.defs.instances.dispatchable.insert(def, found);
        Ok(found)
    }

    /// The function or the constant `name` of the trait impl `idx`.
    pub(super) fn impl_item(&self, idx: usize, name: &str) -> Option<u32> {
        let items = &self.trait_impls[idx].block.items;
        let is_it = |it: &Item| match &it.kind {
            ItemKind::Fn(f) => f.name == name,
            ItemKind::Const(c) => c.name == name,
            _ => false,
        };
        items.iter().position(is_it).map(|k| k as u32)
    }

    /// The item that the impl `idx` inherits from an impl that it specializes.
    pub(super) fn specialized_item(
        &mut self,
        tr: &TraitRef,
        idx: usize,
        name: &str,
    ) -> Option<(usize, Args, u32)> {
        let head = self.head_of(tr.self_ty());
        let others = self.impls_for(tr.trait_id, head, false);
        for other in others {
            if other == idx || !self.trait_impls[other].block.is_default {
                continue;
            }
            let Some(k) = self.impl_item(other, name) else {
                continue;
            };
            let args = self.in_instance(|cx| {
                let args = cx.match_impl(other, tr);
                Ok(args.map(|a| cx.infer.resolve_args(&mut cx.sema.tys, &a)))
            });
            if let Ok(Some(args)) = args {
                return Some((other, args.into(), k));
            }
        }
        None
    }
}
