//! Lookup of the functions, constructors, and methods that paths and method calls name, and
//! their signatures.

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::rust::ast::*;
use crate::rust::span::Span;
use crate::rust::types::*;

use super::super::body::ast_util::type_expr_mentions_ident;
use super::super::builtin_methods::BuiltinClass;
use super::super::generics::GenericTypeKind;
use super::super::{FnId, GidNameRef, SubstEnv, TraitId};
use super::callee::{Adjust, FnSource, SolvedCallee};
use super::env::Env;
use super::lower::ParamDecl;
use super::solve_call::Callee;
use super::solve_expr::{ExprKey, LocalConstraintSolver, expr_key};
use super::traits::{Obligation, TraitPredicate};
use super::{FnPtrAbi, InferArg, InferConst, InferSubst, InferTy, InferTyId, VarKind};

/// The longest chain of dereferences that method lookup follows.
pub(super) const MAX_AUTODEREF: usize = 16;

/// Where the type arguments of a path or method call are recorded.
#[derive(Clone, Copy)]
pub(super) struct Site<'s> {
    pub key: ExprKey,
    pub span: Span,
    pub ty_args: &'s [GenericArg],
}

impl<'s> Site<'s> {
    pub(super) fn of(expr: &Expr, ty_args: &'s [GenericArg]) -> Self {
        Site {
            key: expr_key(expr),
            span: expr.span,
            ty_args,
        }
    }
}

/// A function found by name.
pub(super) enum Item {
    /// Its signature has no type parameters.
    Fn(FnId),
    /// `subst` holds the parameters of the impl or trait; those in `own` are still open.
    Decl {
        source: FnSource,
        own: Vec<GenericParam>,
        decl: FnDecl,
        mod_id: usize,
        self_ty: Option<InferTyId>,
        subst: InferSubst,
        is_method: bool,
    },
}

/// The receiver of a method call and what decides which method accepts it.
#[derive(Clone, Copy)]
pub(super) struct Receiver<'s> {
    ty: InferTyId,
    args: usize,
    /// The function of `core::str` for the kind of pattern the call has.
    str_fn: &'s str,
}

fn method_item(
    source: FnSource,
    decl: FnDecl,
    mod_id: usize,
    self_ty: Option<InferTyId>,
    subst: InferSubst,
) -> Item {
    Item::Decl {
        source,
        own: decl.generics.clone(),
        is_method: decl.has_self(),
        decl,
        mod_id,
        self_ty,
        subst,
    }
}

impl InferSubst {
    /// The substitution of a declaration whose parameters are all known.
    fn from_env(cx: &mut super::InferCx, env: &SubstEnv) -> Self {
        let mut subst = InferSubst::default();
        for (k, &v) in &env.types {
            subst.types.insert(k.clone(), cx.concrete(v));
        }
        for (k, &(v, _)) in &env.consts {
            subst.consts.insert(k.clone(), InferConst::Concrete(v));
        }
        subst
    }
}

impl<'a, 'b> LocalConstraintSolver<'a, 'b> {
    pub(super) fn fn_sig_ty(&mut self, params: Vec<InferTyId>, ret: InferTyId) -> InferTyId {
        self.cx.alloc(InferTy::FnSig {
            params,
            ret,
            ptr: None,
        })
    }

    /// The parameter types, `self` included, and the result type of `callee`.
    pub(super) fn callee_sig(&mut self, callee: Callee<'_>) -> (Vec<InferTyId>, InferTyId) {
        let params = callee
            .decl
            .params
            .iter()
            .map(|p| self.param_ty(p, callee))
            .collect();
        let ret = match &callee.decl.ret {
            Some(te) => self.lower_in_callee(te, callee),
            None => self.cx.concrete(TY_UNIT),
        };
        (params, ret)
    }

    fn param_ty(&mut self, p: &FnParam, callee: Callee<'_>) -> InferTyId {
        match (p, callee.self_ty) {
            (FnParam::Typed { ty, .. }, _) => self.lower_in_callee(ty, callee),
            (FnParam::SelfParam { is_ref, is_mut, .. }, Some(inner)) if *is_ref => {
                self.cx.alloc(InferTy::Ref {
                    mutable: *is_mut,
                    inner,
                })
            }
            (FnParam::SelfParam { .. }, self_ty) => {
                self_ty.unwrap_or_else(|| self.cx.fresh_ty_var())
            }
        }
    }

