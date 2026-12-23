//! Principled trait obligation selection and associated-type projection
//! normalization for `InferCx`.

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::rust::ast::*;
use crate::rust::types::*;

use super::super::generics::TraitId;
use super::super::{ImplTargetHead, Sema};
use super::{InferArg, InferCx, InferSubst, InferTy, InferTyId};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TraitPredicate {
    pub self_ty: InferTyId,
    pub trait_id: TraitId,
    pub args: Vec<InferArg>,
    pub assoc_eqs: Vec<(String, InferTyId)>,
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
}

enum SelectOutcome {
    Solved,
    Ambiguous,
    NoMatch,
}

impl InferCx {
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
        for gp in generics {
            let GenericParam::Type(__tp) = gp else {
                continue;
            };
            let TypeGenericParam {
                name,
                fn_bound,
                trait_bounds,
                trait_bound_args,
                assoc_bounds,
                ..
            } = __tp.as_ref();
            let Some(&param_ty) = subst.types.get(name) else {
                continue;
            };
            if let Some(fb) = fn_bound {
                let ps: Vec<InferTyId> = fb
                    .params
                    .iter()
                    .map(|p| self.lower_type_expr(sema, p, mod_id, self_ty, subst))
                    .collect();
                let r = match fb.ret.as_deref() {
                    Some(rt) => self.lower_type_expr(sema, rt, mod_id, self_ty, subst),
                    None => self.concrete(TY_UNIT),
                };
                self.obligations.push(Obligation::FnBound {
                    self_ty: param_ty,
                    params: ps,
                    ret: r,
                    is_async: fb.is_async,
                });
            }
            for (bp, bargs) in trait_bound_args {
                if bp.len() == 1 && bp[0] == "__fn_bound" {
                    if let Some(GenericArg::Type(TypeExpr {
                        kind: TypeExprKind::ImplFn(fb),
                        ..
                    })) = bargs.first()
                    {
                        let ps: Vec<InferTyId> = fb
                            .params
                            .iter()
                            .map(|p| self.lower_type_expr(sema, p, mod_id, self_ty, subst))
                            .collect();
                        let r = match fb.ret.as_deref() {
                            Some(rt) => self.lower_type_expr(sema, rt, mod_id, self_ty, subst),
                            None => self.concrete(TY_UNIT),
                        };
                        self.obligations.push(Obligation::FnBound {
                            self_ty: param_ty,
                            params: ps,
                            ret: r,
                            is_async: fb.is_async,
                        });
                    }
                    continue;
                }
                let Some(tid) = sema.resolve_trait_path(bp, mod_id) else {
                    continue;
                };
                let args: Vec<InferArg> = bargs
                    .iter()
                    .map(|ga| match ga {
                        GenericArg::Type(t) => {
                            InferArg::Type(self.lower_type_expr(sema, t, mod_id, self_ty, subst))
                        }
                        GenericArg::Const(c) => {
                            InferArg::Const(self.lower_const_expr(sema, c, mod_id, subst))
                        }
                    })
                    .collect();
                let aeqs: Vec<(String, InferTyId)> = assoc_bounds
                    .iter()
                    .filter(|(ap, _, _)| ap == bp)
                    .map(|(_, aname, ate)| {
                        (
                            aname.clone(),
                            self.lower_type_expr(sema, ate, mod_id, self_ty, subst),
                        )
                    })
                    .collect();
                self.obligations.push(Obligation::Trait(TraitPredicate {
                    self_ty: param_ty,
                    trait_id: tid,
                    args,
                    assoc_eqs: aeqs,
                }));
            }
            for bp in trait_bounds {
                if trait_bound_args.iter().any(|(p, _)| p == bp) {
                    continue;
                }
                let Some(tid) = sema.resolve_trait_path(bp, mod_id) else {
                    continue;
                };
                let aeqs: Vec<(String, InferTyId)> = assoc_bounds
                    .iter()
                    .filter(|(ap, _, _)| ap == bp)
                    .map(|(_, aname, ate)| {
                        (
                            aname.clone(),
                            self.lower_type_expr(sema, ate, mod_id, self_ty, subst),
                        )
                    })
                    .collect();
                if !aeqs.is_empty() || !sema.traits[tid.0 as usize].decl.generics.is_empty() {
                    self.obligations.push(Obligation::Trait(TraitPredicate {
                        self_ty: param_ty,
                        trait_id: tid,
                        args: Vec::new(),
                        assoc_eqs: aeqs,
                    }));
                }
            }
        }

