//! Method-call, fn-item, and coercion helpers for `LocalConstraintSolver`.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::rust::ast::*;
use crate::rust::span::Span;
use crate::rust::types::*;

use super::super::generics::{GenericTypeKind, SubstEnv};
use super::super::{Sema, TraitId};
use super::solve_expr::{ExprKey, LocalConstraintSolver, SelfMatchMode, self_param_ok};
use super::traits::Obligation;
use super::{InferArg, InferConst, InferCx, InferSubst, InferTy, InferTyId};

impl<'a, 'b> LocalConstraintSolver<'a, 'b> {
    pub(super) fn step_concrete_deref(&mut self, ct: TypeId) -> Option<InferTyId> {
        if let Some(inner) = self.bc.sema.types.deref_inner(ct) {
            return Some(self.cx.concrete(inner));
        }
        if let Some(inner) = self.bc.sema.box_inner_ty(ct) {
            return Some(self.cx.concrete(inner));
        }
        if let Some(inner) = self.bc.sema.rc_inner_ty(ct) {
            return Some(self.cx.concrete(inner));
        }
        if let Some(elem) = self.bc.sema.vec_elem_ty(ct) {
            let sl = self.bc.sema.types.intern_slice(elem);
            return Some(self.cx.concrete(sl));
        }
        if self.bc.sema.is_string_ty(ct) {
            return Some(self.cx.concrete(TY_STR));
        }
        let dtid = self.bc.sema.core_trait_id("ops", "Deref")?;
        let target = self.bc.sema.resolve_assoc_type(ct, Some(dtid), "Target")?;
        (target != ct).then(|| self.cx.concrete(target))
    }

    fn step_infer_deref(&mut self, cur: InferTyId) -> Option<InferTyId> {
        let dtid = self.bc.sema.core_trait_id("ops", "Deref")?;
        let target = self.cx.fresh_ty_var();
        self.cx.obligations.push(Obligation::Projection {
            target,
            self_ty: cur,
            trait_id: Some(dtid),
            trait_args: Vec::new(),
            assoc: String::from("Target"),
        });
        self.cx.solve_obligations(self.bc.sema);
        let res = self.cx.resolve_shallow(target);
        (res != target).then_some(res)
    }

    fn peel_borrow_lookup_arg(
        &mut self,
        fdecl: &FnDecl,
        pte: &TypeExpr,
        fn_mod: usize,
        self_infer: InferTyId,
        subst: &InferSubst,
        at: InferTyId,
    ) -> InferTyId {
        let TypeExprKind::Ref {
            mutable: false,
            inner: q_te,
        } = &pte.kind
        else {
            return at;
        };
        let TypeExprKind::Path {
            segs: q_segs,
            args: q_args,
        } = &q_te.kind
        else {
            return at;
        };
        if q_segs.len() != 1 || !q_args.is_empty() {
            return at;
        }
        let q_name = &q_segs[0];
        let key_te_opt = fdecl
            .where_trait_bounds
            .iter()
            .find_map(|(lhs_te, tpath, targs)| {
                let tlast = tpath.last().map(String::as_str)?;
                if tlast == "Borrow"
                    && let Some(GenericArg::Type(b_te)) = targs.first()
                    && matches!(
                        &b_te.kind,
                        TypeExprKind::Path { segs, args }
                            if segs.len() == 1 && args.is_empty() && &segs[0] == q_name
                    )
                {
                    Some(lhs_te)
                } else if tlast == "Equivalent"
                    && matches!(
                        &lhs_te.kind,
                        TypeExprKind::Path { segs, args }
                            if segs.len() == 1 && args.is_empty() && &segs[0] == q_name
                    )
                    && let Some(GenericArg::Type(k_te)) = targs.first()
                {
                    Some(k_te)
                } else {
                    None
                }
            })
            .or_else(|| {
                fdecl.generics.iter().find_map(|gp| {
                    let GenericParam::Type(tp) = gp else {
                        return None;
                    };
                    if &tp.name != q_name {
                        return None;
                    }
                    tp.trait_bound_args.iter().find_map(|(tpath, targs)| {
                        if tpath.last().map(String::as_str) == Some("Equivalent")
                            && let Some(GenericArg::Type(k_te)) = targs.first()
                        {
                            Some(k_te)
                        } else {
                            None
                        }
                    })
                })
            });
        let Some(key_te) = key_te_opt else {
            return at;
        };
        let key_inf =
            self.cx
                .lower_type_expr(self.bc.sema, key_te, fn_mod, Some(self_infer), subst);
        let key_res = self.cx.resolve_shallow(key_inf);
        let Some(kt) = (match self.cx.node(key_res) {
            InferTy::Concrete(ct) => Some(*ct),
            _ => self.cx.materialize(self.bc.sema, key_res, Span::DUMMY),
        }) else {
            return at;
        };
        let borrow_tid = self.bc.sema.core_trait_id("borrow", "Borrow");
        let mut cur = self.cx.resolve_shallow(at);
        for _ in 0..4 {
            let inner_opt = match self.cx.node(cur).clone() {
                InferTy::Ref { inner, .. } => Some(self.cx.resolve_shallow(inner)),
                InferTy::Concrete(ct) => match *self.bc.sema.types.get(ct) {
                    TypeKind::Ref { inner, .. } => Some(self.cx.concrete(inner)),
                    _ => None,
                },
                _ => None,
            };
            let Some(inner_inf) = inner_opt else {
                break;
            };
            let is_nested_ref = match self.cx.node(inner_inf) {
                InferTy::Ref { .. } => true,
                InferTy::Concrete(ict) => {
                    matches!(self.bc.sema.types.get(*ict), TypeKind::Ref { .. })
                }
                _ => false,
            };
            if !is_nested_ref {
                break;
            }
            let inner_ct = match self.cx.node(inner_inf) {
                InferTy::Concrete(ict) => Some(*ict),
                _ => self.cx.materialize(self.bc.sema, inner_inf, Span::DUMMY),
            };
            let kt_borrows_inner = inner_ct.is_some_and(|ict| {
                ict == kt
                    || borrow_tid.is_some_and(|btid| {
                        self.bc
                            .sema
                            .find_trait_impl_method_with_trait_args(
                                kt,
                                "borrow",
                                Some(btid),
                                &[ict],
                            )
                            .is_some()
                    })
            });
            if kt_borrows_inner {
                break;
            }
            cur = inner_inf;
        }
        cur
    }

    #[allow(clippy::too_many_arguments)]
    fn apply_method_decl(
        &mut self,
        self_infer: InferTyId,
        subst_env: &SubstEnv,
        fdecl: &FnDecl,
        fn_mod: usize,
        self_trait_id: Option<TraitId>,
        method_ty_args: &[GenericArg],
        args: &'a [Expr],
        env: &BTreeMap<String, InferTyId>,
        call_key: ExprKey,
        call_span: Span,
    ) -> Option<InferTyId> {
        if !matches!(fdecl.params.first(), Some(FnParam::SelfParam { .. })) {
            return None;
        }
        let typed_params: Vec<&TypeExpr> = fdecl
            .params
            .iter()
            .skip(1)
            .filter_map(|p| match p {
                FnParam::Typed { ty, .. } => Some(ty),
                FnParam::SelfParam { .. } => None,
            })
            .collect();
        if typed_params.len() != args.len() {
            return None;
        }
        let cur_self = self.bc.self_ty.map(|st| self.cx.concrete(st));
        let mut subst = InferSubst {
            self_trait_id,
            ..Default::default()
        };
        for (k, &v) in &subst_env.types {
            subst.types.insert(k.clone(), self.cx.concrete(v));
        }
        for (k, &(v, _)) in &subst_env.consts {
            subst.consts.insert(k.clone(), InferConst::Concrete(v));
        }
        for (idx, gp) in fdecl.generics.iter().enumerate() {
            match gp {
                GenericParam::Type(__tp) => {
                    let v = if let Some(GenericArg::Type(ate)) = method_ty_args.get(idx) {
                        self.cx.lower_type_expr(
                            self.bc.sema,
                            ate,
                            self.bc.mod_id,
                            cur_self,
                            &InferSubst::default(),
                        )
                    } else {
                        self.cx
                            .fresh_ty_var_for_param(__tp, &fdecl.where_trait_bounds)
                    };
                    subst.types.insert(__tp.name.clone(), v);
                }
                GenericParam::Const(__cp) => {
                    let ConstGenericParam { name, .. } = __cp.as_ref();
                    let c = if let Some(GenericArg::Const(ace)) = method_ty_args.get(idx) {
                        self.cx.lower_const_expr(
                            self.bc.sema,
                            ace,
                            self.bc.mod_id,
                            &InferSubst::default(),
                        )
                    } else {
                        self.cx.fresh_const_var()
                    };
                    subst.consts.insert(name.clone(), c);
                }
            }
        }
        self.cx.enqueue_generic_bounds(
            self.bc.sema,
            &fdecl.generics,
            &fdecl.where_trait_bounds,
            &fdecl.where_assoc_bounds,
            fn_mod,
            Some(self_infer),
            &subst,
        );
        for (arg_e, pte) in args.iter().zip(typed_params.iter()) {
            let pt = self
                .cx
                .lower_type_expr(self.bc.sema, pte, fn_mod, Some(self_infer), &subst);
            let raw_at = self.lower_value_expr(arg_e, env);
            let at = self.peel_borrow_lookup_arg(fdecl, pte, fn_mod, self_infer, &subst, raw_at);
            self.unify_arg_with_param(at, pt);
        }
        let ret = match fdecl.ret.as_ref() {
            Some(rte) => {
                self.cx
                    .lower_type_expr(self.bc.sema, rte, fn_mod, Some(self_infer), &subst)
            }
            None => self.cx.concrete(TY_UNIT),
        };
        self.record_subst(call_key, call_span, subst);
        Some(ret)
    }

    fn try_core_str_method(
        &mut self,
        method: &str,
        method_ty_args: &[GenericArg],
        args: &'a [Expr],
        env: &BTreeMap<String, InferTyId>,
        call_key: ExprKey,
        span: Span,
    ) -> Option<InferTyId> {
        let cm = self.bc.sema.core_mod_id?;
        let str_mod = *self.bc.sema.modules[cm].submodules.get("str")?;
        let is_str_ref_ty = |sema: &Sema, ty: TypeId| matches!(sema.types.get(ty), TypeKind::Ref { inner, .. } if *inner == TY_STR);
        if let Some(&fid) = self.bc.sema.modules[str_mod].fns.get(method) {
            let sig = self.bc.sema.fn_sigs[fid.0 as usize].clone();
            if sig.params.len() == args.len() + 1 && is_str_ref_ty(self.bc.sema, sig.params[0]) {
                for (arg_e, &pt) in args.iter().zip(sig.params.iter().skip(1)) {
                    let at = self.lower_value_expr(arg_e, env);
                    let pt_id = self.cx.concrete(pt);
                    if is_str_ref_ty(self.bc.sema, pt) {
                        let a_res = self.cx.resolve_shallow(at);
                        if let InferTy::FnSig { params, ret, .. } = self.cx.node(a_res).clone()
                            && params.len() == 1
                        {
                            let snap = self.cx.snapshot_light();
                            let ch = self.cx.concrete(TY_CHAR);
                            let bl = self.cx.concrete(TY_BOOL);
                            if self.cx.unify(self.bc.sema, params[0], ch).is_err()
                                || self.cx.unify(self.bc.sema, ret, bl).is_err()
                            {
                                self.cx.rollback_light(snap);
                            }
                        } else {
                            let snap = self.cx.snapshot_light();
                            let prev_conflict = self.had_conflict;
                            self.unify_arg_with_param(at, pt_id);
                            if self.had_conflict && !prev_conflict {
                                self.cx.rollback_light(snap);
                                self.had_conflict = prev_conflict;
                            }
                        }
                    } else {
                        self.unify_arg_with_param(at, pt_id);
                    }
                }
                return Some(self.lower_fn_sig_ret(fid, &sig));
            }
        }
        if let Some(&gfid) = self.bc.sema.modules[str_mod].generic_fns.get(method) {
            let tpl = self.bc.sema.generic_fns[gfid.0 as usize].clone();
            let typed_params: Vec<&TypeExpr> = tpl
                .decl
                .params
                .iter()
                .filter_map(|p| match p {
                    FnParam::Typed { ty, .. } => Some(ty),
                    FnParam::SelfParam { .. } => None,
                })
                .collect();
            if typed_params.len() == args.len() + 1 {
                let snap = self.cx.snapshot_light();
                let cur_self = self.bc.self_ty.map(|st| self.cx.concrete(st));
                let mut subst = InferSubst::default();
                for (idx, gp) in tpl.decl.generics.iter().enumerate() {
                    match gp {
                        GenericParam::Type(tp) => {
                            let v = if let Some(GenericArg::Type(ate)) = method_ty_args.get(idx) {
                                self.cx.lower_type_expr(
                                    self.bc.sema,
                                    ate,
                                    self.bc.mod_id,
                                    cur_self,
                                    &InferSubst::default(),
                                )
                            } else {
                                self.cx
                                    .fresh_ty_var_for_param(tp, &tpl.decl.where_trait_bounds)
                            };
                            subst.types.insert(tp.name.clone(), v);
                        }
                        GenericParam::Const(cp) => {
                            let c = if let Some(GenericArg::Const(ace)) = method_ty_args.get(idx) {
                                self.cx.lower_const_expr(
                                    self.bc.sema,
                                    ace,
                                    self.bc.mod_id,
                                    &InferSubst::default(),
                                )
                            } else {
                                self.cx.fresh_const_var()
                            };
                            subst.consts.insert(cp.name.clone(), c);
                        }
                    }
                }
                let p0 = self.cx.lower_type_expr(
                    self.bc.sema,
                    typed_params[0],
                    tpl.mod_id,
                    None,
                    &subst,
                );
                let p0_res = self.cx.resolve_shallow(p0);
                let p0_is_str_ref = match self.cx.node(p0_res) {
                    InferTy::Ref { inner, .. } => matches!(
                        self.cx.node(self.cx.resolve_shallow(*inner)),
                        InferTy::Concrete(ct) if *ct == TY_STR
                    ),
                    InferTy::Concrete(ct) => is_str_ref_ty(self.bc.sema, *ct),
                    _ => false,
                };
                if !p0_is_str_ref {
                    self.cx.rollback_light(snap);
                    return None;
                }
                self.cx.enqueue_generic_bounds(
                    self.bc.sema,
                    &tpl.decl.generics,
                    &tpl.decl.where_trait_bounds,
                    &tpl.decl.where_assoc_bounds,
                    tpl.mod_id,
                    None,
                    &subst,
                );
                for (arg_e, pte) in args.iter().zip(typed_params.iter().skip(1)) {
                    let pt = self
                        .cx
                        .lower_type_expr(self.bc.sema, pte, tpl.mod_id, None, &subst);
                    let at = self.lower_value_expr(arg_e, env);
                    self.unify_arg_with_param(at, pt);
                }
                let ret = match tpl.decl.ret.as_ref() {
                    Some(rte) => {
                        self.cx
                            .lower_type_expr(self.bc.sema, rte, tpl.mod_id, None, &subst)
                    }
                    None => self.cx.concrete(TY_UNIT),
                };
                self.record_subst(call_key, span, subst);
                return Some(ret);
            }
        }
        None
    }

