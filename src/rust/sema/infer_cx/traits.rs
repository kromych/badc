//! Principled trait obligation selection and associated-type projection
//! normalization for `InferCx`.

use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::rust::ast::*;
use crate::rust::span::Span;
use crate::rust::types::*;

use super::super::generics::TraitId;
use super::super::{ImplTargetHead, Sema};
use super::lower::{ParamDecl, Scope};
use super::{InferArg, InferCx, InferSubst, InferTy, InferTyId, VarKind};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TraitPredicate {
    pub self_ty: InferTyId,
    pub trait_id: TraitId,
    pub args: Vec<InferArg>,
    pub assoc_eqs: Vec<(String, InferTyId)>,
}

impl TraitPredicate {
    pub(super) fn new(self_ty: InferTyId, trait_id: TraitId, args: Vec<InferArg>) -> Self {
        TraitPredicate {
            self_ty,
            trait_id,
            args,
            assoc_eqs: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Obligation {
    Trait(TraitPredicate),
    FnBound {
        self_ty: InferTyId,
        params: Vec<InferTyId>,
        ret: InferTyId,
        is_async: bool,
    },
    Projection {
        target: InferTyId,
        self_ty: InferTyId,
        trait_id: Option<TraitId>,
        trait_args: Vec<InferArg>,
        assoc: String,
    },
    GatProjection {
        target: InferTyId,
        self_ty: InferTyId,
        trait_id: Option<TraitId>,
        trait_args: Vec<InferArg>,
        assoc: String,
        assoc_args: Vec<InferArg>,
    },
}

enum SelectOutcome {
    Solved,
    Ambiguous,
    NoMatch,
}

/// An impl that applies, with its parameters and the type it is for.
pub(super) struct ImplMatch {
    pub(super) subst: InferSubst,
    pub(super) self_ty: InferTyId,
}

impl InferCx {
    /// Registers the bounds declared on `generics` and in where clauses.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn enqueue_generic_bounds(
        &mut self,
        sema: &mut Sema,
        generics: &[GenericParam],
        where_trait_bounds: &[(TypeExpr, Vec<String>, Vec<GenericArg>)],
        where_assoc_bounds: &[(TypeExpr, Vec<String>, String, TypeExpr)],
        mod_id: usize,
        self_ty: Option<InferTyId>,
        subst: &InferSubst,
    ) {
        let scope = Scope::new(mod_id, self_ty, subst);
        for gp in generics {
            let GenericParam::Type(tp) = gp else {
                continue;
            };
            let Some(&ty) = subst.types.get(&tp.name) else {
                continue;
            };
            if let Some(fb) = &tp.fn_bound {
                self.enqueue_fn_bound(sema, ty, fb, scope);
            }
            for (path, args) in tp.declared_bounds() {
                let eqs = tp.assoc_bounds.iter().filter(|(p, _, _)| p == path);
                let eqs = eqs.map(|(_, name, te)| (name, te));
                self.enqueue_trait_bound(sema, ty, path, args, eqs, scope);
            }
        }
        for (lhs, path, args) in where_trait_bounds {
            let ty = self.lower_ty(sema, lhs, scope);
            let of_bound = |l: &TypeExpr, p: &[String]| l.span == lhs.span && p == path;
            let eqs = where_assoc_bounds
                .iter()
                .filter(|(l, p, _, _)| of_bound(l, p));
            let eqs = eqs.map(|(_, _, name, te)| (name, te));
            self.enqueue_trait_bound(sema, ty, path, args, eqs, scope);
        }
    }

    fn enqueue_trait_bound<'e>(
        &mut self,
        sema: &mut Sema,
        bounded: InferTyId,
        path: &[String],
        args: &[GenericArg],
        assoc_eqs: impl Iterator<Item = (&'e String, &'e TypeExpr)>,
        scope: Scope<'_>,
    ) {
        if path == ["__fn_bound"] {
            if let Some(GenericArg::Type(TypeExpr {
                kind: TypeExprKind::ImplFn(fb),
                ..
            })) = args.first()
            {
                self.enqueue_fn_bound(sema, bounded, fb, scope);
            }
            return;
        }
        let Some(trait_id) = sema.resolve_trait_path(path, scope.mod_id) else {
            return;
        };
        let args = self.lower_trait_args(sema, trait_id, args, bounded, scope);
        let mut bound = TraitPredicate::new(bounded, trait_id, args);
        for (assoc, te) in assoc_eqs {
            let ty = self.lower_ty(sema, te, scope);
            match self.declaring_trait(sema, &bound, assoc) {
                Some((tid, trait_args)) if tid != trait_id => {
                    self.register(Obligation::Projection {
                        target: ty,
                        self_ty: bounded,
                        trait_id: Some(tid),
                        trait_args,
                        assoc: assoc.clone(),
                    });
                }
                _ => bound.assoc_eqs.push((assoc.clone(), ty)),
            }
        }
        self.register(Obligation::Trait(bound));
    }

    fn enqueue_fn_bound(
        &mut self,
        sema: &mut Sema,
        bounded: InferTyId,
        bound: &FnBound,
        scope: Scope<'_>,
    ) {
        let (params, ret) = self.lower_sig(sema, &bound.params, bound.ret.as_deref(), scope);
        self.register(Obligation::FnBound {
            self_ty: bounded,
            params,
            ret,
            is_async: bound.is_async,
        });
    }

    pub(crate) fn solve_obligations(&mut self, sema: &mut Sema) {
        if self.obligations.is_empty() || self.progress_epoch == self.last_solved_epoch {
            return;
        }
        sema.sync_trait_impl_index();
        const MAX_ROUNDS: usize = 32;
        const MAX_OBLIGATIONS: usize = 4096;
        for _ in 0..MAX_ROUNDS {
            if self.obligations.is_empty() || self.obligations.len() > MAX_OBLIGATIONS {
                break;
            }
            let start_epoch = self.progress_epoch;
            let start_len = self.obligations.len();
            let pending = core::mem::take(&mut self.obligations);
            let mut deferred = Vec::new();
            let mut any_solved = false;

            for ob in pending {
                match self.process_obligation(sema, &ob) {
                    SelectOutcome::Solved => {
                        any_solved = true;
                    }
                    SelectOutcome::Ambiguous => {
                        deferred.push(ob);
                    }
                    SelectOutcome::NoMatch => {
                        if self.obligation_has_var(&ob) {
                            deferred.push(ob);
                        }
                    }
                }
            }

            // Keep newly spawned sub-obligations at the front so they resolve promptly.
            let newly_spawned = core::mem::take(&mut self.obligations);
            self.obligations = newly_spawned;
            self.obligations.extend(deferred);

            if !any_solved
                && self.progress_epoch == start_epoch
                && self.obligations.len() == start_len
            {
                break;
            }
        }
        self.last_solved_epoch = self.progress_epoch;
    }

    /// The associated type `assoc` of `trait_id` for `self_ty`, or `None` without any effect
    /// while no impl is selected. Pending obligations take no part in the selection.
    pub(super) fn project(
        &mut self,
        sema: &mut Sema,
        self_ty: InferTyId,
        trait_id: TraitId,
        assoc: &str,
    ) -> Option<InferTyId> {
        let solved = self.last_solved_epoch;
        let outer = core::mem::take(&mut self.obligations);
        let snap = self.snapshot_light();
        let target = self.fresh_ty_var();
        self.register(Obligation::Projection {
            target,
            self_ty,
            trait_id: Some(trait_id),
            trait_args: Vec::new(),
            assoc: String::from(assoc),
        });
        self.solve_obligations(sema);
        let res = self.resolve_shallow(target);
        if res == target {
            self.rollback_light(snap);
        }
        let nested = core::mem::replace(&mut self.obligations, outer);
        self.obligations.extend(nested);
        self.last_solved_epoch = solved;
        (res != target).then_some(res)
    }

    fn process_obligation(&mut self, sema: &mut Sema, ob: &Obligation) -> SelectOutcome {
        match ob {
            Obligation::FnBound {
                self_ty,
                params,
                ret,
                is_async,
            } => {
                let mut st = self.resolve_shallow(*self_ty);
                // `&F` and `&mut F` are callable if `F` is.
                while let InferTy::Ref { inner, .. } = *self.node(st) {
                    st = self.resolve_shallow(inner);
                }
                let unify_fn_ret = |cx: &mut InferCx, sema: &mut Sema, sr: InferTyId| -> bool {
                    if !*is_async {
                        return cx.unify(sema, sr, *ret).is_ok();
                    }
                    let future_tid = sema.core_trait_id("future", "Future");
                    let sr_res = cx.resolve_shallow(sr);
                    if let InferTy::Opaque { ref bounds, .. } = cx.node(sr_res).clone()
                        && let Some(out_ty) = bounds.iter().find_map(|b| {
                            (future_tid.is_none_or(|ft| b.trait_id == ft))
                                .then(|| {
                                    b.assoc_eqs
                                        .iter()
                                        .find(|(n, _)| n == "Output")
                                        .map(|(_, t)| *t)
                                })
                                .flatten()
                        })
                    {
                        return cx.unify(sema, out_ty, *ret).is_ok();
                    }
                    if let InferTy::Concrete(ct) = *cx.node(sr_res)
                        && let Some(out_ty) = sema.resolve_assoc_type(ct, future_tid, "Output")
                    {
                        let oid = cx.concrete(out_ty);
                        return cx.unify(sema, oid, *ret).is_ok();
                    }
                    if future_tid.is_some() {
                        cx.register(Obligation::Projection {
                            target: *ret,
                            self_ty: sr_res,
                            trait_id: future_tid,
                            trait_args: Vec::new(),
                            assoc: String::from("Output"),
                        });
                    }
                    true
                };
                match self.node(st).clone() {
                    InferTy::Var(v) => match self.var_kind(v) {
                        VarKind::Int | VarKind::Float => SelectOutcome::NoMatch,
                        VarKind::General | VarKind::MaybeUnsized => SelectOutcome::Ambiguous,
                    },
                    InferTy::FnSig {
                        params: sp,
                        ret: sr,
                        ..
                    }
                    | InferTy::Opaque {
                        fn_sig: Some((sp, sr)),
                        ..
                    } => {
                        if sp.len() != params.len() {
                            return SelectOutcome::NoMatch;
                        }
                        let snap = self.snapshot_light();
                        let mut ok = true;
                        for (&a, &b) in sp.iter().zip(params.iter()) {
                            if self.unify(sema, a, b).is_err() {
                                ok = false;
                                break;
                            }
                        }
                        if ok && !unify_fn_ret(self, sema, sr) {
                            ok = false;
                        }
                        if ok {
                            SelectOutcome::Solved
                        } else {
                            self.rollback_light(snap);
                            SelectOutcome::NoMatch
                        }
                    }
                    InferTy::Concrete(ct)
                    | InferTy::Opaque {
                        underlying: Some(ct),
                        ..
                    } => {
                        if *is_async {
                            let Some((cp, cr)) = self.concrete_fn_sig(sema, ct) else {
                                return SelectOutcome::NoMatch;
                            };
                            if cp.len() != params.len() {
                                return SelectOutcome::NoMatch;
                            }
                            let snap = self.snapshot_light();
                            let mut ok = true;
                            for (a, &b) in cp.into_iter().zip(params.iter()) {
                                if self.unify(sema, a, b).is_err() {
                                    ok = false;
                                    break;
                                }
                            }
                            if ok && !unify_fn_ret(self, sema, cr) {
                                ok = false;
                            }
                            if ok {
                                SelectOutcome::Solved
                            } else {
                                self.rollback_light(snap);
                                SelectOutcome::NoMatch
                            }
                        } else {
                            let sig_ty = self.alloc(InferTy::FnSig {
                                params: params.clone(),
                                ret: *ret,
                                ptr: None,
                            });
                            let snap = self.snapshot_light();
                            if self.unify(sema, st, sig_ty).is_ok() {
                                SelectOutcome::Solved
                            } else {
                                self.rollback_light(snap);
                                SelectOutcome::NoMatch
                            }
                        }
                    }
                    _ => SelectOutcome::NoMatch,
                }
            }
            Obligation::Trait(pred) => self.select_trait_predicate(sema, pred),
            Obligation::Projection {
                target,
                self_ty,
                trait_id,
                trait_args,
                assoc,
            } => self.normalize_projection(sema, *target, *self_ty, *trait_id, trait_args, assoc),
            Obligation::GatProjection {
                target,
                self_ty,
                trait_id,
                trait_args,
                assoc,
                assoc_args,
            } => self.normalize_gat_projection(
                sema, *target, *self_ty, *trait_id, trait_args, assoc, assoc_args,
            ),
        }
    }

    /// The heads that the target of an impl for `ty` may have, other than a type parameter, or
    /// `None` while the type is open.
    pub(super) fn target_heads(&self, sema: &Sema, ty: InferTyId) -> Option<Vec<ImplTargetHead>> {
        const INTS: [TypeId; 12] = [
            TY_I8, TY_I16, TY_I32, TY_I64, TY_I128, TY_ISIZE, TY_U8, TY_U16, TY_U32, TY_U64,
            TY_U128, TY_USIZE,
        ];
        let concrete = |types: &[TypeId]| {
            types
                .iter()
                .copied()
                .map(ImplTargetHead::Concrete)
                .collect()
        };
        let ty = self.resolve_shallow(ty);
        let head = match self.node(ty) {
            InferTy::Var(v) => {
                return match self.var_kind(*v) {
                    VarKind::Int => Some(concrete(&INTS)),
                    VarKind::Float => Some(concrete(&[TY_F32, TY_F64])),
                    VarKind::General | VarKind::MaybeUnsized => None,
                };
            }
            InferTy::Concrete(ct)
            | InferTy::Opaque {
                underlying: Some(ct),
                ..
            } => {
                let mut heads: Vec<_> = concrete(&[*ct]);
                heads.extend(sema.secondary_head_for_ty(*ct));
                return Some(heads);
            }
            InferTy::Adt { gid, .. } => {
                ImplTargetHead::Generic(sema.unwrap_generic_type_alias(*gid))
            }
            InferTy::Ref { .. } => ImplTargetHead::Ref,
            InferTy::Ptr { .. } => ImplTargetHead::Ptr,
            InferTy::Slice(_) => ImplTargetHead::Slice,
            InferTy::Array { .. } => ImplTargetHead::Array,
            InferTy::Tuple(es) => ImplTargetHead::Tuple(es.len()),
            InferTy::FnSig { .. } | InferTy::Opaque { .. } => return Some(Vec::new()),
        };
        Some(alloc::vec![head])
    }

    pub(super) fn instantiate_impl_generics(&mut self, block: &Rc<ImplBlock>) -> InferSubst {
        let mut subst = InferSubst::default();
        for gp in &block.generics {
            let arg = match gp {
                GenericParam::Type(tp) => {
                    InferArg::Type(self.fresh_ty_var_for_param(tp, &block.where_trait_bounds))
                }
                GenericParam::Const(_) => InferArg::Const(self.fresh_const_var()),
            };
            subst.bind(gp, arg);
        }
        if !block.generics.is_empty() {
            subst.decls.push(ParamDecl::Impl(Rc::clone(block)));
        }
        subst
    }

    /// The impls of `trait_id` that may apply to `ty`, or `None` while the type is open.
    fn impl_candidates(&self, sema: &Sema, trait_id: TraitId, ty: InferTyId) -> Option<Vec<usize>> {
        let mut heads = self.target_heads(sema, ty)?;
        let mut found = Vec::new();
        // An impl for `(u8, u8)` can apply to `(?A, ?B)`.
        for &head in &heads {
            let by_shape = &sema.trait_concrete_impls_by_shape;
            found.extend(by_shape.get(&(trait_id, head)).into_iter().flatten());
        }
        let is_callable = match self.node(self.resolve_shallow(ty)) {
            InferTy::FnSig { .. }
            | InferTy::Opaque {
                fn_sig: Some(_), ..
            } => true,
            InferTy::Concrete(ct)
            | InferTy::Opaque {
                underlying: Some(ct),
                ..
            } => {
                sema.closures.contains_key(ct) || matches!(sema.types.get(*ct), TypeKind::FnPtr(_))
            }
            _ => false,
        };
        if is_callable && let Some(impls) = sema.trait_fn_bound_blanket_impls.get(&trait_id) {
            found.extend(impls);
        }
        heads.extend([ImplTargetHead::Unresolved, ImplTargetHead::Blanket]);
        for head in heads {
            let by_head = &sema.trait_impls_by_trait_head;
            found.extend(by_head.get(&(trait_id, head)).into_iter().flatten());
        }
        found.sort_unstable();
        found.dedup();
        Some(found)
    }

    /// Matches the header of the impl `imp_idx`, but not its bounds, with `pred`.
    pub(super) fn try_match_impl(
        &mut self,
        sema: &mut Sema,
        imp_idx: usize,
        pred: &TraitPredicate,
    ) -> Option<ImplMatch> {
        let imp = &sema.trait_impls[imp_idx];
        if imp.block.is_negative {
            return None;
        }
        let (imp_mod, block) = (imp.mod_id, Rc::clone(&imp.block));
        let (_, imp_targs) = block.trait_path.as_ref()?;
        let mut subst = self.instantiate_impl_generics(&block);
        let imp_self = self.lower_type_expr(sema, &block.target, imp_mod, None, &subst);
        if self.unify(sema, imp_self, pred.self_ty).is_err() {
            return None;
        }
        let scope = Scope::new(imp_mod, Some(imp_self), &subst);
        let args = self.lower_trait_args(sema, pred.trait_id, imp_targs, imp_self, scope);
        if !pred.args.is_empty() && self.unify_args(sema, &args, &pred.args).is_err() {
            return None;
        }
        subst.self_trait_id = Some(pred.trait_id);
        subst.self_trait_args = args;
        // An impl that gives an associated type another value than the predicate does not apply.
        for (name, expected) in &pred.assoc_eqs {
            if let Some(ta) = assoc_type_decl(&block, name) {
                let ty = self.lower_type_expr(sema, &ta.ty, imp_mod, Some(imp_self), &subst);
                if self.unify(sema, ty, *expected).is_err() {
                    return None;
                }
            }
        }
        Some(ImplMatch {
            subst,
            self_ty: imp_self,
        })
    }

    /// Whether the impl `imp_idx` may apply to `pred`. Binds nothing.
    pub(super) fn impl_may_apply(
        &mut self,
        sema: &mut Sema,
        imp_idx: usize,
        pred: &TraitPredicate,
    ) -> bool {
        let snap = self.snapshot_light();
        let found = self.try_match_impl(sema, imp_idx, pred);
        let applies = found.is_some_and(|m| self.impl_bounds_may_hold(sema, imp_idx, &m));
        self.rollback_light(snap);
        applies
    }

    /// Whether the bounds of the impl `imp_idx` may hold. The caller rolls back what this binds.
    pub(super) fn impl_bounds_may_hold(
        &mut self,
        sema: &mut Sema,
        imp_idx: usize,
        found: &ImplMatch,
    ) -> bool {
        const MAX_DEPTH: u8 = 6;
        if self.probe_depth >= MAX_DEPTH {
            return true;
        }
        let block = Rc::clone(&sema.trait_impls[imp_idx].block);
        for gp in &block.generics {
            if let GenericParam::Type(tp) = gp
                && !tp.may_be_unsized(&block.where_trait_bounds)
                && let Some(&ty) = found.subst.types.get(&tp.name)
                && self.is_unsized(sema, ty)
            {
                return false;
            }
        }
        let outer = self.obligations.len();
        self.enqueue_impl_bounds(sema, imp_idx, found);
        let nested = self.obligations.split_off(outer);
        self.probe_depth += 1;
        let holds = nested
            .iter()
            .all(|ob| !matches!(self.process_obligation(sema, ob), SelectOutcome::NoMatch));
        self.probe_depth -= 1;
        holds
    }

    fn is_unsized(&self, sema: &Sema, ty: InferTyId) -> bool {
        match self.node(self.resolve_shallow(ty)) {
            InferTy::Slice(_) => true,
            InferTy::Concrete(ct)
            | InferTy::Opaque {
                underlying: Some(ct),
                ..
            } => sema.types.is_unsized(*ct),
            _ => false,
        }
    }

    fn apply_selected_impl(
        &mut self,
        sema: &mut Sema,
        imp_idx: usize,
        pred: &TraitPredicate,
    ) -> SelectOutcome {
        let snap = self.snapshot_light();
        let Some(found) = self.try_match_impl(sema, imp_idx, pred) else {
            self.rollback_light(snap);
            return SelectOutcome::NoMatch;
        };
        self.enqueue_impl_bounds(sema, imp_idx, &found);
        SelectOutcome::Solved
    }

    fn enqueue_impl_bounds(&mut self, sema: &mut Sema, imp_idx: usize, found: &ImplMatch) {
        let imp = &sema.trait_impls[imp_idx];
        let (imp_mod, block) = (imp.mod_id, Rc::clone(&imp.block));
        self.enqueue_generic_bounds(
            sema,
            &block.generics,
            &block.where_trait_bounds,
            &block.where_assoc_bounds,
            imp_mod,
            Some(found.self_ty),
            &found.subst,
        );
    }

    /// Whether some impl may satisfy `pred`. The caller rolls back what this binds.
    pub(super) fn trait_may_hold(&mut self, sema: &mut Sema, pred: &TraitPredicate) -> bool {
        sema.sync_trait_impl_index();
        !matches!(
            self.select_trait_predicate(sema, pred),
            SelectOutcome::NoMatch
        )
    }

    fn select_trait_predicate(&mut self, sema: &mut Sema, pred: &TraitPredicate) -> SelectOutcome {
        let st = self.resolve_shallow(pred.self_ty);
        if let InferTy::Var(v) = *self.node(st)
            && !matches!(self.var_kind(v), VarKind::Int | VarKind::Float)
        {
            return SelectOutcome::Ambiguous;
        }
        if sema.is_marker_trait(pred.trait_id)
            || pred.assoc_eqs.is_empty() && !self.predicate_has_var(pred)
        {
            return match self.known_predicate_holds(sema, pred) {
                Some(false) => SelectOutcome::NoMatch,
                _ => SelectOutcome::Solved,
            };
        }

        // Built-in Fn/FnMut/FnOnce and AsyncFn/AsyncFnMut/AsyncFnOnce lang traits.
        let is_sync_fn = matches!(
            Some(pred.trait_id),
            t if t == sema.core_trait_id("ops", "Fn")
                || t == sema.core_trait_id("ops", "FnMut")
                || t == sema.core_trait_id("ops", "FnOnce")
        );
        let is_async_fn = !is_sync_fn
            && matches!(
                Some(pred.trait_id),
                t if t == sema.core_trait_id("ops", "AsyncFn")
                    || t == sema.core_trait_id("ops", "AsyncFnMut")
                    || t == sema.core_trait_id("ops", "AsyncFnOnce")
            );
        if (is_sync_fn || is_async_fn)
            && let Some(InferArg::Type(args_tup)) = pred.args.first()
        {
            let at = self.resolve_shallow(*args_tup);
            let params_opt = match self.node(at).clone() {
                InferTy::Tuple(ps) => Some(ps),
                InferTy::Concrete(TY_UNIT) => Some(Vec::new()),
                InferTy::Concrete(ct) => match sema.types.get(ct) {
                    TypeKind::Tuple(tt) => {
                        Some(tt.elems.iter().map(|&e| self.concrete(e)).collect())
                    }
                    _ => None,
                },
                _ => None,
            };
            if let Some(ps) = params_opt {
                let ret_ty = pred
                    .assoc_eqs
                    .iter()
                    .find(|(n, _)| n == "Output")
                    .map(|(_, t)| *t)
                    .unwrap_or_else(|| self.fresh_ty_var());
                return self.process_obligation(
                    sema,
                    &Obligation::FnBound {
                        self_ty: st,
                        params: ps,
                        ret: ret_ty,
                        is_async: is_async_fn,
                    },
                );
            }
        }

        // Opaque RPIT `impl Trait` matches its own declared trait bounds (and supertraits) directly.
        if let InferTy::Opaque { ref bounds, .. } = self.node(st).clone() {
            let mut all_bounds = bounds.clone();
            for b in bounds {
                self.expand_bound_supertraits(sema, b, &mut all_bounds);
            }
            for b in &all_bounds {
                if b.trait_id == pred.trait_id && b.args.len() == pred.args.len() {
                    let snap = self.snapshot_light();
                    let mut ok = self.unify_args(sema, &b.args, &pred.args).is_ok();
                    if ok {
                        for (aname, rhs_ty) in &pred.assoc_eqs {
                            if let Some((_, brhs)) = b.assoc_eqs.iter().find(|(n, _)| n == aname)
                                && self.unify(sema, *brhs, *rhs_ty).is_err()
                            {
                                ok = false;
                                break;
                            }
                        }
                    }
                    if ok {
                        return SelectOutcome::Solved;
                    }
                    self.rollback_light(snap);
                }
            }
        }

        // An impl for any type takes part, so that `Option<?V>: From<Option<T>>`, which
        // `impl<U> From<U> for Option<U>` also satisfies, stays open.
        let Some(cands) = self.impl_candidates(sema, pred.trait_id, st) else {
            return SelectOutcome::Ambiguous;
        };
        let mut matching = None;
        for idx in cands {
            if self.impl_may_apply(sema, idx, pred) && matching.replace(idx).is_some() {
                return SelectOutcome::Ambiguous;
            }
        }
        match matching {
            Some(idx) => self.apply_selected_impl(sema, idx, pred),
            None => SelectOutcome::NoMatch,
        }
    }

    /// Whether `pred` holds, or `None` if that is not known: it has variables, one of its types
    /// is not lowered yet, or the compiler does not track the marker trait.
    fn known_predicate_holds(&mut self, sema: &mut Sema, pred: &TraitPredicate) -> Option<bool> {
        let self_ty = self.known_type(sema, pred.self_ty)?;
        if Some(pred.trait_id) == sema.core_trait_id("marker", "Copy") {
            return Some(!sema.type_is_non_copy_for_capture(self_ty));
        }
        if Some(pred.trait_id) == sema.core_trait_id("ops", "FnPtr") {
            return Some(matches!(sema.types.get(self_ty), TypeKind::FnPtr(_)));
        }
        if sema.is_marker_trait(pred.trait_id) || sema.is_callable_trait(pred.trait_id) {
            return None;
        }
        let args = self.known_type_args(sema, &pred.args)?;
        Some(sema.type_implements_trait_with_args(self_ty, pred.trait_id, &args))
    }

    /// The types among `args`, or `None` if one is open.
    fn known_type_args(&mut self, sema: &mut Sema, args: &[InferArg]) -> Option<Vec<TypeId>> {
        let types = args.iter().filter_map(|a| match a {
            InferArg::Type(t) => Some(self.known_type(sema, *t)),
            InferArg::Const(_) => None,
        });
        types.collect()
    }

    fn normalize_projection(
        &mut self,
        sema: &mut Sema,
        target: InferTyId,
        self_ty: InferTyId,
        trait_id: Option<TraitId>,
        trait_args: &[InferArg],
        assoc: &str,
    ) -> SelectOutcome {
        let st = self.resolve_shallow(self_ty);
        if let InferTy::Opaque {
            bounds, underlying, ..
        } = self.node(st).clone()
        {
            let mut all_bounds = bounds.clone();
            for b in &bounds {
                self.expand_bound_supertraits(sema, b, &mut all_bounds);
            }
            for b in &all_bounds {
                if trait_id.is_none_or(|tid| b.trait_id == tid)
                    && let Some((_, rhs)) = b.assoc_eqs.iter().find(|(n, _)| n == assoc)
                {
                    let snap = self.snapshot_light();
                    if self.unify(sema, target, *rhs).is_ok() {
                        return SelectOutcome::Solved;
                    }
                    self.rollback_light(snap);
                }
            }
            // For a monomorphized bounded parameter (e.g. `P: Parser` where `P = fn(...) -> Result<T>`),
            // resolve `P::Output` through its declared trait bounds before falling back to an
            // unconstrained `resolve_assoc_type(ct, None, "Output")` (which would hit `FnOnce::Output`).
            if trait_id.is_none()
                && trait_args.is_empty()
                && let Some(ct) = underlying
            {
                for b in &all_bounds {
                    if let Some(resolved) = sema.resolve_assoc_type(ct, Some(b.trait_id), assoc) {
                        let res_id = self.concrete(resolved);
                        let snap = self.snapshot_light();
                        if self.unify(sema, target, res_id).is_ok() {
                            return SelectOutcome::Solved;
                        }
                        self.rollback_light(snap);
                    }
                }
            }
        }
        if let Some(args) = self.known_type_args(sema, trait_args)
            && let Some(ct) = self.known_type(sema, st)
            && let Some(resolved) = sema.resolve_assoc_type_with_args(
                ct,
                trait_id,
                &args,
                assoc,
                &[],
                0,
                None,
                Span::DUMMY,
            )
        {
            let res_id = self.concrete(resolved);
            let snap = self.snapshot_light();
            return if self.unify(sema, target, res_id).is_ok() {
                SelectOutcome::Solved
            } else {
                self.rollback_light(snap);
                SelectOutcome::NoMatch
            };
        }
        if let Some(tid) = trait_id {
            let pred = TraitPredicate {
                self_ty: st,
                trait_id: tid,
                args: trait_args.to_vec(),
                assoc_eqs: vec![(String::from(assoc), target)],
            };
            return self.select_trait_predicate(sema, &pred);
        }
        SelectOutcome::Ambiguous
    }

    #[allow(clippy::too_many_arguments)]
    fn normalize_gat_projection(
        &mut self,
        sema: &mut Sema,
        target: InferTyId,
        self_ty: InferTyId,
        trait_id: Option<TraitId>,
        trait_args: &[InferArg],
        assoc: &str,
        assoc_args: &[InferArg],
    ) -> SelectOutcome {
        let st = self.resolve_shallow(self_ty);
        sema.sync_trait_impl_index();
        let Some(tid) = trait_id else {
            return SelectOutcome::Ambiguous;
        };
        let Some(cands) = self.impl_candidates(sema, tid, st) else {
            return SelectOutcome::Ambiguous;
        };
        let pred = TraitPredicate::new(st, tid, trait_args.to_vec());
        let mut matched = None;
        for idx in cands {
            if assoc_type_decl(&sema.trait_impls[idx].block, assoc).is_none() {
                continue;
            }
            if self.impl_may_apply(sema, idx, &pred) && matched.replace(idx).is_some() {
                return SelectOutcome::Ambiguous;
            }
        }
        let Some(imp_idx) = matched else {
            return SelectOutcome::NoMatch;
        };
        let snap = self.snapshot_light();
        let Some(found) = self.try_match_impl(sema, imp_idx, &pred) else {
            self.rollback_light(snap);
            return SelectOutcome::NoMatch;
        };
        let imp = &sema.trait_impls[imp_idx];
        let (imp_mod, block) = (imp.mod_id, Rc::clone(&imp.block));
        let imp_self = found.self_ty;
        let Some(ta) = assoc_type_decl(&block, assoc) else {
            self.rollback_light(snap);
            return SelectOutcome::NoMatch;
        };
        let mut gat_subst = found.subst.clone();
        for (idx, gp) in ta.generics.iter().enumerate() {
            let arg = assoc_args.get(idx).copied().unwrap_or_else(|| match gp {
                GenericParam::Type(_) => InferArg::Type(self.fresh_ty_var()),
                GenericParam::Const(_) => InferArg::Const(self.fresh_const_var()),
            });
            gat_subst.bind(gp, arg);
        }
        gat_subst.declare(&ta.generics, &[]);
        let aty = self.lower_type_expr(sema, &ta.ty, imp_mod, Some(imp_self), &gat_subst);
        if self.unify(sema, aty, target).is_err() {
            self.rollback_light(snap);
            return SelectOutcome::NoMatch;
        }
        self.enqueue_impl_bounds(sema, imp_idx, &found);
        SelectOutcome::Solved
    }
}

/// The associated type `name` in `block`.
fn assoc_type_decl<'b>(block: &'b ImplBlock, name: &str) -> Option<&'b TypeAliasDecl> {
    block.items.iter().find_map(|it| match &it.kind {
        ItemKind::TypeAlias(ta) if ta.name == name => Some(ta.as_ref()),
        _ => None,
    })
}