        for (lhs_te, bp, bargs) in where_trait_bounds {
            let lhs_ty = self.lower_type_expr(sema, lhs_te, mod_id, self_ty, subst);
            if bp.len() == 1 && bp[0] == "__fn_bound" {
                if let Some(GenericArg::Type(TypeExpr {
                    kind: TypeExprKind::ImplFn(fb),
                    ..
                })) = bargs.first()
                {
                    let ps: Vec<InferTyId> = fb
                        .params
                        .iter()
                        .map(|p| self.lower_type_expr(sema, p, mod_id, self_ty, subst))
                        .collect();
                    let r = match fb.ret.as_deref() {
                        Some(rt) => self.lower_type_expr(sema, rt, mod_id, self_ty, subst),
                        None => self.concrete(TY_UNIT),
                    };
                    self.obligations.push(Obligation::FnBound {
                        self_ty: lhs_ty,
                        params: ps,
                        ret: r,
                        is_async: fb.is_async,
                    });
                }
                continue;
            }
            let Some(tid) = sema.resolve_trait_path(bp, mod_id) else {
                continue;
            };
            let args: Vec<InferArg> = bargs
                .iter()
                .map(|ga| match ga {
                    GenericArg::Type(t) => {
                        InferArg::Type(self.lower_type_expr(sema, t, mod_id, self_ty, subst))
                    }
                    GenericArg::Const(c) => {
                        InferArg::Const(self.lower_const_expr(sema, c, mod_id, subst))
                    }
                })
                .collect();
            self.obligations.push(Obligation::Trait(TraitPredicate {
                self_ty: lhs_ty,
                trait_id: tid,
                args,
                assoc_eqs: Vec::new(),
            }));
        }

