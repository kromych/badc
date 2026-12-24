//! Generic function, method, and associated-function inference and instantiation.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::hir::*;
use crate::rust::sema::generics::*;
use crate::rust::span::Span;
use crate::rust::types::*;

use super::ast_util::{
    expr_has_untyped_num_lit, expr_is_closure_like, is_bare_none_path, is_untyped_int_expr,
    is_untyped_num_lit, replace_self_type_expr, subst_param_assoc_in_type_expr,
    type_expr_has_infer, type_expr_mentions_ident,
};
use super::{BodyChecker, PendingArgHint};

mod assoc_fn;
mod closure_hints;
mod finalize;
mod iter_hints;
mod pass_a;
mod pass_a_hints;
mod pass_b;
mod pass_b_hints;
mod plan_phase;
mod seed_phase;
mod where_bounds;

type ClosureSigHint = (Vec<TypeId>, Option<TypeId>);
type PartialRetHint = (usize, TypeExpr, Option<SubstEnv>);

#[derive(Clone, Copy)]
struct GenericCallCtx<'b> {
    tpl_mod: usize,
    tpl_file: FileId,
    self_ty: Option<TypeId>,
    impl_generics: &'b [GenericParam],
    impl_subst: Option<&'b SubstEnv>,
    eff_impl_subst: Option<&'b SubstEnv>,
    decl: &'b FnDecl,
    attrs: &'b [Attr],
    explicit_ty_args: &'b [GenericArg],
    args: &'b [Expr],
    expected: Option<TypeId>,
    span: Span,
    param_tes: &'b [TypeExpr],
}

struct GenericCallState {
    inf_types: BTreeMap<String, TypeId>,
    inf_consts: BTreeMap<String, (i128, TypeId)>,
    pre_exp_inf_keys: Vec<String>,
    try_ok_is_nested_result_closure: bool,
    checked_args: Vec<Option<HirExpr>>,
    defer_to_b: Vec<bool>,
    defer_phase2: Vec<bool>,
    outer_rfo: Option<TypeId>,
    outer_try_ok: Option<TypeId>,
    pending_arg0: Option<PendingArgHint>,
}

struct PassBArgHints {
    exp_hint: Option<TypeId>,
    csig: Option<ClosureSigHint>,
    partial_ret: Option<PartialRetHint>,
}

fn is_trait_bound_arg_param(decl: &FnDecl, pte: &TypeExpr) -> bool {
    let inner = match &pte.kind {
        TypeExprKind::Ref { inner, .. } => inner.as_ref(),
        _ => pte,
    };
    let TypeExprKind::Path { segs, args: pa } = &inner.kind else {
        return false;
    };
    if segs.len() != 1 || !pa.is_empty() {
        return false;
    }
    let pn = &segs[0];
    decl.generics.iter().any(|gp| {
        matches!(
            gp,
            GenericParam::Type(__tp)
                if { let TypeGenericParam { name, trait_bound_args, .. } = __tp.as_ref(); name == pn && !trait_bound_args.is_empty() })
    }) || decl.where_trait_bounds.iter().any(|(lhs, _, ta)| {
        !ta.is_empty()
            && matches!(
                &lhs.kind,
                TypeExprKind::Path { segs: ls, args: la }
                    if ls.len() == 1 && la.is_empty() && &ls[0] == pn
            )
    })
}

fn is_empty_arr(ex: &Expr) -> bool {
    let inner = match &ex.kind {
        ExprKind::Unary {
            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
            expr,
        } => expr.as_ref(),
        _ => ex,
    };
    let base = match &inner.kind {
        ExprKind::Index { base, index } if matches!(index.kind, ExprKind::Range { .. }) => {
            base.as_ref()
        }
        _ => inner,
    };
    matches!(&base.kind, ExprKind::Array(es) if es.is_empty())
}