    /// The signature of `item` with the type arguments of `site`, or variables, for its own
    /// parameters.
    pub(super) fn item_sig(&mut self, item: Item, site: Site<'_>) -> (Vec<InferTyId>, InferTyId) {
        match item {
            Item::Fn(fid) => {
                self.record_callee(site, FnSource::Fn(fid));
                let sig = self.bc.sema.fn_sigs[fid.0 as usize].clone();
                let params = sig.params.iter().map(|&p| self.cx.concrete(p)).collect();
                (params, self.lower_fn_sig_ret(fid, &sig))
            }
            Item::Decl {
                source,
                own,
                decl,
                mod_id,
                self_ty,
                mut subst,
                ..
            } => {
                self.record_callee(site, source);
                self.instantiate_generics(&own, site.ty_args, &decl.where_trait_bounds, &mut subst);
                self.cx.enqueue_generic_bounds(
                    self.bc.sema,
                    &decl.generics,
                    &decl.where_trait_bounds,
                    &decl.where_assoc_bounds,
                    mod_id,
                    self_ty,
                    &subst,
                );
                let sig = self.callee_sig(Callee {
                    decl: &decl,
                    mod_id,
                    self_ty,
                    subst: &subst,
                });
                if let Some(s) = self_ty {
                    subst.types.insert(String::from("Self"), s);
                }
                self.record_call(site.key, site.span, subst, &decl.generics);
                sig
            }
        }
    }

    fn record_callee(&mut self, site: Site<'_>, source: FnSource) {
        if self.whole_body {
            let callee = SolvedCallee {
                source,
                adjust: None,
            };
            self.callees.insert(site.key, callee);
        }
    }

    /// Whether `item` is a method whose `self` has the type of `recv`; any item is accepted
    /// for a path.
    fn accepts(&mut self, item: &Item, recv: Option<Receiver<'_>>) -> bool {
        let Some(recv) = recv else {
            return true;
        };
        let self_ty = match item {
            Item::Fn(fid) => {
                let sig = &self.bc.sema.fn_sigs[fid.0 as usize];
                if sig.params.len() != recv.args + 1 {
                    return false;
                }
                self.cx.concrete(sig.params[0])
            }
            Item::Decl {
                decl,
                mod_id,
                self_ty,
                subst,
                is_method,
                ..
            } => {
                if !is_method || decl.params.len() != recv.args + 1 {
                    return false;
                }
                self.param_ty(
                    &decl.params[0],
                    Callee {
                        decl,
                        mod_id: *mod_id,
                        self_ty: *self_ty,
                        subst,
                    },
                )
            }
        };
        self.try_unify(self_ty, recv.ty)
    }

    pub(super) fn concrete_of(&self, ty: InferTyId) -> Option<TypeId> {
        match *self.cx.node(self.cx.resolve_shallow(ty)) {
            InferTy::Concrete(ct)
            | InferTy::Opaque {
                underlying: Some(ct),
                ..
            } => Some(ct),
            _ => None,
        }
    }

    /// An inherent associated function of `ty`, or a method that its trait bounds declare.
    fn inherent_item(
        &mut self,
        ty: InferTyId,
        name: &str,
        recv: Option<Receiver<'_>>,
    ) -> Option<Item> {
        let ty = self.cx.resolve_shallow(ty);
        if let Some(item) = self.bound_item(ty, name, recv) {
            return Some(item);
        }
        if let Some(item) = self.param_bound_item(ty, name, recv) {
            return Some(item);
        }
        if let Some(item) = self.builtin_item(ty, name)
            && self.accepts(&item, recv)
        {
            return Some(item);
        }
        let ct = self.concrete_of(ty).or_else(|| {
            matches!(self.cx.node(ty), InferTy::Adt { .. })
                .then(|| self.cx.materialize(self.bc.sema, ty, Span::DUMMY))
                .flatten()
        });
        if let Some(ct) = ct {
            if let Some(fid) = self.bc.sema.get_inherent_method(ct, name)
                && self.bc.sema.is_inherent_method_visible(fid, self.bc.mod_id)
                && self.accepts(&Item::Fn(fid), recv)
            {
                return Some(Item::Fn(fid));
            }
            if let Some((imp, env, decl, _, mod_id, _)) =
                self.bc.sema.find_generic_impl_method(ct, name)
            {
                let self_ty = self.cx.concrete(ct);
                let mut subst = InferSubst::from_env(&mut self.cx, &env);
                let block = &self.bc.sema.generic_impls[imp].block;
                subst.decls.push(ParamDecl::Impl(block.clone()));
                let item = method_item(FnSource::Inherent(imp), decl, mod_id, Some(self_ty), subst);
                if self.accepts(&item, recv) {
                    return Some(item);
                }
            }
        }
        match *self.cx.node(ty) {
            InferTy::Adt { gid, .. } if ct.is_none() => {
                let gid = self.bc.sema.unwrap_generic_type_alias(gid);
                self.bc.sema.sync_generic_impl_index();
                let found = self
                    .bc
                    .sema
                    .generic_impl_by_gid_method
                    .get(&GidNameRef(gid, name))
                    .cloned()
                    .unwrap_or_default();
                found
                    .into_iter()
                    .find_map(|(imp, item)| self.impl_item(imp, item, ty, recv))
            }
            InferTy::Slice(_) => self.core_item("slice", name, recv),
            InferTy::Array { .. } => self.core_item("array", name, recv),
            _ => match ct.map(|ct| self.bc.sema.types.get(ct)) {
                Some(TypeKind::Str) => self.core_item("str", recv.map_or(name, |r| r.str_fn), recv),
                Some(TypeKind::Slice(_)) => self.core_item("slice", name, recv),
                Some(TypeKind::Array { .. }) => self.core_item("array", name, recv),
                _ => None,
            },
        }
    }

