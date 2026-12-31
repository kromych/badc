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
use crate::rust::types::{BoundLifetimes, TypeId};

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

/// A function of a closure.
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
}

/// What has the body of a function.
#[derive(Debug, Clone)]
pub(crate) enum FnSource {
    Item(DefId, Args),
    /// The closure or the `async` block of this type.
    Nested(Ty),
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

/// What a function of the library does about the demands on its callers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Demands {
    /// It relies on them.
    Trusted,
    /// It checks them, for calls from other crates in a program with debug assertions.
    Checked,
}

/// A declared function, which has separate instances for calls that check its demands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct FnForm {
    pub def: DefId,
    pub demands: Demands,
}

#[derive(Default)]
pub(crate) struct Instances {
    types: HashMap<Exact<Ty>, Ty>,
    providers: HashMap<Exact<TraitRef>, Provider>,
    holds: HashMap<Goal, Holds>,
    depth: usize,
    pub(crate) fns: HashMap<Exact<(Args, FnForm)>, FnId>,
    /// The functions that check the demands of intrinsics.
    pub(crate) checking: HashMap<DefId, DefId>,
    /// What stands for a function in a pointer, where that is not the function itself.
    pub(crate) pointers: HashMap<Exact<(Args, DefId)>, FnId>,
    /// The same in a vtable.
    pub(crate) slots: HashMap<Exact<(Args, DefId)>, FnId>,
    /// The functions that are not made by the compiler.
    pub(crate) sources: HashMap<FnId, FnSource>,
    pub(crate) closures: HashMap<Exact<(Ty, Entry)>, FnId>,
    /// The functions that coerce a struct to another.
    pub(crate) coercions: HashMap<(TypeId, TypeId), FnId>,
    /// The methods that the compiler implements.
    pub(crate) builtins: HashMap<Exact<(TraitRef, u32)>, FnId>,
    pub(crate) objects: HashMap<TypeId, Rc<ObjectLayout>>,
    /// The call operators in vtables, by whether they consume the callee.
    pub(crate) call_slots: HashMap<Exact<(Ty, bool)>, FnId>,
    /// The functions that take a box, call its value, and drop the box, by their parameters.
    pub(crate) boxes_once: HashMap<(CallBy, Vec<TypeId>), FnId>,
}

impl Sema {
    /// Runs `f` with the rules between concrete types, whose `impl Trait` types are revealed.
    pub(crate) fn in_instance<R>(&mut self, f: impl FnOnce(&mut Cx<'_>) -> Res<R>) -> Res<R> {
        let holds = core::mem::take(&mut self.defs.instances.holds);
        let mut cx = Cx::new(self, &[]);
        cx.reveals = true;
        cx.holds_cache = holds;
        let r = f(&mut cx);
        let r = cx.no_overflow().and(r);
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
        if let Some(&t) = self.defs.instances.types.get(&Exact(ty)) {
            return Ok(t);
        }
        let t = self.make_concrete(ty)?;
        self.defs.instances.types.insert(Exact(ty), t);
        Ok(t)
    }

    /// Whether all of `preds` can hold for `args`. An item with others has no instance.
    pub(crate) fn can_hold(&mut self, preds: &[Pred], args: &[Arg]) -> Res<bool> {
        self.in_instance(|cx| {
            cx.binders = Binders::Compared;
            let mut can_hold = |p: &Pred| {
                let p = p.subst(&mut cx.sema.tys, args);
                let p = cx.normalize_goal(&p);
                cx.holds(&p, 0) != Holds::No
            };
            Ok(preds.iter().all(&mut can_hold))
        })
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
        let to = self.tys.fold_parts(ty, &mut replace);
        let ty = match self.tys.kind(to).binds() {
            BoundLifetimes::Lost(_) => self.in_instance(|cx| Ok(cx.with_places(ty, to)))?,
            _ => to,
        };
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
        if self.tys.has(t, HAS_VAR) || t == ty {
            return Err(self.type_error("cannot resolve the type", ty));
        }
        let depth = self.defs.instances.depth + 1;
        if !self.limit().allows(depth) {
            return Err(self.type_error("overflow normalizing the type", ty));
        }
        self.defs.instances.depth = depth;
        let t = self.concrete(t);
        self.defs.instances.depth -= 1;
        t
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
    pub(super) fn hidden_types(&mut self, def: DefId) -> Res<Rc<[Ty]>> {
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
        let key = Exact(tr.clone());
        if let Some(p) = self.defs.instances.providers.get(&key) {
            return Ok(p.clone());
        }
        let selected = self.in_instance(|cx| match cx.select(tr, 0) {
            Answer::Yes(selection) => Ok(selection),
            _ => Err(cx.unsatisfied(tr)),
        })?;
        let found = match selected {
            Selection::Impl(idx) => Provider::Impl(idx, self.args_of_impl(idx, tr)?),
            Selection::Bound(_) => Provider::Object,
            Selection::Builtin(_) => Provider::Builtin,
        };
        let providers = &mut self.defs.instances.providers;
        providers.insert(key, found.clone());
        Ok(found)
    }

    /// The arguments with which the impl `idx` is one for `tr`.
    fn args_of_impl(&mut self, idx: usize, tr: &TraitRef) -> Res<Args> {
        let args = self.in_instance(|cx| {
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
            Ok(cx.infer.resolve_args(&mut cx.sema.tys, &args))
        })?;
        self.concrete_args(&args)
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

    /// The impl of the trait of `core` with this module and name for the types.
    pub(crate) fn core_impl(
        &mut self,
        (module, name): (&str, &str),
        of: &[TypeId],
    ) -> Option<usize> {
        let trait_id = self.core_trait_id(module, name)?;
        let args = of.iter().map(|&ty| Arg::Ty(self.ty_of(ty))).collect();
        match self.provider(&TraitRef { trait_id, args }).ok()? {
            Provider::Impl(idx, _) => Some(idx),
            _ => None,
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
        if let Some((parent, k)) = self.inherited(idx, &name) {
            let args = self.args_of_impl(parent, &tr)?;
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
}