    #[allow(clippy::too_many_arguments)]
    fn try_core_slice_method(
        &mut self,
        elem_ty: InferTyId,
        method: &str,
        method_ty_args: &[GenericArg],
        args: &'a [Expr],
        env: &BTreeMap<String, InferTyId>,
        call_key: ExprKey,
        span: Span,
    ) -> Option<InferTyId> {
        let cm = self.bc.sema.core_mod_id?;
        let slice_mod = *self.bc.sema.modules[cm].submodules.get("slice")?;
        let gfid = *self.bc.sema.modules[slice_mod].generic_fns.get(method)?;
        let tpl = self.bc.sema.generic_fns[gfid.0 as usize].clone();
        let typed_params: Vec<&TypeExpr> = tpl
            .decl
            .params
            .iter()
            .filter_map(|p| match p {
                FnParam::Typed { ty, .. } => Some(ty),
                FnParam::SelfParam { .. } => None,
            })
            .collect();
        if typed_params.len() != args.len() + 1 || tpl.decl.generics.is_empty() {
            return None;
        }
        let snap = self.cx.snapshot_light();
        let cur_self = self.bc.self_ty.map(|st| self.cx.concrete(st));
        let mut subst = InferSubst::default();
        for (idx, gp) in tpl.decl.generics.iter().enumerate() {
            match gp {
                GenericParam::Type(tp) => {
                    let v = if idx > 0
                        && let Some(GenericArg::Type(ate)) = method_ty_args.get(idx - 1)
                    {
                        self.cx.lower_type_expr(
                            self.bc.sema,
                            ate,
                            self.bc.mod_id,
                            cur_self,
                            &InferSubst::default(),
                        )
                    } else {
                        self.cx
                            .fresh_ty_var_for_param(tp, &tpl.decl.where_trait_bounds)
                    };
                    subst.types.insert(tp.name.clone(), v);
                }
                GenericParam::Const(cp) => {
                    let c = if idx > 0
                        && let Some(GenericArg::Const(ace)) = method_ty_args.get(idx - 1)
                    {
                        self.cx.lower_const_expr(
                            self.bc.sema,
                            ace,
                            self.bc.mod_id,
                            &InferSubst::default(),
                        )
                    } else {
                        self.cx.fresh_const_var()
                    };
                    subst.consts.insert(cp.name.clone(), c);
                }
            }
        }
        let p0 = self
            .cx
            .lower_type_expr(self.bc.sema, typed_params[0], tpl.mod_id, None, &subst);
        let p0_res = self.cx.resolve_shallow(p0);
        let p0_elem = match self.cx.node(p0_res).clone() {
            InferTy::Ref { inner, .. } => {
                let ir = self.cx.resolve_shallow(inner);
                match self.cx.node(ir).clone() {
                    InferTy::Slice(el) => Some(el),
                    InferTy::Concrete(ct) => match *self.bc.sema.types.get(ct) {
                        TypeKind::Slice(el) => Some(self.cx.concrete(el)),
                        _ => None,
                    },
                    _ => None,
                }
            }
            InferTy::Concrete(ct) => match *self.bc.sema.types.get(ct) {
                TypeKind::Ref { inner, .. } => match *self.bc.sema.types.get(inner) {
                    TypeKind::Slice(el) => Some(self.cx.concrete(el)),
                    _ => None,
                },
                _ => None,
            },
            _ => None,
        };
        let Some(p0_el) = p0_elem else {
            self.cx.rollback_light(snap);
            return None;
        };
        if self.cx.unify(self.bc.sema, p0_el, elem_ty).is_err() {
            self.cx.rollback_light(snap);
            return None;
        }
        if matches!(method, "get" | "get_mut") && args.len() == 1 {
            let at = self.lower_value_expr(&args[0], env);
            let arg_snap = self.cx.snapshot_light();
            let usize_ty = self.cx.concrete(TY_USIZE);
            let prev_conflict = self.had_conflict;
            self.unify_arg_with_param(at, usize_ty);
            if self.had_conflict && !prev_conflict {
                self.cx.rollback_light(arg_snap);
                self.had_conflict = prev_conflict;
                return None;
            }
            let ret = match tpl.decl.ret.as_ref() {
                Some(rte) => self
                    .cx
                    .lower_type_expr(self.bc.sema, rte, tpl.mod_id, None, &subst),
                None => self.cx.concrete(TY_UNIT),
            };
            self.record_subst(call_key, span, subst);
            return Some(ret);
        }
        self.cx.enqueue_generic_bounds(
            self.bc.sema,
            &tpl.decl.generics,
            &tpl.decl.where_trait_bounds,
            &tpl.decl.where_assoc_bounds,
            tpl.mod_id,
            None,
            &subst,
        );
        for (arg_e, pte) in args.iter().zip(typed_params.iter().skip(1)) {
            let pt = self
                .cx
                .lower_type_expr(self.bc.sema, pte, tpl.mod_id, None, &subst);
            let at = self.lower_value_expr(arg_e, env);
            self.unify_arg_with_param(at, pt);
        }
        let ret = match tpl.decl.ret.as_ref() {
            Some(rte) => self
                .cx
                .lower_type_expr(self.bc.sema, rte, tpl.mod_id, None, &subst),
            None => self.cx.concrete(TY_UNIT),
        };
        self.record_subst(call_key, span, subst);
        Some(ret)
    }

    pub(super) fn project_await_output(&mut self, fut_ty: InferTyId) -> InferTyId {
        let r = self.cx.resolve_shallow(fut_ty);
        let fut_tid = self.bc.sema.core_future_trait_id();
        let ifut_tid = self.bc.sema.core_trait_id("future", "IntoFuture");
        match self.cx.node(r).clone() {
            InferTy::Opaque {
                bounds, underlying, ..
            } => {
                for b in &bounds {
                    if (Some(b.trait_id) == fut_tid || Some(b.trait_id) == ifut_tid)
                        && let Some((_, out_ty)) = b.assoc_eqs.iter().find(|(n, _)| n == "Output")
                    {
                        return *out_ty;
                    }
                }
                if let Some(ct) = underlying {
                    if let Some(af) = self.bc.sema.async_futures.get(&ct) {
                        return self.cx.concrete(af.output_ty);
                    }
                    if let Some(ft) = fut_tid
                        && let Some(out) = self.bc.sema.resolve_assoc_type(ct, Some(ft), "Output")
                    {
                        return self.cx.concrete(out);
                    }
                    if let Some(ift) = ifut_tid
                        && let Some(out) = self.bc.sema.resolve_assoc_type(ct, Some(ift), "Output")
                    {
                        return self.cx.concrete(out);
                    }
                }
            }
            InferTy::Concrete(ct) => {
                if let Some(af) = self.bc.sema.async_futures.get(&ct) {
                    return self.cx.concrete(af.output_ty);
                }
                if let Some(ft) = fut_tid {
                    if let Some(out) = self.bc.sema.resolve_assoc_type(ct, Some(ft), "Output") {
                        return self.cx.concrete(out);
                    }
                    if let Some(inner) = self.bc.sema.types.deref_inner(ct)
                        && let Some(out) =
                            self.bc.sema.resolve_assoc_type(inner, Some(ft), "Output")
                    {
                        return self.cx.concrete(out);
                    }
                }
                if let Some(ift) = ifut_tid
                    && let Some(out) = self.bc.sema.resolve_assoc_type(ct, Some(ift), "Output")
                {
                    return self.cx.concrete(out);
                }
            }
            _ => {}
        }
        let out_v = self.cx.fresh_ty_var();
        if let Some(ft) = fut_tid {
            self.cx.obligations.push(Obligation::Projection {
                target: out_v,
                self_ty: r,
                trait_id: Some(ft),
                trait_args: Vec::new(),
                assoc: String::from("Output"),
            });
            self.cx.solve_obligations(self.bc.sema);
            let res = self.cx.resolve_shallow(out_v);
            if !matches!(self.cx.node(res), InferTy::Var(_)) {
                return res;
            }
        }
        if let Some(ift) = ifut_tid {
            self.cx.obligations.push(Obligation::Projection {
                target: out_v,
                self_ty: r,
                trait_id: Some(ift),
                trait_args: Vec::new(),
                assoc: String::from("Output"),
            });
            self.cx.solve_obligations(self.bc.sema);
        }
        self.cx.resolve_shallow(out_v)
    }

    fn has_pending_assoc_constraint(&self, err_res: InferTyId) -> bool {
        self.cx.obligations.iter().any(|ob| match ob {
            Obligation::Projection { target, .. } => self.cx.resolve_shallow(*target) == err_res,
            Obligation::Trait(pred) => pred
                .assoc_eqs
                .iter()
                .any(|(_, rhs)| self.cx.resolve_shallow(*rhs) == err_res),
            _ => false,
        })
    }

    pub(super) fn constrain_try_err(&mut self, root_ty: InferTyId, err_ty: TypeId) {
        self.cx.solve_obligations(self.bc.sema);
        let res = self.cx.resolve_shallow(root_ty);
        if let InferTy::Adt { gid, args } = self.cx.node(res).clone()
            && Some(self.bc.sema.unwrap_generic_type_alias(gid)) == self.bc.sema.core_result_gid()
            && let Some(InferArg::Type(err_inf)) = args.get(1).copied()
            && let err_res = self.cx.resolve_shallow(err_inf)
            && matches!(self.cx.node(err_res), InferTy::Var(_))
            && !self.has_pending_assoc_constraint(err_res)
        {
            let err_id = self.cx.concrete(err_ty);
            let _ = self.cx.unify(self.bc.sema, err_res, err_id);
        }
    }

    fn extract_result_err_infer(&mut self, ty: InferTyId) -> Option<InferTyId> {
        let res = self.cx.resolve_shallow(ty);
        match self.cx.node(res).clone() {
            InferTy::Adt { gid, args } => {
                let canon = self.bc.sema.unwrap_generic_type_alias(gid);
                if Some(canon) == self.bc.sema.core_result_gid()
                    && let Some(InferArg::Type(e)) = args.get(1).copied()
                {
                    return Some(e);
                }
                if Some(canon) == self.bc.sema.core_poll_gid()
                    && let Some(InferArg::Type(inner)) = args.first().copied()
                {
                    return self.extract_result_err_infer(inner);
                }
                if Some(canon) == self.bc.sema.core_option_gid()
                    && let Some(InferArg::Type(inner)) = args.first().copied()
                {
                    return self.extract_result_err_infer(inner);
                }
                None
            }
            InferTy::Concrete(ct) => {
                if let TypeKind::Enum(et) = self.bc.sema.types.get(ct).clone() {
                    if let Some(ev) = et
                        .variants
                        .iter()
                        .find(|v| v.name == "Err" && v.fields.len() == 1)
                    {
                        return Some(self.cx.concrete(ev.fields[0].ty));
                    }
                    if let Some(rv) = et.variants.iter().find(|v| {
                        matches!(v.name.as_str(), "Ready" | "Some") && v.fields.len() == 1
                    }) {
                        let inner = self.cx.concrete(rv.fields[0].ty);
                        return self.extract_result_err_infer(inner);
                    }
                }
                None
            }
            _ => None,
        }
    }

    pub(super) fn drain_try_err_constraints(&mut self) -> bool {
        if self.try_err_constraints.is_empty() {
            return false;
        }
        let mut progress = false;
        let constraints = core::mem::take(&mut self.try_err_constraints);
        let mut remaining = Vec::new();
        for (inner_ty, ret_ty) in constraints {
            let Some(inner_err) = self.extract_result_err_infer(inner_ty) else {
                remaining.push((inner_ty, ret_ty));
                continue;
            };
            let inner_err_res = self.cx.resolve_shallow(inner_err);
            if !matches!(self.cx.node(inner_err_res), InferTy::Var(_)) {
                continue;
            }
            if self.has_pending_assoc_constraint(inner_err_res) {
                remaining.push((inner_ty, ret_ty));
                continue;
            }
            let Some(ret_err) = self.extract_result_err_infer(ret_ty) else {
                remaining.push((inner_ty, ret_ty));
                continue;
            };
            let ret_err_res = self.cx.resolve_shallow(ret_err);
            if matches!(self.cx.node(ret_err_res), InferTy::Var(_)) {
                remaining.push((inner_ty, ret_ty));
                continue;
            }
            if self
                .cx
                .unify(self.bc.sema, inner_err_res, ret_err_res)
                .is_ok()
            {
                progress = true;
            }
        }
        self.try_err_constraints = remaining;
        progress
    }