    /// The method `name` of a primitive type that the compiler implements.
    fn builtin_item(&mut self, ty: InferTyId, name: &str) -> Option<Item> {
        let ptr = |mutable| match mutable {
            true => BuiltinClass::MutPtr,
            false => BuiltinClass::ConstPtr,
        };
        let (class, arg) = match *self.cx.node(ty) {
            InferTy::Ptr { mutable, inner } => (ptr(mutable), InferArg::Type(inner)),
            InferTy::Slice(elem) => (BuiltinClass::Slice, InferArg::Type(elem)),
            _ => {
                let ct = self.concrete_of(ty)?;
                let (class, arg) = match *self.bc.sema.types.get(ct) {
                    TypeKind::Int(_) => (BuiltinClass::Int, ct),
                    TypeKind::Float(FloatKind::F32) => (BuiltinClass::Float, TY_U32),
                    TypeKind::Float(_) => (BuiltinClass::Float, TY_U64),
                    TypeKind::Str => (BuiltinClass::Str, ct),
                    TypeKind::Ptr { mutable, inner } => (ptr(mutable), inner),
                    TypeKind::Slice(elem) => (BuiltinClass::Slice, elem),
                    _ => return None,
                };
                (class, InferArg::Type(self.cx.concrete(arg)))
            }
        };
        let mod_id = self.bc.sema.core_mod_id?;
        let m = self.bc.sema.builtin_method(class, name)?;
        let mut subst = InferSubst::default();
        match (m.class_generics.first(), arg) {
            (Some(GenericParam::Type(tp)), InferArg::Type(arg)) => {
                subst.types.insert(tp.name.clone(), arg);
            }
            (Some(GenericParam::Const(cp)), _) => {
                let size = self.bc.sema.types.size_of(self.concrete_of(ty)?);
                let size = InferConst::Concrete(size.into());
                subst.consts.insert(cp.name.clone(), size);
            }
            _ => {}
        }
        let source = FnSource::Builtin(class);
        Some(method_item(source, m.decl, mod_id, Some(ty), subst))
    }

    /// The function at `item_idx` of an inherent impl, if the impl applies to `ty`.
    fn impl_item(
        &mut self,
        imp_idx: usize,
        item_idx: usize,
        ty: InferTyId,
        recv: Option<Receiver<'_>>,
    ) -> Option<Item> {
        let imp = self.bc.sema.generic_impls[imp_idx].clone();
        let ItemKind::Fn(decl) = &imp.block.items.get(item_idx)?.kind else {
            return None;
        };
        let snap = self.cx.snapshot_light();
        let mut subst = InferSubst::default();
        let vars = self.instantiate_generics(
            &imp.block.generics,
            &[],
            &imp.block.where_trait_bounds,
            &mut subst,
        );
        let imp_self =
            self.cx
                .lower_type_expr(self.bc.sema, &imp.block.target, imp.mod_id, None, &subst);
        let source = FnSource::Inherent(imp_idx);
        let decl = decl.as_ref().clone();
        let item = method_item(source, decl, imp.mod_id, Some(imp_self), subst);
        if !self.try_unify(imp_self, ty) || !self.sized_args(&vars) || !self.accepts(&item, recv) {
            self.cx.rollback_light(snap);
            return None;
        }
        if let Item::Decl { subst, .. } = &item {
            self.cx.enqueue_generic_bounds(
                self.bc.sema,
                &imp.block.generics,
                &imp.block.where_trait_bounds,
                &imp.block.where_assoc_bounds,
                imp.mod_id,
                Some(imp_self),
                subst,
            );
        }
        Some(item)
    }