impl<'a> BodyChecker<'a> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn unsized_slice_field_hint(
        &mut self,
        field_ty: &TypeExpr,
        gid: GenericTypeId,
        generics: &[GenericParam],
        tpl_mod: usize,
        expected: Option<TypeId>,
        inf_types: &BTreeMap<String, TypeId>,
        inf_consts: &BTreeMap<String, (i128, TypeId)>,
    ) -> Option<TypeId> {
        let exp = expected?;
        let (og, margs) = self.sema.mono_type_origin.get(&exp)?;
        if *og != gid {
            return None;
        }
        let mut exp_types = inf_types.clone();
        for (gp, ma) in generics.iter().zip(margs.iter()) {
            if let (GenericParam::Type(__tp), MonoArg::Type(tid)) = (gp, ma)
                && let TypeGenericParam { name, .. } = __tp.as_ref()
            {
                exp_types.entry(name.clone()).or_insert(*tid);
            }
        }
        self.try_resolve_under(field_ty, tpl_mod, None, None, &exp_types, inf_consts)
            .filter(|&t| matches!(self.sema.types.get(t), TypeKind::Slice(_)))
    }

    pub(super) fn seed_from_expected_generic(
        &mut self,
        gid: GenericTypeId,
        generics: &[GenericParam],
        expected: Option<TypeId>,
        inf_types: &mut BTreeMap<String, TypeId>,
        inf_consts: &mut BTreeMap<String, (i128, TypeId)>,
        tpl_mod: usize,
    ) {
        let Some(exp) = expected else {
            if let Some((mut pr_mod, mut pr_te, pr_subst)) = self.partial_rpit_ret.clone() {
                fn subst_alias_te(
                    te: &TypeExpr,
                    params: &[GenericParam],
                    args: &[GenericArg],
                ) -> TypeExpr {
                    match &te.kind {
                        TypeExprKind::Path { segs, args: pargs }
                            if segs.len() == 1 && pargs.is_empty() =>
                        {
                            if let Some(pos) = params.iter().position(|gp| {
                                matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == &segs[0] })
                            }) {
                                if let Some(GenericArg::Type(ate)) = args.get(pos) {
                                    return ate.clone();
                                }
                                if let GenericParam::Type(__tp) = &params[pos] && let TypeGenericParam {
                                    default: Some(def_te),
                                    ..
                                } = __tp.as_ref()
                                {
                                    return def_te.clone();
                                }
                                return TypeExpr {
                                    kind: TypeExprKind::Infer,
                                    span: te.span,
                                };
                            }
                            te.clone()
                        }
                        TypeExprKind::Path { segs, args: pargs } if !pargs.is_empty() => {
                            let new_args = pargs
                                .iter()
                                .map(|ga| match ga {
                                    GenericArg::Type(t) => {
                                        GenericArg::Type(subst_alias_te(t, params, args))
                                    }
                                    other => other.clone(),
                                })
                                .collect();
                            TypeExpr {
                                kind: TypeExprKind::Path {
                                    segs: segs.clone(),
                                    args: new_args,
                                },
                                span: te.span,
                            }
                        }
                        _ => te.clone(),
                    }
                }
                let saved_stack = if let Some(sub) = pr_subst {
                    let s = core::mem::take(&mut self.sema.subst_stack);
                    self.sema.subst_stack.push(sub);
                    Some(s)
                } else {
                    None
                };
                let mut cur_saved_alias_stack: Option<Vec<SubstEnv>> = None;
                for _ in 0..4 {
                    let TypeExprKind::Path { segs, args } = &pr_te.kind else {
                        break;
                    };
                    let Some(resolved_gid) = self.sema.resolve_generic_type_path(segs, pr_mod)
                    else {
                        break;
                    };
                    if resolved_gid == gid {
                        for (gp, ga) in generics.iter().zip(args.iter()) {
                            if let (GenericParam::Type(__tp), GenericArg::Type(te)) = (gp, ga)
                                && let TypeGenericParam { name, .. } = __tp.as_ref()
                                && !type_expr_has_infer(te)
                                && !inf_types.contains_key(name)
                                && let Ok(tid) = self.sema.resolve_type(te, pr_mod, self.self_ty)
                            {
                                inf_types.insert(name.clone(), tid);
                            }
                        }
                        break;
                    }
                    let tpl = self.sema.generic_types[resolved_gid.0 as usize].clone();
                    if let crate::rust::sema::generics::GenericTypeKind::Alias(ref aliased) =
                        tpl.kind
                    {
                        let expanded = subst_alias_te(aliased, &tpl.generics, args);
                        if saved_stack.is_none() && cur_saved_alias_stack.is_none() {
                            cur_saved_alias_stack =
                                Some(core::mem::take(&mut self.sema.subst_stack));
                        }
                        pr_mod = tpl.mod_id;
                        pr_te = expanded;
                        continue;
                    }
                    break;
                }
                if let Some(s) = cur_saved_alias_stack {
                    self.sema.subst_stack = s;
                }
                if let Some(s) = saved_stack {
                    self.sema.subst_stack = s;
                }
            }
            if let Some(pt_ty) = self.provisional_try_ret
                && let Some((og, margs)) = self.sema.mono_type_origin.get(&pt_ty).cloned()
                && og == gid
            {
                if Some(gid) == self.sema.core_result_gid() {
                    if let (Some(GenericParam::Type(__tp)), Some(MonoArg::Type(err_ty))) =
                        (generics.get(1), margs.get(1))
                        && let TypeGenericParam { name, .. } = __tp.as_ref()
                    {
                        inf_types.entry(name.clone()).or_insert(*err_ty);
                    }
                } else if generics.len() == 2 && margs.len() == 2 {
                    for (gp, ma) in generics.iter().zip(margs.iter()) {
                        if let (GenericParam::Type(__tp), MonoArg::Type(tid)) = (gp, ma)
                            && let TypeGenericParam { name, .. } = __tp.as_ref()
                            && *tid != TY_UNIT
                        {
                            inf_types.entry(name.clone()).or_insert(*tid);
                        }
                    }
                }
            }
            if let Some(ok_ty) = self.provisional_result_ok
                && Some(gid) == self.sema.core_result_gid()
                && let Some(GenericParam::Type(__tp)) = generics.first()
                && let TypeGenericParam { name, .. } = __tp.as_ref()
            {
                inf_types.entry(name.clone()).or_insert(ok_ty);
            }
            if let Some(err_ty) = self.provisional_result_err
                && Some(gid) == self.sema.core_result_gid()
                && let Some(GenericParam::Type(__tp)) = generics.get(1)
                && let TypeGenericParam { name, .. } = __tp.as_ref()
            {
                inf_types.entry(name.clone()).or_insert(err_ty);
            }
            return;
        };
        let Some((og, margs)) = self.sema.mono_type_origin.get(&exp).cloned() else {
            return;
        };
        if og != gid {
            return;
        }
        for (gp, ma) in generics.iter().zip(margs.iter()) {
            match (gp, ma) {
                (GenericParam::Type(__tp), MonoArg::Type(tid))
                    if let TypeGenericParam { name, .. } = __tp.as_ref()
                        && !(self.sema.types.is_unsized(exp)
                            && self.sema.types.is_unsized(*tid)) =>
                {
                    inf_types.entry(name.clone()).or_insert(*tid);
                }
                (GenericParam::Const(__cp), MonoArg::Const(val))
                    if let ConstGenericParam { name, ty, .. } = __cp.as_ref()
                        && !inf_consts.contains_key(name) =>
                {
                    let cty = self
                        .sema
                        .resolve_type(ty, tpl_mod, None)
                        .unwrap_or(TY_USIZE);
                    inf_consts.insert(name.clone(), (*val, cty));
                }
                _ => {}
            }
        }
    }

    pub(super) fn bind_explicit_generic_args(
        &mut self,
        generics: &[GenericParam],
        explicit: &[GenericArg],
        inf_types: &mut BTreeMap<String, TypeId>,
        inf_consts: &mut BTreeMap<String, (i128, TypeId)>,
        tpl_mod: usize,
        span: Span,
    ) -> Result<(), RustError> {
        if explicit.len() > generics.len() {
            return Err(RustError::new(
                Phase::Sema,
                span,
                format!(
                    "expected at most {} generic argument(s), found {}",
                    generics.len(),
                    explicit.len()
                ),
            ));
        }
        for (gp, arg) in generics.iter().zip(explicit.iter()) {
            match gp {
                GenericParam::Type(__tp) => {
                    let TypeGenericParam { name, .. } = __tp.as_ref();
                    if let GenericArg::Type(te) = arg
                        && type_expr_has_infer(te)
                    {
                        continue;
                    }
                    let tid =
                        self.sema
                            .eval_generic_type_arg(arg, self.mod_id, self.self_ty, span)?;
                    inf_types.insert(name.clone(), tid);
                }
                GenericParam::Const(__cp) => {
                    let ConstGenericParam { name, ty, .. } = __cp.as_ref();
                    if matches!(
                        arg,
                        GenericArg::Type(TypeExpr {
                            kind: TypeExprKind::Infer,
                            ..
                        })
                    ) {
                        continue;
                    }
                    let cty = self.sema.resolve_type(ty, tpl_mod, None)?;
                    let val = self.sema.eval_generic_const_arg(
                        arg,
                        cty,
                        self.mod_id,
                        self.self_ty,
                        span,
                    )?;
                    inf_consts.insert(name.clone(), (val, cty));
                }
            }
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn check_generic_arg_expr(
        &mut self,
        arg: &Expr,
        pte: &TypeExpr,
        hint: Option<TypeId>,
        tpl_mod: usize,
        tpl_self: Option<TypeId>,
        base_subst: Option<&SubstEnv>,
        inf_types: &BTreeMap<String, TypeId>,
        inf_consts: &BTreeMap<String, (i128, TypeId)>,
    ) -> Result<HirExpr, RustError> {
        if hint.is_none() {
            match (&pte.kind, &arg.kind) {
                (
                    TypeExprKind::Ref { inner: arr_te, .. },
                    ExprKind::Unary {
                        op: op @ (UnaryOp::AddrOf | UnaryOp::AddrOfMut),
                        expr: inner_a,
                    },
                ) if matches!(arr_te.kind, TypeExprKind::Array(..)) => {
                    if let TypeExprKind::Array(el_te, _) = &arr_te.kind
                        && let Some(el_ty) = self.try_resolve_under(
                            el_te, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                        )
                    {
                        let slice_hint = self.sema.types.intern_slice(el_ty);
                        let hi = self.check_expr(inner_a, Some(slice_hint))?;
                        let ref_ty = self.sema.types.intern_ref(*op == UnaryOp::AddrOfMut, hi.ty);
                        return Ok(HirExpr {
                            kind: HirExprKind::Unary {
                                op: *op,
                                expr: Box::new(hi),
                            },
                            ty: ref_ty,
                            span: arg.span,
                        });
                    }
                }
                (TypeExprKind::Array(el_te, _), _) => {
                    if let Some(el_ty) = self.try_resolve_under(
                        el_te, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                    ) {
                        let slice_hint = self.sema.types.intern_slice(el_ty);
                        return self.check_expr(arg, Some(slice_hint));
                    }
                }
                (
                    TypeExprKind::Path { segs, args: pargs },
                    ExprKind::MethodCall(__mc),
                ) if let MethodCallExpr {
                        receiver,
                        method,
                        ty_args,
                        args: margs,
                        ..
                    } = __mc.as_ref() && method == "collect"
                    && ty_args.is_empty()
                    && margs.is_empty()
                    && pargs.len() == 1
                    && let Some(raw_gid) = self.sema.resolve_generic_type_path(segs, tpl_mod)
                    && let gid = self.unwrap_generic_type_alias(raw_gid)
                    && self.sema.generic_types[gid.0 as usize]
                        .generics
                        .iter()
                        .filter(|g| matches!(g, GenericParam::Type(__tp) if matches!(__tp.as_ref(), TypeGenericParam { default: None, .. })))
                        .count()
                        == 1 =>
                {
                    let hrecv = self.check_expr(receiver, None)?;
                    let coll_hint = self
                        .sema
                        .core_trait_id("iter", "Iterator")
                        .and_then(|it_tid| {
                            self.sema.resolve_assoc_type(hrecv.ty, Some(it_tid), "Item")
                        })
                        .and_then(|item_ty| {
                            self.sema
                                .instantiate_generic_type_mono(
                                    gid,
                                    vec![MonoArg::Type(item_ty)],
                                    arg.span,
                                )
                                .ok()
                        });
                    return self.check_method_call_on_hir(
                        hrecv,
                        receiver.span,
                        method,
                        ty_args,
                        margs,
                        coll_hint,
                        arg.span,
                        0,
                    );
                }
                (
                    TypeExprKind::Path { args: pargs, .. },
                    ExprKind::MethodCall(__mc),
                ) if let MethodCallExpr {
                        method,
                        ty_args,
                        args: margs,
                        ..
                    } = __mc.as_ref() && method == "into"
                    && ty_args.is_empty()
                    && margs.is_empty()
                    && !pargs.is_empty() =>
                {
                    let saved_ep = self.expected_partial_ty.replace((
                        tpl_mod,
                        pte.clone(),
                        base_subst.cloned(),
                    ));
                    let res = self.check_expr(arg, None);
                    self.expected_partial_ty = saved_ep;
                    return res;
                }
                (
                    TypeExprKind::Path { segs, args: pargs },
                    ExprKind::MethodCall(__mc),
                ) if let MethodCallExpr {
                        receiver,
                        method,
                        ty_args,
                        args: margs,
                        ..
                    } = __mc.as_ref() && method == "into"
                    && ty_args.is_empty()
                    && margs.is_empty()
                    && !pargs.is_empty()
                    && let Some(raw_gid) = self.sema.resolve_generic_type_path(segs, tpl_mod) =>
                {
                    let eff_gid = self.unwrap_generic_type_alias(raw_gid);
                    let hrecv = self.check_expr(receiver, None)?;
                    let into_hint = if self
                        .sema
                        .mono_type_origin
                        .get(&hrecv.ty)
                        .is_some_and(|(og, _)| *og == eff_gid)
                    {
                        Some(hrecv.ty)
                    } else if let Some(from_tid) = self.sema.core_trait_id("convert", "From") {
                        self.sema.sync_trait_impl_index();
                        let idxs = self
                            .sema
                            .trait_impls_by_trait
                            .get(&from_tid)
                            .cloned()
                            .unwrap_or_default();
                        let mut uniq: Option<TypeId> = None;
                        let mut multi = false;
                        for ti_idx in idxs {
                            let imp = &self.sema.trait_impls[ti_idx];
                            let imp_mod = imp.mod_id;
                            let target_te = imp.block.target.clone();
                            let target_matches = match &target_te.kind {
                                TypeExprKind::Path { segs: tsegs, .. } => self
                                    .sema
                                    .resolve_generic_type_path(tsegs, imp_mod)
                                    .is_some_and(|g| self.unwrap_generic_type_alias(g) == eff_gid),
                                _ => false,
                            };
                            if !target_matches {
                                continue;
                            }
                            let Some(GenericArg::Type(src_te)) = imp
                                .block
                                .trait_path
                                .as_ref()
                                .and_then(|(_, ta)| ta.first())
                                .cloned()
                            else {
                                continue;
                            };
                            let imp_gens = imp.block.generics.clone();
                            let mut fi_t = BTreeMap::new();
                            let mut fi_c = BTreeMap::new();
                            self.sema.unify_type_expr(
                                &src_te, hrecv.ty, &imp_gens, &mut fi_t, &mut fi_c, imp_mod, None,
                            );
                            if let Some(cand_tgt) = self
                                .try_resolve_under(&target_te, imp_mod, None, None, &fi_t, &fi_c)
                            {
                                if uniq.is_some_and(|u| u != cand_tgt) {
                                    multi = true;
                                    break;
                                }
                                uniq = Some(cand_tgt);
                            }
                        }
                        if !multi { uniq } else { None }
                    } else {
                        None
                    };
                    return self.check_method_call_on_hir(
                        hrecv,
                        receiver.span,
                        method,
                        ty_args,
                        margs,
                        into_hint,
                        arg.span,
                        0,
                    );
                }
                _ => {}
            }
        }
        if hint.is_none()
            && self.expected_partial_ty.is_none()
            && !matches!(
                &pte.kind,
                TypeExprKind::Path { segs, args } if segs.len() == 1 && args.is_empty()
            )
            && !matches!(
                &pte.kind,
                TypeExprKind::ImplTrait(_) | TypeExprKind::ImplFn(_) | TypeExprKind::Infer
            )
        {
            let mut psub = base_subst.cloned().unwrap_or_default();
            for (k, &v) in inf_types {
                psub.types.insert(k.clone(), v);
            }
            for (k, &v) in inf_consts {
                psub.consts.insert(k.clone(), v);
            }
            let prev = self
                .expected_partial_ty
                .replace((tpl_mod, pte.clone(), Some(psub)));
            let res = self.check_expr(arg, None);
            self.expected_partial_ty = prev;
            return res;
        }
        self.check_expr(arg, hint)
    }

    #[allow(clippy::too_many_arguments)]
    fn infer_dyn_wrapper_arg_hint(&mut self, arg: &Expr, dst_ty: TypeId) -> Option<TypeId> {
        // Peel single-arg wrapper constructors like `NoDrop::new(inner)` against `NoDrop<dst_sub>`.
        if let ExprKind::Call { callee, args } = &arg.kind
            && args.len() == 1
            && let ExprKind::Path { segs, args: __pa } = &callee.kind
            && segs.len() >= 2
            && segs.last().map(String::as_str) == Some("new")
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
            && let Some(gid) = self
                .sema
                .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
            && let Some((dst_gid, dst_margs)) = self.sema.mono_type_origin.get(&dst_ty).cloned()
            && dst_gid == gid
            && dst_margs.len() == 1
            && let MonoArg::Type(dst_sub) = dst_margs[0]
            && let Some(inner_hint) = self.infer_dyn_wrapper_arg_hint(&args[0], dst_sub)
        {
            return self
                .sema
                .instantiate_generic_type_mono(gid, vec![MonoArg::Type(inner_hint)], arg.span)
                .ok();
        }
        // `iter::empty()` / `future::pending()` / `future::ready(..)` coerced into `dyn Trait`.
        let leaf = self.sema.types.peel_single_field_wrappers(dst_ty);
        if let TypeKind::DynTrait(dt) = self.sema.types.get(leaf).clone()
            && let ExprKind::Call { callee, args } = &arg.kind
            && let ExprKind::Path { segs, args: __pa } = &callee.kind
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
        {
            let last = segs.last().map(String::as_str);
            if args.is_empty()
                && last == Some("empty")
                && let Some(&(_, item_ty)) = dt.assoc_bindings.iter().find(|(n, _)| n == "Item")
                && let Some(empty_gid) = self.sema.resolve_generic_type_path(
                    &[
                        String::new(),
                        String::from("core"),
                        String::from("iter"),
                        String::from("Empty"),
                    ],
                    self.mod_id,
                )
            {
                return self
                    .sema
                    .instantiate_generic_type_mono(
                        empty_gid,
                        vec![MonoArg::Type(item_ty)],
                        arg.span,
                    )
                    .ok();
            }
            if let Some(&(_, out_ty)) = dt.assoc_bindings.iter().find(|(n, _)| n == "Output") {
                let fut_struct = match (last, args.len()) {
                    (Some("pending"), 0) => Some("Pending"),
                    (Some("ready"), 1) => Some("Ready"),
                    _ => None,
                };
                if let Some(sname) = fut_struct
                    && let Some(fgid) = self.sema.resolve_generic_type_path(
                        &[
                            String::new(),
                            String::from("core"),
                            String::from("future"),
                            String::from(sname),
                        ],
                        self.mod_id,
                    )
                {
                    return self
                        .sema
                        .instantiate_generic_type_mono(fgid, vec![MonoArg::Type(out_ty)], arg.span)
                        .ok();
                }
            }
        }
        None
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn infer_range_from_range_bounds_bound(
        &mut self,
        arg: &Expr,
        pte: &TypeExpr,
        generics: &[GenericParam],
        tpl_mod: usize,
        tpl_self: Option<TypeId>,
        base_subst: Option<&SubstEnv>,
        inf_types: &BTreeMap<String, TypeId>,
        inf_consts: &BTreeMap<String, (i128, TypeId)>,
    ) -> Option<TypeId> {
        let is_bound_tuple = if let ExprKind::Tuple(es) = &arg.kind
            && es.len() == 2
        {
            let is_bound_expr = |e: &Expr| -> bool {
                match &e.kind {
                    ExprKind::Call { callee, args } if args.len() == 1 => {
                        matches!(
                            &callee.kind,
                            ExprKind::Path { segs, args: __pa } if __pa.parent_ty_args().is_empty()
                                && __pa.ty_args().is_empty()
                                && matches!(
                                    segs.last().map(String::as_str),
                                    Some("Included" | "Excluded")
                                )
                        )
                    }
                    ExprKind::Path { segs, args: __pa } => {
                        let parent_ty_args = __pa.parent_ty_args();
                        let ty_args = __pa.ty_args();
                        parent_ty_args.is_empty()
                            && ty_args.is_empty()
                            && segs.last().map(String::as_str) == Some("Unbounded")
                    }
                    _ => false,
                }
            };
            is_bound_expr(&es[0]) && is_bound_expr(&es[1])
        } else {
            false
        };
        if is_bound_tuple {
            let TypeExprKind::Path { segs, args } = &pte.kind else {
                return None;
            };
            if segs.len() != 1 || !args.is_empty() {
                return None;
            }
            let pname = &segs[0];
            let bgid = self.sema.resolve_generic_type_path(
                &[
                    String::new(),
                    String::from("core"),
                    String::from("ops"),
                    String::from("Bound"),
                ],
                self.mod_id,
            )?;
            for gp in generics {
                if let GenericParam::Type(__tp) = gp
                    && let TypeGenericParam {
                        name,
                        trait_bound_args,
                        ..
                    } = __tp.as_ref()
                    && name == pname
                {
                    for (tpath, targs) in trait_bound_args {
                        if matches!(
                            tpath.last().map(String::as_str),
                            Some("RangeBounds" | "SampleRange")
                        ) && let Some(GenericArg::Type(idx_te)) = targs.first()
                            && let Some(idx_ty) = self.try_resolve_under(
                                idx_te, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                            )
                        {
                            let bound_arg = if self.sema.types.is_unsized(idx_ty) {
                                self.sema.types.intern_ref(false, idx_ty)
                            } else {
                                idx_ty
                            };
                            if let Ok(bty) = self.sema.instantiate_generic_type_mono(
                                bgid,
                                vec![MonoArg::Type(bound_arg)],
                                arg.span,
                            ) {
                                return Some(self.sema.types.intern_tuple(vec![bty, bty]));
                            }
                        }
                    }
                }
            }
            return None;
        }
        let ExprKind::Range {
            start,
            end,
            inclusive,
        } = &arg.kind
        else {
            return None;
        };
        let range_name = match (start.is_some(), end.is_some(), *inclusive) {
            (true, true, false) => "Range",
            (true, true, true) => "RangeInclusive",
            (true, false, false) => "RangeFrom",
            (false, true, false) => "RangeTo",
            (false, true, true) => "RangeToInclusive",
            (false, false, false) => return None,
            _ => return None,
        };
        let TypeExprKind::Path { segs, args } = &pte.kind else {
            return None;
        };
        if segs.len() != 1 || !args.is_empty() {
            return None;
        }
        let pname = &segs[0];
        let rgid = self.sema.resolve_generic_type_path(
            &[
                String::new(),
                String::from("core"),
                String::from("ops"),
                String::from(range_name),
            ],
            self.mod_id,
        )?;
        for gp in generics {
            if let GenericParam::Type(__tp) = gp
                && let TypeGenericParam {
                    name,
                    trait_bounds,
                    trait_bound_args,
                    ..
                } = __tp.as_ref()
                && name == pname
            {
                for (tpath, targs) in trait_bound_args {
                    if matches!(
                        tpath.last().map(String::as_str),
                        Some("RangeBounds" | "SampleRange")
                    ) && let Some(GenericArg::Type(idx_te)) = targs.first()
                        && let Some(idx_ty) = self.try_resolve_under(
                            idx_te, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                        )
                    {
                        return self
                            .sema
                            .instantiate_generic_type_mono(
                                rgid,
                                vec![MonoArg::Type(idx_ty)],
                                arg.span,
                            )
                            .ok();
                    }
                }
                let untyped_endpoints = start.as_deref().is_none_or(is_untyped_int_expr)
                    && end.as_deref().is_none_or(is_untyped_int_expr);
                if untyped_endpoints
                    && !trait_bounds.is_empty()
                    && let Ok(range_i32) = self.sema.instantiate_generic_type_mono(
                        rgid,
                        vec![MonoArg::Type(TY_I32)],
                        arg.span,
                    )
                    && let Ok(range_usize) = self.sema.instantiate_generic_type_mono(
                        rgid,
                        vec![MonoArg::Type(TY_USIZE)],
                        arg.span,
                    )
                {
                    for bpath in trait_bounds {
                        let Some(btid) = self.sema.resolve_trait_path(bpath, tpl_mod) else {
                            continue;
                        };
                        let mut btargs = Vec::new();
                        if let Some((_, gargs)) =
                            trait_bound_args.iter().find(|(tp, _)| tp == bpath)
                        {
                            for ga in gargs {
                                if let GenericArg::Type(te) = ga
                                    && let Some(t) = self.try_resolve_under(
                                        te, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                                    )
                                {
                                    btargs.push(t);
                                }
                            }
                        }
                        if !self
                            .sema
                            .type_implements_trait_with_args(range_i32, btid, &btargs)
                            && self
                                .sema
                                .type_implements_trait_with_args(range_usize, btid, &btargs)
                        {
                            return Some(range_usize);
                        }
                    }
                }
            }
        }
        None
    }

    pub(in crate::rust::sema) fn expand_type_alias_for_unify(
        &mut self,
        mut cur_mod: usize,
        mut cur_te: TypeExpr,
    ) -> (usize, TypeExpr) {
        fn subst_te(te: &TypeExpr, map: &BTreeMap<String, TypeExpr>) -> TypeExpr {
            let kind = match &te.kind {
                TypeExprKind::Path { segs, args } => {
                    if segs.len() == 1
                        && args.is_empty()
                        && let Some(rep) = map.get(&segs[0])
                    {
                        return rep.clone();
                    }
                    let new_args = args
                        .iter()
                        .map(|a| match a {
                            GenericArg::Type(t) => GenericArg::Type(subst_te(t, map)),
                            GenericArg::Const(e) => GenericArg::Const(e.clone()),
                        })
                        .collect();
                    TypeExprKind::Path {
                        segs: segs.clone(),
                        args: new_args,
                    }
                }
                TypeExprKind::Tuple(es) => {
                    TypeExprKind::Tuple(es.iter().map(|e| subst_te(e, map)).collect())
                }
                TypeExprKind::Ref { mutable, inner } => TypeExprKind::Ref {
                    mutable: *mutable,
                    inner: Box::new(subst_te(inner, map)),
                },
                TypeExprKind::Ptr { mutable, inner } => TypeExprKind::Ptr {
                    mutable: *mutable,
                    inner: Box::new(subst_te(inner, map)),
                },
                TypeExprKind::Slice(inner) => TypeExprKind::Slice(Box::new(subst_te(inner, map))),
                TypeExprKind::Array(el, len) => {
                    TypeExprKind::Array(Box::new(subst_te(el, map)), len.clone())
                }
                other => other.clone(),
            };
            TypeExpr {
                kind,
                span: te.span,
            }
        }
        for _ in 0..4 {
            let TypeExprKind::Path { segs, args } = &cur_te.kind else {
                break;
            };
            let Some(gid) = self.sema.resolve_generic_type_path(segs, cur_mod) else {
                break;
            };
            let tpl = self.sema.generic_types[gid.0 as usize].clone();
            let crate::rust::sema::generics::GenericTypeKind::Alias(ref aliased) = tpl.kind else {
                break;
            };
            let mut map = BTreeMap::new();
            for (gp, ga) in tpl.generics.iter().zip(args.iter()) {
                if let (GenericParam::Type(__tp), GenericArg::Type(ate)) = (gp, ga)
                    && let TypeGenericParam { name, .. } = __tp.as_ref()
                {
                    map.insert(name.clone(), ate.clone());
                }
            }
            for gp in tpl.generics.iter().skip(args.len()) {
                if let GenericParam::Type(__tp) = gp
                    && let TypeGenericParam {
                        name,
                        default: Some(def_te),
                        ..
                    } = __tp.as_ref()
                {
                    let resolved_def = subst_te(def_te, &map);
                    map.insert(name.clone(), resolved_def);
                }
            }
            cur_mod = tpl.mod_id;
            cur_te = subst_te(aliased, &map);
        }
        (cur_mod, cur_te)
    }

    pub(super) fn try_resolve_under(
        &mut self,
        te: &TypeExpr,
        tpl_mod: usize,
        tpl_self: Option<TypeId>,
        base_subst: Option<&SubstEnv>,
        inf_types: &BTreeMap<String, TypeId>,
        inf_consts: &BTreeMap<String, (i128, TypeId)>,
    ) -> Option<TypeId> {
        let mut subst = base_subst.cloned().unwrap_or_default();
        for (k, &v) in inf_types {
            subst.types.insert(k.clone(), v);
        }
        for (k, &v) in inf_consts {
            subst.consts.insert(k.clone(), v);
        }
        let saved = core::mem::take(&mut self.sema.subst_stack);
        self.sema.subst_stack.push(subst);
        let res = self.sema.resolve_type(te, tpl_mod, tpl_self).ok();
        self.sema.subst_stack = saved;
        res
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_resolve_under_with_generics(
        &mut self,
        te: &TypeExpr,
        generics: &[GenericParam],
        tpl_mod: usize,
        tpl_self: Option<TypeId>,
        base_subst: Option<&SubstEnv>,
        inf_types: &BTreeMap<String, TypeId>,
        inf_consts: &BTreeMap<String, (i128, TypeId)>,
    ) -> Option<TypeId> {
        fn te_has_bound_assoc(te: &TypeExpr, inf: &BTreeMap<String, TypeId>) -> bool {
            match &te.kind {
                TypeExprKind::Path { segs, args } => {
                    (segs.len() >= 2 && inf.contains_key(&segs[0]))
                        || args.iter().any(
                            |ga| matches!(ga, GenericArg::Type(t) if te_has_bound_assoc(t, inf)),
                        )
                }
                TypeExprKind::Ref { inner, .. }
                | TypeExprKind::Ptr { inner, .. }
                | TypeExprKind::Slice(inner)
                | TypeExprKind::Array(inner, _) => te_has_bound_assoc(inner, inf),
                TypeExprKind::Tuple(es) => es.iter().any(|e| te_has_bound_assoc(e, inf)),
                TypeExprKind::Qualified(_) => true,
                _ => false,
            }
        }
        if generics.iter().any(|gp| match gp {
            GenericParam::Type(__tp) => {
                let TypeGenericParam { name, .. } = __tp.as_ref();
                !inf_types.contains_key(name)
                    && !base_subst.is_some_and(|s| s.types.contains_key(name))
                    && super::ast_util::type_expr_mentions_ident(te, name)
            }
            GenericParam::Const(__cp) => {
                let ConstGenericParam { name, .. } = __cp.as_ref();
                !inf_consts.contains_key(name)
                    && !base_subst.is_some_and(|s| s.consts.contains_key(name))
                    && super::ast_util::type_expr_mentions_ident(te, name)
            }
        }) {
            return None;
        }
        let mut subst = base_subst.cloned().unwrap_or_default();
        for (k, &v) in inf_types {
            subst.types.insert(k.clone(), v);
        }
        for (k, &v) in inf_consts {
            subst.consts.insert(k.clone(), v);
        }
        if !generics.is_empty() && te_has_bound_assoc(te, inf_types) {
            self.sema
                .bind_generic_trait_bound_args(generics, tpl_mod, tpl_self, &mut subst);
        }
        let saved = core::mem::take(&mut self.sema.subst_stack);
        self.sema.subst_stack.push(subst);
        let res = self.sema.resolve_type(te, tpl_mod, tpl_self).ok();
        self.sema.subst_stack = saved;
        res
    }

    #[allow(clippy::too_many_arguments)]
    fn infer_ret_via_deref_target(
        &mut self,
        ret_te: &TypeExpr,
        exp_ty: TypeId,
        generics: &[GenericParam],
        tpl_mod: usize,
        self_ty: Option<TypeId>,
        inf_types: &mut BTreeMap<String, TypeId>,
        inf_consts: &mut BTreeMap<String, (i128, TypeId)>,
    ) {
        if !generics.iter().any(|gp| match gp {
            GenericParam::Type(__tp) => {
                let TypeGenericParam { name, .. } = __tp.as_ref();
                !inf_types.contains_key(name)
            }
            GenericParam::Const(__cp) => {
                let ConstGenericParam { name, .. } = __cp.as_ref();
                !inf_consts.contains_key(name)
            }
        }) {
            return;
        }
        let (unify_mod, exp_rt) = self.expand_type_alias_for_unify(tpl_mod, ret_te.clone());
        let TypeExprKind::Path {
            segs: rsegs,
            args: rargs,
        } = &exp_rt.kind
        else {
            return;
        };
        if rargs.is_empty() {
            return;
        }
        let Some(ret_gid) = self
            .sema
            .resolve_generic_type_path(rsegs, unify_mod)
            .or_else(|| self.sema.resolve_generic_type_path(rsegs, tpl_mod))
        else {
            return;
        };
        let eff_ret_gid = self.unwrap_generic_type_alias(ret_gid);
        let Some(deref_tid) = self.sema.core_trait_id("ops", "Deref") else {
            return;
        };
        self.sema.sync_trait_impl_index();
        let cand_idxs = self
            .sema
            .trait_impls_by_trait
            .get(&deref_tid)
            .cloned()
            .unwrap_or_default();
        for ti_idx in cand_idxs {
            let imp = self.sema.trait_impls[ti_idx].clone();
            let TypeExprKind::Path {
                segs: tsegs,
                args: targs,
            } = &imp.block.target.kind
            else {
                continue;
            };
            if targs.len() != rargs.len()
                || self
                    .sema
                    .resolve_generic_type_path(tsegs, imp.mod_id)
                    .map(|g| self.unwrap_generic_type_alias(g))
                    != Some(eff_ret_gid)
            {
                continue;
            }
            let Some(target_te) = imp.block.items.iter().find_map(|it| match &it.kind {
                ItemKind::TypeAlias(__ta)
                    if let TypeAliasDecl { name, ty, .. } = __ta.as_ref()
                        && name == "Target" =>
                {
                    Some(ty.clone())
                }
                _ => None,
            }) else {
                continue;
            };
            let mut d_inf_t = BTreeMap::new();
            let mut d_inf_c = BTreeMap::new();
            self.sema.unify_type_expr(
                &target_te,
                exp_ty,
                &imp.block.generics,
                &mut d_inf_t,
                &mut d_inf_c,
                imp.mod_id,
                None,
            );
            if d_inf_t.is_empty()
                && d_inf_c.is_empty()
                && !matches!(target_te.kind, TypeExprKind::Ref { .. })
                && let TypeKind::Ref { inner, .. } = self.sema.types.get(exp_ty).clone()
            {
                self.sema.unify_type_expr(
                    &target_te,
                    inner,
                    &imp.block.generics,
                    &mut d_inf_t,
                    &mut d_inf_c,
                    imp.mod_id,
                    None,
                );
            }
            if d_inf_t.is_empty() && d_inf_c.is_empty() {
                continue;
            }
            let before = inf_types.len() + inf_consts.len();
            for (ra, ia) in rargs.iter().zip(targs.iter()) {
                if let (GenericArg::Type(rte), GenericArg::Type(ite)) = (ra, ia)
                    && let Some(ct) =
                        self.try_resolve_under(ite, imp.mod_id, None, None, &d_inf_t, &d_inf_c)
                {
                    let skip_dyn = matches!(self.sema.types.get(ct), TypeKind::DynTrait(_))
                        && matches!(
                            &rte.kind,
                            TypeExprKind::Path { segs, args }
                                if segs.len() == 1
                                    && args.is_empty()
                                    && generics.iter().any(|gp| matches!(
                                        gp,
                                        GenericParam::Type(__tp)
                                            if { let TypeGenericParam { name, trait_bounds, .. } = __tp.as_ref(); name == &segs[0]
                                                && !trait_bounds
                                                    .iter()
                                                    .any(|tb| tb.last().map(String::as_str) == Some("?Sized")) }))
                        );
                    if !skip_dyn {
                        self.sema.unify_type_expr(
                            rte, ct, generics, inf_types, inf_consts, tpl_mod, self_ty,
                        );
                    }
                }
            }
            if inf_types.len() + inf_consts.len() > before {
                break;
            }
        }
    }

    pub(super) fn finalize_generic_bindings(
        &mut self,
        item_name: &str,
        generics: &[GenericParam],
        inf_types: &BTreeMap<String, TypeId>,
        inf_consts: &BTreeMap<String, (i128, TypeId)>,
        tpl_mod: usize,
        span: Span,
    ) -> Result<(SubstEnv, Vec<MonoArg>), RustError> {
        let mut inf_types = inf_types.clone();
        let mut inf_consts = inf_consts.clone();
        self.sema.deduce_assoc_bounds_with_self(
            generics,
            tpl_mod,
            None,
            &mut inf_types,
            &mut inf_consts,
        );
        // Propagate associated-type bounds such as `I: IntoIterator<Item = S>`.
        for _ in 0..3 {
            let mut progress = false;
            for gp in generics {
                if let GenericParam::Type(__tp) = gp
                    && let TypeGenericParam {
                        name, assoc_bounds, ..
                    } = __tp.as_ref()
                    && !assoc_bounds.is_empty()
                    && let Some(&concrete_ty) = inf_types.get(name)
                {
                    for (tpath, assoc_name, rhs_ty) in assoc_bounds {
                        let req_tid = self.sema.resolve_trait_path(tpath, tpl_mod);
                        if let Some(proj_ty) =
                            self.sema
                                .resolve_assoc_type(concrete_ty, req_tid, assoc_name)
                        {
                            let before = inf_types.len();
                            self.sema.unify_type_expr(
                                rhs_ty,
                                proj_ty,
                                generics,
                                &mut inf_types,
                                &mut inf_consts,
                                tpl_mod,
                                None,
                            );
                            if inf_types.len() > before {
                                progress = true;
                            }
                        }
                    }
                }
            }
            if !progress {
                break;
            }
        }
        // Final fallback for diverging futures (`Future::Output = !`) when a generic type
        // parameter (e.g. `spawn<T>(..., async { loop {} }).detach()`) has no other binding.
        for gp in generics {
            if let GenericParam::Type(__tp) = gp
                && let TypeGenericParam {
                    name, assoc_bounds, ..
                } = __tp.as_ref()
                && !assoc_bounds.is_empty()
                && let Some(&concrete_ty) = inf_types.get(name)
            {
                for (tpath, assoc_name, rhs_ty) in assoc_bounds {
                    let req_tid = self.sema.resolve_trait_path(tpath, tpl_mod);
                    if let Some(proj_ty) =
                        self.sema
                            .resolve_assoc_type(concrete_ty, req_tid, assoc_name)
                        && proj_ty == TY_NEVER
                    {
                        self.sema.unify_type_expr_allow_never(
                            rhs_ty,
                            proj_ty,
                            generics,
                            &mut inf_types,
                            &mut inf_consts,
                            tpl_mod,
                            None,
                        );
                    }
                }
            }
        }
        let mut subst = SubstEnv::default();
        let mut mono_args = Vec::with_capacity(generics.len());
        for gp in generics {
            match gp {
                GenericParam::Type(__tp) => {
                    let TypeGenericParam { name, default, .. } = __tp.as_ref();
                    let tid = if let Some(&t) = inf_types.get(name) {
                        t
                    } else if let Some(def_ty) = default {
                        self.sema.push_subst(subst.clone());
                        let res = self.sema.resolve_type(def_ty, tpl_mod, None);
                        self.sema.pop_subst();
                        res?
                    } else {
                        return Err(RustError::new(
                            Phase::Sema,
                            span,
                            format!(
                                "cannot infer generic type parameter `{name}` for `{item_name}`"
                            ),
                        ));
                    };
                    subst.types.insert(name.clone(), tid);
                    mono_args.push(MonoArg::Type(tid));
                }
                GenericParam::Const(__cp) => {
                    let ConstGenericParam {
                        name, ty, default, ..
                    } = __cp.as_ref();
                    self.sema.push_subst(subst.clone());
                    let cty_res = self.sema.resolve_type(ty, tpl_mod, None);
                    self.sema.pop_subst();
                    let cty = cty_res?;
                    let val = if let Some(&(v, _)) = inf_consts.get(name) {
                        v
                    } else if let Some(def_expr) = default {
                        self.sema.push_subst(subst.clone());
                        let res = self
                            .sema
                            .eval_const_expr(def_expr, Some(cty), tpl_mod, None);
                        self.sema.pop_subst();
                        let (cv, _) = res?;
                        cv.as_i128().ok_or_else(|| {
                            RustError::new(
                                Phase::Sema,
                                def_expr.span,
                                "const generic default must be integer, bool, or char",
                            )
                        })?
                    } else {
                        return Err(RustError::new(
                            Phase::Sema,
                            span,
                            format!(
                                "cannot infer const generic parameter `{name}` for `{item_name}`"
                            ),
                        ));
                    };
                    subst.consts.insert(name.clone(), (val, cty));
                    mono_args.push(MonoArg::Const(val));
                }
            }
        }
        Ok((subst, mono_args))
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn call_generic_fn_or_method(
        &mut self,
        key: MonoFnKey,
        tpl_mod: usize,
        tpl_file: FileId,
        self_ty: Option<TypeId>,
        impl_generics: &[GenericParam],
        impl_subst: Option<&SubstEnv>,
        decl: &FnDecl,
        attrs: &[Attr],
        explicit_ty_args: &[GenericArg],
        self_recv: Option<(HirExpr, Span)>,
        args: &[Expr],
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let self_param_info = decl.params.iter().find_map(|p| match p {
            FnParam::SelfParam { is_ref, is_mut, .. } => Some((*is_ref, *is_mut)),
            FnParam::Typed {
                pat:
                    Pat {
                        kind: PatKind::Ident { name, .. },
                        ..
                    },
                ty,
                ..
            } if name == "self" => match &ty.kind {
                TypeExprKind::Ref { mutable, .. } => Some((true, *mutable)),
                _ => Some((false, false)),
            },
            _ => None,
        });
        if self_recv.is_some() && self_param_info.is_none() {
            return Err(RustError::new(
                Phase::Sema,
                span,
                format!("`{}` is an associated function, not a method", decl.name),
            ));
        }

        let mut param_tes: Vec<TypeExpr> = Vec::with_capacity(decl.params.len());
        for (pi, p) in decl.params.iter().enumerate() {
            match p {
                FnParam::SelfParam {
                    is_ref,
                    is_mut,
                    span: psp,
                } => {
                    if self_recv.is_none() {
                        let self_te = TypeExpr {
                            kind: TypeExprKind::Path {
                                segs: vec![String::from("Self")],
                                args: ThinVec::new(),
                            },
                            span: *psp,
                        };
                        let te = if *is_ref {
                            TypeExpr {
                                kind: TypeExprKind::Ref {
                                    mutable: *is_mut,
                                    inner: Box::new(self_te),
                                },
                                span: *psp,
                            }
                        } else {
                            self_te
                        };
                        param_tes.push(te);
                    }
                }
                FnParam::Typed { pat, ty, .. } => {
                    if pi == 0
                        && self_recv.is_some()
                        && matches!(&pat.kind, PatKind::Ident { name, .. } if name == "self")
                    {
                        continue;
                    }
                    param_tes.push(ty.clone());
                }
            }
        }
        if args.len() != param_tes.len() {
            return Err(RustError::new(
                Phase::Sema,
                span,
                format!(
                    "{} `{}` expects {} argument(s), found {}",
                    if self_recv.is_some() {
                        "method"
                    } else {
                        "function"
                    },
                    decl.name,
                    param_tes.len(),
                    args.len()
                ),
            ));
        }

        // Method-level generic parameters shadow impl-level generic parameters with the same name.
        let shadowed_impl_subst = impl_subst.map(|isub| {
            let mut filtered = isub.clone();
            for gp in &decl.generics {
                match gp {
                    GenericParam::Type(__tp) => {
                        let TypeGenericParam { name, .. } = __tp.as_ref();
                        filtered.types.remove(name);
                    }
                    GenericParam::Const(__cp) => {
                        let ConstGenericParam { name, .. } = __cp.as_ref();
                        filtered.consts.remove(name);
                    }
                }
            }
            filtered
        });
        let ctx = GenericCallCtx {
            tpl_mod,
            tpl_file,
            self_ty,
            impl_generics,
            impl_subst,
            eff_impl_subst: shadowed_impl_subst.as_ref(),
            decl,
            attrs,
            explicit_ty_args,
            args,
            expected,
            span,
            param_tes: &param_tes,
        };
        let mut state = self.seed_generic_call_bindings(&ctx, &key)?;
        self.plan_generic_call_deferrals(&ctx, &mut state);
        self.run_pass_a(&ctx, &key, &mut state)?;
        self.run_pass_b(&ctx, &mut state)?;
        self.finalize_generic_call(&ctx, key, self_param_info, self_recv, state)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn unify_partial_type_exprs(
        &mut self,
        pat_te: &TypeExpr,
        pat_mod: usize,
        conc_te: &TypeExpr,
        conc_mod: usize,
        generics: &[GenericParam],
        inf_types: &mut BTreeMap<String, TypeId>,
        inf_consts: &mut BTreeMap<String, (i128, TypeId)>,
        self_ty: Option<TypeId>,
    ) {
        if matches!(conc_te.kind, TypeExprKind::Infer) {
            return;
        }
        if !super::ast_util::type_expr_has_infer(conc_te)
            && let Ok(tid) = self.sema.resolve_type(conc_te, conc_mod, self.self_ty)
        {
            self.sema.unify_type_expr(
                pat_te, tid, generics, inf_types, inf_consts, pat_mod, self_ty,
            );
            return;
        }
        if let TypeExprKind::Path { segs: csegs, .. } = &conc_te.kind
            && let Some(cgid) = self.sema.resolve_generic_type_path(csegs, conc_mod)
            && let crate::rust::sema::generics::GenericTypeKind::Alias(aliased) =
                self.sema.generic_types[cgid.0 as usize].kind.clone()
        {
            let pat_gid = match &pat_te.kind {
                TypeExprKind::Path { segs: psegs, .. } => {
                    self.sema.resolve_generic_type_path(psegs, pat_mod)
                }
                _ => None,
            };
            if pat_gid != Some(cgid) {
                let alias_mod = self.sema.generic_types[cgid.0 as usize].mod_id;
                self.unify_partial_type_exprs(
                    pat_te, pat_mod, &aliased, alias_mod, generics, inf_types, inf_consts, self_ty,
                );
                return;
            }
        }
        match (&pat_te.kind, &conc_te.kind) {
            (
                TypeExprKind::Path {
                    segs: psegs,
                    args: pargs,
                },
                TypeExprKind::Path {
                    segs: csegs,
                    args: cargs,
                },
            ) if pargs.len() == cargs.len()
                && !pargs.is_empty()
                && (self.sema.resolve_generic_type_path(psegs, pat_mod)
                    == self.sema.resolve_generic_type_path(csegs, conc_mod)
                    || psegs.last() == csegs.last()) =>
            {
                for (pa, ca) in pargs.iter().zip(cargs.iter()) {
                    if let (GenericArg::Type(pt), GenericArg::Type(ct)) = (pa, ca) {
                        self.unify_partial_type_exprs(
                            pt, pat_mod, ct, conc_mod, generics, inf_types, inf_consts, self_ty,
                        );
                    }
                }
            }
            (TypeExprKind::Tuple(ps), TypeExprKind::Tuple(cs)) if ps.len() == cs.len() => {
                for (pt, ct) in ps.iter().zip(cs.iter()) {
                    self.unify_partial_type_exprs(
                        pt, pat_mod, ct, conc_mod, generics, inf_types, inf_consts, self_ty,
                    );
                }
            }
            (TypeExprKind::Ref { inner: pt, .. }, TypeExprKind::Ref { inner: ct, .. })
            | (TypeExprKind::Slice(pt), TypeExprKind::Slice(ct))
            | (TypeExprKind::Array(pt, _), TypeExprKind::Array(ct, _)) => {
                self.unify_partial_type_exprs(
                    pt, pat_mod, ct, conc_mod, generics, inf_types, inf_consts, self_ty,
                );
            }
            _ => {}
        }
    }

    pub(in crate::rust::sema) fn unwrap_generic_type_alias(
        &self,
        mut gid: GenericTypeId,
    ) -> GenericTypeId {
        for _ in 0..8 {
            let tpl = &self.sema.generic_types[gid.0 as usize];
            if let GenericTypeKind::Alias(TypeExpr {
                kind: TypeExprKind::Path { segs, .. },
                ..
            }) = &tpl.kind
                && let Some(next_gid) = self.sema.resolve_generic_type_path(segs, tpl.mod_id)
                && next_gid != gid
            {
                gid = next_gid;
                continue;
            }
            break;
        }
        gid
    }

    pub(super) fn unwrap_generic_type_alias_with_args(
        &mut self,
        gid: GenericTypeId,
        explicit_args: &[GenericArg],
        span: Span,
    ) -> Result<(GenericTypeId, Vec<Option<MonoArg>>), RustError> {
        let mut cur_gid = gid;
        let init_tpl = self.sema.generic_types[cur_gid.0 as usize].clone();
        let mut cur_args: Vec<Option<MonoArg>> = Vec::with_capacity(init_tpl.generics.len());
        for (i, gp) in init_tpl.generics.iter().enumerate() {
            let resolved = match (gp, explicit_args.get(i)) {
                (GenericParam::Type(_), Some(GenericArg::Type(te))) if !type_expr_has_infer(te) => {
                    Some(MonoArg::Type(self.sema.resolve_type(
                        te,
                        self.mod_id,
                        self.self_ty,
                    )?))
                }
                (
                    GenericParam::Const(cp),
                    Some(earg @ (GenericArg::Const(_) | GenericArg::Type(_))),
                ) if !matches!(earg, GenericArg::Type(te) if type_expr_has_infer(te)) => {
                    let cty = self.sema.resolve_type(&cp.ty, init_tpl.mod_id, None)?;
                    let val = self.sema.eval_generic_const_arg(
                        earg,
                        cty,
                        self.mod_id,
                        self.self_ty,
                        span,
                    )?;
                    Some(MonoArg::Const(val))
                }
                _ => None,
            };
            cur_args.push(resolved);
        }
        for _ in 0..8 {
            let tpl = self.sema.generic_types[cur_gid.0 as usize].clone();
            let GenericTypeKind::Alias(TypeExpr {
                kind:
                    TypeExprKind::Path {
                        segs,
                        args: alias_args,
                    },
                ..
            }) = &tpl.kind
            else {
                break;
            };
            let Some(next_gid) = self.sema.resolve_generic_type_path(segs, tpl.mod_id) else {
                break;
            };
            if next_gid == cur_gid {
                break;
            }
            let next_gens = self.sema.generic_types[next_gid.0 as usize]
                .generics
                .clone();
            let next_mod = self.sema.generic_types[next_gid.0 as usize].mod_id;
            let mut subst = SubstEnv::default();
            let mut unbound: Vec<String> = Vec::new();
            for (gp, ma_opt) in tpl.generics.iter().zip(cur_args.iter()) {
                match (gp, ma_opt) {
                    (GenericParam::Type(__tp), Some(MonoArg::Type(tid))) => {
                        let TypeGenericParam { name, .. } = __tp.as_ref();
                        subst.types.insert(name.clone(), *tid);
                    }
                    (GenericParam::Const(__cp), Some(MonoArg::Const(v))) => {
                        let ConstGenericParam { name, ty, .. } = __cp.as_ref();
                        let cty = self
                            .sema
                            .resolve_type(ty, tpl.mod_id, None)
                            .unwrap_or(TY_USIZE);
                        subst.consts.insert(name.clone(), (*v, cty));
                    }
                    (GenericParam::Type(__tp), None) => {
                        let TypeGenericParam { name, default, .. } = __tp.as_ref();
                        let forwarded_bare = alias_args.iter().any(|ga| {
                            matches!(
                                ga,
                                GenericArg::Type(TypeExpr {
                                    kind: TypeExprKind::Path { segs: s, args: a },
                                    ..
                                }) if s.len() == 1 && a.is_empty() && s[0] == *name
                            )
                        });
                        let mut bound_default = false;
                        if !forwarded_bare
                            && let Some(def_te) = default
                            && !type_expr_has_infer(def_te)
                        {
                            self.sema.push_subst(subst.clone());
                            let def_res = self.sema.resolve_type(def_te, tpl.mod_id, None);
                            self.sema.pop_subst();
                            if let Ok(dt) = def_res {
                                subst.types.insert(name.clone(), dt);
                                bound_default = true;
                            }
                        }
                        if !bound_default {
                            unbound.push(name.clone());
                        }
                    }
                    (GenericParam::Const(__cp), None) => {
                        let ConstGenericParam { name, .. } = __cp.as_ref();
                        unbound.push(name.clone());
                    }
                    _ => {}
                }
            }
            let mut next_args: Vec<Option<MonoArg>> = Vec::with_capacity(next_gens.len());
            self.sema.push_subst(subst);
            for (i, ngp) in next_gens.iter().enumerate() {
                let resolved = match (ngp, alias_args.get(i)) {
                    (GenericParam::Type(_), Some(GenericArg::Type(te)))
                        if !type_expr_has_infer(te)
                            && !unbound.iter().any(|u| type_expr_mentions_ident(te, u)) =>
                    {
                        self.sema
                            .resolve_type(te, tpl.mod_id, None)
                            .ok()
                            .map(MonoArg::Type)
                    }
                    (
                        GenericParam::Const(cp),
                        Some(earg @ (GenericArg::Const(_) | GenericArg::Type(_))),
                    ) if !matches!(earg, GenericArg::Type(te) if type_expr_has_infer(te)) => {
                        if let Ok(cty) = self.sema.resolve_type(&cp.ty, next_mod, None) {
                            self.sema
                                .eval_generic_const_arg(earg, cty, tpl.mod_id, None, span)
                                .ok()
                                .map(MonoArg::Const)
                        } else {
                            None
                        }
                    }
                    _ => None,
                };
                next_args.push(resolved);
            }
            self.sema.pop_subst();
            cur_gid = next_gid;
            cur_args = next_args;
        }
        Ok((cur_gid, cur_args))
    }
}