    pub(super) fn lower_qualified_path_call(
        &mut self,
        qp: &'a QualifiedPathExpr,
        args: &'a [Expr],
        env: &BTreeMap<String, InferTyId>,
        call_key: ExprKey,
        span: Span,
    ) -> Option<InferTyId> {
        let cur_self = self.bc.self_ty.map(|st| self.cx.concrete(st));
        let qself_inf = self.cx.lower_type_expr(
            self.bc.sema,
            &qp.self_ty,
            self.bc.mod_id,
            cur_self,
            &InferSubst::default(),
        );
        if let Some(tpath) = &qp.trait_path {
            let tid = self.bc.sema.resolve_trait_path(tpath, self.bc.mod_id)?;
            let found_item =
                self.bc
                    .sema
                    .collect_supertraits(tid)
                    .into_iter()
                    .find_map(|stid| {
                        let tr = &self.bc.sema.traits[stid.0 as usize];
                        tr.decl.items.iter().find_map(|it| match it {
                            TraitItem::Fn(f) if f.name == qp.item => {
                                Some((stid, tr.mod_id, tr.decl.generics.clone(), f.clone()))
                            }
                            _ => None,
                        })
                    })?;
            let (decl_tid, tr_mod, tr_gens, fdecl) = found_item;
            if fdecl.params.len() != args.len() {
                return None;
            }
            let mut subst = InferSubst {
                self_trait_id: Some(decl_tid),
                ..Default::default()
            };
            let mut trait_args = Vec::with_capacity(tr_gens.len());
            for (idx, gp) in tr_gens.iter().enumerate() {
                match gp {
                    GenericParam::Type(tp) => {
                        let v = if decl_tid == tid
                            && let Some(GenericArg::Type(ate)) = qp.trait_args.get(idx)
                        {
                            self.cx.lower_type_expr(
                                self.bc.sema,
                                ate,
                                self.bc.mod_id,
                                cur_self,
                                &InferSubst::default(),
                            )
                        } else {
                            self.cx.fresh_ty_var_for_param(tp, &[])
                        };
                        subst.types.insert(tp.name.clone(), v);
                        trait_args.push(InferArg::Type(v));
                    }
                    GenericParam::Const(cp) => {
                        let c = if decl_tid == tid
                            && let Some(GenericArg::Const(ace)) = qp.trait_args.get(idx)
                        {
                            self.cx.lower_const_expr(
                                self.bc.sema,
                                ace,
                                self.bc.mod_id,
                                &InferSubst::default(),
                            )
                        } else {
                            self.cx.fresh_const_var()
                        };
                        subst.consts.insert(cp.name.clone(), c);
                        trait_args.push(InferArg::Const(c));
                    }
                }
            }
            subst.self_trait_args = trait_args.clone();
            for (idx, gp) in fdecl.generics.iter().enumerate() {
                match gp {
                    GenericParam::Type(tp) => {
                        let v = if let Some(GenericArg::Type(ate)) = qp.ty_args.get(idx) {
                            self.cx.lower_type_expr(
                                self.bc.sema,
                                ate,
                                self.bc.mod_id,
                                cur_self,
                                &InferSubst::default(),
                            )
                        } else {
                            self.cx
                                .fresh_ty_var_for_param(tp, &fdecl.where_trait_bounds)
                        };
                        subst.types.insert(tp.name.clone(), v);
                    }
                    GenericParam::Const(cp) => {
                        let c = if let Some(GenericArg::Const(ace)) = qp.ty_args.get(idx) {
                            self.cx.lower_const_expr(
                                self.bc.sema,
                                ace,
                                self.bc.mod_id,
                                &InferSubst::default(),
                            )
                        } else {
                            self.cx.fresh_const_var()
                        };
                        subst.consts.insert(cp.name.clone(), c);
                    }
                }
            }
            self.cx
                .obligations
                .push(Obligation::Trait(super::traits::TraitPredicate {
                    self_ty: qself_inf,
                    trait_id: decl_tid,
                    args: trait_args,
                    assoc_eqs: Vec::new(),
                }));
            self.cx.enqueue_generic_bounds(
                self.bc.sema,
                &fdecl.generics,
                &fdecl.where_trait_bounds,
                &fdecl.where_assoc_bounds,
                tr_mod,
                Some(qself_inf),
                &subst,
            );
            for (arg_e, fp) in args.iter().zip(fdecl.params.iter()) {
                let pt = match fp {
                    FnParam::Typed { ty, .. } => {
                        self.cx
                            .lower_type_expr(self.bc.sema, ty, tr_mod, Some(qself_inf), &subst)
                    }
                    FnParam::SelfParam { is_ref, is_mut, .. } => {
                        if *is_ref {
                            self.cx.alloc(InferTy::Ref {
                                mutable: *is_mut,
                                inner: qself_inf,
                            })
                        } else {
                            qself_inf
                        }
                    }
                };
                let at = self.lower_value_expr(arg_e, env);
                self.unify_arg_with_param(at, pt);
            }
            let ret = match fdecl.ret.as_ref() {
                Some(rte) => {
                    self.cx
                        .lower_type_expr(self.bc.sema, rte, tr_mod, Some(qself_inf), &subst)
                }
                None => self.cx.concrete(TY_UNIT),
            };
            self.record_subst(call_key, span, subst);
            return Some(ret);
        }
        None
    }