    /// Whether no parameter that must be `Sized` stands for an unsized type.
    fn sized_args(&self, args: &[InferArg]) -> bool {
        args.iter().all(|a| match a {
            InferArg::Type(v) => {
                let may_be_unsized = matches!(
                    self.cx.node(*v),
                    InferTy::Var(id) if self.cx.var_kind(*id) == VarKind::MaybeUnsized
                );
                may_be_unsized || !self.is_unsized(*v)
            }
            InferArg::Const(_) => true,
        })
    }

    pub(super) fn is_unsized(&self, ty: InferTyId) -> bool {
        matches!(self.cx.node(self.cx.resolve_shallow(ty)), InferTy::Slice(_))
            || self
                .concrete_of(ty)
                .is_some_and(|ct| self.bc.sema.types.is_unsized(ct))
    }

    /// The methods of `str`, slices, and arrays are declared as functions of a `core` module
    /// that take the receiver first.
    fn core_item(&mut self, module: &str, name: &str, recv: Option<Receiver<'_>>) -> Option<Item> {
        let core = self.bc.sema.core_mod_id?;
        let m = *self.bc.sema.modules[core].submodules.get(module)?;
        if let Some(&fid) = self.bc.sema.modules[m].fns.get(name) {
            let item = Item::Fn(fid);
            return self.accepts(&item, recv).then_some(item);
        }
        let gfid = *self.bc.sema.modules[m].generic_fns.get(name)?;
        let tpl = self.bc.sema.generic_fns[gfid.0 as usize].clone();
        // The parameters of the receiver type are not part of the method.
        let recv_te = tpl.decl.typed_params().next()?;
        let (class, own): (Vec<_>, Vec<_>) = tpl.decl.generics.iter().cloned().partition(|gp| {
            let name = match gp {
                GenericParam::Type(tp) => &tp.name,
                GenericParam::Const(cp) => &cp.name,
            };
            type_expr_mentions_ident(recv_te, name)
        });
        let snap = self.cx.snapshot_light();
        let mut subst = InferSubst::default();
        self.instantiate_generics(&class, &[], &tpl.decl.where_trait_bounds, &mut subst);
        let item = Item::Decl {
            source: FnSource::Free(gfid),
            own,
            decl: tpl.decl,
            mod_id: tpl.mod_id,
            self_ty: None,
            subst,
            is_method: true,
        };
        if self.accepts(&item, recv) {
            return Some(item);
        }
        self.cx.rollback_light(snap);
        None
    }

    /// A method declared by a trait that `ty` names in its bounds: `impl Trait`, a generic
    /// parameter, or `dyn Trait`.
    fn bound_item(
        &mut self,
        ty: InferTyId,
        name: &str,
        recv: Option<Receiver<'_>>,
    ) -> Option<Item> {
        if let InferTy::Opaque { bounds, .. } = self.cx.node(ty).clone() {
            let mut all = bounds.clone();
            for b in &bounds {
                self.cx.expand_bound_supertraits(self.bc.sema, b, &mut all);
            }
            for b in all {
                let subst = self.cx.trait_subst(self.bc.sema, &b);
                if let Some(item) = self.trait_decl_item(b.trait_id, name, ty, subst, recv) {
                    return Some(item);
                }
            }
            return None;
        }
        let TypeKind::DynTrait(dt) = self.bc.sema.types.get(self.concrete_of(ty)?).clone() else {
            return None;
        };
        let tid = TraitId(dt.trait_id as u32);
        if dt.trait_id >= self.bc.sema.traits.len() {
            return None;
        }
        let mut tids = vec![tid];
        tids.extend(self.bc.sema.collect_supertraits(tid));
        tids.into_iter().find_map(|tid| {
            let env = self.bc.sema.dyn_trait_subst_for_slot(&dt, Some(tid));
            let mut subst = InferSubst::from_env(&mut self.cx, &env);
            subst.self_trait_id = Some(tid);
            subst.declare(&self.bc.sema.traits[tid.0 as usize].decl.generics, &[]);
            self.trait_decl_item(tid, name, ty, subst, recv)
        })
    }

    /// A function declared by a bound of the type parameter that `ty` stands for here. The
    /// body sees only those bounds, whatever else the argument type implements.
    fn param_bound_item(
        &mut self,
        ty: InferTyId,
        name: &str,
        recv: Option<Receiver<'_>>,
    ) -> Option<Item> {
        let hints = self
            .bc
            .ty_trait_bound_hints
            .get(&self.concrete_of(ty)?)?
            .clone();
        for (bound, _) in hints {
            for tid in self.bc.sema.collect_supertraits(bound) {
                if let Some(item) = self.trait_item(tid, &[], name, ty, recv) {
                    return Some(item);
                }
            }
        }
        None
    }