        for (lhs_te, bp, aname, rhs_te) in where_assoc_bounds {
            let lhs_ty = self.lower_type_expr(sema, lhs_te, mod_id, self_ty, subst);
            let rhs_ty = self.lower_type_expr(sema, rhs_te, mod_id, self_ty, subst);
            let tid = sema.resolve_trait_path(bp, mod_id);
            self.obligations.push(Obligation::Projection {
                target: rhs_ty,
                self_ty: lhs_ty,
                trait_id: tid,
                trait_args: Vec::new(),
                assoc: aname.clone(),
            });
        }
    }

    pub(crate) fn solve_obligations(&mut self, sema: &mut Sema) {
        if self.obligations.is_empty()
            || (self.progress_epoch == self.last_solved_epoch
                && self.obligations.len() == self.last_solved_ob_len)
        {
            return;
        }
        sema.sync_trait_impl_index();
        const MAX_ROUNDS: usize = 32;
        const MAX_OBLIGATIONS: usize = 1024;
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
        self.last_solved_ob_len = self.obligations.len();
    }

    fn process_obligation(&mut self, sema: &mut Sema, ob: &Obligation) -> SelectOutcome {
        match ob {
            Obligation::FnBound {
                self_ty,
                params,
                ret,
                is_async,
            } => {
                let st = self.resolve_shallow(*self_ty);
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
                        cx.obligations.push(Obligation::Projection {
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
                    InferTy::Var(_) => SelectOutcome::Ambiguous,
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
                                is_fn_ptr: false,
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
        }
    }

    pub(super) fn heads_for_infer_ty(
        &self,
        sema: &Sema,
        ty: InferTyId,
    ) -> Option<(ImplTargetHead, Option<ImplTargetHead>)> {
        let ty = self.resolve_shallow(ty);
        match self.node(ty) {
            InferTy::Var(_) => None,
            InferTy::Concrete(ct)
            | InferTy::Opaque {
                underlying: Some(ct),
                ..
            } => Some((
                ImplTargetHead::Concrete(*ct),
                sema.secondary_head_for_ty(*ct),
            )),
            InferTy::Adt { gid, .. } => Some((
                ImplTargetHead::Generic(sema.unwrap_generic_type_alias(*gid)),
                None,
            )),
            InferTy::Ref { .. } => Some((ImplTargetHead::Ref, None)),
            InferTy::Ptr { .. } => Some((ImplTargetHead::Ptr, None)),
            InferTy::Slice(_) => Some((ImplTargetHead::Slice, None)),
            InferTy::Array { .. } => Some((ImplTargetHead::Array, None)),
            InferTy::Tuple(es) => Some((ImplTargetHead::Tuple(es.len()), None)),
            InferTy::FnSig { .. }
            | InferTy::Opaque {
                underlying: None, ..
            } => Some((ImplTargetHead::Blanket, None)),
        }
    }

    pub(super) fn head_for_infer_ty(&self, sema: &Sema, ty: InferTyId) -> Option<ImplTargetHead> {
        self.heads_for_infer_ty(sema, ty)
            .map(|(h1, h2)| h2.unwrap_or(h1))
    }

    fn instantiate_impl_generics(&mut self, generics: &[GenericParam]) -> InferSubst {
        let mut subst = InferSubst::default();
        for gp in generics {
            match gp {
                GenericParam::Type(__tp) => {
                    let TypeGenericParam { name, .. } = __tp.as_ref();
                    let v = self.fresh_ty_var();
                    subst.types.insert(name.clone(), v);
                }
                GenericParam::Const(__cp) => {
                    let ConstGenericParam { name, .. } = __cp.as_ref();
                    let c = self.fresh_const_var();
                    subst.consts.insert(name.clone(), c);
                }
            }
        }
        subst
    }

    fn try_match_impl(
        &mut self,
        sema: &mut Sema,
        imp_idx: usize,
        pred: &TraitPredicate,
    ) -> Option<InferSubst> {
        let (imp_mod, block) = {
            let imp = &sema.trait_impls[imp_idx];
            if imp.block.is_negative {
                return None;
            }
            (imp.mod_id, alloc::rc::Rc::clone(&imp.block))
        };
        let (_, imp_targs) = block.trait_path.as_ref()?;
        if !pred.args.is_empty() && imp_targs.len() != pred.args.len() {
            return None;
        }
        let subst = self.instantiate_impl_generics(&block.generics);
        let imp_self = self.lower_type_expr(sema, &block.target, imp_mod, None, &subst);
        if self.unify(sema, imp_self, pred.self_ty).is_err() {
            return None;
        }
        if !pred.args.is_empty() {
            for (imp_ga, pred_arg) in imp_targs.iter().zip(pred.args.iter()) {
                match (imp_ga, pred_arg) {
                    (GenericArg::Type(ite), InferArg::Type(pt)) => {
                        let it = self.lower_type_expr(sema, ite, imp_mod, Some(imp_self), &subst);
                        if self.unify(sema, it, *pt).is_err() {
                            return None;
                        }
                    }
                    (GenericArg::Const(ice), InferArg::Const(pc)) => {
                        let ic = self.lower_const_expr(sema, ice, imp_mod, &subst);
                        if self.unify_const(ic, *pc).is_err() {
                            return None;
                        }
                    }
                    _ => return None,
                }
            }
        }
        // Check fn_bound compatibility when probing blanket impls for callable self types.
        if !self.check_fn_bounds_match(sema, imp_mod, &block, imp_self, &subst) {
            return None;
        }
        Some(subst)
    }

    fn trait_bound_plausible(
        &mut self,
        sema: &mut Sema,
        ty: InferTyId,
        bp: &[String],
        imp_mod: usize,
    ) -> bool {
        let is_skipped_marker = bp.last().is_some_and(|s| {
            matches!(
                s.as_str(),
                "Sized"
                    | "?Sized"
                    | "Send"
                    | "Sync"
                    | "Unpin"
                    | "MetaSized"
                    | "PointeeSized"
                    | "Freeze"
                    | "UnwindSafe"
                    | "RefUnwindSafe"
            )
        });
        if is_skipped_marker {
            return true;
        }
        let ty_res = self.resolve_shallow(ty);
        match self.node(ty_res).clone() {
            InferTy::Concrete(ct)
            | InferTy::Opaque {
                underlying: Some(ct),
                ..
            } => {
                if bp.last().map(String::as_str) == Some("Copy") {
                    return !sema.type_is_non_copy_for_capture(ct);
                }
                if let Some(tid) = sema.resolve_trait_path(bp, imp_mod)
                    && sema.traits[tid.0 as usize].decl.generics.is_empty()
                    && !sema.type_implements_trait(ct, tid)
                {
                    return false;
                }
                true
            }
            InferTy::Adt { gid, .. } => {
                let is_builtin_or_derive = bp.last().is_some_and(|s| {
                    matches!(
                        s.as_str(),
                        "Copy"
                            | "Clone"
                            | "Debug"
                            | "Default"
                            | "PartialEq"
                            | "Eq"
                            | "PartialOrd"
                            | "Ord"
                            | "Hash"
                            | "Fn"
                            | "FnMut"
                            | "FnOnce"
                            | "AsyncFn"
                            | "AsyncFnMut"
                            | "AsyncFnOnce"
                    )
                });
                if is_builtin_or_derive {
                    return true;
                }
                let Some(tid) = sema.resolve_trait_path(bp, imp_mod) else {
                    return true;
                };
                if !sema.traits[tid.0 as usize].decl.generics.is_empty() {
                    return true;
                }
                let canon_gid = sema.unwrap_generic_type_alias(gid);
                let head = ImplTargetHead::Generic(canon_gid);
                if sema
                    .trait_impls_by_trait_head
                    .get(&(tid, head))
                    .is_some_and(|b| !b.is_empty())
                    || sema
                        .trait_impls_by_trait_head
                        .get(&(tid, ImplTargetHead::Blanket))
                        .is_some_and(|b| !b.is_empty())
                {
                    return true;
                }
                if let Some(unres) = sema
                    .trait_impls_by_trait_head
                    .get(&(tid, ImplTargetHead::Unresolved))
                    .cloned()
                {
                    for imp_idx in unres {
                        let (umod, ublock) = {
                            let imp = &sema.trait_impls[imp_idx];
                            (imp.mod_id, alloc::rc::Rc::clone(&imp.block))
                        };
                        let snap = self.snapshot_light();
                        let usubst = self.instantiate_impl_generics(&ublock.generics);
                        let uself = self.lower_type_expr(sema, &ublock.target, umod, None, &usubst);
                        let ok = self.unify(sema, uself, ty_res).is_ok();
                        self.rollback_light(snap);
                        if ok {
                            return true;
                        }
                    }
                }
                false
            }
            _ => true,
        }
    }

    pub(crate) fn check_fn_bounds_match(
        &mut self,
        sema: &mut Sema,
        imp_mod: usize,
        block: &ImplBlock,
        imp_self: InferTyId,
        subst: &InferSubst,
    ) -> bool {
        let mut fn_bounds: Vec<(InferTyId, &FnBound)> = Vec::new();
        for gp in &block.generics {
            if let GenericParam::Type(__tp) = gp
                && let TypeGenericParam {
                    name,
                    fn_bound,
                    trait_bounds,
                    ..
                } = __tp.as_ref()
                && let Some(&gty) = subst.types.get(name)
            {
                if let Some(fb) = fn_bound {
                    fn_bounds.push((gty, fb));
                }
                let allows_unsized = trait_bounds
                    .iter()
                    .any(|bp| bp.last().map(String::as_str) == Some("?Sized"));
                if !allows_unsized {
                    let gres = self.resolve_shallow(gty);
                    let is_unsized = match self.node(gres) {
                        InferTy::Slice(_) => true,
                        InferTy::Concrete(ct)
                        | InferTy::Opaque {
                            underlying: Some(ct),
                            ..
                        } => sema.types.is_unsized(*ct),
                        _ => false,
                    };
                    if is_unsized {
                        return false;
                    }
                }
                for bp in trait_bounds {
                    if !self.trait_bound_plausible(sema, gty, bp, imp_mod) {
                        return false;
                    }
                }
            }
        }
        for (lhs, bp, bargs) in &block.where_trait_bounds {
            if bp.len() == 1
                && bp[0] == "__fn_bound"
                && let Some(GenericArg::Type(TypeExpr {
                    kind: TypeExprKind::ImplFn(fb),
                    ..
                })) = bargs.first()
            {
                let lhs_ty = self.lower_type_expr(sema, lhs, imp_mod, Some(imp_self), subst);
                fn_bounds.push((lhs_ty, fb.as_ref()));
            } else if bargs.is_empty() {
                let lhs_ty = self.lower_type_expr(sema, lhs, imp_mod, Some(imp_self), subst);
                if !self.trait_bound_plausible(sema, lhs_ty, bp, imp_mod) {
                    return false;
                }
            } else if bargs.len() == 1
                && let GenericArg::Type(arg_te) = &bargs[0]
                && let Some(tlast) = bp.last().map(String::as_str)
                && matches!(tlast, "Into" | "From")
                && let Some(from_tid) = sema.core_trait_id("convert", "From")
            {
                let lhs_ty = self.lower_type_expr(sema, lhs, imp_mod, Some(imp_self), subst);
                let rhs_ty = self.lower_type_expr(sema, arg_te, imp_mod, Some(imp_self), subst);
                let (src_id, dst_id) = if tlast == "Into" {
                    (self.resolve_shallow(lhs_ty), self.resolve_shallow(rhs_ty))
                } else {
                    (self.resolve_shallow(rhs_ty), self.resolve_shallow(lhs_ty))
                };
                if !self.has_unresolved_var(src_id) && !self.has_unresolved_var(dst_id) {
                    let eq_snap = self.snapshot_light();
                    let same = self.unify(sema, src_id, dst_id).is_ok();
                    self.rollback_light(eq_snap);
                    if !same
                        && let Some((h1, h2)) = self.heads_for_infer_ty(sema, dst_id)
                        && h1 != ImplTargetHead::Blanket
                    {
                        let mut from_cands: Vec<usize> = Vec::new();
                        if let Some(b) = sema.trait_impls_by_trait_head.get(&(from_tid, h1)) {
                            from_cands.extend_from_slice(b);
                        }
                        if let Some(sh) = h2
                            && let Some(b) = sema.trait_impls_by_trait_head.get(&(from_tid, sh))
                        {
                            from_cands.extend_from_slice(b);
                        }
                        if let Some(b) = sema
                            .trait_impls_by_trait_head
                            .get(&(from_tid, ImplTargetHead::Unresolved))
                        {
                            from_cands.extend_from_slice(b);
                        }
                        let mut found_from = false;
                        for f_idx in from_cands {
                            let (fmod, fblock) = {
                                let imp = &sema.trait_impls[f_idx];
                                (imp.mod_id, alloc::rc::Rc::clone(&imp.block))
                            };
                            let Some((_, ref ftargs)) = fblock.trait_path else {
                                continue;
                            };
                            let Some(GenericArg::Type(fsrc_te)) = ftargs.first() else {
                                continue;
                            };
                            let snap = self.snapshot_light();
                            let fsubst = self.instantiate_impl_generics(&fblock.generics);
                            let fself =
                                self.lower_type_expr(sema, &fblock.target, fmod, None, &fsubst);
                            let ok = self.unify(sema, fself, dst_id).is_ok() && {
                                let fsrc =
                                    self.lower_type_expr(sema, fsrc_te, fmod, Some(fself), &fsubst);
                                self.unify(sema, fsrc, src_id).is_ok()
                            };
                            self.rollback_light(snap);
                            if ok {
                                found_from = true;
                                break;
                            }
                        }
                        if !found_from {
                            return false;
                        }
                    }
                }
            }
        }
        for (gty, fb) in fn_bounds {
            let gty_res = self.resolve_shallow(gty);
            match self.node(gty_res).clone() {
                InferTy::FnSig { params, ret, .. }
                | InferTy::Opaque {
                    fn_sig: Some((params, ret)),
                    ..
                } => {
                    if params.len() != fb.params.len() {
                        return false;
                    }
                    for (fp, &ap) in fb.params.iter().zip(params.iter()) {
                        let fpt = self.lower_type_expr(sema, fp, imp_mod, Some(imp_self), subst);
                        if self.unify(sema, fpt, ap).is_err() {
                            return false;
                        }
                    }
                    let fr = match fb.ret.as_deref() {
                        Some(rt) => self.lower_type_expr(sema, rt, imp_mod, Some(imp_self), subst),
                        None => self.concrete(TY_UNIT),
                    };
                    if !fb.is_async && self.unify(sema, fr, ret).is_err() {
                        return false;
                    }
                }
                InferTy::Concrete(ct)
                | InferTy::Opaque {
                    underlying: Some(ct),
                    ..
                } => {
                    let fp_tys: Vec<InferTyId> = fb
                        .params
                        .iter()
                        .map(|fp| self.lower_type_expr(sema, fp, imp_mod, Some(imp_self), subst))
                        .collect();
                    let fr = if fb.is_async {
                        self.fresh_ty_var()
                    } else {
                        match fb.ret.as_deref() {
                            Some(rt) => {
                                self.lower_type_expr(sema, rt, imp_mod, Some(imp_self), subst)
                            }
                            None => self.concrete(TY_UNIT),
                        }
                    };
                    let expected_fn = self.alloc(InferTy::FnSig {
                        params: fp_tys,
                        ret: fr,
                        is_fn_ptr: false,
                    });
                    let ct_id = self.concrete(ct);
                    if self.unify(sema, ct_id, expected_fn).is_err() {
                        return false;
                    }
                }
                InferTy::Var(_) => {}
                _ => return false,
            }
        }
        true
    }

    pub(crate) fn expand_bound_supertraits(
        &mut self,
        sema: &mut Sema,
        self_ty: InferTyId,
        bound: &TraitPredicate,
        depth: u32,
        out: &mut Vec<TraitPredicate>,
    ) {
        if depth > 4 {
            return;
        }
        let (tr_mod, tr_generics, super_args) = {
            let tr = &sema.traits[bound.trait_id.0 as usize];
            (
                tr.mod_id,
                tr.decl.generics.clone(),
                tr.decl.supertrait_bound_args.clone(),
            )
        };
        if super_args.is_empty() {
            return;
        }
        let mut tr_subst = InferSubst::default();
        for (idx, gp) in tr_generics.iter().enumerate() {
            match gp {
                GenericParam::Type(tp) => {
                    let v = match bound.args.get(idx) {
                        Some(InferArg::Type(t)) => *t,
                        _ => self.fresh_ty_var(),
                    };
                    tr_subst.types.insert(tp.name.clone(), v);
                }
                GenericParam::Const(cp) => {
                    let c = match bound.args.get(idx) {
                        Some(InferArg::Const(c)) => *c,
                        _ => self.fresh_const_var(),
                    };
                    tr_subst.consts.insert(cp.name.clone(), c);
                }
            }
        }
        for (sp, sargs) in super_args {
            let Some(stid) = sema.resolve_trait_path(&sp, tr_mod) else {
                continue;
            };
            let lowered_args: Vec<InferArg> = sargs
                .iter()
                .map(|ga| match ga {
                    GenericArg::Type(t) => InferArg::Type(self.lower_type_expr(
                        sema,
                        t,
                        tr_mod,
                        Some(self_ty),
                        &tr_subst,
                    )),
                    GenericArg::Const(c) => {
                        InferArg::Const(self.lower_const_expr(sema, c, tr_mod, &tr_subst))
                    }
                })
                .collect();
            let spred = TraitPredicate {
                self_ty,
                trait_id: stid,
                args: lowered_args,
                assoc_eqs: Vec::new(),
            };
            let already = out.iter().any(|p| p.trait_id == stid);
            if !already {
                out.push(spred.clone());
                self.expand_bound_supertraits(sema, self_ty, &spred, depth + 1, out);
            }
        }
    }

    fn apply_selected_impl(
        &mut self,
        sema: &mut Sema,
        imp_idx: usize,
        pred: &TraitPredicate,
    ) -> SelectOutcome {
        let snap = self.snapshot_light();
        let Some(subst) = self.try_match_impl(sema, imp_idx, pred) else {
            self.rollback_light(snap);
            return SelectOutcome::NoMatch;
        };
        let (imp_mod, block) = {
            let imp = &sema.trait_impls[imp_idx];
            (imp.mod_id, alloc::rc::Rc::clone(&imp.block))
        };
        let imp_self = self.lower_type_expr(sema, &block.target, imp_mod, None, &subst);
        for (aname, rhs_ty) in &pred.assoc_eqs {
            if let Some(assoc_te) = block.items.iter().find_map(|it| match &it.kind {
                ItemKind::TypeAlias(__ta)
                    if let TypeAliasDecl { name, ty, .. } = __ta.as_ref()
                        && name == aname =>
                {
                    Some(ty)
                }
                _ => None,
            }) {
                let aty = self.lower_type_expr(sema, assoc_te, imp_mod, Some(imp_self), &subst);
                if self.unify(sema, aty, *rhs_ty).is_err() {
                    self.rollback_light(snap);
                    return SelectOutcome::NoMatch;
                }
            }
        }
        self.enqueue_generic_bounds(
            sema,
            &block.generics,
            &block.where_trait_bounds,
            &block.where_assoc_bounds,
            imp_mod,
            Some(imp_self),
            &subst,
        );
        SelectOutcome::Solved
    }

    fn select_trait_predicate(&mut self, sema: &mut Sema, pred: &TraitPredicate) -> SelectOutcome {
        let st = self.resolve_shallow(pred.self_ty);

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
                self.expand_bound_supertraits(sema, st, b, 0, &mut all_bounds);
            }
            for b in &all_bounds {
                if b.trait_id == pred.trait_id && b.args.len() == pred.args.len() {
                    let snap = self.snapshot_light();
                    let mut ok = true;
                    for (ba, pa) in b.args.iter().zip(pred.args.iter()) {
                        match (ba, pa) {
                            (InferArg::Type(x), InferArg::Type(y)) => {
                                if self.unify(sema, *x, *y).is_err() {
                                    ok = false;
                                    break;
                                }
                            }
                            (InferArg::Const(x), InferArg::Const(y)) => {
                                if self.unify_const(*x, *y).is_err() {
                                    ok = false;
                                    break;
                                }
                            }
                            _ => {
                                ok = false;
                                break;
                            }
                        }
                    }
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

        let Some((h1, h2)) = self.heads_for_infer_ty(sema, st) else {
            return SelectOutcome::Ambiguous;
        };

        let mut cands: Vec<usize> = Vec::new();
        if h1 != ImplTargetHead::Blanket {
            if let Some(bucket) = sema.trait_impls_by_trait_head.get(&(pred.trait_id, h1)) {
                cands.extend_from_slice(bucket);
            }
            if let Some(sh) = h2
                && let Some(bucket) = sema.trait_impls_by_trait_head.get(&(pred.trait_id, sh))
            {
                cands.extend_from_slice(bucket);
            }
            if let Some(bucket) = sema
                .trait_impls_by_trait_head
                .get(&(pred.trait_id, ImplTargetHead::Unresolved))
            {
                cands.extend_from_slice(bucket);
            }
        }
        // Callable types (closures, fn ptrs, `impl Fn`) also consider fn-bound blanket impls.
        let is_callable = matches!(
            self.node(st),
            InferTy::FnSig { .. }
                | InferTy::Opaque {
                    fn_sig: Some(_),
                    ..
                }
        ) || matches!(
            self.node(st),
            InferTy::Concrete(ct)
                | InferTy::Opaque {
                    underlying: Some(ct),
                    ..
                } if sema.closures.contains_key(ct)
                    || matches!(sema.types.get(*ct), TypeKind::FnPtr(_))
        );
        if is_callable && let Some(blankets) = sema.trait_fn_bound_blanket_impls.get(&pred.trait_id)
        {
            cands.extend_from_slice(blankets);
        }
        // Blanket impls participate alongside specific impls so overlapping candidates
        // with inference variables (e.g. `Option<V0>: From<Option<T>>` matching both
        // `impl<U> From<U> for Option<U>` and `impl<T> From<T> for T`) stay Ambiguous
        // instead of prematurely committing to a specific impl.
        if let Some(bucket) = sema
            .trait_impls_by_trait_head
            .get(&(pred.trait_id, ImplTargetHead::Blanket))
        {
            cands.extend_from_slice(bucket);
        }
        if cands.is_empty() {
            return SelectOutcome::NoMatch;
        }
        if cands.len() > 1 {
            cands.sort_unstable();
            cands.dedup();
        }

        let mut matching: Vec<usize> = Vec::new();
        for &imp_idx in &cands {
            let snap = self.snapshot_light();
            let matched = self.try_match_impl(sema, imp_idx, pred).is_some();
            self.rollback_light(snap);
            if matched {
                matching.push(imp_idx);
                if matching.len() > 1 {
                    return SelectOutcome::Ambiguous;
                }
            }
        }
        if matching.len() == 1 {
            return self.apply_selected_impl(sema, matching[0], pred);
        }
        SelectOutcome::NoMatch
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
                self.expand_bound_supertraits(sema, st, b, 0, &mut all_bounds);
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
        if trait_args.is_empty()
            && let InferTy::Concrete(ct)
            | InferTy::Opaque {
                underlying: Some(ct),
                ..
            } = self.node(st).clone()
            && let Some(resolved) = sema.resolve_assoc_type(ct, trait_id, assoc)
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
        if let Some(head) = self.head_for_infer_ty(sema, st)
            && head != ImplTargetHead::Blanket
        {
            sema.sync_trait_item_indices();
            let matching_traits: Vec<TraitId> = sema
                .traits_by_assoc_type
                .get(assoc)
                .cloned()
                .unwrap_or_default();
            let mut matched_impls: Vec<(TraitId, usize)> = Vec::new();
            for tid in matching_traits {
                let mut cands: Vec<usize> = Vec::new();
                if let Some(bucket) = sema.trait_impls_by_trait_head.get(&(tid, head)) {
                    cands.extend_from_slice(bucket);
                }
                if let Some(bucket) = sema
                    .trait_impls_by_trait_head
                    .get(&(tid, ImplTargetHead::Unresolved))
                {
                    cands.extend_from_slice(bucket);
                }
                let pred = TraitPredicate {
                    self_ty: st,
                    trait_id: tid,
                    args: trait_args.to_vec(),
                    assoc_eqs: vec![(String::from(assoc), target)],
                };
                for imp_idx in cands {
                    let snap = self.snapshot_light();
                    let ok = self.try_match_impl(sema, imp_idx, &pred).is_some();
                    self.rollback_light(snap);
                    if ok {
                        matched_impls.push((tid, imp_idx));
                        if matched_impls.len() > 1 {
                            break;
                        }
                    }
                }
                if matched_impls.len() > 1 {
                    break;
                }
            }
            if matched_impls.len() == 1 {
                let (tid, imp_idx) = matched_impls[0];
                let pred = TraitPredicate {
                    self_ty: st,
                    trait_id: tid,
                    args: trait_args.to_vec(),
                    assoc_eqs: vec![(String::from(assoc), target)],
                };
                return self.apply_selected_impl(sema, imp_idx, &pred);
            }
        }
        SelectOutcome::Ambiguous
    }
}