    fn traits_in_scope_for_method(&mut self, method: &str) -> Vec<TraitId> {
        self.bc.traits_in_scope_for_method(method)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn unify_method_call(
        &mut self,
        recv_ty: InferTyId,
        method: &str,
        method_ty_args: &[GenericArg],
        args: &'a [Expr],
        env: &BTreeMap<String, InferTyId>,
        call_key: ExprKey,
        span: Span,
    ) -> Option<InferTyId> {
        let mut deref_chain: Vec<InferTyId> = Vec::new();
        let mut cur = self.cx.resolve_shallow(recv_ty);
        for _ in 0..6 {
            deref_chain.push(cur);
            let next = match self.cx.node(cur).clone() {
                InferTy::Ref { inner, .. } | InferTy::Ptr { inner, .. } => {
                    Some(self.cx.resolve_shallow(inner))
                }
                InferTy::Concrete(ct)
                | InferTy::Opaque {
                    underlying: Some(ct),
                    ..
                } => self.step_concrete_deref(ct),
                InferTy::Adt {
                    gid,
                    args: adt_args,
                } => {
                    let canon = self.bc.sema.unwrap_generic_type_alias(gid);
                    if Some(canon) == self.bc.sema.core_vec_gid()
                        && let Some(InferArg::Type(el)) = adt_args.first().copied()
                    {
                        Some(self.cx.alloc(InferTy::Slice(el)))
                    } else if Some(canon) == self.bc.sema.core_box_gid()
                        && let Some(InferArg::Type(el)) = adt_args.first().copied()
                    {
                        Some(self.cx.resolve_shallow(el))
                    } else if let Some(ct) = self.cx.materialize(self.bc.sema, cur, span) {
                        self.step_concrete_deref(ct)
                    } else {
                        self.step_infer_deref(cur)
                    }
                }
                _ => None,
            };
            let Some(n) = next else {
                break;
            };
            if deref_chain.contains(&n) {
                break;
            }
            cur = n;
        }

        // Pass 1: Inherent methods along the auto-deref chain (Rust prefers inherent over trait).
        for &cand in &deref_chain {
            let cand = self.cx.resolve_shallow(cand);
            match self.cx.node(cand).clone() {
                InferTy::Concrete(ct)
                | InferTy::Opaque {
                    underlying: Some(ct),
                    ..
                } => {
                    if let TypeKind::DynTrait(dt) = self.bc.sema.types.get(ct).clone()
                        && dt.trait_id < self.bc.sema.traits.len()
                    {
                        let mut tids = vec![TraitId(dt.trait_id as u32)];
                        for stid in self
                            .bc
                            .sema
                            .collect_supertraits(TraitId(dt.trait_id as u32))
                        {
                            if !tids.contains(&stid) {
                                tids.push(stid);
                            }
                        }
                        for decl_tid in tids {
                            let tr = self.bc.sema.traits[decl_tid.0 as usize].clone();
                            if let Some(fdecl) = tr.decl.items.iter().find_map(|it| match it {
                                TraitItem::Fn(f) if f.name == method => Some(f.clone()),
                                _ => None,
                            }) {
                                let subst_env =
                                    self.bc.sema.dyn_trait_subst_for_slot(&dt, Some(decl_tid));
                                if let Some(ret) = self.apply_method_decl(
                                    cand,
                                    &subst_env,
                                    &fdecl,
                                    tr.mod_id,
                                    Some(decl_tid),
                                    method_ty_args,
                                    args,
                                    env,
                                    call_key,
                                    span,
                                ) {
                                    return Some(ret);
                                }
                            }
                        }
                    }
                    if args.is_empty()
                        && matches!(method, "iter" | "iter_mut")
                        && let TypeKind::Slice(el) | TypeKind::Array { elem: el, .. } =
                            *self.bc.sema.types.get(ct)
                    {
                        let iter_name = if method == "iter" {
                            "SliceIter"
                        } else {
                            "SliceIterMut"
                        };
                        if let Some(igid) = self.bc.sema.resolve_generic_type_path(
                            &[
                                String::new(),
                                String::from("core"),
                                String::from("slice"),
                                String::from(iter_name),
                            ],
                            self.bc.mod_id,
                        ) {
                            let el_id = self.cx.concrete(el);
                            return Some(self.cx.alloc(InferTy::Adt {
                                gid: igid,
                                args: vec![InferArg::Type(el_id)],
                            }));
                        }
                    }
                    if args.is_empty()
                        && matches!(method, "to_vec" | "to_owned")
                        && let TypeKind::Slice(el) | TypeKind::Array { elem: el, .. } =
                            *self.bc.sema.types.get(ct)
                        && let Some(vgid) = self.bc.sema.core_vec_gid()
                    {
                        let el_id = self.cx.concrete(el);
                        return Some(self.cx.alloc(InferTy::Adt {
                            gid: vgid,
                            args: vec![InferArg::Type(el_id)],
                        }));
                    }
                    if args.is_empty()
                        && matches!(method, "to_owned" | "to_string")
                        && ct == TY_STR
                        && let Some(str_ty) = self.bc.sema.core_string_ty()
                    {
                        return Some(self.cx.concrete(str_ty));
                    }
                    if args.len() == 1
                        && matches!(method, "get" | "get_mut")
                        && ct == TY_STR
                        && let Some(ogid) = self.bc.sema.core_option_gid()
                    {
                        let _ = self.lower_value_expr(&args[0], env);
                        let inner = self.bc.sema.types.intern_ref(method == "get_mut", TY_STR);
                        let inner_id = self.cx.concrete(inner);
                        return Some(self.cx.alloc(InferTy::Adt {
                            gid: ogid,
                            args: vec![InferArg::Type(inner_id)],
                        }));
                    }
                    if let Some(fid) = self.bc.sema.get_inherent_method(ct, method) {
                        let sig = self.bc.sema.fn_sigs[fid.0 as usize].clone();
                        if sig.params.len() == args.len() + 1 {
                            for (arg_e, &pt) in args.iter().zip(sig.params.iter().skip(1)) {
                                let at = self.lower_value_expr(arg_e, env);
                                let pt_id = self.cx.concrete(pt);
                                self.unify_arg_with_param(at, pt_id);
                            }
                            return Some(self.lower_fn_sig_ret(fid, &sig));
                        }
                    }
                    if let Some((_, subst_env, fdecl, _, fn_mod, _)) =
                        self.bc.sema.find_generic_impl_method(ct, method)
                        && let Some(ret) = self.apply_method_decl(
                            cand,
                            &subst_env,
                            &fdecl,
                            fn_mod,
                            None,
                            method_ty_args,
                            args,
                            env,
                            call_key,
                            span,
                        )
                    {
                        return Some(ret);
                    }
                    if ct == TY_STR
                        && let Some(ret) = self.try_core_str_method(
                            method,
                            method_ty_args,
                            args,
                            env,
                            call_key,
                            span,
                        )
                    {
                        return Some(ret);
                    }
                    if let TypeKind::Slice(el) | TypeKind::Array { elem: el, .. } =
                        *self.bc.sema.types.get(ct)
                    {
                        let el_id = self.cx.concrete(el);
                        if let Some(ret) = self.try_core_slice_method(
                            el_id,
                            method,
                            method_ty_args,
                            args,
                            env,
                            call_key,
                            span,
                        ) {
                            return Some(ret);
                        }
                    }
                }
                InferTy::Adt { gid, .. } => {
                    if let Some(ct) = self.cx.materialize(self.bc.sema, cand, span) {
                        if let Some(fid) = self.bc.sema.get_inherent_method(ct, method) {
                            let sig = self.bc.sema.fn_sigs[fid.0 as usize].clone();
                            if sig.params.len() == args.len() + 1 {
                                for (arg_e, &pt) in args.iter().zip(sig.params.iter().skip(1)) {
                                    let at = self.lower_value_expr(arg_e, env);
                                    let pt_id = self.cx.concrete(pt);
                                    self.unify_arg_with_param(at, pt_id);
                                }
                                return Some(self.lower_fn_sig_ret(fid, &sig));
                            }
                        }
                        if let Some((_, subst_env, fdecl, _, fn_mod, _)) =
                            self.bc.sema.find_generic_impl_method(ct, method)
                            && let Some(ret) = self.apply_method_decl(
                                cand,
                                &subst_env,
                                &fdecl,
                                fn_mod,
                                None,
                                method_ty_args,
                                args,
                                env,
                                call_key,
                                span,
                            )
                        {
                            return Some(ret);
                        }
                    }
                    let canon_gid = self.bc.sema.unwrap_generic_type_alias(gid);
                    self.bc.sema.sync_generic_impl_index();
                    let impl_cands: Vec<(usize, usize)> = self
                        .bc
                        .sema
                        .generic_impl_by_gid_method
                        .get(&super::super::GidNameRef(canon_gid, method))
                        .cloned()
                        .unwrap_or_default();
                    for (imp_idx, item_idx) in impl_cands {
                        let imp = self.bc.sema.generic_impls[imp_idx].clone();
                        let Some(it) = imp.block.items.get(item_idx) else {
                            continue;
                        };
                        let ItemKind::Fn(fdecl) = &it.kind else {
                            continue;
                        };
                        if fdecl.name != method
                            || !matches!(fdecl.params.first(), Some(FnParam::SelfParam { .. }))
                        {
                            continue;
                        }
                        let typed_params: Vec<&TypeExpr> = fdecl
                            .params
                            .iter()
                            .skip(1)
                            .filter_map(|p| match p {
                                FnParam::Typed { ty, .. } => Some(ty),
                                FnParam::SelfParam { .. } => None,
                            })
                            .collect();
                        if typed_params.len() != args.len() {
                            continue;
                        }
                        let snap = self.cx.snapshot_light();
                        let mut subst = InferSubst::default();
                        let mut sized_imp_vars: Vec<InferTyId> = Vec::new();
                        for gp in &imp.block.generics {
                            match gp {
                                GenericParam::Type(__tp) => {
                                    let v = self.cx.fresh_ty_var_for_param(
                                        __tp,
                                        &imp.block.where_trait_bounds,
                                    );
                                    if matches!(
                                        self.cx.node(v),
                                        InferTy::Var(vid)
                                            if self.cx.var_kind(*vid)
                                                != super::VarKind::MaybeUnsized
                                    ) {
                                        sized_imp_vars.push(v);
                                    }
                                    subst.types.insert(__tp.name.clone(), v);
                                }
                                GenericParam::Const(__cp) => {
                                    let ConstGenericParam { name, .. } = __cp.as_ref();
                                    subst.consts.insert(name.clone(), self.cx.fresh_const_var());
                                }
                            }
                        }
                        let imp_self = self.cx.lower_type_expr(
                            self.bc.sema,
                            &imp.block.target,
                            imp.mod_id,
                            None,
                            &subst,
                        );
                        if self.cx.unify(self.bc.sema, imp_self, cand).is_err() {
                            self.cx.rollback_light(snap);
                            continue;
                        }
                        let violates_sized = sized_imp_vars.iter().any(|&v| {
                            let r = self.cx.resolve_shallow(v);
                            match self.cx.node(r) {
                                InferTy::Slice(_) => true,
                                InferTy::Concrete(ct)
                                | InferTy::Opaque {
                                    underlying: Some(ct),
                                    ..
                                } => self.bc.sema.types.is_unsized(*ct),
                                _ => false,
                            }
                        });
                        if violates_sized {
                            self.cx.rollback_light(snap);
                            continue;
                        }
                        let cur_self = self.bc.self_ty.map(|st| self.cx.concrete(st));
                        for (idx, gp) in fdecl.generics.iter().enumerate() {
                            match gp {
                                GenericParam::Type(__tp) => {
                                    let v = if let Some(GenericArg::Type(ate)) =
                                        method_ty_args.get(idx)
                                    {
                                        self.cx.lower_type_expr(
                                            self.bc.sema,
                                            ate,
                                            self.bc.mod_id,
                                            cur_self,
                                            &InferSubst::default(),
                                        )
                                    } else {
                                        self.cx
                                            .fresh_ty_var_for_param(__tp, &fdecl.where_trait_bounds)
                                    };
                                    subst.types.insert(__tp.name.clone(), v);
                                }
                                GenericParam::Const(__cp) => {
                                    let ConstGenericParam { name, .. } = __cp.as_ref();
                                    let c = if let Some(GenericArg::Const(ace)) =
                                        method_ty_args.get(idx)
                                    {
                                        self.cx.lower_const_expr(
                                            self.bc.sema,
                                            ace,
                                            self.bc.mod_id,
                                            &InferSubst::default(),
                                        )
                                    } else {
                                        self.cx.fresh_const_var()
                                    };
                                    subst.consts.insert(name.clone(), c);
                                }
                            }
                        }
                        self.cx.enqueue_generic_bounds(
                            self.bc.sema,
                            &imp.block.generics,
                            &imp.block.where_trait_bounds,
                            &imp.block.where_assoc_bounds,
                            imp.mod_id,
                            Some(imp_self),
                            &subst,
                        );
                        self.cx.enqueue_generic_bounds(
                            self.bc.sema,
                            &fdecl.generics,
                            &fdecl.where_trait_bounds,
                            &fdecl.where_assoc_bounds,
                            imp.mod_id,
                            Some(imp_self),
                            &subst,
                        );
                        for (arg_e, pte) in args.iter().zip(typed_params.iter()) {
                            let pt = self.cx.lower_type_expr(
                                self.bc.sema,
                                pte,
                                imp.mod_id,
                                Some(imp_self),
                                &subst,
                            );
                            let raw_at = self.lower_value_expr(arg_e, env);
                            let at = self.peel_borrow_lookup_arg(
                                fdecl, pte, imp.mod_id, imp_self, &subst, raw_at,
                            );
                            self.unify_arg_with_param(at, pt);
                        }
                        let ret = match fdecl.ret.as_ref() {
                            Some(rte) => self.cx.lower_type_expr(
                                self.bc.sema,
                                rte,
                                imp.mod_id,
                                Some(imp_self),
                                &subst,
                            ),
                            None => self.cx.concrete(TY_UNIT),
                        };
                        self.record_subst(call_key, span, subst);
                        return Some(ret);
                    }
                }
                InferTy::Slice(elem_ty) | InferTy::Array { elem: elem_ty, .. } => {
                    if args.is_empty() && matches!(method, "iter" | "iter_mut") {
                        let iter_name = if method == "iter" {
                            "SliceIter"
                        } else {
                            "SliceIterMut"
                        };
                        if let Some(igid) = self.bc.sema.resolve_generic_type_path(
                            &[
                                String::new(),
                                String::from("core"),
                                String::from("slice"),
                                String::from(iter_name),
                            ],
                            self.bc.mod_id,
                        ) {
                            return Some(self.cx.alloc(InferTy::Adt {
                                gid: igid,
                                args: vec![InferArg::Type(elem_ty)],
                            }));
                        }
                    }
                    if args.is_empty()
                        && matches!(method, "to_vec" | "to_owned")
                        && let Some(vgid) = self.bc.sema.core_vec_gid()
                    {
                        return Some(self.cx.alloc(InferTy::Adt {
                            gid: vgid,
                            args: vec![InferArg::Type(elem_ty)],
                        }));
                    }
                    if args.is_empty()
                        && matches!(method, "first" | "last" | "first_mut" | "last_mut")
                        && let Some(ogid) = self.bc.sema.core_option_gid()
                    {
                        let rty = self.cx.alloc(InferTy::Ref {
                            mutable: method.ends_with("_mut"),
                            inner: elem_ty,
                        });
                        return Some(self.cx.alloc(InferTy::Adt {
                            gid: ogid,
                            args: vec![InferArg::Type(rty)],
                        }));
                    }
                    if let Some(ret) = self.try_core_slice_method(
                        elem_ty,
                        method,
                        method_ty_args,
                        args,
                        env,
                        call_key,
                        span,
                    ) {
                        return Some(ret);
                    }
                }
                _ => {}
            }
        }

        // Pass 2: Trait methods in Rust receiver precedence order along the auto-deref chain:
        // for each step `R_i`, check by-value `self` on `R_i` (when `R_i` is Sized) and direct
        // `&self`/`&mut self` on `*R_i` (when `R_i` is already a reference) BEFORE auto-refing
        // `R_i` to `&R_i` / `&mut R_i` (supporting both `&self` on `R_i` and by-value `self` on
        // `&R_i` / `&mut R_i`, e.g. `slice[0..4].try_into()` via `impl TryInto for &[u8]`).
        let in_scope = self.traits_in_scope_for_method(method);
        self.bc.sema.sync_trait_impl_index();
        let has_ref_trait_impl = in_scope.iter().any(|&tid| {
            self.bc
                .sema
                .trait_impls_by_trait_head
                .get(&(tid, super::super::ImplTargetHead::Ref))
                .is_some_and(|b| !b.is_empty())
        });
        let mut trait_cands: Vec<(InferTyId, SelfMatchMode)> = Vec::new();
        for &raw_cand in &deref_chain {
            let r = self.cx.resolve_shallow(raw_cand);
            let r_is_unsized = match self.cx.node(r) {
                InferTy::Slice(_) => true,
                InferTy::Concrete(ct)
                | InferTy::Opaque {
                    underlying: Some(ct),
                    ..
                } => self.bc.sema.types.is_unsized(*ct),
                _ => false,
            };
            if !r_is_unsized {
                trait_cands.push((r, SelfMatchMode::ByValue));
            }
            let mut r_is_ref = false;
            match self.cx.node(r).clone() {
                InferTy::Ref { mutable, inner } => {
                    r_is_ref = true;
                    let inner_res = self.cx.resolve_shallow(inner);
                    trait_cands.push((
                        inner_res,
                        if mutable {
                            SelfMatchMode::AnyRef
                        } else {
                            SelfMatchMode::SharedRef
                        },
                    ));
                }
                InferTy::Concrete(ct)
                | InferTy::Opaque {
                    underlying: Some(ct),
                    ..
                } => {
                    if let TypeKind::Ref { mutable, inner } = *self.bc.sema.types.get(ct) {
                        r_is_ref = true;
                        let inner_id = self.cx.concrete(inner);
                        trait_cands.push((
                            inner_id,
                            if mutable {
                                SelfMatchMode::AnyRef
                            } else {
                                SelfMatchMode::SharedRef
                            },
                        ));
                    }
                }
                _ => {}
            }
            trait_cands.push((r, SelfMatchMode::AnyRef));
            if !r_is_ref && (r_is_unsized || has_ref_trait_impl) {
                let ref_imm = self.cx.alloc(InferTy::Ref {
                    mutable: false,
                    inner: r,
                });
                let ref_mut = self.cx.alloc(InferTy::Ref {
                    mutable: true,
                    inner: r,
                });
                trait_cands.push((ref_imm, SelfMatchMode::ByValue));
                trait_cands.push((ref_mut, SelfMatchMode::ByValue));
            }
        }
        let scope_filter = Some(in_scope.as_slice());
        for &(cand, mode) in &trait_cands {
            let cand = self.cx.resolve_shallow(cand);
            if matches!(self.cx.node(cand), InferTy::Opaque { .. })
                && let Some(ret) = self.try_opaque_bound_method(
                    cand,
                    method,
                    method_ty_args,
                    args,
                    env,
                    call_key,
                    span,
                    mode,
                )
            {
                return Some(ret);
            }
            if in_scope.is_empty() {
                continue;
            }
            let ct = match self.cx.node(cand) {
                InferTy::Concrete(ct)
                | InferTy::Opaque {
                    underlying: Some(ct),
                    ..
                } => Some(*ct),
                _ => self.cx.materialize(self.bc.sema, cand, span),
            };
            if let Some(ct) = ct {
                let bound_tids: Vec<TraitId> = self
                    .bc
                    .ty_trait_bound_hints
                    .get(&ct)
                    .map(|hs| {
                        hs.iter()
                            .map(|(t, _)| *t)
                            .filter(|t| in_scope.contains(t))
                            .collect()
                    })
                    .unwrap_or_default();
                let mut found = None;
                let mut ambiguous = false;
                if !bound_tids.is_empty() {
                    for &tid in &bound_tids {
                        if let Some(m) = self.bc.sema.find_trait_impl_method(ct, method, Some(tid))
                        {
                            if found.is_some() {
                                ambiguous = true;
                                break;
                            }
                            found = Some(m);
                        }
                    }
                }
                if found.is_none() && !ambiguous {
                    for &tid in &in_scope {
                        if let Some(m) = self.bc.sema.find_trait_impl_method(ct, method, Some(tid))
                        {
                            if found.is_some() {
                                ambiguous = true;
                                break;
                            }
                            found = Some(m);
                        }
                    }
                }
                if !ambiguous && let Some((ti_idx, subst_env, fdecl, _, fn_mod, _)) = found {
                    let trait_is_generic =
                        self.bc.sema.trait_impls[ti_idx]
                            .trait_id
                            .is_some_and(|tid| {
                                !self.bc.sema.traits[tid.0 as usize].decl.generics.is_empty()
                            });
                    let all_imp_bound = !trait_is_generic
                        && self.bc.sema.trait_impls[ti_idx].block.generics.iter().all(
                            |gp| match gp {
                                GenericParam::Type(tp) => subst_env.types.contains_key(&tp.name),
                                GenericParam::Const(cp) => subst_env.consts.contains_key(&cp.name),
                            },
                        );
                    let imp_tid = self.bc.sema.trait_impls[ti_idx].trait_id;
                    if all_imp_bound
                        && self_param_ok(&fdecl, mode)
                        && let Some(ret) = self.apply_method_decl(
                            cand,
                            &subst_env,
                            &fdecl,
                            fn_mod,
                            imp_tid,
                            method_ty_args,
                            args,
                            env,
                            call_key,
                            span,
                        )
                    {
                        return Some(ret);
                    }
                }
            }
            if let Some(ret) = self.try_generic_trait_method(
                cand,
                method,
                method_ty_args,
                args,
                env,
                call_key,
                span,
                mode,
                scope_filter,
            ) {
                return Some(ret);
            }
        }
        None
    }

    #[allow(clippy::too_many_arguments)]
    fn try_opaque_bound_method(
        &mut self,
        cand: InferTyId,
        method: &str,
        method_ty_args: &[GenericArg],
        args: &'a [Expr],
        env: &BTreeMap<String, InferTyId>,
        call_key: ExprKey,
        call_span: Span,
        mode: SelfMatchMode,
    ) -> Option<InferTyId> {
        let InferTy::Opaque { bounds, .. } = self.cx.node(cand).clone() else {
            return None;
        };
        let mut all_bounds = bounds.clone();
        for b in &bounds {
            self.cx
                .expand_bound_supertraits(self.bc.sema, cand, b, 0, &mut all_bounds);
        }
        let cur_self = self.bc.self_ty.map(|st| self.cx.concrete(st));
        for b in all_bounds {
            let (tr_mod, tr_gens, fdecl) = {
                let tr = &self.bc.sema.traits[b.trait_id.0 as usize];
                let Some(fdecl) = tr.decl.items.iter().find_map(|it| match it {
                    TraitItem::Fn(f) if f.name == method => Some(f.clone()),
                    _ => None,
                }) else {
                    continue;
                };
                (tr.mod_id, tr.decl.generics.clone(), fdecl)
            };
            if !self_param_ok(&fdecl, mode) {
                continue;
            }
            let typed_params: Vec<&TypeExpr> = fdecl
                .params
                .iter()
                .skip(1)
                .filter_map(|p| match p {
                    FnParam::Typed { ty, .. } => Some(ty),
                    FnParam::SelfParam { .. } => None,
                })
                .collect();
            if typed_params.len() != args.len() {
                continue;
            }
            let mut subst = InferSubst {
                self_trait_id: Some(b.trait_id),
                self_trait_args: b.args.clone(),
                ..Default::default()
            };
            for (idx, gp) in tr_gens.iter().enumerate() {
                match gp {
                    GenericParam::Type(tp) => {
                        let v = match b.args.get(idx) {
                            Some(InferArg::Type(t)) => *t,
                            _ => self.cx.fresh_ty_var(),
                        };
                        subst.types.insert(tp.name.clone(), v);
                    }
                    GenericParam::Const(cp) => {
                        let c = match b.args.get(idx) {
                            Some(InferArg::Const(c)) => *c,
                            _ => self.cx.fresh_const_var(),
                        };
                        subst.consts.insert(cp.name.clone(), c);
                    }
                }
            }
            for (idx, gp) in fdecl.generics.iter().enumerate() {
                match gp {
                    GenericParam::Type(tp) => {
                        let v = if let Some(GenericArg::Type(ate)) = method_ty_args.get(idx) {
                            self.cx.lower_type_expr(
                                self.bc.sema,
                                ate,
                                self.bc.mod_id,
                                cur_self,
                                &InferSubst::default(),
                            )
                        } else {
                            self.cx.fresh_ty_var()
                        };
                        subst.types.insert(tp.name.clone(), v);
                    }
                    GenericParam::Const(cp) => {
                        let c = if let Some(GenericArg::Const(ace)) = method_ty_args.get(idx) {
                            self.cx.lower_const_expr(
                                self.bc.sema,
                                ace,
                                self.bc.mod_id,
                                &InferSubst::default(),
                            )
                        } else {
                            self.cx.fresh_const_var()
                        };
                        subst.consts.insert(cp.name.clone(), c);
                    }
                }
            }
            self.cx.enqueue_generic_bounds(
                self.bc.sema,
                &fdecl.generics,
                &fdecl.where_trait_bounds,
                &fdecl.where_assoc_bounds,
                tr_mod,
                Some(cand),
                &subst,
            );
            for (arg_e, pte) in args.iter().zip(typed_params.iter()) {
                let pt = self
                    .cx
                    .lower_type_expr(self.bc.sema, pte, tr_mod, Some(cand), &subst);
                let at = self.lower_value_expr(arg_e, env);
                self.unify_arg_with_param(at, pt);
            }
            let ret = match fdecl.ret.as_ref() {
                Some(rte) => self
                    .cx
                    .lower_type_expr(self.bc.sema, rte, tr_mod, Some(cand), &subst),
                None => self.cx.concrete(TY_UNIT),
            };
            self.record_subst(call_key, call_span, subst);
            return Some(ret);
        }
        None
    }

    pub(super) fn lower_fn_item_path(
        &mut self,
        segs: &[String],
        ty_args: &[GenericArg],
        path_key: ExprKey,
        path_span: Span,
    ) -> Option<InferTyId> {
        let cur_self = self.bc.self_ty.map(|st| self.cx.concrete(st));
        if let Some(gfid) = self.bc.sema.resolve_generic_fn_path(segs, self.bc.mod_id) {
            let tpl = self.bc.sema.generic_fns[gfid.0 as usize].clone();
            let mut subst = InferSubst::default();
            for (idx, gp) in tpl.decl.generics.iter().enumerate() {
                match gp {
                    GenericParam::Type(tp) => {
                        let v = if let Some(GenericArg::Type(ate)) = ty_args.get(idx) {
                            self.cx.lower_type_expr(
                                self.bc.sema,
                                ate,
                                self.bc.mod_id,
                                cur_self,
                                &InferSubst::default(),
                            )
                        } else {
                            self.cx.fresh_ty_var()
                        };
                        subst.types.insert(tp.name.clone(), v);
                    }
                    GenericParam::Const(cp) => {
                        let c = if let Some(GenericArg::Const(ace)) = ty_args.get(idx) {
                            self.cx.lower_const_expr(
                                self.bc.sema,
                                ace,
                                self.bc.mod_id,
                                &InferSubst::default(),
                            )
                        } else {
                            self.cx.fresh_const_var()
                        };
                        subst.consts.insert(cp.name.clone(), c);
                    }
                }
            }
            self.cx.enqueue_generic_bounds(
                self.bc.sema,
                &tpl.decl.generics,
                &tpl.decl.where_trait_bounds,
                &tpl.decl.where_assoc_bounds,
                tpl.mod_id,
                None,
                &subst,
            );
            let params: Vec<InferTyId> = tpl
                .decl
                .params
                .iter()
                .filter_map(|p| match p {
                    FnParam::Typed { ty, .. } => {
                        Some(
                            self.cx
                                .lower_type_expr(self.bc.sema, ty, tpl.mod_id, None, &subst),
                        )
                    }
                    FnParam::SelfParam { .. } => None,
                })
                .collect();
            let ret = match tpl.decl.ret.as_ref() {
                Some(rte) => self
                    .cx
                    .lower_type_expr(self.bc.sema, rte, tpl.mod_id, None, &subst),
                None => self.cx.concrete(TY_UNIT),
            };
            self.record_subst(path_key, path_span, subst);
            return Some(self.cx.alloc(InferTy::FnSig {
                params,
                ret,
                is_fn_ptr: false,
            }));
        }
        if segs.len() >= 2
            && ty_args.is_empty()
            && let Some(ty) = self.bc.sema.resolve_type_path(
                &segs[..segs.len() - 1],
                self.bc.mod_id,
                self.bc.self_ty,
            )
        {
            let mname = segs.last().unwrap();
            if let Some(fid) = self.bc.sema.get_inherent_method(ty, mname) {
                let sig = self.bc.sema.fn_sigs[fid.0 as usize].clone();
                let params: Vec<InferTyId> =
                    sig.params.iter().map(|&p| self.cx.concrete(p)).collect();
                let ret = self.lower_fn_sig_ret(fid, &sig);
                return Some(self.cx.alloc(InferTy::FnSig {
                    params,
                    ret,
                    is_fn_ptr: false,
                }));
            }
            if let Some((_, subst_env, fdecl, _, fn_mod, _)) =
                self.bc.sema.find_generic_impl_method(ty, mname)
            {
                let mut subst = InferSubst::default();
                for (k, &v) in &subst_env.types {
                    subst.types.insert(k.clone(), self.cx.concrete(v));
                }
                for (k, &(v, _)) in &subst_env.consts {
                    subst.consts.insert(k.clone(), InferConst::Concrete(v));
                }
                for gp in &fdecl.generics {
                    match gp {
                        GenericParam::Type(tp) => {
                            subst
                                .types
                                .entry(tp.name.clone())
                                .or_insert_with(|| self.cx.fresh_ty_var());
                        }
                        GenericParam::Const(cp) => {
                            subst
                                .consts
                                .entry(cp.name.clone())
                                .or_insert_with(|| self.cx.fresh_const_var());
                        }
                    }
                }
                let self_inf = self.cx.concrete(ty);
                if !fdecl.generics.is_empty() {
                    self.cx.enqueue_generic_bounds(
                        self.bc.sema,
                        &fdecl.generics,
                        &fdecl.where_trait_bounds,
                        &fdecl.where_assoc_bounds,
                        fn_mod,
                        Some(self_inf),
                        &subst,
                    );
                }
                let params: Vec<InferTyId> = fdecl
                    .params
                    .iter()
                    .map(|p| match p {
                        FnParam::Typed { ty: pte, .. } => self.cx.lower_type_expr(
                            self.bc.sema,
                            pte,
                            fn_mod,
                            Some(self_inf),
                            &subst,
                        ),
                        FnParam::SelfParam { is_ref, is_mut, .. } => {
                            if *is_ref {
                                self.cx.alloc(InferTy::Ref {
                                    mutable: *is_mut,
                                    inner: self_inf,
                                })
                            } else {
                                self_inf
                            }
                        }
                    })
                    .collect();
                let ret = match fdecl.ret.as_ref() {
                    Some(rte) => {
                        self.cx
                            .lower_type_expr(self.bc.sema, rte, fn_mod, Some(self_inf), &subst)
                    }
                    None => self.cx.concrete(TY_UNIT),
                };
                if !fdecl.generics.is_empty() {
                    self.record_subst(path_key, path_span, subst);
                }
                return Some(self.cx.alloc(InferTy::FnSig {
                    params,
                    ret,
                    is_fn_ptr: false,
                }));
            }
            let in_scope = self.traits_in_scope_for_method(mname);
            let mut trait_hit = None;
            let mut multi = false;
            for &tid in &in_scope {
                if !self.bc.sema.traits[tid.0 as usize].decl.generics.is_empty() {
                    continue;
                }
                if let Some(m) = self.bc.sema.find_trait_impl_method(ty, mname, Some(tid)) {
                    if trait_hit.is_some() {
                        multi = true;
                        break;
                    }
                    trait_hit = Some((tid, m));
                }
            }
            if !multi
                && let Some((matched_tid, (_, subst_env, fdecl, _, fn_mod, _))) = trait_hit
                && fdecl.generics.is_empty()
            {
                let mut subst = InferSubst {
                    self_trait_id: Some(matched_tid),
                    ..Default::default()
                };
                for (k, &v) in &subst_env.types {
                    subst.types.insert(k.clone(), self.cx.concrete(v));
                }
                for (k, &(v, _)) in &subst_env.consts {
                    subst.consts.insert(k.clone(), InferConst::Concrete(v));
                }
                let self_inf = self.cx.concrete(ty);
                let params: Vec<InferTyId> = fdecl
                    .params
                    .iter()
                    .map(|p| match p {
                        FnParam::Typed { ty: pte, .. } => self.cx.lower_type_expr(
                            self.bc.sema,
                            pte,
                            fn_mod,
                            Some(self_inf),
                            &subst,
                        ),
                        FnParam::SelfParam { is_ref, is_mut, .. } => {
                            if *is_ref {
                                self.cx.alloc(InferTy::Ref {
                                    mutable: *is_mut,
                                    inner: self_inf,
                                })
                            } else {
                                self_inf
                            }
                        }
                    })
                    .collect();
                let ret = match fdecl.ret.as_ref() {
                    Some(rte) => {
                        self.cx
                            .lower_type_expr(self.bc.sema, rte, fn_mod, Some(self_inf), &subst)
                    }
                    None => self.cx.concrete(TY_UNIT),
                };
                return Some(self.cx.alloc(InferTy::FnSig {
                    params,
                    ret,
                    is_fn_ptr: false,
                }));
            }
        }
        if segs.len() >= 2
            && ty_args.is_empty()
            && let Some(raw_gid) = self
                .bc
                .sema
                .resolve_generic_type_path(&segs[..segs.len() - 1], self.bc.mod_id)
        {
            let gid = self.bc.sema.unwrap_generic_type_alias(raw_gid);
            if let Some((_, imp, fdecl, _)) = self
                .bc
                .sema
                .find_generic_impl_for_type_template(gid, segs.last().unwrap())
            {
                let mut subst = InferSubst::default();
                for gp in imp.block.generics.iter().chain(fdecl.generics.iter()) {
                    match gp {
                        GenericParam::Type(tp) => {
                            subst.types.insert(tp.name.clone(), self.cx.fresh_ty_var());
                        }
                        GenericParam::Const(cp) => {
                            subst
                                .consts
                                .insert(cp.name.clone(), self.cx.fresh_const_var());
                        }
                    }
                }
                let self_inf = self.cx.lower_type_expr(
                    self.bc.sema,
                    &imp.block.target,
                    imp.mod_id,
                    None,
                    &subst,
                );
                let params: Vec<InferTyId> = fdecl
                    .params
                    .iter()
                    .map(|p| match p {
                        FnParam::Typed { ty, .. } => self.cx.lower_type_expr(
                            self.bc.sema,
                            ty,
                            imp.mod_id,
                            Some(self_inf),
                            &subst,
                        ),
                        FnParam::SelfParam { is_ref, is_mut, .. } => {
                            if *is_ref {
                                self.cx.alloc(InferTy::Ref {
                                    mutable: *is_mut,
                                    inner: self_inf,
                                })
                            } else {
                                self_inf
                            }
                        }
                    })
                    .collect();
                let ret = match fdecl.ret.as_ref() {
                    Some(rte) => self.cx.lower_type_expr(
                        self.bc.sema,
                        rte,
                        imp.mod_id,
                        Some(self_inf),
                        &subst,
                    ),
                    None => self_inf,
                };
                return Some(self.cx.alloc(InferTy::FnSig {
                    params,
                    ret,
                    is_fn_ptr: false,
                }));
            }
        }
        if ty_args.is_empty()
            && let Some(fid) = self
                .bc
                .sema
                .resolve_fn_path(segs, self.bc.mod_id, self.bc.self_ty)
        {
            let sig = self.bc.sema.fn_sigs[fid.0 as usize].clone();
            let params: Vec<InferTyId> = sig.params.iter().map(|&p| self.cx.concrete(p)).collect();
            let ret = self.lower_fn_sig_ret(fid, &sig);
            return Some(self.cx.alloc(InferTy::FnSig {
                params,
                ret,
                is_fn_ptr: false,
            }));
        }
        if segs.len() >= 2
            && let Some(tid) = self
                .bc
                .sema
                .resolve_trait_path(&segs[..segs.len() - 1], self.bc.mod_id)
        {
            let mname = segs.last().unwrap();
            let found_item = self
                .bc
                .sema
                .collect_supertraits(tid)
                .into_iter()
                .find_map(|stid| {
                    let tr = &self.bc.sema.traits[stid.0 as usize];
                    tr.decl.items.iter().find_map(|it| match it {
                        TraitItem::Fn(f) if f.name == *mname => {
                            Some((stid, tr.mod_id, tr.decl.generics.clone(), f.clone()))
                        }
                        _ => None,
                    })
                });
            if let Some((decl_tid, tr_mod, tr_gens, fdecl)) = found_item {
                let self_inf = self.cx.fresh_ty_var();
                let mut subst = InferSubst {
                    self_trait_id: Some(decl_tid),
                    ..Default::default()
                };
                let mut trait_args = Vec::with_capacity(tr_gens.len());
                for gp in &tr_gens {
                    match gp {
                        GenericParam::Type(tp) => {
                            let v = self.cx.fresh_ty_var_for_param(tp, &[]);
                            subst.types.insert(tp.name.clone(), v);
                            trait_args.push(InferArg::Type(v));
                        }
                        GenericParam::Const(cp) => {
                            let c = self.cx.fresh_const_var();
                            subst.consts.insert(cp.name.clone(), c);
                            trait_args.push(InferArg::Const(c));
                        }
                    }
                }
                subst.self_trait_args = trait_args.clone();
                for (idx, gp) in fdecl.generics.iter().enumerate() {
                    match gp {
                        GenericParam::Type(tp) => {
                            let v = if let Some(GenericArg::Type(ate)) = ty_args.get(idx) {
                                self.cx.lower_type_expr(
                                    self.bc.sema,
                                    ate,
                                    self.bc.mod_id,
                                    cur_self,
                                    &InferSubst::default(),
                                )
                            } else {
                                self.cx
                                    .fresh_ty_var_for_param(tp, &fdecl.where_trait_bounds)
                            };
                            subst.types.insert(tp.name.clone(), v);
                        }
                        GenericParam::Const(cp) => {
                            let c = if let Some(GenericArg::Const(ace)) = ty_args.get(idx) {
                                self.cx.lower_const_expr(
                                    self.bc.sema,
                                    ace,
                                    self.bc.mod_id,
                                    &InferSubst::default(),
                                )
                            } else {
                                self.cx.fresh_const_var()
                            };
                            subst.consts.insert(cp.name.clone(), c);
                        }
                    }
                }
                self.cx
                    .obligations
                    .push(Obligation::Trait(super::traits::TraitPredicate {
                        self_ty: self_inf,
                        trait_id: decl_tid,
                        args: trait_args,
                        assoc_eqs: Vec::new(),
                    }));
                self.cx.enqueue_generic_bounds(
                    self.bc.sema,
                    &fdecl.generics,
                    &fdecl.where_trait_bounds,
                    &fdecl.where_assoc_bounds,
                    tr_mod,
                    Some(self_inf),
                    &subst,
                );
                let params: Vec<InferTyId> = fdecl
                    .params
                    .iter()
                    .map(|p| match p {
                        FnParam::Typed { ty, .. } => self.cx.lower_type_expr(
                            self.bc.sema,
                            ty,
                            tr_mod,
                            Some(self_inf),
                            &subst,
                        ),
                        FnParam::SelfParam { is_ref, is_mut, .. } => {
                            if *is_ref {
                                self.cx.alloc(InferTy::Ref {
                                    mutable: *is_mut,
                                    inner: self_inf,
                                })
                            } else {
                                self_inf
                            }
                        }
                    })
                    .collect();
                let ret = match fdecl.ret.as_ref() {
                    Some(rte) => {
                        self.cx
                            .lower_type_expr(self.bc.sema, rte, tr_mod, Some(self_inf), &subst)
                    }
                    None => self.cx.concrete(TY_UNIT),
                };
                if !fdecl.generics.is_empty() {
                    self.record_subst(path_key, path_span, subst);
                }
                return Some(self.cx.alloc(InferTy::FnSig {
                    params,
                    ret,
                    is_fn_ptr: false,
                }));
            }
        }
        if ty_args.is_empty()
            && let Some((ety, vidx)) =
                self.bc
                    .sema
                    .resolve_enum_variant_path(segs, self.bc.mod_id, self.bc.self_ty)
            && let TypeKind::Enum(et) = self.bc.sema.types.get(ety).clone()
            && let Some(v) = et.variants.get(vidx)
            && v.is_tuple
        {
            let params: Vec<InferTyId> = v.fields.iter().map(|f| self.cx.concrete(f.ty)).collect();
            let ret = self.cx.concrete(ety);
            return Some(self.cx.alloc(InferTy::FnSig {
                params,
                ret,
                is_fn_ptr: false,
            }));
        }
        if let Some((raw_gid, vidx)) = self
            .bc
            .sema
            .resolve_generic_enum_variant_path(segs, self.bc.mod_id)
        {
            let gid = self.bc.sema.unwrap_generic_type_alias(raw_gid);
            let tpl = self.bc.sema.generic_types[gid.0 as usize].clone();
            if let GenericTypeKind::Enum(ed) = &tpl.kind
                && let Some(v) = ed.variants.get(vidx)
                && let StructKind::Tuple(tfs) = &v.kind
            {
                let mut subst = InferSubst::default();
                let mut adt_args = Vec::with_capacity(tpl.generics.len());
                for (idx, gp) in tpl.generics.iter().enumerate() {
                    match gp {
                        GenericParam::Type(tp) => {
                            let tv = if let Some(GenericArg::Type(ate)) = ty_args.get(idx) {
                                self.cx.lower_type_expr(
                                    self.bc.sema,
                                    ate,
                                    self.bc.mod_id,
                                    cur_self,
                                    &InferSubst::default(),
                                )
                            } else {
                                self.cx.fresh_ty_var()
                            };
                            subst.types.insert(tp.name.clone(), tv);
                            adt_args.push(InferArg::Type(tv));
                        }
                        GenericParam::Const(cp) => {
                            let cv = if let Some(GenericArg::Const(ace)) = ty_args.get(idx) {
                                self.cx.lower_const_expr(
                                    self.bc.sema,
                                    ace,
                                    self.bc.mod_id,
                                    &InferSubst::default(),
                                )
                            } else {
                                self.cx.fresh_const_var()
                            };
                            subst.consts.insert(cp.name.clone(), cv);
                            adt_args.push(InferArg::Const(cv));
                        }
                    }
                }
                let ret = self.cx.alloc(InferTy::Adt {
                    gid,
                    args: adt_args,
                });
                let params: Vec<InferTyId> = tfs
                    .iter()
                    .map(|tf| {
                        self.cx
                            .lower_type_expr(self.bc.sema, &tf.ty, tpl.mod_id, Some(ret), &subst)
                    })
                    .collect();
                return Some(self.cx.alloc(InferTy::FnSig {
                    params,
                    ret,
                    is_fn_ptr: false,
                }));
            }
        }
        if ty_args.is_empty()
            && let Some(sty) = self
                .bc
                .sema
                .resolve_type_path(segs, self.bc.mod_id, self.bc.self_ty)
            && let TypeKind::Struct(st) = self.bc.sema.types.get(sty).clone()
            && st.is_tuple
        {
            let params: Vec<InferTyId> = st.fields.iter().map(|f| self.cx.concrete(f.ty)).collect();
            let ret = self.cx.concrete(sty);
            return Some(self.cx.alloc(InferTy::FnSig {
                params,
                ret,
                is_fn_ptr: false,
            }));
        }
        if ty_args.is_empty()
            && let Some(raw_gid) = self.bc.sema.resolve_generic_type_path(segs, self.bc.mod_id)
        {
            let gid = self.bc.sema.unwrap_generic_type_alias(raw_gid);
            let tpl = self.bc.sema.generic_types[gid.0 as usize].clone();
            if let GenericTypeKind::Struct(sd) = &tpl.kind
                && let StructKind::Tuple(tfs) = &sd.kind
            {
                let mut subst = InferSubst::default();
                let mut adt_args = Vec::with_capacity(tpl.generics.len());
                for gp in &tpl.generics {
                    match gp {
                        GenericParam::Type(tp) => {
                            let tv = self.cx.fresh_ty_var();
                            subst.types.insert(tp.name.clone(), tv);
                            adt_args.push(InferArg::Type(tv));
                        }
                        GenericParam::Const(cp) => {
                            let cv = self.cx.fresh_const_var();
                            subst.consts.insert(cp.name.clone(), cv);
                            adt_args.push(InferArg::Const(cv));
                        }
                    }
                }
                let ret = self.cx.alloc(InferTy::Adt {
                    gid,
                    args: adt_args,
                });
                let params: Vec<InferTyId> = tfs
                    .iter()
                    .map(|tf| {
                        self.cx
                            .lower_type_expr(self.bc.sema, &tf.ty, tpl.mod_id, Some(ret), &subst)
                    })
                    .collect();
                return Some(self.cx.alloc(InferTy::FnSig {
                    params,
                    ret,
                    is_fn_ptr: false,
                }));
            }
        }
        None
    }

    #[allow(clippy::too_many_arguments)]
    fn try_generic_trait_method(
        &mut self,
        cand: InferTyId,
        method: &str,
        method_ty_args: &[GenericArg],
        args: &'a [Expr],
        env: &BTreeMap<String, InferTyId>,
        call_key: ExprKey,
        call_span: Span,
        mode: SelfMatchMode,
        scope_filter: Option<&[TraitId]>,
    ) -> Option<InferTyId> {
        self.bc.sema.sync_trait_impl_index();
        let mut search_groups: Vec<Vec<usize>> = Vec::new();
        if let Some(allowed) = scope_filter {
            let heads_opt = self.cx.heads_for_infer_ty(self.bc.sema, cand);
            let mut specific: Vec<usize> = Vec::new();
            let mut blanket: Vec<usize> = Vec::new();
            for &tid in allowed {
                match heads_opt {
                    Some((h1, h2)) if h1 != super::super::ImplTargetHead::Blanket => {
                        if let Some(b) = self.bc.sema.trait_impls_by_trait_head.get(&(tid, h1)) {
                            specific.extend_from_slice(b);
                        }
                        if let Some(sh) = h2
                            && let Some(b) = self.bc.sema.trait_impls_by_trait_head.get(&(tid, sh))
                        {
                            for &idx in b {
                                if !specific.contains(&idx) {
                                    specific.push(idx);
                                }
                            }
                        }
                        if let Some(b) = self
                            .bc
                            .sema
                            .trait_impls_by_trait_head
                            .get(&(tid, super::super::ImplTargetHead::Unresolved))
                        {
                            for &idx in b {
                                if !specific.contains(&idx) {
                                    specific.push(idx);
                                }
                            }
                        }
                    }
                    Some(_) => {}
                    None => {
                        if let Some(all_for_tid) = self.bc.sema.trait_impls_by_trait.get(&tid) {
                            let bl_bucket = self
                                .bc
                                .sema
                                .trait_impls_by_trait_head
                                .get(&(tid, super::super::ImplTargetHead::Blanket));
                            for &idx in all_for_tid {
                                if bl_bucket.is_none_or(|b| !b.contains(&idx)) {
                                    specific.push(idx);
                                }
                            }
                        }
                    }
                }
                if let Some(b) = self
                    .bc
                    .sema
                    .trait_impls_by_trait_head
                    .get(&(tid, super::super::ImplTargetHead::Blanket))
                {
                    blanket.extend_from_slice(b);
                }
            }
            if !specific.is_empty() {
                search_groups.push(specific);
            }
            if !blanket.is_empty() {
                search_groups.push(blanket);
            }
        } else {
            let (b0, b1, blanket) = self.bc.sema.trait_impl_method_index.get(method)?.clone();
            let mut specific: Vec<usize> = b0;
            specific.extend(b1);
            if !specific.is_empty() {
                search_groups.push(specific);
            }
            if !blanket.is_empty() {
                search_groups.push(blanket);
            }
        }
        let max_matches = if args.is_empty() { 1 } else { 8 };
        let cur_self = self.bc.self_ty.map(|st| self.cx.concrete(st));
        for group in search_groups {
            let mut matching: Vec<(usize, FnDecl, usize)> = Vec::new();
            for ti_idx in group {
                let (imp_mod, block, fdecl, fn_mod) = {
                    let ti = &self.bc.sema.trait_impls[ti_idx];
                    if let Some(allowed) = scope_filter
                        && ti.trait_id.is_none_or(|tid| !allowed.contains(&tid))
                    {
                        continue;
                    }
                    let Some((fdecl, _, fn_mod, _)) =
                        self.bc.sema.lookup_trait_impl_or_default_method(ti, method)
                    else {
                        continue;
                    };
                    (ti.mod_id, alloc::rc::Rc::clone(&ti.block), fdecl, fn_mod)
                };
                if !self_param_ok(&fdecl, mode) {
                    continue;
                }
                let typed_count = fdecl
                    .params
                    .iter()
                    .skip(1)
                    .filter(|p| matches!(p, FnParam::Typed { .. }))
                    .count();
                if typed_count != args.len() {
                    continue;
                }
                let snap = self.cx.snapshot_light();
                let mut subst = InferSubst::default();
                for gp in &block.generics {
                    match gp {
                        GenericParam::Type(tp) => {
                            let v = self
                                .cx
                                .fresh_ty_var_for_param(tp, &block.where_trait_bounds);
                            subst.types.insert(tp.name.clone(), v);
                        }
                        GenericParam::Const(cp) => {
                            subst
                                .consts
                                .insert(cp.name.clone(), self.cx.fresh_const_var());
                        }
                    }
                }
                let imp_self =
                    self.cx
                        .lower_type_expr(self.bc.sema, &block.target, imp_mod, None, &subst);
                let ok = self.cx.unify(self.bc.sema, imp_self, cand).is_ok()
                    && self.cx.check_fn_bounds_match(
                        self.bc.sema,
                        imp_mod,
                        &block,
                        imp_self,
                        &subst,
                    );
                self.cx.rollback_light(snap);
                if ok {
                    matching.push((ti_idx, fdecl, fn_mod));
                    if matching.len() > max_matches {
                        break;
                    }
                }
            }
            let mut prelowered_args: Option<Vec<InferTyId>> = None;
            if matching.len() > 1 && matching.len() <= 8 && !args.is_empty() {
                let lowered: Vec<InferTyId> =
                    args.iter().map(|a| self.lower_value_expr(a, env)).collect();
                self.drain_ready_closures();
                self.cx.solve_obligations(self.bc.sema);
                let mut survivors = Vec::new();
                for (ti_idx, fdecl, fn_mod) in matching {
                    let (imp_mod, block, trait_id_opt, trait_args_ast, is_default) = {
                        let ti = &self.bc.sema.trait_impls[ti_idx];
                        let is_def = !ti.block.items.iter().any(|it| {
                            matches!(&it.kind, ItemKind::Fn(f) if f.name == method && f.body.is_some())
                        });
                        let targs = ti
                            .block
                            .trait_path
                            .as_ref()
                            .map(|(_, a)| a.clone())
                            .unwrap_or_default();
                        (
                            ti.mod_id,
                            alloc::rc::Rc::clone(&ti.block),
                            ti.trait_id,
                            targs,
                            is_def,
                        )
                    };
                    let snap = self.cx.snapshot();
                    let prev_conflict = self.had_conflict;
                    let prev_dc = self.deref_checks.len();
                    let prev_obs = self.cx.obligations.len();
                    self.had_conflict = false;
                    let mut imp_subst = InferSubst::default();
                    for gp in &block.generics {
                        match gp {
                            GenericParam::Type(tp) => {
                                let v = self
                                    .cx
                                    .fresh_ty_var_for_param(tp, &block.where_trait_bounds);
                                imp_subst.types.insert(tp.name.clone(), v);
                            }
                            GenericParam::Const(cp) => {
                                imp_subst
                                    .consts
                                    .insert(cp.name.clone(), self.cx.fresh_const_var());
                            }
                        }
                    }
                    let imp_self = self.cx.lower_type_expr(
                        self.bc.sema,
                        &block.target,
                        imp_mod,
                        None,
                        &imp_subst,
                    );
                    let mut ok = self.cx.unify(self.bc.sema, imp_self, cand).is_ok();
                    if ok {
                        let mut subst = if is_default && let Some(tid) = trait_id_opt {
                            let mut ts = InferSubst::default();
                            let tgens = self.bc.sema.traits[tid.0 as usize].decl.generics.clone();
                            for (idx, gp) in tgens.iter().enumerate() {
                                match gp {
                                    GenericParam::Type(tp) => {
                                        let v = if let Some(GenericArg::Type(ate)) =
                                            trait_args_ast.get(idx)
                                        {
                                            self.cx.lower_type_expr(
                                                self.bc.sema,
                                                ate,
                                                imp_mod,
                                                Some(imp_self),
                                                &imp_subst,
                                            )
                                        } else {
                                            self.cx.fresh_ty_var()
                                        };
                                        ts.types.insert(tp.name.clone(), v);
                                    }
                                    GenericParam::Const(cp) => {
                                        let c = if let Some(GenericArg::Const(ace)) =
                                            trait_args_ast.get(idx)
                                        {
                                            self.cx.lower_const_expr(
                                                self.bc.sema,
                                                ace,
                                                imp_mod,
                                                &imp_subst,
                                            )
                                        } else {
                                            self.cx.fresh_const_var()
                                        };
                                        ts.consts.insert(cp.name.clone(), c);
                                    }
                                }
                            }
                            ts
                        } else {
                            imp_subst.clone()
                        };
                        for (idx, gp) in fdecl.generics.iter().enumerate() {
                            match gp {
                                GenericParam::Type(tp) => {
                                    let v = if let Some(GenericArg::Type(ate)) =
                                        method_ty_args.get(idx)
                                    {
                                        self.cx.lower_type_expr(
                                            self.bc.sema,
                                            ate,
                                            self.bc.mod_id,
                                            cur_self,
                                            &InferSubst::default(),
                                        )
                                    } else {
                                        self.cx.fresh_ty_var()
                                    };
                                    subst.types.insert(tp.name.clone(), v);
                                }
                                GenericParam::Const(cp) => {
                                    let c = if let Some(GenericArg::Const(ace)) =
                                        method_ty_args.get(idx)
                                    {
                                        self.cx.lower_const_expr(
                                            self.bc.sema,
                                            ace,
                                            self.bc.mod_id,
                                            &InferSubst::default(),
                                        )
                                    } else {
                                        self.cx.fresh_const_var()
                                    };
                                    subst.consts.insert(cp.name.clone(), c);
                                }
                            }
                        }
                        self.cx.enqueue_generic_bounds(
                            self.bc.sema,
                            &block.generics,
                            &block.where_trait_bounds,
                            &block.where_assoc_bounds,
                            imp_mod,
                            Some(imp_self),
                            &imp_subst,
                        );
                        self.cx.enqueue_generic_bounds(
                            self.bc.sema,
                            &fdecl.generics,
                            &fdecl.where_trait_bounds,
                            &fdecl.where_assoc_bounds,
                            fn_mod,
                            Some(imp_self),
                            &subst,
                        );
                        let typed_params: Vec<&TypeExpr> = fdecl
                            .params
                            .iter()
                            .skip(1)
                            .filter_map(|p| match p {
                                FnParam::Typed { ty, .. } => Some(ty),
                                FnParam::SelfParam { .. } => None,
                            })
                            .collect();
                        for (&at, pte) in lowered.iter().zip(typed_params.iter()) {
                            let pt = self.cx.lower_type_expr(
                                self.bc.sema,
                                pte,
                                fn_mod,
                                Some(imp_self),
                                &subst,
                            );
                            self.unify_arg_with_param(at, pt);
                        }
                        self.cx.solve_obligations(self.bc.sema);
                        ok = !self.had_conflict
                            && self.cx.check_fn_bounds_match(
                                self.bc.sema,
                                imp_mod,
                                &block,
                                imp_self,
                                &imp_subst,
                            )
                            && self.cx.obligations.len() <= prev_obs;
                    }
                    self.had_conflict = prev_conflict;
                    self.deref_checks.truncate(prev_dc);
                    self.cx.rollback(snap);
                    if ok {
                        survivors.push((ti_idx, fdecl, fn_mod));
                    }
                }
                matching = survivors;
                prelowered_args = Some(lowered);
            }
            if matching.len() == 1 {
                let (ti_idx, fdecl, fn_mod) = matching.pop().unwrap();
                let (imp_mod, imp_block, trait_id_opt, is_default) = {
                    let ti = &self.bc.sema.trait_impls[ti_idx];
                    let is_def = !ti.block.items.iter().any(|it| {
                        matches!(&it.kind, ItemKind::Fn(f) if f.name == method && f.body.is_some())
                    });
                    (
                        ti.mod_id,
                        alloc::rc::Rc::clone(&ti.block),
                        ti.trait_id,
                        is_def,
                    )
                };
                let trait_args_ast: &[GenericArg] = imp_block
                    .trait_path
                    .as_ref()
                    .map(|(_, a)| a.as_slice())
                    .unwrap_or(&[]);
                let mut imp_subst = InferSubst::default();
                for gp in &imp_block.generics {
                    match gp {
                        GenericParam::Type(tp) => {
                            let v = self
                                .cx
                                .fresh_ty_var_for_param(tp, &imp_block.where_trait_bounds);
                            imp_subst.types.insert(tp.name.clone(), v);
                        }
                        GenericParam::Const(cp) => {
                            imp_subst
                                .consts
                                .insert(cp.name.clone(), self.cx.fresh_const_var());
                        }
                    }
                }
                let imp_self = self.cx.lower_type_expr(
                    self.bc.sema,
                    &imp_block.target,
                    imp_mod,
                    None,
                    &imp_subst,
                );
                if self.cx.unify(self.bc.sema, imp_self, cand).is_err() {
                    return None;
                }
                // Default trait methods resolve their parameter/return types in the trait's
                // generic namespace (mapped from the impl's trait arguments), whereas impl
                // methods resolve them in the impl's own generic namespace.
                let mut subst = if is_default && let Some(trait_id) = trait_id_opt {
                    let mut trait_subst = InferSubst {
                        self_trait_id: Some(trait_id),
                        ..Default::default()
                    };
                    let tdecl_generics = self.bc.sema.traits[trait_id.0 as usize]
                        .decl
                        .generics
                        .clone();
                    for (idx, gp) in tdecl_generics.iter().enumerate() {
                        match gp {
                            GenericParam::Type(tp) => {
                                let v = if let Some(GenericArg::Type(ate)) = trait_args_ast.get(idx)
                                {
                                    self.cx.lower_type_expr(
                                        self.bc.sema,
                                        ate,
                                        imp_mod,
                                        Some(imp_self),
                                        &imp_subst,
                                    )
                                } else {
                                    self.cx.fresh_ty_var()
                                };
                                trait_subst.types.insert(tp.name.clone(), v);
                                trait_subst.self_trait_args.push(InferArg::Type(v));
                            }
                            GenericParam::Const(cp) => {
                                let c = if let Some(GenericArg::Const(ace)) =
                                    trait_args_ast.get(idx)
                                {
                                    self.cx
                                        .lower_const_expr(self.bc.sema, ace, imp_mod, &imp_subst)
                                } else {
                                    self.cx.fresh_const_var()
                                };
                                trait_subst.consts.insert(cp.name.clone(), c);
                                trait_subst.self_trait_args.push(InferArg::Const(c));
                            }
                        }
                    }
                    trait_subst
                } else {
                    let mut s = imp_subst.clone();
                    s.self_trait_id = trait_id_opt;
                    if trait_id_opt.is_some() {
                        for ga in trait_args_ast {
                            match ga {
                                GenericArg::Type(ate) => {
                                    let v = self.cx.lower_type_expr(
                                        self.bc.sema,
                                        ate,
                                        imp_mod,
                                        Some(imp_self),
                                        &imp_subst,
                                    );
                                    s.self_trait_args.push(InferArg::Type(v));
                                }
                                GenericArg::Const(ace) => {
                                    let c = self.cx.lower_const_expr(
                                        self.bc.sema,
                                        ace,
                                        imp_mod,
                                        &imp_subst,
                                    );
                                    s.self_trait_args.push(InferArg::Const(c));
                                }
                            }
                        }
                    }
                    s
                };
                for (idx, gp) in fdecl.generics.iter().enumerate() {
                    match gp {
                        GenericParam::Type(tp) => {
                            let v = if let Some(GenericArg::Type(ate)) = method_ty_args.get(idx) {
                                self.cx.lower_type_expr(
                                    self.bc.sema,
                                    ate,
                                    self.bc.mod_id,
                                    cur_self,
                                    &InferSubst::default(),
                                )
                            } else {
                                self.cx.fresh_ty_var()
                            };
                            subst.types.insert(tp.name.clone(), v);
                        }
                        GenericParam::Const(cp) => {
                            let c = if let Some(GenericArg::Const(ace)) = method_ty_args.get(idx) {
                                self.cx.lower_const_expr(
                                    self.bc.sema,
                                    ace,
                                    self.bc.mod_id,
                                    &InferSubst::default(),
                                )
                            } else {
                                self.cx.fresh_const_var()
                            };
                            subst.consts.insert(cp.name.clone(), c);
                        }
                    }
                }
                self.cx.enqueue_generic_bounds(
                    self.bc.sema,
                    &imp_block.generics,
                    &imp_block.where_trait_bounds,
                    &imp_block.where_assoc_bounds,
                    imp_mod,
                    Some(imp_self),
                    &imp_subst,
                );
                self.cx.enqueue_generic_bounds(
                    self.bc.sema,
                    &fdecl.generics,
                    &fdecl.where_trait_bounds,
                    &fdecl.where_assoc_bounds,
                    fn_mod,
                    Some(imp_self),
                    &subst,
                );
                let typed_params: Vec<&TypeExpr> = fdecl
                    .params
                    .iter()
                    .skip(1)
                    .filter_map(|p| match p {
                        FnParam::Typed { ty, .. } => Some(ty),
                        FnParam::SelfParam { .. } => None,
                    })
                    .collect();
                for (idx, (arg_e, pte)) in args.iter().zip(typed_params.iter()).enumerate() {
                    let pt =
                        self.cx
                            .lower_type_expr(self.bc.sema, pte, fn_mod, Some(imp_self), &subst);
                    let at = prelowered_args
                        .as_ref()
                        .and_then(|v| v.get(idx).copied())
                        .unwrap_or_else(|| self.lower_value_expr(arg_e, env));
                    self.unify_arg_with_param(at, pt);
                }
                let ret = match fdecl.ret.as_ref() {
                    Some(rte) => {
                        self.cx
                            .lower_type_expr(self.bc.sema, rte, fn_mod, Some(imp_self), &subst)
                    }
                    None => self.cx.concrete(TY_UNIT),
                };
                let mut merged = imp_subst;
                for (k, v) in subst.types {
                    merged.types.insert(k, v);
                }
                for (k, c) in subst.consts {
                    merged.consts.insert(k, c);
                }
                self.record_subst(call_key, call_span, merged);
                return Some(ret);
            }
            if matching.len() > 1 {
                if matches!(self.cx.node(cand), InferTy::Var(_)) {
                    let unique_tid = {
                        let first_tid = self.bc.sema.trait_impls[matching[0].0].trait_id;
                        if let Some(tid) = first_tid
                            && matching.iter().all(|(idx, _, _)| {
                                self.bc.sema.trait_impls[*idx].trait_id == Some(tid)
                            })
                            && self.bc.sema.traits[tid.0 as usize].decl.generics.is_empty()
                            && scope_filter.is_some_and(|allowed| {
                                allowed
                                    .iter()
                                    .filter(|&&otid| {
                                        self.bc.sema.traits[otid.0 as usize].decl.items.iter().any(
                                            |it| match it {
                                                TraitItem::Fn(fd) if fd.name == method => {
                                                    self_param_ok(fd, mode)
                                                        && fd
                                                            .params
                                                            .iter()
                                                            .skip(1)
                                                            .filter(|p| {
                                                                matches!(p, FnParam::Typed { .. })
                                                            })
                                                            .count()
                                                            == args.len()
                                                }
                                                _ => false,
                                            },
                                        )
                                    })
                                    .count()
                                    == 1
                            })
                        {
                            Some(tid)
                        } else {
                            None
                        }
                    };
                    if let Some(tid) = unique_tid {
                        let (tr_mod, t_fdecl) = {
                            let tr = &self.bc.sema.traits[tid.0 as usize];
                            let fd = tr.decl.items.iter().find_map(|it| match it {
                                TraitItem::Fn(fd) if fd.name == method => Some(fd.clone()),
                                _ => None,
                            });
                            (tr.mod_id, fd)
                        };
                        if let Some(t_fdecl) = t_fdecl {
                            let mut subst = InferSubst {
                                self_trait_id: Some(tid),
                                ..Default::default()
                            };
                            for (idx, gp) in t_fdecl.generics.iter().enumerate() {
                                match gp {
                                    GenericParam::Type(tp) => {
                                        let v = if let Some(GenericArg::Type(ate)) =
                                            method_ty_args.get(idx)
                                        {
                                            self.cx.lower_type_expr(
                                                self.bc.sema,
                                                ate,
                                                self.bc.mod_id,
                                                cur_self,
                                                &InferSubst::default(),
                                            )
                                        } else {
                                            self.cx.fresh_ty_var_for_param(
                                                tp,
                                                &t_fdecl.where_trait_bounds,
                                            )
                                        };
                                        subst.types.insert(tp.name.clone(), v);
                                    }
                                    GenericParam::Const(cp) => {
                                        let c = if let Some(GenericArg::Const(ace)) =
                                            method_ty_args.get(idx)
                                        {
                                            self.cx.lower_const_expr(
                                                self.bc.sema,
                                                ace,
                                                self.bc.mod_id,
                                                &InferSubst::default(),
                                            )
                                        } else {
                                            self.cx.fresh_const_var()
                                        };
                                        subst.consts.insert(cp.name.clone(), c);
                                    }
                                }
                            }
                            self.cx.obligations.push(Obligation::Trait(
                                super::traits::TraitPredicate {
                                    self_ty: cand,
                                    trait_id: tid,
                                    args: Vec::new(),
                                    assoc_eqs: Vec::new(),
                                },
                            ));
                            self.cx.enqueue_generic_bounds(
                                self.bc.sema,
                                &t_fdecl.generics,
                                &t_fdecl.where_trait_bounds,
                                &t_fdecl.where_assoc_bounds,
                                tr_mod,
                                Some(cand),
                                &subst,
                            );
                            let typed_params: Vec<&TypeExpr> = t_fdecl
                                .params
                                .iter()
                                .skip(1)
                                .filter_map(|p| match p {
                                    FnParam::Typed { ty, .. } => Some(ty),
                                    FnParam::SelfParam { .. } => None,
                                })
                                .collect();
                            for (idx, (arg_e, pte)) in
                                args.iter().zip(typed_params.iter()).enumerate()
                            {
                                let pt = self.cx.lower_type_expr(
                                    self.bc.sema,
                                    pte,
                                    tr_mod,
                                    Some(cand),
                                    &subst,
                                );
                                let at = prelowered_args
                                    .as_ref()
                                    .and_then(|v| v.get(idx).copied())
                                    .unwrap_or_else(|| self.lower_value_expr(arg_e, env));
                                self.unify_arg_with_param(at, pt);
                            }
                            let ret = match t_fdecl.ret.as_ref() {
                                Some(rte) => self.cx.lower_type_expr(
                                    self.bc.sema,
                                    rte,
                                    tr_mod,
                                    Some(cand),
                                    &subst,
                                ),
                                None => self.cx.concrete(TY_UNIT),
                            };
                            self.record_subst(call_key, call_span, subst);
                            return Some(ret);
                        }
                    }
                    continue;
                }
                return None;
            }
        }
        None
    }

    pub(super) fn unify_arg_with_param(&mut self, arg_ty: InferTyId, param_ty: InferTyId) {
        let a = self.cx.resolve_shallow(arg_ty);
        if matches!(self.cx.node(a), InferTy::Concrete(ct) if *ct == TY_NEVER) {
            return;
        }
        let p = self.cx.resolve_shallow(param_ty);
        if let InferTy::Opaque {
            bounds,
            fn_sig,
            underlying: None,
        } = self.cx.node(p).clone()
        {
            self.constrain_by_opaque(a, &bounds, fn_sig.as_ref());
            return;
        }
        // Smart-pointer unsizing coercion: `Box<T>` / `Arc<T>` / `Rc<T>` -> `Box<dyn Trait>` etc.
        if let InferTy::Concrete(pct) = *self.cx.node(p)
            && let Some(pinner) = self
                .bc
                .sema
                .box_inner_ty(pct)
                .or_else(|| self.bc.sema.rc_inner_ty(pct))
            && let TypeKind::DynTrait(dt) = self.bc.sema.types.get(pinner).clone()
        {
            if let Some((dps, dret)) = dt.fn_sig {
                let p_canon_gid = self
                    .bc
                    .sema
                    .mono_type_origin
                    .get(&pct)
                    .map(|(g, _)| self.bc.sema.unwrap_generic_type_alias(*g));
                let ainner = match self.cx.node(a).clone() {
                    InferTy::Adt { gid, args } => {
                        let canon = self.bc.sema.unwrap_generic_type_alias(gid);
                        let is_ptr = Some(canon) == p_canon_gid
                            || Some(canon) == self.bc.sema.core_box_gid();
                        if is_ptr && let Some(InferArg::Type(el)) = args.first().copied() {
                            Some(self.cx.resolve_shallow(el))
                        } else {
                            None
                        }
                    }
                    InferTy::Concrete(act) => self
                        .bc
                        .sema
                        .box_inner_ty(act)
                        .or_else(|| self.bc.sema.rc_inner_ty(act))
                        .map(|it| self.cx.concrete(it)),
                    _ => None,
                };
                if let Some(ain) = ainner {
                    let ips: Vec<InferTyId> = dps.iter().map(|&t| self.cx.concrete(t)).collect();
                    let ir = self.cx.concrete(dret);
                    let sig = self.cx.alloc(InferTy::FnSig {
                        params: ips,
                        ret: ir,
                        is_fn_ptr: false,
                    });
                    let _ = self.cx.unify(self.bc.sema, ain, sig);
                }
            }
            return;
        }
        // Unsizing and Deref coercions between reference types (both InferTy::Ref and Concrete(&T)).
        let peel_ref =
            |cx: &mut InferCx, sema: &Sema, id: InferTyId| -> Option<(bool, InferTyId)> {
                match cx.node(id).clone() {
                    InferTy::Ref { mutable, inner } => Some((mutable, cx.resolve_shallow(inner))),
                    InferTy::Concrete(ct) => match *sema.types.get(ct) {
                        TypeKind::Ref { mutable, inner } => Some((mutable, cx.concrete(inner))),
                        _ => None,
                    },
                    _ => None,
                }
            };
        if let (Some((am, ai_res)), Some((pm, pi_res))) = (
            peel_ref(&mut self.cx, self.bc.sema, a),
            peel_ref(&mut self.cx, self.bc.sema, p),
        ) && (am == pm || (am && !pm))
        {
            if let InferTy::Concrete(pct) = *self.cx.node(pi_res)
                && let TypeKind::DynTrait(dt) = self.bc.sema.types.get(pct).clone()
            {
                if let Some((dps, dret)) = dt.fn_sig {
                    let ips: Vec<InferTyId> = dps.iter().map(|&t| self.cx.concrete(t)).collect();
                    let ir = self.cx.concrete(dret);
                    let sig = self.cx.alloc(InferTy::FnSig {
                        params: ips,
                        ret: ir,
                        is_fn_ptr: false,
                    });
                    let _ = self.cx.unify(self.bc.sema, ai_res, sig);
                }
                return;
            }
            // Do not bind a Sized type variable to an unsized target (e.g. `&V0 -> &str`
            // may be a Deref coercion from `&String`, not `V0 = str`), while allowing
            // `?Sized` generic type parameters (e.g. `Dst: ?Sized`) to bind directly.
            if let InferTy::Var(vid) = *self.cx.node(ai_res)
                && self.cx.var_kind(vid) != super::VarKind::MaybeUnsized
                && (matches!(self.cx.node(pi_res), InferTy::Slice(_))
                    || matches!(
                        self.cx.node(pi_res),
                        InferTy::Concrete(pct) if self.bc.sema.types.is_unsized(*pct)
                    ))
            {
                return;
            }
            if let (InferTy::Array { elem: ae, .. }, InferTy::Slice(pe)) =
                (self.cx.node(ai_res).clone(), self.cx.node(pi_res).clone())
            {
                if self.cx.unify(self.bc.sema, ae, pe).is_err() {
                    self.had_conflict = true;
                }
                return;
            }
            if let (InferTy::Adt { gid, args }, InferTy::Slice(pe)) =
                (self.cx.node(ai_res).clone(), self.cx.node(pi_res).clone())
                && Some(self.bc.sema.unwrap_generic_type_alias(gid)) == self.bc.sema.core_vec_gid()
                && let Some(InferArg::Type(ae)) = args.first().copied()
            {
                if self.cx.unify(self.bc.sema, ae, pe).is_err() {
                    self.had_conflict = true;
                }
                return;
            }
            let snap = self.cx.snapshot_light();
            if self.cx.unify(self.bc.sema, ai_res, pi_res).is_ok() {
                return;
            }
            self.cx.rollback_light(snap);
            // Multi-step concrete Deref coercion (e.g. `&NSString -> &NSObject -> &AnyObject`
            // or `&Retained<NSWindow> -> &NSWindow -> &NSResponder -> &NSObject -> &AnyObject`).
            if let (InferTy::Concrete(act), InferTy::Concrete(pct)) =
                (self.cx.node(ai_res).clone(), self.cx.node(pi_res).clone())
            {
                let mut cur = act;
                for _ in 0..6 {
                    let Some(next) = self.step_concrete_deref(cur) else {
                        break;
                    };
                    if let InferTy::Concrete(nct) = *self.cx.node(next) {
                        if nct == pct {
                            return;
                        }
                        if nct == cur {
                            break;
                        }
                        cur = nct;
                    } else {
                        break;
                    }
                }
            }
            if let Some(dtid) = self.bc.sema.core_trait_id("ops", "Deref") {
                self.cx.obligations.push(Obligation::Projection {
                    target: pi_res,
                    self_ty: ai_res,
                    trait_id: Some(dtid),
                    trait_args: Vec::new(),
                    assoc: String::from("Target"),
                });
                self.deref_checks.push((ai_res, pi_res));
                return;
            }
        }
        // Coercions apply element-wise to tuple expressions (e.g. `(u64, &Vec<u8>) -> (u64, &[u8])`).
        let peel_tuple = |cx: &mut InferCx, sema: &Sema, id: InferTyId| -> Option<Vec<InferTyId>> {
            match cx.node(id).clone() {
                InferTy::Tuple(es) => Some(es),
                InferTy::Concrete(ct) => match sema.types.get(ct).clone() {
                    TypeKind::Tuple(tt) => Some(tt.elems.iter().map(|&t| cx.concrete(t)).collect()),
                    _ => None,
                },
                _ => None,
            }
        };
        if let (Some(a_elems), Some(p_elems)) = (
            peel_tuple(&mut self.cx, self.bc.sema, a),
            peel_tuple(&mut self.cx, self.bc.sema, p),
        ) && a_elems.len() == p_elems.len()
        {
            for (ae, pe) in a_elems.into_iter().zip(p_elems) {
                self.unify_arg_with_param(ae, pe);
            }
            return;
        }
        if self.cx.unify(self.bc.sema, a, p).is_err() {
            self.had_conflict = true;
        }
    }
}