    /// Resolves the trait arguments that several impls leave open with those of the only
    /// fitting bound in scope: a bound takes precedence over impls. Returns whether any was.
    pub(super) fn apply_param_bounds(&mut self) -> bool {
        let mut open: Vec<(TypeId, TraitId, Vec<InferTyId>)> = Vec::new();
        for o in &self.cx.obligations {
            if let Obligation::Trait(p) = o
                && let Some(ct) = self.concrete_of(p.self_ty)
            {
                let args: Vec<_> = p
                    .args
                    .iter()
                    .filter_map(|a| match a {
                        InferArg::Type(t) => Some(*t),
                        InferArg::Const(_) => None,
                    })
                    .collect();
                if args.iter().any(|&a| self.is_general_var(a)) {
                    open.push((ct, p.trait_id, args));
                }
            }
        }
        let mut progress = false;
        for (ct, tid, args) in open {
            let Some(hints) = self.bc.ty_trait_bound_hints.get(&ct) else {
                continue;
            };
            let bounds: Vec<Vec<TypeId>> = hints
                .iter()
                .filter(|(t, a)| *t == tid && a.len() == args.len())
                .map(|(_, a)| a.clone())
                .collect();
            let mut fitting = Vec::new();
            for b in bounds {
                let snap = self.cx.snapshot_light();
                if self.unify_with_types(&args, &b) {
                    fitting.push(b);
                }
                self.cx.rollback_light(snap);
            }
            if let [b] = &fitting[..] {
                progress |= self.unify_with_types(&args, b);
            }
        }
        progress
    }

    fn unify_with_types(&mut self, args: &[InferTyId], types: &[TypeId]) -> bool {
        args.iter().zip(types).all(|(&a, &t)| {
            let t = self.cx.concrete(t);
            self.cx.unify(self.bc.sema, a, t).is_ok()
        })
    }

    fn trait_decl_item(
        &mut self,
        tid: TraitId,
        name: &str,
        self_ty: InferTyId,
        subst: InferSubst,
        recv: Option<Receiver<'_>>,
    ) -> Option<Item> {
        let tr = &self.bc.sema.traits[tid.0 as usize];
        let decl = tr.decl.items.iter().find_map(|it| match it {
            TraitItem::Fn(f) if f.name == name => Some(f.clone()),
            _ => None,
        })?;
        let item = method_item(FnSource::Trait(tid), decl, tr.mod_id, Some(self_ty), subst);
        self.accepts(&item, recv).then_some(item)
    }

    /// The function `name` of the trait `tid` for `self_ty`, which must implement the trait.
    pub(super) fn trait_item(
        &mut self,
        tid: TraitId,
        trait_args: &[GenericArg],
        name: &str,
        self_ty: InferTyId,
        recv: Option<Receiver<'_>>,
    ) -> Option<Item> {
        let snap = self.cx.snapshot_light();
        let generics = self.bc.sema.traits[tid.0 as usize].decl.generics.clone();
        let mut subst = InferSubst {
            self_trait_id: Some(tid),
            ..Default::default()
        };
        let args = self.instantiate_generics(&generics, trait_args, &[], &mut subst);
        subst.self_trait_args.clone_from(&args);
        let Some(item) = self.trait_decl_item(tid, name, self_ty, subst, recv) else {
            self.cx.rollback_light(snap);
            return None;
        };
        self.cx.register(Obligation::Trait(TraitPredicate {
            self_ty,
            trait_id: tid,
            args,
            assoc_eqs: Vec::new(),
        }));
        Some(item)
    }

    /// Whether an impl of `tid` may apply to `ty`.
    pub(super) fn may_implement(&mut self, ty: InferTyId, tid: TraitId) -> bool {
        if self.is_general_var(ty) {
            return false;
        }
        if let Some(ct) = self.concrete_of(ty) {
            return self.bc.sema.type_implements_trait(ct, tid);
        }
        let snap = self.cx.snapshot();
        let generics = self.bc.sema.traits[tid.0 as usize].decl.generics.clone();
        let args = self.instantiate_generics(&generics, &[], &[], &mut InferSubst::default());
        let pred = TraitPredicate {
            self_ty: ty,
            trait_id: tid,
            args,
            assoc_eqs: Vec::new(),
        };
        let ok = self.cx.trait_may_hold(self.bc.sema, &pred);
        self.cx.rollback(snap);
        ok
    }

    /// The associated function `name` of `self_ty`: an inherent one, or that of a trait.
    pub(super) fn assoc_item(&mut self, self_ty: InferTyId, name: &str) -> Option<Item> {
        if let Some(item) = self.inherent_item(self_ty, name, None) {
            return Some(item);
        }
        let tids = self.bc.traits_in_scope_for_method(name);
        tids.into_iter().find_map(|tid| {
            self.may_implement(self_ty, tid)
                .then(|| self.trait_item(tid, &[], name, self_ty, None))
                .flatten()
        })
    }

    /// The type of the function, associated function, or tuple constructor that `segs` names.
    pub(super) fn fn_item_ty(
        &mut self,
        segs: &[String],
        parent_ty_args: &[GenericArg],
        site: Site<'_>,
    ) -> Option<InferTyId> {
        let mod_id = self.bc.mod_id;
        let item = if let Some(gfid) = self.bc.sema.resolve_generic_fn_path(segs, mod_id) {
            let tpl = self.bc.sema.generic_fns[gfid.0 as usize].clone();
            Some(method_item(
                FnSource::Free(gfid),
                tpl.decl,
                tpl.mod_id,
                None,
                InferSubst::default(),
            ))
        } else if let Some(ctor) = self.lower_ctor_path(segs, parent_ty_args, site.ty_args) {
            return Some(ctor);
        } else {
            self.lower_assoc_fn_path(segs, parent_ty_args)
        };
        if let Some(item) = item {
            let (params, ret) = self.item_sig(item, site);
            return Some(self.fn_sig_ty(params, ret));
        }
        if let Some(fid) = self.bc.sema.resolve_fn_path(segs, mod_id, self.bc.self_ty) {
            let (params, ret) = self.item_sig(Item::Fn(fid), site);
            return Some(self.fn_sig_ty(params, ret));
        }
        let eid = self.bc.sema.resolve_extern_fn_path(segs, mod_id)?;
        self.record_callee(site, FnSource::Extern(eid));
        let sig = self.bc.sema.extern_fns[eid.0 as usize].clone();
        let params = sig.params.iter().map(|&p| self.cx.concrete(p)).collect();
        let ret = self.cx.concrete(sig.ret);
        Some(self.cx.alloc(InferTy::FnSig {
            params,
            ret,
            ptr: Some(FnPtrAbi {
                is_c_abi: true,
                is_variadic: sig.is_variadic,
            }),
        }))
    }

    fn lower_assoc_fn_path(
        &mut self,
        segs: &[String],
        parent_ty_args: &[GenericArg],
    ) -> Option<Item> {
        let (name, owner) = segs.split_last().filter(|(_, o)| !o.is_empty())?;
        if let Some(self_ty) = self.lower_path_type(owner, parent_ty_args) {
            return self.assoc_item(self_ty, name);
        }
        let tid = self.bc.sema.resolve_trait_path(owner, self.bc.mod_id)?;
        let self_ty = self.cx.fresh_ty_var();
        self.supertrait_item(tid, parent_ty_args, name, self_ty)
    }

    /// The function `name` of `tid` or of a supertrait.
    pub(super) fn supertrait_item(
        &mut self,
        tid: TraitId,
        trait_args: &[GenericArg],
        name: &str,
        self_ty: InferTyId,
    ) -> Option<Item> {
        self.bc
            .sema
            .collect_supertraits(tid)
            .into_iter()
            .find_map(|t| {
                let args = if t == tid { trait_args } else { &[] };
                self.trait_item(t, args, name, self_ty, None)
            })
    }

    /// The type a path names, with a variable for each omitted type argument.
    pub(super) fn lower_path_type(
        &mut self,
        segs: &[String],
        ty_args: &[GenericArg],
    ) -> Option<InferTyId> {
        let mod_id = self.bc.mod_id;
        if ty_args.is_empty()
            && let Some(ct) = self
                .bc
                .sema
                .resolve_type_path_or_assoc(segs, mod_id, self.bc.self_ty)
        {
            return Some(self.cx.concrete(ct));
        }
        let raw = self.bc.sema.resolve_generic_type_path(segs, mod_id)?;
        let tpl = self.bc.sema.generic_types[raw.0 as usize].clone();
        let mut subst = InferSubst::default();
        let mut args = self.instantiate_generics(&tpl.generics, ty_args, &[], &mut subst);
        if !ty_args.is_empty() {
            self.apply_param_defaults(
                &tpl.generics,
                ty_args.len(),
                tpl.mod_id,
                &mut args,
                &mut subst,
            );
        }
        Some(match &tpl.kind {
            GenericTypeKind::Alias(te) => {
                self.cx
                    .lower_type_expr(self.bc.sema, te, tpl.mod_id, None, &subst)
            }
            _ => self.cx.alloc(InferTy::Adt { gid: raw, args }),
        })
    }

    /// Replaces the parameters from `given` on with their defaults.
    fn apply_param_defaults(
        &mut self,
        generics: &[GenericParam],
        given: usize,
        mod_id: usize,
        args: &mut [InferArg],
        subst: &mut InferSubst,
    ) {
        for (gp, arg) in generics.iter().zip(args).skip(given) {
            match gp {
                GenericParam::Type(tp) => {
                    if let Some(te) = &tp.default {
                        let t = self
                            .cx
                            .lower_type_expr(self.bc.sema, te, mod_id, None, subst);
                        subst.types.insert(tp.name.clone(), t);
                        *arg = InferArg::Type(t);
                    }
                }
                GenericParam::Const(cp) => {
                    if let Some(ce) = &cp.default {
                        let c = self.cx.lower_const_expr(self.bc.sema, ce, mod_id, subst);
                        subst.consts.insert(cp.name.clone(), c);
                        *arg = InferArg::Const(c);
                    }
                }
            }
        }
    }

    /// The function type of a tuple struct or tuple variant constructor.
    fn lower_ctor_path(
        &mut self,
        segs: &[String],
        parent_ty_args: &[GenericArg],
        ty_args: &[GenericArg],
    ) -> Option<InferTyId> {
        let (mod_id, self_ty) = (self.bc.mod_id, self.bc.self_ty);
        let explicit = if ty_args.is_empty() {
            parent_ty_args
        } else {
            ty_args
        };
        if explicit.is_empty() {
            let variant = self
                .bc
                .sema
                .resolve_enum_variant_path_or_assoc(segs, mod_id, self_ty);
            let owner = match variant {
                Some((ety, _)) => Some(ety),
                None => self.bc.sema.resolve_type_path(segs, mod_id, self_ty),
            };
            if let Some(ty) = owner {
                let fields = match (self.bc.sema.types.get(ty), variant) {
                    (TypeKind::Enum(et), Some((_, idx))) => {
                        let v = et.variants.get(idx)?;
                        v.is_tuple.then(|| v.fields.clone())
                    }
                    (TypeKind::Struct(st), None) => st.is_tuple.then(|| st.fields.clone()),
                    _ => None,
                }?;
                let params = fields.iter().map(|f| self.cx.concrete(f.ty)).collect();
                let ret = self.cx.concrete(ty);
                return Some(self.fn_sig_ty(params, ret));
            }
        }
        let variant = self.bc.sema.resolve_generic_enum_variant_path(segs, mod_id);
        let raw = match variant {
            Some((gid, _)) => gid,
            None => self.bc.sema.resolve_generic_type_path(segs, mod_id)?,
        };
        let gid = self.bc.sema.unwrap_generic_type_alias(raw);
        let tpl = self.bc.sema.generic_types[gid.0 as usize].clone();
        let kind = match (&tpl.kind, variant) {
            (GenericTypeKind::Enum(ed), Some((_, idx))) => &ed.variants.get(idx)?.kind,
            (GenericTypeKind::Struct(sd), None) => &sd.kind,
            _ => return None,
        };
        let StructKind::Tuple(fields) = kind else {
            return None;
        };
        let mut subst = InferSubst::default();
        let args = self.instantiate_generics(&tpl.generics, explicit, &[], &mut subst);
        let ret = self.cx.alloc(InferTy::Adt { gid, args });
        let params = fields
            .iter()
            .map(|f| {
                self.cx
                    .lower_type_expr(self.bc.sema, &f.ty, tpl.mod_id, Some(ret), &subst)
            })
            .collect();
        Some(self.fn_sig_ty(params, ret))
    }

    fn is_array(&self, ty: InferTyId) -> bool {
        matches!(
            self.cx.node(self.cx.resolve_shallow(ty)),
            InferTy::Array { .. }
        ) || self
            .concrete_of(ty)
            .is_some_and(|ct| matches!(self.bc.sema.types.get(ct), TypeKind::Array { .. }))
    }

    /// The types `ty` dereferences to, itself first. An array ends the chain as a slice.
    pub(super) fn autoderef_steps(&mut self, ty: InferTyId) -> Vec<InferTyId> {
        let mut steps = vec![self.cx.resolve_shallow(ty)];
        while steps.len() < MAX_AUTODEREF {
            let cur = *steps.last().unwrap_or(&ty);
            let next = match (self.cx.node(cur), self.concrete_of(cur)) {
                (InferTy::Array { elem, .. }, _) => {
                    let elem = *elem;
                    Some(self.cx.alloc(InferTy::Slice(elem)))
                }
                (_, Some(ct)) if let TypeKind::Array { elem, .. } = *self.bc.sema.types.get(ct) => {
                    let slice = self.bc.sema.types.intern_slice(elem);
                    Some(self.cx.concrete(slice))
                }
                _ => self.deref_step(cur),
            };
            let Some(next) = next.map(|n| self.cx.resolve_shallow(n)) else {
                break;
            };
            if steps.contains(&next) {
                break;
            }
            steps.push(next);
        }
        steps
    }

    /// Finds the method a call names, as the reference's method lookup does: for each
    /// dereference of the receiver, by value and then by reference, inherent methods and then
    /// those of traits in scope. Returns its parameter types after `self` and result type.
    pub(super) fn method_sig(
        &mut self,
        recv: InferTyId,
        name: &str,
        args: &'a [Expr],
        env: &Env,
        site: Site<'_>,
    ) -> Option<(Vec<InferTyId>, InferTyId)> {
        let str_fn = self.str_pattern_fn(name, args, env);
        let str_fn = str_fn.as_deref().unwrap_or(name);
        let steps = self.autoderef_steps(recv);
        let tids = self.bc.traits_in_scope_for_method(name);
        for (i, &step) in steps.iter().enumerate() {
            if self.is_general_var(step) {
                return None;
            }
            for autoref in [None, Some(false), Some(true)] {
                let ty = match autoref {
                    None if self.is_unsized(step) => continue,
                    None => step,
                    Some(mutable) => self.cx.alloc(InferTy::Ref {
                        mutable,
                        inner: step,
                    }),
                };
                let recv = Some(Receiver {
                    ty,
                    args: args.len(),
                    str_fn,
                });
                let mut selves = vec![ty];
                selves.extend(self.ref_target(ty));
                selves.extend(steps[i + 1..].iter().copied());
                let mut item = None;
                for &s in &selves {
                    item = self.inherent_item(s, name, recv);
                    if item.is_some() {
                        break;
                    }
                }
                if item.is_none() {
                    item = self.trait_method_item(&tids, &selves, name, recv);
                }
                if let Some(item) = item {
                    let (mut params, ret) = self.item_sig(item, site);
                    params.remove(0);
                    let unsize = i > 0 && self.is_array(steps[i - 1]);
                    if let Some(callee) = self.callees.get_mut(&site.key) {
                        callee.adjust = Some(Adjust {
                            derefs: i - usize::from(unsize),
                            autoref,
                            unsize,
                        });
                    }
                    return Some((params, ret));
                }
            }
        }
        None
    }

    fn trait_method_item(
        &mut self,
        tids: &[TraitId],
        selves: &[InferTyId],
        name: &str,
        recv: Option<Receiver<'_>>,
    ) -> Option<Item> {
        for &s in selves {
            for &tid in tids {
                if self.may_implement(s, tid)
                    && let Some(item) = self.trait_item(tid, &[], name, s, recv)
                {
                    return Some(item);
                }
            }
        }
        None
    }

    /// The function of `core::str` that implements the method `name` for the kind of pattern
    /// in `args`; each kind has its own.
    fn str_pattern_fn(&mut self, name: &str, args: &'a [Expr], env: &Env) -> Option<String> {
        if args.is_empty() || !self.core_str_has(&alloc::format!("{name}_fn")) {
            return None;
        }
        for arg in args {
            let suffix = if matches!(arg.kind, ExprKind::Closure { .. }) {
                "fn"
            } else {
                let ty = self.lower_value_expr(arg, env);
                self.cx.solve_obligations(self.bc.sema);
                match self.str_pattern_kind(ty) {
                    Some(kind) => kind,
                    // The count of `splitn`.
                    None => continue,
                }
            };
            let found = alloc::format!("{name}_{suffix}");
            return self.core_str_has(&found).then_some(found);
        }
        None
    }

    fn core_str_has(&self, name: &str) -> bool {
        let sema = &self.bc.sema;
        sema.core_mod_id
            .and_then(|core| sema.modules[core].submodules.get("str"))
            .is_some_and(|&m| {
                sema.modules[m].fns.contains_key(name)
                    || sema.modules[m].generic_fns.contains_key(name)
            })
    }

    fn str_pattern_kind(&mut self, ty: InferTyId) -> Option<&'static str> {
        let by_ref = self.ref_target(ty);
        let elem = self.expected_elem(Some(by_ref.unwrap_or(ty)));
        if elem.is_some_and(|e| self.concrete_of(e) == Some(TY_CHAR)) {
            return Some(if by_ref.is_some() {
                "char_slice"
            } else {
                "char_arr"
            });
        }
        let ct = self.concrete_of(ty);
        if ct.is_some_and(|ct| self.bc.sema.types.is_int(ct)) || self.is_int_var(ty) {
            return None;
        }
        Some(if ct == Some(TY_CHAR) {
            "char"
        } else if self.callable_sig(ty).is_some() {
            "fn"
        } else {
            "str"
        })
    }
}
