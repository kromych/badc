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

use super::BodyChecker;
use super::ast_util::{
    expr_has_untyped_num_lit, expr_is_closure_like, is_bare_none_path, is_untyped_int_expr,
    is_untyped_num_lit, replace_self_type_expr, subst_param_assoc_in_type_expr,
    type_expr_has_infer, type_expr_mentions_ident,
};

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
            if let (GenericParam::Type { name, .. }, MonoArg::Type(tid)) = (gp, ma) {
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
                                matches!(gp, GenericParam::Type { name, .. } if name == &segs[0])
                            }) {
                                if let Some(GenericArg::Type(ate)) = args.get(pos) {
                                    return ate.clone();
                                }
                                if let GenericParam::Type {
                                    default: Some(def_te),
                                    ..
                                } = &params[pos]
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
                            if let (GenericParam::Type { name, .. }, GenericArg::Type(te)) =
                                (gp, ga)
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
                    if let crate::rust::sema::generics::GenericTypeKind::Alias(aliased) = tpl.kind {
                        let expanded = subst_alias_te(&aliased, &tpl.generics, args);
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
                    if let (Some(GenericParam::Type { name, .. }), Some(MonoArg::Type(err_ty))) =
                        (generics.get(1), margs.get(1))
                    {
                        inf_types.entry(name.clone()).or_insert(*err_ty);
                    }
                } else if generics.len() == 2 && margs.len() == 2 {
                    for (gp, ma) in generics.iter().zip(margs.iter()) {
                        if let (GenericParam::Type { name, .. }, MonoArg::Type(tid)) = (gp, ma)
                            && *tid != TY_UNIT
                        {
                            inf_types.entry(name.clone()).or_insert(*tid);
                        }
                    }
                }
            }
            if let Some(ok_ty) = self.provisional_result_ok
                && Some(gid) == self.sema.core_result_gid()
                && let Some(GenericParam::Type { name, .. }) = generics.first()
            {
                inf_types.entry(name.clone()).or_insert(ok_ty);
            }
            if let Some(err_ty) = self.provisional_result_err
                && Some(gid) == self.sema.core_result_gid()
                && let Some(GenericParam::Type { name, .. }) = generics.get(1)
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
                (GenericParam::Type { name, .. }, MonoArg::Type(tid))
                    if !(self.sema.types.is_unsized(exp) && self.sema.types.is_unsized(*tid)) =>
                {
                    inf_types.entry(name.clone()).or_insert(*tid);
                }
                (GenericParam::Const { name, ty, .. }, MonoArg::Const(val))
                    if !inf_consts.contains_key(name) =>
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
                GenericParam::Type { name, .. } => {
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
                GenericParam::Const { name, ty, .. } => {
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
                    ExprKind::MethodCall {
                        receiver,
                        method,
                        ty_args,
                        args: margs,
                    },
                ) if method == "collect"
                    && ty_args.is_empty()
                    && margs.is_empty()
                    && pargs.len() == 1
                    && let Some(raw_gid) = self.sema.resolve_generic_type_path(segs, tpl_mod)
                    && let gid = self.unwrap_generic_type_alias(raw_gid)
                    && self.sema.generic_types[gid.0 as usize]
                        .generics
                        .iter()
                        .filter(|g| matches!(g, GenericParam::Type { default: None, .. }))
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
                    TypeExprKind::Path { segs, args: pargs },
                    ExprKind::MethodCall {
                        receiver,
                        method,
                        ty_args,
                        args: margs,
                    },
                ) if method == "into"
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
        self.check_expr(arg, hint)
    }

    #[allow(clippy::too_many_arguments)]
    fn infer_dyn_wrapper_arg_hint(&mut self, arg: &Expr, dst_ty: TypeId) -> Option<TypeId> {
        // Peel single-arg wrapper constructors like `NoDrop::new(inner)` against `NoDrop<dst_sub>`.
        if let ExprKind::Call { callee, args } = &arg.kind
            && args.len() == 1
            && let ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args,
            } = &callee.kind
            && segs.len() >= 2
            && segs.last().map(String::as_str) == Some("new")
            && parent_ty_args.is_empty()
            && ty_args.is_empty()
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
            && let ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args,
            } = &callee.kind
            && parent_ty_args.is_empty()
            && ty_args.is_empty()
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
                            ExprKind::Path {
                                segs,
                                parent_ty_args,
                                ty_args,
                            } if parent_ty_args.is_empty()
                                && ty_args.is_empty()
                                && matches!(
                                    segs.last().map(String::as_str),
                                    Some("Included" | "Excluded")
                                )
                        )
                    }
                    ExprKind::Path {
                        segs,
                        parent_ty_args,
                        ty_args,
                    } => {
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
                if let GenericParam::Type {
                    name,
                    trait_bound_args,
                    ..
                } = gp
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
                            && let Ok(bty) = self.sema.instantiate_generic_type_mono(
                                bgid,
                                vec![MonoArg::Type(idx_ty)],
                                arg.span,
                            )
                        {
                            return Some(self.sema.types.intern_tuple(vec![bty, bty]));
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
            if let GenericParam::Type {
                name,
                trait_bounds,
                trait_bound_args,
                ..
            } = gp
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

    pub(super) fn infer_iter_expr_hint(&mut self, arg: &Expr, item_ty: TypeId) -> Option<TypeId> {
        let elem_needs_item_hint = |e: &Expr| -> bool {
            super::ast_util::expr_needs_inference_hint(e)
                || matches!(
                    &e.kind,
                    ExprKind::MethodCall { method, ty_args, .. }
                        if matches!(method.as_str(), "upcast" | "into") && ty_args.is_empty()
                )
        };
        match &arg.kind {
            ExprKind::Array(es)
                if es.is_empty()
                    || es.iter().any(elem_needs_item_hint)
                    || self.quick_infer_expr_ty(arg).is_none() =>
            {
                Some(self.sema.types.intern_array(item_ty, es.len() as u64))
            }
            ExprKind::Unary {
                op: UnaryOp::AddrOf,
                expr: inner,
            } if matches!(
                &inner.kind,
                ExprKind::Array(es) if es.is_empty() || es.iter().any(elem_needs_item_hint)
            ) =>
            {
                if let ExprKind::Array(es) = &inner.kind {
                    let arr = self.sema.types.intern_array(item_ty, es.len() as u64);
                    Some(self.sema.types.intern_ref(false, arr))
                } else {
                    None
                }
            }
            ExprKind::ArrayRepeat { value, count }
                if super::ast_util::expr_needs_inference_hint(value) =>
            {
                let (cv, _) = self
                    .sema
                    .eval_const_expr(count, Some(TY_USIZE), self.mod_id, self.self_ty)
                    .ok()?;
                let n = cv.as_i128().filter(|&n| n >= 0)? as u64;
                Some(self.sema.types.intern_array(item_ty, n))
            }
            ExprKind::Unary {
                op: op @ (UnaryOp::AddrOf | UnaryOp::AddrOfMut),
                expr: inner,
            } => {
                if let ExprKind::Array(es) = &inner.kind
                    && let TypeKind::Ref { inner: elem_ty, .. } = *self.sema.types.get(item_ty)
                    && (es.is_empty() || es.iter().any(super::ast_util::expr_needs_inference_hint))
                {
                    let arr = self.sema.types.intern_array(elem_ty, es.len() as u64);
                    return Some(self.sema.types.intern_ref(*op == UnaryOp::AddrOfMut, arr));
                }
                None
            }
            ExprKind::Call { callee, args }
                if args.len() <= 1
                    && let ExprKind::Path {
                        segs,
                        parent_ty_args,
                        ty_args,
                    } = &callee.kind
                    && parent_ty_args.is_empty()
                    && ty_args.is_empty()
                    && let Some(iter_fn) = segs.last().map(String::as_str)
                    && matches!(iter_fn, "once" | "repeat" | "empty")
                    && (segs.len() == 1 || segs[segs.len() - 2] == "iter")
                    && !self.sema.types.is_unsized(item_ty)
                    && let Some(core_mod) = self.sema.core_mod_id
                    && let Some(&iter_mod) = self.sema.modules[core_mod].submodules.get("iter")
                    && let Some(ty_name) = match iter_fn {
                        "once" => Some("Once"),
                        "repeat" => Some("Repeat"),
                        "empty" => Some("Empty"),
                        _ => None,
                    }
                    && let Some(&igid) = self.sema.modules[iter_mod].generic_types.get(ty_name) =>
            {
                self.sema
                    .instantiate_generic_type_mono(igid, vec![MonoArg::Type(item_ty)], arg.span)
                    .ok()
            }
            ExprKind::MethodCall { method, args, .. }
                if method == "then_some" && args.len() == 1 =>
            {
                let ogid = self.sema.core_option_gid()?;
                self.sema
                    .instantiate_generic_type_mono(ogid, vec![MonoArg::Type(item_ty)], arg.span)
                    .ok()
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if matches!(method.as_str(), "and_then" | "or_else" | "filter" | "map")
                && args.len() == 1
                && let Some(ogid) = self.sema.core_option_gid()
                && self.quick_infer_expr_ty(receiver).is_some_and(|rty| {
                    let inner = self.sema.types.deref_inner(rty).unwrap_or(rty);
                    self.sema
                        .mono_type_origin
                        .get(&inner)
                        .is_some_and(|(g, _)| *g == ogid)
                }) =>
            {
                self.sema
                    .instantiate_generic_type_mono(ogid, vec![MonoArg::Type(item_ty)], arg.span)
                    .ok()
            }
            ExprKind::MethodCall { method, .. }
                if matches!(method.as_str(), "map" | "filter_map") =>
            {
                let it_tid = self.sema.core_trait_id("iter", "Iterator")?;
                Some(self.sema.types.intern_dyn_trait(DynTraitType {
                    trait_id: it_tid.0 as usize,
                    name: String::from("Iterator"),
                    type_args: Vec::new(),
                    assoc_bindings: vec![(String::from("Item"), item_ty)],
                    fn_sig: None,
                }))
            }
            ExprKind::Call { callee, args }
                if args.is_empty()
                    && let ExprKind::Path {
                        segs,
                        parent_ty_args,
                        ty_args,
                    } = &callee.kind
                    && segs.len() >= 2
                    && parent_ty_args.is_empty()
                    && ty_args.is_empty()
                    && let Some(mname) = segs.last().map(String::as_str)
                    && matches!(mname, "empty" | "new" | "default")
                    && !self.sema.types.is_unsized(item_ty)
                    && let Some(raw_gid) = self
                        .sema
                        .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                    && self.sema.generic_types[raw_gid.0 as usize]
                        .generics
                        .iter()
                        .filter(|g| matches!(g, GenericParam::Type { default: None, .. }))
                        .count()
                        == 1
                    && let Ok(inst_ty) = self.sema.instantiate_generic_type_mono(
                        raw_gid,
                        vec![MonoArg::Type(item_ty)],
                        arg.span,
                    ) =>
            {
                let ret_ty = if let Some((_, isub, fdecl, _, fmod, _)) =
                    self.sema.find_generic_impl_method(inst_ty, mname)
                    && let Some(ret_te) = &fdecl.ret
                {
                    self.try_resolve_under(
                        ret_te,
                        fmod,
                        Some(inst_ty),
                        Some(&isub),
                        &BTreeMap::new(),
                        &BTreeMap::new(),
                    )
                } else {
                    Some(inst_ty)
                };
                if let Some(rt) = ret_ty
                    && self
                        .sema
                        .core_trait_id("iter", "IntoIterator")
                        .and_then(|ii_tid| self.sema.resolve_assoc_type(rt, Some(ii_tid), "Item"))
                        == Some(item_ty)
                {
                    Some(rt)
                } else {
                    None
                }
            }
            ExprKind::Call { callee, args }
                if !args.is_empty()
                    && !self.sema.types.is_unsized(item_ty)
                    && let ExprKind::Path {
                        segs,
                        parent_ty_args,
                        ty_args,
                    } = &callee.kind
                    && parent_ty_args.is_empty()
                    && ty_args.is_empty()
                    && let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id) =>
            {
                let decl = self.sema.generic_fns[gfid.0 as usize].decl.clone();
                let fn_mod = self.sema.generic_fns[gfid.0 as usize].mod_id;
                let ret_te = decl.ret.as_ref()?;
                if decl.generics.is_empty() || decl.params.len() != args.len() {
                    return None;
                }
                let TypeExprKind::Path {
                    segs: rsegs,
                    args: rargs,
                } = &ret_te.kind
                else {
                    return None;
                };
                let raw_rgid = self.sema.resolve_generic_type_path(rsegs, fn_mod)?;
                let rgid = self.unwrap_generic_type_alias(raw_rgid);
                let iter_tid = self.sema.core_trait_id("iter", "Iterator")?;
                let mut inf_t = BTreeMap::new();
                let mut inf_c = BTreeMap::new();
                for (a, p) in args.iter().zip(decl.params.iter()) {
                    if let FnParam::Typed { ty: pte, .. } = p
                        && !super::ast_util::expr_needs_inference_hint(a)
                        && let Some(at) = self.quick_infer_expr_ty(a)
                    {
                        self.sema.unify_type_expr(
                            pte,
                            at,
                            &decl.generics,
                            &mut inf_t,
                            &mut inf_c,
                            fn_mod,
                            None,
                        );
                    }
                }
                self.sema.sync_trait_impl_index();
                let impl_idxs = self
                    .sema
                    .trait_impls_by_trait
                    .get(&iter_tid)
                    .cloned()
                    .unwrap_or_default();
                let mut bound_item = false;
                for ti_idx in impl_idxs {
                    let imp_mod = self.sema.trait_impls[ti_idx].mod_id;
                    let imp_block = alloc::rc::Rc::clone(&self.sema.trait_impls[ti_idx].block);
                    let TypeExprKind::Path {
                        segs: tsegs,
                        args: targs,
                    } = &imp_block.target.kind
                    else {
                        continue;
                    };
                    if targs.len() != rargs.len() {
                        continue;
                    }
                    let Some(igid) = self
                        .sema
                        .resolve_generic_type_path(tsegs, imp_mod)
                        .map(|g| self.unwrap_generic_type_alias(g))
                    else {
                        continue;
                    };
                    if igid != rgid {
                        continue;
                    }
                    let item_te = imp_block.items.iter().find_map(|it| match &it.kind {
                        ItemKind::TypeAlias { name, ty, .. } if name == "Item" => Some(ty.clone()),
                        _ => None,
                    });
                    if let Some(TypeExpr {
                        kind:
                            TypeExprKind::Path {
                                segs: isegs,
                                args: iargs,
                            },
                        ..
                    }) = item_te
                        && isegs.len() == 1
                        && iargs.is_empty()
                    {
                        for (ta, ra) in targs.iter().zip(rargs.iter()) {
                            if let (
                                GenericArg::Type(TypeExpr {
                                    kind:
                                        TypeExprKind::Path {
                                            segs: ts,
                                            args: tpa,
                                        },
                                    ..
                                }),
                                GenericArg::Type(ra_te),
                            ) = (ta, ra)
                                && ts == &isegs
                                && tpa.is_empty()
                            {
                                self.sema.unify_type_expr(
                                    ra_te,
                                    item_ty,
                                    &decl.generics,
                                    &mut inf_t,
                                    &mut inf_c,
                                    fn_mod,
                                    None,
                                );
                                bound_item = true;
                            }
                        }
                    }
                    if bound_item {
                        break;
                    }
                }
                if !bound_item {
                    return None;
                }
                self.try_resolve_under(ret_te, fn_mod, None, None, &inf_t, &inf_c)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                ty_args,
                args,
            } if ty_args.is_empty()
                && !self.sema.types.is_unsized(item_ty)
                && !matches!(&receiver.kind, ExprKind::Array(_))
                && let Some(rty_raw) = self.quick_infer_expr_ty(receiver)
                && let rty = self.sema.types.deref_inner(rty_raw).unwrap_or(rty_raw)
                && let Some((_, imp_subst, fdecl, _, fn_mod, _)) =
                    self.sema.find_generic_impl_method(rty, method)
                && !fdecl.generics.is_empty()
                && fdecl.params.len() == args.len() + 1
                && let Some(ret_te) = fdecl.ret.clone()
                && let TypeExprKind::Path {
                    segs: rsegs,
                    args: rargs,
                } = &ret_te.kind
                && let Some(raw_rgid) = self.sema.resolve_generic_type_path(rsegs, fn_mod) =>
            {
                let rgid = self.unwrap_generic_type_alias(raw_rgid);
                let iter_tid = self.sema.core_trait_id("iter", "Iterator")?;
                let mut inf_t = BTreeMap::new();
                let mut inf_c = BTreeMap::new();
                for (a, p) in args.iter().zip(fdecl.params.iter().skip(1)) {
                    if let FnParam::Typed { ty: pte, .. } = p
                        && !super::ast_util::expr_needs_inference_hint(a)
                        && let Some(at) = self.quick_infer_expr_ty(a)
                    {
                        self.sema.unify_type_expr(
                            pte,
                            at,
                            &fdecl.generics,
                            &mut inf_t,
                            &mut inf_c,
                            fn_mod,
                            Some(rty),
                        );
                    }
                }
                self.sema.sync_trait_impl_index();
                let impl_idxs = self
                    .sema
                    .trait_impls_by_trait
                    .get(&iter_tid)
                    .cloned()
                    .unwrap_or_default();
                let mut bound_item = false;
                for ti_idx in impl_idxs {
                    let imp_mod = self.sema.trait_impls[ti_idx].mod_id;
                    let imp_block = alloc::rc::Rc::clone(&self.sema.trait_impls[ti_idx].block);
                    let TypeExprKind::Path {
                        segs: tsegs,
                        args: targs,
                    } = &imp_block.target.kind
                    else {
                        continue;
                    };
                    if targs.len() != rargs.len() {
                        continue;
                    }
                    let Some(igid) = self
                        .sema
                        .resolve_generic_type_path(tsegs, imp_mod)
                        .map(|g| self.unwrap_generic_type_alias(g))
                    else {
                        continue;
                    };
                    if igid != rgid {
                        continue;
                    }
                    let Some(raw_item_te) = imp_block.items.iter().find_map(|it| match &it.kind {
                        ItemKind::TypeAlias { name, ty, .. } if name == "Item" => Some(ty.clone()),
                        _ => None,
                    }) else {
                        continue;
                    };
                    let (exp_mod, exp_item_te) =
                        self.expand_type_alias_for_unify(imp_mod, raw_item_te);
                    let mut imp_inf_t = BTreeMap::new();
                    let mut imp_inf_c = BTreeMap::new();
                    self.sema.unify_type_expr(
                        &exp_item_te,
                        item_ty,
                        &imp_block.generics,
                        &mut imp_inf_t,
                        &mut imp_inf_c,
                        exp_mod,
                        None,
                    );
                    if imp_inf_t.is_empty()
                        && let TypeExprKind::Path {
                            segs: isegs,
                            args: iargs,
                        } = &exp_item_te.kind
                        && isegs.last().map(String::as_str) == Some("Result")
                        && let Some(GenericArg::Type(ok_te)) = iargs.first()
                        && let TypeKind::Enum(iet) = self.sema.types.get(item_ty).clone()
                        && let Some(ok_v) = iet
                            .variants
                            .iter()
                            .find(|v| v.name == "Ok" && v.fields.len() == 1)
                    {
                        self.sema.unify_type_expr(
                            ok_te,
                            ok_v.fields[0].ty,
                            &imp_block.generics,
                            &mut imp_inf_t,
                            &mut imp_inf_c,
                            exp_mod,
                            None,
                        );
                    }
                    if imp_inf_t.is_empty() && imp_inf_c.is_empty() {
                        continue;
                    }
                    for (ta, ra) in targs.iter().zip(rargs.iter()) {
                        if let (
                            GenericArg::Type(TypeExpr {
                                kind:
                                    TypeExprKind::Path {
                                        segs: ts,
                                        args: tpa,
                                    },
                                ..
                            }),
                            GenericArg::Type(ra_te),
                        ) = (ta, ra)
                            && ts.len() == 1
                            && tpa.is_empty()
                            && let Some(&resolved_t) = imp_inf_t.get(&ts[0])
                        {
                            self.sema.unify_type_expr(
                                ra_te,
                                resolved_t,
                                &fdecl.generics,
                                &mut inf_t,
                                &mut inf_c,
                                fn_mod,
                                Some(rty),
                            );
                            bound_item = true;
                        }
                    }
                    if bound_item {
                        break;
                    }
                }
                if !bound_item {
                    return None;
                }
                self.try_resolve_under(&ret_te, fn_mod, Some(rty), Some(&imp_subst), &inf_t, &inf_c)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                ty_args,
                args,
            } if method == "into_iter"
                && ty_args.is_empty()
                && args.is_empty()
                && let ExprKind::Array(es) = &receiver.kind
                && (es.is_empty()
                    || es.iter().any(|e| {
                        super::ast_util::expr_needs_inference_hint(e)
                            || self.expr_has_unbound_generic_ret(e)
                    })) =>
            {
                let gid = self.sema.resolve_generic_type_path(
                    &[
                        String::new(),
                        String::from("core"),
                        String::from("array"),
                        String::from("IntoIter"),
                    ],
                    self.mod_id,
                )?;
                self.sema
                    .instantiate_generic_type_mono(
                        gid,
                        vec![MonoArg::Type(item_ty), MonoArg::Const(es.len() as i128)],
                        arg.span,
                    )
                    .ok()
            }
            ExprKind::Range {
                start,
                end,
                inclusive,
            } if self.sema.types.is_int(item_ty)
                && start.as_deref().is_none_or(is_untyped_int_expr)
                && end.as_deref().is_none_or(is_untyped_int_expr) =>
            {
                let rname = match (start.is_some(), end.is_some(), *inclusive) {
                    (true, true, false) => "Range",
                    (true, true, true) => "RangeInclusive",
                    (true, false, false) => "RangeFrom",
                    (false, true, false) => "RangeTo",
                    (false, true, true) => "RangeToInclusive",
                    _ => return None,
                };
                let gid = self.sema.resolve_generic_type_path(
                    &[
                        String::new(),
                        String::from("core"),
                        String::from("ops"),
                        String::from(rname),
                    ],
                    self.mod_id,
                )?;
                self.sema
                    .instantiate_generic_type_mono(gid, vec![MonoArg::Type(item_ty)], arg.span)
                    .ok()
            }
            ExprKind::Call { callee, args } => {
                if let ExprKind::Path { segs, ty_args, .. } = &callee.kind
                    && ty_args.is_empty()
                {
                    let last = segs.last().map(String::as_str);
                    if args.len() == 1
                        && last == Some("Some")
                        && let Some(ogid) = self.sema.core_option_gid()
                    {
                        return self
                            .sema
                            .instantiate_generic_type_mono(
                                ogid,
                                vec![MonoArg::Type(item_ty)],
                                arg.span,
                            )
                            .ok();
                    }
                    if args.len() <= 1
                        && segs.len() >= 2
                        && segs[segs.len() - 2] == "Vec"
                        && ((args.is_empty() && last == Some("new"))
                            || (args.len() == 1 && last == Some("with_capacity")))
                        && let Some(vgid) = self.sema.core_vec_gid()
                    {
                        return self
                            .sema
                            .instantiate_generic_type_mono(
                                vgid,
                                vec![MonoArg::Type(item_ty)],
                                arg.span,
                            )
                            .ok();
                    }
                    let is_iter_module_fn = segs.len() == 1
                        || segs.get(segs.len() - 2).map(String::as_str) == Some("iter");
                    let iter_struct = if is_iter_module_fn {
                        match (last, args.len()) {
                            (Some("repeat"), 1) => Some("Repeat"),
                            (Some("repeat_n"), 2) => Some("RepeatN"),
                            (Some("once"), 1) => Some("Once"),
                            (Some("empty"), 0) => Some("Empty"),
                            _ => None,
                        }
                    } else {
                        None
                    };
                    if iter_struct.is_none()
                        && segs.len() >= 2
                        && let Some(fn_name) = last
                        && let Some(raw_gid) = self
                            .sema
                            .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                    {
                        let ugid = self.unwrap_generic_type_alias(raw_gid);
                        let raw_tpl = self.sema.generic_types[raw_gid.0 as usize].clone();
                        let type_gps: Vec<&str> = raw_tpl
                            .generics
                            .iter()
                            .filter_map(|gp| match gp {
                                GenericParam::Type { name, .. } => Some(name.as_str()),
                                _ => None,
                            })
                            .collect();
                        if type_gps.len() == 1 {
                            let is_iter_like = {
                                self.sema.sync_trait_impl_index();
                                let it_tid = self.sema.core_trait_id("iter", "Iterator");
                                let ii_tid = self.sema.core_trait_id("iter", "IntoIterator");
                                let utpl_name =
                                    self.sema.generic_types[ugid.0 as usize].name.clone();
                                self.sema.trait_impls.iter().any(|ti| {
                                    let is_it = ti.trait_id.is_some_and(|tid| {
                                        Some(tid) == it_tid || Some(tid) == ii_tid
                                    });
                                    if !is_it {
                                        return false;
                                    }
                                    let target = match &ti.block.target.kind {
                                        TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                                        _ => &ti.block.target,
                                    };
                                    let TypeExprKind::Path {
                                        segs: ts,
                                        args: targs,
                                    } = &target.kind
                                    else {
                                        return false;
                                    };
                                    if ts.last().map(String::as_str) != Some(utpl_name.as_str()) {
                                        return false;
                                    }
                                    // Require `type Item = T` where `T` is a bare generic parameter
                                    // appearing directly in `target`'s type args (e.g. `RawList<(), T>`
                                    // or `UnalignedBuffer<'a, T>`), NOT `NeedsDropTypes<F>` whose
                                    // `Item` is an unrelated concrete/wrapper type.
                                    let Some(item_te) = ti.block.items.iter().find_map(|it| {
                                        match &it.kind {
                                            ItemKind::TypeAlias { name, ty, .. }
                                                if name == "Item" =>
                                            {
                                                Some(ty)
                                            }
                                            _ => None,
                                        }
                                    }) else {
                                        return false;
                                    };
                                    let TypeExprKind::Path {
                                        segs: isegs,
                                        args: iargs,
                                    } = &item_te.kind
                                    else {
                                        return false;
                                    };
                                    isegs.len() == 1
                                        && iargs.is_empty()
                                        && ti.block.generics.iter().any(|gp| {
                                            matches!(gp, GenericParam::Type { name, .. } if name == &isegs[0])
                                        })
                                        && targs.iter().any(|ga| {
                                            matches!(
                                                ga,
                                                GenericArg::Type(TypeExpr {
                                                    kind: TypeExprKind::Path { segs: asg, args: aa },
                                                    ..
                                                }) if asg.len() == 1 && aa.is_empty() && asg[0] == isegs[0]
                                            )
                                        })
                                })
                            };
                            if is_iter_like
                                && let Ok(inst_ty) = self.sema.instantiate_generic_type_mono(
                                    raw_gid,
                                    vec![MonoArg::Type(item_ty)],
                                    arg.span,
                                )
                            {
                                self.sema.sync_generic_impl_index();
                                let returns_ref = self
                                    .sema
                                    .find_generic_impl_for_type_template(ugid, fn_name)
                                    .and_then(|(_, _, fd, _)| fd.ret)
                                    .is_some_and(|rt| matches!(rt.kind, TypeExprKind::Ref { .. }));
                                if returns_ref {
                                    return Some(self.sema.types.intern_ref(false, inst_ty));
                                }
                                return Some(inst_ty);
                            }
                        }
                    }
                    if let Some(sname) = iter_struct
                        && let Some(gid) = self.sema.resolve_generic_type_path(
                            &[
                                String::new(),
                                String::from("core"),
                                String::from("iter"),
                                String::from(sname),
                            ],
                            self.mod_id,
                        )
                    {
                        return self
                            .sema
                            .instantiate_generic_type_mono(
                                gid,
                                vec![MonoArg::Type(item_ty)],
                                arg.span,
                            )
                            .ok();
                    }
                    if segs.len() >= 2
                        && let Some(gid) = self
                            .sema
                            .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                        && let eff_gid = self.unwrap_generic_type_alias(gid)
                        && let Some(it_tid) = self.sema.core_trait_id("iter", "Iterator")
                    {
                        self.sema.sync_trait_impl_index();
                        let cand_idxs = self
                            .sema
                            .trait_impl_assoc_by_head
                            .get(&(
                                String::from("Item"),
                                crate::rust::sema::ImplTargetHead::Generic(eff_gid),
                            ))
                            .cloned()
                            .unwrap_or_default();
                        for idx in cand_idxs {
                            let imp = self.sema.trait_impls[idx].clone();
                            if imp.trait_id != Some(it_tid) {
                                continue;
                            }
                            let Some((item_te, _, eval_mod)) =
                                self.sema.lookup_trait_impl_or_default_type(&imp, "Item")
                            else {
                                continue;
                            };
                            let mut inf_t = BTreeMap::new();
                            let mut inf_c = BTreeMap::new();
                            self.sema.unify_type_expr(
                                &item_te,
                                item_ty,
                                &imp.block.generics,
                                &mut inf_t,
                                &mut inf_c,
                                eval_mod,
                                None,
                            );
                            if let Some((_, cimp, fdecl, _)) = self
                                .sema
                                .find_generic_impl_for_type_template(eff_gid, segs.last().unwrap())
                            {
                                let mut c_inf_t = BTreeMap::new();
                                let mut c_inf_c = BTreeMap::new();
                                for (a, fp) in args.iter().zip(fdecl.params.iter()) {
                                    if let FnParam::Typed { ty: pte, .. } = fp
                                        && let Some(aty) = self.quick_infer_expr_ty(a)
                                    {
                                        self.sema.unify_type_expr(
                                            pte,
                                            aty,
                                            &cimp.block.generics,
                                            &mut c_inf_t,
                                            &mut c_inf_c,
                                            cimp.mod_id,
                                            None,
                                        );
                                    }
                                }
                                if let (
                                    TypeExprKind::Path { args: cargs, .. },
                                    TypeExprKind::Path { args: iargs, .. },
                                ) = (&cimp.block.target.kind, &imp.block.target.kind)
                                {
                                    for (ca, ia) in cargs.iter().zip(iargs.iter()) {
                                        if let (GenericArg::Type(cte), GenericArg::Type(ite)) =
                                            (ca, ia)
                                            && let Some(cty) = self.try_resolve_under(
                                                cte,
                                                cimp.mod_id,
                                                None,
                                                None,
                                                &c_inf_t,
                                                &c_inf_c,
                                            )
                                        {
                                            self.sema.unify_type_expr(
                                                ite,
                                                cty,
                                                &imp.block.generics,
                                                &mut inf_t,
                                                &mut inf_c,
                                                imp.mod_id,
                                                None,
                                            );
                                        }
                                    }
                                }
                            }
                            if let Some(target_ty) = self.try_resolve_under(
                                &imp.block.target,
                                imp.mod_id,
                                None,
                                None,
                                &inf_t,
                                &inf_c,
                            ) {
                                return Some(target_ty);
                            }
                        }
                    }
                    if let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id) {
                        let (tpl_mod, tpl_gens, ret_opt) = {
                            let tpl = &self.sema.generic_fns[gfid.0 as usize];
                            (tpl.mod_id, tpl.decl.generics.clone(), tpl.decl.ret.clone())
                        };
                        if let Some(rt) = ret_opt {
                            let (unify_mod, exp_rt) = self.expand_type_alias_for_unify(tpl_mod, rt);
                            if let TypeExprKind::Path { args: cargs, .. } = &exp_rt.kind
                                && let Some(GenericArg::Type(elem_te)) = cargs.first()
                            {
                                let is_fn_bound_param = match &elem_te.kind {
                                    TypeExprKind::Path { segs: es, args: ea }
                                        if es.len() == 1 && ea.is_empty() =>
                                    {
                                        tpl_gens.iter().any(|gp| {
                                            matches!(
                                                gp,
                                                GenericParam::Type {
                                                    name,
                                                    fn_bound: Some(_),
                                                    ..
                                                } if name == &es[0]
                                            )
                                        })
                                    }
                                    _ => false,
                                };
                                if is_fn_bound_param {
                                    return None;
                                }
                                let mut inf_t = BTreeMap::new();
                                let mut inf_c = BTreeMap::new();
                                self.sema.unify_type_expr(
                                    elem_te, item_ty, &tpl_gens, &mut inf_t, &mut inf_c, tpl_mod,
                                    None,
                                );
                                if inf_t.is_empty() && inf_c.is_empty() && unify_mod != tpl_mod {
                                    self.sema.unify_type_expr(
                                        elem_te, item_ty, &tpl_gens, &mut inf_t, &mut inf_c,
                                        unify_mod, None,
                                    );
                                }
                                if !inf_t.is_empty() || !inf_c.is_empty() {
                                    let saved_subst = core::mem::take(&mut self.sema.subst_stack);
                                    self.sema.subst_stack.push(SubstEnv {
                                        types: inf_t,
                                        consts: inf_c,
                                        ..SubstEnv::default()
                                    });
                                    let resolved = self
                                        .sema
                                        .resolve_type(&exp_rt, tpl_mod, None)
                                        .or_else(|_| {
                                            self.sema.resolve_type(&exp_rt, unify_mod, None)
                                        })
                                        .ok();
                                    self.sema.subst_stack = saved_subst;
                                    if resolved.is_some() {
                                        return resolved;
                                    }
                                }
                            }
                        }
                    }
                }
                None
            }
            ExprKind::Match { arms, .. } if !arms.is_empty() => {
                // Handle `match ... { ... => Either::Left(iter::empty()), ... => Either::Right(iter::once(...)) }`
                // by inferring inner iterators from `item_ty` and instantiating `Either<L, R>`.
                let mut enum_gid: Option<GenericTypeId> = None;
                let mut variant_args: BTreeMap<usize, TypeId> = BTreeMap::new();
                for arm in arms {
                    let ExprKind::Call { callee, args } = &arm.body.kind else {
                        continue;
                    };
                    if args.len() != 1 {
                        continue;
                    }
                    let ExprKind::Path {
                        segs,
                        parent_ty_args,
                        ty_args,
                    } = &callee.kind
                    else {
                        continue;
                    };
                    if segs.len() < 2 || !parent_ty_args.is_empty() || !ty_args.is_empty() {
                        continue;
                    }
                    let Some((gid, vidx)) = self
                        .sema
                        .resolve_generic_enum_variant_path(segs, self.mod_id)
                    else {
                        continue;
                    };
                    let gid = self.unwrap_generic_type_alias(gid);
                    if enum_gid.is_some_and(|g| g != gid) {
                        return None;
                    }
                    enum_gid = Some(gid);
                    if !variant_args.contains_key(&vidx)
                        && let Some(ity) = self
                            .infer_iter_expr_hint(&args[0], item_ty)
                            .filter(|&t| !self.sema.types.is_unsized(t))
                            .or_else(|| self.quick_infer_expr_ty(&args[0]))
                    {
                        variant_args.insert(vidx, ity);
                    }
                }
                if let Some(gid) = enum_gid {
                    let tpl = self.sema.generic_types[gid.0 as usize].clone();
                    if let crate::rust::sema::generics::GenericTypeKind::Enum(ed) = &tpl.kind
                        && tpl.generics.len() == ed.variants.len()
                        && variant_args.len() == tpl.generics.len()
                    {
                        let mut inf_t = BTreeMap::new();
                        let mut inf_c = BTreeMap::new();
                        for (vidx, &ity) in &variant_args {
                            if let Some(v) = ed.variants.get(*vidx)
                                && let StructKind::Tuple(tfs) = &v.kind
                                && tfs.len() == 1
                            {
                                self.sema.unify_type_expr(
                                    &tfs[0].ty,
                                    ity,
                                    &tpl.generics,
                                    &mut inf_t,
                                    &mut inf_c,
                                    tpl.mod_id,
                                    None,
                                );
                            }
                        }
                        if let Ok((_, margs)) = self.finalize_generic_bindings(
                            &tpl.name,
                            &tpl.generics,
                            &inf_t,
                            &inf_c,
                            tpl.mod_id,
                            arg.span,
                        ) {
                            return self
                                .sema
                                .instantiate_generic_type_mono(gid, margs, arg.span)
                                .ok();
                        }
                    }
                }
                None
            }
            ExprKind::Try(inner) => {
                if let ExprKind::MethodCall {
                    receiver,
                    method,
                    ty_args,
                    ..
                } = &inner.kind
                    && ty_args.is_empty()
                    && let Some(rty_raw) = self.quick_infer_expr_ty(receiver)
                    && let Some(it_tid) = self.sema.core_trait_id("iter", "Iterator")
                {
                    let rty = self.sema.types.deref_inner(rty_raw).unwrap_or(rty_raw);
                    if let Some((_, imp_subst, fdecl, _, fn_mod, _)) = self
                        .sema
                        .find_generic_impl_method(rty, method)
                        .or_else(|| self.sema.find_trait_impl_method(rty, method, None))
                        && !fdecl.generics.is_empty()
                        && let Some(ret_te) = &fdecl.ret
                    {
                        let (exp_mod, exp_ret) =
                            self.expand_type_alias_for_unify(fn_mod, ret_te.clone());
                        if let TypeExprKind::Path {
                            segs: rsegs,
                            args: rargs,
                        } = &exp_ret.kind
                            && matches!(rsegs.last().map(String::as_str), Some("Result" | "Option"))
                            && let Some(GenericArg::Type(ok_te)) = rargs.first()
                            && let TypeExprKind::Path { segs: isegs, .. } = &ok_te.kind
                            && let Some(iter_gid) = self
                                .sema
                                .resolve_generic_type_path(isegs, exp_mod)
                                .or_else(|| self.sema.resolve_generic_type_path(isegs, fn_mod))
                                .map(|g| self.unwrap_generic_type_alias(g))
                        {
                            self.sema.sync_trait_impl_index();
                            let cands = self
                                .sema
                                .trait_impls_by_trait
                                .get(&it_tid)
                                .cloned()
                                .unwrap_or_default();
                            for idx in cands {
                                let imp = &self.sema.trait_impls[idx];
                                let imp_mod = imp.mod_id;
                                let imp_target = imp.block.target.clone();
                                let TypeExprKind::Path { segs: tsegs, .. } = &imp_target.kind
                                else {
                                    continue;
                                };
                                if !self
                                    .sema
                                    .resolve_generic_type_path(tsegs, imp_mod)
                                    .is_some_and(|g| self.unwrap_generic_type_alias(g) == iter_gid)
                                {
                                    continue;
                                }
                                let Some((item_te, _, item_mod)) =
                                    self.sema.lookup_trait_impl_or_default_type(imp, "Item")
                                else {
                                    continue;
                                };
                                let imp_gens = imp.block.generics.clone();
                                let mut inf_t = BTreeMap::new();
                                let mut inf_c = BTreeMap::new();
                                let (umod, exp_item_te) =
                                    self.expand_type_alias_for_unify(item_mod, item_te);
                                self.sema.unify_type_expr(
                                    &exp_item_te,
                                    item_ty,
                                    &imp_gens,
                                    &mut inf_t,
                                    &mut inf_c,
                                    umod,
                                    None,
                                );
                                if let Some(resolved_iter) = self.try_resolve_under(
                                    &imp_target,
                                    imp_mod,
                                    None,
                                    Some(&imp_subst),
                                    &inf_t,
                                    &inf_c,
                                ) {
                                    return Some(resolved_iter);
                                }
                            }
                        }
                    }
                }
                if let ExprKind::Call { callee, .. } = &inner.kind
                    && let ExprKind::Path {
                        segs,
                        parent_ty_args,
                        ty_args,
                    } = &callee.kind
                    && parent_ty_args.is_empty()
                    && ty_args.is_empty()
                    && let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id)
                {
                    let (tpl_mod, tpl_gens, ret_opt) = {
                        let tpl = &self.sema.generic_fns[gfid.0 as usize];
                        (tpl.mod_id, tpl.decl.generics.clone(), tpl.decl.ret.clone())
                    };
                    if let Some(rt) = ret_opt {
                        let (unify_mod, exp_rt) = self.expand_type_alias_for_unify(tpl_mod, rt);
                        if let TypeExprKind::Path {
                            segs: rsegs,
                            args: rargs,
                            ..
                        } = &exp_rt.kind
                            && matches!(rsegs.last().map(String::as_str), Some("Result" | "Option"))
                            && let Some(GenericArg::Type(ok_te)) = rargs.first()
                            && let TypeExprKind::Path { args: cargs, .. } = &ok_te.kind
                            && let Some(GenericArg::Type(elem_te)) = cargs.first()
                        {
                            let mut inf_t = BTreeMap::new();
                            let mut inf_c = BTreeMap::new();
                            self.sema.unify_type_expr(
                                elem_te, item_ty, &tpl_gens, &mut inf_t, &mut inf_c, tpl_mod, None,
                            );
                            if inf_t.is_empty() && inf_c.is_empty() && unify_mod != tpl_mod {
                                self.sema.unify_type_expr(
                                    elem_te, item_ty, &tpl_gens, &mut inf_t, &mut inf_c, unify_mod,
                                    None,
                                );
                            }
                            if !inf_t.is_empty() || !inf_c.is_empty() {
                                let saved_subst = core::mem::take(&mut self.sema.subst_stack);
                                self.sema.subst_stack.push(SubstEnv {
                                    types: inf_t,
                                    consts: inf_c,
                                    ..SubstEnv::default()
                                });
                                let resolved = self
                                    .sema
                                    .resolve_type(ok_te, tpl_mod, None)
                                    .or_else(|_| self.sema.resolve_type(ok_te, unify_mod, None))
                                    .ok();
                                self.sema.subst_stack = saved_subst;
                                return resolved;
                            }
                        }
                    }
                }
                None
            }
            ExprKind::MethodCall {
                receiver,
                method,
                ty_args,
                ..
            } if ty_args.is_empty() => {
                let wrap = match method.as_str() {
                    "take" => Some("Take"),
                    "skip" => Some("Skip"),
                    "rev" => Some("Rev"),
                    "cycle" => Some("Cycle"),
                    "peekable" => Some("Peekable"),
                    "fuse" => Some("Fuse"),
                    _ => None,
                }?;
                let inner_ty = self.infer_iter_expr_hint(receiver, item_ty)?;
                let gid = self.sema.resolve_generic_type_path(
                    &[
                        String::new(),
                        String::from("core"),
                        String::from("iter"),
                        String::from(wrap),
                    ],
                    self.mod_id,
                )?;
                self.sema
                    .instantiate_generic_type_mono(gid, vec![MonoArg::Type(inner_ty)], arg.span)
                    .ok()
            }
            _ => None,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn infer_empty_vec_from_into_iter_bound(
        &mut self,
        arg: &Expr,
        pte: &TypeExpr,
        generics: &[GenericParam],
        where_assoc_bounds: &[(TypeExpr, Vec<String>, String, TypeExpr)],
        tpl_mod: usize,
        tpl_self: Option<TypeId>,
        base_subst: Option<&SubstEnv>,
        inf_types: &BTreeMap<String, TypeId>,
        inf_consts: &BTreeMap<String, (i128, TypeId)>,
    ) -> Option<TypeId> {
        let (pte_ref_mut, inner_pte) = match &pte.kind {
            TypeExprKind::Ref { mutable, inner } => (Some(*mutable), inner.as_ref()),
            _ => (None, pte),
        };
        let TypeExprKind::Path { segs, args } = &inner_pte.kind else {
            return None;
        };
        if segs.len() != 1 || !args.is_empty() {
            return None;
        }
        let pname = &segs[0];
        let vgid = self.sema.core_vec_gid()?;
        let untyped_int_arr_len: Option<u64> = {
            let inner_arg = match &arg.kind {
                ExprKind::Unary {
                    op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                    expr,
                } if pte_ref_mut.is_some() => Some(expr.as_ref()),
                _ if pte_ref_mut.is_none() => Some(arg),
                _ => None,
            };
            match inner_arg.map(|e| &e.kind) {
                Some(ExprKind::Array(es))
                    if !es.is_empty() && es.iter().all(is_untyped_int_expr) =>
                {
                    Some(es.len() as u64)
                }
                Some(ExprKind::ArrayRepeat { value, count }) if is_untyped_int_expr(value) => self
                    .sema
                    .eval_const_expr(count, Some(TY_USIZE), self.mod_id, self.self_ty)
                    .ok()
                    .and_then(|(cv, _)| cv.as_i128())
                    .filter(|&n| n >= 0)
                    .map(|n| n as u64),
                _ => None,
            }
        };
        let empty_slice_ref_mut: Option<bool> = match &arg.kind {
            ExprKind::Unary {
                op: op @ (UnaryOp::AddrOf | UnaryOp::AddrOfMut),
                expr,
            } if pte_ref_mut.is_none() => match &expr.kind {
                ExprKind::Index { base, index }
                    if matches!(index.kind, ExprKind::Range { .. })
                        && matches!(&base.kind, ExprKind::Array(es) if es.is_empty()) =>
                {
                    Some(*op == UnaryOp::AddrOfMut)
                }
                _ => None,
            },
            _ => None,
        };
        let empty_arr_ref_mut: Option<bool> = match &arg.kind {
            ExprKind::Unary {
                op: op @ (UnaryOp::AddrOf | UnaryOp::AddrOfMut),
                expr,
            } if pte_ref_mut.is_none()
                && matches!(&expr.kind, ExprKind::Array(es) if es.is_empty()) =>
            {
                Some(*op == UnaryOp::AddrOfMut)
            }
            _ => None,
        };
        let is_empty_arr = match &arg.kind {
            ExprKind::Array(es) => es.is_empty() && pte_ref_mut.is_none(),
            ExprKind::Unary {
                op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                expr,
            } if pte_ref_mut.is_some() => {
                matches!(&expr.kind, ExprKind::Array(es) if es.is_empty())
            }
            _ => false,
        } || empty_slice_ref_mut.is_some()
            || empty_arr_ref_mut.is_some();
        let is_vec_new_expr = |e: &Expr| -> bool {
            match &e.kind {
                ExprKind::Call { callee, args } if args.len() <= 1 => match &callee.kind {
                    ExprKind::Path { segs, ty_args, .. } => {
                        ty_args.is_empty()
                            && segs.len() >= 2
                            && segs[segs.len() - 2] == "Vec"
                            && ((args.is_empty() && segs.last().map(String::as_str) == Some("new"))
                                || (args.len() == 1
                                    && segs.last().map(String::as_str) == Some("with_capacity")))
                    }
                    _ => false,
                },
                ExprKind::Block { block, .. }
                    if block
                        .tail
                        .as_deref()
                        .is_some_and(|t| super::ast_util::is_var_path(t, "__vec_buf")) =>
                {
                    let stmt_has_untyped_vec_val = |st: &Stmt| {
                        matches!(
                            &st.kind,
                            StmtKind::Let {
                                pat: Pat { kind: PatKind::Ident { name, .. }, .. },
                                init: Some(iv),
                                ..
                            } if name == "__vec_val"
                                && (super::ast_util::is_untyped_int_expr(iv)
                                    || super::ast_util::is_untyped_float_expr(iv))
                        )
                    };
                    block.stmts.iter().any(|st| {
                        stmt_has_untyped_vec_val(st)
                            || matches!(
                                &st.kind,
                                StmtKind::Expr {
                                    expr: Expr {
                                        kind: ExprKind::If { then_blk, .. },
                                        ..
                                    },
                                    ..
                                } if then_blk.stmts.iter().any(stmt_has_untyped_vec_val)
                            )
                    })
                }
                _ => false,
            }
        };
        let is_vec_new = pte_ref_mut.is_none() && is_vec_new_expr(arg);
        let cursor_gid_if_vec_new = if pte_ref_mut.is_none()
            && let ExprKind::Call { callee, args } = &arg.kind
            && args.len() == 1
            && is_vec_new_expr(&args[0])
            && let ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args,
            } = &callee.kind
            && parent_ty_args.is_empty()
            && ty_args.is_empty()
            && segs.len() >= 2
            && segs[segs.len() - 2] == "Cursor"
            && segs.last().map(String::as_str) == Some("new")
        {
            self.sema
                .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
        } else {
            None
        };
        for gp in generics {
            if let GenericParam::Type {
                name,
                trait_bounds,
                trait_bound_args,
                assoc_bounds,
                ..
            } = gp
                && name == pname
            {
                if (is_vec_new || cursor_gid_if_vec_new.is_some())
                    && trait_bounds.iter().any(|bp| {
                        matches!(
                            bp.last().map(String::as_str),
                            Some("Read" | "BufRead" | "Write" | "Seek")
                        )
                    })
                    && let Ok(vec_u8) = self.sema.instantiate_generic_type_mono(
                        vgid,
                        vec![MonoArg::Type(TY_U8)],
                        arg.span,
                    )
                {
                    if let Some(cgid) = cursor_gid_if_vec_new {
                        if let Ok(cur_ty) = self.sema.instantiate_generic_type_mono(
                            cgid,
                            vec![MonoArg::Type(vec_u8)],
                            arg.span,
                        ) {
                            return Some(cur_ty);
                        }
                    } else {
                        return Some(vec_u8);
                    }
                }
                if pte_ref_mut.is_none() {
                    let mut all_assoc: Vec<(&[String], &str, &TypeExpr)> = assoc_bounds
                        .iter()
                        .map(|(tp, an, rhs)| (tp.as_slice(), an.as_str(), rhs))
                        .collect();
                    for (lhs_te, tp, an, rhs) in where_assoc_bounds {
                        if let TypeExprKind::Path { segs: ls, args: la } = &lhs_te.kind
                            && ls.len() == 1
                            && la.is_empty()
                            && ls[0] == *pname
                        {
                            all_assoc.push((tp.as_slice(), an.as_str(), rhs));
                        }
                    }
                    for (tpath, aname, rhs_ty) in all_assoc {
                        if aname == "Item"
                            && tpath.last().is_some_and(|s| {
                                matches!(
                                    s.as_str(),
                                    "IntoIterator"
                                        | "Iterator"
                                        | "DoubleEndedIterator"
                                        | "ExactSizeIterator"
                                        | "FusedIterator"
                                        | "SliceLike"
                                )
                            })
                        {
                            let item_ty = self
                                .try_resolve_under(
                                    rhs_ty, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                                )
                                .or_else(|| {
                                    if self.infer_for_iter_elem_ty(arg, false).is_some() {
                                        return None;
                                    }
                                    let TypeExprKind::Path {
                                        segs: rsegs,
                                        args: rargs,
                                    } = &rhs_ty.kind
                                    else {
                                        return None;
                                    };
                                    if rsegs.len() != 1 || !rargs.is_empty() {
                                        return None;
                                    }
                                    let item_gp = &rsegs[0];
                                    for ogp in generics {
                                        if let GenericParam::Type {
                                            name: oname,
                                            trait_bound_args: otba,
                                            ..
                                        } = ogp
                                            && oname == item_gp
                                        {
                                            for (btpath, btargs) in otba {
                                                if matches!(
                                                    btpath.last().map(String::as_str),
                                                    Some("Borrow" | "AsRef" | "Into")
                                                ) && let Some(GenericArg::Type(bte)) =
                                                    btargs.first()
                                                    && let Some(bt) = self.try_resolve_under(
                                                        bte, tpl_mod, tpl_self, base_subst,
                                                        inf_types, inf_consts,
                                                    )
                                                {
                                                    return Some(bt);
                                                }
                                            }
                                        }
                                    }
                                    None
                                });
                            if let Some(item_ty) = item_ty
                                && let Some(hint) = self.infer_iter_expr_hint(arg, item_ty)
                            {
                                return Some(hint);
                            }
                        } else if aname == "IntoIter"
                            && tpath.last().is_some_and(|s| s == "IntoIterator")
                            && let TypeExprKind::Path {
                                segs: rsegs,
                                args: rargs,
                            } = &rhs_ty.kind
                            && rsegs.len() == 1
                            && rargs.is_empty()
                        {
                            let iter_gp = &rsegs[0];
                            for ogp in generics {
                                if let GenericParam::Type {
                                    name: oname,
                                    assoc_bounds: oab,
                                    ..
                                } = ogp
                                    && oname == iter_gp
                                {
                                    for (otpath, oaname, oate) in oab {
                                        if oaname == "Item"
                                            && otpath.last().is_some_and(|s| {
                                                s == "Iterator" || s == "IntoIterator"
                                            })
                                            && let Some(item_ty) = self.try_resolve_under(
                                                oate, tpl_mod, tpl_self, base_subst, inf_types,
                                                inf_consts,
                                            )
                                            && let Some(hint) =
                                                self.infer_iter_expr_hint(arg, item_ty)
                                        {
                                            return Some(hint);
                                        }
                                    }
                                }
                            }
                        } else if aname == "Item::Upcast"
                            && tpath.last().is_some_and(|s| s == "IntoIterator")
                            && let ExprKind::Array(es) = &arg.kind
                            && !es.is_empty()
                            && self.quick_infer_expr_ty(arg).is_none()
                            && let Some(interner_ty) = self.try_resolve_under(
                                rhs_ty, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                            )
                            && let Some(target_te) =
                                assoc_bounds.iter().find_map(|(tp2, an2, r2)| {
                                    (tp2 == tpath && an2 == "Item::Upcast::target").then_some(r2)
                                })
                            && let Some(target_ty) = self.try_resolve_under(
                                target_te, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                            )
                            && let Some(upcast_from_tid) =
                                self.sema.traits.iter().enumerate().find_map(|(i, tr)| {
                                    (tr.decl.name == "UpcastFrom").then_some(TraitId(i as u32))
                                })
                        {
                            // Match outer generic constructor (e.g. `Binder::dummy(PredicateKind::Ambiguous)`)
                            // against `impl UpcastFrom<I, FromTy> for TargetTy`.
                            let outer_gid_and_inner: Option<(
                                GenericTypeId,
                                Option<GenericTypeId>,
                            )> = match &es[0].kind {
                                ExprKind::Call {
                                    callee,
                                    args: cargs,
                                } => {
                                    if let ExprKind::Path { segs: csegs, .. } = &callee.kind
                                        && csegs.len() >= 2
                                        && let Some(og) = self
                                            .sema
                                            .resolve_generic_type_path(
                                                &csegs[..csegs.len() - 1],
                                                self.mod_id,
                                            )
                                            .map(|g| self.unwrap_generic_type_alias(g))
                                    {
                                        let inner_g = cargs.first().and_then(|ca| {
                                            let ExprKind::Path { segs: isegs, .. } = &ca.kind
                                            else {
                                                return None;
                                            };
                                            if isegs.len() >= 2 {
                                                self.sema
                                                    .resolve_generic_type_path(
                                                        &isegs[..isegs.len() - 1],
                                                        self.mod_id,
                                                    )
                                                    .map(|g| self.unwrap_generic_type_alias(g))
                                            } else {
                                                None
                                            }
                                        });
                                        Some((og, inner_g))
                                    } else {
                                        None
                                    }
                                }
                                ExprKind::Path { segs: csegs, .. } if csegs.len() >= 2 => self
                                    .sema
                                    .resolve_generic_type_path(
                                        &csegs[..csegs.len() - 1],
                                        self.mod_id,
                                    )
                                    .map(|g| (self.unwrap_generic_type_alias(g), None)),
                                _ => None,
                            };
                            if let Some((want_outer_gid, want_inner_gid)) = outer_gid_and_inner {
                                self.sema.sync_trait_impl_index();
                                let idxs = self
                                    .sema
                                    .trait_impls_by_trait
                                    .get(&upcast_from_tid)
                                    .cloned()
                                    .unwrap_or_default();
                                let mut matched_from: Option<TypeId> = None;
                                let mut ambig = false;
                                for ti_idx in idxs {
                                    let (imp_mod, imp_gens, imp_target, imp_targs) = {
                                        let imp = &self.sema.trait_impls[ti_idx];
                                        (
                                            imp.mod_id,
                                            imp.block.generics.clone(),
                                            imp.block.target.clone(),
                                            imp.block
                                                .trait_path
                                                .as_ref()
                                                .map_or_else(Vec::new, |(_, a)| a.clone()),
                                        )
                                    };
                                    if imp_targs.len() != 2 {
                                        continue;
                                    }
                                    let (GenericArg::Type(i_te), GenericArg::Type(from_te)) =
                                        (&imp_targs[0], &imp_targs[1])
                                    else {
                                        continue;
                                    };
                                    let mut ti_t = BTreeMap::new();
                                    let mut ti_c = BTreeMap::new();
                                    self.sema.unify_type_expr(
                                        &imp_target,
                                        target_ty,
                                        &imp_gens,
                                        &mut ti_t,
                                        &mut ti_c,
                                        imp_mod,
                                        None,
                                    );
                                    self.sema.unify_type_expr(
                                        i_te,
                                        interner_ty,
                                        &imp_gens,
                                        &mut ti_t,
                                        &mut ti_c,
                                        imp_mod,
                                        None,
                                    );
                                    let Some(res_target) = self.try_resolve_under(
                                        &imp_target,
                                        imp_mod,
                                        None,
                                        None,
                                        &ti_t,
                                        &ti_c,
                                    ) else {
                                        continue;
                                    };
                                    if res_target != target_ty {
                                        continue;
                                    }
                                    let Some(res_i) = self
                                        .try_resolve_under(i_te, imp_mod, None, None, &ti_t, &ti_c)
                                    else {
                                        continue;
                                    };
                                    if res_i != interner_ty {
                                        continue;
                                    }
                                    let Some(res_from) = self.try_resolve_under(
                                        from_te, imp_mod, None, None, &ti_t, &ti_c,
                                    ) else {
                                        continue;
                                    };
                                    let Some((fgid, fmargs)) =
                                        self.sema.mono_type_origin.get(&res_from)
                                    else {
                                        continue;
                                    };
                                    if *fgid != want_outer_gid {
                                        continue;
                                    }
                                    if let Some(wig) = want_inner_gid {
                                        let has_inner = fmargs.iter().any(|ma| {
                                            matches!(ma, MonoArg::Type(mt) if self
                                                .sema
                                                .mono_type_origin
                                                .get(mt)
                                                .is_some_and(|(mg, _)| *mg == wig))
                                        });
                                        if !has_inner {
                                            continue;
                                        }
                                    }
                                    if let Some(prev) = matched_from {
                                        if prev != res_from {
                                            ambig = true;
                                            break;
                                        }
                                    } else {
                                        matched_from = Some(res_from);
                                    }
                                }
                                if !ambig && let Some(from_ty) = matched_from {
                                    return Some(
                                        self.sema.types.intern_array(from_ty, es.len() as u64),
                                    );
                                }
                            }
                        }
                    }
                }
                for (tpath, targs) in trait_bound_args {
                    let tlast = tpath.last().map(String::as_str);
                    if tlast == Some("Upcast")
                        && targs.len() == 2
                        && let GenericArg::Type(i_te) = &targs[0]
                        && let Some(interner_ty) = self.try_resolve_under(
                            i_te, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                        )
                    {
                        let var_segs: Option<&[String]> = match &arg.kind {
                            ExprKind::Path {
                                segs,
                                parent_ty_args,
                                ty_args,
                            } if segs.len() >= 2
                                && parent_ty_args.is_empty()
                                && ty_args.is_empty() =>
                            {
                                Some(segs)
                            }
                            ExprKind::Call { callee, .. } => match &callee.kind {
                                ExprKind::Path {
                                    segs,
                                    parent_ty_args,
                                    ty_args,
                                } if segs.len() >= 2
                                    && parent_ty_args.is_empty()
                                    && ty_args.is_empty() =>
                                {
                                    Some(segs)
                                }
                                _ => None,
                            },
                            _ => None,
                        };
                        if let Some(vsegs) = var_segs
                            && let Some((egid, _)) = self
                                .sema
                                .resolve_generic_enum_variant_path(vsegs, self.mod_id)
                            && self.sema.generic_types[egid.0 as usize].generics.len() == 1
                            && matches!(
                                self.sema.generic_types[egid.0 as usize].generics[0],
                                GenericParam::Type { .. }
                            )
                            && let Ok(ety) = self.sema.instantiate_generic_type_mono(
                                egid,
                                vec![MonoArg::Type(interner_ty)],
                                arg.span,
                            )
                        {
                            return Some(ety);
                        }
                    }
                    if tlast == Some("Into")
                        && targs.len() == 1
                        && let ExprKind::Range {
                            start: Some(lo),
                            end: Some(hi),
                            inclusive,
                        } = &arg.kind
                        && (is_untyped_int_expr(lo) || is_untyped_int_expr(hi))
                        && let GenericArg::Type(tgt_te) = &targs[0]
                        && let Some(target_ty) = self.try_resolve_under(
                            tgt_te, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                        )
                        && let Some(from_tid) = self.sema.core_trait_id("convert", "From")
                    {
                        let want_range_name = if *inclusive {
                            "RangeInclusive"
                        } else {
                            "Range"
                        };
                        self.sema.sync_trait_impl_index();
                        let idxs = self.sema.collect_trait_impl_candidates(from_tid, target_ty);
                        let mut uniq_range: Option<TypeId> = None;
                        let mut ambig = false;
                        for ti_idx in idxs {
                            let (imp_mod, imp_gens, imp_target, imp_targs) = {
                                let imp = &self.sema.trait_impls[ti_idx];
                                (
                                    imp.mod_id,
                                    imp.block.generics.clone(),
                                    imp.block.target.clone(),
                                    imp.block
                                        .trait_path
                                        .as_ref()
                                        .map_or_else(Vec::new, |(_, a)| a.clone()),
                                )
                            };
                            if !imp_gens.is_empty() || imp_targs.len() != 1 {
                                continue;
                            }
                            let GenericArg::Type(src_te) = &imp_targs[0] else {
                                continue;
                            };
                            let saved = core::mem::take(&mut self.sema.subst_stack);
                            let tgt_ok = self.sema.resolve_type(&imp_target, imp_mod, None).ok()
                                == Some(target_ty);
                            let src_ty_opt = if tgt_ok {
                                self.sema.resolve_type(src_te, imp_mod, None).ok()
                            } else {
                                None
                            };
                            self.sema.subst_stack = saved;
                            if let Some(src_ty) = src_ty_opt
                                && let Some((rgid, rmargs)) =
                                    self.sema.mono_type_origin.get(&src_ty)
                                && self.sema.generic_types[rgid.0 as usize].name == want_range_name
                                && let Some(&MonoArg::Type(et)) = rmargs.first()
                                && self.sema.types.is_int(et)
                            {
                                if let Some(prev) = uniq_range {
                                    if prev != src_ty {
                                        ambig = true;
                                        break;
                                    }
                                } else {
                                    uniq_range = Some(src_ty);
                                }
                            }
                        }
                        if !ambig && let Some(rty) = uniq_range {
                            return Some(rty);
                        }
                    }
                    if tlast == Some("Into")
                        && targs.len() == 1
                        && let ExprKind::Call {
                            callee: cowl_callee,
                            args: cowl_args,
                        } = &arg.kind
                        && cowl_args.len() == 1
                        && let ExprKind::Path {
                            segs: csegs,
                            parent_ty_args: cpa,
                            ty_args: cta,
                        } = &cowl_callee.kind
                        && cpa.is_empty()
                        && cta.is_empty()
                        && csegs.len() >= 2
                        && csegs[csegs.len() - 2] == "Cow"
                        && matches!(csegs.last().map(String::as_str), Some("Borrowed" | "Owned"))
                        && let GenericArg::Type(tgt_te) = &targs[0]
                        && let Some(target_ty) = self.try_resolve_under(
                            tgt_te, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                        )
                        && self
                            .sema
                            .mono_type_origin
                            .get(&target_ty)
                            .is_some_and(|(cgid, _)| {
                                self.sema.generic_types[cgid.0 as usize].name == "Cow"
                            })
                    {
                        return Some(target_ty);
                    }
                    if pte_ref_mut.is_none()
                        && !targs.is_empty()
                        && (super::ast_util::is_untyped_float_expr(arg) || is_untyped_int_expr(arg))
                        && let Some(btid) = self.sema.resolve_trait_path(tpath, tpl_mod)
                    {
                        let mut resolved_bt: Vec<TypeId> = Vec::with_capacity(targs.len());
                        let mut all_bt_ok = true;
                        for ga in targs {
                            if let GenericArg::Type(ate) = ga
                                && let Some(at) = self.try_resolve_under(
                                    ate, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                                )
                            {
                                resolved_bt.push(at);
                            } else {
                                all_bt_ok = false;
                                break;
                            }
                        }
                        if all_bt_ok && !resolved_bt.is_empty() {
                            let cands: &[TypeId] = if super::ast_util::is_untyped_float_expr(arg) {
                                &[TY_F32, TY_F64]
                            } else {
                                &[
                                    TY_U8, TY_U16, TY_U32, TY_U64, TY_U128, TY_USIZE, TY_I8,
                                    TY_I16, TY_I32, TY_I64, TY_I128, TY_ISIZE,
                                ]
                            };
                            let mut uniq_num: Option<TypeId> = None;
                            let mut multi_num = false;
                            for &ct in cands {
                                if self
                                    .sema
                                    .type_implements_trait_with_args(ct, btid, &resolved_bt)
                                {
                                    if uniq_num.is_some() {
                                        multi_num = true;
                                        break;
                                    }
                                    uniq_num = Some(ct);
                                }
                            }
                            if !multi_num && let Some(ct) = uniq_num {
                                return Some(ct);
                            }
                        }
                    }
                }
                if !is_vec_new && !is_empty_arr && untyped_int_arr_len.is_none() {
                    continue;
                }
                for (tpath, targs) in trait_bound_args {
                    let tlast = tpath.last().map(String::as_str);
                    if matches!(tlast, Some("Into" | "AsRef"))
                        && let Some(GenericArg::Type(target_te)) = targs.first()
                        && let Some(target_ty) = self.try_resolve_under(
                            target_te, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                        )
                    {
                        if let Some(alen) = untyped_int_arr_len {
                            if let TypeKind::Slice(elem_ty) = self.sema.types.get(target_ty).clone()
                                && self.sema.types.is_int(elem_ty)
                            {
                                let arr = self.sema.types.intern_array(elem_ty, alen);
                                return Some(match pte_ref_mut {
                                    Some(rm) => self.sema.types.intern_ref(rm, arr),
                                    None => arr,
                                });
                            }
                            continue;
                        }
                        if is_empty_arr {
                            if let TypeKind::Slice(elem_ty) = self.sema.types.get(target_ty).clone()
                            {
                                if let Some(rm) = empty_slice_ref_mut {
                                    let sl = self.sema.types.intern_slice(elem_ty);
                                    return Some(self.sema.types.intern_ref(rm, sl));
                                }
                                let arr = self.sema.types.intern_array(elem_ty, 0);
                                return Some(match pte_ref_mut.or(empty_arr_ref_mut) {
                                    Some(rm) => self.sema.types.intern_ref(rm, arr),
                                    None => arr,
                                });
                            }
                            continue;
                        }
                        if self.sema.vec_elem_ty(target_ty).is_some() {
                            return Some(target_ty);
                        }
                        let elem_opt = match self.sema.types.get(target_ty).clone() {
                            TypeKind::Slice(e) => Some(e),
                            _ => self
                                .sema
                                .box_inner_ty(target_ty)
                                .and_then(|bi| match self.sema.types.get(bi) {
                                    TypeKind::Slice(e) => Some(*e),
                                    _ => None,
                                })
                                .or_else(|| {
                                    let (cgid, margs) =
                                        self.sema.mono_type_origin.get(&target_ty)?;
                                    if self.sema.generic_types[cgid.0 as usize].name == "Cow"
                                        && let Some(&MonoArg::Type(inner_t)) = margs.first()
                                        && let TypeKind::Slice(e) = *self.sema.types.get(inner_t)
                                    {
                                        Some(e)
                                    } else {
                                        None
                                    }
                                }),
                        };
                        if let Some(elem_ty) = elem_opt
                            && let Ok(vt) = self.sema.instantiate_generic_type_mono(
                                vgid,
                                vec![MonoArg::Type(elem_ty)],
                                arg.span,
                            )
                        {
                            return Some(vt);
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
            let crate::rust::sema::generics::GenericTypeKind::Alias(aliased) = tpl.kind else {
                break;
            };
            let mut map = BTreeMap::new();
            for (gp, ga) in tpl.generics.iter().zip(args.iter()) {
                if let (GenericParam::Type { name, .. }, GenericArg::Type(ate)) = (gp, ga) {
                    map.insert(name.clone(), ate.clone());
                }
            }
            for gp in tpl.generics.iter().skip(args.len()) {
                if let GenericParam::Type {
                    name,
                    default: Some(def_te),
                    ..
                } = gp
                {
                    let resolved_def = subst_te(def_te, &map);
                    map.insert(name.clone(), resolved_def);
                }
            }
            cur_mod = tpl.mod_id;
            cur_te = subst_te(&aliased, &map);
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
                TypeExprKind::Qualified { .. } => true,
                _ => false,
            }
        }
        if generics.iter().any(|gp| match gp {
            GenericParam::Type { name, .. } => {
                !inf_types.contains_key(name)
                    && !base_subst.is_some_and(|s| s.types.contains_key(name))
                    && super::ast_util::type_expr_mentions_ident(te, name)
            }
            GenericParam::Const { name, .. } => {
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
            GenericParam::Type { name, .. } => !inf_types.contains_key(name),
            GenericParam::Const { name, .. } => !inf_consts.contains_key(name),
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
                ItemKind::TypeAlias { name, ty, .. } if name == "Target" => Some(ty.clone()),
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
                                        GenericParam::Type { name, trait_bounds, .. }
                                            if name == &segs[0]
                                                && !trait_bounds
                                                    .iter()
                                                    .any(|tb| tb.last().map(String::as_str) == Some("?Sized"))
                                    ))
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
                if let GenericParam::Type {
                    name, assoc_bounds, ..
                } = gp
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
            if let GenericParam::Type {
                name, assoc_bounds, ..
            } = gp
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
                GenericParam::Type { name, default, .. } => {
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
                GenericParam::Const {
                    name, ty, default, ..
                } => {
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
    pub(super) fn closure_hint_for_param(
        &mut self,
        param_te: &TypeExpr,
        generics: &[GenericParam],
        tpl_mod: usize,
        tpl_self: Option<TypeId>,
        base_subst: Option<&SubstEnv>,
        inf_types: &BTreeMap<String, TypeId>,
        inf_consts: &BTreeMap<String, (i128, TypeId)>,
        ret_expected: Option<(&TypeExpr, TypeId)>,
    ) -> Option<(Vec<TypeId>, Option<TypeId>)> {
        let unwrapped = match &param_te.kind {
            TypeExprKind::Ref { inner, .. } => inner.as_ref(),
            _ => param_te,
        };
        if let TypeExprKind::Path { segs, args } = &unwrapped.kind
            && let Some(agid) = self.sema.resolve_generic_type_path(segs, tpl_mod)
            && let crate::rust::sema::generics::GenericTypeKind::Alias(aliased) =
                self.sema.generic_types[agid.0 as usize].kind.clone()
            && let TypeExprKind::FnPtr { params, ret, .. } = &aliased.kind
        {
            let alias_mod = self.sema.generic_types[agid.0 as usize].mod_id;
            let alias_gens = self.sema.generic_types[agid.0 as usize].generics.clone();
            let mut alias_inf_t = BTreeMap::new();
            let mut alias_inf_c = BTreeMap::new();
            for (gp, ga) in alias_gens.iter().zip(args.iter()) {
                match (gp, ga) {
                    (GenericParam::Type { name, .. }, GenericArg::Type(te)) => {
                        if let Some(t) = self.try_resolve_under_with_generics(
                            te, generics, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                        ) {
                            alias_inf_t.insert(name.clone(), t);
                        }
                    }
                    (GenericParam::Const { name, ty, .. }, GenericArg::Const(ce)) => {
                        let cty = self
                            .sema
                            .resolve_type(ty, alias_mod, None)
                            .unwrap_or(TY_USIZE);
                        if let Ok((cv, _)) =
                            self.sema.eval_const_expr(ce, Some(cty), tpl_mod, tpl_self)
                            && let Some(v) = cv.as_i128()
                        {
                            alias_inf_c.insert(name.clone(), (v, cty));
                        }
                    }
                    _ => {}
                }
            }
            let mut ps = Vec::with_capacity(params.len());
            let mut all_p = true;
            for p in params {
                if let Some(pt) =
                    self.try_resolve_under(p, alias_mod, None, None, &alias_inf_t, &alias_inf_c)
                {
                    ps.push(pt);
                } else {
                    all_p = false;
                    break;
                }
            }
            let r = match ret {
                None => Some(TY_UNIT),
                Some(r_te) => {
                    self.try_resolve_under(r_te, alias_mod, None, None, &alias_inf_t, &alias_inf_c)
                }
            };
            if all_p || r.is_some() {
                return Some((if all_p { ps } else { Vec::new() }, r));
            }
        }
        match &unwrapped.kind {
            TypeExprKind::Path { segs, args } if segs.len() == 1 && args.is_empty() => {
                let pname = &segs[0];
                if let Some(fb) = generics.iter().find_map(|g| match g {
                    GenericParam::Type {
                        name,
                        fn_bound: Some(fb),
                        ..
                    } if name == pname => Some(fb),
                    _ => None,
                }) {
                    let mut params = Vec::with_capacity(fb.params.len());
                    let mut all_params = true;
                    for p in &fb.params {
                        if let Some(pt) = self.try_resolve_under_with_generics(
                            p, generics, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                        ) {
                            params.push(pt);
                        } else {
                            all_params = false;
                            break;
                        }
                    }
                    let mut ret = match &fb.ret {
                        None => Some(TY_UNIT),
                        Some(r_te) => self.try_resolve_under_with_generics(
                            r_te, generics, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                        ),
                    };
                    if !fb.is_async
                        && ret.is_none()
                        && let Some(TypeExpr {
                            kind:
                                TypeExprKind::Path {
                                    segs: rsegs,
                                    args: rargs,
                                },
                            ..
                        }) = fb.ret.as_deref()
                        && rsegs.len() == 1
                        && rargs.is_empty()
                        && let Some(out_te) = generics.iter().find_map(|g| match g {
                            GenericParam::Type {
                                name, assoc_bounds, ..
                            } if name == &rsegs[0] => {
                                assoc_bounds.iter().find_map(|(tp, an, ate)| {
                                    (tp.last().map(String::as_str) == Some("Future")
                                        && an == "Output")
                                        .then_some(ate)
                                })
                            }
                            _ => None,
                        })
                        && let Some(out_ty) = self.try_resolve_under(
                            out_te, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                        )
                        && let Some(fut_tid) = self.sema.core_future_trait_id()
                    {
                        ret = Some(self.sema.types.intern_dyn_trait(DynTraitType {
                            trait_id: fut_tid.0 as usize,
                            name: String::from("Future"),
                            type_args: Vec::new(),
                            assoc_bindings: vec![(String::from("Output"), out_ty)],
                            fn_sig: None,
                        }));
                    }
                    if !all_params {
                        if let Some(r) = ret {
                            return Some((Vec::new(), Some(r)));
                        }
                        return None;
                    }
                    if fb.is_async {
                        ret = ret.and_then(|out_ty| {
                            let fut_tid = self.sema.core_future_trait_id()?;
                            Some(self.sema.types.intern_dyn_trait(DynTraitType {
                                trait_id: fut_tid.0 as usize,
                                name: String::from("Future"),
                                type_args: Vec::new(),
                                assoc_bindings: vec![(String::from("Output"), out_ty)],
                                fn_sig: None,
                            }))
                        });
                    }
                    if ret.is_none()
                        && let Some((decl_ret, exp_ty)) = ret_expected
                        && let TypeKind::DynTrait(dt) = self
                            .sema
                            .types
                            .get(self.sema.types.peel_single_field_wrappers(exp_ty))
                            .clone()
                        && let TypeExprKind::Path { segs: rsegs, .. } = &decl_ret.kind
                    {
                        if let Some(&(_, item_ty)) =
                            dt.assoc_bindings.iter().find(|(n, _)| n == "Item")
                        {
                            match rsegs.last().map(String::as_str) {
                                Some("Map") => ret = Some(item_ty),
                                Some("FilterMap") => {
                                    if let Some(ogid) = self.sema.core_option_gid()
                                        && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                                            ogid,
                                            vec![MonoArg::Type(item_ty)],
                                            param_te.span,
                                        )
                                    {
                                        ret = Some(ot);
                                    }
                                }
                                _ => {}
                            }
                        } else if rsegs.last().map(String::as_str) == Some("PollFn")
                            && let Some(&(_, out_ty)) =
                                dt.assoc_bindings.iter().find(|(n, _)| n == "Output")
                            && let Some(pgid) = self.sema.core_poll_gid()
                            && let Ok(pt) = self.sema.instantiate_generic_type_mono(
                                pgid,
                                vec![MonoArg::Type(out_ty)],
                                param_te.span,
                            )
                        {
                            ret = Some(pt);
                        }
                    }
                    if ret.is_none()
                        && let Some(out_ty) = self.arg_future_output
                        && let Some(fb_ret) = fb.ret.as_deref()
                        && let TypeExprKind::Path {
                            segs: frs,
                            args: fra,
                        } = &fb_ret.kind
                        && frs.last().map(String::as_str) == Some("Poll")
                        && fra.len() == 1
                        && let Some(pgid) = self.sema.core_poll_gid()
                        && let Ok(pt) = self.sema.instantiate_generic_type_mono(
                            pgid,
                            vec![MonoArg::Type(out_ty)],
                            param_te.span,
                        )
                    {
                        ret = Some(pt);
                    }
                    return Some((params, ret));
                }
                // Check blanket trait impls with a `Fn*` bound (e.g. `impl<F: FnOnce(TokenMarker) -> T> Peek for F`).
                let tbounds: Vec<Vec<String>> = generics
                    .iter()
                    .find_map(|g| match g {
                        GenericParam::Type {
                            name, trait_bounds, ..
                        } if name == pname => Some(trait_bounds.clone()),
                        _ => None,
                    })
                    .unwrap_or_default();
                self.sema.sync_trait_impl_index();
                for tb in &tbounds {
                    let Some(req_tid) = self.sema.resolve_trait_path(tb, tpl_mod) else {
                        continue;
                    };
                    let Some(idxs) = self
                        .sema
                        .trait_fn_bound_blanket_impls
                        .get(&req_tid)
                        .cloned()
                    else {
                        continue;
                    };
                    for idx in idxs {
                        let imp_mod = self.sema.trait_impls[idx].mod_id;
                        let imp_generics = self.sema.trait_impls[idx].block.generics.clone();
                        let imp_target = self.sema.trait_impls[idx].block.target.clone();
                        let TypeExprKind::Path {
                            segs: tsegs,
                            args: targs,
                        } = &imp_target.kind
                        else {
                            continue;
                        };
                        if tsegs.len() != 1 || !targs.is_empty() {
                            continue;
                        }
                        let bname = &tsegs[0];
                        if let Some(fb) = imp_generics.iter().find_map(|g| match g {
                            GenericParam::Type {
                                name,
                                fn_bound: Some(fb),
                                ..
                            } if name == bname => Some(fb.clone()),
                            _ => None,
                        }) {
                            let saved_subst = core::mem::take(&mut self.sema.subst_stack);
                            let mut params = Vec::with_capacity(fb.params.len());
                            let mut ok = true;
                            for p in &fb.params {
                                if let Ok(pt) = self.sema.resolve_type(p, imp_mod, None) {
                                    params.push(pt);
                                } else {
                                    ok = false;
                                    break;
                                }
                            }
                            let mut ret = if ok {
                                fb.ret
                                    .as_deref()
                                    .and_then(|r| self.sema.resolve_type(r, imp_mod, None).ok())
                            } else {
                                None
                            };
                            self.sema.subst_stack = saved_subst;
                            if ok && !params.is_empty() {
                                if ret.is_none()
                                    && let Some(r_te) = fb.ret.as_deref()
                                    && let Some((decl_ret, exp_ty)) = ret_expected
                                {
                                    let mut assoc_map = BTreeMap::new();
                                    for item in &self.sema.trait_impls[idx].block.items {
                                        if let ItemKind::TypeAlias { name, ty, .. } = &item.kind {
                                            assoc_map.insert(name.clone(), ty.clone());
                                        }
                                    }
                                    if !assoc_map.is_empty() {
                                        let (unify_mod, exp_ret_te) = self
                                            .expand_type_alias_for_unify(tpl_mod, decl_ret.clone());
                                        let rewritten = subst_param_assoc_in_type_expr(
                                            &exp_ret_te,
                                            pname,
                                            &assoc_map,
                                        );
                                        let mut imp_inf_types = BTreeMap::new();
                                        let mut imp_inf_consts = BTreeMap::new();
                                        self.sema.unify_type_expr(
                                            &rewritten,
                                            exp_ty,
                                            &imp_generics,
                                            &mut imp_inf_types,
                                            &mut imp_inf_consts,
                                            unify_mod,
                                            None,
                                        );
                                        if !imp_inf_types.is_empty() || !imp_inf_consts.is_empty() {
                                            ret = self.try_resolve_under(
                                                r_te,
                                                imp_mod,
                                                None,
                                                None,
                                                &imp_inf_types,
                                                &imp_inf_consts,
                                            );
                                        }
                                    }
                                }
                                return Some((params, ret));
                            }
                        }
                    }
                }
                None
            }
            TypeExprKind::FnPtr { params, ret, .. } => {
                let mut ps = Vec::with_capacity(params.len());
                let mut all_p = true;
                for p in params {
                    if let Some(pt) = self.try_resolve_under_with_generics(
                        p, generics, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                    ) {
                        ps.push(pt);
                    } else {
                        all_p = false;
                        break;
                    }
                }
                let r = match ret {
                    None => Some(TY_UNIT),
                    Some(r_te) => self.try_resolve_under_with_generics(
                        r_te, generics, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                    ),
                };
                if all_p || r.is_some() {
                    Some((if all_p { ps } else { Vec::new() }, r))
                } else {
                    None
                }
            }
            TypeExprKind::ImplFn(fb) => {
                let mut ps = Vec::with_capacity(fb.params.len());
                let mut all_p = true;
                for p in &fb.params {
                    if let Some(pt) = self.try_resolve_under_with_generics(
                        p, generics, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                    ) {
                        ps.push(pt);
                    } else {
                        all_p = false;
                        break;
                    }
                }
                let r = match &fb.ret {
                    None => Some(TY_UNIT),
                    Some(r_te) => self.try_resolve_under_with_generics(
                        r_te, generics, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                    ),
                };
                if all_p || r.is_some() {
                    Some((if all_p { ps } else { Vec::new() }, r))
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    #[allow(clippy::too_many_arguments, clippy::type_complexity)]
    pub(super) fn inner_closure_hint_for_param(
        &mut self,
        param_te: &TypeExpr,
        generics: &[GenericParam],
        where_trait_bounds: &[(TypeExpr, Vec<String>, Vec<GenericArg>)],
        tpl_mod: usize,
        tpl_self: Option<TypeId>,
        base_subst: Option<&SubstEnv>,
        inf_types: &BTreeMap<String, TypeId>,
        inf_consts: &BTreeMap<String, (i128, TypeId)>,
    ) -> (Option<(Vec<TypeId>, Option<TypeId>)>, Option<TypeId>) {
        let unwrapped = match &param_te.kind {
            TypeExprKind::Ref { inner, .. } => inner.as_ref(),
            _ => param_te,
        };
        let find_fn_bound = |pname: &str| -> Option<&FnBound> {
            generics
                .iter()
                .find_map(|g| match g {
                    GenericParam::Type {
                        name,
                        fn_bound: Some(fb),
                        ..
                    } if name == pname => Some(fb),
                    _ => None,
                })
                .or_else(|| {
                    where_trait_bounds.iter().find_map(|(lhs, tp, ta)| {
                        if tp.len() == 1
                            && tp[0] == "__fn_bound"
                            && matches!(
                                &lhs.kind,
                                TypeExprKind::Path { segs: lsegs, args: largs }
                                    if lsegs.len() == 1
                                        && largs.is_empty()
                                        && lsegs[0] == pname
                            )
                            && let Some(GenericArg::Type(TypeExpr {
                                kind: TypeExprKind::ImplFn(fb),
                                ..
                            })) = ta.first()
                        {
                            Some(fb)
                        } else {
                            None
                        }
                    })
                })
        };
        let extract_result_err = |this: &mut Self, ir_te: &TypeExpr| -> Option<TypeId> {
            let TypeExprKind::Path {
                segs: rsegs,
                args: rargs,
            } = &ir_te.kind
            else {
                return None;
            };
            if rsegs.last().map(String::as_str) == Some("Result")
                && rargs.len() == 2
                && let GenericArg::Type(err_te) = &rargs[1]
            {
                return this.try_resolve_under(
                    err_te, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                );
            }
            if rargs.len() == 1
                && let Some(agid) = this.sema.resolve_generic_type_path(rsegs, tpl_mod)
                && let crate::rust::sema::generics::GenericTypeKind::Alias(aliased) =
                    this.sema.generic_types[agid.0 as usize].kind.clone()
                && let alias_mod = this.sema.generic_types[agid.0 as usize].mod_id
                && let alias_gens = this.sema.generic_types[agid.0 as usize].generics.clone()
                && let TypeExprKind::Path {
                    segs: asegs,
                    args: aargs,
                } = &aliased.kind
                && asegs.last().map(String::as_str) == Some("Result")
                && aargs.len() == 2
                && let GenericArg::Type(err_te) = &aargs[1]
            {
                return this
                    .sema
                    .resolve_type(err_te, alias_mod, None)
                    .ok()
                    .or_else(|| {
                        if let TypeExprKind::Path { segs: es, args: ea } = &err_te.kind
                            && es.len() == 1
                            && ea.is_empty()
                            && let Some(GenericParam::Type {
                                default: Some(def_te),
                                ..
                            }) = alias_gens.iter().find(|gp| {
                                matches!(gp, GenericParam::Type { name, .. } if name == &es[0])
                            })
                        {
                            this.sema.resolve_type(def_te, alias_mod, None).ok()
                        } else {
                            None
                        }
                    });
            }
            None
        };
        if let TypeExprKind::FnPtr {
            ret: Some(ret_te), ..
        } = &unwrapped.kind
        {
            return (None, extract_result_err(self, ret_te));
        }
        let outer_fb: Option<&FnBound> = match &unwrapped.kind {
            TypeExprKind::ImplFn(fb) => Some(fb),
            TypeExprKind::Path { segs, args } if segs.len() == 1 && args.is_empty() => {
                find_fn_bound(&segs[0])
            }
            _ => None,
        };
        let Some(ret_te) = outer_fb.and_then(|fb| fb.ret.as_deref()) else {
            return (None, None);
        };
        let inner_fb_opt: Option<&FnBound> = match &ret_te.kind {
            TypeExprKind::ImplFn(fb) => Some(fb),
            TypeExprKind::Path { segs, args } if segs.len() == 1 && args.is_empty() => {
                find_fn_bound(&segs[0])
            }
            _ => None,
        };
        let Some(inner_fb) = inner_fb_opt else {
            return (None, extract_result_err(self, ret_te));
        };
        let inner_csig = self.closure_hint_for_param(
            &TypeExpr {
                kind: TypeExprKind::ImplFn(inner_fb.clone()),
                span: ret_te.span,
            },
            generics,
            tpl_mod,
            tpl_self,
            base_subst,
            inf_types,
            inf_consts,
            None,
        );
        let inner_err = inner_fb
            .ret
            .as_deref()
            .and_then(|ir_te| extract_result_err(self, ir_te));
        (inner_csig, inner_err)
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
                ..
            } if name == "self" => Some((false, false)),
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
                                args: Vec::new(),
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

        let incoming_closure_sig = if matches!(
            decl.ret.as_ref().map(|r| &r.kind),
            Some(TypeExprKind::ImplFn(_))
        ) {
            self.expected_closure_sig.take()
        } else {
            None
        };
        let incoming_rpit_assoc = if matches!(
            decl.ret.as_ref().map(|r| &r.kind),
            Some(TypeExprKind::ImplTrait { assoc_bounds, .. }) if !assoc_bounds.is_empty()
        ) {
            self.expected_rpit_assoc.take()
        } else {
            None
        };
        let mut inf_types = BTreeMap::new();
        let mut inf_consts = BTreeMap::new();
        self.bind_explicit_generic_args(
            &decl.generics,
            explicit_ty_args,
            &mut inf_types,
            &mut inf_consts,
            tpl_mod,
            span,
        )?;
        if let Some((ref itrait, ref iassoc, ity)) = incoming_rpit_assoc
            && let Some(TypeExpr {
                kind: TypeExprKind::ImplTrait { assoc_bounds, .. },
                ..
            }) = &decl.ret
        {
            if let Some(isub) = impl_subst {
                self.sema.push_subst(isub.clone());
            }
            for (abp, aname, ate) in assoc_bounds {
                if abp.last().map(String::as_str) == Some(itrait.as_str()) && aname == iassoc {
                    self.sema.unify_type_expr(
                        ate,
                        ity,
                        &decl.generics,
                        &mut inf_types,
                        &mut inf_consts,
                        tpl_mod,
                        self_ty,
                    );
                }
            }
            if impl_subst.is_some() {
                self.sema.pop_subst();
            }
        }
        if let Some((ref ics_params, ics_ret)) = incoming_closure_sig
            && let Some(TypeExpr {
                kind: TypeExprKind::ImplFn(fb),
                ..
            }) = &decl.ret
        {
            if let Some(isub) = impl_subst {
                self.sema.push_subst(isub.clone());
            }
            for (pte, &pt) in fb.params.iter().zip(ics_params.iter()) {
                self.sema.unify_type_expr(
                    pte,
                    pt,
                    &decl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    tpl_mod,
                    self_ty,
                );
            }
            if let (Some(rte), Some(rt)) = (fb.ret.as_deref(), ics_ret) {
                let (umod, exp_rt) = self.expand_type_alias_for_unify(tpl_mod, rte.clone());
                self.sema.unify_type_expr(
                    &exp_rt,
                    rt,
                    &decl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    tpl_mod,
                    self_ty,
                );
                if umod != tpl_mod {
                    self.sema.unify_type_expr(
                        &exp_rt,
                        rt,
                        &decl.generics,
                        &mut inf_types,
                        &mut inf_consts,
                        umod,
                        self_ty,
                    );
                }
            }
            if impl_subst.is_some() {
                self.sema.pop_subst();
            }
        }
        // Infer `B` in `iter.collect::<Vec<_>>()` / `iter.try_collect::<IndexVec<_, _>>()` /
        // `iter.partition::<Vec<_>, _>(...)` and `T` in `iter.cloned()` / `iter.copied()`
        // from `<Self as Iterator>::Item`.
        if let Some(st) = self_ty
            && ((args.is_empty()
                && matches!(
                    decl.name.as_str(),
                    "collect" | "try_collect" | "cloned" | "copied"
                ))
                || (args.len() == 1 && decl.name == "partition"))
            && let Some(item_ty) = self
                .sema
                .core_trait_id("iter", "Iterator")
                .and_then(|iter_tid| self.sema.resolve_assoc_type(st, Some(iter_tid), "Item"))
                .or_else(|| {
                    if decl.name == "collect"
                        && let Some((gid, margs)) = self.sema.mono_type_origin.get(&st)
                        && self.sema.generic_types[gid.0 as usize].name == "UnordItems"
                        && let Some(MonoArg::Type(t)) = margs.first()
                    {
                        Some(*t)
                    } else {
                        None
                    }
                })
        {
            if decl.name == "try_collect"
                && let Some(GenericParam::Type {
                    name: collect_gp, ..
                }) = decl.generics.first()
                && !inf_types.contains_key(collect_gp)
            {
                let try_out_ty = self
                    .sema
                    .core_trait_id("ops", "Try")
                    .and_then(|try_tid| {
                        self.sema
                            .resolve_assoc_type(item_ty, Some(try_tid), "Output")
                    })
                    .unwrap_or(item_ty);
                let exp_ok = expected
                    .and_then(|e| {
                        self.sema.core_trait_id("ops", "Try").and_then(|try_tid| {
                            self.sema.resolve_assoc_type(e, Some(try_tid), "Output")
                        })
                    })
                    .or(self.try_ok_hint);
                if let Some(GenericArg::Type(TypeExpr {
                    kind: TypeExprKind::Path { segs, args: pargs },
                    ..
                })) = explicit_ty_args.first()
                    && (pargs.len() == 1 || pargs.len() == 2)
                    && pargs
                        .iter()
                        .any(|a| matches!(a, GenericArg::Type(te) if type_expr_has_infer(te)))
                    && let Some(gid) = self.sema.resolve_generic_type_path(segs, self.mod_id)
                {
                    let unwrapped_gid = self.unwrap_generic_type_alias(gid);
                    if let Some(eo) = exp_ok
                        && self.sema.mono_type_origin.get(&eo).is_some_and(|&(eg, _)| {
                            self.unwrap_generic_type_alias(eg) == unwrapped_gid
                        })
                    {
                        inf_types.insert(collect_gp.clone(), eo);
                    } else if pargs.len() == 1 {
                        let inner_arg = if let Some(GenericArg::Type(TypeExpr {
                            kind: TypeExprKind::Slice(inner),
                            ..
                        })) = pargs.first()
                            && matches!(inner.kind, TypeExprKind::Infer)
                        {
                            self.sema.types.intern_slice(try_out_ty)
                        } else if let Some(GenericArg::Type(TypeExpr {
                            kind: TypeExprKind::Array(elem, len),
                            ..
                        })) = pargs.first()
                            && matches!(elem.kind, TypeExprKind::Infer)
                            && let Ok((cv, _)) = self.sema.eval_const_expr(
                                len,
                                Some(TY_USIZE),
                                self.mod_id,
                                self.self_ty,
                            )
                            && let Some(n) = cv.as_i128()
                            && n >= 0
                        {
                            self.sema.types.intern_array(try_out_ty, n as u64)
                        } else if matches!(
                            self.sema.generic_types[unwrapped_gid.0 as usize]
                                .name
                                .as_str(),
                            "Box" | "Rc" | "Arc"
                        ) && matches!(
                            pargs.first(),
                            Some(GenericArg::Type(TypeExpr {
                                kind: TypeExprKind::Infer,
                                ..
                            }))
                        ) {
                            self.sema.types.intern_slice(try_out_ty)
                        } else {
                            try_out_ty
                        };
                        let mut margs = vec![MonoArg::Type(inner_arg)];
                        let g_params = self.sema.generic_types[gid.0 as usize].generics.clone();
                        let g_mod = self.sema.generic_types[gid.0 as usize].mod_id;
                        for gp in g_params.iter().skip(1) {
                            if let GenericParam::Type {
                                default: Some(d), ..
                            } = gp
                                && let Ok(dt) = self.sema.resolve_type(d, g_mod, None)
                            {
                                margs.push(MonoArg::Type(dt));
                            }
                        }
                        if let Ok(cty) = self.sema.instantiate_generic_type_mono(gid, margs, span) {
                            inf_types.insert(collect_gp.clone(), cty);
                        }
                    } else if pargs.len() == 2
                        && let TypeKind::Tuple(tt) = self.sema.types.get(try_out_ty).clone()
                        && tt.elems.len() == 2
                    {
                        let mut pair = Vec::with_capacity(2);
                        let mut ok = true;
                        for (pa, &et) in pargs.iter().zip(tt.elems.iter()) {
                            match pa {
                                GenericArg::Type(te) if type_expr_has_infer(te) => {
                                    pair.push(MonoArg::Type(et));
                                }
                                GenericArg::Type(te) => {
                                    if let Ok(rt) =
                                        self.sema.resolve_type(te, self.mod_id, self.self_ty)
                                    {
                                        pair.push(MonoArg::Type(rt));
                                    } else {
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
                            let g_params = self.sema.generic_types[gid.0 as usize].generics.clone();
                            let g_mod = self.sema.generic_types[gid.0 as usize].mod_id;
                            for gp in g_params.iter().skip(2) {
                                if let GenericParam::Type {
                                    default: Some(d), ..
                                } = gp
                                    && let Ok(dt) = self.sema.resolve_type(d, g_mod, None)
                                {
                                    pair.push(MonoArg::Type(dt));
                                }
                            }
                            if let Ok(cty) =
                                self.sema.instantiate_generic_type_mono(gid, pair, span)
                            {
                                inf_types.insert(collect_gp.clone(), cty);
                            }
                        }
                    } else if pargs.len() == 2
                        && let (GenericArg::Type(t0), GenericArg::Type(t1)) = (&pargs[0], &pargs[1])
                        && !type_expr_has_infer(t0)
                        && matches!(t1.kind, TypeExprKind::Infer)
                        && let Ok(rt0) = self.sema.resolve_type(t0, self.mod_id, self.self_ty)
                    {
                        let mut margs = vec![MonoArg::Type(rt0), MonoArg::Type(try_out_ty)];
                        let g_params = self.sema.generic_types[gid.0 as usize].generics.clone();
                        let g_mod = self.sema.generic_types[gid.0 as usize].mod_id;
                        for gp in g_params.iter().skip(2) {
                            if let GenericParam::Type {
                                default: Some(d), ..
                            } = gp
                                && let Ok(dt) = self.sema.resolve_type(d, g_mod, None)
                            {
                                margs.push(MonoArg::Type(dt));
                            }
                        }
                        if let Ok(cty) = self.sema.instantiate_generic_type_mono(gid, margs, span) {
                            inf_types.insert(collect_gp.clone(), cty);
                        }
                    }
                } else if explicit_ty_args.is_empty()
                    && let Some(eo) = exp_ok
                {
                    inf_types.insert(collect_gp.clone(), eo);
                }
            } else if matches!(decl.name.as_str(), "collect" | "partition")
                && let Some(GenericParam::Type {
                    name: collect_gp, ..
                }) = decl.generics.first()
                && !inf_types.contains_key(collect_gp)
            {
                if let Some(GenericArg::Type(TypeExpr {
                    kind: TypeExprKind::Path { segs, args: pargs },
                    ..
                })) = explicit_ty_args.first()
                    && (pargs.len() == 1 || pargs.len() == 2)
                    && pargs
                        .iter()
                        .any(|a| matches!(a, GenericArg::Type(te) if type_expr_has_infer(te)))
                    && let Some(gid) = self.sema.resolve_generic_type_path(segs, self.mod_id)
                {
                    let unwrapped_gid = self.unwrap_generic_type_alias(gid);
                    let is_res_or_opt = Some(unwrapped_gid) == self.sema.core_result_gid()
                        || Some(unwrapped_gid) == self.sema.core_option_gid();
                    let is_try_wrapper = is_res_or_opt
                        || self
                            .sema
                            .core_trait_id("ops", "Try")
                            .is_some_and(|try_tid| {
                                self.sema
                                    .resolve_assoc_type(item_ty, Some(try_tid), "Output")
                                    .is_some()
                            });
                    let exp_matches_item_err = expected.is_some_and(|exp_ty| {
                        if let Some((igid, imargs)) = self.sema.mono_type_origin.get(&item_ty)
                            && Some(self.unwrap_generic_type_alias(*igid))
                                == self.sema.core_result_gid()
                            && let Some(MonoArg::Type(item_err)) = imargs.get(1)
                            && let Some((egid, emargs)) = self.sema.mono_type_origin.get(&exp_ty)
                            && Some(self.unwrap_generic_type_alias(*egid))
                                == self.sema.core_result_gid()
                            && let Some(MonoArg::Type(exp_err)) = emargs.get(1)
                        {
                            item_err == exp_err
                        } else {
                            true
                        }
                    });
                    if !(is_res_or_opt && exp_matches_item_err) {
                        let mut margs: Option<Vec<MonoArg>> = None;
                        if pargs.len() == 1 {
                            let inner_arg = if let Some(GenericArg::Type(TypeExpr {
                                kind: TypeExprKind::Slice(inner),
                                ..
                            })) = pargs.first()
                                && matches!(inner.kind, TypeExprKind::Infer)
                            {
                                self.sema.types.intern_slice(item_ty)
                            } else if let Some(GenericArg::Type(TypeExpr {
                                kind: TypeExprKind::Array(elem, len),
                                ..
                            })) = pargs.first()
                                && matches!(elem.kind, TypeExprKind::Infer)
                                && let Ok((cv, _)) = self.sema.eval_const_expr(
                                    len,
                                    Some(TY_USIZE),
                                    self.mod_id,
                                    self.self_ty,
                                )
                                && let Some(n) = cv.as_i128()
                                && n >= 0
                            {
                                self.sema.types.intern_array(item_ty, n as u64)
                            } else if matches!(
                                self.sema.generic_types[unwrapped_gid.0 as usize]
                                    .name
                                    .as_str(),
                                "Box" | "Rc" | "Arc"
                            ) && matches!(
                                pargs.first(),
                                Some(GenericArg::Type(TypeExpr {
                                    kind: TypeExprKind::Infer,
                                    ..
                                }))
                            ) {
                                self.sema.types.intern_slice(item_ty)
                            } else if is_try_wrapper
                                && let Some((igid, imargs)) =
                                    self.sema.mono_type_origin.get(&item_ty).cloned()
                                && igid == unwrapped_gid
                                && let Some(MonoArg::Type(ok_t)) = imargs.first()
                            {
                                let nested = match pargs.first() {
                                    Some(GenericArg::Type(TypeExpr {
                                        kind: TypeExprKind::Infer,
                                        ..
                                    })) => self.try_ok_hint.or_else(|| {
                                        let (ep_mod, ep_te, _) =
                                            self.expected_partial_ty.clone()?;
                                        let TypeExprKind::Path {
                                            segs: esegs,
                                            args: eargs,
                                        } = &ep_te.kind
                                        else {
                                            return None;
                                        };
                                        let egid = self
                                            .sema
                                            .resolve_generic_type_path(esegs, ep_mod)?;
                                        if eargs.len() == 1 {
                                            let elem_arg = if let GenericArg::Type(TypeExpr {
                                                kind: TypeExprKind::Slice(si),
                                                ..
                                            }) = &eargs[0]
                                                && matches!(si.kind, TypeExprKind::Infer)
                                            {
                                                self.sema.types.intern_slice(*ok_t)
                                            } else {
                                                *ok_t
                                            };
                                            self.sema
                                                .instantiate_generic_type_mono(
                                                    egid,
                                                    vec![MonoArg::Type(elem_arg)],
                                                    span,
                                                )
                                                .ok()
                                        } else {
                                            None
                                        }
                                    }),
                                    Some(GenericArg::Type(TypeExpr {
                                        kind:
                                            TypeExprKind::Path {
                                                segs: csegs,
                                                args: cargs,
                                            },
                                        ..
                                    })) if (cargs.len() == 1 || cargs.len() == 2)
                                        && cargs.iter().any(|a| {
                                            matches!(a, GenericArg::Type(te) if type_expr_has_infer(te))
                                        })
                                        && let Some(cgid) = self
                                            .sema
                                            .resolve_generic_type_path(csegs, self.mod_id) =>
                                    {
                                        if cargs.len() == 1 {
                                            let elem_arg = if let GenericArg::Type(TypeExpr {
                                                kind: TypeExprKind::Slice(si),
                                                ..
                                            }) = &cargs[0]
                                                && matches!(si.kind, TypeExprKind::Infer)
                                            {
                                                self.sema.types.intern_slice(*ok_t)
                                            } else {
                                                *ok_t
                                            };
                                            self.sema
                                                .instantiate_generic_type_mono(
                                                    cgid,
                                                    vec![MonoArg::Type(elem_arg)],
                                                    span,
                                                )
                                                .ok()
                                        } else if let TypeKind::Tuple(tt) =
                                            self.sema.types.get(*ok_t).clone()
                                            && tt.elems.len() == 2
                                        {
                                            let mut pair = Vec::with_capacity(2);
                                            let mut pair_ok = true;
                                            for (ca, &et) in cargs.iter().zip(tt.elems.iter()) {
                                                match ca {
                                                    GenericArg::Type(TypeExpr {
                                                        kind: TypeExprKind::Infer,
                                                        ..
                                                    }) => pair.push(MonoArg::Type(et)),
                                                    GenericArg::Type(te)
                                                        if !type_expr_has_infer(te) =>
                                                    {
                                                        if let Ok(t) = self.sema.resolve_type(
                                                            te,
                                                            self.mod_id,
                                                            self.self_ty,
                                                        ) {
                                                            pair.push(MonoArg::Type(t));
                                                        } else {
                                                            pair_ok = false;
                                                            break;
                                                        }
                                                    }
                                                    _ => {
                                                        pair_ok = false;
                                                        break;
                                                    }
                                                }
                                            }
                                            if pair_ok {
                                                self.sema
                                                    .instantiate_generic_type_mono(cgid, pair, span)
                                                    .ok()
                                            } else {
                                                None
                                            }
                                        } else if cargs.len() == 2
                                            && let (
                                                GenericArg::Type(c0),
                                                GenericArg::Type(TypeExpr {
                                                    kind: TypeExprKind::Infer,
                                                    ..
                                                }),
                                            ) = (&cargs[0], &cargs[1])
                                            && !type_expr_has_infer(c0)
                                            && let Ok(rt0) = self.sema.resolve_type(
                                                c0,
                                                self.mod_id,
                                                self.self_ty,
                                            )
                                        {
                                            self.sema
                                                .instantiate_generic_type_mono(
                                                    cgid,
                                                    vec![MonoArg::Type(rt0), MonoArg::Type(*ok_t)],
                                                    span,
                                                )
                                                .ok()
                                        } else {
                                            None
                                        }
                                    }
                                    _ => None,
                                };
                                if let Some(nt) = nested {
                                    nt
                                } else if let Some(vgid) = self.sema.core_vec_gid()
                                    && let Ok(vt) = self.sema.instantiate_generic_type_mono(
                                        vgid,
                                        vec![MonoArg::Type(*ok_t)],
                                        span,
                                    )
                                {
                                    vt
                                } else {
                                    item_ty
                                }
                            } else if let TypeKind::Tuple(tt) = self.sema.types.get(item_ty).clone()
                                && tt.elems.len() == 2
                                && let Some(map_slot_ty) = {
                                    let mut cur_gid = gid;
                                    let mut cur_gp = self.sema.generic_types[gid.0 as usize]
                                        .generics
                                        .first()
                                        .and_then(|gp| match gp {
                                            GenericParam::Type { name, .. } => Some(name.clone()),
                                            _ => None,
                                        });
                                    let mut resolved_slot = None;
                                    for _ in 0..4 {
                                        let Some(ref gp_name) = cur_gp else {
                                            break;
                                        };
                                        let tpl =
                                            self.sema.generic_types[cur_gid.0 as usize].clone();
                                        let GenericTypeKind::Alias(alias_te) = &tpl.kind else {
                                            break;
                                        };
                                        let TypeExprKind::Path {
                                            segs: asegs,
                                            args: aargs,
                                        } = &alias_te.kind
                                        else {
                                            break;
                                        };
                                        if matches!(
                                            asegs.last().map(String::as_str),
                                            Some(
                                                "HashMap"
                                                    | "BTreeMap"
                                                    | "IndexMap"
                                                    | "UnordMap"
                                                    | "FxHashMap"
                                                    | "FxIndexMap"
                                            )
                                        ) && aargs.len() >= 2
                                        {
                                            let in_a0 = matches!(
                                                &aargs[0],
                                                GenericArg::Type(t) if type_expr_mentions_ident(t, gp_name)
                                            );
                                            let in_a1 = matches!(
                                                &aargs[1],
                                                GenericArg::Type(t) if type_expr_mentions_ident(t, gp_name)
                                            );
                                            if in_a1 && !in_a0 {
                                                resolved_slot = Some(tt.elems[1]);
                                            } else if in_a0 && !in_a1 {
                                                resolved_slot = Some(tt.elems[0]);
                                            }
                                            break;
                                        }
                                        let Some(next_gid) =
                                            self.sema.resolve_generic_type_path(asegs, tpl.mod_id)
                                        else {
                                            break;
                                        };
                                        let next_gens =
                                            &self.sema.generic_types[next_gid.0 as usize].generics;
                                        let next_gp =
                                            aargs.iter().enumerate().find_map(|(ai, ga)| {
                                                if let GenericArg::Type(t) = ga
                                                    && type_expr_mentions_ident(t, gp_name)
                                                    && let Some(GenericParam::Type {
                                                        name: ngn,
                                                        ..
                                                    }) = next_gens.get(ai)
                                                {
                                                    Some(ngn.clone())
                                                } else {
                                                    None
                                                }
                                            });
                                        cur_gid = next_gid;
                                        cur_gp = next_gp;
                                    }
                                    resolved_slot
                                }
                            {
                                map_slot_ty
                            } else {
                                item_ty
                            };
                            margs = Some(vec![MonoArg::Type(inner_arg)]);
                        } else if pargs.len() == 2
                            && is_res_or_opt
                            && let Some((igid, imargs)) =
                                self.sema.mono_type_origin.get(&item_ty).cloned()
                            && igid == unwrapped_gid
                            && imargs.len() == 2
                            && let (MonoArg::Type(ok_t), MonoArg::Type(err_t)) =
                                (&imargs[0], &imargs[1])
                        {
                            let ok_arg = match &pargs[0] {
                                GenericArg::Type(TypeExpr {
                                    kind: TypeExprKind::Infer,
                                    ..
                                }) => expected
                                    .and_then(|exp_ty| {
                                        let (_, emargs) =
                                            self.sema.mono_type_origin.get(&exp_ty)?;
                                        match emargs.first() {
                                            Some(MonoArg::Type(eo)) => Some(*eo),
                                            _ => None,
                                        }
                                    })
                                    .or(self.try_ok_hint)
                                    .or_else(|| {
                                        let (ep_mod, ep_te, _) =
                                            self.expected_partial_ty.clone()?;
                                        let TypeExprKind::Path {
                                            segs: esegs,
                                            args: eargs,
                                        } = &ep_te.kind
                                        else {
                                            return None;
                                        };
                                        let egid = self
                                            .sema
                                            .resolve_generic_type_path(esegs, ep_mod)?;
                                        if eargs.len() == 1 {
                                            let elem_arg = if let GenericArg::Type(TypeExpr {
                                                kind: TypeExprKind::Slice(si),
                                                ..
                                            }) = &eargs[0]
                                                && matches!(si.kind, TypeExprKind::Infer)
                                            {
                                                self.sema.types.intern_slice(*ok_t)
                                            } else {
                                                *ok_t
                                            };
                                            self.sema
                                                .instantiate_generic_type_mono(
                                                    egid,
                                                    vec![MonoArg::Type(elem_arg)],
                                                    span,
                                                )
                                                .ok()
                                        } else {
                                            None
                                        }
                                    })
                                    .or(Some(*ok_t)),
                                GenericArg::Type(TypeExpr {
                                    kind:
                                        TypeExprKind::Path {
                                            segs: csegs,
                                            args: cargs,
                                        },
                                    ..
                                }) if (cargs.len() == 1 || cargs.len() == 2)
                                    && cargs.iter().any(|a| {
                                        matches!(a, GenericArg::Type(te) if type_expr_has_infer(te))
                                    })
                                    && let Some(cgid) =
                                        self.sema.resolve_generic_type_path(csegs, self.mod_id) =>
                                {
                                    if cargs.len() == 1 {
                                        let elem_arg = if let GenericArg::Type(TypeExpr {
                                            kind: TypeExprKind::Slice(si),
                                            ..
                                        }) = &cargs[0]
                                            && matches!(si.kind, TypeExprKind::Infer)
                                        {
                                            self.sema.types.intern_slice(*ok_t)
                                        } else if let GenericArg::Type(TypeExpr {
                                            kind: TypeExprKind::Array(ai, len_e),
                                            ..
                                        }) = &cargs[0]
                                            && matches!(ai.kind, TypeExprKind::Infer)
                                            && let Ok((cv, _)) = self.sema.eval_const_expr(
                                                len_e,
                                                Some(TY_USIZE),
                                                self.mod_id,
                                                self.self_ty,
                                            )
                                            && let Some(n) = cv.as_i128()
                                            && n >= 0
                                        {
                                            self.sema.types.intern_array(*ok_t, n as u64)
                                        } else if let TypeKind::Tuple(tt) =
                                            self.sema.types.get(*ok_t).clone()
                                            && tt.elems.len() == 2
                                            && let GenericTypeKind::Alias(alias_te) =
                                                &self.sema.generic_types[cgid.0 as usize].kind
                                            && let TypeExprKind::Path {
                                                segs: asegs,
                                                args: aargs,
                                            } = &alias_te.kind
                                            && matches!(
                                                asegs.last().map(String::as_str),
                                                Some("HashMap" | "BTreeMap" | "IndexMap")
                                            )
                                            && aargs.len() >= 2
                                            && let Some(GenericParam::Type { name: gp0, .. }) =
                                                self.sema.generic_types[cgid.0 as usize]
                                                    .generics
                                                    .first()
                                        {
                                            let in_a0 = matches!(
                                                &aargs[0],
                                                GenericArg::Type(t) if type_expr_mentions_ident(t, gp0)
                                            );
                                            let in_a1 = matches!(
                                                &aargs[1],
                                                GenericArg::Type(t) if type_expr_mentions_ident(t, gp0)
                                            );
                                            if in_a1 && !in_a0 {
                                                tt.elems[1]
                                            } else if in_a0 && !in_a1 {
                                                tt.elems[0]
                                            } else {
                                                *ok_t
                                            }
                                        } else {
                                            *ok_t
                                        };
                                        self.sema
                                            .instantiate_generic_type_mono(
                                                cgid,
                                                vec![MonoArg::Type(elem_arg)],
                                                span,
                                            )
                                            .ok()
                                    } else if let TypeKind::Tuple(tt) =
                                        self.sema.types.get(*ok_t).clone()
                                        && tt.elems.len() == 2
                                    {
                                        let mut pair = Vec::with_capacity(2);
                                        let mut pair_ok = true;
                                        for (ca, &et) in cargs.iter().zip(tt.elems.iter()) {
                                            match ca {
                                                GenericArg::Type(TypeExpr {
                                                    kind: TypeExprKind::Infer,
                                                    ..
                                                }) => pair.push(MonoArg::Type(et)),
                                                GenericArg::Type(te)
                                                    if !type_expr_has_infer(te) =>
                                                {
                                                    if let Ok(t) = self.sema.resolve_type(
                                                        te,
                                                        self.mod_id,
                                                        self.self_ty,
                                                    ) {
                                                        pair.push(MonoArg::Type(t));
                                                    } else {
                                                        pair_ok = false;
                                                        break;
                                                    }
                                                }
                                                _ => {
                                                    pair_ok = false;
                                                    break;
                                                }
                                            }
                                        }
                                        if pair_ok {
                                            self.sema
                                                .instantiate_generic_type_mono(cgid, pair, span)
                                                .ok()
                                        } else {
                                            None
                                        }
                                    } else if cargs.len() == 2
                                        && let (
                                            GenericArg::Type(c0),
                                            GenericArg::Type(TypeExpr {
                                                kind: TypeExprKind::Infer,
                                                ..
                                            }),
                                        ) = (&cargs[0], &cargs[1])
                                        && !type_expr_has_infer(c0)
                                        && let Ok(rt0) = self.sema.resolve_type(
                                            c0,
                                            self.mod_id,
                                            self.self_ty,
                                        )
                                    {
                                        self.sema
                                            .instantiate_generic_type_mono(
                                                cgid,
                                                vec![MonoArg::Type(rt0), MonoArg::Type(*ok_t)],
                                                span,
                                            )
                                            .ok()
                                    } else {
                                        None
                                    }
                                }
                                GenericArg::Type(te) if !type_expr_has_infer(te) => {
                                    self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                                }
                                _ => None,
                            };
                            let err_arg = match &pargs[1] {
                                GenericArg::Type(TypeExpr {
                                    kind: TypeExprKind::Infer,
                                    ..
                                }) => Some(*err_t),
                                GenericArg::Type(te) if !type_expr_has_infer(te) => {
                                    self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                                }
                                _ => None,
                            };
                            if let (Some(oa), Some(ea)) = (ok_arg, err_arg) {
                                margs = Some(vec![MonoArg::Type(oa), MonoArg::Type(ea)]);
                            }
                        } else if pargs.len() == 2
                            && let TypeKind::Tuple(tt) = self.sema.types.get(item_ty).clone()
                            && tt.elems.len() == 2
                        {
                            let mut pair = Vec::with_capacity(2);
                            let mut ok = true;
                            for (pa, &et) in pargs.iter().zip(tt.elems.iter()) {
                                match pa {
                                    GenericArg::Type(te) if type_expr_has_infer(te) => {
                                        pair.push(MonoArg::Type(et));
                                    }
                                    GenericArg::Type(te) => {
                                        if let Ok(rt) =
                                            self.sema.resolve_type(te, self.mod_id, self.self_ty)
                                        {
                                            pair.push(MonoArg::Type(rt));
                                        } else {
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
                                margs = Some(pair);
                            }
                        } else if pargs.len() == 2
                            && let (
                                GenericArg::Type(p0),
                                GenericArg::Type(TypeExpr {
                                    kind: TypeExprKind::Infer,
                                    ..
                                }),
                            ) = (&pargs[0], &pargs[1])
                            && !type_expr_has_infer(p0)
                            && let Ok(rt0) = self.sema.resolve_type(p0, self.mod_id, self.self_ty)
                        {
                            margs = Some(vec![MonoArg::Type(rt0), MonoArg::Type(item_ty)]);
                        } else if pargs.len() == 2
                            && matches!(
                                &pargs[0],
                                GenericArg::Type(TypeExpr {
                                    kind: TypeExprKind::Infer,
                                    ..
                                })
                            )
                            && matches!(
                                &pargs[1],
                                GenericArg::Type(TypeExpr {
                                    kind: TypeExprKind::Infer,
                                    ..
                                })
                            )
                            && let Some(exp_ty) = expected
                            && let Some((egid, emargs)) = self.sema.mono_type_origin.get(&exp_ty)
                            && self.sema.generic_types[unwrapped_gid.0 as usize].name == "IndexVec"
                            && matches!(
                                self.sema.generic_types[egid.0 as usize].name.as_str(),
                                "IndexVec" | "IndexSlice"
                            )
                            && let Some(MonoArg::Type(idx_t)) = emargs.first()
                        {
                            margs = Some(vec![MonoArg::Type(*idx_t), MonoArg::Type(item_ty)]);
                        }
                        if let Some(mut margs) = margs {
                            let g_params = self.sema.generic_types[gid.0 as usize].generics.clone();
                            let g_mod = self.sema.generic_types[gid.0 as usize].mod_id;
                            for gp in g_params.iter().skip(margs.len()) {
                                if let GenericParam::Type {
                                    default: Some(d), ..
                                } = gp
                                    && let Ok(dt) = self.sema.resolve_type(d, g_mod, None)
                                {
                                    margs.push(MonoArg::Type(dt));
                                }
                            }
                            if let Ok(cty) =
                                self.sema.instantiate_generic_type_mono(gid, margs, span)
                            {
                                inf_types.insert(collect_gp.clone(), cty);
                            }
                        }
                    }
                } else if decl.name == "collect"
                    && explicit_ty_args.is_empty()
                    && expected.is_none()
                    && let Some(ok_col) = self.provisional_result_ok
                    && let Some((igid, imargs)) = self.sema.mono_type_origin.get(&item_ty).cloned()
                {
                    let eff_igid = self.unwrap_generic_type_alias(igid);
                    if Some(eff_igid) == self.sema.core_result_gid()
                        && imargs.len() == 2
                        && let MonoArg::Type(err_t) = imargs[1]
                        && let Ok(res_ty) = self.sema.instantiate_generic_type_mono(
                            eff_igid,
                            vec![MonoArg::Type(ok_col), MonoArg::Type(err_t)],
                            span,
                        )
                    {
                        inf_types.insert(collect_gp.clone(), res_ty);
                    } else if Some(eff_igid) == self.sema.core_option_gid()
                        && let Ok(opt_ty) = self.sema.instantiate_generic_type_mono(
                            eff_igid,
                            vec![MonoArg::Type(ok_col)],
                            span,
                        )
                    {
                        inf_types.insert(collect_gp.clone(), opt_ty);
                    }
                }
            } else if matches!(decl.name.as_str(), "cloned" | "copied")
                && !inf_types.contains_key("T")
                && let Some(inner) = self.sema.types.deref_inner(item_ty)
            {
                inf_types.insert(String::from("T"), inner);
            }
        }
        // Resolve partial tuple turbofish arguments on Iterator methods such as
        // `tuple_windows::<(_, _)>()` by filling `_` slots with `<Self as Iterator>::Item`.
        if let Some(st) = self_ty
            && !explicit_ty_args.is_empty()
            && let Some(iter_tid) = self.sema.core_trait_id("iter", "Iterator")
            && let Some(item_ty) = self.sema.resolve_assoc_type(st, Some(iter_tid), "Item")
        {
            for (gp, arg) in decl.generics.iter().zip(explicit_ty_args.iter()) {
                let GenericParam::Type { name, .. } = gp else {
                    continue;
                };
                if inf_types.contains_key(name) {
                    continue;
                }
                if let GenericArg::Type(TypeExpr {
                    kind: TypeExprKind::Tuple(elems),
                    ..
                }) = arg
                    && !elems.is_empty()
                    && elems.iter().any(|e| matches!(e.kind, TypeExprKind::Infer))
                {
                    let mut resolved_elems = Vec::with_capacity(elems.len());
                    let mut ok = true;
                    for e in elems {
                        if matches!(e.kind, TypeExprKind::Infer) {
                            resolved_elems.push(item_ty);
                        } else if let Ok(et) = self.sema.resolve_type(e, self.mod_id, self.self_ty)
                        {
                            resolved_elems.push(et);
                        } else {
                            ok = false;
                            break;
                        }
                    }
                    if ok {
                        let tup_ty = self.sema.types.intern_tuple(resolved_elems);
                        inf_types.insert(name.clone(), tup_ty);
                    }
                }
            }
        }
        let pre_exp_inf_keys: Vec<String> = inf_types.keys().cloned().collect();
        let skip_expected_ret_unify = expected.is_some_and(|exp_ty| {
            let Some(ret_te) = &decl.ret else {
                return false;
            };
            let TypeExprKind::Ref {
                inner: ret_inner, ..
            } = &ret_te.kind
            else {
                return false;
            };
            let TypeExprKind::Path { segs, args: rargs } = &ret_inner.kind else {
                return false;
            };
            if segs.len() != 1 || !rargs.is_empty() {
                return false;
            }
            let rname = &segs[0];
            if !decl
                .generics
                .iter()
                .any(|gp| matches!(gp, GenericParam::Type { name, .. } if name == rname))
            {
                return false;
            }
            let TypeKind::Ref {
                inner: exp_inner, ..
            } = *self.sema.types.get(exp_ty)
            else {
                return false;
            };
            if self.sema.types.is_unsized(exp_inner) {
                return true;
            }
            if args.len() == 1
                && param_tes.len() == 1
                && matches!(
                    &param_tes[0].kind,
                    TypeExprKind::Path { segs: ps, args: pa }
                        if ps.len() == 1 && pa.is_empty() && &ps[0] == rname
                )
                && let Some(arg0_ty) = self.quick_infer_expr_ty(&args[0])
                && self.sema.types.deref_inner(arg0_ty) == Some(exp_inner)
            {
                return true;
            }
            false
        });
        if !skip_expected_ret_unify
            && let Some(exp_ty) = expected
            && let Some(ret_te) = &decl.ret
            && !crate::rust::sema::type_expr_has_impl_trait(ret_te)
        {
            let prev_t0 = inf_types.len();
            let prev_c0 = inf_consts.len();
            self.sema.unify_type_expr(
                ret_te,
                exp_ty,
                &decl.generics,
                &mut inf_types,
                &mut inf_consts,
                tpl_mod,
                self_ty,
            );
            if inf_types.len() == prev_t0
                && inf_consts.len() == prev_c0
                && let TypeExprKind::Ref { inner, .. } = &ret_te.kind
                && !matches!(self.sema.types.get(exp_ty), TypeKind::Ref { .. })
            {
                self.sema.unify_type_expr(
                    inner,
                    exp_ty,
                    &decl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    tpl_mod,
                    self_ty,
                );
            }
            if exp_ty == TY_NEVER
                && let TypeExprKind::Path { segs, args: rargs } = &ret_te.kind
                && segs.len() == 1
                && rargs.is_empty()
                && !inf_types.contains_key(&segs[0])
                && decl
                    .generics
                    .iter()
                    .any(|gp| matches!(gp, GenericParam::Type { name, .. } if name == &segs[0]))
            {
                inf_types.insert(segs[0].clone(), TY_NEVER);
            }
            let (unify_mod, exp_rt) = self.expand_type_alias_for_unify(tpl_mod, ret_te.clone());
            let prev_t = inf_types.len();
            let prev_c = inf_consts.len();
            if prev_t == prev_t0 && prev_c == prev_c0 {
                self.sema.unify_type_expr(
                    &exp_rt,
                    exp_ty,
                    &decl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    tpl_mod,
                    self_ty,
                );
            }
            if inf_types.len() == prev_t && inf_consts.len() == prev_c && unify_mod != tpl_mod {
                self.sema.unify_type_expr(
                    &exp_rt,
                    exp_ty,
                    &decl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    unify_mod,
                    self_ty,
                );
            }
            if inf_types.len() == prev_t0
                && inf_consts.len() == prev_c0
                && let TypeExprKind::Path { segs, args: rargs } = &exp_rt.kind
                && !rargs.is_empty()
                && let GenericArg::Type(ok_te) = &rargs[0]
                && let TypeExprKind::Ref { inner, .. } = &ok_te.kind
                && let Some((exp_gid, exp_targs)) = self.sema.mono_type_origin.get(&exp_ty).cloned()
                && let Some(&MonoArg::Type(exp_ok)) = exp_targs.first()
                && !matches!(self.sema.types.get(exp_ok), TypeKind::Ref { .. })
                && let Some(rgid) = self
                    .sema
                    .resolve_generic_type_path(segs, unify_mod)
                    .or_else(|| self.sema.resolve_generic_type_path(segs, tpl_mod))
                    .map(|g| self.unwrap_generic_type_alias(g))
                && rgid == exp_gid
            {
                let prev_r = inf_types.len();
                self.sema.unify_type_expr(
                    inner,
                    exp_ok,
                    &decl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    tpl_mod,
                    self_ty,
                );
                if inf_types.len() == prev_r && unify_mod != tpl_mod {
                    self.sema.unify_type_expr(
                        inner,
                        exp_ok,
                        &decl.generics,
                        &mut inf_types,
                        &mut inf_consts,
                        unify_mod,
                        self_ty,
                    );
                }
            }
            if decl.generics.iter().any(
                |gp| matches!(gp, GenericParam::Type { name, .. } if !inf_types.contains_key(name)),
            ) {
                fn unify_deref_box_hint(
                    sema: &mut crate::rust::sema::Sema,
                    pat: &TypeExpr,
                    concrete: TypeId,
                    generics: &[GenericParam],
                    inf_types: &mut BTreeMap<String, TypeId>,
                    inf_consts: &mut BTreeMap<String, (i128, TypeId)>,
                    u_mod: usize,
                    self_ty: Option<TypeId>,
                ) {
                    if let TypeExprKind::Ref {
                        inner: pat_inner, ..
                    } = &pat.kind
                        && let TypeKind::Ref {
                            inner: exp_inner, ..
                        } = sema.types.get(concrete).clone()
                        && let TypeKind::Slice(exp_elem) = sema.types.get(exp_inner).clone()
                        && let TypeExprKind::Path {
                            segs: psegs,
                            args: pargs,
                        } = &pat_inner.kind
                        && let Some(pgid) = sema
                            .resolve_generic_type_path(psegs, u_mod)
                            .map(|g| sema.unwrap_generic_type_alias(g))
                    {
                        let deref_tid = sema.core_trait_id("ops", "Deref");
                        let pgid_name = sema.generic_types[pgid.0 as usize].name.clone();
                        let deref_target_te: Option<(Vec<GenericParam>, TypeExpr, usize)> =
                            deref_tid.and_then(|dtid| {
                                sema.trait_impls.iter().find_map(|ti| {
                                    if ti.trait_id != Some(dtid) {
                                        return None;
                                    }
                                    let TypeExprKind::Path {
                                        segs: tsegs,
                                        args: targs,
                                    } = &ti.block.target.kind
                                    else {
                                        return None;
                                    };
                                    if tsegs.last().map(String::as_str) != Some(pgid_name.as_str())
                                        || targs.len() != pargs.len()
                                    {
                                        return None;
                                    }
                                    let target_te =
                                        ti.block.items.iter().find_map(|it| match &it.kind {
                                            ItemKind::TypeAlias { name, ty, .. }
                                                if name == "Target" =>
                                            {
                                                Some(ty.clone())
                                            }
                                            _ => None,
                                        })?;
                                    Some((ti.block.generics.clone(), target_te, ti.mod_id))
                                })
                            });
                        if let Some((ti_gens, target_te, ti_mod)) = deref_target_te
                            && let TypeExprKind::Slice(slice_elem_te) = &target_te.kind
                            && let TypeExprKind::Path {
                                segs: esegs,
                                args: eargs,
                            } = &slice_elem_te.kind
                            && esegs.len() == 1
                            && eargs.is_empty()
                            && let Some(ti_idx) = ti_gens.iter().position(|gp| {
                                matches!(gp, GenericParam::Type { name, .. } if name == &esegs[0])
                            })
                            && let Some(GenericArg::Type(pat_arg_te)) = pargs.get(ti_idx)
                        {
                            let _ = ti_mod;
                            sema.unify_type_expr(
                                pat_arg_te, exp_elem, generics, inf_types, inf_consts, u_mod,
                                self_ty,
                            );
                            return;
                        }
                    }
                    let TypeExprKind::Path { segs, args } = &pat.kind else {
                        return;
                    };
                    let Some(gid) = sema.resolve_generic_type_path(segs, u_mod) else {
                        return;
                    };
                    if sema.generic_types[gid.0 as usize].name == "Box"
                        && let Some(GenericArg::Type(inner_te)) = args.first()
                        && let TypeKind::Ref {
                            inner: ref_inner, ..
                        } = sema.types.get(concrete).clone()
                    {
                        sema.unify_type_expr(
                            inner_te, ref_inner, generics, inf_types, inf_consts, u_mod, self_ty,
                        );
                        return;
                    }
                    if let Some((cgid, cargs)) = sema.mono_type_origin.get(&concrete).cloned()
                        && cgid == gid
                    {
                        for (ga, ma) in args.iter().zip(cargs.iter()) {
                            if let (GenericArg::Type(sub_te), &MonoArg::Type(sub_tid)) = (ga, ma) {
                                unify_deref_box_hint(
                                    sema, sub_te, sub_tid, generics, inf_types, inf_consts, u_mod,
                                    self_ty,
                                );
                            }
                        }
                    }
                }
                unify_deref_box_hint(
                    self.sema,
                    &exp_rt,
                    exp_ty,
                    &decl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    unify_mod,
                    self_ty,
                );
            }
            // Reverse-unify associated-type return `T::Assoc` against `exp_ty` via `T`'s trait
            // bounds (e.g. `mk_args_from_iter<I, T>(...) -> T::Output where T: CollectAndApply<A, R>`),
            // only when `T` is not determined by any argument parameter type and matches uniquely.
            if let TypeExprKind::Path { segs, args } = &exp_rt.kind
                && segs.len() == 2
                && args.is_empty()
                && !inf_types.contains_key(&segs[0])
                && !param_tes
                    .iter()
                    .any(|p| super::ast_util::type_expr_mentions_ident(p, &segs[0]))
                && let Some(GenericParam::Type {
                    trait_bound_args, ..
                }) = decl
                    .generics
                    .iter()
                    .find(|gp| matches!(gp, GenericParam::Type { name, .. } if name == &segs[0]))
            {
                let assoc_name = &segs[1];
                let mut resolved_cand: Option<TypeId> = None;
                let mut ambiguous = false;
                for (tpath, bargs) in trait_bound_args {
                    if ambiguous {
                        break;
                    }
                    let Some(btid) = self.sema.resolve_trait_path(tpath, tpl_mod) else {
                        continue;
                    };
                    let mut r_bargs = Vec::with_capacity(bargs.len());
                    let mut bargs_ok = true;
                    for ga in bargs {
                        if let GenericArg::Type(bte) = ga
                            && let Some(bt) = self.try_resolve_under(
                                bte,
                                tpl_mod,
                                self_ty,
                                impl_subst,
                                &inf_types,
                                &inf_consts,
                            )
                        {
                            r_bargs.push(bt);
                        } else {
                            bargs_ok = false;
                            break;
                        }
                    }
                    if !bargs_ok {
                        continue;
                    }
                    self.sema.sync_trait_impl_index();
                    let ti_idxs = self
                        .sema
                        .trait_impls_by_trait
                        .get(&btid)
                        .cloned()
                        .unwrap_or_default();
                    for ti_idx in ti_idxs {
                        let (imp_mod, imp_gens, imp_target, imp_targs, assoc_opt) = {
                            let imp = &self.sema.trait_impls[ti_idx];
                            (
                                imp.mod_id,
                                imp.block.generics.clone(),
                                imp.block.target.clone(),
                                imp.block
                                    .trait_path
                                    .as_ref()
                                    .map_or_else(Vec::new, |(_, a)| a.clone()),
                                self.sema.lookup_trait_impl_or_default_type(imp, assoc_name),
                            )
                        };
                        let Some((assoc_te, _, assoc_mod)) = assoc_opt else {
                            continue;
                        };
                        if imp_targs.len() != r_bargs.len() {
                            continue;
                        }
                        let mut ti_t = BTreeMap::new();
                        let mut ti_c = BTreeMap::new();
                        for (iga, &rba) in imp_targs.iter().zip(r_bargs.iter()) {
                            if let GenericArg::Type(ite) = iga {
                                self.sema.unify_type_expr(
                                    ite, rba, &imp_gens, &mut ti_t, &mut ti_c, imp_mod, None,
                                );
                            }
                        }
                        let (umod, exp_assoc) =
                            self.expand_type_alias_for_unify(assoc_mod, assoc_te);
                        self.sema.unify_type_expr(
                            &exp_assoc, exp_ty, &imp_gens, &mut ti_t, &mut ti_c, umod, None,
                        );
                        if let Some(resolved_out) =
                            self.try_resolve_under(&exp_assoc, umod, None, None, &ti_t, &ti_c)
                            && resolved_out == exp_ty
                            && let Some(resolved_t) = self.try_resolve_under(
                                &imp_target,
                                imp_mod,
                                None,
                                None,
                                &ti_t,
                                &ti_c,
                            )
                        {
                            if let Some(prev) = resolved_cand {
                                if prev != resolved_t {
                                    ambiguous = true;
                                    break;
                                }
                            } else {
                                resolved_cand = Some(resolved_t);
                            }
                        }
                    }
                }
                if !ambiguous && let Some(rt) = resolved_cand {
                    inf_types.insert(segs[0].clone(), rt);
                }
            }
        }
        // Reverse-infer unbound generics of an RPIT function (e.g. `maybe_iter(None)` where
        // `fn maybe_iter<I: Iterator>(i: Option<I>) -> impl Iterator<Item = I::Item>`) from an
        // existing monomorphization with the same `key` whose concrete return type matches `exp_ty`.
        if let Some(exp_ty) = expected
            && let Some(ret_te) = &decl.ret
            && crate::rust::sema::type_expr_has_impl_trait(ret_te)
            && decl.generics.iter().any(|gp| match gp {
                GenericParam::Type { name, .. } => !inf_types.contains_key(name),
                GenericParam::Const { name, .. } => !inf_consts.contains_key(name),
            })
        {
            let mut matched_margs: Option<Vec<MonoArg>> = None;
            let mut ambig = false;
            for ((mk, margs), &fid) in &self.sema.mono_fns {
                if *mk == key
                    && self.sema.fn_sigs[fid.0 as usize].ret == exp_ty
                    && margs.len() >= decl.generics.len()
                {
                    if matched_margs.is_some() {
                        ambig = true;
                        break;
                    }
                    matched_margs = Some(margs.clone());
                }
            }
            if !ambig && let Some(margs) = matched_margs {
                let offset = margs.len() - decl.generics.len();
                for (gp, ma) in decl.generics.iter().zip(margs[offset..].iter()) {
                    match (gp, ma) {
                        (GenericParam::Type { name, .. }, MonoArg::Type(ty)) => {
                            inf_types.entry(name.clone()).or_insert(*ty);
                        }
                        (GenericParam::Const { name, ty, .. }, MonoArg::Const(v)) => {
                            let cty = self
                                .sema
                                .resolve_type(ty, tpl_mod, self_ty)
                                .unwrap_or(TY_USIZE);
                            inf_consts.entry(name.clone()).or_insert((*v, cty));
                        }
                        _ => {}
                    }
                }
            }
        }
        if expected.is_none()
            && let Some((ep_mod, ep_te, _)) = self.expected_partial_ty.clone().or_else(|| {
                (self.scopes.len() <= 2)
                    .then(|| self.partial_rpit_ret.clone())
                    .flatten()
            })
            && let Some(ret_te) = &decl.ret
            && !crate::rust::sema::type_expr_has_impl_trait(ret_te)
        {
            let (u_mod, exp_rt) = self.expand_type_alias_for_unify(tpl_mod, ret_te.clone());
            let (c_mod, exp_ep) = self.expand_type_alias_for_unify(ep_mod, ep_te.clone());
            self.unify_partial_type_exprs(
                &exp_rt,
                u_mod,
                &exp_ep,
                c_mod,
                &decl.generics,
                &mut inf_types,
                &mut inf_consts,
                self_ty,
            );
            // If `ret_te` is `Result<OkTe, _>` / `Option<OkTe>` and `exp_ep` is the unwrapped
            // partial payload (e.g. `let symtab: SymbolTable<'_, Mach, &_> = cmd.symbols(...).ok()?;`),
            // unify `OkTe` against `exp_ep` as well.
            if let TypeExprKind::Path {
                segs: rsegs,
                args: rargs,
            } = &exp_rt.kind
                && matches!(rsegs.last().map(String::as_str), Some("Result" | "Option"))
                && let Some(GenericArg::Type(ok_te)) = rargs.first()
                && !matches!(
                    &exp_ep.kind,
                    TypeExprKind::Path { segs: esegs, .. }
                        if matches!(esegs.last().map(String::as_str), Some("Result" | "Option"))
                )
            {
                let (ok_mod, exp_ok) = self.expand_type_alias_for_unify(tpl_mod, ok_te.clone());
                self.unify_partial_type_exprs(
                    &exp_ok,
                    ok_mod,
                    &exp_ep,
                    c_mod,
                    &decl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    self_ty,
                );
                if u_mod != tpl_mod {
                    let (ok_mod2, exp_ok2) = self.expand_type_alias_for_unify(u_mod, ok_te.clone());
                    self.unify_partial_type_exprs(
                        &exp_ok2,
                        ok_mod2,
                        &exp_ep,
                        c_mod,
                        &decl.generics,
                        &mut inf_types,
                        &mut inf_consts,
                        self_ty,
                    );
                }
            }
            // If return type is a bare unbound generic param `C: FromIterator<Item>` and the
            // partial expected type is a generic container like `Vec<_>`, instantiate `C`.
            if let TypeExprKind::Path {
                segs: rsegs,
                args: rargs,
            } = &exp_rt.kind
                && rsegs.len() == 1
                && rargs.is_empty()
                && !inf_types.contains_key(&rsegs[0])
                && let TypeExprKind::Path { segs: ep_segs, .. } = &ep_te.kind
                && let Some(cgid) = self.sema.resolve_generic_type_path(ep_segs, ep_mod)
                && let Some(item_te) = decl.generics.iter().find_map(|gp| match gp {
                    GenericParam::Type {
                        name,
                        trait_bound_args,
                        ..
                    } if name == &rsegs[0] => trait_bound_args.iter().find_map(|(tp, targs)| {
                        (tp.last().map(String::as_str) == Some("FromIterator"))
                            .then(|| match targs.first() {
                                Some(GenericArg::Type(t)) => Some(t),
                                _ => None,
                            })
                            .flatten()
                    }),
                    _ => None,
                })
                && let Some(item_ty) = self.try_resolve_under(
                    item_te,
                    tpl_mod,
                    self_ty,
                    impl_subst,
                    &inf_types,
                    &inf_consts,
                )
                && let Some(col_ty) = self.instantiate_collect_container(cgid, item_ty, span)
            {
                inf_types.insert(rsegs[0].clone(), col_ty);
            }
        }
        let try_ok_is_nested_result_closure = self.try_ok_hint.is_some_and(|ok_ty| {
            !self
                .sema
                .mono_type_origin
                .get(&ok_ty)
                .is_some_and(|(og, _)| Some(*og) == self.sema.core_result_gid())
        }) && decl.ret.as_ref().is_some_and(|ret_te| {
            let (_, exp_rt) = self.expand_type_alias_for_unify(tpl_mod, ret_te.clone());
            let TypeExprKind::Path { segs, args: rargs } = &exp_rt.kind else {
                return false;
            };
            if !matches!(
                segs.last().map(String::as_str),
                Some("Result" | "CoreResult")
            ) {
                return false;
            }
            let Some(GenericArg::Type(TypeExpr {
                kind:
                    TypeExprKind::Path {
                        segs: osegs,
                        args: oargs,
                    },
                ..
            })) = rargs.first()
            else {
                return false;
            };
            if osegs.len() != 1 || !oargs.is_empty() {
                return false;
            }
            let ok_param = osegs[0].as_str();
            args.iter().zip(param_tes.iter()).any(|(a, pte)| {
                let ExprKind::Closure { ret, body, .. } = &a.kind else {
                    return false;
                };
                let unwrapped_pte = match &pte.kind {
                    TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                    _ => pte,
                };
                let fb_ret_is_ok_param = |fb: &FnBound| -> bool {
                    fb.ret.as_deref().is_some_and(|fr| {
                        matches!(
                            &fr.kind,
                            TypeExprKind::Path { segs: frs, args: fra }
                                if frs.len() == 1 && fra.is_empty() && frs[0].as_str() == ok_param
                        )
                    })
                };
                let pte_returns_ok_param = match &unwrapped_pte.kind {
                    TypeExprKind::ImplFn(fb) => fb_ret_is_ok_param(fb),
                    TypeExprKind::Path { segs: ps, args: pa } if ps.len() == 1 && pa.is_empty() => {
                        decl.generics.iter().any(|g| {
                            matches!(
                                g,
                                GenericParam::Type { name, fn_bound: Some(fb), .. }
                                    if name == &ps[0] && fb_ret_is_ok_param(fb)
                            )
                        }) || decl.where_trait_bounds.iter().any(|(lhs, tp, ta)| {
                            tp.len() == 1
                                && tp[0] == "__fn_bound"
                                && matches!(
                                    &lhs.kind,
                                    TypeExprKind::Path { segs: ls, args: la }
                                        if ls.len() == 1 && la.is_empty() && ls[0] == ps[0]
                                )
                                && matches!(
                                    ta.first(),
                                    Some(GenericArg::Type(TypeExpr {
                                        kind: TypeExprKind::ImplFn(fb),
                                        ..
                                    })) if fb_ret_is_ok_param(fb)
                                )
                        })
                    }
                    _ => false,
                };
                if !pte_returns_ok_param {
                    return false;
                }
                if ret.as_deref().is_some_and(|r| {
                    matches!(
                        &r.kind,
                        TypeExprKind::Path { segs, .. }
                            if segs.last().map(String::as_str) == Some("Result")
                    )
                }) {
                    return true;
                }
                let mut tail = body.as_ref();
                while let ExprKind::Block { block, .. } = &tail.kind {
                    if let Some(t) = block.tail.as_deref() {
                        tail = t;
                    } else {
                        break;
                    }
                }
                matches!(
                    &tail.kind,
                    ExprKind::Call { callee, args: cargs }
                        if cargs.len() == 1
                            && matches!(
                                &callee.kind,
                                ExprKind::Path { segs, .. }
                                    if matches!(segs.last().map(String::as_str), Some("Ok" | "Err"))
                            )
                )
            })
        });
        if expected.is_none()
            && !try_ok_is_nested_result_closure
            && let Some(try_ok_ty) = self.try_ok_hint.or(self.provisional_result_ok)
            && let Some(ret_te) = &decl.ret
            && !crate::rust::sema::type_expr_has_impl_trait(ret_te)
        {
            let (unify_mod, exp_rt) = self.expand_type_alias_for_unify(tpl_mod, ret_te.clone());
            if let TypeExprKind::Path { segs, args: rargs } = &exp_rt.kind
                && !rargs.is_empty()
                && let GenericArg::Type(ok_te) = &rargs[0]
                && let Some(rgid) = self
                    .sema
                    .resolve_generic_type_path(segs, unify_mod)
                    .map(|g| self.unwrap_generic_type_alias(g))
                && (Some(rgid) == self.sema.core_result_gid()
                    || (self.try_ok_hint.is_some()
                        && self
                            .sema
                            .mono_type_origin
                            .get(&self.ret_ty)
                            .is_some_and(|(og, _)| self.unwrap_generic_type_alias(*og) == rgid)))
            {
                let allow_unify = self.try_ok_hint.is_some()
                    || (matches!(
                        &ok_te.kind,
                        TypeExprKind::Path { segs: os, args: oa }
                            if os.len() == 1
                                && oa.is_empty()
                                && decl.generics.iter().any(|gp| {
                                    matches!(gp, GenericParam::Type { name, .. } if name == &os[0])
                                })
                                && !decl.params.iter().any(|p| match p {
                                    FnParam::Typed { ty, .. } => {
                                        type_expr_mentions_ident(ty, &os[0])
                                    }
                                    _ => false,
                                })
                                && !decl.generics.iter().any(|gp| match gp {
                                    GenericParam::Type {
                                        fn_bound: Some(fb),
                                        ..
                                    } => {
                                        fb.params
                                            .iter()
                                            .any(|fp| type_expr_mentions_ident(fp, &os[0]))
                                            || fb
                                                .ret
                                                .as_deref()
                                                .is_some_and(|fr| type_expr_mentions_ident(fr, &os[0]))
                                    }
                                    _ => false,
                                })
                    ));
                if allow_unify {
                    let prev_t = inf_types.len();
                    self.sema.unify_type_expr(
                        ok_te,
                        try_ok_ty,
                        &decl.generics,
                        &mut inf_types,
                        &mut inf_consts,
                        tpl_mod,
                        self_ty,
                    );
                    if inf_types.len() == prev_t && unify_mod != tpl_mod {
                        self.sema.unify_type_expr(
                            ok_te,
                            try_ok_ty,
                            &decl.generics,
                            &mut inf_types,
                            &mut inf_consts,
                            unify_mod,
                            self_ty,
                        );
                    }
                    if inf_types.len() == prev_t
                        && let TypeExprKind::Ref { inner, .. } = &ok_te.kind
                        && !matches!(self.sema.types.get(try_ok_ty), TypeKind::Ref { .. })
                    {
                        self.sema.unify_type_expr(
                            inner,
                            try_ok_ty,
                            &decl.generics,
                            &mut inf_types,
                            &mut inf_consts,
                            tpl_mod,
                            self_ty,
                        );
                        if inf_types.len() == prev_t && unify_mod != tpl_mod {
                            self.sema.unify_type_expr(
                                inner,
                                try_ok_ty,
                                &decl.generics,
                                &mut inf_types,
                                &mut inf_consts,
                                unify_mod,
                                self_ty,
                            );
                        }
                    }
                }
            } else if self.try_ok_hint.is_some()
                && let TypeExprKind::Path { segs, args: rargs } = &exp_rt.kind
                && segs.len() == 1
                && rargs.is_empty()
                && !inf_types.contains_key(&segs[0])
                && decl
                    .generics
                    .iter()
                    .any(|gp| matches!(gp, GenericParam::Type { name, .. } if name == &segs[0]))
                && let Some(a0) = args.first()
                && matches!(
                    &a0.kind,
                    ExprKind::Call { callee, args: ca }
                        if ca.len() == 1
                            && matches!(
                                &callee.kind,
                                ExprKind::Path { segs: cs, parent_ty_args: cpa, ty_args: cta }
                                    if cpa.is_empty()
                                        && cta.is_empty()
                                        && matches!(cs.last().map(String::as_str), Some("Ok" | "Err"))
                            )
                )
                && let Some(res_gid) = self.sema.core_result_gid()
            {
                let err_ty = args
                    .get(1)
                    .and_then(|a1| match &a1.kind {
                        ExprKind::Closure { params, .. } => params.first().and_then(|cp| {
                            let te = cp.ty.as_ref()?;
                            let TypeExprKind::Path {
                                segs: ts,
                                args: targs,
                            } = &te.kind
                            else {
                                return None;
                            };
                            if ts.last().map(String::as_str) != Some("Result") || targs.len() < 2 {
                                return None;
                            }
                            let GenericArg::Type(err_te) = &targs[1] else {
                                return None;
                            };
                            if type_expr_has_infer(err_te) {
                                return None;
                            }
                            self.sema
                                .resolve_type(err_te, self.mod_id, self.self_ty)
                                .ok()
                        }),
                        _ => None,
                    })
                    .or(self.try_err_hint)
                    .or_else(|| {
                        if matches!(args.get(1).map(|a| &a.kind), Some(ExprKind::Closure { .. })) {
                            return None;
                        }
                        if let TypeKind::Enum(en) = self.sema.types.get(self.ret_ty) {
                            en.variants
                                .iter()
                                .find(|v| v.name == "Err" && v.fields.len() == 1)
                                .map(|v| v.fields[0].ty)
                        } else {
                            None
                        }
                    });
                if let Some(et) = err_ty
                    && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                        res_gid,
                        vec![MonoArg::Type(try_ok_ty), MonoArg::Type(et)],
                        span,
                    )
                {
                    inf_types.insert(segs[0].clone(), rt);
                }
            }
        }
        // Unify `<Ret as Future>::Output` against expected future output (e.g.
        // `stream.fold(Ok(()), |acc, x| ...).await` where `Fold<Self, Fut, T, F>` has
        // `type Output = T`, binding `T = Result<(), DiskError>` before checking `Ok(())`).
        if let Some(fut_out_ty) = expected
            .and_then(|exp| {
                let inner = self.sema.types.peel_single_field_wrappers(exp);
                if let TypeKind::DynTrait(dt) = self.sema.types.get(inner) {
                    dt.assoc_bindings
                        .iter()
                        .find(|(n, _)| n == "Output")
                        .map(|(_, t)| *t)
                } else {
                    None
                }
            })
            .or(self.arg_future_output)
            && let Some(ret_te) = &decl.ret
            && let Some(fut_tid) = self.sema.core_future_trait_id()
        {
            self.sema.sync_trait_impl_index();
            let (mut cur_mod, mut cur_te) =
                self.expand_type_alias_for_unify(tpl_mod, ret_te.clone());
            let mut mapped_ret_arg: Option<TypeExpr> = None;
            for _hop in 0..4 {
                let TypeExprKind::Path { segs, args: rargs } = &cur_te.kind else {
                    break;
                };
                if rargs.is_empty() {
                    break;
                }
                let Some(ret_gid) = self
                    .sema
                    .resolve_generic_type_path(segs, cur_mod)
                    .map(|g| self.unwrap_generic_type_alias(g))
                else {
                    break;
                };
                let mut cand_idxs = Vec::new();
                for head in [
                    crate::rust::sema::ImplTargetHead::Generic(ret_gid),
                    crate::rust::sema::ImplTargetHead::Unresolved,
                ] {
                    if let Some(v) = self.sema.trait_impls_by_trait_head.get(&(fut_tid, head)) {
                        cand_idxs.extend_from_slice(v);
                    }
                }
                let mut next_hop: Option<(usize, TypeExpr)> = None;
                for idx in cand_idxs {
                    let imp_mod = self.sema.trait_impls[idx].mod_id;
                    let imp_target = self.sema.trait_impls[idx].block.target.clone();
                    let imp_gens = self.sema.trait_impls[idx].block.generics.clone();
                    let imp_where_assoc =
                        self.sema.trait_impls[idx].block.where_assoc_bounds.clone();
                    let TypeExprKind::Path {
                        segs: tsegs,
                        args: targs,
                    } = &imp_target.kind
                    else {
                        continue;
                    };
                    if targs.len() != rargs.len()
                        || self
                            .sema
                            .resolve_generic_type_path(tsegs, imp_mod)
                            .map(|g| self.unwrap_generic_type_alias(g))
                            != Some(ret_gid)
                    {
                        continue;
                    }
                    let Some(out_te) =
                        self.sema.trait_impls[idx]
                            .block
                            .items
                            .iter()
                            .find_map(|it| match &it.kind {
                                ItemKind::TypeAlias { name, ty, .. } if name == "Output" => {
                                    Some(ty.clone())
                                }
                                _ => None,
                            })
                    else {
                        continue;
                    };
                    if let TypeExprKind::Qualified {
                        self_ty: qself,
                        assoc,
                        ..
                    } = &out_te.kind
                        && assoc == "Output"
                        && let TypeExprKind::Path {
                            segs: qsegs,
                            args: qargs,
                        } = &qself.kind
                    {
                        let mut param_map: BTreeMap<String, GenericArg> = BTreeMap::new();
                        for (ta, ra) in targs.iter().zip(rargs.iter()) {
                            if let GenericArg::Type(TypeExpr {
                                kind:
                                    TypeExprKind::Path {
                                        segs: ts,
                                        args: ta_a,
                                    },
                                ..
                            }) = ta
                                && ts.len() == 1
                                && ta_a.is_empty()
                            {
                                param_map.insert(ts[0].clone(), ra.clone());
                            }
                        }
                        let new_args: Vec<GenericArg> = qargs
                            .iter()
                            .map(|qa| match qa {
                                GenericArg::Type(TypeExpr {
                                    kind: TypeExprKind::Path { segs: ps, args: pa },
                                    ..
                                }) if ps.len() == 1 && pa.is_empty() => {
                                    param_map.get(&ps[0]).cloned().unwrap_or_else(|| qa.clone())
                                }
                                _ => qa.clone(),
                            })
                            .collect();
                        let next_te = TypeExpr {
                            kind: TypeExprKind::Path {
                                segs: qsegs.clone(),
                                args: new_args,
                            },
                            span: qself.span,
                        };
                        next_hop = Some(self.expand_type_alias_for_unify(imp_mod, next_te));
                        break;
                    }
                    if let TypeExprKind::Path {
                        segs: osegs,
                        args: oargs,
                    } = &out_te.kind
                        && osegs.len() == 1
                        && oargs.is_empty()
                    {
                        for (ta, ra) in targs.iter().zip(rargs.iter()) {
                            if let (
                                GenericArg::Type(TypeExpr {
                                    kind:
                                        TypeExprKind::Path {
                                            segs: ts,
                                            args: ta_a,
                                        },
                                    ..
                                }),
                                GenericArg::Type(r_arg_te),
                            ) = (ta, ra)
                                && ts.len() == 1
                                && ta_a.is_empty()
                                && ts[0] == osegs[0]
                            {
                                mapped_ret_arg = Some(r_arg_te.clone());
                                break;
                            }
                        }
                        if mapped_ret_arg.is_none() {
                            let imp_fn_param = imp_gens
                                .iter()
                                .find_map(|gp| match gp {
                                    GenericParam::Type {
                                        name,
                                        fn_bound,
                                        assoc_bounds,
                                        ..
                                    } => {
                                        let matches_fn = fn_bound.as_ref().is_some_and(|fb| {
                                            fb.ret.as_deref().is_some_and(|rt| {
                                                matches!(
                                                    &rt.kind,
                                                    TypeExprKind::Path { segs, args }
                                                        if segs.len() == 1
                                                            && args.is_empty()
                                                            && segs[0] == osegs[0]
                                                )
                                            })
                                        });
                                        let matches_assoc =
                                            assoc_bounds.iter().any(|(_, an, ate)| {
                                                an == "Output"
                                                    && matches!(
                                                        &ate.kind,
                                                        TypeExprKind::Path { segs, args }
                                                            if segs.len() == 1
                                                                && args.is_empty()
                                                                && segs[0] == osegs[0]
                                                    )
                                            });
                                        (matches_fn || matches_assoc).then_some(name.as_str())
                                    }
                                    _ => None,
                                })
                                .or_else(|| {
                                    imp_where_assoc.iter().find_map(|(lhs, _, an, rhs)| {
                                        if an == "Output"
                                            && matches!(
                                                &rhs.kind,
                                                TypeExprKind::Path { segs, args }
                                                    if segs.len() == 1
                                                        && args.is_empty()
                                                        && segs[0] == osegs[0]
                                            )
                                            && let TypeExprKind::Path { segs: ls, args: la } =
                                                &lhs.kind
                                            && ls.len() == 1
                                            && la.is_empty()
                                        {
                                            Some(ls[0].as_str())
                                        } else {
                                            None
                                        }
                                    })
                                });
                            if let Some(imp_fn_name) = imp_fn_param {
                                for (ta, ra) in targs.iter().zip(rargs.iter()) {
                                    if let (
                                        GenericArg::Type(TypeExpr {
                                            kind:
                                                TypeExprKind::Path {
                                                    segs: ts,
                                                    args: ta_a,
                                                },
                                            ..
                                        }),
                                        GenericArg::Type(TypeExpr {
                                            kind:
                                                TypeExprKind::Path {
                                                    segs: rs,
                                                    args: ra_a,
                                                },
                                            ..
                                        }),
                                    ) = (ta, ra)
                                        && ts.len() == 1
                                        && ta_a.is_empty()
                                        && ts[0] == imp_fn_name
                                        && rs.len() == 1
                                        && ra_a.is_empty()
                                        && let Some(fb_ret) =
                                            decl.generics.iter().find_map(|g| match g {
                                                GenericParam::Type {
                                                    name,
                                                    fn_bound: Some(fb),
                                                    ..
                                                } if name == &rs[0] => fb.ret.as_deref().cloned(),
                                                _ => None,
                                            })
                                    {
                                        mapped_ret_arg = Some(fb_ret);
                                        break;
                                    }
                                }
                            }
                        }
                        if mapped_ret_arg.is_some() {
                            break;
                        }
                    }
                }
                if mapped_ret_arg.is_some() {
                    break;
                }
                if let Some((nm, nt)) = next_hop {
                    cur_mod = nm;
                    cur_te = nt;
                } else {
                    break;
                }
            }
            if let Some(ref r_arg_te) = mapped_ret_arg {
                self.sema.unify_type_expr(
                    r_arg_te,
                    fut_out_ty,
                    &decl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    tpl_mod,
                    self_ty,
                );
            }
        }
        if expected.is_none()
            && !args
                .iter()
                .any(|a| matches!(a.kind, ExprKind::Closure { .. }))
            && let Some(ok_ty) = self.try_ok_hint
            && let Some(ref ret_te) = decl.ret
        {
            let (umod, exp_rt) = self.expand_type_alias_for_unify(tpl_mod, ret_te.clone());
            if let TypeExprKind::Path { segs, args: rargs } = &exp_rt.kind
                && matches!(
                    segs.last().map(String::as_str),
                    Some("Result" | "CoreResult")
                )
                && let Some(GenericArg::Type(ok_te)) = rargs.first()
            {
                let before_t = inf_types.len();
                let before_c = inf_consts.len();
                self.sema.unify_type_expr(
                    ok_te,
                    ok_ty,
                    &decl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    umod,
                    self_ty,
                );
                if umod != tpl_mod && inf_types.len() == before_t && inf_consts.len() == before_c {
                    self.sema.unify_type_expr(
                        ok_te,
                        ok_ty,
                        &decl.generics,
                        &mut inf_types,
                        &mut inf_consts,
                        tpl_mod,
                        self_ty,
                    );
                }
            }
        }
        // Also unify `impl Future<Output = ...>` (e.g. `async fn wait_for_matching_child<T, F, Fut>(...) -> io::Result<T>`)
        // against `self.arg_future_output` BEFORE checking closure/async arguments in Pass A/B.
        if expected.is_none()
            && let Some(fut_out) = self.arg_future_output
            && let Some(ref ret_te) = decl.ret
            && let TypeExprKind::ImplTrait { assoc_bounds, .. } = &ret_te.kind
            && let Some((_, _, out_te)) =
                assoc_bounds.iter().find(|(_, aname, _)| aname == "Output")
        {
            let (unify_mod, exp_out) = self.expand_type_alias_for_unify(tpl_mod, out_te.clone());
            self.sema.unify_type_expr(
                &exp_out,
                fut_out,
                &decl.generics,
                &mut inf_types,
                &mut inf_consts,
                unify_mod,
                self_ty,
            );
            if unify_mod != tpl_mod
                && let TypeExprKind::Path { segs, args: rargs } = &exp_out.kind
                && matches!(segs.last().map(String::as_str), Some("Result" | "Option"))
                && let Some(GenericArg::Type(ok_te)) = rargs.first()
                && let TypeKind::Enum(et) = self.sema.types.get(fut_out).clone()
                && let Some(ok_v) = et
                    .variants
                    .iter()
                    .find(|v| matches!(v.name.as_str(), "Ok" | "Some") && v.fields.len() == 1)
            {
                self.sema.unify_type_expr(
                    ok_te,
                    ok_v.fields[0].ty,
                    &decl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    tpl_mod,
                    self_ty,
                );
            }
        }
        // Do not bind implicitly-`Sized` generic parameters to unsized `dyn Trait`
        // types from speculative return-type `expected` / `arg_future_output` hints
        // (e.g. `add_dyn_device<T: VmmChipsetDevice>` coerced to `Arc<CloseableMutex<dyn ChipsetDevice>>`).
        inf_types.retain(|k, &mut v| {
            if pre_exp_inf_keys.contains(k)
                || !matches!(self.sema.types.get(v), TypeKind::DynTrait(_))
            {
                return true;
            }
            decl.generics.iter().any(|gp| {
                matches!(
                    gp,
                    GenericParam::Type { name, trait_bounds, .. }
                        if name == k
                            && trait_bounds
                                .iter()
                                .any(|tb| tb.last().map(String::as_str) == Some("?Sized"))
                )
            })
        });
        if let Some(TypeExpr {
            kind: TypeExprKind::ImplFn(fb),
            ..
        }) = &decl.ret
        {
            let expected_fn_sig: Option<(Vec<TypeId>, Option<TypeId>)> = expected
                .and_then(|et| {
                    let inner = self.sema.types.deref_inner(et).unwrap_or(et);
                    match self.sema.types.get(inner) {
                        TypeKind::DynTrait(dt) => {
                            dt.fn_sig.as_ref().map(|(ps, r)| (ps.clone(), Some(*r)))
                        }
                        TypeKind::FnPtr(fp) => Some((fp.params.clone(), Some(fp.ret))),
                        _ => self
                            .sema
                            .closures
                            .get(&inner)
                            .map(|ci| (ci.params.clone(), Some(ci.ret))),
                    }
                })
                .or_else(|| self.expected_closure_sig.clone());
            if let Some((ref exp_params, exp_ret)) = expected_fn_sig {
                for (fbp, &ep) in fb.params.iter().zip(exp_params.iter()) {
                    let (umod, ufbp) = self.expand_type_alias_for_unify(tpl_mod, fbp.clone());
                    self.sema.unify_type_expr(
                        &ufbp,
                        ep,
                        &decl.generics,
                        &mut inf_types,
                        &mut inf_consts,
                        umod,
                        self_ty,
                    );
                }
                if let (Some(fbr), Some(er)) = (fb.ret.as_deref(), exp_ret) {
                    let (umod, ufbr) = self.expand_type_alias_for_unify(tpl_mod, fbr.clone());
                    self.sema.unify_type_expr(
                        &ufbr,
                        er,
                        &decl.generics,
                        &mut inf_types,
                        &mut inf_consts,
                        umod,
                        self_ty,
                    );
                }
            }
        }

        // Method-level generic parameters shadow impl-level generic parameters with the same name.
        let shadowed_impl_subst = impl_subst.map(|isub| {
            let mut filtered = isub.clone();
            for gp in &decl.generics {
                match gp {
                    GenericParam::Type { name, .. } => {
                        filtered.types.remove(name);
                    }
                    GenericParam::Const { name, .. } => {
                        filtered.consts.remove(name);
                    }
                }
            }
            filtered
        });
        let eff_impl_subst = shadowed_impl_subst.as_ref();
        if !decl.where_assoc_bounds.is_empty() || !decl.where_trait_bounds.is_empty() {
            self.propagate_where_bounds(
                &decl.where_assoc_bounds,
                &decl.where_trait_bounds,
                &decl.generics,
                tpl_mod,
                self_ty,
                eff_impl_subst,
                &mut inf_types,
                &mut inf_consts,
                false,
            );
        }
        // Pre-unify `&iter.collect::<IndexVec<_, _>>()` against `&IndexSlice<I, F>` /
        // `&IndexVec<I, F>` using the iterator's element type so associated trait bounds
        // like `F: Deref<Target = &LayoutData<FieldIdx, VariantIdx>>` can resolve `I` before
        // checking the argument.
        for (a, pte) in args.iter().zip(param_tes.iter()) {
            let inner_a = match &a.kind {
                ExprKind::Unary {
                    op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                    expr,
                } => expr.as_ref(),
                _ => a,
            };
            let inner_pte = match &pte.kind {
                TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                _ => pte,
            };
            if let ExprKind::MethodCall {
                receiver,
                method,
                ty_args,
                args: margs,
            } = &inner_a.kind
                && method == "collect"
                && margs.is_empty()
                && let Some(GenericArg::Type(TypeExpr {
                    kind:
                        TypeExprKind::Path {
                            segs: csegs,
                            args: cpargs,
                        },
                    ..
                })) = ty_args.first()
                && cpargs.len() == 2
                && csegs.last().map(String::as_str) == Some("IndexVec")
                && let TypeExprKind::Path {
                    segs: psegs,
                    args: ppargs,
                } = &inner_pte.kind
                && ppargs.len() == 2
                && matches!(
                    psegs.last().map(String::as_str),
                    Some("IndexSlice" | "IndexVec")
                )
                && let GenericArg::Type(elem_pte) = &ppargs[1]
                && let Some(item_ty) = self.infer_for_iter_elem_ty(receiver, false)
            {
                self.sema.unify_type_expr(
                    elem_pte,
                    item_ty,
                    &decl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    tpl_mod,
                    self_ty,
                );
                self.propagate_trait_bound_args(
                    &decl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    tpl_mod,
                );
                if !decl.where_assoc_bounds.is_empty() || !decl.where_trait_bounds.is_empty() {
                    self.propagate_where_bounds(
                        &decl.where_assoc_bounds,
                        &decl.where_trait_bounds,
                        &decl.generics,
                        tpl_mod,
                        self_ty,
                        eff_impl_subst,
                        &mut inf_types,
                        &mut inf_consts,
                        false,
                    );
                }
            }
        }

        let mut checked_args: Vec<Option<HirExpr>> = vec![None; args.len()];

        if decl.name == "alt"
            && args.len() == 1
            && let ExprKind::Tuple(arm_es) = &args[0].kind
            && arm_es.len() >= 2
            && let Some((nom_i, _)) = self.nom_parser_ie
            && arm_es.iter().any(|ae| {
                super::ast_util::expr_needs_inference_hint(ae)
                    || self.expr_has_unbound_generic_ret(ae)
            })
        {
            let mut arm_hirs: Vec<Option<HirExpr>> = vec![None; arm_es.len()];
            let mut arm_ret: Option<TypeId> = incoming_closure_sig.as_ref().and_then(|(_, r)| *r);
            let mut deferred = vec![false; arm_es.len()];
            for (ai, ae) in arm_es.iter().enumerate() {
                if super::ast_util::expr_needs_inference_hint(ae) {
                    deferred[ai] = true;
                } else if let Ok(ha) = self.check_expr(ae, None) {
                    if arm_ret.is_none() {
                        arm_ret = self.sema.closures.get(&ha.ty).map(|c| c.ret).or_else(|| {
                            match self.sema.types.get(ha.ty) {
                                TypeKind::FnPtr(fp) => Some(fp.ret),
                                _ => None,
                            }
                        });
                    }
                    arm_hirs[ai] = Some(ha);
                } else {
                    deferred[ai] = true;
                }
            }
            if let Some(aret) = arm_ret {
                let mut all_ok = true;
                for (ai, ae) in arm_es.iter().enumerate() {
                    if !deferred[ai] {
                        continue;
                    }
                    let prev_csig = self.expected_closure_sig.take();
                    self.expected_closure_sig = Some((vec![nom_i], Some(aret)));
                    let r = self.check_expr(ae, None);
                    self.expected_closure_sig = prev_csig;
                    if let Ok(ha) = r {
                        arm_hirs[ai] = Some(ha);
                    } else {
                        all_ok = false;
                        break;
                    }
                }
                if all_ok {
                    let elems: Vec<HirExpr> = arm_hirs.into_iter().flatten().collect();
                    let elem_tys: Vec<TypeId> = elems.iter().map(|e| e.ty).collect();
                    let tup_ty = self.sema.types.intern_tuple(elem_tys);
                    let ha = HirExpr {
                        kind: HirExprKind::TupleInit(elems),
                        ty: tup_ty,
                        span: args[0].span,
                    };
                    if let Some(isub) = eff_impl_subst {
                        self.sema.push_subst(isub.clone());
                    }
                    self.sema.unify_type_expr(
                        &param_tes[0],
                        tup_ty,
                        &decl.generics,
                        &mut inf_types,
                        &mut inf_consts,
                        tpl_mod,
                        self_ty,
                    );
                    if eff_impl_subst.is_some() {
                        self.sema.pop_subst();
                    }
                    checked_args[0] = Some(ha);
                }
            }
        }

        let mut defer_to_b = vec![false; args.len()];
        let has_closure_arg = args.iter().any(|a| {
            expr_is_closure_like(a)
                || matches!(
                    &a.kind,
                    ExprKind::Path { segs, parent_ty_args, ty_args }
                        if parent_ty_args.is_empty()
                            && ty_args.is_empty()
                            && self
                                .sema
                                .resolve_generic_enum_variant_path(segs, self.mod_id)
                                .is_some()
                )
        });
        for (i, (a, pte)) in args.iter().zip(param_tes.iter()).enumerate() {
            if expr_is_closure_like(a) {
                defer_to_b[i] = true;
            } else if let ExprKind::Call { callee, args: ca } = &a.kind
                && ca.len() == 1
                && expr_is_closure_like(&ca[0])
                && matches!(
                    &callee.kind,
                    ExprKind::Path { segs, parent_ty_args, ty_args: cta }
                        if parent_ty_args.is_empty()
                            && cta.is_empty()
                            && segs.last().map(String::as_str) == Some("Some")
                )
            {
                defer_to_b[i] = true;
            } else if has_closure_arg
                && let ExprKind::Call { callee, args: ca } = &a.kind
                && ca.len() == 1
                && matches!(
                    &callee.kind,
                    ExprKind::Path { segs, parent_ty_args, ty_args: cta }
                        if parent_ty_args.is_empty()
                            && cta.is_empty()
                            && (segs.last().is_some_and(|s| matches!(s.as_str(), "Ok" | "Err"))
                                || self
                                    .sema
                                    .resolve_generic_enum_variant_path(segs, self.mod_id)
                                    .is_some_and(|(egid, _)| {
                                        self.sema.generic_types[egid.0 as usize].generics.len() == 2
                                    })
                                || (segs.last().map(String::as_str) == Some("Some")
                                    && matches!(
                                        &ca[0].kind,
                                        ExprKind::Path { segs: isegs, ty_args: ita, .. }
                                            if ita.is_empty()
                                                && self
                                                    .sema
                                                    .resolve_generic_fn_path(isegs, self.mod_id)
                                                    .is_some()
                                    )))
                )
            {
                // Defer `Ok(x)` / `Err(x)` / `Some(generic_fn)` defaults until sibling closures
                // unify the shared type parameters.
                defer_to_b[i] = true;
            } else {
                let unwrapped = match &pte.kind {
                    TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                    _ => pte,
                };
                let is_fn_bound_param = if let TypeExprKind::Path { segs, args: pargs } =
                    &unwrapped.kind
                    && segs.len() == 1
                    && pargs.is_empty()
                {
                    decl.generics.iter().any(|g| {
                        matches!(
                            g,
                            GenericParam::Type {
                                name,
                                fn_bound: Some(_),
                                ..
                            } if name == &segs[0]
                        )
                    })
                } else {
                    false
                };
                let is_generic_fn_arg_for_ret = if let TypeExprKind::Path { segs, args: pargs } =
                    &unwrapped.kind
                    && segs.len() == 1
                    && pargs.is_empty()
                    && matches!(
                        &a.kind,
                        ExprKind::Path {
                            segs: a_segs,
                            parent_ty_args,
                            ty_args,
                        } if parent_ty_args.is_empty()
                            && ty_args.is_empty()
                            && self
                                .sema
                                .resolve_generic_fn_path(a_segs, self.mod_id)
                                .is_some()
                    ) {
                    decl.generics
                        .iter()
                        .any(|g| matches!(g, GenericParam::Type { name, .. } if name == &segs[0]))
                        && decl
                            .ret
                            .as_ref()
                            .is_some_and(|rt| type_expr_mentions_ident(rt, &segs[0]))
                } else {
                    false
                };
                if is_generic_fn_arg_for_ret
                    || (is_fn_bound_param
                        && (self.expr_has_unbound_generic_ret(a)
                            || matches!(
                                &a.kind,
                                ExprKind::Path {
                                    segs,
                                    parent_ty_args,
                                    ty_args,
                                } if parent_ty_args.is_empty()
                                    && ty_args.is_empty()
                                    && ((segs.len() >= 2
                                        && (self
                                            .sema
                                            .resolve_generic_type_path(
                                                &segs[..segs.len() - 1],
                                                self.mod_id,
                                            )
                                            .is_some()
                                            || self
                                                .sema
                                                .resolve_trait_path(
                                                    &segs[..segs.len() - 1],
                                                    self.mod_id,
                                                )
                                                .is_some()))
                                        || self
                                            .sema
                                            .resolve_generic_fn_path(segs, self.mod_id)
                                            .is_some()
                                        || self
                                            .sema
                                            .resolve_generic_enum_variant_path(segs, self.mod_id)
                                            .is_some())
                            )))
                {
                    defer_to_b[i] = true;
                }
            }
        }
        let is_trait_bound_arg_param = |pte: &TypeExpr| -> bool {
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
                    GenericParam::Type { name, trait_bound_args, .. }
                        if name == pn && !trait_bound_args.is_empty()
                )
            }) || decl.where_trait_bounds.iter().any(|(lhs, _, ta)| {
                !ta.is_empty()
                    && matches!(
                        &lhs.kind,
                        TypeExprKind::Path { segs: ls, args: la }
                            if ls.len() == 1 && la.is_empty() && &ls[0] == pn
                    )
            })
        };
        let mut extra_unbound_defer = Vec::new();
        for (i, (a, pte)) in args.iter().zip(param_tes.iter()).enumerate() {
            if !defer_to_b[i]
                && !is_trait_bound_arg_param(pte)
                && self.expr_has_unbound_generic_ret(a)
                && self.quick_infer_expr_ty(a).is_none()
                && self
                    .try_resolve_under(
                        pte,
                        tpl_mod,
                        self_ty,
                        eff_impl_subst,
                        &inf_types,
                        &inf_consts,
                    )
                    .is_none()
            {
                extra_unbound_defer.push(i);
            }
        }
        let has_concrete_remaining = args.iter().enumerate().any(|(i, a)| {
            !defer_to_b[i]
                && !extra_unbound_defer.contains(&i)
                && !is_untyped_num_lit(a)
                && !is_untyped_int_expr(a)
                && !is_bare_none_path(a)
        });
        if !extra_unbound_defer.is_empty() && has_concrete_remaining {
            for i in extra_unbound_defer {
                defer_to_b[i] = true;
            }
        }
        let is_empty_arr = |ex: &Expr| -> bool {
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
        };
        let mut defer_phase2 = vec![false; args.len()];
        // Defer args containing a bare `None` inside a closure/call when a sibling
        // arg can bind a shared associated-type param first (e.g. `or(map(..., |i| (i, None)), map(..., ...))`).
        let has_any_assoc_bounds = !decl.where_assoc_bounds.is_empty()
            || decl.generics.iter().any(|gp| {
                matches!(gp, GenericParam::Type { assoc_bounds, .. } if !assoc_bounds.is_empty())
            });
        if args.len() >= 2 && has_any_assoc_bounds {
            fn expr_has_bare_none_rec(e: &Expr) -> bool {
                if is_bare_none_path(e) {
                    return true;
                }
                match &e.kind {
                    ExprKind::Call { args, .. } | ExprKind::MethodCall { args, .. } => {
                        args.iter().any(expr_has_bare_none_rec)
                    }
                    ExprKind::Closure { body, .. } => expr_has_bare_none_rec(body),
                    ExprKind::Tuple(es) | ExprKind::Array(es) => {
                        es.iter().any(expr_has_bare_none_rec)
                    }
                    ExprKind::Block { block, .. } => {
                        block.tail.as_deref().is_some_and(expr_has_bare_none_rec)
                    }
                    _ => false,
                }
            }
            let none_flags: Vec<bool> = args.iter().map(expr_has_bare_none_rec).collect();
            if none_flags.iter().any(|&b| b) && none_flags.iter().any(|&b| !b) {
                for (i, &has_none) in none_flags.iter().enumerate() {
                    if has_none && !defer_to_b[i] {
                        defer_to_b[i] = true;
                        defer_phase2[i] = true;
                    }
                }
            }
        }
        if args.len() == 1
            && !defer_to_b[0]
            && (is_bare_none_path(&args[0])
                || matches!(
                    &args[0].kind,
                    ExprKind::Closure { params, ret: None, body, .. }
                        if params.is_empty() && is_bare_none_path(body)
                ))
        {
            defer_to_b[0] = true;
            defer_phase2[0] = true;
        }
        // If any non-closure callable argument (e.g. `Vec::as_slice` in
        // `opt.map_or(&[][..], Vec::as_slice)`) is deferred to Pass B, also defer
        // bare `None` and empty array/slice literals whose type parameter may be
        // unified by that callable's return type.
        if defer_to_b
            .iter()
            .enumerate()
            .any(|(j, &d)| d && !matches!(args[j].kind, ExprKind::Closure { .. }))
        {
            for (i, a) in args.iter().enumerate() {
                if !defer_to_b[i] && (is_bare_none_path(a) || is_empty_arr(a)) {
                    defer_to_b[i] = true;
                }
            }
        }
        // For `opt.map_or(1, NonZeroUsize::into)` where `default` is an untyped int literal
        // and `f` is `<NonZero<Int>>::into` / `Into::into`, bind `U = Int` instead of
        // letting reflexive `From<T> for T` pick `U = NonZero<Int>`.
        if decl.name == "map_or"
            && args.len() == 2
            && param_tes.len() == 2
            && is_untyped_int_expr(&args[0])
            && let TypeExprKind::Path {
                segs: u_segs,
                args: u_args,
            } = &param_tes[0].kind
            && u_segs.len() == 1
            && u_args.is_empty()
            && !inf_types.contains_key(&u_segs[0])
            && let ExprKind::Path {
                segs: fsegs,
                parent_ty_args: fpa,
                ty_args: fta,
            } = &args[1].kind
            && fpa.is_empty()
            && fta.is_empty()
            && fsegs.last().map(String::as_str) == Some("into")
            && let Some(st) = self_ty
            && let Some((og, omargs)) = self.sema.mono_type_origin.get(&st).cloned()
            && Some(og) == self.sema.core_option_gid()
            && let Some(&MonoArg::Type(opt_inner)) = omargs.first()
            && !self.sema.types.is_int(opt_inner)
            && let Some(from_tid) = self.sema.core_trait_id("convert", "From")
        {
            let int_cands = [
                TY_U8, TY_U16, TY_U32, TY_U64, TY_U128, TY_USIZE, TY_I8, TY_I16, TY_I32, TY_I64,
                TY_I128, TY_ISIZE,
            ];
            let mut matched: Option<TypeId> = None;
            let mut ambiguous = false;
            for &cand in &int_cands {
                if self
                    .sema
                    .find_trait_impl_method_with_trait_args(
                        cand,
                        "from",
                        Some(from_tid),
                        &[opt_inner],
                    )
                    .is_some()
                {
                    if matched.is_some() {
                        ambiguous = true;
                        break;
                    }
                    matched = Some(cand);
                }
            }
            if !ambiguous && let Some(int_ty) = matched {
                inf_types.insert(u_segs[0].clone(), int_ty);
            }
        }
        // If any closure/callable is deferred to Pass B and another argument's
        // parameter is an unbound type param appearing only in that callable's
        // return type (e.g. `opt.map_or(Ok(None), |x| ...)`), defer it to phase 2
        // of Pass B so the closure binds the return type first.
        if defer_to_b.iter().any(|&d| d) {
            let mut deferred_fbs = Vec::new();
            for (j, &d) in defer_to_b.iter().enumerate() {
                if !d {
                    continue;
                }
                let pte_j = &param_tes[j];
                let unwrapped_j = match &pte_j.kind {
                    TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                    _ => pte_j,
                };
                if let TypeExprKind::ImplFn(fb) = &unwrapped_j.kind {
                    deferred_fbs.push(fb);
                } else if let TypeExprKind::Path { segs, args: pargs } = &unwrapped_j.kind
                    && segs.len() == 1
                    && pargs.is_empty()
                    && let Some(fb) = decl.generics.iter().find_map(|g| match g {
                        GenericParam::Type {
                            name,
                            fn_bound: Some(fb),
                            ..
                        } if name == &segs[0] => Some(fb),
                        _ => None,
                    })
                {
                    deferred_fbs.push(fb);
                }
            }
            if !deferred_fbs.is_empty() {
                let is_result_ctor = |e: &Expr| -> bool {
                    matches!(
                        &e.kind,
                        ExprKind::Call { callee, args }
                            if args.len() == 1
                                && matches!(
                                    &callee.kind,
                                    ExprKind::Path { segs, parent_ty_args, ty_args }
                                        if parent_ty_args.is_empty()
                                            && ty_args.is_empty()
                                            && matches!(segs.last().map(String::as_str), Some("Ok" | "Err"))
                                )
                    )
                };
                for (i, (a, pte)) in args.iter().zip(param_tes.iter()).enumerate() {
                    if defer_to_b[i]
                        || (!super::ast_util::expr_needs_inference_hint(a) && !is_result_ctor(a))
                    {
                        continue;
                    }
                    if let TypeExprKind::Path { segs, args: pargs } = &pte.kind
                        && segs.len() == 1
                        && pargs.is_empty()
                        && self
                            .try_resolve_under(
                                pte,
                                tpl_mod,
                                self_ty,
                                eff_impl_subst,
                                &inf_types,
                                &inf_consts,
                            )
                            .is_none()
                    {
                        let pname = &segs[0];
                        let in_ret = deferred_fbs.iter().any(|fb| {
                            fb.ret.as_deref().is_some_and(|r| {
                                super::ast_util::type_expr_mentions_ident_directly(r, pname)
                            })
                        });
                        let in_param = deferred_fbs.iter().any(|fb| {
                            fb.params.iter().any(|p| {
                                super::ast_util::type_expr_mentions_ident_directly(p, pname)
                            })
                        });
                        if in_ret && !in_param {
                            defer_to_b[i] = true;
                            defer_phase2[i] = true;
                        }
                    } else if self
                        .try_resolve_under(
                            pte,
                            tpl_mod,
                            self_ty,
                            eff_impl_subst,
                            &inf_types,
                            &inf_consts,
                        )
                        .is_none()
                    {
                        let mentions_deferred_ret_only_gp = decl.generics.iter().any(|gp| {
                            let GenericParam::Type { name: gp_name, .. } = gp else {
                                return false;
                            };
                            if inf_types.contains_key(gp_name)
                                || !super::ast_util::type_expr_mentions_ident_directly(pte, gp_name)
                            {
                                return false;
                            }
                            let in_ret = deferred_fbs.iter().any(|fb| {
                                fb.ret.as_deref().is_some_and(|r| {
                                    super::ast_util::type_expr_mentions_ident_directly(r, gp_name)
                                })
                            });
                            let in_param = deferred_fbs.iter().any(|fb| {
                                fb.params.iter().any(|p| {
                                    super::ast_util::type_expr_mentions_ident_directly(p, gp_name)
                                })
                            });
                            in_ret && !in_param
                        });
                        if mentions_deferred_ret_only_gp {
                            defer_to_b[i] = true;
                            defer_phase2[i] = true;
                        }
                    }
                }
            }
            // For `iter.scan(0, |st, x| { *st += expr; ... })`, infer `St` from the closure body
            // before Pass 1 defaults the untyped initial state literal `0` to `i32`.
            if decl.name == "scan"
                && args.len() == 2
                && param_tes.len() == 2
                && is_untyped_int_expr(&args[0])
                && let TypeExprKind::Path {
                    segs: st_segs,
                    args: st_args,
                } = &param_tes[0].kind
                && st_segs.len() == 1
                && st_args.is_empty()
                && !inf_types.contains_key(&st_segs[0])
                && let ExprKind::Closure {
                    params: cparams,
                    body: cbody,
                    ..
                } = &args[1].kind
                && cparams.len() == 2
                && let PatKind::Ident {
                    name: st_var,
                    subpat: None,
                    ..
                } = &cparams[0].pat.kind
            {
                let mark = self.hint_env.len();
                if let Some(st) = self_ty
                    && let Some(it_tid) = self.sema.core_trait_id("iter", "Iterator")
                    && let Some(it_ty) = self.sema.resolve_assoc_type(st, Some(it_tid), "Item")
                {
                    self.push_pat_hint_bindings(&cparams[1].pat, it_ty, st_var);
                }
                let st_hint = self
                    .scan_expr_for_var_hint(st_var, cbody)
                    .map(|t| self.sema.types.deref_inner(t).unwrap_or(t))
                    .filter(|&t| self.sema.types.is_int(t));
                self.hint_env.truncate(mark);
                if let Some(st_ty) = st_hint {
                    inf_types.insert(st_segs[0].clone(), st_ty);
                }
            }
            // For `iter.fold(init, |acc: T, x| ...)` and `iter.fold((0, 0, 0), |(a, b, c), x| ...)`,
            // infer the accumulator type `B` from an explicit closure parameter annotation or from
            // the closure body before Pass 1 checks `init` (which may contain `None` or untyped ints).
            if matches!(decl.name.as_str(), "fold" | "try_fold")
                && args.len() == 2
                && param_tes.len() == 2
                && let TypeExprKind::Path {
                    segs: b_segs,
                    args: b_args,
                } = &param_tes[0].kind
                && b_segs.len() == 1
                && b_args.is_empty()
                && !inf_types.contains_key(&b_segs[0])
                && let ExprKind::Closure {
                    params: cparams,
                    body: cbody,
                    ..
                } = &args[1].kind
                && cparams.len() == 2
            {
                if let Some(acc_te) = &cparams[0].ty
                    && !type_expr_has_infer(acc_te)
                    && let Ok(acc_ty) = self.sema.resolve_type(acc_te, self.mod_id, self.self_ty)
                {
                    inf_types.insert(b_segs[0].clone(), acc_ty);
                } else if decl.name == "fold"
                    && (is_untyped_int_expr(&args[0])
                        || matches!(&args[0].kind, ExprKind::Tuple(es) if es.iter().any(is_untyped_int_expr)))
                {
                    let mark = self.hint_env.len();
                    if let Some(st) = self_ty
                        && let Some(it_tid) = self.sema.core_trait_id("iter", "Iterator")
                        && let Some(it_ty) = self.sema.resolve_assoc_type(st, Some(it_tid), "Item")
                    {
                        self.push_pat_hint_bindings(&cparams[1].pat, it_ty, "");
                    }
                    let inferred_b = match (&args[0].kind, &cparams[0].pat.kind) {
                        (ExprKind::Tuple(init_es), PatKind::Tuple { elems: pat_es, .. })
                            if init_es.len() == pat_es.len() =>
                        {
                            let mut slots: Vec<Option<TypeId>> = Vec::with_capacity(init_es.len());
                            for (ie, pe) in init_es.iter().zip(pat_es.iter()) {
                                let slot = if !is_untyped_int_expr(ie)
                                    && !super::expr_needs_inference_hint(ie)
                                {
                                    self.quick_infer_expr_ty(ie)
                                } else if let PatKind::Ident {
                                    name: vn,
                                    subpat: None,
                                    ..
                                } = &pe.kind
                                {
                                    self.scan_expr_for_var_hint(vn, cbody)
                                        .filter(|&t| self.sema.types.is_int(t))
                                } else {
                                    None
                                };
                                if let Some(st) = slot {
                                    self.push_pat_hint_bindings(pe, st, "");
                                } else {
                                    self.push_pat_shadow_none(pe, "");
                                }
                                slots.push(slot);
                            }
                            if slots.iter().any(Option::is_none)
                                && let Some(bt) = self.quick_infer_expr_ty(cbody)
                                && let TypeKind::Tuple(btt) = self.sema.types.get(bt).clone()
                                && btt.elems.len() == slots.len()
                            {
                                for (slot, &et) in slots.iter_mut().zip(btt.elems.iter()) {
                                    if slot.is_none() {
                                        *slot = Some(et);
                                    }
                                }
                            }
                            if slots.iter().all(Option::is_some) {
                                Some(
                                    self.sema.types.intern_tuple(
                                        slots.into_iter().map(Option::unwrap).collect(),
                                    ),
                                )
                            } else {
                                None
                            }
                        }
                        (
                            _,
                            PatKind::Ident {
                                name: vn,
                                subpat: None,
                                ..
                            },
                        ) if is_untyped_int_expr(&args[0]) => self
                            .scan_expr_for_var_hint(vn, cbody)
                            .filter(|&t| self.sema.types.is_int(t))
                            .or_else(|| {
                                self.push_pat_shadow_none(&cparams[0].pat, "");
                                self.quick_infer_expr_ty(cbody)
                                    .filter(|&t| self.sema.types.is_int(t))
                            }),
                        _ => None,
                    };
                    self.hint_env.truncate(mark);
                    if let Some(b_ty) = inferred_b {
                        inf_types.insert(b_segs[0].clone(), b_ty);
                    }
                }
            }
            // Synthesize `Result<T, E>` for `opt.map_or(Ok(v), Err)` / `opt.map_or(Err(e), Ok)`
            // where `default: U` supplies one side (`Ok(v)`) and `f: FnOnce(P) -> U` is the
            // complementary bare tuple-enum constructor (`Err`) with known param `P`.
            if args.len() == 2
                && defer_to_b[0]
                && defer_to_b[1]
                && let TypeExprKind::Path {
                    segs: u_segs,
                    args: u_args,
                } = &param_tes[0].kind
                && u_segs.len() == 1
                && u_args.is_empty()
                && !inf_types.contains_key(&u_segs[0])
                && let Some(fb) = match &param_tes[1].kind {
                    TypeExprKind::ImplFn(fb) => Some(fb),
                    TypeExprKind::Path { segs, args: pargs }
                        if segs.len() == 1 && pargs.is_empty() =>
                    {
                        decl.generics.iter().find_map(|g| match g {
                            GenericParam::Type {
                                name,
                                fn_bound: Some(fb),
                                ..
                            } if name == &segs[0] => Some(fb),
                            _ => None,
                        })
                    }
                    _ => None,
                }
                && fb.params.len() == 1
                && fb.ret.as_deref().is_some_and(|r| {
                    matches!(
                        &r.kind,
                        TypeExprKind::Path { segs, args } if segs.len() == 1 && args.is_empty() && segs[0] == u_segs[0]
                    )
                })
                && let Some(f_param_ty) = self.try_resolve_under(
                    &fb.params[0],
                    tpl_mod,
                    self_ty,
                    eff_impl_subst,
                    &inf_types,
                    &inf_consts,
                )
                && let ExprKind::Path {
                    segs: f_segs,
                    parent_ty_args: f_pta,
                    ty_args: f_ta,
                } = &args[1].kind
                && f_pta.is_empty()
                && f_ta.is_empty()
                && let Some(f_var) = f_segs.last().map(String::as_str)
                && matches!(f_var, "Ok" | "Err")
                && let ExprKind::Call {
                    callee: d_callee,
                    args: d_args,
                } = &args[0].kind
                && d_args.len() == 1
                && let ExprKind::Path {
                    segs: d_segs,
                    parent_ty_args: d_pta,
                    ty_args: d_ta,
                } = &d_callee.kind
                && d_pta.is_empty()
                && d_ta.is_empty()
                && let Some(d_var) = d_segs.last().map(String::as_str)
                && ((d_var == "Ok" && f_var == "Err") || (d_var == "Err" && f_var == "Ok"))
                && let Some(d_inner_ty) = self.quick_infer_expr_ty(&d_args[0]).or_else(|| {
                    matches!(&d_args[0].kind, ExprKind::Tuple(es) if es.is_empty())
                        .then_some(TY_UNIT)
                })
                && let Some(res_gid) = self.sema.core_result_gid()
            {
                let (ok_t, err_t) = if d_var == "Ok" {
                    (d_inner_ty, f_param_ty)
                } else {
                    (f_param_ty, d_inner_ty)
                };
                if let Ok(res_ty) = self.sema.instantiate_generic_type_mono(
                    res_gid,
                    vec![MonoArg::Type(ok_t), MonoArg::Type(err_t)],
                    span,
                ) {
                    inf_types.insert(u_segs[0].clone(), res_ty);
                }
            }
            // Synthesize raw-pointer return type for `opt.map_or(ptr::null(), |c| c)` /
            // `opt.map_or(ptr::null_mut(), |c| c)` where `opt: Option<&T>` or `Option<&mut T>`.
            if args.len() == 2
                && defer_to_b[1]
                && let TypeExprKind::Path {
                    segs: u_segs,
                    args: u_args,
                } = &param_tes[0].kind
                && u_segs.len() == 1
                && u_args.is_empty()
                && !inf_types.contains_key(&u_segs[0])
                && let ExprKind::Call {
                    callee: d_callee,
                    args: d_args,
                } = &args[0].kind
                && d_args.is_empty()
                && let ExprKind::Path {
                    segs: d_segs,
                    parent_ty_args: d_pta,
                    ty_args: d_ta,
                } = &d_callee.kind
                && d_pta.is_empty()
                && d_ta.is_empty()
                && let Some(null_kind) = d_segs
                    .last()
                    .map(String::as_str)
                    .filter(|s| matches!(*s, "null" | "null_mut"))
                && let ExprKind::Closure {
                    params: cparams,
                    body: cbody,
                    ..
                } = &args[1].kind
                && cparams.len() == 1
                && let PatKind::Ident {
                    name: cname,
                    subpat: None,
                    ..
                } = &cparams[0].pat.kind
                && super::ast_util::is_var_path(cbody, cname)
                && let Some(fb) = match &param_tes[1].kind {
                    TypeExprKind::ImplFn(fb) => Some(fb),
                    TypeExprKind::Path { segs, args: pargs }
                        if segs.len() == 1 && pargs.is_empty() =>
                    {
                        decl.generics.iter().find_map(|g| match g {
                            GenericParam::Type {
                                name,
                                fn_bound: Some(fb),
                                ..
                            } if name == &segs[0] => Some(fb),
                            _ => None,
                        })
                    }
                    _ => None,
                }
                && fb.params.len() == 1
                && fb.ret.as_deref().is_some_and(|r| {
                    matches!(
                        &r.kind,
                        TypeExprKind::Path { segs, args }
                            if segs.len() == 1 && args.is_empty() && segs[0] == u_segs[0]
                    )
                })
                && let Some(f_param_ty) = self.try_resolve_under(
                    &fb.params[0],
                    tpl_mod,
                    self_ty,
                    eff_impl_subst,
                    &inf_types,
                    &inf_consts,
                )
                && let Some(inner_t) = self.sema.types.deref_inner(f_param_ty)
            {
                let ptr_ty = self.sema.types.intern_ptr(null_kind == "null_mut", inner_t);
                inf_types.insert(u_segs[0].clone(), ptr_ty);
            }
            // Synthesize 2-param enum (`Either<L, R>` / `Result<T, E>`) for
            // `opt.map_or(Either::Right(d0), |p| Either::Left(c0))` or
            // `opt.map_or(Either::Right(d0), Either::Left)`.
            if args.len() == 2
                && defer_to_b[0]
                && defer_to_b[1]
                && let TypeExprKind::Path {
                    segs: u_segs,
                    args: u_args,
                } = &param_tes[0].kind
                && u_segs.len() == 1
                && u_args.is_empty()
                && !inf_types.contains_key(&u_segs[0])
                && let Some(fb) = match &param_tes[1].kind {
                    TypeExprKind::ImplFn(fb) => Some(fb),
                    TypeExprKind::Path { segs, args: pargs }
                        if segs.len() == 1 && pargs.is_empty() =>
                    {
                        decl.generics.iter().find_map(|g| match g {
                            GenericParam::Type {
                                name,
                                fn_bound: Some(fb),
                                ..
                            } if name == &segs[0] => Some(fb),
                            _ => None,
                        })
                    }
                    _ => None,
                }
                && fb.params.len() == 1
                && fb.ret.as_deref().is_some_and(|r| {
                    matches!(
                        &r.kind,
                        TypeExprKind::Path { segs, args }
                            if segs.len() == 1 && args.is_empty() && segs[0] == u_segs[0]
                    )
                })
                && let Some(f_param_ty) = self.try_resolve_under(
                    &fb.params[0],
                    tpl_mod,
                    self_ty,
                    eff_impl_subst,
                    &inf_types,
                    &inf_consts,
                )
                && let ExprKind::Call {
                    callee: d_callee,
                    args: d_args,
                } = &args[0].kind
                && d_args.len() == 1
                && let ExprKind::Path {
                    segs: d_segs,
                    parent_ty_args: d_pta,
                    ty_args: d_ta,
                } = &d_callee.kind
                && d_pta.is_empty()
                && d_ta.is_empty()
                && let Some((d_egid, d_vidx)) = self
                    .sema
                    .resolve_generic_enum_variant_path(d_segs, self.mod_id)
            {
                let c_variant_info = match &args[1].kind {
                    ExprKind::Path {
                        segs: c_segs,
                        parent_ty_args: c_pta,
                        ty_args: c_ta,
                    } if c_pta.is_empty() && c_ta.is_empty() => Some((c_segs.clone(), None)),
                    ExprKind::Closure {
                        params: cparams,
                        body: cbody,
                        ..
                    } if cparams.len() == 1 => {
                        let mut eff_cbody = cbody.as_ref();
                        while let ExprKind::Block { block, .. } = &eff_cbody.kind {
                            if block.stmts.is_empty()
                                && let Some(t) = block.tail.as_deref()
                            {
                                eff_cbody = t;
                            } else {
                                break;
                            }
                        }
                        if let ExprKind::Call {
                            callee: c_callee,
                            args: c_args,
                        } = &eff_cbody.kind
                            && c_args.len() == 1
                            && let ExprKind::Path {
                                segs: c_segs,
                                parent_ty_args: c_pta,
                                ty_args: c_ta,
                            } = &c_callee.kind
                            && c_pta.is_empty()
                            && c_ta.is_empty()
                        {
                            Some((c_segs.clone(), Some((&cparams[0].pat, &c_args[0]))))
                        } else {
                            None
                        }
                    }
                    _ => None,
                };
                if let Some((c_segs, c_inner_opt)) = c_variant_info
                    && let Some((c_egid, c_vidx)) = self
                        .sema
                        .resolve_generic_enum_variant_path(&c_segs, self.mod_id)
                    && d_egid == c_egid
                    && d_vidx != c_vidx
                {
                    let etpl = self.sema.generic_types[d_egid.0 as usize].clone();
                    if etpl.generics.len() == 2
                        && let GenericTypeKind::Enum(ed) = &etpl.kind
                        && let (Some(dv), Some(cv)) =
                            (ed.variants.get(d_vidx), ed.variants.get(c_vidx))
                        && let (StructKind::Tuple(dfs), StructKind::Tuple(cfs)) =
                            (&dv.kind, &cv.kind)
                        && dfs.len() == 1
                        && cfs.len() == 1
                    {
                        let d_ty_opt = self.quick_infer_expr_ty(&d_args[0]).or_else(|| {
                            let err_mark = self.sema.errors.len();
                            let r = self.check_expr(&d_args[0], None).ok().map(|h| h.ty);
                            self.sema.errors.truncate(err_mark);
                            r
                        });
                        let c_ty_opt = if let Some((cpat, carg0)) = c_inner_opt {
                            let hmark = self.hint_env.len();
                            self.push_pat_hint_bindings(cpat, f_param_ty, "");
                            let quick = self.quick_infer_expr_ty(carg0);
                            self.hint_env.truncate(hmark);
                            quick.or_else(|| {
                                let err_mark = self.sema.errors.len();
                                let local_mark = self.locals.len();
                                self.push_scope();
                                let bind_ok = self.check_pat(cpat, f_param_ty).is_ok();
                                let r = if bind_ok {
                                    self.check_expr(carg0, None).ok().map(|h| h.ty)
                                } else {
                                    None
                                };
                                self.pop_scope();
                                self.locals.truncate(local_mark);
                                self.sema.errors.truncate(err_mark);
                                r
                            })
                        } else {
                            Some(f_param_ty)
                        };
                        if let (Some(dt), Some(ct)) = (d_ty_opt, c_ty_opt) {
                            let mut e_inf_t = BTreeMap::new();
                            let mut e_inf_c = BTreeMap::new();
                            self.sema.unify_type_expr(
                                &dfs[0].ty,
                                dt,
                                &etpl.generics,
                                &mut e_inf_t,
                                &mut e_inf_c,
                                etpl.mod_id,
                                None,
                            );
                            self.sema.unify_type_expr(
                                &cfs[0].ty,
                                ct,
                                &etpl.generics,
                                &mut e_inf_t,
                                &mut e_inf_c,
                                etpl.mod_id,
                                None,
                            );
                            if let Ok((_, emargs)) = self.finalize_generic_bindings(
                                &etpl.name,
                                &etpl.generics,
                                &e_inf_t,
                                &e_inf_c,
                                etpl.mod_id,
                                span,
                            ) && let Ok(ety) = self
                                .sema
                                .instantiate_generic_type_mono(d_egid, emargs, span)
                            {
                                inf_types.insert(u_segs[0].clone(), ety);
                            }
                        }
                    }
                }
            }
        }

        // Pass A1: non-closure, non-deferred arguments.
        // Pass A2: untyped number literals and un-turbofished `.cast()` calls (now informed by A1 bindings).
        let try_err_hint_for_a = self.try_err_hint;
        let is_deferred_a = |e: &Expr, sema: &crate::rust::sema::Sema, mod_id: usize| -> bool {
            is_untyped_num_lit(e)
                || is_untyped_int_expr(e)
                || is_bare_none_path(e)
                || expr_has_untyped_num_lit(e)
                || is_empty_arr(e)
                || (try_err_hint_for_a.is_some()
                    && match &e.kind {
                        ExprKind::Path {
                            segs,
                            parent_ty_args,
                            ty_args,
                        } if segs.len() >= 2 && parent_ty_args.is_empty() && ty_args.is_empty() => {
                            sema.resolve_generic_enum_variant_path(segs, mod_id)
                                .is_some()
                                || (sema
                                    .resolve_enum_variant_path(segs, mod_id, self_ty)
                                    .is_none()
                                    && super::ast_util::expr_needs_inference_hint(e))
                        }
                        ExprKind::Call { callee, .. }
                            if matches!(
                                &callee.kind,
                                ExprKind::Path { segs, parent_ty_args, ty_args }
                                    if segs.len() >= 2
                                        && parent_ty_args.is_empty()
                                        && ty_args.is_empty()
                                        && sema.resolve_generic_enum_variant_path(segs, mod_id).is_some()
                            ) =>
                        {
                            true
                        }
                        ExprKind::StructLit { path, .. }
                            if sema
                                .resolve_enum_variant_path(path, mod_id, self_ty)
                                .is_some()
                                || sema.resolve_type_path(path, mod_id, self_ty).is_some() =>
                        {
                            false
                        }
                        _ => super::ast_util::expr_needs_inference_hint(e),
                    })
                || matches!(
                    &e.kind,
                    ExprKind::MethodCall { method, ty_args, args, .. }
                        if method == "cast" && ty_args.is_empty() && args.is_empty()
                )
        };
        let outer_rfo = self.arg_future_output;
        let outer_try_ok = self.try_ok_hint;
        if decl.name == "parse_terminated"
            && let Some(ok_t) = outer_try_ok
            && let Some(GenericParam::Type { name, .. }) = decl.generics.first()
        {
            inf_types.entry(name.clone()).or_insert(ok_t);
        }
        let pending_arg0 = self.pending_arg0_hint.take();
        for pass_untyped in [false, true] {
            if pass_untyped {
                // Before Pass A2 (untyped args like `0`, `None`) and Pass B (closures like
                // `|row| row.get(0)`), unify unbound `Result` `Ok` generic return params against
                // `outer_try_ok` (e.g. `tx.query_row(..., |row| row.get(0)).optional()?`,
                // `serde_json::from_str(json).inspect_err(...).ok()?`). Do NOT unify `Option`
                // returns here because `Option::map(...).transpose()?` has `outer_try_ok` equal to
                // `Option<T>` while `Option::map`'s closure returns `Result<T, E>`.
                if let Some(ok_ty) = outer_try_ok
                    && !try_ok_is_nested_result_closure
                    && let Some(ret_te) = &decl.ret
                {
                    let (unify_mod, exp_rt) =
                        self.expand_type_alias_for_unify(tpl_mod, ret_te.clone());
                    if let TypeExprKind::Path { segs, args: rargs } = &exp_rt.kind
                        && segs.last().map(String::as_str) == Some("Result")
                        && let Some(GenericArg::Type(ok_te)) = rargs.first()
                    {
                        let before = inf_types.len() + inf_consts.len();
                        self.sema.unify_type_expr(
                            ok_te,
                            ok_ty,
                            &decl.generics,
                            &mut inf_types,
                            &mut inf_consts,
                            tpl_mod,
                            self_ty,
                        );
                        if inf_types.len() + inf_consts.len() == before && unify_mod != tpl_mod {
                            self.sema.unify_type_expr(
                                ok_te,
                                ok_ty,
                                &decl.generics,
                                &mut inf_types,
                                &mut inf_consts,
                                unify_mod,
                                self_ty,
                            );
                        }
                    }
                }
                // For `iter.try_fold(0, |n, x| ...)` or `iter.try_fold((0, None), ...)` where
                // `init` needs an inference hint and `B` is still unbound after Pass A1, seed `B`
                // from `expected`'s `Ok`/`Some` payload or `outer_try_ok` before Pass A2.
                if decl.name == "try_fold"
                    && args.len() == 2
                    && param_tes.len() == 2
                    && (is_untyped_int_expr(&args[0]) || super::expr_needs_inference_hint(&args[0]))
                    && let TypeExprKind::Path {
                        segs: b_segs,
                        args: b_args,
                    } = &param_tes[0].kind
                    && b_segs.len() == 1
                    && b_args.is_empty()
                    && !inf_types.contains_key(&b_segs[0])
                {
                    let try_ok = outer_try_ok.or_else(|| {
                        expected.and_then(|et| match self.sema.types.get(et) {
                            TypeKind::Enum(en) => en
                                .variants
                                .iter()
                                .find(|v| {
                                    matches!(v.name.as_str(), "Ok" | "Some") && v.fields.len() == 1
                                })
                                .map(|v| v.fields[0].ty),
                            _ => None,
                        })
                    });
                    if let Some(bt) = try_ok
                        && (!is_untyped_int_expr(&args[0]) || self.sema.types.is_int(bt))
                    {
                        inf_types.insert(b_segs[0].clone(), bt);
                    }
                }
                // Before Pass A2 checks deferred error-variant arguments (e.g.
                // `opt.ok_or(Error::PacketBufferOverflow)?` or `opt.ok_or(Error::PacketParse(...))?`),
                // unify any still-unbound `Err` type parameter in `decl.ret` (`Result<_, E>`)
                // against `self.try_err_hint`.
                if let Some(try_err_ty) = self.try_err_hint
                    && let Some(ret_te) = &decl.ret
                {
                    let (unify_mod, exp_rt) =
                        self.expand_type_alias_for_unify(tpl_mod, ret_te.clone());
                    if let TypeExprKind::Path { segs, args: rargs } = &exp_rt.kind
                        && rargs.len() == 2
                        && let GenericArg::Type(err_te) = &rargs[1]
                        && self
                            .sema
                            .resolve_generic_type_path(segs, unify_mod)
                            .map(|g| self.unwrap_generic_type_alias(g))
                            == self.sema.core_result_gid()
                    {
                        let err_is_wrapper = matches!(
                            &err_te.kind,
                            TypeExprKind::Path { args: ea, .. } if !ea.is_empty()
                        );
                        if !defer_to_b.iter().any(|&d| d)
                            || decl.name == "ok_or_raise"
                            || err_is_wrapper
                        {
                            let before_try_err = inf_types.len() + inf_consts.len();
                            self.sema.unify_type_expr(
                                err_te,
                                try_err_ty,
                                &decl.generics,
                                &mut inf_types,
                                &mut inf_consts,
                                unify_mod,
                                self_ty,
                            );
                            if inf_types.len() + inf_consts.len() == before_try_err
                                && let Some(boxed_err) = self.sema.box_inner_ty(try_err_ty)
                            {
                                self.sema.unify_type_expr(
                                    err_te,
                                    boxed_err,
                                    &decl.generics,
                                    &mut inf_types,
                                    &mut inf_consts,
                                    unify_mod,
                                    self_ty,
                                );
                            }
                            if inf_types.len() + inf_consts.len() == before_try_err
                                && err_is_wrapper
                                && let TypeExprKind::Path { segs: esegs, .. } = &err_te.kind
                                && let Some(err_gid) = self
                                    .sema
                                    .resolve_generic_type_path(esegs, unify_mod)
                                    .map(|g| self.unwrap_generic_type_alias(g))
                                && let Some(from_tid) = self.sema.core_trait_id("convert", "From")
                            {
                                let cands = self
                                    .sema
                                    .collect_trait_impl_candidates(from_tid, try_err_ty);
                                let mut unique_src: Option<TypeId> = None;
                                let mut multi = false;
                                for ti_idx in cands {
                                    let imp_mod = self.sema.trait_impls[ti_idx].mod_id;
                                    let block =
                                        alloc::rc::Rc::clone(&self.sema.trait_impls[ti_idx].block);
                                    let Some((_, ref targs)) = block.trait_path else {
                                        continue;
                                    };
                                    let Some(GenericArg::Type(src_te)) = targs.first() else {
                                        continue;
                                    };
                                    let src_matches = match &src_te.kind {
                                        TypeExprKind::Path { segs: ssegs, .. } => {
                                            self.sema
                                                .resolve_generic_type_path(ssegs, imp_mod)
                                                .map(|g| self.unwrap_generic_type_alias(g))
                                                == Some(err_gid)
                                        }
                                        _ => false,
                                    };
                                    if !src_matches {
                                        continue;
                                    }
                                    let Some(isub) = self.sema.match_impl_target(
                                        &block.generics,
                                        &block.target,
                                        try_err_ty,
                                        imp_mod,
                                    ) else {
                                        continue;
                                    };
                                    if let Some(src_ty) = self.try_resolve_under(
                                        src_te,
                                        imp_mod,
                                        Some(try_err_ty),
                                        Some(&isub),
                                        &BTreeMap::new(),
                                        &BTreeMap::new(),
                                    ) {
                                        if unique_src.is_some_and(|u| u != src_ty) {
                                            multi = true;
                                            break;
                                        }
                                        unique_src = Some(src_ty);
                                    }
                                }
                                if !multi && let Some(src_ty) = unique_src {
                                    self.sema.unify_type_expr(
                                        err_te,
                                        src_ty,
                                        &decl.generics,
                                        &mut inf_types,
                                        &mut inf_consts,
                                        unify_mod,
                                        self_ty,
                                    );
                                }
                            }
                        }
                    }
                }
                // Pre-seed still-uninferred generic params from deferred closure arg bodies
                // AFTER Pass A1 concrete args (so e.g. `try_fold(self, |target, tok| ...)`
                // keeps `B = &Value` from `self`), BEFORE Pass A2 bare-`None` args (e.g.
                // `vp.send.call(|x| DebugEvent::SetDebugState(x), None)`).
                for (a, pte) in args.iter().zip(param_tes.iter()) {
                    if let ExprKind::Closure {
                        params: cparams,
                        body: cbody,
                        ..
                    } = &a.kind
                        && let TypeExprKind::Path {
                            segs: psegs,
                            args: pargs,
                        } = &pte.kind
                        && psegs.len() == 1
                        && pargs.is_empty()
                        && let Some(GenericParam::Type {
                            fn_bound: Some(fb), ..
                        }) = decl.generics.iter().find(
                            |gp| matches!(gp, GenericParam::Type { name, .. } if name == &psegs[0]),
                        )
                        && fb.params.len() == cparams.len()
                    {
                        for (cp, fbp) in cparams.iter().zip(fb.params.iter()) {
                            if let PatKind::Ident {
                                name: pname,
                                subpat: None,
                                ..
                            } = &cp.pat.kind
                            {
                                if let Some(inferred_p) = self.scan_expr_for_var_hint(pname, cbody)
                                    && !self.sema.types.is_unsized(inferred_p)
                                {
                                    let mut tmp_t = inf_types.clone();
                                    let mut tmp_c = inf_consts.clone();
                                    self.sema.unify_type_expr(
                                        fbp,
                                        inferred_p,
                                        &decl.generics,
                                        &mut tmp_t,
                                        &mut tmp_c,
                                        tpl_mod,
                                        self_ty,
                                    );
                                    for (k, v) in tmp_t {
                                        if inf_types.contains_key(&k) {
                                            continue;
                                        }
                                        // Avoid binding a generic param to `dyn Trait` from an
                                        // unsized-coercion local annotation when another closure
                                        // argument's return type can supply the concrete type.
                                        if matches!(
                                            self.sema.types.get(v),
                                            TypeKind::DynTrait(_)
                                        ) && decl.generics.iter().any(|gp| {
                                            matches!(
                                                gp,
                                                GenericParam::Type { fn_bound: Some(ofb), .. }
                                                if ofb.ret.as_deref().is_some_and(|rt| {
                                                    super::ast_util::type_expr_mentions_ident(rt, &k)
                                                })
                                            )
                                        }) {
                                            continue;
                                        }
                                        inf_types.insert(k, v);
                                    }
                                    for (k, v) in tmp_c {
                                        inf_consts.entry(k).or_insert(v);
                                    }
                                } else if cparams.len() == 1
                                    && super::ast_util::is_var_path(cbody, pname)
                                    && let Some(ret_te) = fb.ret.as_deref()
                                    && let Some(ret_ty) = self.try_resolve_under(
                                        ret_te,
                                        tpl_mod,
                                        self_ty,
                                        eff_impl_subst,
                                        &inf_types,
                                        &inf_consts,
                                    )
                                    && !self.sema.types.is_unsized(ret_ty)
                                {
                                    self.sema.unify_type_expr(
                                        fbp,
                                        ret_ty,
                                        &decl.generics,
                                        &mut inf_types,
                                        &mut inf_consts,
                                        tpl_mod,
                                        self_ty,
                                    );
                                }
                            }
                        }
                    }
                }
            }
            for (i, (a, pte)) in args.iter().zip(param_tes.iter()).enumerate() {
                if defer_to_b[i] || checked_args[i].is_some() {
                    continue;
                }
                let def_a = is_deferred_a(a, self.sema, self.mod_id)
                    || (is_trait_bound_arg_param(pte) && self.expr_has_unbound_generic_ret(a));
                if def_a != pass_untyped {
                    continue;
                }
                // Propagate trait-bound type arguments from already-bound generics
                // (e.g. `V = u32x4` with `V: MultiLane<A>` -> `A = [u32; 4]`) before checking `a`.
                self.propagate_trait_bound_args(
                    &decl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    tpl_mod,
                );
                let mut hint = self
                    .try_resolve_under_with_generics(
                        pte,
                        &decl.generics,
                        tpl_mod,
                        self_ty,
                        eff_impl_subst,
                        &inf_types,
                        &inf_consts,
                    )
                    .or(
                        if i == 0
                            && let Some(super::PendingArgHint::Type(t)) = pending_arg0
                        {
                            Some(t)
                        } else {
                            None
                        },
                    )
                    .or_else(|| {
                        self.infer_untyped_int_from_trait_bound(
                            a,
                            pte,
                            &decl.generics,
                            &decl.where_trait_bounds,
                            tpl_mod,
                            self_ty,
                            eff_impl_subst,
                            &inf_types,
                            &inf_consts,
                        )
                    })
                    .or_else(|| {
                        self.infer_empty_vec_from_into_iter_bound(
                            a,
                            pte,
                            &decl.generics,
                            &decl.where_assoc_bounds,
                            tpl_mod,
                            self_ty,
                            eff_impl_subst,
                            &inf_types,
                            &inf_consts,
                        )
                    })
                    .or_else(|| {
                        if matches!(
                            decl.name.as_str(),
                            "eq" | "ne" | "partial_cmp" | "lt" | "le" | "gt" | "ge"
                        ) && (super::expr_needs_inference_hint(a)
                            || self.expr_has_unbound_generic_ret(a))
                            && let Some(st) = self_ty
                            && let Some(it_tid) = self.sema.core_trait_id("iter", "Iterator")
                            && let Some(item_ty) =
                                self.sema.resolve_assoc_type(st, Some(it_tid), "Item")
                        {
                            self.infer_iter_expr_hint(a, item_ty)
                        } else {
                            None
                        }
                    })
                    .or_else(|| {
                        self.infer_range_from_range_bounds_bound(
                            a,
                            pte,
                            &decl.generics,
                            tpl_mod,
                            self_ty,
                            eff_impl_subst,
                            &inf_types,
                            &inf_consts,
                        )
                    })
                    .or_else(|| {
                        // Infer `Target` for a matching-head ctor/struct/default arg passed to
                        // `P: Into<Target>` (e.g. `Edges::default()` -> `impl Into<Edges<Pixels>>`
                        // or `Vec2(0, 0)` -> `impl Into<Vec2<usize>>`).
                        let TypeExprKind::Path { segs, args: pargs } = &pte.kind else {
                            return None;
                        };
                        if segs.len() != 1 || !pargs.is_empty() {
                            return None;
                        }
                        let pname = segs[0].as_str();
                        let into_target_te = decl
                            .generics
                            .iter()
                            .find_map(|gp| {
                                if let GenericParam::Type {
                                    name,
                                    trait_bound_args,
                                    ..
                                } = gp
                                    && name == pname
                                {
                                    trait_bound_args.iter().find_map(|(bp, bargs)| {
                                        (bp.last().map(String::as_str) == Some("Into"))
                                            .then(|| match bargs.first() {
                                                Some(GenericArg::Type(t)) => Some(t),
                                                _ => None,
                                            })
                                            .flatten()
                                    })
                                } else {
                                    None
                                }
                            })
                            .or_else(|| {
                                decl.where_trait_bounds.iter().find_map(|(lhs, bp, bargs)| {
                                    if bp.last().map(String::as_str) == Some("Into")
                                        && matches!(
                                            &lhs.kind,
                                            TypeExprKind::Path { segs: ls, args: la }
                                                if ls.len() == 1 && la.is_empty() && ls[0] == pname
                                        )
                                        && let Some(GenericArg::Type(t)) = bargs.first()
                                    {
                                        Some(t)
                                    } else {
                                        None
                                    }
                                })
                            })?;
                        let target_ty = self.try_resolve_under(
                            into_target_te,
                            tpl_mod,
                            self_ty,
                            eff_impl_subst,
                            &inf_types,
                            &inf_consts,
                        )?;
                        let target_gid = self
                            .sema
                            .mono_type_origin
                            .get(&target_ty)
                            .map(|(g, _)| self.unwrap_generic_type_alias(*g));
                        let arg_matches_target = match &a.kind {
                            ExprKind::Call {
                                callee,
                                args: cargs,
                            } => {
                                if let ExprKind::Path {
                                    segs: csegs,
                                    parent_ty_args: cpta,
                                    ty_args: cta,
                                } = &callee.kind
                                    && cpta.is_empty()
                                    && cta.is_empty()
                                {
                                    if csegs.len() >= 2
                                        && csegs.last().map(String::as_str) == Some("default")
                                        && cargs.is_empty()
                                    {
                                        csegs[csegs.len() - 2] == "Default"
                                            || target_gid.is_some_and(|tg| {
                                                self.sema
                                                    .resolve_generic_type_path(
                                                        &csegs[..csegs.len() - 1],
                                                        self.mod_id,
                                                    )
                                                    .map(|g| self.unwrap_generic_type_alias(g))
                                                    == Some(tg)
                                            })
                                    } else if csegs.len() == 1
                                        && cargs.iter().any(|ca| {
                                            super::ast_util::expr_has_untyped_num_lit(ca)
                                                || super::ast_util::expr_needs_inference_hint(ca)
                                        })
                                    {
                                        target_gid.is_some_and(|tg| {
                                            self.sema
                                                .resolve_generic_type_path(csegs, self.mod_id)
                                                .map(|g| self.unwrap_generic_type_alias(g))
                                                == Some(tg)
                                        })
                                    } else if csegs.len() >= 2
                                        && (cargs.is_empty()
                                            || cargs.iter().any(|ca| {
                                                super::ast_util::expr_has_untyped_num_lit(ca)
                                                    || super::ast_util::expr_needs_inference_hint(
                                                        ca,
                                                    )
                                            }))
                                    {
                                        target_gid.is_some_and(|tg| {
                                            self.sema
                                                .resolve_generic_type_path(
                                                    &csegs[..csegs.len() - 1],
                                                    self.mod_id,
                                                )
                                                .map(|g| self.unwrap_generic_type_alias(g))
                                                == Some(tg)
                                        })
                                    } else {
                                        false
                                    }
                                } else {
                                    false
                                }
                            }
                            ExprKind::StructLit {
                                path,
                                ty_args: sta,
                                fields,
                                ..
                            } if sta.is_empty()
                                && fields.iter().any(|(_, fe)| {
                                    super::ast_util::expr_has_untyped_num_lit(fe)
                                        || super::ast_util::expr_needs_inference_hint(fe)
                                }) =>
                            {
                                target_gid.is_some_and(|tg| {
                                    self.sema
                                        .resolve_generic_type_path(path, self.mod_id)
                                        .map(|g| self.unwrap_generic_type_alias(g))
                                        == Some(tg)
                                })
                            }
                            _ => false,
                        };
                        arg_matches_target.then_some(target_ty)
                    })
                    .or_else(|| {
                        // Infer `Option<T>` for bare `None` passed to `P: Into<Option<T>>`
                        // or `P: CustomTrait` with a unique `Option<T>` impl (e.g. `linkme-impl`, `litrs`).
                        if !is_bare_none_path(a) {
                            return None;
                        }
                        let TypeExprKind::Path { segs, args: pargs } = &pte.kind else {
                            return None;
                        };
                        if segs.len() != 1 || !pargs.is_empty() {
                            return None;
                        }
                        let GenericParam::Type {
                            trait_bounds,
                            trait_bound_args,
                            ..
                        } = decl.generics.iter().find(
                            |gp| matches!(gp, GenericParam::Type { name, .. } if name == &segs[0]),
                        )?
                        else {
                            return None;
                        };
                        let opt_gid = self.sema.core_option_gid()?;
                        let where_bounds_for_param =
                            decl.where_trait_bounds
                                .iter()
                                .filter_map(|(lhs, tpath, targs)| {
                                    matches!(
                                        &lhs.kind,
                                        TypeExprKind::Path { segs: ls, args: la }
                                            if ls.len() == 1 && la.is_empty() && ls[0] == segs[0]
                                    )
                                    .then_some((tpath, targs))
                                });
                        for (tpath, targs) in trait_bound_args
                            .iter()
                            .map(|(p, a)| (p, a))
                            .chain(where_bounds_for_param)
                        {
                            if tpath.last().map(String::as_str) == Some("Into")
                                && let Some(GenericArg::Type(target_te)) = targs.first()
                                && let Some(target_ty) = self.try_resolve_under(
                                    target_te,
                                    tpl_mod,
                                    self_ty,
                                    eff_impl_subst,
                                    &inf_types,
                                    &inf_consts,
                                )
                                && self
                                    .sema
                                    .mono_type_origin
                                    .get(&target_ty)
                                    .is_some_and(|(og, _)| *og == opt_gid)
                            {
                                return Some(target_ty);
                            }
                            if !targs.is_empty()
                                && let Some(btid) = self.sema.resolve_trait_path(tpath, tpl_mod)
                            {
                                let mut resolved_targs = Vec::new();
                                let mut ok = true;
                                for ga in targs {
                                    if let GenericArg::Type(te) = ga {
                                        if let Some(rt) = self.try_resolve_under(
                                            te,
                                            tpl_mod,
                                            self_ty,
                                            eff_impl_subst,
                                            &inf_types,
                                            &inf_consts,
                                        ) {
                                            resolved_targs.push(rt);
                                        } else {
                                            ok = false;
                                            break;
                                        }
                                    }
                                }
                                if ok
                                    && !resolved_targs.is_empty()
                                    && let Some(spec_ty) = self
                                        .find_unique_concrete_trait_target_with_args(
                                            opt_gid,
                                            btid,
                                            &resolved_targs,
                                        )
                                {
                                    return Some(spec_ty);
                                }
                            }
                        }
                        for tb in trait_bounds
                            .iter()
                            .chain(trait_bound_args.iter().map(|(p, _)| p))
                        {
                            if let Some(btid) = self.sema.resolve_trait_path(tb, tpl_mod)
                                && let Some(spec_ty) = self
                                    .find_unique_concrete_trait_target_for_method(
                                        opt_gid,
                                        "",
                                        Some(btid),
                                    )
                            {
                                return Some(spec_ty);
                            }
                        }
                        None
                    })
                    .or_else(|| {
                        // Conversion wrapper `fn convert<T, U: Convert<T>>(u: &U) -> T` called as
                        // `convert(&None)`, `convert(&ptr::null())`, or `convert(&ptr::null_mut())`.
                        let ExprKind::Unary {
                            op: UnaryOp::AddrOf,
                            expr: inner_a,
                        } = &a.kind
                        else {
                            return None;
                        };
                        let TypeExprKind::Ref {
                            mutable: false,
                            inner: p_inner,
                        } = &pte.kind
                        else {
                            return None;
                        };
                        let TypeExprKind::Path { segs, args: pargs } = &p_inner.kind else {
                            return None;
                        };
                        if segs.len() != 1 || !pargs.is_empty() {
                            return None;
                        }
                        let GenericParam::Type {
                            trait_bound_args, ..
                        } = decl.generics.iter().find(
                            |gp| matches!(gp, GenericParam::Type { name, .. } if name == &segs[0]),
                        )?
                        else {
                            return None;
                        };
                        let is_none = is_bare_none_path(inner_a);
                        let null_mut_opt = if !is_none
                            && let ExprKind::Call {
                                callee,
                                args: cargs,
                            } = &inner_a.kind
                            && cargs.is_empty()
                            && let ExprKind::Path {
                                segs: csegs,
                                parent_ty_args: cpta,
                                ty_args: cta,
                            } = &callee.kind
                            && cpta.is_empty()
                            && cta.is_empty()
                        {
                            match csegs.last().map(String::as_str) {
                                Some("null") => Some(false),
                                Some("null_mut") => Some(true),
                                _ => None,
                            }
                        } else if !is_none
                            && let ExprKind::Cast { ty: cast_te, .. } = &inner_a.kind
                            && let TypeExprKind::Ptr { mutable, inner } = &cast_te.kind
                            && matches!(inner.kind, TypeExprKind::Infer)
                        {
                            Some(*mutable)
                        } else {
                            None
                        };
                        if !is_none && null_mut_opt.is_none() {
                            return None;
                        }
                        for (_, tb_args) in trait_bound_args {
                            if tb_args.len() != 1 {
                                continue;
                            }
                            let GenericArg::Type(t_arg_te) = &tb_args[0] else {
                                continue;
                            };
                            let Some(target_ty) = self.try_resolve_under(
                                t_arg_te,
                                tpl_mod,
                                self_ty,
                                eff_impl_subst,
                                &inf_types,
                                &inf_consts,
                            ) else {
                                continue;
                            };
                            if is_none {
                                let opt_gid = self.sema.core_option_gid()?;
                                if self
                                    .sema
                                    .mono_type_origin
                                    .get(&target_ty)
                                    .is_some_and(|(og, _)| *og == opt_gid)
                                {
                                    return Some(self.sema.types.intern_ref(false, target_ty));
                                }
                                if matches!(self.sema.types.get(target_ty), TypeKind::Ptr { .. })
                                    && let Ok(opt_ptr) = self.sema.instantiate_generic_type_mono(
                                        opt_gid,
                                        vec![MonoArg::Type(target_ty)],
                                        a.span,
                                    )
                                {
                                    return Some(self.sema.types.intern_ref(false, opt_ptr));
                                }
                            } else if let Some(is_mut) = null_mut_opt
                                && let TypeKind::Ptr { inner: p_inner, .. } =
                                    *self.sema.types.get(target_ty)
                            {
                                let ptr_ty = self.sema.types.intern_ptr(is_mut, p_inner);
                                return Some(self.sema.types.intern_ref(false, ptr_ty));
                            }
                        }
                        None
                    })
                    .or_else(|| self.infer_some_option_from_trait_bound(a, pte, decl, tpl_mod))
                    .or_else(|| {
                        // Infer target pointer type for an un-turbofished `.cast()` passed to a
                        // generic param `T: Trait<Args...>` whose trait has a unique matching impl
                        // (e.g. `ManagedPointer<*mut EVP_AEAD_CTX>::new(ptr.cast())` where
                        // `T: IntoPointer<*mut EVP_AEAD_CTX>` and `impl<U> IntoPointer<*mut U> for *mut U`).
                        let ExprKind::MethodCall {
                            method,
                            ty_args: mta,
                            args: margs,
                            ..
                        } = &a.kind
                        else {
                            return None;
                        };
                        if method != "cast" || !mta.is_empty() || !margs.is_empty() {
                            return None;
                        }
                        let TypeExprKind::Path { segs, args: pargs } = &pte.kind else {
                            return None;
                        };
                        if segs.len() != 1 || !pargs.is_empty() {
                            return None;
                        }
                        let GenericParam::Type {
                            trait_bound_args, ..
                        } = decl.generics.iter().find(
                            |gp| matches!(gp, GenericParam::Type { name, .. } if name == &segs[0]),
                        )?
                        else {
                            return None;
                        };
                        self.sema.sync_trait_impl_index();
                        let where_bounds_for_param =
                            decl.where_trait_bounds
                                .iter()
                                .filter_map(|(lhs, tpath, targs)| {
                                    matches!(
                                        &lhs.kind,
                                        TypeExprKind::Path { segs: ls, args: la }
                                            if ls.len() == 1 && la.is_empty() && ls[0] == segs[0]
                                    )
                                    .then_some((tpath, targs))
                                });
                        for (tpath, targs) in trait_bound_args
                            .iter()
                            .map(|(p, a)| (p, a))
                            .chain(where_bounds_for_param)
                        {
                            if targs.is_empty() {
                                continue;
                            }
                            let Some(btid) = self.sema.resolve_trait_path(tpath, tpl_mod) else {
                                continue;
                            };
                            let mut resolved_targs = Vec::with_capacity(targs.len());
                            let mut all_ok = true;
                            for ga in targs {
                                if let GenericArg::Type(te) = ga {
                                    if let Some(rt) = self.try_resolve_under(
                                        te,
                                        tpl_mod,
                                        self_ty,
                                        eff_impl_subst,
                                        &inf_types,
                                        &inf_consts,
                                    ) {
                                        resolved_targs.push(rt);
                                    } else {
                                        all_ok = false;
                                        break;
                                    }
                                }
                            }
                            if !all_ok || resolved_targs.is_empty() {
                                continue;
                            }
                            let Some(idxs) = self.sema.trait_impls_by_trait.get(&btid).cloned()
                            else {
                                continue;
                            };
                            let mut unique_target: Option<TypeId> = None;
                            let mut multi = false;
                            for ti_idx in idxs {
                                let imp_mod = self.sema.trait_impls[ti_idx].mod_id;
                                let block =
                                    alloc::rc::Rc::clone(&self.sema.trait_impls[ti_idx].block);
                                let Some((_, ref imp_targs)) = block.trait_path else {
                                    continue;
                                };
                                if imp_targs.len() != resolved_targs.len() {
                                    continue;
                                }
                                let mut c_inf_t = BTreeMap::new();
                                let mut c_inf_c = BTreeMap::new();
                                for (iga, &rty) in imp_targs.iter().zip(resolved_targs.iter()) {
                                    if let GenericArg::Type(ite) = iga {
                                        self.sema.unify_type_expr(
                                            ite,
                                            rty,
                                            &block.generics,
                                            &mut c_inf_t,
                                            &mut c_inf_c,
                                            imp_mod,
                                            None,
                                        );
                                    }
                                }
                                if let Some(cand_ty) = self.try_resolve_under(
                                    &block.target,
                                    imp_mod,
                                    None,
                                    None,
                                    &c_inf_t,
                                    &c_inf_c,
                                ) && matches!(self.sema.types.get(cand_ty), TypeKind::Ptr { .. })
                                {
                                    if unique_target.is_some_and(|u| u != cand_ty) {
                                        multi = true;
                                        break;
                                    }
                                    unique_target = Some(cand_ty);
                                }
                            }
                            if !multi && unique_target.is_some() {
                                return unique_target;
                            }
                        }
                        None
                    })
                    .or_else(|| {
                        let (inner_a, inner_pte, ref_mut_opt) = match (&a.kind, &pte.kind) {
                            (
                                ExprKind::Unary {
                                    op: UnaryOp::AddrOf,
                                    expr: ia,
                                },
                                TypeExprKind::Ref {
                                    mutable: false,
                                    inner: ip,
                                },
                            ) => (ia.as_ref(), ip.as_ref(), Some(false)),
                            (
                                ExprKind::Unary {
                                    op: UnaryOp::AddrOfMut,
                                    expr: ia,
                                },
                                TypeExprKind::Ref {
                                    mutable: true,
                                    inner: ip,
                                },
                            ) => (ia.as_ref(), ip.as_ref(), Some(true)),
                            _ => (a, pte, None),
                        };
                        let ctor_gid = self.extract_unannotated_ctor_gid(inner_a)?;
                        let eff_ctor_gid = self.unwrap_generic_type_alias(ctor_gid);
                        let TypeExprKind::Path { segs, args: pargs } = &inner_pte.kind else {
                            return None;
                        };
                        if segs.len() != 1 || !pargs.is_empty() {
                            return None;
                        }
                        let GenericParam::Type {
                            trait_bounds,
                            trait_bound_args,
                            ..
                        } = decl.generics.iter().find(
                            |gp| matches!(gp, GenericParam::Type { name, .. } if name == &segs[0]),
                        )?
                        else {
                            return None;
                        };
                        let wrap_ref = |this: &mut Self, t: TypeId| {
                            if let Some(m) = ref_mut_opt {
                                this.sema.types.intern_ref(m, t)
                            } else {
                                t
                            }
                        };
                        let where_bounds_for_param =
                            decl.where_trait_bounds
                                .iter()
                                .filter_map(|(lhs, tpath, targs)| {
                                    matches!(
                                        &lhs.kind,
                                        TypeExprKind::Path { segs: ls, args: la }
                                            if ls.len() == 1 && la.is_empty() && ls[0] == segs[0]
                                    )
                                    .then_some((tpath, targs))
                                });
                        self.sema.sync_trait_impl_index();
                        for (tpath, targs) in trait_bound_args
                            .iter()
                            .map(|(p, a)| (p, a))
                            .chain(where_bounds_for_param)
                        {
                            if targs.is_empty() {
                                continue;
                            }
                            let Some(btid) = self.sema.resolve_trait_path(tpath, tpl_mod) else {
                                continue;
                            };
                            let mut resolved_targs: Vec<Option<TypeId>> =
                                Vec::with_capacity(targs.len());
                            for ga in targs {
                                if let GenericArg::Type(te) = ga {
                                    resolved_targs.push(self.try_resolve_under(
                                        te,
                                        tpl_mod,
                                        self_ty,
                                        eff_impl_subst,
                                        &inf_types,
                                        &inf_consts,
                                    ));
                                }
                            }
                            if !resolved_targs.iter().any(Option::is_some) {
                                continue;
                            }
                            let idxs = self
                                .sema
                                .trait_impls_by_trait_head
                                .get(&(
                                    btid,
                                    crate::rust::sema::ImplTargetHead::Generic(eff_ctor_gid),
                                ))
                                .cloned()
                                .unwrap_or_default();
                            let mut unique_target: Option<TypeId> = None;
                            let mut multi = false;
                            for ti_idx in idxs {
                                let imp_mod = self.sema.trait_impls[ti_idx].mod_id;
                                let block =
                                    alloc::rc::Rc::clone(&self.sema.trait_impls[ti_idx].block);
                                let Some((_, ref imp_targs)) = block.trait_path else {
                                    continue;
                                };
                                let imp_type_args: Vec<&TypeExpr> = imp_targs
                                    .iter()
                                    .filter_map(|ga| match ga {
                                        GenericArg::Type(te) => Some(te),
                                        _ => None,
                                    })
                                    .collect();
                                if imp_type_args.len() != resolved_targs.len() {
                                    continue;
                                }
                                let mut c_inf_t = BTreeMap::new();
                                let mut c_inf_c = BTreeMap::new();
                                for (ite, &rty_opt) in
                                    imp_type_args.iter().zip(resolved_targs.iter())
                                {
                                    if let Some(rty) = rty_opt {
                                        self.sema.unify_type_expr(
                                            ite,
                                            rty,
                                            &block.generics,
                                            &mut c_inf_t,
                                            &mut c_inf_c,
                                            imp_mod,
                                            None,
                                        );
                                    }
                                }
                                if let Some(cand_ty) = self.try_resolve_under(
                                    &block.target,
                                    imp_mod,
                                    None,
                                    None,
                                    &c_inf_t,
                                    &c_inf_c,
                                ) {
                                    if unique_target.is_some_and(|u| u != cand_ty) {
                                        multi = true;
                                        break;
                                    }
                                    unique_target = Some(cand_ty);
                                }
                            }
                            if !multi && let Some(ut) = unique_target {
                                return Some(wrap_ref(self, ut));
                            }
                        }
                        for tb in trait_bounds
                            .iter()
                            .chain(trait_bound_args.iter().map(|(p, _)| p))
                        {
                            if let Some(btid) = self.sema.resolve_trait_path(tb, tpl_mod)
                                && let Some(spec_ty) = self
                                    .find_unique_concrete_trait_target_for_method(
                                        ctor_gid,
                                        "",
                                        Some(btid),
                                    )
                            {
                                return Some(wrap_ref(self, spec_ty));
                            }
                        }
                        None
                    })
                    .or_else(|| {
                        // Infer `&RefCell<DB>` for `RefCell::borrow(backend.borrow())` where
                        // `backend: Rc<RefCell<DB>>` and parameter is `&RefCell<T>` / `&Self`.
                        let ExprKind::MethodCall {
                            receiver: mrecv,
                            method: mmeth,
                            ty_args: mta,
                            args: margs,
                        } = &a.kind
                        else {
                            return None;
                        };
                        if !mta.is_empty()
                            || !margs.is_empty()
                            || !matches!(
                                mmeth.as_str(),
                                "borrow" | "borrow_mut" | "as_ref" | "as_mut"
                            )
                        {
                            return None;
                        }
                        let TypeExprKind::Ref {
                            mutable: p_mut,
                            inner: p_inner,
                        } = &pte.kind
                        else {
                            return None;
                        };
                        let target_gid = match &p_inner.kind {
                            TypeExprKind::Path { segs, .. } if segs.as_slice() == ["Self"] => {
                                match &key {
                                    MonoFnKey::ImplMethod { impl_idx, .. } => {
                                        let imp = &self.sema.generic_impls[*impl_idx];
                                        if let TypeExprKind::Path { segs: tsegs, .. } =
                                            &imp.block.target.kind
                                        {
                                            self.sema
                                                .resolve_generic_type_path(tsegs, imp.mod_id)
                                                .map(|g| self.unwrap_generic_type_alias(g))
                                        } else {
                                            None
                                        }
                                    }
                                    _ => None,
                                }
                            }
                            TypeExprKind::Path { segs, .. } => self
                                .sema
                                .resolve_generic_type_path(segs, tpl_mod)
                                .map(|g| self.unwrap_generic_type_alias(g)),
                            _ => None,
                        }?;
                        let rty_raw = self.quick_infer_expr_ty(mrecv)?;
                        let deref_tid = self.sema.core_trait_id("ops", "Deref");
                        let mut cur = self.sema.types.deref_inner(rty_raw).unwrap_or(rty_raw);
                        for _ in 0..4 {
                            if self.sema.mono_type_origin.get(&cur).is_some_and(|(og, _)| {
                                self.unwrap_generic_type_alias(*og) == target_gid
                            }) {
                                return Some(self.sema.types.intern_ref(*p_mut, cur));
                            }
                            let next = self
                                .sema
                                .box_inner_ty(cur)
                                .or_else(|| {
                                    self.sema.mono_type_origin.get(&cur).and_then(|(og, ma)| {
                                        let gname =
                                            self.sema.generic_types[og.0 as usize].name.as_str();
                                        if matches!(gname, "Rc" | "Arc" | "Box" | "Pin")
                                            && let Some(&MonoArg::Type(inner)) = ma.first()
                                        {
                                            Some(inner)
                                        } else {
                                            None
                                        }
                                    })
                                })
                                .or_else(|| {
                                    deref_tid.and_then(|dt| {
                                        self.sema.resolve_assoc_type(cur, Some(dt), "Target")
                                    })
                                });
                            let Some(nt) = next else {
                                break;
                            };
                            if nt == cur {
                                break;
                            }
                            cur = nt;
                        }
                        None
                    })
                    .or_else(|| {
                        // Infer `PhantomData<U>` when `a` is bare `PhantomData`, `pte` is an
                        // unbound generic param `T`, and `decl.ret` mentions `T::Assoc` matched
                        // against `expected` (e.g. `self.next_element_seed(PhantomData)`).
                        let ExprKind::Path {
                            segs: asegs,
                            parent_ty_args: apargs,
                            ty_args: atargs,
                        } = &a.kind
                        else {
                            return None;
                        };
                        if !apargs.is_empty() || !atargs.is_empty() {
                            return None;
                        }
                        let pgid = self.sema.resolve_generic_type_path(asegs, self.mod_id)?;
                        if self.sema.generic_types[pgid.0 as usize].name != "PhantomData" {
                            return None;
                        }
                        let TypeExprKind::Path {
                            segs: psegs,
                            args: pargs,
                        } = &pte.kind
                        else {
                            return None;
                        };
                        if psegs.len() != 1 || !pargs.is_empty() {
                            return None;
                        }
                        let tname = &psegs[0];
                        let exp_ty = expected?;
                        let ret_te = decl.ret.as_ref()?;
                        // Replace any `T::Assoc` path in `ret_te` with a synthetic generic param
                        // `__pd_inner` and unify against `exp_ty`.
                        fn replace_t_assoc(te: &TypeExpr, tname: &str) -> (TypeExpr, bool) {
                            let sp = te.span;
                            match &te.kind {
                                TypeExprKind::Path { segs, args } => {
                                    if segs.len() == 2 && segs[0] == tname && args.is_empty() {
                                        return (
                                            TypeExpr {
                                                kind: TypeExprKind::Path {
                                                    segs: vec![String::from("__pd_inner")],
                                                    args: Vec::new(),
                                                },
                                                span: sp,
                                            },
                                            true,
                                        );
                                    }
                                    let mut hit = false;
                                    let nargs = args
                                        .iter()
                                        .map(|ga| match ga {
                                            GenericArg::Type(t) => {
                                                let (nt, h) = replace_t_assoc(t, tname);
                                                hit |= h;
                                                GenericArg::Type(nt)
                                            }
                                            GenericArg::Const(c) => GenericArg::Const(c.clone()),
                                        })
                                        .collect();
                                    (
                                        TypeExpr {
                                            kind: TypeExprKind::Path {
                                                segs: segs.clone(),
                                                args: nargs,
                                            },
                                            span: sp,
                                        },
                                        hit,
                                    )
                                }
                                TypeExprKind::Tuple(es) => {
                                    let mut hit = false;
                                    let nes = es
                                        .iter()
                                        .map(|e| {
                                            let (ne, h) = replace_t_assoc(e, tname);
                                            hit |= h;
                                            ne
                                        })
                                        .collect();
                                    (
                                        TypeExpr {
                                            kind: TypeExprKind::Tuple(nes),
                                            span: sp,
                                        },
                                        hit,
                                    )
                                }
                                _ => (te.clone(), false),
                            }
                        }
                        let (patched_ret, hit) = replace_t_assoc(ret_te, tname);
                        if !hit {
                            return None;
                        }
                        let mut synth_gens = decl.generics.clone();
                        synth_gens.push(GenericParam::Type {
                            name: String::from("__pd_inner"),
                            fn_bound: None,
                            trait_bounds: Vec::new(),
                            trait_bound_args: Vec::new(),
                            assoc_bounds: Vec::new(),
                            default: None,
                            span,
                        });
                        let mut tmp_types = inf_types.clone();
                        let mut tmp_consts = inf_consts.clone();
                        self.sema.unify_type_expr(
                            &patched_ret,
                            exp_ty,
                            &synth_gens,
                            &mut tmp_types,
                            &mut tmp_consts,
                            tpl_mod,
                            self_ty,
                        );
                        let inner_ty = tmp_types.get("__pd_inner").copied()?;
                        self.sema
                            .instantiate_generic_type_mono(
                                pgid,
                                vec![MonoArg::Type(inner_ty)],
                                a.span,
                            )
                            .ok()
                    })
                    .or_else(|| {
                        // Infer generic ctor or struct-literal arg (e.g.
                        // `BorrowedStrDeserializer::new(...)` or `OptionVisitor { marker: PhantomData }`)
                        // when `pte` is an unbound param `D` and `decl.ret` mentions `D::Assoc` matched
                        // against `expected` (e.g. `Result<V::Value, D::Error>` vs `Result<_, Error>`).
                        let raw_gid = match &a.kind {
                            ExprKind::Call { callee, .. } => {
                                let ExprKind::Path {
                                    segs: asegs,
                                    parent_ty_args: apargs,
                                    ty_args: atargs,
                                } = &callee.kind
                                else {
                                    return None;
                                };
                                if asegs.len() < 2 || !apargs.is_empty() || !atargs.is_empty() {
                                    return None;
                                }
                                self.sema.resolve_generic_type_path(
                                    &asegs[..asegs.len() - 1],
                                    self.mod_id,
                                )?
                            }
                            ExprKind::StructLit {
                                path: asegs,
                                ty_args: apargs,
                                ..
                            } => {
                                if !apargs.is_empty() {
                                    return None;
                                }
                                self.sema.resolve_generic_type_path(asegs, self.mod_id)?
                            }
                            _ => return None,
                        };
                        let ctor_gid = self.unwrap_generic_type_alias(raw_gid);
                        let TypeExprKind::Path {
                            segs: psegs,
                            args: pargs,
                        } = &pte.kind
                        else {
                            return None;
                        };
                        if psegs.len() != 1 || !pargs.is_empty() {
                            return None;
                        }
                        let tname = &psegs[0];
                        let exp_ty = expected?;
                        let ret_te = decl.ret.as_ref()?;
                        fn replace_t_assoc_named(
                            te: &TypeExpr,
                            tname: &str,
                            assoc_out: &mut Option<String>,
                        ) -> (TypeExpr, bool) {
                            let sp = te.span;
                            match &te.kind {
                                TypeExprKind::Path { segs, args } => {
                                    if segs.len() == 2 && segs[0] == tname && args.is_empty() {
                                        if assoc_out.is_none() {
                                            *assoc_out = Some(segs[1].clone());
                                        }
                                        return (
                                            TypeExpr {
                                                kind: TypeExprKind::Path {
                                                    segs: vec![String::from("__assoc_ty")],
                                                    args: Vec::new(),
                                                },
                                                span: sp,
                                            },
                                            true,
                                        );
                                    }
                                    let mut hit = false;
                                    let nargs = args
                                        .iter()
                                        .map(|ga| match ga {
                                            GenericArg::Type(t) => {
                                                let (nt, h) =
                                                    replace_t_assoc_named(t, tname, assoc_out);
                                                hit |= h;
                                                GenericArg::Type(nt)
                                            }
                                            GenericArg::Const(c) => GenericArg::Const(c.clone()),
                                        })
                                        .collect();
                                    (
                                        TypeExpr {
                                            kind: TypeExprKind::Path {
                                                segs: segs.clone(),
                                                args: nargs,
                                            },
                                            span: sp,
                                        },
                                        hit,
                                    )
                                }
                                TypeExprKind::Tuple(es) => {
                                    let mut hit = false;
                                    let nes = es
                                        .iter()
                                        .map(|e| {
                                            let (ne, h) =
                                                replace_t_assoc_named(e, tname, assoc_out);
                                            hit |= h;
                                            ne
                                        })
                                        .collect();
                                    (
                                        TypeExpr {
                                            kind: TypeExprKind::Tuple(nes),
                                            span: sp,
                                        },
                                        hit,
                                    )
                                }
                                _ => (te.clone(), false),
                            }
                        }
                        let mut assoc_name: Option<String> = None;
                        let (patched_ret, hit) =
                            replace_t_assoc_named(ret_te, tname, &mut assoc_name);
                        let assoc_name = assoc_name.filter(|_| hit)?;
                        let mut synth_gens = decl.generics.clone();
                        synth_gens.push(GenericParam::Type {
                            name: String::from("__assoc_ty"),
                            fn_bound: None,
                            trait_bounds: Vec::new(),
                            trait_bound_args: Vec::new(),
                            assoc_bounds: Vec::new(),
                            default: None,
                            span,
                        });
                        let mut tmp_types = inf_types.clone();
                        let mut tmp_consts = inf_consts.clone();
                        self.sema.unify_type_expr(
                            &patched_ret,
                            exp_ty,
                            &synth_gens,
                            &mut tmp_types,
                            &mut tmp_consts,
                            tpl_mod,
                            self_ty,
                        );
                        let assoc_ty = tmp_types.get("__assoc_ty").copied()?;
                        let param_tbounds: Vec<Vec<String>> = decl
                            .generics
                            .iter()
                            .find_map(|gp| match gp {
                                GenericParam::Type {
                                    name,
                                    trait_bounds,
                                    trait_bound_args,
                                    ..
                                } if name == tname => Some(
                                    trait_bounds
                                        .iter()
                                        .cloned()
                                        .chain(trait_bound_args.iter().map(|(p, _)| p.clone()))
                                        .collect(),
                                ),
                                _ => None,
                            })
                            .unwrap_or_default();
                        let req_tids: Vec<TraitId> = param_tbounds
                            .iter()
                            .filter_map(|tb| self.sema.resolve_trait_path(tb, tpl_mod))
                            .collect();
                        let n_ti = self.sema.trait_impls.len();
                        let mut unique_cty: Option<TypeId> = None;
                        for tidx in 0..n_ti {
                            let imp_tid = self.sema.trait_impls[tidx].trait_id;
                            if !req_tids.is_empty()
                                && !imp_tid.is_some_and(|t| req_tids.contains(&t))
                            {
                                continue;
                            }
                            let imp_mod = self.sema.trait_impls[tidx].mod_id;
                            let block = alloc::rc::Rc::clone(&self.sema.trait_impls[tidx].block);
                            let TypeExprKind::Path {
                                segs: tsegs,
                                args: targs,
                            } = &block.target.kind
                            else {
                                continue;
                            };
                            let Some(tgid) = self
                                .sema
                                .resolve_generic_type_path(tsegs, imp_mod)
                                .map(|g| self.unwrap_generic_type_alias(g))
                            else {
                                continue;
                            };
                            if tgid != ctor_gid {
                                continue;
                            }
                            let Some(assoc_rhs) =
                                block.items.iter().find_map(|it| match &it.kind {
                                    ItemKind::TypeAlias { name, ty, .. } if *name == assoc_name => {
                                        Some(ty.clone())
                                    }
                                    _ => None,
                                })
                            else {
                                continue;
                            };
                            let mut c_inf_t = BTreeMap::new();
                            let mut c_inf_c = BTreeMap::new();
                            self.sema.unify_type_expr(
                                &assoc_rhs,
                                assoc_ty,
                                &block.generics,
                                &mut c_inf_t,
                                &mut c_inf_c,
                                imp_mod,
                                None,
                            );
                            if self.try_resolve_under(
                                &assoc_rhs, imp_mod, None, None, &c_inf_t, &c_inf_c,
                            ) != Some(assoc_ty)
                            {
                                continue;
                            }
                            let mut margs = Vec::with_capacity(targs.len());
                            let mut ok = !targs.is_empty();
                            for ta in targs {
                                match ta {
                                    GenericArg::Type(te) => {
                                        if let Some(rt) = self.try_resolve_under(
                                            te, imp_mod, None, None, &c_inf_t, &c_inf_c,
                                        ) {
                                            margs.push(MonoArg::Type(rt));
                                        } else {
                                            ok = false;
                                            break;
                                        }
                                    }
                                    GenericArg::Const(_) => {
                                        ok = false;
                                        break;
                                    }
                                }
                            }
                            if ok
                                && let Ok(cty) = self
                                    .sema
                                    .instantiate_generic_type_mono(ctor_gid, margs, a.span)
                            {
                                if unique_cty.is_some_and(|u| u != cty) {
                                    return None;
                                }
                                unique_cty = Some(cty);
                            }
                        }
                        unique_cty
                    });
                // If an arg like `None` or untyped int `0` has no hint yet (e.g.
                // `iter.fold(None, |_, x| Some(x))` or `opt.map_or(0, |p| p.minimum_len())`),
                // peek at any sibling closure argument's return expression to infer `pte`.
                let is_none_arg = matches!(
                    &a.kind,
                    ExprKind::Path { segs, .. }
                        if segs.last().map(String::as_str) == Some("None")
                );
                let is_ptr_null_arg = matches!(
                    &a.kind,
                    ExprKind::Call { callee, args: ca }
                        if ca.is_empty()
                            && matches!(
                                &callee.kind,
                                ExprKind::Path { segs, ty_args, .. }
                                    if ty_args.is_empty()
                                        && matches!(
                                            segs.last().map(String::as_str),
                                            Some("null" | "null_mut")
                                        )
                            )
                );
                let is_untyped_int_arg = is_untyped_int_expr(a);
                let is_tuple_with_untyped_int = matches!(
                    &a.kind,
                    ExprKind::Tuple(es) if es.iter().any(is_untyped_int_expr)
                );
                let is_empty_arr_arg = {
                    let inner = match &a.kind {
                        ExprKind::Unary {
                            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                            expr,
                        } => expr.as_ref(),
                        _ => a,
                    };
                    let base = match &inner.kind {
                        ExprKind::Index { base, index }
                            if matches!(index.kind, ExprKind::Range { .. }) =>
                        {
                            base.as_ref()
                        }
                        _ => inner,
                    };
                    matches!(&base.kind, ExprKind::Array(es) if es.is_empty())
                };
                if hint.is_none()
                    && is_empty_arr_arg
                    && let TypeExprKind::Path {
                        segs: psegs,
                        args: pargs,
                    } = &pte.kind
                    && psegs.len() == 1
                    && pargs.is_empty()
                    && !inf_types.contains_key(&psegs[0])
                    && let Some(GenericParam::Type { trait_bounds, .. }) =
                        decl.generics.iter().find(
                            |gp| matches!(gp, GenericParam::Type { name, .. } if name == &psegs[0]),
                        )
                {
                    let is_ref_arg = matches!(
                        &a.kind,
                        ExprKind::Unary {
                            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                            ..
                        }
                    );
                    let is_mut_ref = matches!(
                        &a.kind,
                        ExprKind::Unary {
                            op: UnaryOp::AddrOfMut,
                            ..
                        }
                    );
                    let mut uniq_slice_elem: Option<TypeId> = None;
                    let mut multi_slice = false;
                    self.sema.sync_trait_impl_index();
                    for tb in trait_bounds {
                        let Some(tid) = self.sema.resolve_trait_path(tb, tpl_mod) else {
                            continue;
                        };
                        let idxs = self
                            .sema
                            .trait_impls_by_trait
                            .get(&tid)
                            .cloned()
                            .unwrap_or_default();
                        for idx in idxs {
                            let (imp_mod, rt, tgt_te) = {
                                let imp = &self.sema.trait_impls[idx];
                                (imp.mod_id, imp.resolved_target, imp.block.target.clone())
                            };
                            let elem_opt = if let Some(rty) = rt {
                                let inner = self.sema.types.deref_inner(rty).unwrap_or(rty);
                                match self.sema.types.get(inner) {
                                    TypeKind::Slice(el) => Some(*el),
                                    _ => None,
                                }
                            } else {
                                let inner_te = match &tgt_te.kind {
                                    TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                                    _ => &tgt_te,
                                };
                                if let TypeExprKind::Slice(el_te) = &inner_te.kind {
                                    self.sema.resolve_type(el_te, imp_mod, None).ok()
                                } else {
                                    None
                                }
                            };
                            if let Some(el) = elem_opt {
                                if uniq_slice_elem.is_some_and(|prev| prev != el) {
                                    multi_slice = true;
                                    break;
                                }
                                uniq_slice_elem = Some(el);
                            }
                        }
                        if multi_slice {
                            break;
                        }
                    }
                    if !multi_slice && let Some(el) = uniq_slice_elem {
                        let sl = self.sema.types.intern_slice(el);
                        hint = Some(if is_ref_arg {
                            self.sema.types.intern_ref(is_mut_ref, sl)
                        } else {
                            sl
                        });
                    }
                }
                if hint.is_none()
                    && (is_none_arg
                        || is_ptr_null_arg
                        || is_untyped_int_arg
                        || is_tuple_with_untyped_int
                        || is_empty_arr_arg
                        || expr_has_untyped_num_lit(a))
                {
                    for (ca, cpte) in args.iter().zip(param_tes.iter()) {
                        let ExprKind::Closure {
                            params: cparams,
                            ret: cret_ty,
                            body: cbody,
                            ..
                        } = &ca.kind
                        else {
                            continue;
                        };
                        let unwrapped = match &cpte.kind {
                            TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                            _ => cpte,
                        };
                        let TypeExprKind::Path {
                            segs: cpsegs,
                            args: cpargs,
                        } = &unwrapped.kind
                        else {
                            continue;
                        };
                        if cpsegs.len() != 1 || !cpargs.is_empty() {
                            continue;
                        }
                        let Some(fb) = decl.generics.iter().find_map(|g| match g {
                            GenericParam::Type {
                                name,
                                fn_bound: Some(fb),
                                ..
                            } if name == &cpsegs[0] => Some(fb),
                            _ => None,
                        }) else {
                            continue;
                        };
                        let Some(ret_te) = fb.ret.as_ref() else {
                            continue;
                        };
                        let mark = self.hint_env.len();
                        for (cp, fbp) in cparams.iter().zip(fb.params.iter()) {
                            if let Some(pt) = self.try_resolve_under(
                                fbp,
                                tpl_mod,
                                self_ty,
                                eff_impl_subst,
                                &inf_types,
                                &inf_consts,
                            ) {
                                self.push_pat_hint_bindings(&cp.pat, pt, "");
                            }
                        }
                        let inferred_ret = cret_ty
                            .as_ref()
                            .filter(|rt| !type_expr_has_infer(rt))
                            .and_then(|rt| {
                                self.sema.resolve_type(rt, self.mod_id, self.self_ty).ok()
                            })
                            .or_else(|| self.quick_infer_expr_ty(cbody))
                            .or_else(|| {
                                if !is_untyped_int_arg {
                                    return None;
                                }
                                let ExprKind::MethodCall {
                                    receiver: irecv,
                                    method: imethod,
                                    ty_args: ita,
                                    args: iargs,
                                } = &cbody.kind
                                else {
                                    return None;
                                };
                                if imethod != "into" || !ita.is_empty() || !iargs.is_empty() {
                                    return None;
                                }
                                let src_ty = self.quick_infer_expr_ty(irecv)?;
                                let from_tid = self.sema.core_trait_id("convert", "From")?;
                                let int_cands = [
                                    TY_U8, TY_U16, TY_U32, TY_U64, TY_U128, TY_USIZE, TY_I8,
                                    TY_I16, TY_I32, TY_I64, TY_I128, TY_ISIZE,
                                ];
                                let mut matched: Option<TypeId> = None;
                                for &cand in &int_cands {
                                    if cand == src_ty {
                                        continue;
                                    }
                                    if self
                                        .sema
                                        .find_trait_impl_method_with_trait_args(
                                            cand,
                                            "from",
                                            Some(from_tid),
                                            &[src_ty],
                                        )
                                        .is_some()
                                    {
                                        if matched.is_some() {
                                            return None;
                                        }
                                        matched = Some(cand);
                                    }
                                }
                                matched
                            });
                        self.hint_env.truncate(mark);
                        if let Some(mut ir) = inferred_ret {
                            if is_ptr_null_arg {
                                let is_null_mut = matches!(
                                    &a.kind,
                                    ExprKind::Call { callee, .. }
                                        if matches!(
                                            &callee.kind,
                                            ExprKind::Path { segs, .. }
                                                if segs.last().map(String::as_str) == Some("null_mut")
                                        )
                                );
                                match *self.sema.types.get(ir) {
                                    TypeKind::Ptr {
                                        mutable: true,
                                        inner,
                                    } if !is_null_mut => {
                                        ir = self.sema.types.intern_ptr(false, inner);
                                    }
                                    TypeKind::Ref { inner, .. } => {
                                        ir = self.sema.types.intern_ptr(is_null_mut, inner);
                                    }
                                    _ => {}
                                }
                            }
                            if is_untyped_int_arg && !self.sema.types.is_int(ir) {
                                continue;
                            }
                            if is_tuple_with_untyped_int
                                && !matches!(self.sema.types.get(ir), TypeKind::Tuple(_))
                            {
                                continue;
                            }
                            self.sema.unify_type_expr(
                                ret_te,
                                ir,
                                &decl.generics,
                                &mut inf_types,
                                &mut inf_consts,
                                tpl_mod,
                                self_ty,
                            );
                            hint = self.try_resolve_under(
                                pte,
                                tpl_mod,
                                self_ty,
                                eff_impl_subst,
                                &inf_types,
                                &inf_consts,
                            );
                            if hint.is_some() {
                                break;
                            }
                        }
                    }
                }
                // If an arg is an untyped int or tuple containing elements needing inference
                // (e.g. `guard((0, &mut *self), |(idx, s)| ...)` or
                // `iter.fold((Vec::new(), false), |(mut args, drop_next), arg| ...)`),
                // scan any sibling closure param whose type references `pte`.
                if hint.is_none()
                    && let TypeExprKind::Path {
                        segs: psegs,
                        args: pargs,
                    } = &pte.kind
                    && psegs.len() == 1
                    && pargs.is_empty()
                    && (is_untyped_int_expr(a)
                        || super::ast_util::expr_needs_inference_hint(a)
                        || self.expr_has_unbound_generic_ret(a)
                        || matches!(
                            &a.kind,
                            ExprKind::Tuple(es)
                                if es.iter().any(|e| {
                                    is_untyped_int_expr(e)
                                        || super::ast_util::expr_needs_inference_hint(e)
                                })
                        ))
                {
                    let param_gname = &psegs[0];
                    for (ca, cpte) in args.iter().zip(param_tes.iter()) {
                        let ExprKind::Closure {
                            params: cparams,
                            body: cbody,
                            ..
                        } = &ca.kind
                        else {
                            continue;
                        };
                        let unwrapped = match &cpte.kind {
                            TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                            _ => cpte,
                        };
                        let TypeExprKind::Path {
                            segs: cpsegs,
                            args: cpargs,
                        } = &unwrapped.kind
                        else {
                            continue;
                        };
                        if cpsegs.len() != 1 || !cpargs.is_empty() {
                            continue;
                        }
                        let Some(fb) = decl.generics.iter().find_map(|g| match g {
                            GenericParam::Type {
                                name,
                                fn_bound: Some(fb),
                                ..
                            } if name == &cpsegs[0] => Some(fb),
                            _ => None,
                        }) else {
                            continue;
                        };
                        if fb.params.len() != cparams.len() {
                            continue;
                        }
                        let Some((match_idx, fp_is_ref, fp_is_mut)) =
                            fb.params.iter().enumerate().find_map(|(k, fbp)| {
                                let (is_r, is_m, inner) = match &fbp.kind {
                                    TypeExprKind::Ref { mutable, inner } => {
                                        (true, *mutable, inner.as_ref())
                                    }
                                    _ => (false, false, fbp),
                                };
                                let ok = matches!(
                                    &inner.kind,
                                    TypeExprKind::Path { segs, args }
                                        if segs.len() == 1
                                            && args.is_empty()
                                            && &segs[0] == param_gname
                                );
                                ok.then_some((k, is_r, is_m))
                            })
                        else {
                            continue;
                        };
                        let mark = self.hint_env.len();
                        for (k, (cp, fbp)) in cparams.iter().zip(fb.params.iter()).enumerate() {
                            if k == match_idx {
                                continue;
                            }
                            let pt_opt = self
                                .try_resolve_under(
                                    fbp,
                                    tpl_mod,
                                    self_ty,
                                    eff_impl_subst,
                                    &inf_types,
                                    &inf_consts,
                                )
                                .or_else(|| {
                                    let sty = self_ty?;
                                    if let TypeExprKind::Path {
                                        segs: fsegs,
                                        args: fargs,
                                    } = &fbp.kind
                                        && fsegs.len() == 2
                                        && fsegs[0] == "Self"
                                        && fargs.is_empty()
                                    {
                                        self.sema.resolve_assoc_type(sty, None, &fsegs[1])
                                    } else {
                                        None
                                    }
                                });
                            if let Some(pt) = pt_opt {
                                self.push_pat_hint_bindings(&cp.pat, pt, "");
                            }
                        }
                        if is_untyped_int_expr(a) {
                            if let PatKind::Ident {
                                name: pname,
                                subpat: None,
                                ..
                            } = &cparams[match_idx].pat.kind
                                && let Some(raw) = self.scan_expr_for_var_hint(pname, cbody)
                            {
                                let unwrapped_ty = if fp_is_ref {
                                    self.sema.types.deref_inner(raw).unwrap_or(raw)
                                } else {
                                    raw
                                };
                                if self.sema.types.is_int(unwrapped_ty) {
                                    hint = Some(unwrapped_ty);
                                }
                            }
                        } else if let (ExprKind::Tuple(es), PatKind::Tuple { elems: cpats, .. }) =
                            (&a.kind, &cparams[match_idx].pat.kind)
                            && es.len() == cpats.len()
                        {
                            for (e, p) in es.iter().zip(cpats.iter()) {
                                if !is_untyped_int_expr(e)
                                    && !super::ast_util::expr_needs_inference_hint(e)
                                    && let Some(et) = self.quick_infer_expr_ty(e)
                                {
                                    let bty = if fp_is_ref {
                                        self.sema.types.intern_ref(fp_is_mut, et)
                                    } else {
                                        et
                                    };
                                    self.push_pat_hint_bindings(p, bty, "");
                                }
                            }
                            let mut tup_tys = Vec::with_capacity(es.len());
                            let mut any_inferred = false;
                            let mut all_ok = true;
                            for (e, p) in es.iter().zip(cpats.iter()) {
                                if !is_untyped_int_expr(e)
                                    && let Some(et) = self.quick_infer_expr_ty(e)
                                {
                                    tup_tys.push(et);
                                } else if is_untyped_int_expr(e)
                                    || super::ast_util::expr_needs_inference_hint(e)
                                {
                                    let inferred = if let PatKind::Ident {
                                        name: pname,
                                        subpat: None,
                                        ..
                                    } = &p.kind
                                    {
                                        self.infer_collection_ctor_hint(
                                            pname,
                                            e,
                                            &[],
                                            Some(cbody),
                                            None,
                                            false,
                                        )
                                        .or_else(|| {
                                            self.scan_expr_for_var_hint(pname, cbody).and_then(
                                                |raw| {
                                                    let u = if fp_is_ref {
                                                        self.sema
                                                            .types
                                                            .deref_inner(raw)
                                                            .unwrap_or(raw)
                                                    } else {
                                                        raw
                                                    };
                                                    if is_untyped_int_expr(e) {
                                                        self.sema.types.is_int(u).then_some(u)
                                                    } else {
                                                        Some(u)
                                                    }
                                                },
                                            )
                                        })
                                    } else {
                                        None
                                    };
                                    if let Some(it) = inferred {
                                        tup_tys.push(it);
                                        any_inferred = true;
                                    } else {
                                        all_ok = false;
                                        break;
                                    }
                                } else if let Some(et) = self.quick_infer_expr_ty(e) {
                                    tup_tys.push(et);
                                } else {
                                    all_ok = false;
                                    break;
                                }
                            }
                            if all_ok && any_inferred {
                                hint = Some(self.sema.types.intern_tuple(tup_tys));
                            }
                        } else if let (
                            ExprKind::Tuple(es),
                            PatKind::Ident {
                                name: pname,
                                subpat: None,
                                ..
                            },
                        ) = (&a.kind, &cparams[match_idx].pat.kind)
                            && !es.is_empty()
                            && es.iter().any(is_untyped_int_expr)
                        {
                            let mut tup_tys = Vec::with_capacity(es.len());
                            let mut any_inferred = false;
                            let mut all_ok = true;
                            for (j, e) in es.iter().enumerate() {
                                if is_untyped_int_expr(e) {
                                    if let Some(ft) = self
                                        .scan_expr_for_tuple_field_hint(pname, j as u32, cbody)
                                        .filter(|&t| self.sema.types.is_int(t))
                                    {
                                        tup_tys.push(ft);
                                        any_inferred = true;
                                    } else {
                                        all_ok = false;
                                        break;
                                    }
                                } else if let Some(et) = self.quick_infer_expr_ty(e) {
                                    tup_tys.push(et);
                                } else {
                                    all_ok = false;
                                    break;
                                }
                            }
                            if all_ok && any_inferred {
                                hint = Some(self.sema.types.intern_tuple(tup_tys));
                            }
                        } else if (super::ast_util::expr_needs_inference_hint(a)
                            || self.expr_has_unbound_generic_ret(a))
                            && let PatKind::Ident {
                                name: pname,
                                subpat: None,
                                ..
                            } = &cparams[match_idx].pat.kind
                            && let Some(raw) = self.scan_expr_for_var_hint(pname, cbody)
                        {
                            let unwrapped_ty = if fp_is_ref {
                                self.sema.types.deref_inner(raw).unwrap_or(raw)
                            } else {
                                raw
                            };
                            if !self.sema.types.is_unsized(unwrapped_ty) {
                                hint = Some(unwrapped_ty);
                            }
                        }
                        self.hint_env.truncate(mark);
                        if hint.is_some() {
                            break;
                        }
                    }
                }
                let eff_ret_exp = decl.ret.as_ref().and_then(|rt| {
                    if let Some(exp) = expected {
                        return Some((rt, exp));
                    }
                    if try_ok_is_nested_result_closure {
                        return None;
                    }
                    let ok_ty = self.try_ok_hint?;
                    if let TypeExprKind::Path { segs, args } = &rt.kind
                        && matches!(segs.last().map(String::as_str), Some("Result" | "Option"))
                        && let Some(GenericArg::Type(ok_te)) = args.first()
                    {
                        return Some((ok_te, ok_ty));
                    }
                    None
                });
                if (decl.name == "or_else"
                    || (matches!(decl.name.as_str(), "ok_or" | "ok_or_else")
                        && (is_bare_none_path(a)
                            || matches!(
                                &a.kind,
                                ExprKind::Closure { params, ret: None, body, .. }
                                    if params.is_empty() && is_bare_none_path(body)
                            ))))
                    && expected.is_none()
                    && let Some(err_ty) = self.try_err_hint
                    && let Some(rt) = &decl.ret
                    && let TypeExprKind::Path { segs, args } = &rt.kind
                    && segs.last().map(String::as_str) == Some("Result")
                    && args.len() == 2
                    && let GenericArg::Type(err_te) = &args[1]
                {
                    self.sema.unify_type_expr(
                        err_te,
                        err_ty,
                        &decl.generics,
                        &mut inf_types,
                        &mut inf_consts,
                        tpl_mod,
                        self_ty,
                    );
                    if hint.is_none() {
                        hint = self.try_resolve_under(
                            pte,
                            tpl_mod,
                            self_ty,
                            eff_impl_subst,
                            &inf_types,
                            &inf_consts,
                        );
                    }
                }
                let borrow_closure_hint =
                    |this: &mut Self,
                     target_te: &TypeExpr|
                     -> Option<(Vec<TypeId>, Option<TypeId>)> {
                        let mut borrow_inf_t = inf_types.clone();
                        let mut added = false;
                        for (blhs, btp, bta) in &decl.where_trait_bounds {
                            if btp.last().map(String::as_str) == Some("Borrow")
                                && bta.len() == 1
                                && let GenericArg::Type(TypeExpr {
                                    kind: TypeExprKind::Path { segs: rs, args: ra },
                                    ..
                                }) = &bta[0]
                                && rs.len() == 1
                                && ra.is_empty()
                                && !borrow_inf_t.contains_key(&rs[0])
                                && let Some(lty) = this.try_resolve_under(
                                    blhs,
                                    tpl_mod,
                                    self_ty,
                                    eff_impl_subst,
                                    &inf_types,
                                    &inf_consts,
                                )
                            {
                                borrow_inf_t.insert(rs[0].clone(), lty);
                                added = true;
                            }
                        }
                        if !added {
                            return None;
                        }
                        this.closure_hint_for_param(
                            target_te,
                            &decl.generics,
                            tpl_mod,
                            self_ty,
                            eff_impl_subst,
                            &borrow_inf_t,
                            &inf_consts,
                            eff_ret_exp,
                        )
                    };
                let arg_csig = {
                    let base = self.closure_hint_for_param(
                        pte,
                        &decl.generics,
                        tpl_mod,
                        self_ty,
                        eff_impl_subst,
                        &inf_types,
                        &inf_consts,
                        eff_ret_exp,
                    );
                    if base.as_ref().is_none_or(|(ps, _)| ps.is_empty()) {
                        borrow_closure_hint(self, pte)
                            .filter(|(ps, _)| !ps.is_empty())
                            .or(base)
                    } else {
                        base
                    }
                }
                .or_else(|| {
                    let unwrapped = match &pte.kind {
                        TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                        _ => pte,
                    };
                    let TypeExprKind::Path { segs, args } = &unwrapped.kind else {
                        return None;
                    };
                    if segs.len() != 1 || !args.is_empty() {
                        return None;
                    }
                    let impl_fn_te = decl.where_trait_bounds.iter().find_map(|(lhs, tp, ta)| {
                        if tp.len() == 1
                            && tp[0] == "__fn_bound"
                            && matches!(
                                &lhs.kind,
                                TypeExprKind::Path { segs: lsegs, args: largs }
                                    if lsegs.len() == 1 && largs.is_empty() && lsegs[0] == segs[0]
                            )
                            && let Some(GenericArg::Type(fte)) = ta.first()
                        {
                            Some(fte)
                        } else {
                            None
                        }
                    })?;
                    self.closure_hint_for_param(
                        impl_fn_te,
                        &decl.generics,
                        tpl_mod,
                        self_ty,
                        eff_impl_subst,
                        &inf_types,
                        &inf_consts,
                        eff_ret_exp,
                    )
                    .or_else(|| borrow_closure_hint(self, impl_fn_te))
                })
                .or_else(|| {
                    let unwrapped = match &pte.kind {
                        TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                        _ => pte,
                    };
                    let TypeExprKind::Path { segs, args } = &unwrapped.kind else {
                        return None;
                    };
                    if segs.len() != 1 || !args.is_empty() {
                        return None;
                    }
                    for gp in &decl.generics {
                        if let GenericParam::Type {
                            name, assoc_bounds, ..
                        } = gp
                            && name == &segs[0]
                        {
                            for (_, _, ate) in assoc_bounds {
                                if let Some(resolved_at) = self.try_resolve_under(
                                    ate,
                                    tpl_mod,
                                    self_ty,
                                    eff_impl_subst,
                                    &inf_types,
                                    &inf_consts,
                                ) && let TypeKind::DynTrait(dt) =
                                    self.sema.types.get(resolved_at).clone()
                                    && let Some((ps, ret)) = dt.fn_sig
                                {
                                    return Some((ps, Some(ret)));
                                }
                            }
                        }
                    }
                    for (lhs, _, _, ate) in &decl.where_assoc_bounds {
                        if matches!(
                            &lhs.kind,
                            TypeExprKind::Path { segs: lsegs, args: largs }
                                if lsegs.len() == 1 && largs.is_empty() && lsegs[0] == segs[0]
                        ) && let Some(resolved_at) = self.try_resolve_under(
                            ate,
                            tpl_mod,
                            self_ty,
                            eff_impl_subst,
                            &inf_types,
                            &inf_consts,
                        ) && let TypeKind::DynTrait(dt) =
                            self.sema.types.get(resolved_at).clone()
                            && let Some((ps, ret)) = dt.fn_sig
                        {
                            return Some((ps, Some(ret)));
                        }
                    }
                    None
                });
                let (arg_inner_csig, arg_inner_err) = self.inner_closure_hint_for_param(
                    pte,
                    &decl.generics,
                    &decl.where_trait_bounds,
                    tpl_mod,
                    self_ty,
                    eff_impl_subst,
                    &inf_types,
                    &inf_consts,
                );
                let saved_rpit_inner =
                    arg_inner_csig.map(|ics| self.rpit_inner_fn_sig.replace(ics));
                if self.provisional_result_err.is_none()
                    && let Some(err_ty) = arg_inner_err
                {
                    self.provisional_result_err = Some(err_ty);
                }
                let saved_csig = self.expected_closure_sig.take();
                let ret_is_non_fn_rpit = decl
                    .ret
                    .as_ref()
                    .is_some_and(|rt| matches!(&rt.kind, TypeExprKind::ImplTrait { .. }));
                let merged_csig = match (arg_csig, &saved_csig) {
                    (Some((cp, None)), Some((sp, Some(sret))))
                        if !ret_is_non_fn_rpit && (sp.is_empty() || cp == *sp) =>
                    {
                        Some((cp, Some(*sret)))
                    }
                    (Some((cp, cret)), Some((sp, sret)))
                        if !ret_is_non_fn_rpit
                            && cp.is_empty()
                            && !sp.is_empty()
                            && matches!(
                                &a.kind,
                                ExprKind::Closure { params, .. } if params.len() == sp.len()
                            ) =>
                    {
                        Some((sp.clone(), cret.or(*sret)))
                    }
                    (None, Some((sp, sret)))
                        if !ret_is_non_fn_rpit
                            && (sp.is_empty()
                                || matches!(
                                    &a.kind,
                                    ExprKind::Closure { params, .. } if params.len() == sp.len()
                                )) =>
                    {
                        Some((sp.clone(), *sret))
                    }
                    (c, _) => c,
                };
                // Avoid forcing an inferred `Poll<Result<T, E_ret>>` return hint onto a `poll_fn`
                // closure whose body returns a concrete `Poll<Result<T, E_inner>>` (e.g.
                // `let result = poll_fn(|cx| ...poll_io(...)).await; Ok(result?)`), where `E_inner`
                // converts to `E_ret` via `?`.
                let merged_csig = if let Some((ref _cp, Some(cret))) = merged_csig
                    && let ExprKind::Closure { body: cbody, .. } = &a.kind
                    && let Some((pgid, pmargs)) = self.sema.mono_type_origin.get(&cret)
                    && Some(*pgid) == self.sema.core_poll_gid()
                    && let Some(MonoArg::Type(inner_t)) = pmargs.first()
                    && self
                        .sema
                        .mono_type_origin
                        .get(inner_t)
                        .is_some_and(|(rg, _)| Some(*rg) == self.sema.core_result_gid())
                    && ({
                        let is_poll_fn_ret = decl.ret.as_ref().is_some_and(|rt| {
                            matches!(
                                &rt.kind,
                                TypeExprKind::Path { segs, .. }
                                    if segs.last().map(String::as_str) == Some("PollFn")
                            )
                        });
                        is_poll_fn_ret || self.arg_future_output.is_some()
                    }) {
                    fn poll_body_needs_ret_hint(e: &Expr) -> bool {
                        fn blk_needs_ret_hint(b: &Block) -> bool {
                            b.stmts.iter().any(|s| match &s.kind {
                                StmtKind::Expr { expr, .. } => poll_body_needs_ret_hint(expr),
                                StmtKind::Let { init, else_blk, .. } => {
                                    init.as_ref().is_some_and(poll_body_needs_ret_hint)
                                        || else_blk.as_ref().is_some_and(blk_needs_ret_hint)
                                }
                                StmtKind::Item(_) => false,
                            }) || b.tail.as_deref().is_some_and(poll_body_needs_ret_hint)
                        }
                        match &e.kind {
                            ExprKind::Block { block, .. } => blk_needs_ret_hint(block),
                            ExprKind::Loop { body, .. }
                            | ExprKind::While { body, .. }
                            | ExprKind::WhileLet { body, .. }
                            | ExprKind::For { body, .. } => blk_needs_ret_hint(body),
                            ExprKind::Return { value: Some(v) } => poll_body_needs_ret_hint(v),
                            ExprKind::MethodCall { method, args, .. }
                                if args.is_empty()
                                    && matches!(method.as_str(), "into" | "try_into") =>
                            {
                                true
                            }
                            ExprKind::If {
                                then_blk,
                                else_expr,
                                ..
                            }
                            | ExprKind::IfLet {
                                then_blk,
                                else_expr,
                                ..
                            } => {
                                blk_needs_ret_hint(then_blk)
                                    || else_expr.as_deref().is_some_and(poll_body_needs_ret_hint)
                            }
                            ExprKind::Match { arms, .. } => {
                                arms.iter().any(|arm| poll_body_needs_ret_hint(&arm.body))
                            }
                            ExprKind::Path { segs, .. } => {
                                segs.last().map(String::as_str) == Some("Pending")
                            }
                            ExprKind::Call { callee, args }
                                if args.len() == 1
                                    && matches!(
                                        &callee.kind,
                                        ExprKind::Path { segs, .. }
                                            if segs.last().map(String::as_str) == Some("Ready")
                                    ) =>
                            {
                                super::expr_needs_inference_hint(&args[0])
                            }
                            _ => false,
                        }
                    }
                    if !poll_body_needs_ret_hint(cbody) {
                        merged_csig.map(|(cp, _)| (cp, None))
                    } else {
                        merged_csig
                    }
                } else {
                    merged_csig
                };
                let merged_csig = merged_csig.or_else(|| {
                    let TypeExprKind::Path {
                        segs: psegs,
                        args: pargs,
                    } = &pte.kind
                    else {
                        return None;
                    };
                    if psegs.len() != 1 || !pargs.is_empty() {
                        return None;
                    }
                    let pname = &psegs[0];
                    let tok_te = decl
                        .generics
                        .iter()
                        .find_map(|gp| match gp {
                            GenericParam::Type {
                                name,
                                trait_bound_args,
                                ..
                            } if name == pname => trait_bound_args.iter().find_map(|(bp, ba)| {
                                (bp.last().map(String::as_str) == Some("ContainsToken"))
                                    .then(|| match ba.first() {
                                        Some(GenericArg::Type(t)) => Some(t.clone()),
                                        _ => None,
                                    })
                                    .flatten()
                            }),
                            _ => None,
                        })
                        .or_else(|| {
                            decl.where_trait_bounds.iter().find_map(|(lhs, bp, ba)| {
                                (bp.last().map(String::as_str) == Some("ContainsToken")
                                    && matches!(
                                        &lhs.kind,
                                        TypeExprKind::Path { segs, args }
                                            if segs.len() == 1 && args.is_empty() && &segs[0] == pname
                                    ))
                                .then(|| match ba.first() {
                                    Some(GenericArg::Type(t)) => Some(t.clone()),
                                    _ => None,
                                })
                                .flatten()
                            })
                        })?;
                    let tok_ty = self
                        .try_resolve_under(
                            &tok_te,
                            tpl_mod,
                            self_ty,
                            eff_impl_subst,
                            &inf_types,
                            &inf_consts,
                        )
                        .or_else(|| {
                            let (nom_i, _) = self.nom_parser_ie?;
                            self.sema.resolve_assoc_type(nom_i, None, "Token")
                        })?;
                    Some((vec![tok_ty], Some(TY_BOOL)))
                });
                let merged_csig = if (self.nom_parser_ie.is_some()
                    || (decl.name == "map" && self_ty.is_none()))
                    && !matches!(
                        decl.name.as_str(),
                        "repeat" | "separated" | "separated0" | "separated1" | "repeat_till"
                    )
                    && let Some(ok_t) = self.try_ok_hint
                {
                    if decl.name == "map"
                        && let Some((ps, None)) = merged_csig
                    {
                        Some((ps, Some(ok_t)))
                    } else if merged_csig.as_ref().is_none_or(|(_, r)| r.is_none())
                        && let Some((nom_i, nom_e)) = self.nom_parser_ie
                        && let TypeExprKind::Path {
                            segs: psegs,
                            args: pargs,
                        } = &pte.kind
                        && psegs.len() == 1
                        && pargs.is_empty()
                        && (decl.generics.iter().any(|gp| {
                            matches!(
                                gp,
                                GenericParam::Type { name, trait_bound_args, .. }
                                    if name == &psegs[0]
                                        && trait_bound_args.iter().any(|(bp, _)| {
                                            let last = bp.last().map(String::as_str);
                                            matches!(last, Some("Parser" | "ModalParser"))
                                                && (last == Some("ModalParser")
                                                    || self
                                                        .sema
                                                        .resolve_trait_path(bp, tpl_mod)
                                                        .is_some_and(|tid| {
                                                            self.sema.traits[tid.0 as usize]
                                                                .decl
                                                                .items
                                                                .iter()
                                                                .any(|it| {
                                                                    matches!(
                                                                        it,
                                                                        TraitItem::Fn(fd)
                                                                            if fd.name == "parse_next"
                                                                    )
                                                                })
                                                        }))
                                        })
                            )
                        }) || decl.where_trait_bounds.iter().any(|(lhs, bp, _)| {
                            let last = bp.last().map(String::as_str);
                            matches!(last, Some("Parser" | "ModalParser"))
                                && (last == Some("ModalParser")
                                    || self
                                        .sema
                                        .resolve_trait_path(bp, tpl_mod)
                                        .is_some_and(|tid| {
                                            self.sema.traits[tid.0 as usize]
                                                .decl
                                                .items
                                                .iter()
                                                .any(|it| {
                                                    matches!(
                                                        it,
                                                        TraitItem::Fn(fd)
                                                            if fd.name == "parse_next"
                                                    )
                                                })
                                        }))
                                && matches!(
                                    &lhs.kind,
                                    TypeExprKind::Path { segs, args }
                                        if segs.len() == 1 && args.is_empty() && segs[0] == psegs[0]
                                )
                        }))
                        && let Some(rgid) = self.sema.core_result_gid()
                        && let Ok(res_ty) = self.sema.instantiate_generic_type_mono(
                            rgid,
                            vec![MonoArg::Type(ok_t), MonoArg::Type(nom_e)],
                            span,
                        )
                    {
                        let mut_i = self.sema.types.intern_ref(true, nom_i);
                        Some((vec![mut_i], Some(res_ty)))
                    } else {
                        merged_csig
                    }
                } else {
                    merged_csig
                };
                self.expected_closure_sig = merged_csig;
                // For `K: Borrow<Q>` or `Q: Equivalent<K>` lookup params `key: &Q`,
                // hint untyped key expressions with `&K` and peel redundant `&&K` refs.
                let borrow_key_ty: Option<TypeId> = if let TypeExprKind::Ref {
                    mutable: false,
                    inner: q_te,
                } = &pte.kind
                    && let TypeExprKind::Path {
                        segs: q_segs,
                        args: q_args,
                    } = &q_te.kind
                    && q_segs.len() == 1
                    && q_args.is_empty()
                {
                    let q_name = &q_segs[0];
                    let from_where = decl.where_trait_bounds.iter().find_map(
                        |(lhs_te, tpath, targs)| {
                            let tlast = tpath.last().map(String::as_str)?;
                            if tlast == "Borrow"
                                && let Some(GenericArg::Type(b_te)) = targs.first()
                                && matches!(
                                    &b_te.kind,
                                    TypeExprKind::Path { segs, args }
                                        if segs.len() == 1 && args.is_empty() && &segs[0] == q_name
                                )
                            {
                                self.try_resolve_under(
                                    lhs_te,
                                    tpl_mod,
                                    self_ty,
                                    eff_impl_subst,
                                    &inf_types,
                                    &inf_consts,
                                )
                            } else if tlast == "Equivalent"
                                && matches!(
                                    &lhs_te.kind,
                                    TypeExprKind::Path { segs, args }
                                        if segs.len() == 1 && args.is_empty() && &segs[0] == q_name
                                )
                                && let Some(GenericArg::Type(k_te)) = targs.first()
                            {
                                self.try_resolve_under(
                                    k_te,
                                    tpl_mod,
                                    self_ty,
                                    eff_impl_subst,
                                    &inf_types,
                                    &inf_consts,
                                )
                            } else {
                                None
                            }
                        },
                    );
                    from_where.or_else(|| {
                        decl.generics.iter().find_map(|gp| {
                            let GenericParam::Type {
                                name,
                                trait_bound_args,
                                ..
                            } = gp
                            else {
                                return None;
                            };
                            if name != q_name {
                                return None;
                            }
                            trait_bound_args.iter().find_map(|(tpath, targs)| {
                                if tpath.last().map(String::as_str) == Some("Equivalent")
                                    && let Some(GenericArg::Type(k_te)) = targs.first()
                                {
                                    self.try_resolve_under(
                                        k_te,
                                        tpl_mod,
                                        self_ty,
                                        eff_impl_subst,
                                        &inf_types,
                                        &inf_consts,
                                    )
                                } else {
                                    None
                                }
                            })
                        })
                    })
                } else {
                    None
                };
                if hint.is_none()
                    && let Some(kt) = borrow_key_ty
                    && super::ast_util::expr_needs_inference_hint(a)
                    && self
                        .quick_infer_expr_ty(a)
                        .is_none_or(|at| self.sema.types.deref_inner(at).unwrap_or(at) == kt)
                {
                    hint = Some(self.sema.types.intern_ref(false, kt));
                }
                if hint.is_none()
                    && let ExprKind::Unary {
                        op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                        expr: arr_e,
                    } = &a.kind
                    && let ExprKind::Array(arr_elems) = &arr_e.kind
                    && !arr_elems.is_empty()
                    && let TypeExprKind::Ref {
                        inner: slice_te, ..
                    } = &pte.kind
                    && let TypeExprKind::Slice(elem_te) = &slice_te.kind
                    && let TypeExprKind::Ref { inner: dyn_te, .. } = &elem_te.kind
                    && let TypeExprKind::DynTrait {
                        fn_bound: Some(fb), ..
                    } = &dyn_te.kind
                    && let Some(fb_ret) = fb.ret.as_deref()
                {
                    // Pre-unify `T` in `&mut [&mut dyn FnMut(...) -> Ret]` from any concrete
                    // fn-item element (e.g. `alt(&mut [&mut maybe_format, &mut map(...)])`).
                    for ae in arr_elems {
                        let inner_ae = match &ae.kind {
                            ExprKind::Unary {
                                op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                expr,
                            } => expr.as_ref(),
                            _ => ae,
                        };
                        let inferred_et = self.quick_infer_expr_ty(inner_ae).or_else(|| {
                            matches!(
                                inner_ae.kind,
                                ExprKind::Call { .. } | ExprKind::MethodCall { .. }
                            )
                            .then(|| self.check_expr(inner_ae, None).ok().map(|h| h.ty))
                            .flatten()
                        });
                        if let Some(et) = inferred_et {
                            let fn_ret = match self.sema.types.get(et) {
                                TypeKind::FnPtr(fp) => Some(fp.ret),
                                _ => self.sema.closures.get(&et).map(|c| c.ret),
                            };
                            if let Some(fr) = fn_ret {
                                let (umod, uret) =
                                    self.expand_type_alias_for_unify(tpl_mod, fb_ret.clone());
                                self.sema.unify_type_expr(
                                    &uret,
                                    fr,
                                    &decl.generics,
                                    &mut inf_types,
                                    &mut inf_consts,
                                    umod,
                                    self_ty,
                                );
                                if self
                                    .try_resolve_under(
                                        pte,
                                        tpl_mod,
                                        self_ty,
                                        eff_impl_subst,
                                        &inf_types,
                                        &inf_consts,
                                    )
                                    .is_some()
                                {
                                    break;
                                }
                            }
                        }
                    }
                    hint = self.try_resolve_under(
                        pte,
                        tpl_mod,
                        self_ty,
                        eff_impl_subst,
                        &inf_types,
                        &inf_consts,
                    );
                }
                if hint.is_none()
                    && let ExprKind::Array(es) = &a.kind
                    && es.is_empty()
                    && let TypeExprKind::Path {
                        segs: psegs,
                        args: pargs,
                    } = &pte.kind
                    && psegs.len() == 1
                    && pargs.is_empty()
                    && let Some(GenericParam::Type { trait_bounds, .. }) =
                        decl.generics.iter().find(
                            |gp| matches!(gp, GenericParam::Type { name, .. } if name == &psegs[0]),
                        )
                {
                    self.sema.sync_trait_impl_index();
                    for tb in trait_bounds {
                        if let Some(btid) = self.sema.resolve_trait_path(tb, tpl_mod)
                            && let Some(idxs) = self.sema.trait_impls_by_trait.get(&btid).cloned()
                        {
                            for ti_idx in idxs {
                                let (imp_mod, imp_target, has_gens) = {
                                    let imp = &self.sema.trait_impls[ti_idx];
                                    (
                                        imp.mod_id,
                                        imp.block.target.clone(),
                                        !imp.block.generics.is_empty(),
                                    )
                                };
                                if has_gens {
                                    continue;
                                }
                                if let TypeExprKind::Array(_, len_expr) = &imp_target.kind
                                    && let Ok((cv, _)) = self.sema.eval_const_expr(
                                        len_expr,
                                        Some(TY_USIZE),
                                        imp_mod,
                                        None,
                                    )
                                    && cv.as_i128() == Some(0)
                                    && let Ok(arr_ty) =
                                        self.sema.resolve_type(&imp_target, imp_mod, None)
                                {
                                    hint = Some(arr_ty);
                                    break;
                                }
                            }
                            if hint.is_some() {
                                break;
                            }
                        }
                    }
                }
                if hint.is_none()
                    && decl.name == "value"
                    && args.len() == 1
                    && self.nom_parser_ie.is_some()
                    && let Some(ok_t) = self.try_ok_hint
                {
                    hint = Some(ok_t);
                }
                if hint.is_none()
                    && is_untyped_int_expr(a)
                    && let TypeExprKind::Path {
                        segs: psegs,
                        args: pargs,
                    } = &pte.kind
                    && psegs.len() == 1
                    && pargs.is_empty()
                {
                    let pname = &psegs[0];
                    let into_target_te = decl
                        .generics
                        .iter()
                        .find_map(|gp| match gp {
                            GenericParam::Type {
                                name,
                                trait_bound_args,
                                ..
                            } if name == pname => trait_bound_args.iter().find_map(|(bp, ba)| {
                                (bp.last().map(String::as_str) == Some("Into"))
                                    .then(|| match ba.first() {
                                        Some(GenericArg::Type(t)) => Some(t.clone()),
                                        _ => None,
                                    })
                                    .flatten()
                            }),
                            _ => None,
                        })
                        .or_else(|| {
                            decl.where_trait_bounds.iter().find_map(|(lhs, bp, ba)| {
                                (bp.last().map(String::as_str) == Some("Into")
                                    && matches!(
                                        &lhs.kind,
                                        TypeExprKind::Path { segs, args }
                                            if segs.len() == 1 && args.is_empty() && &segs[0] == pname
                                    ))
                                .then(|| match ba.first() {
                                    Some(GenericArg::Type(t)) => Some(t.clone()),
                                    _ => None,
                                })
                                .flatten()
                            })
                        });
                    if let Some(target_te) = into_target_te
                        && let Some(target_ty) = self.try_resolve_under(
                            &target_te,
                            tpl_mod,
                            self_ty,
                            eff_impl_subst,
                            &inf_types,
                            &inf_consts,
                        )
                        && let Some(from_tid) = self.sema.core_trait_id("convert", "From")
                    {
                        self.sema.sync_trait_impl_index();
                        let mut uniq_int: Option<TypeId> = None;
                        let mut multi_int = false;
                        for imp_idx in self.sema.collect_trait_impl_candidates(from_tid, target_ty)
                        {
                            let (rt, imp_mod, blk) = {
                                let imp = &self.sema.trait_impls[imp_idx];
                                (
                                    imp.resolved_target,
                                    imp.mod_id,
                                    alloc::rc::Rc::clone(&imp.block),
                                )
                            };
                            if rt != Some(target_ty) {
                                continue;
                            }
                            if let Some((_, targs)) = &blk.trait_path
                                && let Some(GenericArg::Type(src_te)) = targs.first()
                                && let Ok(src_ty) = self.sema.resolve_type(src_te, imp_mod, None)
                                && self.sema.types.is_int(src_ty)
                            {
                                if uniq_int.is_some_and(|p| p != src_ty) {
                                    multi_int = true;
                                    break;
                                }
                                uniq_int = Some(src_ty);
                            }
                        }
                        if !multi_int && let Some(it) = uniq_int {
                            hint = Some(it);
                        }
                    }
                }
                if hint.is_none() && !decl.where_trait_bounds.is_empty() {
                    let (t_param_name, is_ref_param) = match &pte.kind {
                        TypeExprKind::Ref {
                            mutable: false,
                            inner,
                        } => match &inner.kind {
                            TypeExprKind::Path { segs, args }
                                if segs.len() == 1 && args.is_empty() =>
                            {
                                (Some(segs[0].as_str()), true)
                            }
                            _ => (None, false),
                        },
                        TypeExprKind::Path { segs, args } if segs.len() == 1 && args.is_empty() => {
                            (Some(segs[0].as_str()), false)
                        }
                        _ => (None, false),
                    };
                    let arg_is_untyped_int = if is_ref_param {
                        matches!(
                            &a.kind,
                            ExprKind::Unary {
                                op: UnaryOp::AddrOf,
                                expr: inner
                            } if is_untyped_int_expr(inner)
                        )
                    } else {
                        is_untyped_int_expr(a)
                    };
                    if let Some(tname) = t_param_name
                        && arg_is_untyped_int
                    {
                        for (lhs_te, tpath, targs) in &decl.where_trait_bounds {
                            if tpath.last().map(String::as_str) == Some("PartialEq")
                                && targs.len() == 1
                                && matches!(
                                    &targs[0],
                                    GenericArg::Type(TypeExpr {
                                        kind: TypeExprKind::Path { segs, args },
                                        ..
                                    }) if segs.len() == 1 && args.is_empty() && segs[0] == tname
                                )
                                && let Some(lhs_ty) = self.try_resolve_under(
                                    lhs_te,
                                    tpl_mod,
                                    self_ty,
                                    eff_impl_subst,
                                    &inf_types,
                                    &inf_consts,
                                )
                                && self.sema.types.is_numeric(lhs_ty)
                            {
                                hint = Some(if is_ref_param {
                                    self.sema.types.intern_ref(false, lhs_ty)
                                } else {
                                    lhs_ty
                                });
                                break;
                            }
                        }
                    }
                }
                if hint.is_none() && decl.name == "is_safe" && !decl.generics.is_empty() {
                    let mut tmp_t = inf_types.clone();
                    for gp in &decl.generics {
                        if let GenericParam::Type { name, .. } = gp {
                            tmp_t.entry(name.clone()).or_insert(TY_UNIT);
                        }
                    }
                    hint = self.try_resolve_under(
                        pte,
                        tpl_mod,
                        self_ty,
                        eff_impl_subst,
                        &tmp_t,
                        &inf_consts,
                    );
                }
                let saved_prok = self.provisional_result_ok;
                let saved_prer = self.provisional_result_err;
                let saved_rfo = self.arg_future_output.take();
                let mut set_arg_rfo = false;
                if saved_rfo.is_some()
                    && args.len() == 1
                    && matches!(decl.name.as_str(), "pin" | "new" | "new_unchecked")
                    && matches!(a.kind, ExprKind::Async { .. })
                {
                    self.arg_future_output = saved_rfo;
                    set_arg_rfo = true;
                }
                if hint.is_none()
                    && let TypeExprKind::Path {
                        segs: psegs,
                        args: pargs,
                    } = &pte.kind
                    && psegs.len() == 1
                    && pargs.is_empty()
                    && let Some(GenericParam::Type { assoc_bounds, .. }) =
                        decl.generics.iter().find(
                            |gp| matches!(gp, GenericParam::Type { name, .. } if name == &psegs[0]),
                        )
                {
                    fn find_res_ok_te(te: &TypeExpr) -> Option<&TypeExpr> {
                        match &te.kind {
                            TypeExprKind::Path { segs, args } => {
                                if segs.last().map(String::as_str) == Some("Result")
                                    && args.len() == 2
                                    && let GenericArg::Type(ok_te) = &args[0]
                                    && !type_expr_has_infer(ok_te)
                                {
                                    return Some(ok_te);
                                }
                                args.iter().find_map(|ga| match ga {
                                    GenericArg::Type(t) => find_res_ok_te(t),
                                    _ => None,
                                })
                            }
                            TypeExprKind::Tuple(es) => es.iter().find_map(find_res_ok_te),
                            _ => None,
                        }
                    }
                    for (tpath, aname, ate) in assoc_bounds {
                        if tpath.last().map(String::as_str) == Some("Future")
                            && aname == "Output"
                            && let Some(out_ty) = self.try_resolve_under(
                                ate,
                                tpl_mod,
                                self_ty,
                                eff_impl_subst,
                                &inf_types,
                                &inf_consts,
                            )
                        {
                            self.arg_future_output = Some(out_ty);
                            set_arg_rfo = true;
                            break;
                        }
                        if tpath.last().map(String::as_str) == Some("IntoIterator")
                            && aname == "Item"
                            && let Some(ok_te) = find_res_ok_te(ate)
                            && let Some(ok_ty) = self.try_resolve_under(
                                ok_te,
                                tpl_mod,
                                self_ty,
                                eff_impl_subst,
                                &inf_types,
                                &inf_consts,
                            )
                        {
                            self.provisional_result_ok = Some(ok_ty);
                        }
                    }
                }
                if hint.is_none() && self.provisional_result_err.is_none() {
                    let (p_mod, exp_pte) = self.expand_type_alias_for_unify(tpl_mod, pte.clone());
                    if let TypeExprKind::Path {
                        segs: rsegs,
                        args: rargs,
                    } = &exp_pte.kind
                        && rargs.len() == 2
                        && let GenericArg::Type(err_te) = &rargs[1]
                        && self
                            .sema
                            .resolve_generic_type_path(rsegs, p_mod)
                            .map(|g| self.unwrap_generic_type_alias(g))
                            == self.sema.core_result_gid()
                        && let Some(err_ty) = self.try_resolve_under(
                            err_te,
                            p_mod,
                            self_ty,
                            eff_impl_subst,
                            &inf_types,
                            &inf_consts,
                        )
                    {
                        self.provisional_result_err = Some(err_ty);
                    }
                }
                if hint.is_none()
                    && !set_arg_rfo
                    && let TypeExprKind::Path {
                        segs: psegs,
                        args: pargs,
                    } = &pte.kind
                    && psegs.len() == 1
                    && pargs.is_empty()
                    && let Some(exp_ty) = expected
                    && let Some(ret_te) = &decl.ret
                    && {
                        let p_name = &psegs[0];
                        matches!(
                            &ret_te.kind,
                            TypeExprKind::Path { segs: os, args: oa }
                                if os.len() == 2 && oa.is_empty() && &os[0] == p_name && os[1] == "Output"
                        ) || matches!(
                            &ret_te.kind,
                            TypeExprKind::Qualified { self_ty: qst, assoc, .. }
                                if assoc == "Output"
                                    && matches!(&qst.kind, TypeExprKind::Path { segs: bs, args: ba } if bs.len() == 1 && ba.is_empty() && &bs[0] == p_name)
                        )
                    }
                {
                    self.arg_future_output = Some(exp_ty);
                    set_arg_rfo = true;
                }
                if hint.is_none()
                    && !set_arg_rfo
                    && let TypeExprKind::Path {
                        segs: psegs,
                        args: pargs,
                    } = &pte.kind
                    && psegs.len() == 1
                    && pargs.is_empty()
                    && let Some(exp_fut_out) = outer_rfo
                        .or_else(|| {
                            let exp_ty = expected?;
                            let fut_tid = self.sema.core_future_trait_id()?;
                            self.sema
                                .resolve_assoc_type(exp_ty, Some(fut_tid), "Output")
                        })
                        .or(self.rpit_future_output)
                    && exp_fut_out != TY_UNIT
                    && let Some(GenericParam::Type {
                        fn_bound: Some(fb), ..
                    }) = decl.generics.iter().find(
                        |gp| matches!(gp, GenericParam::Type { name, .. } if name == &psegs[0]),
                    )
                    && let Some(TypeExpr {
                        kind:
                            TypeExprKind::Path {
                                segs: rsegs,
                                args: rargs,
                            },
                        ..
                    }) = fb.ret.as_deref()
                    && rsegs.len() == 1
                    && rargs.is_empty()
                    && decl.generics.iter().any(|gp| {
                        matches!(
                            gp,
                            GenericParam::Type {
                                name,
                                trait_bounds,
                                assoc_bounds,
                                ..
                            } if name == &rsegs[0]
                                && ((assoc_bounds.is_empty()
                                    && trait_bounds.iter().any(|tb| {
                                        matches!(
                                            tb.last().map(String::as_str),
                                            Some("Future" | "TryFuture")
                                        )
                                    }))
                                    || (!assoc_bounds.is_empty()
                                        && assoc_bounds.iter().all(|(tp, an, _)| {
                                            tp.last().map(String::as_str) == Some("TryFuture")
                                                && an == "Error"
                                        })))
                        )
                    })
                    && let Some(TypeExpr {
                        kind: TypeExprKind::Path { args: ret_args, .. },
                        ..
                    }) = &decl.ret
                    && ret_args.iter().any(|ga| {
                        matches!(
                            ga,
                            GenericArg::Type(TypeExpr {
                                kind: TypeExprKind::Path { segs, args },
                                ..
                            }) if segs.len() == 1 && args.is_empty() && segs[0] == rsegs[0]
                        )
                    })
                {
                    self.arg_future_output = Some(exp_fut_out);
                    set_arg_rfo = true;
                }
                if hint.is_none()
                    && !set_arg_rfo
                    && let TypeExprKind::Path {
                        segs: psegs,
                        args: pargs,
                    } = &pte.kind
                    && psegs.len() == 1
                    && pargs.is_empty()
                    && let Some(exp_fut_out) = outer_rfo
                        .or_else(|| {
                            let exp_ty = expected?;
                            let fut_tid = self.sema.core_future_trait_id()?;
                            self.sema
                                .resolve_assoc_type(exp_ty, Some(fut_tid), "Output")
                        })
                        .or(self.rpit_future_output)
                    && let Some(TypeExpr {
                        kind:
                            TypeExprKind::ImplTrait {
                                assoc_bounds: ret_abs,
                                ..
                            },
                        ..
                    }) = &decl.ret
                    && let Some((_, _, ret_out_te)) = ret_abs.iter().find(|(tp, an, _)| {
                        tp.last().map(String::as_str) == Some("Future") && an == "Output"
                    })
                {
                    // Extract `F::Output` when `decl.ret` is `impl Future<Output = Result<F::Output, E>>`
                    // (e.g. `stop.until_stopped(poll_fn(...)).await` -> `F::Output = ()`).
                    let p_name = &psegs[0];
                    if let TypeExprKind::Path {
                        segs: rsegs,
                        args: rargs,
                    } = &ret_out_te.kind
                        && rsegs.last().map(String::as_str) == Some("Result")
                        && !rargs.is_empty()
                        && let GenericArg::Type(ok_arg_te) = &rargs[0]
                        && (matches!(
                            &ok_arg_te.kind,
                            TypeExprKind::Path { segs: os, args: oa }
                                if os.len() == 2 && oa.is_empty() && &os[0] == p_name && os[1] == "Output"
                        ) || matches!(
                            &ok_arg_te.kind,
                            TypeExprKind::Qualified { self_ty: qst, assoc, .. }
                                if assoc == "Output"
                                    && matches!(&qst.kind, TypeExprKind::Path { segs: bs, args: ba } if bs.len() == 1 && ba.is_empty() && &bs[0] == p_name)
                        ))
                        && let TypeKind::Enum(et) = self.sema.types.get(exp_fut_out)
                        && let Some(ok_v) = et
                            .variants
                            .iter()
                            .find(|v| v.name == "Ok" && v.fields.len() == 1)
                    {
                        self.arg_future_output = Some(ok_v.fields[0].ty);
                    }
                }
                if hint.is_none()
                    && let TypeExprKind::Path {
                        segs: psegs,
                        args: pargs,
                    } = &pte.kind
                    && psegs.len() == 1
                    && pargs.is_empty()
                    && let Some(GenericParam::Type {
                        fn_bound: Some(fb), ..
                    }) = decl.generics.iter().find(
                        |gp| matches!(gp, GenericParam::Type { name, .. } if name == &psegs[0]),
                    )
                    && let Some(fb_ret) = fb.ret.as_deref()
                {
                    let (r_mod, exp_ret) =
                        self.expand_type_alias_for_unify(tpl_mod, fb_ret.clone());
                    if let TypeExprKind::Path {
                        segs: rsegs,
                        args: rargs,
                    } = &exp_ret.kind
                        && rargs.len() == 2
                        && self
                            .sema
                            .resolve_generic_type_path(rsegs, r_mod)
                            .map(|g| self.unwrap_generic_type_alias(g))
                            == self.sema.core_result_gid()
                    {
                        if self.provisional_result_ok.is_none()
                            && let GenericArg::Type(ok_te) = &rargs[0]
                            && let Some(ok_ty) = self
                                .try_resolve_under(
                                    ok_te,
                                    tpl_mod,
                                    self_ty,
                                    eff_impl_subst,
                                    &inf_types,
                                    &inf_consts,
                                )
                                .or_else(|| {
                                    (r_mod != tpl_mod).then(|| {
                                        self.try_resolve_under(
                                            ok_te,
                                            r_mod,
                                            self_ty,
                                            eff_impl_subst,
                                            &inf_types,
                                            &inf_consts,
                                        )
                                    })?
                                })
                        {
                            self.provisional_result_ok = Some(ok_ty);
                        }
                        if self.provisional_result_err.is_none()
                            && let GenericArg::Type(err_te) = &rargs[1]
                            && let Some(err_ty) = self
                                .try_resolve_under(
                                    err_te,
                                    tpl_mod,
                                    self_ty,
                                    eff_impl_subst,
                                    &inf_types,
                                    &inf_consts,
                                )
                                .or_else(|| {
                                    (r_mod != tpl_mod).then(|| {
                                        self.try_resolve_under(
                                            err_te,
                                            r_mod,
                                            self_ty,
                                            eff_impl_subst,
                                            &inf_types,
                                            &inf_consts,
                                        )
                                    })?
                                })
                        {
                            self.provisional_result_err = Some(err_ty);
                        }
                    }
                }
                if hint.is_none()
                    && let TypeExprKind::Path {
                        segs: psegs,
                        args: pargs,
                    } = &pte.kind
                {
                    if psegs.last().map(String::as_str) == Some("Result") && pargs.len() == 2 {
                        if let GenericArg::Type(ok_te) = &pargs[0]
                            && let Some(ok_ty) = self.try_resolve_under(
                                ok_te,
                                tpl_mod,
                                self_ty,
                                eff_impl_subst,
                                &inf_types,
                                &inf_consts,
                            )
                        {
                            self.provisional_result_ok = Some(ok_ty);
                        }
                        if let GenericArg::Type(err_te) = &pargs[1]
                            && let Some(err_ty) = self.try_resolve_under(
                                err_te,
                                tpl_mod,
                                self_ty,
                                eff_impl_subst,
                                &inf_types,
                                &inf_consts,
                            )
                        {
                            self.provisional_result_err = Some(err_ty);
                        }
                    } else if pargs.len() == 1
                        && let Some(agid) = self.sema.resolve_generic_type_path(psegs, tpl_mod)
                        && let crate::rust::sema::generics::GenericTypeKind::Alias(aliased) =
                            self.sema.generic_types[agid.0 as usize].kind.clone()
                        && let alias_mod = self.sema.generic_types[agid.0 as usize].mod_id
                        && let alias_gens =
                            self.sema.generic_types[agid.0 as usize].generics.clone()
                        && let TypeExprKind::Path {
                            segs: asegs,
                            args: aargs,
                        } = &aliased.kind
                        && asegs.last().map(String::as_str) == Some("Result")
                        && aargs.len() == 2
                        && let GenericArg::Type(err_te) = &aargs[1]
                    {
                        let resolved_err = self
                            .sema
                            .resolve_type(err_te, alias_mod, None)
                            .ok()
                            .or_else(|| {
                                if let TypeExprKind::Path { segs: es, args: ea } = &err_te.kind
                                    && es.len() == 1
                                    && ea.is_empty()
                                    && let Some(GenericParam::Type {
                                        default: Some(def_te),
                                        ..
                                    }) = alias_gens.iter().find(|gp| {
                                        matches!(gp, GenericParam::Type { name, .. } if name == &es[0])
                                    })
                                {
                                    self.sema.resolve_type(def_te, alias_mod, None).ok()
                                } else {
                                    None
                                }
                            });
                        if let Some(err_ty) = resolved_err {
                            self.provisional_result_err = Some(err_ty);
                        }
                    }
                }
                let resolve_iter_item_te = |this: &mut Self, ate: &TypeExpr| -> Option<TypeId> {
                    this.try_resolve_under(
                        ate,
                        tpl_mod,
                        self_ty,
                        eff_impl_subst,
                        &inf_types,
                        &inf_consts,
                    )
                    .or_else(|| {
                        // Infer unbound item type param `O` from trait bounds like
                        // `O: Elaboratable<I>` (with `I` already bound) when `a` is an array/once
                        // containing `Type::ctor(...)` or `Type { ... }`.
                        let TypeExprKind::Path {
                            segs: asegs,
                            args: aargs,
                        } = &ate.kind
                        else {
                            return None;
                        };
                        if asegs.len() != 1 || !aargs.is_empty() {
                            return None;
                        }
                        let oname = &asegs[0];
                        let elem_expr = match &a.kind {
                            ExprKind::Array(es) if !es.is_empty() => &es[0],
                            ExprKind::Call { callee, args: ca }
                                if ca.len() == 1
                                    && matches!(
                                        &callee.kind,
                                        ExprKind::Path { segs, .. }
                                            if matches!(segs.last().map(String::as_str), Some("once" | "repeat"))
                                    ) =>
                            {
                                &ca[0]
                            }
                            _ => return None,
                        };
                        let cand_gid = match &elem_expr.kind {
                            ExprKind::Call { callee, .. } => {
                                let ExprKind::Path {
                                    segs,
                                    parent_ty_args,
                                    ..
                                } = &callee.kind
                                else {
                                    return None;
                                };
                                if segs.len() < 2 || !parent_ty_args.is_empty() {
                                    return None;
                                }
                                this.sema
                                    .resolve_generic_type_path(&segs[..segs.len() - 1], this.mod_id)
                                    .map(|g| this.unwrap_generic_type_alias(g))?
                            }
                            ExprKind::StructLit { path, ty_args, .. } if ty_args.is_empty() => this
                                .sema
                                .resolve_generic_type_path(path, this.mod_id)
                                .map(|g| this.unwrap_generic_type_alias(g))?,
                            _ => return None,
                        };
                        let mut bounds: Vec<(Vec<String>, Vec<GenericArg>)> = Vec::new();
                        for gp in &decl.generics {
                            if let GenericParam::Type {
                                name,
                                trait_bound_args,
                                ..
                            } = gp
                                && name == oname
                            {
                                bounds.extend(trait_bound_args.iter().cloned());
                            }
                        }
                        for (lhs, tp, ta) in &decl.where_trait_bounds {
                            if !ta.is_empty()
                                && matches!(
                                    &lhs.kind,
                                    TypeExprKind::Path { segs, args }
                                        if segs.len() == 1 && args.is_empty() && &segs[0] == oname
                                )
                            {
                                bounds.push((tp.clone(), ta.clone()));
                            }
                        }
                        this.sema.sync_trait_impl_index();
                        for (tpath, bargs) in bounds {
                            if bargs.is_empty() {
                                continue;
                            }
                            let Some(btid) = this.sema.resolve_trait_path(&tpath, tpl_mod) else {
                                continue;
                            };
                            let known_bargs: Vec<Option<TypeId>> = bargs
                                .iter()
                                .map(|ga| match ga {
                                    GenericArg::Type(te) => this.try_resolve_under(
                                        te,
                                        tpl_mod,
                                        self_ty,
                                        eff_impl_subst,
                                        &inf_types,
                                        &inf_consts,
                                    ),
                                    GenericArg::Const(_) => None,
                                })
                                .collect();
                            if !known_bargs.iter().any(Option::is_some) {
                                continue;
                            }
                            let Some(ti_idxs) =
                                this.sema.trait_impls_by_trait.get(&btid).cloned()
                            else {
                                continue;
                            };
                            let mut unique_ty: Option<TypeId> = None;
                            let mut ambig = false;
                            for ti_idx in ti_idxs {
                                let (imp_mod, imp_gens, imp_target, imp_targs) = {
                                    let imp = &this.sema.trait_impls[ti_idx];
                                    let Some((_, ref ta)) = imp.block.trait_path else {
                                        continue;
                                    };
                                    (
                                        imp.mod_id,
                                        imp.block.generics.clone(),
                                        imp.block.target.clone(),
                                        ta.clone(),
                                    )
                                };
                                let TypeExprKind::Path { segs: tsegs, .. } = &imp_target.kind else {
                                    continue;
                                };
                                let Some(tgid) = this
                                    .sema
                                    .resolve_generic_type_path(tsegs, imp_mod)
                                    .map(|g| this.unwrap_generic_type_alias(g))
                                else {
                                    continue;
                                };
                                if tgid != cand_gid {
                                    continue;
                                }
                                let mut ti_t = BTreeMap::new();
                                let mut ti_c = BTreeMap::new();
                                for (kopt, ita) in known_bargs.iter().zip(imp_targs.iter()) {
                                    if let (Some(kty), GenericArg::Type(ite)) = (kopt, ita) {
                                        this.sema.unify_type_expr(
                                            ite,
                                            *kty,
                                            &imp_gens,
                                            &mut ti_t,
                                            &mut ti_c,
                                            imp_mod,
                                            None,
                                        );
                                    }
                                }
                                if let Some(inst) = this.try_resolve_under(
                                    &imp_target,
                                    imp_mod,
                                    None,
                                    None,
                                    &ti_t,
                                    &ti_c,
                                ) && !this.sema.types.is_unsized(inst)
                                {
                                    if unique_ty.is_some_and(|u| u != inst) {
                                        ambig = true;
                                        break;
                                    }
                                    unique_ty = Some(inst);
                                }
                            }
                            if !ambig && let Some(ty) = unique_ty {
                                return Some(ty);
                            }
                        }
                        None
                    })
                    .or_else(|| {
                        let ExprKind::MethodCall {
                            receiver: mrecv,
                            method: mm,
                            args: margs,
                            ..
                        } = &a.kind
                        else {
                            return None;
                        };
                        if mm != "map" || margs.len() != 1 {
                            return None;
                        }
                        let ExprKind::Closure {
                            params: cparams,
                            body: cbody,
                            ..
                        } = &margs[0].kind
                        else {
                            return None;
                        };
                        fn unify_partial(
                            this: &mut BodyChecker<'_>,
                            te: &TypeExpr,
                            expr: &Expr,
                            generics: &[GenericParam],
                            tpl_mod: usize,
                            local_t: &mut BTreeMap<String, TypeId>,
                            local_c: &mut BTreeMap<String, (i128, TypeId)>,
                        ) {
                            let bmark = this.hint_env.len();
                            let mut cur = expr;
                            while let ExprKind::Block { block, .. } = &cur.kind {
                                for st in &block.stmts {
                                    if let StmtKind::Let { pat, ty, init, .. } = &st.kind {
                                        let bty = ty
                                            .as_ref()
                                            .filter(|te| !type_expr_has_infer(te))
                                            .and_then(|te| {
                                                this.sema
                                                    .resolve_type(te, this.mod_id, this.self_ty)
                                                    .ok()
                                            })
                                            .or_else(|| {
                                                init.as_ref()
                                                    .and_then(|ie| this.quick_infer_expr_ty(ie))
                                            });
                                        if let Some(bt) = bty {
                                            this.push_pat_hint_bindings(pat, bt, "");
                                        } else {
                                            this.push_pat_shadow_none(pat, "");
                                        }
                                    }
                                }
                                if let Some(t) = block.tail.as_deref() {
                                    cur = t;
                                } else {
                                    break;
                                }
                            }
                            match (&te.kind, &cur.kind) {
                                (TypeExprKind::Tuple(tes), ExprKind::Tuple(es))
                                    if tes.len() == es.len() =>
                                {
                                    for (t, e) in tes.iter().zip(es.iter()) {
                                        unify_partial(
                                            this, t, e, generics, tpl_mod, local_t, local_c,
                                        );
                                    }
                                }
                                (
                                    TypeExprKind::Path { segs, args: targs },
                                    ExprKind::Call {
                                        callee,
                                        args: cargs,
                                    },
                                ) if cargs.len() == 1
                                    && matches!(
                                        &callee.kind,
                                        ExprKind::Path { segs: cs, .. }
                                            if matches!(
                                                cs.last().map(String::as_str),
                                                Some("Ok" | "Err" | "Some")
                                            )
                                    ) =>
                                {
                                    let vname = match &callee.kind {
                                        ExprKind::Path { segs: cs, .. } => {
                                            cs.last().map(String::as_str)
                                        }
                                        _ => None,
                                    };
                                    let target_arg = match (segs.last().map(String::as_str), vname)
                                    {
                                        (Some("Result"), Some("Ok")) => targs.first(),
                                        (Some("Result"), Some("Err")) => targs.get(1),
                                        (Some("Option"), Some("Some")) => targs.first(),
                                        _ => None,
                                    };
                                    if let Some(GenericArg::Type(inner_te)) = target_arg {
                                        unify_partial(
                                            this, inner_te, &cargs[0], generics, tpl_mod, local_t,
                                            local_c,
                                        );
                                    }
                                }
                                _ => {
                                    if let Some(ct) = this.quick_infer_expr_ty_ex(cur, false) {
                                        this.sema.unify_type_expr(
                                            te, ct, generics, local_t, local_c, tpl_mod, None,
                                        );
                                    }
                                }
                            }
                            this.hint_env.truncate(bmark);
                        }
                        let mut local_t = inf_types.clone();
                        let mut local_c = inf_consts.clone();
                        let cmark = this.hint_env.len();
                        if cparams.len() == 1
                            && let Some(in_elem) = this.infer_for_iter_elem_ty(mrecv, false)
                        {
                            this.push_pat_hint_bindings(&cparams[0].pat, in_elem, "");
                        }
                        unify_partial(
                            this,
                            ate,
                            cbody,
                            &decl.generics,
                            tpl_mod,
                            &mut local_t,
                            &mut local_c,
                        );
                        this.hint_env.truncate(cmark);
                        this.try_resolve_under(
                            ate,
                            tpl_mod,
                            self_ty,
                            eff_impl_subst,
                            &local_t,
                            &local_c,
                        )
                    })
                };
                let hint_is_dyn_iter = hint.is_some_and(|ht| {
                    matches!(self.sema.types.get(ht), TypeKind::DynTrait(dt) if dt.name == "Iterator")
                });
                let param_iter_item_hint = if hint.is_none() || hint_is_dyn_iter {
                    match &pte.kind {
                        TypeExprKind::ImplTrait { assoc_bounds, .. } => {
                            assoc_bounds.iter().find_map(|(tpath, aname, ate)| {
                                (matches!(
                                    tpath.last().map(String::as_str),
                                    Some(
                                        "IntoIterator"
                                            | "Iterator"
                                            | "DoubleEndedIterator"
                                            | "ExactSizeIterator"
                                            | "FusedIterator"
                                    )
                                ) && aname == "Item")
                                    .then(|| resolve_iter_item_te(self, ate))
                                    .flatten()
                            })
                        }
                        TypeExprKind::Path {
                            segs: psegs,
                            args: pargs,
                        } if psegs.len() == 1 && pargs.is_empty() => {
                            let p_name = &psegs[0];
                            let from_gp = decl.generics.iter().find_map(|gp| {
                                let GenericParam::Type {
                                    name, assoc_bounds, ..
                                } = gp
                                else {
                                    return None;
                                };
                                if name != p_name {
                                    return None;
                                }
                                assoc_bounds.iter().find_map(|(tpath, aname, ate)| {
                                    (matches!(
                                        tpath.last().map(String::as_str),
                                        Some(
                                            "IntoIterator"
                                                | "Iterator"
                                                | "DoubleEndedIterator"
                                                | "ExactSizeIterator"
                                                | "FusedIterator"
                                        )
                                    ) && aname == "Item")
                                        .then(|| resolve_iter_item_te(self, ate))
                                        .flatten()
                                })
                            });
                            from_gp
                                .or_else(|| {
                                    decl.where_assoc_bounds.iter().find_map(
                                        |(lhs_te, tpath, aname, ate)| {
                                            (matches!(
                                                &lhs_te.kind,
                                                TypeExprKind::Path { segs, args }
                                                    if segs.len() == 1
                                                        && args.is_empty()
                                                        && &segs[0] == p_name
                                            ) && matches!(
                                                tpath.last().map(String::as_str),
                                                Some(
                                                    "IntoIterator"
                                                        | "Iterator"
                                                        | "DoubleEndedIterator"
                                                        | "ExactSizeIterator"
                                                        | "FusedIterator"
                                                )
                                            ) && aname == "Item")
                                                .then(|| resolve_iter_item_te(self, ate))
                                                .flatten()
                                        },
                                    )
                                })
                                .or_else(|| {
                                    let needs_into_target = matches!(
                                        &a.kind,
                                        ExprKind::MethodCall { method, args: margs, .. }
                                            if matches!(method.as_str(), "map" | "flat_map" | "filter_map")
                                                && margs.len() == 1
                                                && (matches!(
                                                    &margs[0].kind,
                                                    ExprKind::Path { segs, parent_ty_args, ty_args }
                                                        if parent_ty_args.is_empty()
                                                            && ty_args.is_empty()
                                                            && matches!(
                                                                segs.last().map(String::as_str),
                                                                Some("into" | "from")
                                                            )
                                                ) || super::expr_needs_inference_hint(&margs[0]))
                                    );
                                    if !needs_into_target {
                                        return None;
                                    }
                                    decl.where_trait_bounds.iter().find_map(
                                        |(lhs_te, tpath, targs)| {
                                            let is_p_item = match &lhs_te.kind {
                                                TypeExprKind::Path { segs, args } => {
                                                    segs.len() == 2
                                                        && args.is_empty()
                                                        && &segs[0] == p_name
                                                        && segs[1] == "Item"
                                                }
                                                TypeExprKind::Qualified {
                                                    self_ty: ty,
                                                    assoc: item,
                                                    ..
                                                } => {
                                                    item == "Item"
                                                        && matches!(
                                                            &ty.kind,
                                                            TypeExprKind::Path { segs, args }
                                                                if segs.len() == 1
                                                                    && args.is_empty()
                                                                    && &segs[0] == p_name
                                                        )
                                                }
                                                _ => false,
                                            };
                                            if is_p_item
                                                && tpath.last().map(String::as_str) == Some("Into")
                                                && let Some(GenericArg::Type(target_te)) =
                                                    targs.first()
                                            {
                                                resolve_iter_item_te(self, target_te)
                                            } else {
                                                None
                                            }
                                        },
                                    )
                                })
                        }
                        _ => None,
                    }
                } else {
                    None
                };
                let keep_parser_hints = self.nom_parser_ie.is_some()
                    && matches!(
                        (decl.name.as_str(), i),
                        ("ws" | "cut_err" | "terminated", 0)
                            | ("cut_node" | "preceded" | "delimited" | "trace", 1)
                    );
                let saved_ep_a = if keep_parser_hints {
                    None
                } else {
                    Some(self.expected_partial_ty.take())
                };
                let derived_elem_tb = if hint.is_none()
                    && let TypeExprKind::Path { segs: ps, args: pa } = &pte.kind
                    && ps.len() == 1
                    && pa.is_empty()
                {
                    let s_name = ps[0].as_str();
                    let r_te_opt =
                        decl.generics
                            .iter()
                            .find_map(|gp| {
                                if let GenericParam::Type {
                                    name, assoc_bounds, ..
                                } = gp
                                    && name == s_name
                                {
                                    assoc_bounds.iter().find_map(|(bp, an, rhs)| {
                                        (bp.last().map(String::as_str) == Some("IntoIterator")
                                            && an == "Item")
                                            .then_some(rhs)
                                    })
                                } else {
                                    None
                                }
                            })
                            .or_else(|| {
                                decl.where_assoc_bounds.iter().find_map(|(lhs, bp, an, rhs)| {
                                if bp.last().map(String::as_str) == Some("IntoIterator")
                                    && an == "Item"
                                    && matches!(
                                        &lhs.kind,
                                        TypeExprKind::Path { segs: ls, args: la }
                                            if ls.len() == 1 && la.is_empty() && ls[0] == s_name
                                    )
                                {
                                    Some(rhs)
                                } else {
                                    None
                                }
                            })
                            });
                    if let Some(TypeExpr {
                        kind: TypeExprKind::Path { segs: rs, args: ra },
                        ..
                    }) = r_te_opt
                        && rs.len() == 1
                        && ra.is_empty()
                    {
                        let r_name = rs[0].as_str();
                        let e_name = decl
                            .generics
                            .iter()
                            .find_map(|gp| {
                                if let GenericParam::Type {
                                    name,
                                    trait_bound_args,
                                    ..
                                } = gp
                                    && name == r_name
                                {
                                    trait_bound_args.iter().find_map(|(bp, bargs)| {
                                        if bp.last().map(String::as_str) == Some("Borrow")
                                            && let Some(GenericArg::Type(TypeExpr {
                                                kind: TypeExprKind::Path { segs: es, args: ea },
                                                ..
                                            })) = bargs.first()
                                            && es.len() == 1
                                            && ea.is_empty()
                                        {
                                            Some(es[0].as_str())
                                        } else {
                                            None
                                        }
                                    })
                                } else {
                                    None
                                }
                            })
                            .or_else(|| {
                                decl.where_trait_bounds.iter().find_map(|(lhs, bp, bargs)| {
                                    if bp.last().map(String::as_str) == Some("Borrow")
                                        && matches!(
                                            &lhs.kind,
                                            TypeExprKind::Path { segs: ls, args: la }
                                                if ls.len() == 1 && la.is_empty() && ls[0] == r_name
                                        )
                                        && let Some(GenericArg::Type(TypeExpr {
                                            kind: TypeExprKind::Path { segs: es, args: ea },
                                            ..
                                        })) = bargs.first()
                                        && es.len() == 1
                                        && ea.is_empty()
                                    {
                                        Some(es[0].as_str())
                                    } else {
                                        None
                                    }
                                })
                            })
                            .unwrap_or(r_name);
                        let mut found_eb = None;
                        let check_bounds =
                            |this: &mut Self, bp: &[String], bargs: &[GenericArg]| {
                                if !bargs.is_empty()
                                    && let Some(btid) = this.sema.resolve_trait_path(bp, tpl_mod)
                                {
                                    let resolved: Vec<Option<TypeId>> = bargs
                                        .iter()
                                        .filter_map(|ga| match ga {
                                            GenericArg::Type(te) => Some(this.try_resolve_under(
                                                te,
                                                tpl_mod,
                                                self_ty,
                                                eff_impl_subst,
                                                &inf_types,
                                                &inf_consts,
                                            )),
                                            _ => None,
                                        })
                                        .collect();
                                    if resolved.iter().any(Option::is_some) {
                                        return Some((btid, resolved));
                                    }
                                }
                                None
                            };
                        for gp in &decl.generics {
                            if let GenericParam::Type {
                                name,
                                trait_bound_args,
                                ..
                            } = gp
                                && name == e_name
                            {
                                for (bp, bargs) in trait_bound_args {
                                    if let Some(eb) = check_bounds(self, bp, bargs) {
                                        found_eb = Some(eb);
                                        break;
                                    }
                                }
                            }
                            if found_eb.is_some() {
                                break;
                            }
                        }
                        if found_eb.is_none() {
                            for (lhs, bp, bargs) in &decl.where_trait_bounds {
                                if matches!(
                                    &lhs.kind,
                                    TypeExprKind::Path { segs: ls, args: la }
                                        if ls.len() == 1 && la.is_empty() && ls[0] == e_name
                                ) && let Some(eb) = check_bounds(self, bp, bargs)
                                {
                                    found_eb = Some(eb);
                                    break;
                                }
                            }
                        }
                        found_eb
                    } else {
                        None
                    }
                } else {
                    None
                };
                let saved_elem_tb =
                    derived_elem_tb.map(|eb| self.expected_iter_elem_trait_bound.replace(eb));
                let saved_tok_acc_arg = if self.nom_parser_ie.is_some()
                    && (matches!(
                        decl.name.as_str(),
                        "repeat"
                            | "separated"
                            | "separated0"
                            | "separated1"
                            | "repeat_till"
                            | "opt"
                    ) || matches!(
                        (decl.name.as_str(), i),
                        ("preceded" | "delimited", 0) | ("terminated", 1) | ("delimited", 2)
                    )) {
                    let prev = self.try_ok_hint.take();
                    if decl.name == "opt"
                        && let Some(ok_t) = prev
                        && let TypeKind::Enum(et) = self.sema.types.get(ok_t)
                        && let Some(sv) = et
                            .variants
                            .iter()
                            .find(|v| v.name == "Some" && v.fields.len() == 1)
                    {
                        self.try_ok_hint = Some(sv.fields[0].ty);
                    }
                    Some(prev)
                } else {
                    None
                };
                let saved_nom_and_then = if decl.name == "and_then"
                    && i == 0
                    && let Some((nom_i, nom_e)) = self.nom_parser_ie
                    && let Some(recv_o) = eff_impl_subst
                        .and_then(|s| s.types.get("O").copied())
                        .or_else(|| inf_types.get("O").copied())
                    && recv_o != nom_i
                {
                    Some(self.nom_parser_ie.replace((recv_o, nom_e)))
                } else {
                    None
                };
                let ha_res = if decl.name == "alt"
                    && i == 0
                    && hint.is_none()
                    && let Some((nom_i, nom_e)) = self.nom_parser_ie
                    && let ExprKind::Tuple(elems) = &a.kind
                    && elems.len() >= 2
                {
                    let mut slots: Vec<Option<HirExpr>> = vec![None; elems.len()];
                    let mut alt_out: Option<TypeId> = self.try_ok_hint;
                    for (ei, el) in elems.iter().enumerate() {
                        if let Ok(he) = self.check_expr(el, None) {
                            if alt_out.is_none() {
                                alt_out = self.resolve_winnow_parser_output(he.ty, nom_i, nom_e, 0);
                            }
                            slots[ei] = Some(he);
                        }
                    }
                    let mut all_ok = true;
                    let mut first_err: Option<RustError> = None;
                    if slots.iter().any(Option::is_none) {
                        let prev_tok_alt = self.try_ok_hint;
                        if let Some(ao) = alt_out {
                            self.try_ok_hint = Some(ao);
                        }
                        for (ei, el) in elems.iter().enumerate() {
                            if slots[ei].is_none() {
                                let el_exp = if let Some(ao) = alt_out
                                    && let ExprKind::Path {
                                        segs: esegs,
                                        parent_ty_args: epta,
                                        ty_args: eta,
                                    } = &el.kind
                                    && epta.is_empty()
                                    && eta.is_empty()
                                    && self
                                        .sema
                                        .resolve_generic_fn_path(esegs, self.mod_id)
                                        .is_some()
                                    && let Some(rgid) = self.sema.core_result_gid()
                                    && let Ok(res_ty) = self.sema.instantiate_generic_type_mono(
                                        rgid,
                                        vec![MonoArg::Type(ao), MonoArg::Type(nom_e)],
                                        el.span,
                                    ) {
                                    let mut_i = self.sema.types.intern_ref(true, nom_i);
                                    Some(self.sema.types.intern_fn_ptr(FnPtrType {
                                        params: vec![mut_i],
                                        ret: res_ty,
                                        is_c_abi: false,
                                        is_variadic: false,
                                    }))
                                } else {
                                    None
                                };
                                match self.check_expr(el, el_exp) {
                                    Ok(he) => slots[ei] = Some(he),
                                    Err(e) => {
                                        all_ok = false;
                                        if first_err.is_none() {
                                            first_err = Some(e);
                                        }
                                    }
                                }
                            }
                        }
                        self.try_ok_hint = prev_tok_alt;
                    }
                    if all_ok {
                        let h_elems: Vec<HirExpr> = slots.into_iter().flatten().collect();
                        let elem_tys: Vec<TypeId> = h_elems.iter().map(|h| h.ty).collect();
                        let tup_ty = self.sema.types.intern_tuple(elem_tys);
                        Ok(HirExpr {
                            kind: HirExprKind::TupleInit(h_elems),
                            ty: tup_ty,
                            span: a.span,
                        })
                    } else {
                        Err(first_err.unwrap_or_else(|| {
                            RustError::new(Phase::Sema, a.span, "failed to check alt tuple")
                        }))
                    }
                } else if let Some(item_ty) = (i == 0
                    && hint.is_none()
                    && matches!(pending_arg0, Some(super::PendingArgHint::IterItem(_))))
                .then(|| match pending_arg0 {
                    Some(super::PendingArgHint::IterItem(t)) => t,
                    _ => unreachable!(),
                })
                .or(param_iter_item_hint)
                {
                    self.check_iter_expr_with_item_hint(a, item_ty)
                } else if hint.is_none()
                    && let Some(tb_res) = self.try_check_trait_bound_arg_with_known_args(
                        a,
                        pte,
                        &decl.generics,
                        &decl.where_trait_bounds,
                        tpl_mod,
                        self_ty,
                        eff_impl_subst,
                        &mut inf_types,
                        &mut inf_consts,
                    )
                {
                    tb_res
                } else {
                    self.check_generic_arg_expr(
                        a,
                        pte,
                        hint,
                        tpl_mod,
                        self_ty,
                        eff_impl_subst,
                        &inf_types,
                        &inf_consts,
                    )
                };
                if let Some(prev_eb) = saved_elem_tb {
                    self.expected_iter_elem_trait_bound = prev_eb;
                }
                if let Some(prev_tok) = saved_tok_acc_arg {
                    self.try_ok_hint = prev_tok;
                }
                if let Some(prev_nom) = saved_nom_and_then {
                    self.nom_parser_ie = prev_nom;
                }
                if let Some(prev_ep) = saved_ep_a {
                    self.expected_partial_ty = prev_ep;
                }
                self.provisional_result_ok = saved_prok;
                self.provisional_result_err = saved_prer;
                self.arg_future_output = saved_rfo;
                self.expected_closure_sig = saved_csig;
                if let Some(prev_inner) = saved_rpit_inner {
                    self.rpit_inner_fn_sig = prev_inner;
                }
                let mut ha = ha_res?;
                if hint.is_none()
                    && let HirExprKind::FnRef(fid) = ha.kind
                    && let TypeExprKind::Path {
                        segs: psegs,
                        args: pargs,
                    } = &pte.kind
                    && psegs.len() == 1
                    && pargs.is_empty()
                    && decl.generics.iter().any(|gp| {
                        matches!(
                            gp,
                            GenericParam::Type {
                                name,
                                fn_bound: Some(_),
                                ..
                            } if name == &psegs[0]
                        )
                    })
                {
                    let zst_ty = self.wrap_fn_ref_as_zst_fndef(fid, a.span);
                    ha = HirExpr {
                        kind: HirExprKind::StructInit { fields: Vec::new() },
                        ty: zst_ty,
                        span: a.span,
                    };
                }
                if let Some(kt) = borrow_key_ty {
                    let want_ref = self.sema.types.intern_ref(false, kt);
                    let borrow_tid = self.sema.core_trait_id("borrow", "Borrow");
                    while ha.ty != want_ref
                        && let TypeKind::Ref { inner, .. } = self.sema.types.get(ha.ty).clone()
                        && matches!(self.sema.types.get(inner), TypeKind::Ref { .. })
                        && !borrow_tid.is_some_and(|btid| {
                            self.sema
                                .find_trait_impl_method_with_trait_args(
                                    kt,
                                    "borrow",
                                    Some(btid),
                                    &[inner],
                                )
                                .is_some()
                        })
                    {
                        ha = HirExpr {
                            kind: HirExprKind::Unary {
                                op: UnaryOp::Deref,
                                expr: Box::new(ha),
                            },
                            ty: inner,
                            span: a.span,
                        };
                    }
                }
                let before_inf = inf_types.len() + inf_consts.len();
                self.sema.unify_type_expr(
                    pte,
                    ha.ty,
                    &decl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    tpl_mod,
                    self_ty,
                );
                if inf_types.len() + inf_consts.len() == before_inf
                    && let TypeExprKind::Ref { inner: p_in, .. } = &pte.kind
                    && let TypeKind::Ref { inner: a_in, .. } = self.sema.types.get(ha.ty).clone()
                    && let Some(deref_tid) = self.sema.core_trait_id("ops", "Deref")
                {
                    let mut cur = a_in;
                    for _ in 0..3 {
                        let Some(dt) = self.sema.resolve_assoc_type(cur, Some(deref_tid), "Target")
                        else {
                            break;
                        };
                        if dt == cur {
                            break;
                        }
                        self.sema.unify_type_expr(
                            p_in,
                            dt,
                            &decl.generics,
                            &mut inf_types,
                            &mut inf_consts,
                            tpl_mod,
                            self_ty,
                        );
                        if inf_types.len() + inf_consts.len() > before_inf {
                            break;
                        }
                        cur = dt;
                    }
                }
                self.unify_fn_bound_ret(
                    pte,
                    ha.ty,
                    &decl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    tpl_mod,
                    self_ty,
                    &pre_exp_inf_keys,
                );
                if let TypeExprKind::Path {
                    segs: psegs,
                    args: pargs,
                } = &match &pte.kind {
                    TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                    _ => pte,
                }
                .kind
                    && psegs.len() == 1
                    && pargs.is_empty()
                    && let Some(impl_fn_te) =
                        decl.where_trait_bounds.iter().find_map(|(lhs, tp, ta)| {
                            if tp.len() == 1
                                && tp[0] == "__fn_bound"
                                && matches!(
                                    &lhs.kind,
                                    TypeExprKind::Path { segs: ls, args: la }
                                        if ls.len() == 1 && la.is_empty() && ls[0] == psegs[0]
                                )
                                && let Some(GenericArg::Type(fte)) = ta.first()
                            {
                                Some(fte)
                            } else {
                                None
                            }
                        })
                {
                    self.unify_fn_bound_ret(
                        impl_fn_te,
                        ha.ty,
                        &decl.generics,
                        &mut inf_types,
                        &mut inf_consts,
                        tpl_mod,
                        self_ty,
                        &pre_exp_inf_keys,
                    );
                }
                self.propagate_trait_bound_args(
                    &decl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    tpl_mod,
                );
                if !decl.where_assoc_bounds.is_empty() || !decl.where_trait_bounds.is_empty() {
                    self.propagate_where_bounds(
                        &decl.where_assoc_bounds,
                        &decl.where_trait_bounds,
                        &decl.generics,
                        tpl_mod,
                        self_ty,
                        eff_impl_subst,
                        &mut inf_types,
                        &mut inf_consts,
                        false,
                    );
                }
                checked_args[i] = Some(ha);
            }
        }

        if self.seed_nom_parser_generics(decl, tpl_mod, &mut inf_types) {
            if let Some(isub) = eff_impl_subst {
                self.sema.push_subst(isub.clone());
            }
            self.propagate_trait_bound_args(
                &decl.generics,
                &mut inf_types,
                &mut inf_consts,
                tpl_mod,
            );
            if eff_impl_subst.is_some() {
                self.sema.pop_subst();
            }
        }

        // Pass B: closure, generic fn path, and bare `None` arguments (in that order, so
        // concrete-return closures whose params are already resolvable unify shared type
        // parameters before dependent closures, bare `None`, and standalone `None` args).
        fn peel_closure_arg(mut e: &Expr) -> &Expr {
            loop {
                match &e.kind {
                    ExprKind::Unary {
                        op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                        expr,
                    } => e = expr,
                    ExprKind::Block { block, .. }
                        if block.tail.as_deref().is_some_and(expr_is_closure_like) =>
                    {
                        e = block.tail.as_deref().unwrap();
                    }
                    _ => return e,
                }
            }
        }
        for phase in 0u8..5u8 {
            for (i, (a, pte)) in args.iter().zip(param_tes.iter()).enumerate() {
                if !defer_to_b[i] || checked_args[i].is_some() {
                    continue;
                }
                let arg_phase = if expr_is_closure_like(a) {
                    let peeled_a = peel_closure_arg(a);
                    let (all_params_ready, body_needs_hint) = match &peeled_a.kind {
                        ExprKind::Closure {
                            params, ret, body, ..
                        } => {
                            let all_typed = params.iter().all(|cp| {
                                cp.ty.as_ref().is_some_and(|te| !type_expr_has_infer(te))
                            });
                            let params_ready = if params.is_empty() || all_typed {
                                true
                            } else {
                                let unwrapped = match &pte.kind {
                                    TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                                    _ => pte,
                                };
                                let fbs = self
                                    .closure_hint_for_param(
                                        unwrapped,
                                        &decl.generics,
                                        tpl_mod,
                                        self_ty,
                                        eff_impl_subst,
                                        &inf_types,
                                        &inf_consts,
                                        None,
                                    )
                                    .or_else(|| {
                                        let TypeExprKind::Path { segs, args } = &unwrapped.kind
                                        else {
                                            return None;
                                        };
                                        if segs.len() != 1 || !args.is_empty() {
                                            return None;
                                        }
                                        let impl_fn_te = decl.where_trait_bounds.iter().find_map(
                                            |(lhs, tp, ta)| {
                                                if tp.len() == 1
                                                    && tp[0] == "__fn_bound"
                                                    && matches!(
                                                        &lhs.kind,
                                                        TypeExprKind::Path { segs: ls, args: la }
                                                            if ls.len() == 1
                                                                && la.is_empty()
                                                                && ls[0] == segs[0]
                                                    )
                                                    && let Some(GenericArg::Type(fte)) = ta.first()
                                                {
                                                    Some(fte)
                                                } else {
                                                    None
                                                }
                                            },
                                        )?;
                                        self.closure_hint_for_param(
                                            impl_fn_te,
                                            &decl.generics,
                                            tpl_mod,
                                            self_ty,
                                            eff_impl_subst,
                                            &inf_types,
                                            &inf_consts,
                                            None,
                                        )
                                    });
                                fbs.is_some_and(|(ps, _)| ps.len() == params.len())
                            };
                            let bnh =
                                ret.is_none() && super::ast_util::expr_needs_inference_hint(body);
                            (params_ready, bnh)
                        }
                        _ => (true, false),
                    };
                    if all_params_ready && !body_needs_hint {
                        0u8
                    } else if all_params_ready {
                        1u8
                    } else {
                        2u8
                    }
                } else if is_bare_none_path(a)
                    || is_empty_arr(a)
                    || defer_phase2[i]
                    || matches!(
                        &a.kind,
                        ExprKind::Call { callee, args: ca }
                            if ca.len() == 1
                                && matches!(
                                    &callee.kind,
                                    ExprKind::Path { segs, parent_ty_args, ty_args: cta }
                                        if parent_ty_args.is_empty()
                                            && cta.is_empty()
                                            && segs.last().is_some_and(|s| matches!(s.as_str(), "Ok" | "Err"))
                                )
                    )
                {
                    4u8
                } else {
                    3u8
                };
                if arg_phase > phase {
                    continue;
                }
                if let ExprKind::Closure {
                    ret: Some(cret), ..
                } = &a.kind
                {
                    let unwrapped = match &pte.kind {
                        TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                        _ => pte,
                    };
                    if let TypeExprKind::Path { segs, args: pargs } = &unwrapped.kind
                        && segs.len() == 1
                        && pargs.is_empty()
                        && let Some(fb_ret) = decl.generics.iter().find_map(|g| match g {
                            GenericParam::Type {
                                name,
                                fn_bound: Some(fb),
                                ..
                            } if name == &segs[0] => fb.ret.as_deref(),
                            _ => None,
                        })
                    {
                        self.unify_partial_type_exprs(
                            fb_ret,
                            tpl_mod,
                            cret,
                            self.mod_id,
                            &decl.generics,
                            &mut inf_types,
                            &mut inf_consts,
                            self_ty,
                        );
                    }
                }
                let mut exp_hint = self
                    .try_resolve_under(
                        pte,
                        tpl_mod,
                        self_ty,
                        eff_impl_subst,
                        &inf_types,
                        &inf_consts,
                    )
                    .map(|eh| {
                        let null_mut_opt = if let ExprKind::Call {
                            callee,
                            args: cargs,
                        } = &a.kind
                            && cargs.is_empty()
                            && let ExprKind::Path { segs, ty_args, .. } = &callee.kind
                            && ty_args.is_empty()
                        {
                            match segs.last().map(String::as_str) {
                                Some("null") => Some(false),
                                Some("null_mut") => Some(true),
                                _ => None,
                            }
                        } else {
                            None
                        };
                        if let Some(is_null_mut) = null_mut_opt {
                            let upgraded = match *self.sema.types.get(eh) {
                                TypeKind::Ref { inner, .. } => {
                                    Some(self.sema.types.intern_ptr(is_null_mut, inner))
                                }
                                TypeKind::Ptr {
                                    mutable: true,
                                    inner,
                                } if !is_null_mut => Some(self.sema.types.intern_ptr(false, inner)),
                                _ => None,
                            };
                            if let Some(ptr_ty) = upgraded {
                                if let TypeExprKind::Path { segs, args: pargs } = &pte.kind
                                    && segs.len() == 1
                                    && pargs.is_empty()
                                {
                                    inf_types.insert(segs[0].clone(), ptr_ty);
                                }
                                return ptr_ty;
                            }
                        }
                        eh
                    })
                    .or_else(|| {
                        if !is_bare_none_path(a) {
                            return None;
                        }
                        let TypeExprKind::Path { segs, args: pargs } = &pte.kind else {
                            return None;
                        };
                        if segs.len() != 1 || !pargs.is_empty() {
                            return None;
                        }
                        let GenericParam::Type {
                            trait_bound_args,
                            assoc_bounds,
                            ..
                        } = decl.generics.iter().chain(impl_generics.iter()).find(
                            |gp| matches!(gp, GenericParam::Type { name, .. } if name == &segs[0]),
                        )?
                        else {
                            return None;
                        };
                        let opt_gid = self.sema.core_option_gid()?;
                        for (tpath, aname, item_te) in assoc_bounds {
                            if aname == "Item"
                                && matches!(
                                    tpath.last().map(String::as_str),
                                    Some("IntoIterator" | "Iterator")
                                )
                            {
                                let item_ty_opt = self
                                    .try_resolve_under(
                                        item_te,
                                        tpl_mod,
                                        self_ty,
                                        eff_impl_subst,
                                        &inf_types,
                                        &inf_consts,
                                    )
                                    .or_else(|| {
                                        let TypeExprKind::Path {
                                            segs: isegs,
                                            args: iargs,
                                        } = &item_te.kind
                                        else {
                                            return None;
                                        };
                                        if isegs.len() != 1 || !iargs.is_empty() {
                                            return None;
                                        }
                                        let GenericParam::Type {
                                            trait_bound_args: ibargs,
                                            ..
                                        } = decl.generics.iter().chain(impl_generics.iter()).find(
                                            |gp| {
                                                matches!(
                                                    gp,
                                                    GenericParam::Type { name, .. }
                                                        if name == &isegs[0]
                                                )
                                            },
                                        )?
                                        else {
                                            return None;
                                        };
                                        ibargs.iter().find_map(|(bp, ba)| {
                                            if matches!(
                                                bp.last().map(String::as_str),
                                                Some("Into" | "AsRef")
                                            ) && let Some(GenericArg::Type(tgt_te)) = ba.first()
                                            {
                                                self.try_resolve_under(
                                                    tgt_te,
                                                    tpl_mod,
                                                    self_ty,
                                                    eff_impl_subst,
                                                    &inf_types,
                                                    &inf_consts,
                                                )
                                                .filter(|&t| !self.sema.types.is_unsized(t))
                                            } else {
                                                None
                                            }
                                        })
                                    });
                                if let Some(it) = item_ty_opt
                                    && !self.sema.types.is_unsized(it)
                                    && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                                        opt_gid,
                                        vec![MonoArg::Type(it)],
                                        a.span,
                                    )
                                {
                                    return Some(ot);
                                }
                            }
                        }
                        let where_bounds_for_param =
                            decl.where_trait_bounds
                                .iter()
                                .filter_map(|(lhs, tpath, targs)| {
                                    matches!(
                                        &lhs.kind,
                                        TypeExprKind::Path { segs: ls, args: la }
                                            if ls.len() == 1 && la.is_empty() && ls[0] == segs[0]
                                    )
                                    .then_some((tpath, targs))
                                });
                        for (tpath, targs) in trait_bound_args
                            .iter()
                            .map(|(p, a)| (p, a))
                            .chain(where_bounds_for_param)
                        {
                            if tpath.last().map(String::as_str) == Some("Into")
                                && let Some(GenericArg::Type(target_te)) = targs.first()
                                && let Some(target_ty) = self.try_resolve_under(
                                    target_te,
                                    tpl_mod,
                                    self_ty,
                                    eff_impl_subst,
                                    &inf_types,
                                    &inf_consts,
                                )
                                && self
                                    .sema
                                    .mono_type_origin
                                    .get(&target_ty)
                                    .is_some_and(|(og, _)| *og == opt_gid)
                            {
                                return Some(target_ty);
                            }
                            if !targs.is_empty()
                                && let Some(btid) = self.sema.resolve_trait_path(tpath, tpl_mod)
                            {
                                let mut resolved_targs = Vec::new();
                                let mut ok = true;
                                for ga in targs {
                                    if let GenericArg::Type(te) = ga {
                                        if let Some(rt) = self.try_resolve_under(
                                            te,
                                            tpl_mod,
                                            self_ty,
                                            eff_impl_subst,
                                            &inf_types,
                                            &inf_consts,
                                        ) {
                                            resolved_targs.push(rt);
                                        } else {
                                            ok = false;
                                            break;
                                        }
                                    }
                                }
                                if ok
                                    && !resolved_targs.is_empty()
                                    && let Some(spec_ty) = self
                                        .find_unique_concrete_trait_target_with_args(
                                            opt_gid,
                                            btid,
                                            &resolved_targs,
                                        )
                                {
                                    return Some(spec_ty);
                                }
                            }
                        }
                        None
                    })
                    .or_else(|| self.infer_some_option_from_trait_bound(a, pte, decl, tpl_mod));
                let eff_ret_exp = decl.ret.as_ref().and_then(|rt| {
                    if let Some(exp) = expected {
                        return Some((rt, exp));
                    }
                    if try_ok_is_nested_result_closure {
                        return None;
                    }
                    let ok_ty = self.try_ok_hint?;
                    if let TypeExprKind::Path { segs, args } = &rt.kind
                        && matches!(segs.last().map(String::as_str), Some("Result" | "Option"))
                        && let Some(GenericArg::Type(ok_te)) = args.first()
                    {
                        return Some((ok_te, ok_ty));
                    }
                    None
                });
                if (decl.name == "or_else"
                    || (matches!(decl.name.as_str(), "ok_or" | "ok_or_else")
                        && (is_bare_none_path(a)
                            || matches!(
                                &a.kind,
                                ExprKind::Closure { params, ret: None, body, .. }
                                    if params.is_empty() && is_bare_none_path(body)
                            ))))
                    && expected.is_none()
                    && let Some(err_ty) = self.try_err_hint
                    && let Some(rt) = &decl.ret
                    && let TypeExprKind::Path { segs, args } = &rt.kind
                    && segs.last().map(String::as_str) == Some("Result")
                    && args.len() == 2
                    && let GenericArg::Type(err_te) = &args[1]
                {
                    self.sema.unify_type_expr(
                        err_te,
                        err_ty,
                        &decl.generics,
                        &mut inf_types,
                        &mut inf_consts,
                        tpl_mod,
                        self_ty,
                    );
                    if exp_hint.is_none() {
                        exp_hint = self.try_resolve_under(
                            pte,
                            tpl_mod,
                            self_ty,
                            eff_impl_subst,
                            &inf_types,
                            &inf_consts,
                        );
                    }
                }
                // Infer unbound const generic array length `N` for closure params like
                // `fn write_with<const N: usize>(&mut self, f: impl FnOnce(&mut [u8; N]) -> usize)`
                // when the closure body assigns `*dest = rhs` with a concrete array `rhs: [T; K]`.
                if let ExprKind::Closure {
                    params: cparams,
                    body: cbody,
                    ..
                } = &a.kind
                    && decl
                        .generics
                        .iter()
                        .any(|gp| matches!(gp, GenericParam::Const { name, .. } if !inf_consts.contains_key(name)))
                {
                    let fb_opt = match &pte.kind {
                        TypeExprKind::ImplFn(fb) => Some(fb.clone()),
                        TypeExprKind::Path { segs, args: pa }
                            if segs.len() == 1 && pa.is_empty() =>
                        {
                            decl.generics.iter().find_map(|gp| match gp {
                                GenericParam::Type {
                                    name,
                                    fn_bound: Some(fb),
                                    ..
                                } if name == &segs[0] => Some(fb.clone()),
                                _ => None,
                            })
                        }
                        _ => None,
                    };
                    if let Some(fb) = fb_opt
                        && fb.params.len() == cparams.len()
                    {
                        for (cp, fbp) in cparams.iter().zip(fb.params.iter()) {
                            let PatKind::Ident { name: cp_name, .. } = &cp.pat.kind else {
                                continue;
                            };
                            let inner_p = match &fbp.kind {
                                TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                                _ => fbp,
                            };
                            let TypeExprKind::Array(_, len_e) = &inner_p.kind else {
                                continue;
                            };
                            let ExprKind::Path {
                                segs: lsegs,
                                parent_ty_args: lpta,
                                ty_args: lta,
                            } = &len_e.kind
                            else {
                                continue;
                            };
                            if lsegs.len() != 1
                                || !lpta.is_empty()
                                || !lta.is_empty()
                                || inf_consts.contains_key(&lsegs[0])
                            {
                                continue;
                            }
                            let const_name = &lsegs[0];
                            if !decl.generics.iter().any(|gp| {
                                matches!(gp, GenericParam::Const { name, .. } if name == const_name)
                            }) {
                                continue;
                            }
                            fn find_deref_assign_rhs<'b>(e: &'b Expr, pname: &str) -> Option<&'b Expr> {
                                match &e.kind {
                                    ExprKind::Assign { lhs, rhs } => {
                                        if let ExprKind::Unary {
                                            op: UnaryOp::Deref,
                                            expr: inner,
                                        } = &lhs.kind
                                            && super::ast_util::is_var_path(inner, pname)
                                        {
                                            return Some(rhs);
                                        }
                                        None
                                    }
                                    ExprKind::Block { block, .. } => {
                                        for st in &block.stmts {
                                            if let StmtKind::Expr { expr, .. } = &st.kind
                                                && let Some(r) = find_deref_assign_rhs(expr, pname)
                                            {
                                                return Some(r);
                                            }
                                        }
                                        block
                                            .tail
                                            .as_deref()
                                            .and_then(|t| find_deref_assign_rhs(t, pname))
                                    }
                                    _ => None,
                                }
                            }
                            if let Some(rhs_e) = find_deref_assign_rhs(cbody, cp_name)
                                && let Some(rhs_ty) = self.quick_infer_expr_ty(rhs_e)
                                && let TypeKind::Array { len, .. } = *self.sema.types.get(rhs_ty)
                            {
                                inf_consts.insert(const_name.clone(), (len as i128, TY_USIZE));
                            }
                        }
                    }
                }
                // Unify any explicitly-typed closure parameters (e.g.
                // `dap_callback(jobs, req, |editor, _comp, _resp: ()| ...)` or
                // `window.on_mouse_event({ let x = x.clone(); move |_: &MouseDownEvent, ...| })`)
                // and concrete closure return bodies (e.g. `cx.new(|cx| MyView { ... })`)
                // before resolving `csig`.
                if let ExprKind::Closure {
                    params: cparams,
                    body: cbody,
                    ..
                } = &peel_closure_arg(a).kind
                {
                    let unwrapped_pte = match &pte.kind {
                        TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                        _ => pte,
                    };
                    let fb_sig_opt: Option<(Vec<TypeExpr>, Option<TypeExpr>, usize)> =
                        match &unwrapped_pte.kind {
                            TypeExprKind::ImplFn(fb) => {
                                Some((fb.params.clone(), fb.ret.as_deref().cloned(), tpl_mod))
                            }
                            TypeExprKind::FnPtr { params: fps, ret, .. } => {
                                Some((fps.clone(), ret.as_deref().cloned(), tpl_mod))
                            }
                            TypeExprKind::Path { segs, args: pa }
                                if segs.len() == 1 && pa.is_empty() =>
                            {
                                decl.generics
                                    .iter()
                                    .find_map(|g| match g {
                                        GenericParam::Type {
                                            name,
                                            fn_bound: Some(fb),
                                            ..
                                        } if name == &segs[0] => Some((
                                            fb.params.clone(),
                                            fb.ret.as_deref().cloned(),
                                            tpl_mod,
                                        )),
                                        _ => None,
                                    })
                                    .or_else(|| {
                                        decl.where_trait_bounds.iter().find_map(|(lhs, tp, ta)| {
                                            if tp.len() == 1
                                                && tp[0] == "__fn_bound"
                                                && matches!(
                                                    &lhs.kind,
                                                    TypeExprKind::Path { segs: ls, args: la }
                                                        if ls.len() == 1 && la.is_empty() && ls[0] == segs[0]
                                                )
                                                && let Some(GenericArg::Type(TypeExpr {
                                                    kind: TypeExprKind::ImplFn(fb),
                                                    ..
                                                })) = ta.first()
                                            {
                                                Some((
                                                    fb.params.clone(),
                                                    fb.ret.as_deref().cloned(),
                                                    tpl_mod,
                                                ))
                                            } else {
                                                None
                                            }
                                        })
                                    })
                            }
                            _ => None,
                        };
                    if let Some((fb_params, fb_ret_opt, fb_mod)) = fb_sig_opt
                        && fb_params.len() == cparams.len()
                    {
                        for (cp, fbp) in cparams.iter().zip(fb_params.iter()) {
                            if let Some(c_te) = &cp.ty
                                && !type_expr_has_infer(c_te)
                                && let Ok(cty) =
                                    self.sema.resolve_type(c_te, self.mod_id, self.self_ty)
                            {
                                self.sema.unify_type_expr(
                                    fbp,
                                    cty,
                                    &decl.generics,
                                    &mut inf_types,
                                    &mut inf_consts,
                                    fb_mod,
                                    self_ty,
                                );
                            }
                        }
                        let any_param_unresolved = fb_params.iter().any(|fbp| {
                            self.try_resolve_under(
                                fbp,
                                fb_mod,
                                self_ty,
                                eff_impl_subst,
                                &inf_types,
                                &inf_consts,
                            )
                            .is_none()
                        });
                        if any_param_unresolved
                            && let Some(ref fb_ret_te) = fb_ret_opt
                            && let Some(body_ty) = self.quick_infer_expr_ty(cbody)
                            && !self.sema.types.is_unsized(body_ty)
                        {
                            self.sema.unify_type_expr(
                                fb_ret_te,
                                body_ty,
                                &decl.generics,
                                &mut inf_types,
                                &mut inf_consts,
                                fb_mod,
                                self_ty,
                            );
                        }
                    }
                }
                let borrow_closure_hint_b =
                    |this: &mut Self,
                     target_te: &TypeExpr|
                     -> Option<(Vec<TypeId>, Option<TypeId>)> {
                        let mut borrow_inf_t = inf_types.clone();
                        let mut added = false;
                        for (blhs, btp, bta) in &decl.where_trait_bounds {
                            if btp.last().map(String::as_str) == Some("Borrow")
                                && bta.len() == 1
                                && let GenericArg::Type(TypeExpr {
                                    kind: TypeExprKind::Path { segs: rs, args: ra },
                                    ..
                                }) = &bta[0]
                                && rs.len() == 1
                                && ra.is_empty()
                                && !borrow_inf_t.contains_key(&rs[0])
                                && let Some(lty) = this.try_resolve_under(
                                    blhs,
                                    tpl_mod,
                                    self_ty,
                                    eff_impl_subst,
                                    &inf_types,
                                    &inf_consts,
                                )
                            {
                                borrow_inf_t.insert(rs[0].clone(), lty);
                                added = true;
                            }
                        }
                        if !added {
                            return None;
                        }
                        this.closure_hint_for_param(
                            target_te,
                            &decl.generics,
                            tpl_mod,
                            self_ty,
                            eff_impl_subst,
                            &borrow_inf_t,
                            &inf_consts,
                            eff_ret_exp,
                        )
                    };
                let mut csig = {
                    let base = self.closure_hint_for_param(
                        pte,
                        &decl.generics,
                        tpl_mod,
                        self_ty,
                        eff_impl_subst,
                        &inf_types,
                        &inf_consts,
                        eff_ret_exp,
                    );
                    if base.as_ref().is_none_or(|(ps, _)| ps.is_empty()) {
                        borrow_closure_hint_b(self, pte)
                            .filter(|(ps, _)| !ps.is_empty())
                            .or(base)
                    } else {
                        base
                    }
                }
                .or_else(|| {
                    let unwrapped = match &pte.kind {
                        TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                        _ => pte,
                    };
                    let TypeExprKind::Path { segs, args } = &unwrapped.kind else {
                        return None;
                    };
                    if segs.len() != 1 || !args.is_empty() {
                        return None;
                    }
                    let impl_fn_te = decl.where_trait_bounds.iter().find_map(|(lhs, tp, ta)| {
                        if tp.len() == 1
                            && tp[0] == "__fn_bound"
                            && matches!(
                                &lhs.kind,
                                TypeExprKind::Path { segs: lsegs, args: largs }
                                    if lsegs.len() == 1 && largs.is_empty() && lsegs[0] == segs[0]
                            )
                            && let Some(GenericArg::Type(fte)) = ta.first()
                        {
                            Some(fte)
                        } else {
                            None
                        }
                    })?;
                    self.closure_hint_for_param(
                        impl_fn_te,
                        &decl.generics,
                        tpl_mod,
                        self_ty,
                        eff_impl_subst,
                        &inf_types,
                        &inf_consts,
                        eff_ret_exp,
                    )
                    .or_else(|| borrow_closure_hint_b(self, impl_fn_te))
                })
                .or_else(|| {
                    let unwrapped = match &pte.kind {
                        TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                        _ => pte,
                    };
                    let TypeExprKind::Path { segs, args } = &unwrapped.kind else {
                        return None;
                    };
                    if segs.len() != 1 || !args.is_empty() {
                        return None;
                    }
                    for gp in &decl.generics {
                        if let GenericParam::Type {
                            name, assoc_bounds, ..
                        } = gp
                            && name == &segs[0]
                        {
                            for (_, _, ate) in assoc_bounds {
                                if let Some(resolved_at) = self.try_resolve_under(
                                    ate,
                                    tpl_mod,
                                    self_ty,
                                    eff_impl_subst,
                                    &inf_types,
                                    &inf_consts,
                                ) && let TypeKind::DynTrait(dt) =
                                    self.sema.types.get(resolved_at).clone()
                                    && let Some((ps, ret)) = dt.fn_sig
                                {
                                    return Some((ps, Some(ret)));
                                }
                            }
                        }
                    }
                    for (lhs, _, _, ate) in &decl.where_assoc_bounds {
                        if matches!(
                            &lhs.kind,
                            TypeExprKind::Path { segs: lsegs, args: largs }
                                if lsegs.len() == 1 && largs.is_empty() && lsegs[0] == segs[0]
                        ) && let Some(resolved_at) = self.try_resolve_under(
                            ate,
                            tpl_mod,
                            self_ty,
                            eff_impl_subst,
                            &inf_types,
                            &inf_consts,
                        ) && let TypeKind::DynTrait(dt) =
                            self.sema.types.get(resolved_at).clone()
                            && let Some((ps, ret)) = dt.fn_sig
                        {
                            return Some((ps, Some(ret)));
                        }
                    }
                    None
                });
                if csig
                    .as_ref()
                    .is_none_or(|(ps, r)| ps.is_empty() && r.is_none())
                {
                    let erased_gat_hint: Option<(Vec<TypeId>, Option<TypeId>)> = (|| {
                        // Erased-GAT callable fallback (e.g. `nom::Check::map((), Some)` and
                        // `nom::Check::bind(|| None)` where `Check::Output<T> = ()` erases `T`).
                        let is_bare_enum_variant = matches!(
                            &a.kind,
                            ExprKind::Path { segs, parent_ty_args, ty_args }
                                if parent_ty_args.is_empty()
                                    && ty_args.is_empty()
                                    && self
                                        .sema
                                        .resolve_generic_enum_variant_path(segs, self.mod_id)
                                        .is_some()
                        );
                        let is_zero_arg_none_closure = matches!(
                            &a.kind,
                            ExprKind::Closure { params, ret: None, body, .. }
                                if params.is_empty() && is_bare_none_path(body)
                        );
                        if !is_bare_enum_variant && !is_zero_arg_none_closure {
                            return None;
                        }
                        let unwrapped = match &pte.kind {
                            TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                            _ => pte,
                        };
                        let fb = match &unwrapped.kind {
                            TypeExprKind::ImplFn(fb) => Some(fb),
                            TypeExprKind::Path { segs, args }
                                if segs.len() == 1 && args.is_empty() =>
                            {
                                decl.generics.iter().find_map(|gp| match gp {
                                    GenericParam::Type {
                                        name,
                                        fn_bound: Some(fb),
                                        ..
                                    } if name == &segs[0] => Some(fb),
                                    _ => None,
                                })
                            }
                            _ => None,
                        }?;
                        if is_zero_arg_none_closure {
                            if !fb.params.is_empty() {
                                return None;
                            }
                            let TypeExprKind::Path {
                                segs: r_segs,
                                args: r_args,
                            } = &fb.ret.as_deref()?.kind
                            else {
                                return None;
                            };
                            if r_segs.len() != 1
                                || !r_args.is_empty()
                                || inf_types.contains_key(&r_segs[0])
                            {
                                return None;
                            }
                            let ret_is_erased_unit_gat = decl.ret.as_ref().is_some_and(|dr| {
                                let mentions_t = match &dr.kind {
                                    TypeExprKind::Path { args: pa, .. }
                                    | TypeExprKind::Qualified { args: pa, .. } => {
                                        pa.iter().any(|ga| {
                                            matches!(
                                                ga,
                                                GenericArg::Type(t)
                                                    if super::ast_util::type_expr_mentions_ident_directly(
                                                        t,
                                                        &r_segs[0],
                                                    )
                                            )
                                        })
                                    }
                                    _ => false,
                                };
                                if !mentions_t {
                                    return false;
                                }
                                let mut probe = inf_types.clone();
                                probe.insert(r_segs[0].clone(), TY_UNIT);
                                self.try_resolve_under(
                                    dr,
                                    tpl_mod,
                                    self_ty,
                                    eff_impl_subst,
                                    &probe,
                                    &inf_consts,
                                ) == Some(TY_UNIT)
                            });
                            if ret_is_erased_unit_gat
                                && let Some(opt_gid) = self.sema.core_option_gid()
                                && let Ok(opt_unit) = self.sema.instantiate_generic_type_mono(
                                    opt_gid,
                                    vec![MonoArg::Type(TY_UNIT)],
                                    a.span,
                                )
                            {
                                return Some((Vec::new(), Some(opt_unit)));
                            }
                            return None;
                        }
                        if fb.params.len() != 1 {
                            return None;
                        }
                        let TypeExprKind::Path {
                            segs: p0_segs,
                            args: p0_args,
                        } = &fb.params[0].kind
                        else {
                            return None;
                        };
                        if p0_segs.len() != 1
                            || !p0_args.is_empty()
                            || inf_types.contains_key(&p0_segs[0])
                        {
                            return None;
                        }
                        let erased_unit_arg = checked_args.iter().enumerate().any(|(j, ca)| {
                            j != i
                                && ca.as_ref().is_some_and(|h| h.ty == TY_UNIT)
                                && (super::ast_util::type_expr_mentions_ident_directly(
                                    &param_tes[j],
                                    &p0_segs[0],
                                ) || match &param_tes[j].kind {
                                    TypeExprKind::Path { args: pa, .. }
                                    | TypeExprKind::Qualified { args: pa, .. } => pa.iter().any(|ga| {
                                        matches!(
                                            ga,
                                            GenericArg::Type(t)
                                                if super::ast_util::type_expr_mentions_ident_directly(
                                                    t,
                                                    &p0_segs[0],
                                                )
                                        )
                                    }),
                                    _ => false,
                                })
                        });
                        erased_unit_arg.then(|| (vec![TY_UNIT], None))
                    })(
                    );
                    if erased_gat_hint.is_some() {
                        csig = erased_gat_hint;
                    }
                }
                let csig = if decl.name == "query_map"
                    && let Some((ref ps, None)) = csig
                    && let Some(it) = self.expected_closure_iter_item
                {
                    Some((ps.clone(), Some(it)))
                } else {
                    csig
                };
                let partial_ret = if csig.as_ref().is_some_and(|(_, r)| r.is_none()) {
                    let unwrapped = match &pte.kind {
                        TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                        _ => pte,
                    };
                    let map_fb_ret = |r: &TypeExpr, pr_sub_opt: &Option<SubstEnv>| {
                        if let Some(ref ep) = self.expected_partial_ty
                            && let TypeExprKind::Path {
                                segs: rsegs,
                                args: rargs,
                            } = &r.kind
                            && rsegs.len() == 1
                            && rargs.is_empty()
                            && let Some(decl_ret) = decl.ret.as_ref()
                            && let TypeExprKind::Path {
                                segs: dsegs,
                                args: dargs,
                            } = &decl_ret.kind
                        {
                            let direct_match = dsegs == rsegs && dargs.is_empty();
                            let opt_res_wrap = matches!(
                                dsegs.last().map(String::as_str),
                                Some("Option" | "Result")
                            ) && matches!(
                                dargs.first(),
                                Some(GenericArg::Type(TypeExpr {
                                    kind: TypeExprKind::Path {
                                        segs: isegs,
                                        args: iargs,
                                    },
                                    ..
                                })) if isegs == rsegs && iargs.is_empty()
                            );
                            if direct_match {
                                ep.clone()
                            } else if opt_res_wrap {
                                if let TypeExprKind::Path {
                                    segs: ep_segs,
                                    args: ep_args,
                                } = &ep.1.kind
                                    && matches!(
                                        ep_segs.last().map(String::as_str),
                                        Some("Option" | "Result")
                                    )
                                    && let Some(GenericArg::Type(ep_inner)) = ep_args.first()
                                {
                                    (ep.0, ep_inner.clone(), ep.2.clone())
                                } else {
                                    ep.clone()
                                }
                            } else {
                                (tpl_mod, r.clone(), pr_sub_opt.clone())
                            }
                        } else {
                            (tpl_mod, r.clone(), pr_sub_opt.clone())
                        }
                    };
                    if let TypeExprKind::ImplFn(fb) = &unwrapped.kind {
                        let mut pr_sub = eff_impl_subst.cloned().unwrap_or_default();
                        for (k, &v) in &inf_types {
                            pr_sub.types.insert(k.clone(), v);
                        }
                        for (k, &v) in &inf_consts {
                            pr_sub.consts.insert(k.clone(), v);
                        }
                        let pr_sub_opt = Some(pr_sub);
                        fb.ret.as_deref().map(|r| map_fb_ret(r, &pr_sub_opt))
                    } else if let TypeExprKind::Path { segs, args: pargs } = &unwrapped.kind
                        && segs.len() == 1
                        && pargs.is_empty()
                    {
                        let mut pr_sub = eff_impl_subst.cloned().unwrap_or_default();
                        for (k, &v) in &inf_types {
                            pr_sub.types.insert(k.clone(), v);
                        }
                        for (k, &v) in &inf_consts {
                            pr_sub.consts.insert(k.clone(), v);
                        }
                        let pr_sub_opt = Some(pr_sub);
                        let direct = decl.generics.iter().find_map(|g| match g {
                            GenericParam::Type {
                                name,
                                fn_bound: Some(fb),
                                ..
                            } if name == &segs[0] => {
                                fb.ret.as_deref().map(|r| map_fb_ret(r, &pr_sub_opt))
                            }
                            _ => None,
                        });
                        direct.or_else(|| {
                            let tbounds: Vec<Vec<String>> = decl
                                .generics
                                .iter()
                                .find_map(|g| match g {
                                    GenericParam::Type {
                                        name, trait_bounds, ..
                                    } if name == &segs[0] => Some(trait_bounds.clone()),
                                    _ => None,
                                })
                                .unwrap_or_default();
                            self.sema.sync_trait_impl_index();
                            for tb in &tbounds {
                                let Some(req_tid) = self.sema.resolve_trait_path(tb, tpl_mod)
                                else {
                                    continue;
                                };
                                let Some(idxs) =
                                    self.sema.trait_fn_bound_blanket_impls.get(&req_tid)
                                else {
                                    continue;
                                };
                                for &idx in idxs {
                                    let ti = &self.sema.trait_impls[idx];
                                    let imp_mod = ti.mod_id;
                                    let imp_target = &ti.block.target;
                                    let TypeExprKind::Path {
                                        segs: tsegs,
                                        args: targs,
                                    } = &imp_target.kind
                                    else {
                                        continue;
                                    };
                                    if tsegs.len() != 1 || !targs.is_empty() {
                                        continue;
                                    }
                                    let bname = &tsegs[0];
                                    if let Some(r) =
                                        ti.block.generics.iter().find_map(|g| match g {
                                            GenericParam::Type {
                                                name,
                                                fn_bound: Some(fb),
                                                ..
                                            } if name == bname => fb.ret.as_deref().cloned(),
                                            _ => None,
                                        })
                                    {
                                        return Some((imp_mod, r, pr_sub_opt.clone()));
                                    }
                                }
                            }
                            None
                        })
                    } else {
                        None
                    }
                } else {
                    None
                };
                if exp_hint.is_none() && !decl.where_trait_bounds.is_empty() {
                    let (t_param_name, is_ref_param) = match &pte.kind {
                        TypeExprKind::Ref {
                            mutable: false,
                            inner,
                        } => match &inner.kind {
                            TypeExprKind::Path { segs, args }
                                if segs.len() == 1 && args.is_empty() =>
                            {
                                (Some(segs[0].as_str()), true)
                            }
                            _ => (None, false),
                        },
                        TypeExprKind::Path { segs, args } if segs.len() == 1 && args.is_empty() => {
                            (Some(segs[0].as_str()), false)
                        }
                        _ => (None, false),
                    };
                    let arg_is_untyped_int = if is_ref_param {
                        matches!(
                            &a.kind,
                            ExprKind::Unary {
                                op: UnaryOp::AddrOf,
                                expr: inner
                            } if is_untyped_int_expr(inner)
                        )
                    } else {
                        is_untyped_int_expr(a)
                    };
                    if let Some(tname) = t_param_name
                        && arg_is_untyped_int
                    {
                        for (lhs_te, tpath, targs) in &decl.where_trait_bounds {
                            if tpath.last().map(String::as_str) == Some("PartialEq")
                                && targs.len() == 1
                                && matches!(
                                    &targs[0],
                                    GenericArg::Type(TypeExpr {
                                        kind: TypeExprKind::Path { segs, args },
                                        ..
                                    }) if segs.len() == 1 && args.is_empty() && segs[0] == tname
                                )
                                && let Some(lhs_ty) = self.try_resolve_under(
                                    lhs_te,
                                    tpl_mod,
                                    self_ty,
                                    eff_impl_subst,
                                    &inf_types,
                                    &inf_consts,
                                )
                                && self.sema.types.is_numeric(lhs_ty)
                            {
                                exp_hint = Some(if is_ref_param {
                                    self.sema.types.intern_ref(false, lhs_ty)
                                } else {
                                    lhs_ty
                                });
                                break;
                            }
                        }
                    }
                }
                if exp_hint.is_none() {
                    exp_hint = self.infer_empty_vec_from_into_iter_bound(
                        a,
                        pte,
                        &decl.generics,
                        &decl.where_assoc_bounds,
                        tpl_mod,
                        self_ty,
                        eff_impl_subst,
                        &inf_types,
                        &inf_consts,
                    );
                }
                let saved = self.expected_closure_sig.take();
                let saved_pr = self.expected_closure_partial_ret.take();
                let saved_ep = self.expected_partial_ty.take();
                let saved_prok = self.provisional_result_ok;
                let saved_prer = self.provisional_result_err;
                let saved_rfo = self.arg_future_output.take();
                let mut set_arg_rfo_b = false;
                if saved_rfo.is_some()
                    && args.len() == 1
                    && matches!(decl.name.as_str(), "pin" | "new" | "new_unchecked")
                    && matches!(a.kind, ExprKind::Async { .. })
                {
                    self.arg_future_output = saved_rfo;
                    set_arg_rfo_b = true;
                }
                if exp_hint.is_none()
                    && let TypeExprKind::Path {
                        segs: psegs,
                        args: pargs,
                    } = &pte.kind
                    && psegs.len() == 1
                    && pargs.is_empty()
                    && let Some(GenericParam::Type {
                        assoc_bounds,
                        fn_bound,
                        ..
                    }) = decl.generics.iter().find(
                        |gp| matches!(gp, GenericParam::Type { name, .. } if name == &psegs[0]),
                    )
                {
                    for (tpath, aname, ate) in assoc_bounds {
                        if tpath.last().map(String::as_str) == Some("Future")
                            && aname == "Output"
                            && let Some(out_ty) = self.try_resolve_under(
                                ate,
                                tpl_mod,
                                self_ty,
                                eff_impl_subst,
                                &inf_types,
                                &inf_consts,
                            )
                        {
                            self.arg_future_output = Some(out_ty);
                            set_arg_rfo_b = true;
                            break;
                        }
                    }
                    if !set_arg_rfo_b
                        && let Some(fb) = fn_bound
                        && let Some(TypeExpr {
                            kind:
                                TypeExprKind::Path {
                                    segs: rsegs,
                                    args: rargs,
                                },
                            ..
                        }) = fb.ret.as_deref()
                        && rsegs.len() == 1
                        && rargs.is_empty()
                        && let Some(GenericParam::Type {
                            assoc_bounds: fut_abs,
                            ..
                        }) = decl.generics.iter().find(
                            |gp| matches!(gp, GenericParam::Type { name, .. } if name == &rsegs[0]),
                        )
                    {
                        for (tpath, aname, ate) in fut_abs {
                            if tpath.last().map(String::as_str) == Some("Future")
                                && aname == "Output"
                                && let Some(out_ty) = self.try_resolve_under(
                                    ate,
                                    tpl_mod,
                                    self_ty,
                                    eff_impl_subst,
                                    &inf_types,
                                    &inf_consts,
                                )
                            {
                                self.arg_future_output = Some(out_ty);
                                set_arg_rfo_b = true;
                                break;
                            }
                        }
                    }
                    if !set_arg_rfo_b
                        && let Some(fb) = fn_bound
                        && let Some(TypeExpr {
                            kind:
                                TypeExprKind::Path {
                                    segs: rsegs,
                                    args: rargs,
                                },
                            ..
                        }) = fb.ret.as_deref()
                        && rsegs.len() == 1
                        && rargs.is_empty()
                        && decl.generics.iter().any(|gp| {
                            matches!(
                                gp,
                                GenericParam::Type {
                                    name,
                                    trait_bounds,
                                    assoc_bounds,
                                    ..
                                } if name == &rsegs[0]
                                    && ((assoc_bounds.is_empty()
                                        && trait_bounds.iter().any(|tb| {
                                            matches!(
                                                tb.last().map(String::as_str),
                                                Some("Future" | "TryFuture")
                                            )
                                        }))
                                        || (!assoc_bounds.is_empty()
                                            && assoc_bounds.iter().all(|(tp, an, _)| {
                                                tp.last().map(String::as_str) == Some("TryFuture")
                                                    && an == "Error"
                                            })))
                            )
                        })
                        && let Some(TypeExpr {
                            kind: TypeExprKind::Path { args: ret_args, .. },
                            ..
                        }) = &decl.ret
                        && ret_args.iter().any(|ga| {
                            matches!(
                                ga,
                                GenericArg::Type(TypeExpr {
                                    kind: TypeExprKind::Path { segs, args },
                                    ..
                                }) if segs.len() == 1 && args.is_empty() && segs[0] == rsegs[0]
                            )
                        })
                        && let Some(exp_fut_out) = outer_rfo
                            .or_else(|| {
                                let exp_ty = expected?;
                                let fut_tid = self.sema.core_future_trait_id()?;
                                self.sema
                                    .resolve_assoc_type(exp_ty, Some(fut_tid), "Output")
                            })
                            .or(self.rpit_future_output)
                        && exp_fut_out != TY_UNIT
                    {
                        self.arg_future_output = Some(exp_fut_out);
                        set_arg_rfo_b = true;
                    }
                    if !set_arg_rfo_b
                        && let Some(exp_ty) = expected
                        && let Some(ret_te) = &decl.ret
                        && {
                            let p_name = &psegs[0];
                            matches!(
                                &ret_te.kind,
                                TypeExprKind::Path { segs: os, args: oa }
                                    if os.len() == 2 && oa.is_empty() && &os[0] == p_name && os[1] == "Output"
                            ) || matches!(
                                &ret_te.kind,
                                TypeExprKind::Qualified { self_ty: qst, assoc, .. }
                                    if assoc == "Output"
                                        && matches!(&qst.kind, TypeExprKind::Path { segs: bs, args: ba } if bs.len() == 1 && ba.is_empty() && &bs[0] == p_name)
                            )
                        }
                    {
                        self.arg_future_output = Some(exp_ty);
                    }
                    if let Some(fb) = fn_bound
                        && let Some(ret_te) = fb.ret.as_deref()
                        && let TypeExprKind::Path {
                            segs: rsegs,
                            args: rargs,
                        } = &ret_te.kind
                    {
                        if fb.is_async {
                            self.provisional_result_ok = None;
                        }
                        if rsegs.last().map(String::as_str) == Some("Result") && rargs.len() == 2 {
                            if let GenericArg::Type(ok_te) = &rargs[0]
                                && let Some(ok_ty) = self.try_resolve_under(
                                    ok_te,
                                    tpl_mod,
                                    self_ty,
                                    eff_impl_subst,
                                    &inf_types,
                                    &inf_consts,
                                )
                            {
                                self.provisional_result_ok = Some(ok_ty);
                            }
                            if let GenericArg::Type(err_te) = &rargs[1]
                                && let Some(err_ty) = self.try_resolve_under(
                                    err_te,
                                    tpl_mod,
                                    self_ty,
                                    eff_impl_subst,
                                    &inf_types,
                                    &inf_consts,
                                )
                            {
                                self.provisional_result_err = Some(err_ty);
                            }
                        } else if rargs.len() == 1
                            && let Some(agid) = self.sema.resolve_generic_type_path(rsegs, tpl_mod)
                            && let crate::rust::sema::generics::GenericTypeKind::Alias(aliased) =
                                self.sema.generic_types[agid.0 as usize].kind.clone()
                            && let alias_mod = self.sema.generic_types[agid.0 as usize].mod_id
                            && let alias_gens =
                                self.sema.generic_types[agid.0 as usize].generics.clone()
                            && let TypeExprKind::Path {
                                segs: asegs,
                                args: aargs,
                            } = &aliased.kind
                            && asegs.last().map(String::as_str) == Some("Result")
                            && aargs.len() == 2
                            && let GenericArg::Type(err_te) = &aargs[1]
                        {
                            let resolved_err = self
                                .sema
                                .resolve_type(err_te, alias_mod, None)
                                .ok()
                                .or_else(|| {
                                    if let TypeExprKind::Path { segs: es, args: ea } = &err_te.kind
                                        && es.len() == 1
                                        && ea.is_empty()
                                        && let Some(GenericParam::Type {
                                            default: Some(def_te),
                                            ..
                                        }) = alias_gens.iter().find(|gp| {
                                            matches!(gp, GenericParam::Type { name, .. } if name == &es[0])
                                        })
                                    {
                                        self.sema.resolve_type(def_te, alias_mod, None).ok()
                                    } else {
                                        None
                                    }
                                });
                            if let Some(err_ty) = resolved_err {
                                self.provisional_result_err = Some(err_ty);
                            }
                        }
                    }
                }
                let ret_is_non_fn_rpit_b = decl
                    .ret
                    .as_ref()
                    .is_some_and(|rt| matches!(&rt.kind, TypeExprKind::ImplTrait { .. }));
                let merged_csig = match (csig, &saved) {
                    (Some((cp, None)), Some((sp, Some(sret))))
                        if !ret_is_non_fn_rpit_b && (sp.is_empty() || cp == *sp) =>
                    {
                        Some((cp, Some(*sret)))
                    }
                    (Some((cp, cret)), Some((sp, sret)))
                        if !ret_is_non_fn_rpit_b
                            && cp.is_empty()
                            && !sp.is_empty()
                            && matches!(
                                &a.kind,
                                ExprKind::Closure { params, .. } if params.len() == sp.len()
                            ) =>
                    {
                        Some((sp.clone(), cret.or(*sret)))
                    }
                    (None, Some((sp, sret)))
                        if !ret_is_non_fn_rpit_b
                            && (sp.is_empty()
                                || matches!(
                                    &a.kind,
                                    ExprKind::Closure { params, .. } if params.len() == sp.len()
                                )) =>
                    {
                        Some((sp.clone(), *sret))
                    }
                    (c, _) => c,
                };
                let merged_csig = if let Some((ref _cp, Some(cret))) = merged_csig
                    && let ExprKind::Closure { body: cbody, .. } = &a.kind
                    && let Some((pgid, pmargs)) = self.sema.mono_type_origin.get(&cret)
                    && Some(*pgid) == self.sema.core_poll_gid()
                    && let Some(MonoArg::Type(inner_t)) = pmargs.first()
                    && self
                        .sema
                        .mono_type_origin
                        .get(inner_t)
                        .is_some_and(|(rg, _)| Some(*rg) == self.sema.core_result_gid())
                    && ({
                        let is_poll_fn_ret = decl.ret.as_ref().is_some_and(|rt| {
                            matches!(
                                &rt.kind,
                                TypeExprKind::Path { segs, .. }
                                    if segs.last().map(String::as_str) == Some("PollFn")
                            )
                        });
                        is_poll_fn_ret || self.arg_future_output.is_some()
                    }) {
                    fn poll_body_needs_ret_hint(e: &Expr) -> bool {
                        fn blk_needs_ret_hint(b: &Block) -> bool {
                            b.stmts.iter().any(|s| match &s.kind {
                                StmtKind::Expr { expr, .. } => poll_body_needs_ret_hint(expr),
                                StmtKind::Let { init, else_blk, .. } => {
                                    init.as_ref().is_some_and(poll_body_needs_ret_hint)
                                        || else_blk.as_ref().is_some_and(blk_needs_ret_hint)
                                }
                                StmtKind::Item(_) => false,
                            }) || b.tail.as_deref().is_some_and(poll_body_needs_ret_hint)
                        }
                        match &e.kind {
                            ExprKind::Block { block, .. } => blk_needs_ret_hint(block),
                            ExprKind::Loop { body, .. }
                            | ExprKind::While { body, .. }
                            | ExprKind::WhileLet { body, .. }
                            | ExprKind::For { body, .. } => blk_needs_ret_hint(body),
                            ExprKind::Return { value: Some(v) } => poll_body_needs_ret_hint(v),
                            ExprKind::MethodCall { method, args, .. }
                                if args.is_empty()
                                    && matches!(method.as_str(), "into" | "try_into") =>
                            {
                                true
                            }
                            ExprKind::If {
                                then_blk,
                                else_expr,
                                ..
                            }
                            | ExprKind::IfLet {
                                then_blk,
                                else_expr,
                                ..
                            } => {
                                blk_needs_ret_hint(then_blk)
                                    || else_expr.as_deref().is_some_and(poll_body_needs_ret_hint)
                            }
                            ExprKind::Match { arms, .. } => {
                                arms.iter().any(|arm| poll_body_needs_ret_hint(&arm.body))
                            }
                            ExprKind::Path { segs, .. } => {
                                segs.last().map(String::as_str) == Some("Pending")
                            }
                            ExprKind::Call { callee, args }
                                if args.len() == 1
                                    && matches!(
                                        &callee.kind,
                                        ExprKind::Path { segs, .. }
                                            if segs.last().map(String::as_str) == Some("Ready")
                                    ) =>
                            {
                                super::expr_needs_inference_hint(&args[0])
                            }
                            _ => false,
                        }
                    }
                    if !poll_body_needs_ret_hint(cbody) {
                        merged_csig.map(|(cp, _)| (cp, None))
                    } else {
                        merged_csig
                    }
                } else {
                    merged_csig
                };
                if exp_hint.is_none()
                    && let TypeExprKind::Path {
                        segs: psegs,
                        args: pargs,
                    } = &pte.kind
                {
                    if psegs.last().map(String::as_str) == Some("Result") && pargs.len() == 2 {
                        if let GenericArg::Type(ok_te) = &pargs[0]
                            && let Some(ok_ty) = self.try_resolve_under(
                                ok_te,
                                tpl_mod,
                                self_ty,
                                eff_impl_subst,
                                &inf_types,
                                &inf_consts,
                            )
                        {
                            self.provisional_result_ok = Some(ok_ty);
                        }
                        if let GenericArg::Type(err_te) = &pargs[1]
                            && let Some(err_ty) = self.try_resolve_under(
                                err_te,
                                tpl_mod,
                                self_ty,
                                eff_impl_subst,
                                &inf_types,
                                &inf_consts,
                            )
                        {
                            self.provisional_result_err = Some(err_ty);
                        }
                    } else if pargs.len() == 1
                        && let Some(agid) = self.sema.resolve_generic_type_path(psegs, tpl_mod)
                        && let crate::rust::sema::generics::GenericTypeKind::Alias(aliased) =
                            self.sema.generic_types[agid.0 as usize].kind.clone()
                        && let alias_mod = self.sema.generic_types[agid.0 as usize].mod_id
                        && let alias_gens =
                            self.sema.generic_types[agid.0 as usize].generics.clone()
                        && let TypeExprKind::Path {
                            segs: asegs,
                            args: aargs,
                        } = &aliased.kind
                        && asegs.last().map(String::as_str) == Some("Result")
                        && aargs.len() == 2
                        && let GenericArg::Type(err_te) = &aargs[1]
                    {
                        let resolved_err = self
                            .sema
                            .resolve_type(err_te, alias_mod, None)
                            .ok()
                            .or_else(|| {
                                if let TypeExprKind::Path { segs: es, args: ea } = &err_te.kind
                                    && es.len() == 1
                                    && ea.is_empty()
                                    && let Some(GenericParam::Type {
                                        default: Some(def_te),
                                        ..
                                    }) = alias_gens.iter().find(|gp| {
                                        matches!(gp, GenericParam::Type { name, .. } if name == &es[0])
                                    })
                                {
                                    self.sema.resolve_type(def_te, alias_mod, None).ok()
                                } else {
                                    None
                                }
                            });
                        if let Some(err_ty) = resolved_err {
                            self.provisional_result_err = Some(err_ty);
                        }
                    }
                }
                let (arg_inner_csig_b, arg_inner_err_b) = self.inner_closure_hint_for_param(
                    pte,
                    &decl.generics,
                    &decl.where_trait_bounds,
                    tpl_mod,
                    self_ty,
                    eff_impl_subst,
                    &inf_types,
                    &inf_consts,
                );
                let saved_rpit_inner_b =
                    arg_inner_csig_b.map(|ics| self.rpit_inner_fn_sig.replace(ics));
                if self.provisional_result_err.is_none()
                    && let Some(err_ty) = arg_inner_err_b
                {
                    self.provisional_result_err = Some(err_ty);
                }
                let merged_csig = merged_csig.or_else(|| {
                    let TypeExprKind::Path {
                        segs: psegs,
                        args: pargs,
                    } = &pte.kind
                    else {
                        return None;
                    };
                    if psegs.len() != 1 || !pargs.is_empty() {
                        return None;
                    }
                    let pname = &psegs[0];
                    let tok_te = decl
                        .generics
                        .iter()
                        .find_map(|gp| match gp {
                            GenericParam::Type {
                                name,
                                trait_bound_args,
                                ..
                            } if name == pname => trait_bound_args.iter().find_map(|(bp, ba)| {
                                (bp.last().map(String::as_str) == Some("ContainsToken"))
                                    .then(|| match ba.first() {
                                        Some(GenericArg::Type(t)) => Some(t.clone()),
                                        _ => None,
                                    })
                                    .flatten()
                            }),
                            _ => None,
                        })
                        .or_else(|| {
                            decl.where_trait_bounds.iter().find_map(|(lhs, bp, ba)| {
                                (bp.last().map(String::as_str) == Some("ContainsToken")
                                    && matches!(
                                        &lhs.kind,
                                        TypeExprKind::Path { segs, args }
                                            if segs.len() == 1 && args.is_empty() && &segs[0] == pname
                                    ))
                                .then(|| match ba.first() {
                                    Some(GenericArg::Type(t)) => Some(t.clone()),
                                    _ => None,
                                })
                                .flatten()
                            })
                        })?;
                    let tok_ty = self
                        .try_resolve_under(
                            &tok_te,
                            tpl_mod,
                            self_ty,
                            eff_impl_subst,
                            &inf_types,
                            &inf_consts,
                        )
                        .or_else(|| {
                            let (nom_i, _) = self.nom_parser_ie?;
                            self.sema.resolve_assoc_type(nom_i, None, "Token")
                        })?;
                    Some((vec![tok_ty], Some(TY_BOOL)))
                });
                let merged_csig = if (self.nom_parser_ie.is_some()
                    || (decl.name == "map" && self_ty.is_none()))
                    && !matches!(
                        decl.name.as_str(),
                        "repeat" | "separated" | "separated0" | "separated1" | "repeat_till"
                    )
                    && let Some(ok_t) = self.try_ok_hint
                {
                    if decl.name == "map"
                        && let Some((ps, None)) = merged_csig
                    {
                        Some((ps, Some(ok_t)))
                    } else if merged_csig.as_ref().is_none_or(|(_, r)| r.is_none())
                        && let Some((nom_i, nom_e)) = self.nom_parser_ie
                        && let TypeExprKind::Path {
                            segs: psegs,
                            args: pargs,
                        } = &pte.kind
                        && psegs.len() == 1
                        && pargs.is_empty()
                        && (decl.generics.iter().any(|gp| {
                            matches!(
                                gp,
                                GenericParam::Type { name, trait_bound_args, .. }
                                    if name == &psegs[0]
                                        && trait_bound_args.iter().any(|(bp, _)| {
                                            let last = bp.last().map(String::as_str);
                                            matches!(last, Some("Parser" | "ModalParser"))
                                                && (last == Some("ModalParser")
                                                    || self
                                                        .sema
                                                        .resolve_trait_path(bp, tpl_mod)
                                                        .is_some_and(|tid| {
                                                            self.sema.traits[tid.0 as usize]
                                                                .decl
                                                                .items
                                                                .iter()
                                                                .any(|it| {
                                                                    matches!(
                                                                        it,
                                                                        TraitItem::Fn(fd)
                                                                            if fd.name == "parse_next"
                                                                    )
                                                                })
                                                        }))
                                        })
                            )
                        }) || decl.where_trait_bounds.iter().any(|(lhs, bp, _)| {
                            let last = bp.last().map(String::as_str);
                            matches!(last, Some("Parser" | "ModalParser"))
                                && (last == Some("ModalParser")
                                    || self
                                        .sema
                                        .resolve_trait_path(bp, tpl_mod)
                                        .is_some_and(|tid| {
                                            self.sema.traits[tid.0 as usize]
                                                .decl
                                                .items
                                                .iter()
                                                .any(|it| {
                                                    matches!(
                                                        it,
                                                        TraitItem::Fn(fd)
                                                            if fd.name == "parse_next"
                                                    )
                                                })
                                        }))
                                && matches!(
                                    &lhs.kind,
                                    TypeExprKind::Path { segs, args }
                                        if segs.len() == 1 && args.is_empty() && segs[0] == psegs[0]
                                )
                        }))
                        && let Some(rgid) = self.sema.core_result_gid()
                        && let Ok(res_ty) = self.sema.instantiate_generic_type_mono(
                            rgid,
                            vec![MonoArg::Type(ok_t), MonoArg::Type(nom_e)],
                            span,
                        )
                    {
                        let mut_i = self.sema.types.intern_ref(true, nom_i);
                        Some((vec![mut_i], Some(res_ty)))
                    } else {
                        merged_csig
                    }
                } else {
                    merged_csig
                };
                self.expected_closure_sig = merged_csig;
                let partial_ret_is_bare_unbound = partial_ret.as_ref().is_some_and(|(_, te, _)| {
                    matches!(
                        &te.kind,
                        TypeExprKind::Path { segs, args }
                            if segs.len() == 1
                                && args.is_empty()
                                && !inf_types.contains_key(&segs[0])
                                && decl.generics.iter().any(|gp| {
                                    matches!(gp, GenericParam::Type { name, .. } if name == &segs[0])
                                })
                    )
                });
                let usable_partial_ret = if partial_ret_is_bare_unbound {
                    None
                } else {
                    partial_ret
                };
                self.expected_closure_partial_ret = usable_partial_ret
                    .or_else(|| {
                        (matches!(a.kind, ExprKind::Closure { .. })
                            && self
                                .expected_closure_sig
                                .as_ref()
                                .is_none_or(|(_, r)| r.is_none()))
                        .then(|| saved_pr.clone())
                        .flatten()
                    })
                    .or_else(|| {
                        if decl.name == "map_or"
                            && i == 1
                            && args.len() == 2
                            && matches!(a.kind, ExprKind::Closure { .. })
                            && self
                                .expected_closure_sig
                                .as_ref()
                                .is_none_or(|(_, r)| r.is_none())
                            && let ExprKind::Call {
                                callee: dcallee,
                                args: dargs,
                            } = &args[0].kind
                            && dargs.is_empty()
                            && let ExprKind::Path {
                                segs: dsegs,
                                parent_ty_args: dpa,
                                ty_args: dta,
                            } = &dcallee.kind
                            && dsegs.len() >= 2
                            && dpa.is_empty()
                            && dta.is_empty()
                            && matches!(dsegs.last().map(String::as_str), Some("new" | "default"))
                            && let Some(cgid) = self
                                .sema
                                .resolve_generic_type_path(&dsegs[..dsegs.len() - 1], self.mod_id)
                        {
                            let arity = self.sema.generic_types[cgid.0 as usize].generics.len();
                            if arity == 1 {
                                let pte = TypeExpr {
                                    kind: TypeExprKind::Path {
                                        segs: dsegs[..dsegs.len() - 1].to_vec(),
                                        args: vec![GenericArg::Type(TypeExpr {
                                            kind: TypeExprKind::Infer,
                                            span: args[0].span,
                                        })],
                                    },
                                    span: args[0].span,
                                };
                                return Some((self.mod_id, pte, None));
                            }
                        }
                        None
                    });
                let resolve_iter_item_te_b = |this: &mut Self, ate: &TypeExpr| -> Option<TypeId> {
                    this.try_resolve_under(
                        ate,
                        tpl_mod,
                        self_ty,
                        eff_impl_subst,
                        &inf_types,
                        &inf_consts,
                    )
                    .or_else(|| {
                        // Infer unbound item type param `O` from trait bounds like
                        // `O: Elaboratable<I>` (with `I` already bound) when `a` is an array/once
                        // containing `Type::ctor(...)` or `Type { ... }`.
                        let TypeExprKind::Path {
                            segs: asegs,
                            args: aargs,
                        } = &ate.kind
                        else {
                            return None;
                        };
                        if asegs.len() != 1 || !aargs.is_empty() {
                            return None;
                        }
                        let oname = &asegs[0];
                        let elem_expr = match &a.kind {
                            ExprKind::Array(es) if !es.is_empty() => &es[0],
                            ExprKind::Call { callee, args: ca }
                                if ca.len() == 1
                                    && matches!(
                                        &callee.kind,
                                        ExprKind::Path { segs, .. }
                                            if matches!(segs.last().map(String::as_str), Some("once" | "repeat"))
                                    ) =>
                            {
                                &ca[0]
                            }
                            _ => return None,
                        };
                        let cand_gid = match &elem_expr.kind {
                            ExprKind::Call { callee, .. } => {
                                let ExprKind::Path {
                                    segs,
                                    parent_ty_args,
                                    ..
                                } = &callee.kind
                                else {
                                    return None;
                                };
                                if segs.len() < 2 || !parent_ty_args.is_empty() {
                                    return None;
                                }
                                this.sema
                                    .resolve_generic_type_path(&segs[..segs.len() - 1], this.mod_id)
                                    .map(|g| this.unwrap_generic_type_alias(g))?
                            }
                            ExprKind::StructLit { path, ty_args, .. } if ty_args.is_empty() => this
                                .sema
                                .resolve_generic_type_path(path, this.mod_id)
                                .map(|g| this.unwrap_generic_type_alias(g))?,
                            _ => return None,
                        };
                        let mut bounds: Vec<(Vec<String>, Vec<GenericArg>)> = Vec::new();
                        for gp in &decl.generics {
                            if let GenericParam::Type {
                                name,
                                trait_bound_args,
                                ..
                            } = gp
                                && name == oname
                            {
                                bounds.extend(trait_bound_args.iter().cloned());
                            }
                        }
                        for (lhs, tp, ta) in &decl.where_trait_bounds {
                            if !ta.is_empty()
                                && matches!(
                                    &lhs.kind,
                                    TypeExprKind::Path { segs, args }
                                        if segs.len() == 1 && args.is_empty() && &segs[0] == oname
                                )
                            {
                                bounds.push((tp.clone(), ta.clone()));
                            }
                        }
                        this.sema.sync_trait_impl_index();
                        for (tpath, bargs) in bounds {
                            if bargs.is_empty() {
                                continue;
                            }
                            let Some(btid) = this.sema.resolve_trait_path(&tpath, tpl_mod) else {
                                continue;
                            };
                            let known_bargs: Vec<Option<TypeId>> = bargs
                                .iter()
                                .map(|ga| match ga {
                                    GenericArg::Type(te) => this.try_resolve_under(
                                        te,
                                        tpl_mod,
                                        self_ty,
                                        eff_impl_subst,
                                        &inf_types,
                                        &inf_consts,
                                    ),
                                    GenericArg::Const(_) => None,
                                })
                                .collect();
                            if !known_bargs.iter().any(Option::is_some) {
                                continue;
                            }
                            let Some(ti_idxs) =
                                this.sema.trait_impls_by_trait.get(&btid).cloned()
                            else {
                                continue;
                            };
                            let mut unique_ty: Option<TypeId> = None;
                            let mut ambig = false;
                            for ti_idx in ti_idxs {
                                let (imp_mod, imp_gens, imp_target, imp_targs) = {
                                    let imp = &this.sema.trait_impls[ti_idx];
                                    let Some((_, ref ta)) = imp.block.trait_path else {
                                        continue;
                                    };
                                    (
                                        imp.mod_id,
                                        imp.block.generics.clone(),
                                        imp.block.target.clone(),
                                        ta.clone(),
                                    )
                                };
                                let TypeExprKind::Path { segs: tsegs, .. } = &imp_target.kind else {
                                    continue;
                                };
                                let Some(tgid) = this
                                    .sema
                                    .resolve_generic_type_path(tsegs, imp_mod)
                                    .map(|g| this.unwrap_generic_type_alias(g))
                                else {
                                    continue;
                                };
                                if tgid != cand_gid {
                                    continue;
                                }
                                let mut ti_t = BTreeMap::new();
                                let mut ti_c = BTreeMap::new();
                                for (kopt, ita) in known_bargs.iter().zip(imp_targs.iter()) {
                                    if let (Some(kty), GenericArg::Type(ite)) = (kopt, ita) {
                                        this.sema.unify_type_expr(
                                            ite,
                                            *kty,
                                            &imp_gens,
                                            &mut ti_t,
                                            &mut ti_c,
                                            imp_mod,
                                            None,
                                        );
                                    }
                                }
                                if let Some(inst) = this.try_resolve_under(
                                    &imp_target,
                                    imp_mod,
                                    None,
                                    None,
                                    &ti_t,
                                    &ti_c,
                                ) && !this.sema.types.is_unsized(inst)
                                {
                                    if unique_ty.is_some_and(|u| u != inst) {
                                        ambig = true;
                                        break;
                                    }
                                    unique_ty = Some(inst);
                                }
                            }
                            if !ambig && let Some(ty) = unique_ty {
                                return Some(ty);
                            }
                        }
                        None
                    })
                    .or_else(|| {
                        let ExprKind::MethodCall {
                            receiver: mrecv,
                            method: mm,
                            args: margs,
                            ..
                        } = &a.kind
                        else {
                            return None;
                        };
                        if mm != "map" || margs.len() != 1 {
                            return None;
                        }
                        let ExprKind::Closure {
                            params: cparams,
                            body: cbody,
                            ..
                        } = &margs[0].kind
                        else {
                            return None;
                        };
                        fn unify_partial(
                            this: &mut BodyChecker<'_>,
                            te: &TypeExpr,
                            expr: &Expr,
                            generics: &[GenericParam],
                            tpl_mod: usize,
                            local_t: &mut BTreeMap<String, TypeId>,
                            local_c: &mut BTreeMap<String, (i128, TypeId)>,
                        ) {
                            let bmark = this.hint_env.len();
                            let mut cur = expr;
                            while let ExprKind::Block { block, .. } = &cur.kind {
                                for st in &block.stmts {
                                    if let StmtKind::Let { pat, ty, init, .. } = &st.kind {
                                        let bty = ty
                                            .as_ref()
                                            .filter(|te| !type_expr_has_infer(te))
                                            .and_then(|te| {
                                                this.sema
                                                    .resolve_type(te, this.mod_id, this.self_ty)
                                                    .ok()
                                            })
                                            .or_else(|| {
                                                init.as_ref()
                                                    .and_then(|ie| this.quick_infer_expr_ty(ie))
                                            });
                                        if let Some(bt) = bty {
                                            this.push_pat_hint_bindings(pat, bt, "");
                                        } else {
                                            this.push_pat_shadow_none(pat, "");
                                        }
                                    }
                                }
                                if let Some(t) = block.tail.as_deref() {
                                    cur = t;
                                } else {
                                    break;
                                }
                            }
                            match (&te.kind, &cur.kind) {
                                (TypeExprKind::Tuple(tes), ExprKind::Tuple(es))
                                    if tes.len() == es.len() =>
                                {
                                    for (t, e) in tes.iter().zip(es.iter()) {
                                        unify_partial(
                                            this, t, e, generics, tpl_mod, local_t, local_c,
                                        );
                                    }
                                }
                                (
                                    TypeExprKind::Path { segs, args: targs },
                                    ExprKind::Call {
                                        callee,
                                        args: cargs,
                                    },
                                ) if cargs.len() == 1
                                    && matches!(
                                        &callee.kind,
                                        ExprKind::Path { segs: cs, .. }
                                            if matches!(
                                                cs.last().map(String::as_str),
                                                Some("Ok" | "Err" | "Some")
                                            )
                                    ) =>
                                {
                                    let vname = match &callee.kind {
                                        ExprKind::Path { segs: cs, .. } => {
                                            cs.last().map(String::as_str)
                                        }
                                        _ => None,
                                    };
                                    let target_arg = match (segs.last().map(String::as_str), vname)
                                    {
                                        (Some("Result"), Some("Ok")) => targs.first(),
                                        (Some("Result"), Some("Err")) => targs.get(1),
                                        (Some("Option"), Some("Some")) => targs.first(),
                                        _ => None,
                                    };
                                    if let Some(GenericArg::Type(inner_te)) = target_arg {
                                        unify_partial(
                                            this, inner_te, &cargs[0], generics, tpl_mod, local_t,
                                            local_c,
                                        );
                                    }
                                }
                                _ => {
                                    if let Some(ct) = this.quick_infer_expr_ty_ex(cur, false) {
                                        this.sema.unify_type_expr(
                                            te, ct, generics, local_t, local_c, tpl_mod, None,
                                        );
                                    }
                                }
                            }
                            this.hint_env.truncate(bmark);
                        }
                        let mut local_t = inf_types.clone();
                        let mut local_c = inf_consts.clone();
                        let cmark = this.hint_env.len();
                        if cparams.len() == 1
                            && let Some(in_elem) = this.infer_for_iter_elem_ty(mrecv, false)
                        {
                            this.push_pat_hint_bindings(&cparams[0].pat, in_elem, "");
                        }
                        unify_partial(
                            this,
                            ate,
                            cbody,
                            &decl.generics,
                            tpl_mod,
                            &mut local_t,
                            &mut local_c,
                        );
                        this.hint_env.truncate(cmark);
                        this.try_resolve_under(
                            ate,
                            tpl_mod,
                            self_ty,
                            eff_impl_subst,
                            &local_t,
                            &local_c,
                        )
                    })
                };
                let exp_hint_is_dyn_iter = exp_hint.is_some_and(|ht| {
                    matches!(self.sema.types.get(ht), TypeKind::DynTrait(dt) if dt.name == "Iterator")
                });
                let param_iter_item_hint = if exp_hint.is_none() || exp_hint_is_dyn_iter {
                    match &pte.kind {
                        TypeExprKind::ImplTrait { assoc_bounds, .. } => {
                            assoc_bounds.iter().find_map(|(tpath, aname, ate)| {
                                (matches!(
                                    tpath.last().map(String::as_str),
                                    Some(
                                        "IntoIterator"
                                            | "Iterator"
                                            | "DoubleEndedIterator"
                                            | "ExactSizeIterator"
                                            | "FusedIterator"
                                    )
                                ) && aname == "Item")
                                    .then(|| resolve_iter_item_te_b(self, ate))
                                    .flatten()
                            })
                        }
                        TypeExprKind::Path {
                            segs: psegs,
                            args: pargs,
                        } if psegs.len() == 1 && pargs.is_empty() => {
                            let p_name = &psegs[0];
                            let from_gp = decl.generics.iter().find_map(|gp| {
                                let GenericParam::Type {
                                    name, assoc_bounds, ..
                                } = gp
                                else {
                                    return None;
                                };
                                if name != p_name {
                                    return None;
                                }
                                assoc_bounds.iter().find_map(|(tpath, aname, ate)| {
                                    (matches!(
                                        tpath.last().map(String::as_str),
                                        Some(
                                            "IntoIterator"
                                                | "Iterator"
                                                | "DoubleEndedIterator"
                                                | "ExactSizeIterator"
                                                | "FusedIterator"
                                        )
                                    ) && aname == "Item")
                                        .then(|| resolve_iter_item_te_b(self, ate))
                                        .flatten()
                                })
                            });
                            from_gp
                                .or_else(|| {
                                    decl.where_assoc_bounds.iter().find_map(
                                        |(lhs_te, tpath, aname, ate)| {
                                            (matches!(
                                                &lhs_te.kind,
                                                TypeExprKind::Path { segs, args }
                                                    if segs.len() == 1
                                                        && args.is_empty()
                                                        && &segs[0] == p_name
                                            ) && matches!(
                                                tpath.last().map(String::as_str),
                                                Some(
                                                    "IntoIterator"
                                                        | "Iterator"
                                                        | "DoubleEndedIterator"
                                                        | "ExactSizeIterator"
                                                        | "FusedIterator"
                                                )
                                            ) && aname == "Item")
                                                .then(|| resolve_iter_item_te_b(self, ate))
                                                .flatten()
                                        },
                                    )
                                })
                                .or_else(|| {
                                    let needs_into_target = matches!(
                                        &a.kind,
                                        ExprKind::MethodCall { method, args: margs, .. }
                                            if matches!(method.as_str(), "map" | "flat_map" | "filter_map")
                                                && margs.len() == 1
                                                && (matches!(
                                                    &margs[0].kind,
                                                    ExprKind::Path { segs, parent_ty_args, ty_args }
                                                        if parent_ty_args.is_empty()
                                                            && ty_args.is_empty()
                                                            && matches!(
                                                                segs.last().map(String::as_str),
                                                                Some("into" | "from")
                                                            )
                                                ) || super::expr_needs_inference_hint(&margs[0]))
                                    );
                                    if !needs_into_target {
                                        return None;
                                    }
                                    decl.where_trait_bounds.iter().find_map(
                                        |(lhs_te, tpath, targs)| {
                                            let is_p_item = match &lhs_te.kind {
                                                TypeExprKind::Path { segs, args } => {
                                                    segs.len() == 2
                                                        && args.is_empty()
                                                        && &segs[0] == p_name
                                                        && segs[1] == "Item"
                                                }
                                                TypeExprKind::Qualified {
                                                    self_ty: ty,
                                                    assoc: item,
                                                    ..
                                                } => {
                                                    item == "Item"
                                                        && matches!(
                                                            &ty.kind,
                                                            TypeExprKind::Path { segs, args }
                                                                if segs.len() == 1
                                                                    && args.is_empty()
                                                                    && &segs[0] == p_name
                                                        )
                                                }
                                                _ => false,
                                            };
                                            if is_p_item
                                                && tpath.last().map(String::as_str) == Some("Into")
                                                && let Some(GenericArg::Type(target_te)) =
                                                    targs.first()
                                            {
                                                resolve_iter_item_te_b(self, target_te)
                                            } else {
                                                None
                                            }
                                        },
                                    )
                                })
                        }
                        _ => None,
                    }
                } else {
                    None
                };
                let saved_try_ok_b = self.try_ok_hint;
                if self.nom_parser_ie.is_some()
                    && matches!(
                        decl.name.as_str(),
                        "repeat" | "separated" | "separated0" | "separated1" | "repeat_till"
                    )
                {
                    self.try_ok_hint = None;
                }
                if matches!(a.kind, ExprKind::Closure { .. })
                    && self
                        .expected_closure_sig
                        .as_ref()
                        .is_some_and(|(_, r)| r.is_none())
                {
                    let is_async_fn_param = {
                        let unwrapped = match &pte.kind {
                            TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                            _ => pte,
                        };
                        if let TypeExprKind::Path { segs: ps, args: pa } = &unwrapped.kind
                            && ps.len() == 1
                            && pa.is_empty()
                        {
                            decl.generics.iter().any(|g| {
                                matches!(
                                    g,
                                    GenericParam::Type { name, fn_bound: Some(fb), .. }
                                        if name == &ps[0] && fb.is_async
                                )
                            })
                        } else {
                            false
                        }
                    };
                    if is_async_fn_param {
                        self.try_ok_hint = None;
                    }
                }
                if let Some(tok) = outer_try_ok
                    && self.try_ok_hint.is_none()
                    && exp_hint.is_none()
                    && matches!(a.kind, ExprKind::Closure { .. })
                    && let Some(decl_ret) = decl.ret.as_ref()
                    && let (_, exp_decl_ret) =
                        self.expand_type_alias_for_unify(tpl_mod, decl_ret.clone())
                    && let Some(ret_param_name) = match &exp_decl_ret.kind {
                        TypeExprKind::Path { segs, args } if segs.len() == 1 && args.is_empty() => {
                            Some(segs[0].as_str())
                        }
                        TypeExprKind::Path { segs, args }
                            if !args.is_empty()
                                && matches!(
                                    segs.last().map(String::as_str),
                                    Some("Option" | "Result" | "CoreResult")
                                ) =>
                        {
                            match &args[0] {
                                GenericArg::Type(TypeExpr {
                                    kind: TypeExprKind::Path { segs: is, args: ia },
                                    ..
                                }) if is.len() == 1 && ia.is_empty() => Some(is[0].as_str()),
                                _ => None,
                            }
                        }
                        _ => None,
                    }
                    && {
                        let unwrapped_pte = match &pte.kind {
                            TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                            _ => pte,
                        };
                        let fb_matches = |fb: &FnBound| -> bool {
                            fb.ret.as_deref().is_some_and(|fr| {
                                matches!(
                                    &fr.kind,
                                    TypeExprKind::Path { segs: frs, args: fra }
                                        if frs.len() == 1
                                            && fra.is_empty()
                                            && frs[0].as_str() == ret_param_name
                                )
                            })
                        };
                        match &unwrapped_pte.kind {
                            TypeExprKind::ImplFn(fb) => fb_matches(fb),
                            TypeExprKind::Path { segs: ps, args: pa }
                                if ps.len() == 1 && pa.is_empty() =>
                            {
                                decl.generics.iter().any(|g| {
                                    matches!(
                                        g,
                                        GenericParam::Type { name, fn_bound: Some(fb), .. }
                                            if name == &ps[0] && fb_matches(fb)
                                    )
                                }) || decl.where_trait_bounds.iter().any(|(lhs, tp, ta)| {
                                    tp.len() == 1
                                        && tp[0] == "__fn_bound"
                                        && matches!(
                                            &lhs.kind,
                                            TypeExprKind::Path { segs: ls, args: la }
                                                if ls.len() == 1
                                                    && la.is_empty()
                                                    && ls[0] == ps[0]
                                        )
                                        && matches!(
                                            ta.first(),
                                            Some(GenericArg::Type(TypeExpr {
                                                kind: TypeExprKind::ImplFn(fb),
                                                ..
                                            })) if fb_matches(fb)
                                        )
                                })
                            }
                            _ => false,
                        }
                    }
                {
                    self.try_ok_hint = Some(tok);
                }
                if exp_hint.is_none()
                    && self.expected_closure_sig.is_none()
                    && let ExprKind::Path {
                        segs: a_segs,
                        parent_ty_args: a_pta,
                        ty_args: a_ta,
                    } = &a.kind
                    && a_pta.is_empty()
                    && a_ta.is_empty()
                    && let Some(gfid) = self.sema.resolve_generic_fn_path(a_segs, self.mod_id)
                    && let Some(out_hint) = expected
                        .and_then(|e| match self.sema.types.get(e) {
                            TypeKind::Enum(et) => et
                                .variants
                                .iter()
                                .find(|v| v.name == "Ok" && v.fields.len() == 1)
                                .map(|v| v.fields[0].ty),
                            _ => None,
                        })
                        .or(outer_try_ok)
                        .or(self.try_ok_hint)
                    && let TypeExprKind::Path { segs: ps, args: pa } = &pte.kind
                    && ps.len() == 1
                    && pa.is_empty()
                    && decl
                        .ret
                        .as_ref()
                        .is_some_and(|rt| type_expr_mentions_ident(rt, &ps[0]))
                {
                    let (gf_mod, gf_gens, gf_ret_opt) = {
                        let tpl = &self.sema.generic_fns[gfid.0 as usize];
                        (tpl.mod_id, tpl.decl.generics.clone(), tpl.decl.ret.clone())
                    };
                    if let Some(gf_rt) = gf_ret_opt {
                        let (unify_mod, exp_gf_rt) =
                            self.expand_type_alias_for_unify(gf_mod, gf_rt.clone());
                        let ok_te = if let TypeExprKind::Path {
                            segs: rsegs,
                            args: rargs,
                        } = &exp_gf_rt.kind
                            && matches!(rsegs.last().map(String::as_str), Some("Result" | "Option"))
                            && let Some(GenericArg::Type(ot)) = rargs.first()
                        {
                            ot
                        } else {
                            &exp_gf_rt
                        };
                        let mut gf_inf_t = BTreeMap::new();
                        let mut gf_inf_c = BTreeMap::new();
                        self.sema.unify_type_expr(
                            ok_te,
                            out_hint,
                            &gf_gens,
                            &mut gf_inf_t,
                            &mut gf_inf_c,
                            gf_mod,
                            None,
                        );
                        if gf_inf_t.is_empty() && gf_inf_c.is_empty() && unify_mod != gf_mod {
                            self.sema.unify_type_expr(
                                ok_te,
                                out_hint,
                                &gf_gens,
                                &mut gf_inf_t,
                                &mut gf_inf_c,
                                unify_mod,
                                None,
                            );
                        }
                        if gf_inf_t.is_empty()
                            && gf_inf_c.is_empty()
                            && let Some(elem_ty) = self.sema.vec_elem_ty(out_hint)
                            && let TypeExprKind::Path { args: cargs, .. } = &ok_te.kind
                            && let Some(GenericArg::Type(elem_te)) = cargs.first()
                        {
                            self.sema.unify_type_expr(
                                elem_te,
                                elem_ty,
                                &gf_gens,
                                &mut gf_inf_t,
                                &mut gf_inf_c,
                                gf_mod,
                                None,
                            );
                            if gf_inf_t.is_empty() && gf_inf_c.is_empty() && unify_mod != gf_mod {
                                self.sema.unify_type_expr(
                                    elem_te,
                                    elem_ty,
                                    &gf_gens,
                                    &mut gf_inf_t,
                                    &mut gf_inf_c,
                                    unify_mod,
                                    None,
                                );
                            }
                        }
                        if !gf_inf_t.is_empty() || !gf_inf_c.is_empty() {
                            let saved_subst = core::mem::take(&mut self.sema.subst_stack);
                            self.sema.subst_stack.push(SubstEnv {
                                types: gf_inf_t,
                                consts: gf_inf_c,
                                ..SubstEnv::default()
                            });
                            let resolved_ret = self
                                .sema
                                .resolve_type(&gf_rt, gf_mod, None)
                                .or_else(|_| self.sema.resolve_type(&exp_gf_rt, gf_mod, None))
                                .or_else(|_| self.sema.resolve_type(&exp_gf_rt, unify_mod, None))
                                .ok();
                            self.sema.subst_stack = saved_subst;
                            if let Some(rr) = resolved_ret {
                                self.expected_closure_sig = Some((Vec::new(), Some(rr)));
                            }
                        }
                    }
                }
                if defer_phase2[i]
                    && let Some(eh) = exp_hint
                    && let TypeKind::Ptr {
                        mutable: true,
                        inner,
                    } = *self.sema.types.get(eh)
                    && matches!(
                        &a.kind,
                        ExprKind::Call { callee, args: ca }
                            if ca.is_empty()
                                && matches!(
                                    &callee.kind,
                                    ExprKind::Path { segs, ty_args, .. }
                                        if ty_args.is_empty()
                                            && segs.last().map(String::as_str) == Some("null")
                                )
                    )
                    && let TypeExprKind::Path { segs: ps, args: pa } = &pte.kind
                    && ps.len() == 1
                    && pa.is_empty()
                    && decl
                        .generics
                        .iter()
                        .any(|g| matches!(g, GenericParam::Type { name, .. } if name == &ps[0]))
                {
                    let const_ptr = self.sema.types.intern_ptr(false, inner);
                    exp_hint = Some(const_ptr);
                    inf_types.insert(ps[0].clone(), const_ptr);
                }
                if i == 0
                    && exp_hint.is_none()
                    && let Some(super::PendingArgHint::Type(t)) = pending_arg0
                {
                    exp_hint = Some(t);
                }
                if exp_hint.is_none()
                    && decl.name == "value"
                    && args.len() == 1
                    && self.nom_parser_ie.is_some()
                    && let Some(ok_t) = self.try_ok_hint.or(outer_try_ok)
                {
                    exp_hint = Some(ok_t);
                }
                let saved_rpit_assoc = self.expected_rpit_assoc.take();
                if let TypeExprKind::Path { segs: ps, args: pa } = &pte.kind
                    && ps.len() == 1
                    && pa.is_empty()
                {
                    let pn = &ps[0];
                    let assoc_hint = decl
                        .where_assoc_bounds
                        .iter()
                        .find_map(|(lhs, bp, aname, rhs_te)| {
                            let lhs_ok = matches!(
                                &lhs.kind,
                                TypeExprKind::Path { segs: ls, args: la }
                                    if ls.len() == 1 && la.is_empty() && &ls[0] == pn
                            );
                            if !lhs_ok {
                                return None;
                            }
                            let tname = bp.last()?.clone();
                            let aty = self.try_resolve_under(
                                rhs_te,
                                tpl_mod,
                                self_ty,
                                eff_impl_subst,
                                &inf_types,
                                &inf_consts,
                            )?;
                            Some((tname, aname.clone(), aty))
                        })
                        .or_else(|| {
                            decl.generics.iter().find_map(|gp| {
                                let GenericParam::Type {
                                    name, assoc_bounds, ..
                                } = gp
                                else {
                                    return None;
                                };
                                if name != pn {
                                    return None;
                                }
                                assoc_bounds.iter().find_map(|(bp, aname, rhs_te)| {
                                    let tname = bp.last()?.clone();
                                    let aty = self.try_resolve_under(
                                        rhs_te,
                                        tpl_mod,
                                        self_ty,
                                        eff_impl_subst,
                                        &inf_types,
                                        &inf_consts,
                                    )?;
                                    Some((tname, aname.clone(), aty))
                                })
                            })
                        });
                    if let Some(ah) = assoc_hint {
                        self.expected_rpit_assoc = Some(ah);
                    }
                }
                let ha_res = if let Some(item_ty) = (i == 0
                    && exp_hint.is_none()
                    && matches!(pending_arg0, Some(super::PendingArgHint::IterItem(_))))
                .then(|| match pending_arg0 {
                    Some(super::PendingArgHint::IterItem(t)) => t,
                    _ => unreachable!(),
                })
                .or(param_iter_item_hint)
                {
                    self.check_iter_expr_with_item_hint(a, item_ty)
                } else {
                    self.check_generic_arg_expr(
                        a,
                        pte,
                        exp_hint,
                        tpl_mod,
                        self_ty,
                        eff_impl_subst,
                        &inf_types,
                        &inf_consts,
                    )
                };
                self.expected_rpit_assoc = saved_rpit_assoc;
                self.try_ok_hint = saved_try_ok_b;
                self.expected_closure_sig = saved;
                if let Some(prev_inner) = saved_rpit_inner_b {
                    self.rpit_inner_fn_sig = prev_inner;
                }
                self.expected_closure_partial_ret = saved_pr;
                self.expected_partial_ty = saved_ep;
                self.provisional_result_ok = saved_prok;
                self.provisional_result_err = saved_prer;
                self.arg_future_output = saved_rfo;
                let ha = ha_res?;
                let before_inf = inf_types.len() + inf_consts.len();
                self.sema.unify_type_expr(
                    pte,
                    ha.ty,
                    &decl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    tpl_mod,
                    self_ty,
                );
                if inf_types.len() + inf_consts.len() == before_inf
                    && let TypeExprKind::Ref { inner: p_in, .. } = &pte.kind
                    && let TypeKind::Ref { inner: a_in, .. } = self.sema.types.get(ha.ty).clone()
                    && let Some(deref_tid) = self.sema.core_trait_id("ops", "Deref")
                {
                    let mut cur = a_in;
                    for _ in 0..3 {
                        let Some(dt) = self.sema.resolve_assoc_type(cur, Some(deref_tid), "Target")
                        else {
                            break;
                        };
                        if dt == cur {
                            break;
                        }
                        self.sema.unify_type_expr(
                            p_in,
                            dt,
                            &decl.generics,
                            &mut inf_types,
                            &mut inf_consts,
                            tpl_mod,
                            self_ty,
                        );
                        if inf_types.len() + inf_consts.len() > before_inf {
                            break;
                        }
                        cur = dt;
                    }
                }
                self.unify_fn_bound_ret(
                    pte,
                    ha.ty,
                    &decl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    tpl_mod,
                    self_ty,
                    &pre_exp_inf_keys,
                );
                if let TypeExprKind::Path {
                    segs: psegs,
                    args: pargs,
                } = &match &pte.kind {
                    TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                    _ => pte,
                }
                .kind
                    && psegs.len() == 1
                    && pargs.is_empty()
                    && let Some(impl_fn_te) =
                        decl.where_trait_bounds.iter().find_map(|(lhs, tp, ta)| {
                            if tp.len() == 1
                                && tp[0] == "__fn_bound"
                                && matches!(
                                    &lhs.kind,
                                    TypeExprKind::Path { segs: ls, args: la }
                                        if ls.len() == 1 && la.is_empty() && ls[0] == psegs[0]
                                )
                                && let Some(GenericArg::Type(fte)) = ta.first()
                            {
                                Some(fte)
                            } else {
                                None
                            }
                        })
                {
                    self.unify_fn_bound_ret(
                        impl_fn_te,
                        ha.ty,
                        &decl.generics,
                        &mut inf_types,
                        &mut inf_consts,
                        tpl_mod,
                        self_ty,
                        &pre_exp_inf_keys,
                    );
                }
                self.propagate_trait_bound_args(
                    &decl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    tpl_mod,
                );
                if !decl.where_assoc_bounds.is_empty() || !decl.where_trait_bounds.is_empty() {
                    self.propagate_where_bounds(
                        &decl.where_assoc_bounds,
                        &decl.where_trait_bounds,
                        &decl.generics,
                        tpl_mod,
                        self_ty,
                        eff_impl_subst,
                        &mut inf_types,
                        &mut inf_consts,
                        false,
                    );
                }
                checked_args[i] = Some(ha);
            }
        }

        // If `expected` was `None` inside an unannotated closure or RPIT function with a
        // partial return type (e.g. `Result<(), F>` from `Result::or_else`), unify any
        // concrete generic arguments of `partial_rpit_ret` against `decl.ret`.
        if expected.is_none()
            && let Some((pr_mod, pr_te, pr_sub)) = self.partial_rpit_ret.clone()
            && let Some(ret_te) = &decl.ret
            && let TypeExprKind::Path {
                segs: pr_segs,
                args: pr_args,
            } = &pr_te.kind
            && let Some(pr_last) = pr_segs.last().map(String::as_str)
        {
            let resolve_pr_arg = |this: &mut Self, te: &TypeExpr| -> Option<TypeId> {
                if let Some(ref s) = pr_sub {
                    this.sema.push_subst(s.clone());
                    let r = this.sema.resolve_type(te, pr_mod, this.self_ty).ok();
                    this.sema.pop_subst();
                    r
                } else {
                    this.sema.resolve_type(te, pr_mod, this.self_ty).ok()
                }
            };
            // Resolve type aliases like `type Emit<T = ()> = Result<T, EmitError>` on `decl.ret`.
            let ret_expanded: Option<(Vec<String>, Vec<GenericArg>)> = match &ret_te.kind {
                TypeExprKind::Path { segs, args } => {
                    if segs.last().map(String::as_str) == Some(pr_last) {
                        Some((segs.clone(), args.clone()))
                    } else if let Some(gid) = self.sema.resolve_generic_type_path(segs, tpl_mod)
                        && let GenericTypeKind::Alias(aliased) =
                            self.sema.generic_types[gid.0 as usize].kind.clone()
                        && let TypeExprKind::Path {
                            segs: aseg,
                            args: aargs,
                        } = &aliased.kind
                        && aseg.last().map(String::as_str) == Some(pr_last)
                    {
                        let gparams = self.sema.generic_types[gid.0 as usize].generics.clone();
                        let mut mapped = Vec::with_capacity(aargs.len());
                        for aa in aargs {
                            if let GenericArg::Type(TypeExpr {
                                kind: TypeExprKind::Path { segs: ps, args: pa },
                                ..
                            }) = aa
                                && ps.len() == 1
                                && pa.is_empty()
                                && let Some(gidx) = gparams.iter().position(|gp| {
                                    matches!(gp, GenericParam::Type { name, .. } if name == &ps[0])
                                })
                                && let Some(sub_arg) = args.get(gidx)
                            {
                                mapped.push(sub_arg.clone());
                            } else {
                                mapped.push(aa.clone());
                            }
                        }
                        Some((aseg.clone(), mapped))
                    } else {
                        None
                    }
                }
                _ => None,
            };
            if let Some((_, rargs)) = ret_expanded
                && rargs.len() == pr_args.len()
            {
                for (ra, pa) in rargs.iter().zip(pr_args.iter()) {
                    if let (GenericArg::Type(rte), GenericArg::Type(pte)) = (ra, pa)
                        && !super::type_expr_has_infer(pte)
                        && let Some(concrete_ty) = resolve_pr_arg(self, pte)
                    {
                        self.sema.unify_type_expr(
                            rte,
                            concrete_ty,
                            &decl.generics,
                            &mut inf_types,
                            &mut inf_consts,
                            tpl_mod,
                            self_ty,
                        );
                    }
                }
            }
        }

        if expected.is_none()
            && decl.name == "layer"
            && args.is_empty()
            && decl.generics.len() == 1
            && let Some(sub_ty) = self.layer_subscriber_hint
            && let GenericParam::Type { name, .. } = &decl.generics[0]
            && !inf_types.contains_key(name)
        {
            inf_types.insert(name.clone(), sub_ty);
        }

        if expected.is_none()
            && let Some(ref ret_te) = decl.ret
            && let TypeExprKind::ImplTrait { assoc_bounds, .. } = &ret_te.kind
            && let Some((_, _, out_te)) =
                assoc_bounds.iter().find(|(_, aname, _)| aname == "Output")
        {
            let (unify_mod, exp_out) = self.expand_type_alias_for_unify(tpl_mod, out_te.clone());
            if let Some(fut_out) = outer_rfo {
                self.sema.unify_type_expr(
                    &exp_out,
                    fut_out,
                    &decl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    unify_mod,
                    self_ty,
                );
                if unify_mod != tpl_mod
                    && let TypeExprKind::Path { segs, args: rargs } = &exp_out.kind
                    && matches!(segs.last().map(String::as_str), Some("Result" | "Option"))
                    && let Some(GenericArg::Type(ok_te)) = rargs.first()
                    && let TypeKind::Enum(et) = self.sema.types.get(fut_out).clone()
                    && let Some(ok_v) = et
                        .variants
                        .iter()
                        .find(|v| matches!(v.name.as_str(), "Ok" | "Some") && v.fields.len() == 1)
                {
                    self.sema.unify_type_expr(
                        ok_te,
                        ok_v.fields[0].ty,
                        &decl.generics,
                        &mut inf_types,
                        &mut inf_consts,
                        tpl_mod,
                        self_ty,
                    );
                }
            }
            if let Some(ok_ty) = outer_try_ok
                && let TypeExprKind::Path { segs, args: rargs } = &exp_out.kind
                && matches!(segs.last().map(String::as_str), Some("Result" | "Option"))
                && let Some(GenericArg::Type(ok_te)) = rargs.first()
            {
                let before = inf_types.len() + inf_consts.len();
                self.sema.unify_type_expr(
                    ok_te,
                    ok_ty,
                    &decl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    tpl_mod,
                    self_ty,
                );
                if inf_types.len() + inf_consts.len() == before && unify_mod != tpl_mod {
                    self.sema.unify_type_expr(
                        ok_te,
                        ok_ty,
                        &decl.generics,
                        &mut inf_types,
                        &mut inf_consts,
                        unify_mod,
                        self_ty,
                    );
                }
            }
        }

        if expected.is_none()
            && let Some(fut_out) = self.arg_future_output
            && let Some(ref ret_te) = decl.ret
            && let TypeExprKind::Path { segs: rsegs, .. } = &ret_te.kind
            && let Some(ret_gid) = self.sema.resolve_generic_type_path(rsegs, tpl_mod)
            && let Some(fut_tid) = self.sema.core_trait_id("future", "Future")
        {
            let eff_ret_gid = self.unwrap_generic_type_alias(ret_gid);
            self.sema.sync_trait_impl_index();
            let cand_idxs = self
                .sema
                .trait_impls_by_trait
                .get(&fut_tid)
                .cloned()
                .unwrap_or_default();
            for ti_idx in cand_idxs {
                let imp = self.sema.trait_impls[ti_idx].clone();
                let TypeExprKind::Path { segs: tsegs, .. } = &imp.block.target.kind else {
                    continue;
                };
                if self
                    .sema
                    .resolve_generic_type_path(tsegs, imp.mod_id)
                    .map(|g| self.unwrap_generic_type_alias(g))
                    != Some(eff_ret_gid)
                {
                    continue;
                }
                let Some(out_te) = imp.block.items.iter().find_map(|it| match &it.kind {
                    ItemKind::TypeAlias { name, ty, .. } if name == "Output" => Some(ty.clone()),
                    _ => None,
                }) else {
                    continue;
                };
                let mut f_inf_t = BTreeMap::new();
                let mut f_inf_c = BTreeMap::new();
                self.sema.unify_type_expr(
                    &out_te,
                    fut_out,
                    &imp.block.generics,
                    &mut f_inf_t,
                    &mut f_inf_c,
                    imp.mod_id,
                    None,
                );
                if let Some(concrete_fut) = self.try_resolve_under(
                    &imp.block.target,
                    imp.mod_id,
                    None,
                    None,
                    &f_inf_t,
                    &f_inf_c,
                ) {
                    self.sema.unify_type_expr(
                        ret_te,
                        concrete_fut,
                        &decl.generics,
                        &mut inf_types,
                        &mut inf_consts,
                        tpl_mod,
                        self_ty,
                    );
                    break;
                }
            }
        }

        if let Some(exp_ty) = expected
            && let Some(ref ret_te) = decl.ret
        {
            self.infer_ret_via_deref_target(
                ret_te,
                exp_ty,
                &decl.generics,
                tpl_mod,
                self_ty,
                &mut inf_types,
                &mut inf_consts,
            );
        }

        if expected.is_none()
            && !decl.generics.is_empty()
            && let Some((ep_mod, ep_te, _)) = self.expected_partial_ty.clone().or_else(|| {
                (self.scopes.len() <= 2)
                    .then(|| self.partial_rpit_ret.clone())
                    .flatten()
            })
            && let Some(ret_te) = &decl.ret
            && !crate::rust::sema::type_expr_has_impl_trait(ret_te)
        {
            let (_, exp_rt) = self.expand_type_alias_for_unify(tpl_mod, ret_te.clone());
            if let TypeExprKind::Path {
                segs: rsegs,
                args: rargs,
            } = &exp_rt.kind
                && rsegs.len() == 1
                && rargs.is_empty()
                && !inf_types.contains_key(&rsegs[0])
                && let TypeExprKind::Path { segs: ep_segs, .. } = &ep_te.kind
                && let Some(cgid) = self.sema.resolve_generic_type_path(ep_segs, ep_mod)
                && let Some(item_te) = decl.generics.iter().find_map(|gp| match gp {
                    GenericParam::Type {
                        name,
                        trait_bound_args,
                        ..
                    } if name == &rsegs[0] => trait_bound_args.iter().find_map(|(tp, targs)| {
                        (tp.last().map(String::as_str) == Some("FromIterator"))
                            .then(|| match targs.first() {
                                Some(GenericArg::Type(t)) => Some(t),
                                _ => None,
                            })
                            .flatten()
                    }),
                    _ => None,
                })
                && let Some(item_ty) = self.try_resolve_under(
                    item_te,
                    tpl_mod,
                    self_ty,
                    eff_impl_subst,
                    &inf_types,
                    &inf_consts,
                )
                && let Some(col_ty) = self.instantiate_collect_container(cgid, item_ty, span)
            {
                inf_types.insert(rsegs[0].clone(), col_ty);
            }
        }

        if decl.generics.iter().any(|gp| match gp {
            GenericParam::Type { name, .. } => !inf_types.contains_key(name),
            GenericParam::Const { name, .. } => !inf_consts.contains_key(name),
        }) {
            let mut all_where_traits = decl.where_trait_bounds.clone();
            for gp in &decl.generics {
                if let GenericParam::Type {
                    name,
                    trait_bound_args,
                    ..
                } = gp
                {
                    for (bp, ba) in trait_bound_args {
                        all_where_traits.push((
                            TypeExpr {
                                kind: TypeExprKind::Path {
                                    segs: vec![name.clone()],
                                    args: Vec::new(),
                                },
                                span: Span::DUMMY,
                            },
                            bp.clone(),
                            ba.clone(),
                        ));
                    }
                }
            }
            if !all_where_traits.is_empty() && !explicit_ty_args.is_empty() {
                let mut type_gp_idx = 0usize;
                for gp in &decl.generics {
                    let GenericParam::Type { name: gp_name, .. } = gp else {
                        continue;
                    };
                    let cur_idx = type_gp_idx;
                    type_gp_idx += 1;
                    if inf_types.contains_key(gp_name) {
                        continue;
                    }
                    let Some(GenericArg::Type(exp_te)) = explicit_ty_args.get(cur_idx) else {
                        continue;
                    };
                    if let TypeExprKind::Tuple(telems) = &exp_te.kind
                        && telems.len() == 2
                        && type_expr_has_infer(exp_te)
                    {
                        fn resolve_extend_container_te(
                            this: &mut BodyChecker<'_>,
                            te: &TypeExpr,
                            elem_ty: TypeId,
                            span: Span,
                        ) -> Option<TypeId> {
                            if !type_expr_has_infer(te) {
                                return this.sema.resolve_type(te, this.mod_id, this.self_ty).ok();
                            }
                            match &te.kind {
                                TypeExprKind::Tuple(es) if es.len() == 2 => {
                                    let TypeKind::Tuple(tt) = this.sema.types.get(elem_ty).clone()
                                    else {
                                        return None;
                                    };
                                    if tt.elems.len() != 2 {
                                        return None;
                                    }
                                    let t0 = resolve_extend_container_te(
                                        this,
                                        &es[0],
                                        tt.elems[0],
                                        span,
                                    )?;
                                    let t1 = resolve_extend_container_te(
                                        this,
                                        &es[1],
                                        tt.elems[1],
                                        span,
                                    )?;
                                    Some(this.sema.types.intern_tuple(vec![t0, t1]))
                                }
                                TypeExprKind::Path { segs, args } if args.len() == 1 => {
                                    let gid = this
                                        .sema
                                        .resolve_generic_type_path(segs, this.mod_id)
                                        .map(|g| this.unwrap_generic_type_alias(g))?;
                                    this.instantiate_collect_container(gid, elem_ty, span)
                                }
                                _ => None,
                            }
                        }
                        for (lhs_te, tpath, bargs) in &all_where_traits {
                            let matches_gp = matches!(
                                &lhs_te.kind,
                                TypeExprKind::Path { segs: ls, args: la }
                                    if ls.len() == 1 && la.is_empty() && ls[0] == *gp_name
                            );
                            if matches_gp
                                && tpath.last().map(String::as_str) == Some("Extend")
                                && let Some(GenericArg::Type(elem_te)) = bargs.first()
                                && let Some(elem_ty) = self.try_resolve_under(
                                    elem_te,
                                    tpl_mod,
                                    self_ty,
                                    eff_impl_subst,
                                    &inf_types,
                                    &inf_consts,
                                )
                                && let Some(resolved_tup) =
                                    resolve_extend_container_te(self, exp_te, elem_ty, span)
                            {
                                inf_types.insert(gp_name.clone(), resolved_tup);
                                break;
                            }
                        }
                        continue;
                    }
                    let TypeExprKind::Path {
                        segs: psegs,
                        args: pargs,
                    } = &exp_te.kind
                    else {
                        continue;
                    };
                    if pargs.is_empty() || !type_expr_has_infer(exp_te) {
                        continue;
                    }
                    let Some(pgid) = self
                        .sema
                        .resolve_generic_type_path(psegs, self.mod_id)
                        .map(|g| self.unwrap_generic_type_alias(g))
                    else {
                        continue;
                    };
                    self.sema.sync_trait_impl_index();
                    for (lhs_te, tpath, bargs) in &all_where_traits {
                        let matches_gp = matches!(
                            &lhs_te.kind,
                            TypeExprKind::Path { segs: ls, args: la }
                                if ls.len() == 1 && la.is_empty() && ls[0] == *gp_name
                        );
                        if !matches_gp {
                            continue;
                        }
                        let Some(btid) = self.sema.resolve_trait_path(tpath, tpl_mod) else {
                            continue;
                        };
                        let Some(ti_idxs) = self.sema.trait_impls_by_trait.get(&btid).cloned()
                        else {
                            continue;
                        };
                        let mut matched_res: Option<(TypeId, Vec<(TypeExpr, TypeId)>)> = None;
                        let mut ambiguous = false;
                        for ti_idx in ti_idxs {
                            let imp_mod = self.sema.trait_impls[ti_idx].mod_id;
                            let imp_block =
                                alloc::rc::Rc::clone(&self.sema.trait_impls[ti_idx].block);
                            let TypeExprKind::Path {
                                segs: tsegs,
                                args: targs,
                            } = &imp_block.target.kind
                            else {
                                continue;
                            };
                            let Some(tgid) = self
                                .sema
                                .resolve_generic_type_path(tsegs, imp_mod)
                                .map(|g| self.unwrap_generic_type_alias(g))
                            else {
                                continue;
                            };
                            if tgid != pgid {
                                continue;
                            }
                            let mut ti_t = BTreeMap::new();
                            let mut ti_c = BTreeMap::new();
                            if let Some((_, ref ti_targs)) = imp_block.trait_path {
                                for (ba, ta) in bargs.iter().zip(ti_targs.iter()) {
                                    if let (GenericArg::Type(bte), GenericArg::Type(tte)) = (ba, ta)
                                        && let Some(bty) = self.try_resolve_under(
                                            bte,
                                            tpl_mod,
                                            self_ty,
                                            eff_impl_subst,
                                            &inf_types,
                                            &inf_consts,
                                        )
                                    {
                                        self.sema.unify_type_expr(
                                            tte,
                                            bty,
                                            &imp_block.generics,
                                            &mut ti_t,
                                            &mut ti_c,
                                            imp_mod,
                                            None,
                                        );
                                    }
                                }
                            }
                            for (pa, ta) in pargs.iter().zip(targs.iter()) {
                                if let (GenericArg::Type(pte), GenericArg::Type(tte)) = (pa, ta)
                                    && !type_expr_has_infer(pte)
                                    && let Ok(pty) =
                                        self.sema.resolve_type(pte, self.mod_id, self.self_ty)
                                {
                                    self.sema.unify_type_expr(
                                        tte,
                                        pty,
                                        &imp_block.generics,
                                        &mut ti_t,
                                        &mut ti_c,
                                        imp_mod,
                                        None,
                                    );
                                }
                            }
                            let Some(resolved_target) = self.try_resolve_under(
                                &imp_block.target,
                                imp_mod,
                                None,
                                None,
                                &ti_t,
                                &ti_c,
                            ) else {
                                continue;
                            };
                            let mut resolved_bargs = Vec::new();
                            if let Some((_, ref ti_targs)) = imp_block.trait_path {
                                for (ba, ta) in bargs.iter().zip(ti_targs.iter()) {
                                    if let (GenericArg::Type(bte), GenericArg::Type(tte)) = (ba, ta)
                                        && let Some(rty) = self.try_resolve_under(
                                            tte, imp_mod, None, None, &ti_t, &ti_c,
                                        )
                                    {
                                        resolved_bargs.push((bte.clone(), rty));
                                    }
                                }
                            }
                            if let Some((prev_t, _)) = &matched_res {
                                if *prev_t != resolved_target {
                                    ambiguous = true;
                                    break;
                                }
                            } else {
                                matched_res = Some((resolved_target, resolved_bargs));
                            }
                        }
                        if !ambiguous && let Some((target_ty, resolved_bargs)) = matched_res {
                            inf_types.insert(gp_name.clone(), target_ty);
                            for (bte, rty) in resolved_bargs {
                                self.sema.unify_type_expr(
                                    &bte,
                                    rty,
                                    &decl.generics,
                                    &mut inf_types,
                                    &mut inf_consts,
                                    tpl_mod,
                                    self_ty,
                                );
                            }
                            break;
                        }
                    }
                }
            }
            if self.nom_parser_ie.is_some() && !decl.generics.is_empty() {
                for gp in &decl.generics {
                    if let GenericParam::Type {
                        name,
                        trait_bound_args,
                        ..
                    } = gp
                        && !inf_types.contains_key(name)
                    {
                        let acc_elem_te = trait_bound_args
                            .iter()
                            .find_map(|(bp, ba)| {
                                (bp.last().map(String::as_str) == Some("Accumulate"))
                                    .then(|| match ba.first() {
                                        Some(GenericArg::Type(te)) => Some(te.clone()),
                                        _ => None,
                                    })
                                    .flatten()
                            })
                            .or_else(|| {
                                decl.where_trait_bounds.iter().find_map(|(lhs, bp, ba)| {
                                    (bp.last().map(String::as_str) == Some("Accumulate")
                                        && matches!(
                                            &lhs.kind,
                                            TypeExprKind::Path { segs, args }
                                                if segs.len() == 1 && args.is_empty() && &segs[0] == name
                                        ))
                                    .then(|| match ba.first() {
                                        Some(GenericArg::Type(te)) => Some(te.clone()),
                                        _ => None,
                                    })
                                    .flatten()
                                })
                            });
                        if let Some(elem_te) = acc_elem_te {
                            if let Some(ok_ty) = self.try_ok_hint {
                                inf_types.insert(name.clone(), ok_ty);
                            } else if let Some(elem_ty) = self.try_resolve_under(
                                &elem_te,
                                tpl_mod,
                                self_ty,
                                eff_impl_subst,
                                &inf_types,
                                &inf_consts,
                            ) {
                                let partial_acc = self.expected_partial_ty.clone().and_then(
                                    |(ep_mod, ep_te, _)| {
                                        if let TypeExprKind::Path { segs, args } = &ep_te.kind
                                            && args.len() == 1
                                            && type_expr_has_infer(&ep_te)
                                            && let Some(gid) = self
                                                .sema
                                                .resolve_generic_type_path(segs, ep_mod)
                                                .map(|g| self.unwrap_generic_type_alias(g))
                                        {
                                            self.sema
                                                .instantiate_generic_type_mono(
                                                    gid,
                                                    vec![MonoArg::Type(elem_ty)],
                                                    span,
                                                )
                                                .ok()
                                        } else {
                                            None
                                        }
                                    },
                                );
                                if let Some(pa) = partial_acc {
                                    inf_types.insert(name.clone(), pa);
                                } else if decl.name == "separated"
                                    && let Some(vgid) = self.sema.core_vec_gid()
                                    && let Ok(vty) = self.sema.instantiate_generic_type_mono(
                                        vgid,
                                        vec![MonoArg::Type(elem_ty)],
                                        span,
                                    )
                                {
                                    inf_types.insert(name.clone(), vty);
                                }
                            }
                        }
                    }
                }
            }
            if !decl.where_assoc_bounds.is_empty() || !all_where_traits.is_empty() {
                self.propagate_where_bounds(
                    &decl.where_assoc_bounds,
                    &all_where_traits,
                    &decl.generics,
                    tpl_mod,
                    self_ty,
                    eff_impl_subst,
                    &mut inf_types,
                    &mut inf_consts,
                    true,
                );
            }
        }

        for gp in &decl.generics {
            if let GenericParam::Type {
                name,
                default: None,
                ..
            } = gp
                && !inf_types.contains_key(name)
            {
                let in_params = decl.params.iter().any(|p| match p {
                    FnParam::Typed { ty, .. } => {
                        super::ast_util::type_expr_mentions_ident(ty, name)
                    }
                    FnParam::SelfParam { .. } => false,
                });
                let in_ret = decl
                    .ret
                    .as_ref()
                    .is_some_and(|r| super::ast_util::type_expr_mentions_ident(r, name));
                let in_body = decl.body.as_ref().is_some_and(|b| {
                    b.stmts
                        .iter()
                        .any(|s| super::ast_util::stmt_mentions_ident(s, name))
                        || b.tail
                            .as_deref()
                            .is_some_and(|t| super::ast_util::expr_mentions_ident(t, name))
                });
                if !in_params && !in_ret && !in_body {
                    inf_types.insert(name.clone(), TY_UNIT);
                }
            }
        }

        if !decl.generics.is_empty()
            && decl.generics.iter().any(
                |gp| matches!(gp, GenericParam::Type { name, .. } if !inf_types.contains_key(name)),
            )
        {
            fn collect_assoc_constraints(
                this: &BodyChecker<'_>,
                pte: &TypeExpr,
                aty: TypeId,
                gp_name: &str,
                tpl_mod: usize,
                out: &mut Vec<(String, TypeId)>,
            ) {
                match &pte.kind {
                    TypeExprKind::Path { segs, args }
                        if segs.len() == 2 && args.is_empty() && segs[0] == gp_name =>
                    {
                        out.push((segs[1].clone(), aty));
                    }
                    TypeExprKind::Qualified {
                        self_ty: qself,
                        assoc,
                        ..
                    } if matches!(
                        &qself.kind,
                        TypeExprKind::Path { segs, args }
                            if segs.len() == 1 && args.is_empty() && segs[0] == gp_name
                    ) =>
                    {
                        out.push((assoc.clone(), aty));
                    }
                    TypeExprKind::Ref { inner, .. } => {
                        if let Some(ai) = this.sema.types.deref_inner(aty) {
                            collect_assoc_constraints(this, inner, ai, gp_name, tpl_mod, out);
                        }
                    }
                    TypeExprKind::Tuple(elems) => {
                        if let TypeKind::Tuple(tt) = this.sema.types.get(aty).clone()
                            && elems.len() == tt.elems.len()
                        {
                            for (pe, &ae) in elems.iter().zip(tt.elems.iter()) {
                                collect_assoc_constraints(this, pe, ae, gp_name, tpl_mod, out);
                            }
                        }
                    }
                    TypeExprKind::Slice(elem) => {
                        if let TypeKind::Slice(ae) = *this.sema.types.get(aty) {
                            collect_assoc_constraints(this, elem, ae, gp_name, tpl_mod, out);
                        }
                    }
                    TypeExprKind::Array(elem, _) => {
                        if let TypeKind::Array { elem: ae, .. } = *this.sema.types.get(aty) {
                            collect_assoc_constraints(this, elem, ae, gp_name, tpl_mod, out);
                        }
                    }
                    TypeExprKind::Path { segs, args } if !args.is_empty() => {
                        if let Some(pgid) = this
                            .sema
                            .resolve_generic_type_path(segs, tpl_mod)
                            .map(|g| this.unwrap_generic_type_alias(g))
                            && let Some((agid, amargs)) =
                                this.sema.mono_type_origin.get(&aty).cloned()
                            && this.unwrap_generic_type_alias(agid) == pgid
                        {
                            let mut am_idx = 0usize;
                            for ga in args {
                                if let GenericArg::Type(ate) = ga {
                                    while let Some(MonoArg::Const(_)) = amargs.get(am_idx) {
                                        am_idx += 1;
                                    }
                                    if let Some(&MonoArg::Type(at_ty)) = amargs.get(am_idx) {
                                        collect_assoc_constraints(
                                            this, ate, at_ty, gp_name, tpl_mod, out,
                                        );
                                    }
                                    am_idx += 1;
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            for gp in &decl.generics {
                let GenericParam::Type {
                    name: gp_name,
                    trait_bounds,
                    trait_bound_args,
                    ..
                } = gp
                else {
                    continue;
                };
                if inf_types.contains_key(gp_name) {
                    continue;
                }
                let mut assoc_reqs: Vec<(String, TypeId)> = Vec::new();
                for (pte, ha_opt) in param_tes.iter().zip(checked_args.iter()) {
                    if let Some(ha) = ha_opt {
                        collect_assoc_constraints(
                            self,
                            pte,
                            ha.ty,
                            gp_name,
                            tpl_mod,
                            &mut assoc_reqs,
                        );
                    }
                }
                if assoc_reqs.is_empty() {
                    continue;
                }
                let mut bound_tids: Vec<TraitId> = Vec::new();
                for bp in trait_bounds {
                    if let Some(tid) = self.sema.resolve_trait_path(bp, tpl_mod)
                        && !bound_tids.contains(&tid)
                    {
                        bound_tids.push(tid);
                    }
                }
                for (bp, _) in trait_bound_args {
                    if let Some(tid) = self.sema.resolve_trait_path(bp, tpl_mod)
                        && !bound_tids.contains(&tid)
                    {
                        bound_tids.push(tid);
                    }
                }
                for (lhs, bp, _) in &decl.where_trait_bounds {
                    if matches!(
                        &lhs.kind,
                        TypeExprKind::Path { segs, args }
                            if segs.len() == 1 && args.is_empty() && &segs[0] == gp_name
                    ) && let Some(tid) = self.sema.resolve_trait_path(bp, tpl_mod)
                        && !bound_tids.contains(&tid)
                    {
                        bound_tids.push(tid);
                    }
                }
                let matches_all = |sema: &mut crate::rust::sema::Sema, cand: TypeId| -> bool {
                    assoc_reqs.iter().all(|(aname, aty)| {
                        bound_tids.iter().any(|&btid| {
                            sema.resolve_assoc_type(cand, Some(btid), aname) == Some(*aty)
                        }) || (bound_tids.is_empty()
                            && sema.resolve_assoc_type(cand, None, aname) == Some(*aty))
                    })
                };
                let mut scope_cands: Vec<TypeId> = Vec::new();
                for env in self.sema.subst_stack.iter().rev() {
                    for &ty in env.types.values() {
                        if !scope_cands.contains(&ty) {
                            scope_cands.push(ty);
                        }
                    }
                }
                if let Some(st) = self.self_ty
                    && !scope_cands.contains(&st)
                {
                    scope_cands.push(st);
                }
                let mut matched_scope: Option<TypeId> = None;
                let mut ambig_scope = false;
                for cand in scope_cands {
                    if matches_all(self.sema, cand) {
                        if matched_scope.is_some_and(|prev| prev != cand) {
                            ambig_scope = true;
                            break;
                        }
                        matched_scope = Some(cand);
                    }
                }
                if !ambig_scope && let Some(ty) = matched_scope {
                    inf_types.insert(gp_name.clone(), ty);
                    continue;
                }
                if !bound_tids.is_empty() {
                    self.sema.sync_trait_impl_index();
                    let first_btid = bound_tids[0];
                    let imp_idxs = self
                        .sema
                        .trait_impls_by_trait
                        .get(&first_btid)
                        .cloned()
                        .unwrap_or_default();
                    let mut matched_imp: Option<TypeId> = None;
                    let mut ambig_imp = false;
                    for idx in imp_idxs {
                        let (imp_mod, imp_target) = {
                            let ti = &self.sema.trait_impls[idx];
                            if !ti.block.generics.is_empty() {
                                continue;
                            }
                            (ti.mod_id, ti.block.target.clone())
                        };
                        let Ok(cand) = self.sema.resolve_type(&imp_target, imp_mod, None) else {
                            continue;
                        };
                        if matches_all(self.sema, cand) {
                            if matched_imp.is_some_and(|prev| prev != cand) {
                                ambig_imp = true;
                                break;
                            }
                            matched_imp = Some(cand);
                        }
                    }
                    if !ambig_imp && let Some(ty) = matched_imp {
                        inf_types.insert(gp_name.clone(), ty);
                    }
                }
            }
        }

        if !decl.generics.is_empty()
            && decl.generics.iter().any(
                |gp| matches!(gp, GenericParam::Type { name, .. } if !inf_types.contains_key(name)),
            )
        {
            if let Some(isub) = eff_impl_subst {
                self.sema.push_subst(isub.clone());
            }
            self.propagate_trait_bound_args(
                &decl.generics,
                &mut inf_types,
                &mut inf_consts,
                tpl_mod,
            );
            if eff_impl_subst.is_some() {
                self.sema.pop_subst();
            }
        }

        if self.nom_parser_ie.is_some()
            && let Some(ok_ty) = self.try_ok_hint
            && !decl.generics.is_empty()
        {
            for gp in &decl.generics {
                if let GenericParam::Type {
                    name,
                    trait_bound_args,
                    ..
                } = gp
                    && !inf_types.contains_key(name)
                {
                    let is_acc = trait_bound_args
                        .iter()
                        .any(|(bp, _)| bp.last().map(String::as_str) == Some("Accumulate"))
                        || decl.where_trait_bounds.iter().any(|(lhs, bp, _)| {
                            bp.last().map(String::as_str) == Some("Accumulate")
                                && matches!(
                                    &lhs.kind,
                                    TypeExprKind::Path { segs, args }
                                        if segs.len() == 1 && args.is_empty() && &segs[0] == name
                                )
                        });
                    if is_acc {
                        inf_types.insert(name.clone(), ok_ty);
                    }
                }
            }
        }

        if self.seed_nom_parser_generics(decl, tpl_mod, &mut inf_types) && !decl.generics.is_empty()
        {
            if let Some(isub) = eff_impl_subst {
                self.sema.push_subst(isub.clone());
            }
            self.propagate_trait_bound_args(
                &decl.generics,
                &mut inf_types,
                &mut inf_consts,
                tpl_mod,
            );
            if eff_impl_subst.is_some() {
                self.sema.pop_subst();
            }
        }

        // For `fn get_render_function<F>(...) -> impl Fn(..., F) where F: Fn(A, B) -> R + Copy`
        // where `F` is only constrained by a later call to the returned callable, instantiate `F`
        // as `&dyn Fn(A, B) -> R` (which is `Copy` and accepts both closures and fn items).
        if let Some(TypeExpr {
            kind: TypeExprKind::ImplFn(outer_fb),
            ..
        }) = &decl.ret
        {
            for gp in &decl.generics {
                let GenericParam::Type { name, fn_bound, .. } = gp else {
                    continue;
                };
                if inf_types.contains_key(name) {
                    continue;
                }
                let in_outer_params = outer_fb.params.iter().any(|op| {
                    matches!(
                        &op.kind,
                        TypeExprKind::Path { segs, args }
                            if segs.len() == 1 && args.is_empty() && &segs[0] == name
                    )
                });
                if !in_outer_params {
                    continue;
                }
                let inner_fb_opt = fn_bound.as_ref().or_else(|| {
                    decl.where_trait_bounds.iter().find_map(|(lhs, tp, ta)| {
                        if tp.len() == 1
                            && tp[0] == "__fn_bound"
                            && matches!(
                                &lhs.kind,
                                TypeExprKind::Path { segs, args }
                                    if segs.len() == 1 && args.is_empty() && &segs[0] == name
                            )
                            && let Some(GenericArg::Type(TypeExpr {
                                kind: TypeExprKind::ImplFn(fb),
                                ..
                            })) = ta.first()
                        {
                            Some(fb)
                        } else {
                            None
                        }
                    })
                });
                if let Some(inner_fb) = inner_fb_opt {
                    let mut ptys = Vec::with_capacity(inner_fb.params.len());
                    let mut ok = true;
                    for pte in &inner_fb.params {
                        if let Some(pt) = self.try_resolve_under(
                            pte,
                            tpl_mod,
                            self_ty,
                            eff_impl_subst,
                            &inf_types,
                            &inf_consts,
                        ) {
                            ptys.push(pt);
                        } else {
                            ok = false;
                            break;
                        }
                    }
                    let rty_opt = if ok {
                        match &inner_fb.ret {
                            Some(rte) => self.try_resolve_under(
                                rte,
                                tpl_mod,
                                self_ty,
                                eff_impl_subst,
                                &inf_types,
                                &inf_consts,
                            ),
                            None => Some(TY_UNIT),
                        }
                    } else {
                        None
                    };
                    if let Some(rty) = rty_opt {
                        let dyn_ty =
                            self.sema
                                .types
                                .intern_dyn_trait(crate::rust::types::DynTraitType {
                                    trait_id: usize::MAX,
                                    name: String::from("Fn"),
                                    type_args: Vec::new(),
                                    assoc_bindings: Vec::new(),
                                    fn_sig: Some((ptys, rty)),
                                });
                        let ref_dyn = self.sema.types.intern_ref(false, dyn_ty);
                        inf_types.insert(name.clone(), ref_dyn);
                    }
                }
            }
        }

        // Fallback for `Iterator::sum<S: Sum<Self::Item>>` / `product<P: Product<Self::Item>>`:
        // if an unbound type param has a `Sum<A>` or `Product<A>` bound whose arg `A` resolves
        // (e.g. `&f32`) and there is a unique concrete target type implementing `Sum<A>` / `Product<A>`,
        // infer that target type (`f32`).
        {
            let sum_tid = self.sema.core_trait_id("iter", "Sum");
            let prod_tid = self.sema.core_trait_id("iter", "Product");
            for gp in &decl.generics {
                let GenericParam::Type {
                    name,
                    trait_bound_args,
                    ..
                } = gp
                else {
                    continue;
                };
                if inf_types.contains_key(name) {
                    continue;
                }
                for (bpath, bargs) in trait_bound_args {
                    if bargs.len() != 1 {
                        continue;
                    }
                    let Some(btid) = self.sema.resolve_trait_path(bpath, tpl_mod) else {
                        continue;
                    };
                    if Some(btid) != sum_tid && Some(btid) != prod_tid {
                        continue;
                    }
                    let GenericArg::Type(arg_te) = &bargs[0] else {
                        continue;
                    };
                    let Some(item_ty) = self.try_resolve_under(
                        arg_te,
                        tpl_mod,
                        self_ty,
                        eff_impl_subst,
                        &inf_types,
                        &inf_consts,
                    ) else {
                        continue;
                    };
                    self.sema.sync_trait_impl_index();
                    let Some(idxs) = self.sema.trait_impls_by_trait.get(&btid).cloned() else {
                        continue;
                    };
                    let mut uniq: Option<TypeId> = None;
                    let mut multi = false;
                    for ti_idx in idxs {
                        let (imp_mod, imp_target, imp_targs) = {
                            let imp = &self.sema.trait_impls[ti_idx];
                            if !imp.block.generics.is_empty() {
                                continue;
                            }
                            let Some((_, ref ta)) = imp.block.trait_path else {
                                continue;
                            };
                            (imp.mod_id, imp.block.target.clone(), ta.clone())
                        };
                        let ite = if imp_targs.is_empty() {
                            &imp_target
                        } else if imp_targs.len() == 1 {
                            let GenericArg::Type(ite) = &imp_targs[0] else {
                                continue;
                            };
                            ite
                        } else {
                            continue;
                        };
                        let Ok(impl_arg_ty) = self.sema.resolve_type(ite, imp_mod, None) else {
                            continue;
                        };
                        if impl_arg_ty != item_ty {
                            continue;
                        }
                        let Ok(target_ty) = self.sema.resolve_type(&imp_target, imp_mod, None)
                        else {
                            continue;
                        };
                        if uniq.is_some_and(|u| u != target_ty) {
                            multi = true;
                            break;
                        }
                        uniq = Some(target_ty);
                    }
                    if !multi && let Some(t) = uniq {
                        inf_types.insert(name.clone(), t);
                        break;
                    }
                }
            }
        }

        let (fn_subst, fn_mono_args) = self.finalize_generic_bindings(
            &decl.name,
            &decl.generics,
            &inf_types,
            &inf_consts,
            tpl_mod,
            span,
        )?;

        let mut mono_args = Vec::with_capacity(impl_generics.len() + fn_mono_args.len());
        let mut full_subst = SubstEnv::default();
        if let Some(isub) = impl_subst {
            let mut eff_isub = isub.clone();
            let has_missing_impl_gp = impl_generics.iter().any(|gp| match gp {
                GenericParam::Type { name, .. } => {
                    !eff_isub.types.contains_key(name) && !fn_subst.types.contains_key(name)
                }
                GenericParam::Const { name, .. } => {
                    !eff_isub.consts.contains_key(name) && !fn_subst.consts.contains_key(name)
                }
            });
            if has_missing_impl_gp {
                let mut imp_inf_t = eff_isub.types.clone();
                let mut imp_inf_c = eff_isub.consts.clone();
                for (pte, ha_opt) in param_tes.iter().zip(checked_args.iter()) {
                    if let Some(ha) = ha_opt {
                        self.sema.unify_type_expr(
                            pte,
                            ha.ty,
                            impl_generics,
                            &mut imp_inf_t,
                            &mut imp_inf_c,
                            tpl_mod,
                            self_ty,
                        );
                        // Also unify desugared `f: impl Fn(...) -> O` synthetic fn-bound param
                        // in `decl.generics` against `ha.ty` to infer missing impl params like `O`.
                        if let TypeExprKind::Path { segs, args: pargs } = &pte.kind
                            && segs.len() == 1
                            && pargs.is_empty()
                            && let Some(fb) = decl.generics.iter().find_map(|g| match g {
                                GenericParam::Type {
                                    name,
                                    fn_bound: Some(fb),
                                    ..
                                } if name == &segs[0] => Some(fb.clone()),
                                _ => None,
                            })
                        {
                            let synth_te = TypeExpr {
                                kind: TypeExprKind::ImplFn(fb),
                                span: pte.span,
                            };
                            self.sema.unify_type_expr(
                                &synth_te,
                                ha.ty,
                                impl_generics,
                                &mut imp_inf_t,
                                &mut imp_inf_c,
                                tpl_mod,
                                self_ty,
                            );
                        }
                    }
                }
                if let Some(ret_te) = &decl.ret {
                    let (unify_mod, exp_rt) =
                        self.expand_type_alias_for_unify(tpl_mod, ret_te.clone());
                    if let Some(exp_ty) = expected {
                        self.sema.unify_type_expr(
                            &exp_rt,
                            exp_ty,
                            impl_generics,
                            &mut imp_inf_t,
                            &mut imp_inf_c,
                            unify_mod,
                            self_ty,
                        );
                    }
                    if let Some(try_err_ty) = self.try_err_hint
                        && let TypeExprKind::Path { segs, args: rargs } = &exp_rt.kind
                        && rargs.len() == 2
                        && let GenericArg::Type(err_te) = &rargs[1]
                        && self
                            .sema
                            .resolve_generic_type_path(segs, unify_mod)
                            .map(|g| self.unwrap_generic_type_alias(g))
                            == self.sema.core_result_gid()
                    {
                        self.sema.unify_type_expr(
                            err_te,
                            try_err_ty,
                            impl_generics,
                            &mut imp_inf_t,
                            &mut imp_inf_c,
                            unify_mod,
                            self_ty,
                        );
                    }
                }
                let still_missing = impl_generics.iter().any(|gp| match gp {
                    GenericParam::Type { name, .. } => {
                        !imp_inf_t.contains_key(name) && !fn_subst.types.contains_key(name)
                    }
                    GenericParam::Const { name, .. } => {
                        !imp_inf_c.contains_key(name) && !fn_subst.consts.contains_key(name)
                    }
                });
                if still_missing && !decl.generics.is_empty() {
                    let mut all_gens = impl_generics.to_vec();
                    all_gens.extend(decl.generics.iter().cloned());
                    let mut comb_t = imp_inf_t.clone();
                    for (k, &v) in &fn_subst.types {
                        comb_t.entry(k.clone()).or_insert(v);
                    }
                    let mut comb_c = imp_inf_c.clone();
                    for (k, &v) in &fn_subst.consts {
                        comb_c.entry(k.clone()).or_insert(v);
                    }
                    for (pte, arg_expr) in param_tes.iter().zip(args.iter()) {
                        let mut cur_e = arg_expr;
                        while let ExprKind::Unary {
                            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut | UnaryOp::Deref,
                            expr: inner,
                        } = &cur_e.kind
                        {
                            cur_e = inner;
                        }
                        let ExprKind::Path {
                            segs: asegs,
                            parent_ty_args,
                            ty_args,
                        } = &cur_e.kind
                        else {
                            continue;
                        };
                        if asegs.len() != 1 || !parent_ty_args.is_empty() || !ty_args.is_empty() {
                            continue;
                        }
                        let Some(phints) = self.param_trait_bound_hints.get(&asegs[0]).cloned()
                        else {
                            continue;
                        };
                        for gp in &decl.generics {
                            let GenericParam::Type {
                                name: fn_gp,
                                trait_bound_args,
                                ..
                            } = gp
                            else {
                                continue;
                            };
                            if trait_bound_args.is_empty()
                                || !super::ast_util::type_expr_mentions_ident(pte, fn_gp)
                            {
                                continue;
                            }
                            for (bpath, bargs) in trait_bound_args {
                                let Some(btid) = self.sema.resolve_trait_path(bpath, tpl_mod)
                                else {
                                    continue;
                                };
                                for (htid, hargs) in &phints {
                                    if *htid != btid || hargs.len() != bargs.len() {
                                        continue;
                                    }
                                    for (ga, &ht) in bargs.iter().zip(hargs.iter()) {
                                        if let GenericArg::Type(te) = ga {
                                            self.sema.unify_type_expr(
                                                te,
                                                ht,
                                                impl_generics,
                                                &mut comb_t,
                                                &mut comb_c,
                                                tpl_mod,
                                                self_ty,
                                            );
                                        }
                                    }
                                }
                            }
                        }
                    }
                    self.propagate_trait_bound_args(&all_gens, &mut comb_t, &mut comb_c, tpl_mod);
                    for gp in impl_generics {
                        match gp {
                            GenericParam::Type { name, .. } => {
                                if let Some(&v) = comb_t.get(name) {
                                    imp_inf_t.entry(name.clone()).or_insert(v);
                                }
                            }
                            GenericParam::Const { name, .. } => {
                                if let Some(&v) = comb_c.get(name) {
                                    imp_inf_c.entry(name.clone()).or_insert(v);
                                }
                            }
                        }
                    }
                }
                for (k, v) in imp_inf_t {
                    eff_isub.types.entry(k).or_insert(v);
                }
                for (k, v) in imp_inf_c {
                    eff_isub.consts.entry(k).or_insert(v);
                }
            }
            full_subst = eff_isub.clone();
            for gp in impl_generics {
                match gp {
                    GenericParam::Type { name, .. } => {
                        if let Some(&tid) = eff_isub.types.get(name) {
                            mono_args.push(MonoArg::Type(tid));
                        }
                    }
                    GenericParam::Const { name, .. } => {
                        if let Some(&(val, _)) = eff_isub.consts.get(name) {
                            mono_args.push(MonoArg::Const(val));
                        }
                    }
                }
            }
        }
        for (k, v) in fn_subst.types {
            full_subst.types.insert(k, v);
        }
        for (k, v) in fn_subst.consts {
            full_subst.consts.insert(k, v);
        }
        mono_args.extend(fn_mono_args);

        let fid = self.sema.instantiate_mono_fn(
            key,
            mono_args.clone(),
            tpl_mod,
            tpl_file,
            self_ty,
            decl,
            attrs,
            full_subst,
            span,
        )?;
        self.sema.ensure_rpit_fn_checked(fid)?;
        let sig = self.sema.fn_sigs[fid.0 as usize].clone();

        let mut hargs = Vec::with_capacity(sig.params.len());
        let arg_param_offset = if let Some((hrecv, recv_span)) = self_recv {
            let (want_ref, want_mut) = self_param_info.unwrap();
            let base_ty = self_ty.unwrap_or(hrecv.ty);
            let Some(&self_pt) = sig.params.first() else {
                return Err(RustError::new(
                    Phase::Sema,
                    span,
                    format!(
                        "method `{}` signature is missing `self` parameter",
                        decl.name
                    ),
                ));
            };
            let self_arg =
                self.coerce_self_receiver(hrecv, recv_span, base_ty, want_ref, want_mut, self_pt)?;
            hargs.push(self_arg);
            1
        } else {
            0
        };
        for (ha_opt, &pt) in checked_args
            .into_iter()
            .zip(sig.params[arg_param_offset..].iter())
        {
            hargs.push(self.coerce_expr(ha_opt.unwrap(), pt)?);
        }

        Ok(HirExpr {
            kind: HirExprKind::CallDirect {
                callee: fid,
                args: hargs,
            },
            ty: sig.ret,
            span,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn unify_partial_type_exprs(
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
        if !super::ast_util::type_expr_has_infer(conc_te) {
            if let Ok(tid) = self.sema.resolve_type(conc_te, conc_mod, self.self_ty) {
                self.sema.unify_type_expr(
                    pat_te, tid, generics, inf_types, inf_consts, pat_mod, self_ty,
                );
            }
            return;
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
                (GenericParam::Type { .. }, Some(GenericArg::Type(te)))
                    if !type_expr_has_infer(te) =>
                {
                    Some(MonoArg::Type(self.sema.resolve_type(
                        te,
                        self.mod_id,
                        self.self_ty,
                    )?))
                }
                (
                    GenericParam::Const { ty, .. },
                    Some(earg @ (GenericArg::Const(_) | GenericArg::Type(_))),
                ) if !matches!(earg, GenericArg::Type(te) if type_expr_has_infer(te)) => {
                    let cty = self.sema.resolve_type(ty, init_tpl.mod_id, None)?;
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
                    (GenericParam::Type { name, .. }, Some(MonoArg::Type(tid))) => {
                        subst.types.insert(name.clone(), *tid);
                    }
                    (GenericParam::Const { name, ty, .. }, Some(MonoArg::Const(v))) => {
                        let cty = self
                            .sema
                            .resolve_type(ty, tpl.mod_id, None)
                            .unwrap_or(TY_USIZE);
                        subst.consts.insert(name.clone(), (*v, cty));
                    }
                    (GenericParam::Type { name, .. } | GenericParam::Const { name, .. }, None) => {
                        unbound.push(name.clone());
                    }
                    _ => {}
                }
            }
            let mut next_args: Vec<Option<MonoArg>> = Vec::with_capacity(next_gens.len());
            self.sema.push_subst(subst);
            for (i, ngp) in next_gens.iter().enumerate() {
                let resolved = match (ngp, alias_args.get(i)) {
                    (GenericParam::Type { .. }, Some(GenericArg::Type(te)))
                        if !type_expr_has_infer(te)
                            && !unbound.iter().any(|u| type_expr_mentions_ident(te, u)) =>
                    {
                        self.sema
                            .resolve_type(te, tpl.mod_id, None)
                            .ok()
                            .map(MonoArg::Type)
                    }
                    (
                        GenericParam::Const { ty, .. },
                        Some(earg @ (GenericArg::Const(_) | GenericArg::Type(_))),
                    ) if !matches!(earg, GenericArg::Type(te) if type_expr_has_infer(te)) => {
                        if let Ok(cty) = self.sema.resolve_type(ty, next_mod, None) {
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

    fn wrap_fn_ref_as_zst_fndef(&mut self, fid: FnId, span: Span) -> TypeId {
        if let Some(&existing) = self.sema.fn_def_zst_types.get(&fid) {
            return existing;
        }
        let sig = self.sema.fn_sigs[fid.0 as usize].clone();
        let env_name = format!("__fndef_{}", fid.0);
        let env_ty = self
            .sema
            .types
            .push(TypeKind::Struct(alloc::rc::Rc::new(StructType {
                name: env_name.clone(),
                is_tuple: false,
                repr: Repr::default(),
                fields: Vec::new(),
                size: 0,
                align: 1,
            })));
        let env_ptr_ty = self.sema.types.intern_ref(true, env_ty);
        let cfid = FnId(self.sema.fn_sigs.len() as u32);
        let clink = format!("__rs_fndef_call_{}", cfid.0);
        let mut call_param_tys = Vec::with_capacity(sig.params.len() + 1);
        call_param_tys.push(env_ptr_ty);
        call_param_tys.extend_from_slice(&sig.params);
        self.sema.fn_sigs.push(super::super::FnSig {
            name: env_name.clone(),
            link_name: clink.clone(),
            is_exported: false,
            is_c_abi: false,
            is_inline: true,
            is_always_inline: false,
            is_noinline: false,
            is_cold: false,
            self_param: None,
            params: call_param_tys,
            ret: sig.ret,
            rpit_sig: None,
            is_rpit: false,
            needs_rpit_body: false,
        });
        let mut w_locals = Vec::with_capacity(sig.params.len() + 1);
        let mut w_params = Vec::with_capacity(sig.params.len() + 1);
        let env_lid = LocalId(0);
        w_locals.push(HirLocal {
            id: env_lid,
            name: String::from("__env"),
            ty: env_ptr_ty,
            is_mut: false,
            is_param: true,
            span,
        });
        w_params.push((env_lid, env_ptr_ty));
        let mut fwd_args = Vec::with_capacity(sig.params.len());
        for (i, &pty) in sig.params.iter().enumerate() {
            let lid = LocalId((i + 1) as u32);
            w_locals.push(HirLocal {
                id: lid,
                name: format!("__p{i}"),
                ty: pty,
                is_mut: false,
                is_param: true,
                span,
            });
            w_params.push((lid, pty));
            fwd_args.push(HirExpr {
                kind: HirExprKind::Local(lid),
                ty: pty,
                span,
            });
        }
        let fwd_call = HirExpr {
            kind: HirExprKind::CallDirect {
                callee: fid,
                args: fwd_args,
            },
            ty: sig.ret,
            span,
        };
        self.sema.completed_hir_fns.push(HirFn {
            id: cfid,
            name: env_name,
            link_name: clink,
            is_exported: false,
            is_c_abi: false,
            is_inline: true,
            is_always_inline: false,
            is_noinline: false,
            is_cold: false,
            params: w_params,
            ret: sig.ret,
            locals: w_locals,
            body: HirBlock {
                stmts: Vec::new(),
                tail: Some(Box::new(fwd_call)),
                ty: sig.ret,
                span,
            },
            async_meta: None,
            file: self.file,
            span,
        });
        self.sema.closures.insert(
            env_ty,
            super::super::ClosureInfo {
                env_ty,
                call_fn: cfid,
                plain_fn: Some(fid),
                params: sig.params,
                ret: sig.ret,
                consumes_env: false,
            },
        );
        self.sema.fn_def_zst_types.insert(fid, env_ty);
        env_ty
    }

    #[allow(clippy::too_many_arguments)]
    fn unify_fn_bound_ret(
        &mut self,
        pte: &TypeExpr,
        arg_ty: TypeId,
        generics: &[GenericParam],
        inf_types: &mut BTreeMap<String, TypeId>,
        inf_consts: &mut BTreeMap<String, (i128, TypeId)>,
        tpl_mod: usize,
        self_ty: Option<TypeId>,
        explicit_keys: &[String],
    ) {
        let mut unwrapped_arg_ty = arg_ty;
        for _ in 0..4 {
            if self.sema.closures.contains_key(&unwrapped_arg_ty)
                || matches!(self.sema.types.get(unwrapped_arg_ty), TypeKind::FnPtr(_))
                || matches!(
                    self.sema.types.get(unwrapped_arg_ty),
                    TypeKind::DynTrait(dt) if dt.fn_sig.is_some()
                )
            {
                break;
            }
            let next_ty = self
                .sema
                .types
                .deref_inner(unwrapped_arg_ty)
                .or_else(|| self.sema.box_inner_ty(unwrapped_arg_ty))
                .or_else(|| self.sema.rc_inner_ty(unwrapped_arg_ty))
                .or_else(|| {
                    self.sema
                        .mono_type_origin
                        .get(&unwrapped_arg_ty)
                        .and_then(|(g, ma)| {
                            (self.sema.generic_types[g.0 as usize].name == "Arc")
                                .then(|| match ma.first() {
                                    Some(MonoArg::Type(t)) => Some(*t),
                                    _ => None,
                                })
                                .flatten()
                        })
                })
                .or_else(|| match self.sema.types.get(unwrapped_arg_ty) {
                    TypeKind::Struct(st) if st.is_tuple && st.fields.len() == 1 => {
                        Some(st.fields[0].ty)
                    }
                    _ => None,
                });
            if let Some(nt) = next_ty {
                unwrapped_arg_ty = nt;
            } else {
                break;
            }
        }
        let (actual_params, actual_ret) = self
            .sema
            .closures
            .get(&unwrapped_arg_ty)
            .map(|cl| (cl.params.clone(), cl.ret))
            .or_else(|| match self.sema.types.get(unwrapped_arg_ty) {
                TypeKind::FnPtr(fp) => Some((fp.params.clone(), fp.ret)),
                TypeKind::DynTrait(dt) => dt.fn_sig.clone(),
                _ => None,
            })
            .unzip();
        let Some(cl_ret) = actual_ret else {
            return;
        };
        let unwrapped = match &pte.kind {
            TypeExprKind::Ref { inner, .. } => inner.as_ref(),
            _ => pte,
        };
        let fb_opt = match &unwrapped.kind {
            TypeExprKind::ImplFn(fb) => Some(fb.clone()),
            TypeExprKind::Path { segs, args: pargs } if segs.len() == 1 && pargs.is_empty() => {
                generics.iter().find_map(|g| match g {
                    GenericParam::Type {
                        name,
                        fn_bound: Some(fb),
                        ..
                    } if name == &segs[0] => Some(fb.clone()),
                    _ => None,
                })
            }
            _ => None,
        };
        if let Some(fb) = fb_opt {
            if let Some(ap) = actual_params {
                for (fbp, &apt) in fb.params.iter().zip(ap.iter()) {
                    let (umod, ute) = self.expand_type_alias_for_unify(tpl_mod, fbp.clone());
                    self.sema
                        .unify_type_expr(&ute, apt, generics, inf_types, inf_consts, umod, self_ty);
                }
            }
            if let Some(ret_te) = fb.ret.as_deref().cloned() {
                let eff_cl_ret = if fb.is_async {
                    let fut_tid = self.sema.core_future_trait_id();
                    self.sema
                        .resolve_assoc_type(cl_ret, fut_tid, "Output")
                        .unwrap_or(cl_ret)
                } else {
                    cl_ret
                };
                let (unify_mod, unify_te) = self.expand_type_alias_for_unify(tpl_mod, ret_te);
                if eff_cl_ret == TY_NEVER
                    && let TypeExprKind::Path {
                        segs: rsegs,
                        args: rargs,
                    } = &unify_te.kind
                    && rsegs.len() == 1
                    && rargs.is_empty()
                    && generics
                        .iter()
                        .any(|g| matches!(g, GenericParam::Type { name, .. } if name == &rsegs[0]))
                {
                    inf_types.entry(rsegs[0].clone()).or_insert(TY_NEVER);
                } else if (matches!(self.sema.types.get(unwrapped_arg_ty), TypeKind::FnPtr(_))
                    || matches!(
                        self.sema.types.get(unwrapped_arg_ty),
                        TypeKind::DynTrait(dt) if dt.fn_sig.is_some()
                    )
                    || self
                        .sema
                        .closures
                        .get(&unwrapped_arg_ty)
                        .is_some_and(|cl| cl.plain_fn.is_some()))
                    && eff_cl_ret != TY_NEVER
                {
                    let mut tmp_t = BTreeMap::new();
                    let mut tmp_c = BTreeMap::new();
                    self.sema.unify_type_expr(
                        &unify_te, eff_cl_ret, generics, &mut tmp_t, &mut tmp_c, unify_mod, self_ty,
                    );
                    for (k, v) in tmp_t {
                        if !explicit_keys.contains(&k) {
                            inf_types.insert(k, v);
                        } else {
                            inf_types.entry(k).or_insert(v);
                        }
                    }
                    for (k, v) in tmp_c {
                        inf_consts.entry(k).or_insert(v);
                    }
                } else {
                    self.sema.unify_type_expr(
                        &unify_te, eff_cl_ret, generics, inf_types, inf_consts, unify_mod, self_ty,
                    );
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn call_uninstantiated_assoc_fn(
        &mut self,
        imp_idx: usize,
        imp: &GenericImplTemplate,
        fdecl: &FnDecl,
        fattrs: &[Attr],
        prefilled_parent_args: &[Option<MonoArg>],
        explicit_fn_ty_args: &[GenericArg],
        args: &[Expr],
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let mut param_tes: Vec<TypeExpr> = Vec::with_capacity(fdecl.params.len());
        for p in &fdecl.params {
            match p {
                FnParam::SelfParam {
                    is_ref,
                    is_mut,
                    span: psp,
                } => {
                    let base = imp.block.target.clone();
                    param_tes.push(if *is_ref {
                        TypeExpr {
                            kind: TypeExprKind::Ref {
                                mutable: *is_mut,
                                inner: Box::new(base),
                            },
                            span: *psp,
                        }
                    } else {
                        base
                    });
                }
                FnParam::Typed { ty, .. } => {
                    param_tes.push(replace_self_type_expr(ty, &imp.block.target));
                }
            }
        }
        if args.len() != param_tes.len() {
            return Err(RustError::new(
                Phase::Sema,
                span,
                format!(
                    "function `{}` expects {} argument(s), found {}",
                    fdecl.name,
                    param_tes.len(),
                    args.len()
                ),
            ));
        }

        let mut all_generics = imp.block.generics.clone();
        all_generics.extend(fdecl.generics.iter().cloned());

        let mut inf_types = BTreeMap::new();
        let mut inf_consts = BTreeMap::new();
        if !prefilled_parent_args.is_empty()
            && let TypeExprKind::Path {
                args: target_args, ..
            } = &imp.block.target.kind
        {
            for (targ, pre_opt) in target_args.iter().zip(prefilled_parent_args.iter()) {
                match (targ, pre_opt) {
                    (GenericArg::Type(tte), Some(MonoArg::Type(resolved))) => {
                        self.sema.unify_type_expr(
                            tte,
                            *resolved,
                            &imp.block.generics,
                            &mut inf_types,
                            &mut inf_consts,
                            imp.mod_id,
                            None,
                        );
                    }
                    (
                        GenericArg::Type(TypeExpr {
                            kind: TypeExprKind::Path { segs, args: pa },
                            ..
                        }),
                        Some(MonoArg::Const(val)),
                    ) if segs.len() == 1 && pa.is_empty() => {
                        if let Some(GenericParam::Const { name, ty, .. }) =
                            imp.block.generics.iter().find(|gp| {
                                matches!(gp, GenericParam::Const { name, .. } if name == &segs[0])
                            })
                        {
                            let cty = self.sema.resolve_type(ty, imp.mod_id, None)?;
                            inf_consts.insert(name.clone(), (*val, cty));
                        }
                    }
                    _ => {}
                }
            }
        }
        self.bind_explicit_generic_args(
            &fdecl.generics,
            explicit_fn_ty_args,
            &mut inf_types,
            &mut inf_consts,
            imp.mod_id,
            span,
        )?;
        if let Some(exp_ty) = expected
            && let Some(ret_te) = &fdecl.ret
            && !crate::rust::sema::type_expr_has_impl_trait(ret_te)
        {
            let ret_replaced = replace_self_type_expr(ret_te, &imp.block.target);
            let prev_t0 = inf_types.len();
            let prev_c0 = inf_consts.len();
            self.sema.unify_type_expr(
                &ret_replaced,
                exp_ty,
                &all_generics,
                &mut inf_types,
                &mut inf_consts,
                imp.mod_id,
                None,
            );
            if inf_types.len() == prev_t0
                && inf_consts.len() == prev_c0
                && let TypeExprKind::Ref { inner, .. } = &ret_replaced.kind
                && !matches!(self.sema.types.get(exp_ty), TypeKind::Ref { .. })
            {
                self.sema.unify_type_expr(
                    inner,
                    exp_ty,
                    &all_generics,
                    &mut inf_types,
                    &mut inf_consts,
                    imp.mod_id,
                    None,
                );
            }
            // If `ret_replaced` is `&GenericType<...>` and `exp_ty` is `&[U]` (e.g.
            // `ty::List::empty() -> &RawList<(), T>` deref-coerced to `&[(Ty, Span)]`),
            // unify through `<GenericType as Deref>::Target = [T]`.
            if all_generics.iter().any(
                |gp| matches!(gp, GenericParam::Type { name, .. } if !inf_types.contains_key(name)),
            ) && let TypeExprKind::Ref {
                inner: pat_inner, ..
            } = &ret_replaced.kind
                && let TypeKind::Ref {
                    inner: exp_inner, ..
                } = self.sema.types.get(exp_ty).clone()
                && let TypeKind::Slice(exp_elem) = self.sema.types.get(exp_inner).clone()
                && let TypeExprKind::Path {
                    segs: psegs,
                    args: pargs,
                } = &pat_inner.kind
                && let Some(pgid) = self
                    .sema
                    .resolve_generic_type_path(psegs, imp.mod_id)
                    .map(|g| self.sema.unwrap_generic_type_alias(g))
            {
                let deref_tid = self.sema.core_trait_id("ops", "Deref");
                let pgid_name = self.sema.generic_types[pgid.0 as usize].name.clone();
                let deref_target_te: Option<(Vec<GenericParam>, TypeExpr)> =
                    deref_tid.and_then(|dtid| {
                        self.sema.trait_impls.iter().find_map(|ti| {
                            if ti.trait_id != Some(dtid) {
                                return None;
                            }
                            let TypeExprKind::Path {
                                segs: tsegs,
                                args: targs,
                            } = &ti.block.target.kind
                            else {
                                return None;
                            };
                            if tsegs.last().map(String::as_str) != Some(pgid_name.as_str())
                                || targs.len() != pargs.len()
                            {
                                return None;
                            }
                            let target_te =
                                ti.block.items.iter().find_map(|it| match &it.kind {
                                    ItemKind::TypeAlias { name, ty, .. } if name == "Target" => {
                                        Some(ty.clone())
                                    }
                                    _ => None,
                                })?;
                            Some((ti.block.generics.clone(), target_te))
                        })
                    });
                if let Some((ti_gens, target_te)) = deref_target_te
                    && let TypeExprKind::Slice(slice_elem_te) = &target_te.kind
                    && let TypeExprKind::Path {
                        segs: esegs,
                        args: eargs,
                    } = &slice_elem_te.kind
                    && esegs.len() == 1
                    && eargs.is_empty()
                    && let Some(ti_idx) = ti_gens.iter().position(
                        |gp| matches!(gp, GenericParam::Type { name, .. } if name == &esegs[0]),
                    )
                    && let Some(GenericArg::Type(pat_arg_te)) = pargs.get(ti_idx)
                {
                    self.sema.unify_type_expr(
                        pat_arg_te,
                        exp_elem,
                        &all_generics,
                        &mut inf_types,
                        &mut inf_consts,
                        imp.mod_id,
                        None,
                    );
                }
            }
            inf_types.retain(|pname, &mut t| {
                if !self.sema.types.is_unsized(t) {
                    return true;
                }
                // Keep unsized `T` seeded from `expected` (e.g. `NonNull<[u8]>::new_unchecked`)
                // only when `T` opts out of `Sized` via `T: ?Sized` and no parameter takes `T`
                // directly by value.
                let is_maybe_sized = all_generics.iter().any(|gp| {
                    matches!(
                        gp,
                        GenericParam::Type { name, trait_bounds, .. }
                            if name == pname
                                && trait_bounds
                                    .iter()
                                    .any(|b| b.last().map(String::as_str) == Some("?Sized"))
                    )
                });
                is_maybe_sized
                    && !param_tes.iter().any(|pte| {
                        matches!(
                            &pte.kind,
                            TypeExprKind::Path { segs, args }
                                if segs.len() == 1 && args.is_empty() && segs[0] == *pname
                        )
                    })
            });
        }
        if expected.is_none()
            && let Some((pr_mod, pr_te, pr_sub)) = self.partial_rpit_ret.clone()
            && let Some(ret_te) = &fdecl.ret
            && !crate::rust::sema::type_expr_has_impl_trait(ret_te)
        {
            fn align_ret_with_partial(
                this: &mut BodyChecker<'_>,
                ret_te: &TypeExpr,
                ret_mod: usize,
                pr_te: &TypeExpr,
                pr_mod: usize,
                pr_sub: Option<&SubstEnv>,
                all_generics: &[GenericParam],
                inf_types: &mut BTreeMap<String, TypeId>,
                inf_consts: &mut BTreeMap<String, (i128, TypeId)>,
            ) {
                if !type_expr_has_infer(pr_te)
                    && !crate::rust::sema::type_expr_has_impl_trait(pr_te)
                {
                    let resolved = if let Some(sub) = pr_sub {
                        this.sema.push_subst(sub.clone());
                        let r = this.sema.resolve_type(pr_te, pr_mod, this.self_ty).ok();
                        this.sema.pop_subst();
                        r
                    } else {
                        this.sema.resolve_type(pr_te, pr_mod, this.self_ty).ok()
                    };
                    if let Some(cty) = resolved
                        && !this.sema.types.is_unsized(cty)
                    {
                        this.sema.unify_type_expr(
                            ret_te,
                            cty,
                            all_generics,
                            inf_types,
                            inf_consts,
                            ret_mod,
                            None,
                        );
                        return;
                    }
                }
                let (rmod, exp_ret) = this.expand_type_alias_for_unify(ret_mod, ret_te.clone());
                match (&exp_ret.kind, &pr_te.kind) {
                    (
                        TypeExprKind::Path {
                            segs: rsegs,
                            args: rargs,
                        },
                        TypeExprKind::Path {
                            segs: psegs,
                            args: pargs,
                        },
                    ) if rsegs.last() == psegs.last() && rargs.len() == pargs.len() => {
                        for (ra, pa) in rargs.iter().zip(pargs.iter()) {
                            if let (GenericArg::Type(rte), GenericArg::Type(pte)) = (ra, pa) {
                                align_ret_with_partial(
                                    this,
                                    rte,
                                    rmod,
                                    pte,
                                    pr_mod,
                                    pr_sub,
                                    all_generics,
                                    inf_types,
                                    inf_consts,
                                );
                            }
                        }
                    }
                    (TypeExprKind::Tuple(rs), TypeExprKind::Tuple(ps)) if rs.len() == ps.len() => {
                        for (rte, pte) in rs.iter().zip(ps.iter()) {
                            align_ret_with_partial(
                                this,
                                rte,
                                rmod,
                                pte,
                                pr_mod,
                                pr_sub,
                                all_generics,
                                inf_types,
                                inf_consts,
                            );
                        }
                    }
                    (TypeExprKind::Ref { inner: ri, .. }, TypeExprKind::Ref { inner: pi, .. }) => {
                        align_ret_with_partial(
                            this,
                            ri,
                            rmod,
                            pi,
                            pr_mod,
                            pr_sub,
                            all_generics,
                            inf_types,
                            inf_consts,
                        );
                    }
                    _ => {}
                }
            }
            let ret_replaced = replace_self_type_expr(ret_te, &imp.block.target);
            align_ret_with_partial(
                self,
                &ret_replaced,
                imp.mod_id,
                &pr_te,
                pr_mod,
                pr_sub.as_ref(),
                &all_generics,
                &mut inf_types,
                &mut inf_consts,
            );
        }
        if expected.is_none()
            && let Some(try_ok_ty) = self.try_ok_hint
            && let Some(ret_te) = &fdecl.ret
            && !crate::rust::sema::type_expr_has_impl_trait(ret_te)
        {
            let ret_replaced = replace_self_type_expr(ret_te, &imp.block.target);
            let (unify_mod, exp_rt) = self.expand_type_alias_for_unify(imp.mod_id, ret_replaced);
            if let TypeExprKind::Path { segs, args: rargs } = &exp_rt.kind
                && !rargs.is_empty()
                && let GenericArg::Type(ok_te) = &rargs[0]
                && let Some(rgid) = self
                    .sema
                    .resolve_generic_type_path(segs, unify_mod)
                    .map(|g| self.unwrap_generic_type_alias(g))
                && (Some(rgid) == self.sema.core_result_gid()
                    || self
                        .sema
                        .mono_type_origin
                        .get(&self.ret_ty)
                        .is_some_and(|(og, _)| self.unwrap_generic_type_alias(*og) == rgid))
            {
                let prev_t = inf_types.len();
                let prev_c = inf_consts.len();
                self.sema.unify_type_expr(
                    ok_te,
                    try_ok_ty,
                    &all_generics,
                    &mut inf_types,
                    &mut inf_consts,
                    imp.mod_id,
                    None,
                );
                if inf_types.len() == prev_t
                    && inf_consts.len() == prev_c
                    && unify_mod != imp.mod_id
                {
                    self.sema.unify_type_expr(
                        ok_te,
                        try_ok_ty,
                        &all_generics,
                        &mut inf_types,
                        &mut inf_consts,
                        unify_mod,
                        None,
                    );
                }
            }
        }
        let mut box_dyn_fn_sig: Option<(Vec<TypeId>, Option<TypeId>)> = None;
        let mut box_slice_elem_hint: Option<TypeId> = None;
        let mut box_dyn_inner: Option<TypeId> = None;
        if let Some(exp_ty) = expected
            && let Some(bin) = self
                .sema
                .box_inner_ty(exp_ty)
                .or_else(|| self.sema.rc_inner_ty(exp_ty))
                .or_else(|| {
                    self.sema.pin_inner_ty(exp_ty).and_then(|pi| {
                        self.sema
                            .box_inner_ty(pi)
                            .or_else(|| self.sema.rc_inner_ty(pi))
                    })
                })
        {
            match self.sema.types.get(bin).clone() {
                TypeKind::DynTrait(dt) => {
                    if let Some((fparams, fret)) = dt.fn_sig {
                        box_dyn_fn_sig = Some((fparams, Some(fret)));
                    }
                    box_dyn_inner = Some(bin);
                }
                TypeKind::Slice(elem) => {
                    box_slice_elem_hint = Some(elem);
                }
                _ => {
                    let leaf = self.sema.types.peel_single_field_wrappers(bin);
                    if matches!(self.sema.types.get(leaf), TypeKind::DynTrait(_)) {
                        box_dyn_inner = Some(bin);
                    }
                }
            }
        }

        // Pre-seed uninferred generic params from closure arg bodies (e.g.
        // `Result::map(borrow_cow_str(d), |t| CowStr(t))` or `|t| ExtraFields { map: t }`).
        for (a, pte) in args.iter().zip(param_tes.iter()) {
            if let ExprKind::Closure {
                params: cparams,
                body: cbody,
                ..
            } = &a.kind
                && let TypeExprKind::Path {
                    segs: psegs,
                    args: pargs,
                } = &pte.kind
                && psegs.len() == 1
                && pargs.is_empty()
                && let Some(GenericParam::Type {
                    fn_bound: Some(fb), ..
                }) = all_generics
                    .iter()
                    .find(|gp| matches!(gp, GenericParam::Type { name, .. } if name == &psegs[0]))
                && fb.params.len() == cparams.len()
            {
                for (cp, fbp) in cparams.iter().zip(fb.params.iter()) {
                    if let TypeExprKind::Path {
                        segs: fpsegs,
                        args: fpargs,
                    } = &fbp.kind
                        && fpsegs.len() == 1
                        && fpargs.is_empty()
                        && !inf_types.contains_key(&fpsegs[0])
                        && !args.iter().zip(param_tes.iter()).any(|(oa, opte)| {
                            !expr_is_closure_like(oa)
                                && !super::ast_util::expr_needs_inference_hint(oa)
                                && !self.expr_has_unbound_generic_ret(oa)
                                && type_expr_mentions_ident(opte, &fpsegs[0])
                        })
                        && let PatKind::Ident {
                            name: pname,
                            subpat: None,
                            ..
                        } = &cp.pat.kind
                        && let Some(inferred_p) = self.scan_expr_for_var_hint(pname, cbody)
                        && !self.sema.types.is_unsized(inferred_p)
                    {
                        self.sema.unify_type_expr(
                            fbp,
                            inferred_p,
                            &all_generics,
                            &mut inf_types,
                            &mut inf_consts,
                            imp.mod_id,
                            None,
                        );
                    }
                }
            }
        }

        let is_deferred_fn_arg = |a: &Expr, pte: &TypeExpr| -> bool {
            if expr_is_closure_like(a) {
                return true;
            }
            if matches!(a.kind, ExprKind::Path { .. })
                && let TypeExprKind::Path { segs, args: pargs } = &pte.kind
                && segs.len() == 1
                && pargs.is_empty()
                && all_generics.iter().any(|gp| {
                    matches!(
                        gp,
                        GenericParam::Type {
                            name,
                            fn_bound: Some(_),
                            ..
                        } if name == &segs[0]
                    )
                })
            {
                return true;
            }
            false
        };
        let outer_rfo = self.arg_future_output;
        let outer_try_ok = self.try_ok_hint;
        let pending_arg0 = self.pending_arg0_hint.take();
        let mut checked_args: Vec<Option<HirExpr>> = vec![None; args.len()];
        let mut all_where_assoc = imp.block.where_assoc_bounds.clone();
        all_where_assoc.extend(fdecl.where_assoc_bounds.iter().cloned());
        let mut all_where_traits = imp.block.where_trait_bounds.clone();
        all_where_traits.extend(fdecl.where_trait_bounds.iter().cloned());
        for pass_untyped in [false, true] {
            if pass_untyped {
                self.propagate_trait_bound_args(
                    &all_generics,
                    &mut inf_types,
                    &mut inf_consts,
                    imp.mod_id,
                );
                if !all_where_assoc.is_empty() || !all_where_traits.is_empty() {
                    self.propagate_where_bounds(
                        &all_where_assoc,
                        &all_where_traits,
                        &all_generics,
                        imp.mod_id,
                        None,
                        None,
                        &mut inf_types,
                        &mut inf_consts,
                        false,
                    );
                }
            }
            for (i, (a, pte)) in args.iter().zip(param_tes.iter()).enumerate() {
                if is_deferred_fn_arg(a, pte) {
                    continue;
                }
                let is_deferred = is_untyped_num_lit(a)
                    || is_bare_none_path(a)
                    || matches!(&a.kind, ExprKind::Array(es) if es.is_empty());
                if is_deferred != pass_untyped {
                    continue;
                }
                let mut hint =
                    self.try_resolve_under(pte, imp.mod_id, None, None, &inf_types, &inf_consts);
                if hint.is_none()
                    && let ExprKind::MethodCall {
                        receiver: br,
                        method: bm,
                        ty_args: bta,
                        args: bargs,
                    } = &a.kind
                    && matches!(bm.as_str(), "borrow" | "borrow_mut")
                    && bta.is_empty()
                    && bargs.is_empty()
                    && let Some(rty) = self.quick_infer_expr_ty(br)
                {
                    let base_r = self.sema.types.deref_inner(rty).unwrap_or(rty);
                    let inner_opt = self
                        .sema
                        .rc_inner_ty(base_r)
                        .or_else(|| self.sema.box_inner_ty(base_r))
                        .or_else(|| self.peek_deref_target_ty(base_r));
                    if let Some(inner_t) = inner_opt {
                        let ref_cand = self.sema.types.intern_ref(bm == "borrow_mut", inner_t);
                        let mut tmp_t = inf_types.clone();
                        let mut tmp_c = inf_consts.clone();
                        let prev_t = tmp_t.len();
                        let prev_c = tmp_c.len();
                        self.sema.unify_type_expr(
                            pte,
                            ref_cand,
                            &all_generics,
                            &mut tmp_t,
                            &mut tmp_c,
                            imp.mod_id,
                            None,
                        );
                        if (tmp_t.len() > prev_t || tmp_c.len() > prev_c)
                            && let Some(rt) =
                                self.try_resolve_under(pte, imp.mod_id, None, None, &tmp_t, &tmp_c)
                        {
                            hint = Some(rt);
                        }
                    }
                }
                if hint.is_none() {
                    hint = self
                        .infer_empty_vec_from_into_iter_bound(
                            a,
                            pte,
                            &all_generics,
                            &all_where_assoc,
                            imp.mod_id,
                            None,
                            None,
                            &inf_types,
                            &inf_consts,
                        )
                        .or_else(|| {
                            self.infer_range_from_range_bounds_bound(
                                a,
                                pte,
                                &all_generics,
                                imp.mod_id,
                                None,
                                None,
                                &inf_types,
                                &inf_consts,
                            )
                        })
                        .or_else(|| {
                            if !is_bare_none_path(a) {
                                return None;
                            }
                            let TypeExprKind::Path { segs, args: pargs } = &pte.kind else {
                                return None;
                            };
                            if segs.len() != 1 || !pargs.is_empty() {
                                return None;
                            }
                            let GenericParam::Type {
                                trait_bound_args, ..
                            } = all_generics.iter().find(|gp| {
                                matches!(gp, GenericParam::Type { name, .. } if name == &segs[0])
                            })?
                            else {
                                return None;
                            };
                            let opt_gid = self.sema.core_option_gid()?;
                            let where_bounds_for_param = fdecl
                                .where_trait_bounds
                                .iter()
                                .filter_map(|(lhs, tpath, targs)| {
                                    matches!(
                                        &lhs.kind,
                                        TypeExprKind::Path { segs: ls, args: la }
                                            if ls.len() == 1 && la.is_empty() && ls[0] == segs[0]
                                    )
                                    .then_some((tpath, targs))
                                });
                            for (tpath, targs) in trait_bound_args
                                .iter()
                                .map(|(p, a)| (p, a))
                                .chain(where_bounds_for_param)
                            {
                                if tpath.last().map(String::as_str) == Some("Into")
                                    && let Some(GenericArg::Type(target_te)) = targs.first()
                                    && let Some(target_ty) = self.try_resolve_under(
                                        target_te,
                                        imp.mod_id,
                                        None,
                                        None,
                                        &inf_types,
                                        &inf_consts,
                                    )
                                    && self
                                        .sema
                                        .mono_type_origin
                                        .get(&target_ty)
                                        .is_some_and(|(og, _)| *og == opt_gid)
                                {
                                    return Some(target_ty);
                                }
                                if !targs.is_empty()
                                    && let Some(btid) =
                                        self.sema.resolve_trait_path(tpath, imp.mod_id)
                                {
                                    let mut resolved_targs = Vec::new();
                                    let mut ok = true;
                                    for ga in targs {
                                        if let GenericArg::Type(te) = ga {
                                            if let Some(rt) = self.try_resolve_under(
                                                te,
                                                imp.mod_id,
                                                None,
                                                None,
                                                &inf_types,
                                                &inf_consts,
                                            ) {
                                                resolved_targs.push(rt);
                                            } else {
                                                ok = false;
                                                break;
                                            }
                                        }
                                    }
                                    if ok
                                        && !resolved_targs.is_empty()
                                        && let Some(spec_ty) = self
                                            .find_unique_concrete_trait_target_with_args(
                                                opt_gid,
                                                btid,
                                                &resolved_targs,
                                            )
                                    {
                                        return Some(spec_ty);
                                    }
                                }
                            }
                            None
                        })
                        .or_else(|| {
                            // Infer target pointer type for an un-turbofished `.cast()` passed to
                            // `T: Trait<Args...>` with a unique matching pointer impl (e.g.
                            // `LcPtr::new(OPENSSL_malloc(...).cast())?` where
                            // `T: IntoPointer<*mut EVP_AEAD_CTX>`).
                            let ExprKind::MethodCall {
                                method,
                                ty_args: mta,
                                args: margs,
                                ..
                            } = &a.kind
                            else {
                                return None;
                            };
                            if method != "cast" || !mta.is_empty() || !margs.is_empty() {
                                return None;
                            }
                            let TypeExprKind::Path { segs, args: pargs } = &pte.kind else {
                                return None;
                            };
                            if segs.len() != 1 || !pargs.is_empty() {
                                return None;
                            }
                            let GenericParam::Type {
                                trait_bound_args, ..
                            } = all_generics.iter().find(|gp| {
                                matches!(gp, GenericParam::Type { name, .. } if name == &segs[0])
                            })?
                            else {
                                return None;
                            };
                            self.sema.sync_trait_impl_index();
                            let where_bounds_for_param = fdecl
                                .where_trait_bounds
                                .iter()
                                .filter_map(|(lhs, tpath, targs)| {
                                    matches!(
                                        &lhs.kind,
                                        TypeExprKind::Path { segs: ls, args: la }
                                            if ls.len() == 1 && la.is_empty() && ls[0] == segs[0]
                                    )
                                    .then_some((tpath, targs))
                                });
                            for (tpath, targs) in trait_bound_args
                                .iter()
                                .map(|(p, a)| (p, a))
                                .chain(where_bounds_for_param)
                            {
                                if targs.is_empty() {
                                    continue;
                                }
                                let Some(btid) = self.sema.resolve_trait_path(tpath, imp.mod_id)
                                else {
                                    continue;
                                };
                                let mut resolved_targs = Vec::with_capacity(targs.len());
                                let mut all_ok = true;
                                for ga in targs {
                                    if let GenericArg::Type(te) = ga {
                                        if let Some(rt) = self.try_resolve_under(
                                            te,
                                            imp.mod_id,
                                            None,
                                            None,
                                            &inf_types,
                                            &inf_consts,
                                        ) {
                                            resolved_targs.push(rt);
                                        } else {
                                            all_ok = false;
                                            break;
                                        }
                                    }
                                }
                                if !all_ok || resolved_targs.is_empty() {
                                    continue;
                                }
                                let Some(idxs) = self.sema.trait_impls_by_trait.get(&btid).cloned()
                                else {
                                    continue;
                                };
                                let mut unique_target: Option<TypeId> = None;
                                let mut multi = false;
                                for ti_idx in idxs {
                                    let imp_mod = self.sema.trait_impls[ti_idx].mod_id;
                                    let block =
                                        alloc::rc::Rc::clone(&self.sema.trait_impls[ti_idx].block);
                                    let Some((_, ref imp_targs)) = block.trait_path else {
                                        continue;
                                    };
                                    if imp_targs.len() != resolved_targs.len() {
                                        continue;
                                    }
                                    let mut c_inf_t = BTreeMap::new();
                                    let mut c_inf_c = BTreeMap::new();
                                    for (iga, &rty) in imp_targs.iter().zip(resolved_targs.iter()) {
                                        if let GenericArg::Type(ite) = iga {
                                            self.sema.unify_type_expr(
                                                ite,
                                                rty,
                                                &block.generics,
                                                &mut c_inf_t,
                                                &mut c_inf_c,
                                                imp_mod,
                                                None,
                                            );
                                        }
                                    }
                                    if let Some(cand_ty) = self.try_resolve_under(
                                        &block.target,
                                        imp_mod,
                                        None,
                                        None,
                                        &c_inf_t,
                                        &c_inf_c,
                                    ) && matches!(
                                        self.sema.types.get(cand_ty),
                                        TypeKind::Ptr { .. }
                                    ) {
                                        if unique_target.is_some_and(|u| u != cand_ty) {
                                            multi = true;
                                            break;
                                        }
                                        unique_target = Some(cand_ty);
                                    }
                                }
                                if !multi && unique_target.is_some() {
                                    return unique_target;
                                }
                            }
                            None
                        });
                }
                if hint.is_none()
                    && is_untyped_num_lit(a)
                    && let TypeExprKind::Path {
                        segs: psegs,
                        args: pargs,
                    } = &pte.kind
                    && psegs.len() == 1
                    && pargs.is_empty()
                    && let Some(GenericParam::Type {
                        trait_bound_args, ..
                    }) = all_generics.iter().find(
                        |gp| matches!(gp, GenericParam::Type { name, .. } if name == &psegs[0]),
                    )
                {
                    for (_, targs) in trait_bound_args {
                        if targs.len() == 1
                            && let GenericArg::Type(arg_te) = &targs[0]
                            && let Some(resolved_t) = self.try_resolve_under(
                                arg_te,
                                imp.mod_id,
                                None,
                                None,
                                &inf_types,
                                &inf_consts,
                            )
                            && self.sema.types.is_numeric(resolved_t)
                        {
                            hint = Some(resolved_t);
                            break;
                        }
                    }
                }
                if hint.is_none()
                    && let Some(elem) = box_slice_elem_hint
                    && let ExprKind::Array(elems) = &a.kind
                {
                    hint = Some(self.sema.types.intern_array(elem, elems.len() as u64));
                }
                if hint.is_none()
                    && let Some(bin) = box_dyn_inner
                {
                    hint = self
                        .infer_dyn_wrapper_arg_hint(a, bin)
                        .or_else(|| matches!(a.kind, ExprKind::Async { .. }).then_some(bin));
                }
                let preserve_rfo = outer_rfo.is_some()
                    && args.len() == 1
                    && matches!(fdecl.name.as_str(), "pin" | "new" | "new_unchecked")
                    && matches!(
                        &pte.kind,
                        TypeExprKind::Path { segs, args: pa }
                            if segs.len() == 1 && pa.is_empty()
                    )
                    && matches!(
                        &imp.block.target.kind,
                        TypeExprKind::Path { segs, .. }
                            if matches!(segs.last().map(String::as_str), Some("Box" | "Pin"))
                    );
                let saved_rfo = if preserve_rfo {
                    self.arg_future_output
                } else {
                    self.arg_future_output.take()
                };
                let mut tuple_slot_hir: Option<Result<HirExpr, RustError>> = None;
                if hint.is_none()
                    && let ExprKind::Tuple(outer_elems) = &a.kind
                    && !outer_elems.is_empty()
                    && outer_elems.iter().any(|oe| {
                        is_untyped_num_lit(oe)
                            || is_untyped_int_expr(oe)
                            || matches!(&oe.kind, ExprKind::Tuple(ie) if ie.iter().any(|x| is_untyped_num_lit(x) || is_untyped_int_expr(x)))
                    })
                    && let TypeExprKind::Path {
                        segs: psegs,
                        args: pargs,
                    } = &pte.kind
                    && psegs.len() == 1
                    && pargs.is_empty()
                    && let TypeExprKind::Path {
                        segs: imp_tsegs,
                        args: t_args,
                    } = &imp.block.target.kind
                    && let Some(eff_gid) = self
                        .sema
                        .resolve_generic_type_path(imp_tsegs, imp.mod_id)
                        .map(|g| self.unwrap_generic_type_alias(g))
                    && let Some(t_pos) = t_args.iter().position(|ga| {
                        matches!(
                            ga,
                            GenericArg::Type(TypeExpr {
                                kind: TypeExprKind::Path { segs: ts, args: ta },
                                ..
                            }) if ts.len() == 1 && ta.is_empty() && ts[0] == psegs[0]
                        )
                    })
                {
                    // Infer untyped integer literals inside tuple args passed to an unconstrained
                    // generic wrapper ctor (e.g. `TupleUnion::new(((1, Arc::new(a)), (1, Arc::new(b))))`)
                    // from structured trait impl targets (`impl Strategy for TupleUnion<(WA<A>, WA<B>)>`).
                    self.sema.sync_trait_impl_index();
                    let mut top_hints: Vec<Option<Option<TypeId>>> = vec![None; outer_elems.len()];
                    let mut nested_hints: Vec<Vec<Option<Option<TypeId>>>> = outer_elems
                        .iter()
                        .map(|oe| match &oe.kind {
                            ExprKind::Tuple(ie) => vec![None; ie.len()],
                            _ => Vec::new(),
                        })
                        .collect();
                    let mut any_impl = false;
                    let n_timps = self.sema.trait_impls.len();
                    for ti_idx in 0..n_timps {
                        let (ti_mod, ti_target) = {
                            let ti = &self.sema.trait_impls[ti_idx];
                            let TypeExprKind::Path {
                                segs: tsegs,
                                args: ti_args,
                            } = &ti.block.target.kind
                            else {
                                continue;
                            };
                            if ti_args.len() <= t_pos {
                                continue;
                            }
                            if self
                                .sema
                                .resolve_generic_type_path(tsegs, ti.mod_id)
                                .map(|g| self.unwrap_generic_type_alias(g))
                                != Some(eff_gid)
                            {
                                continue;
                            }
                            let GenericArg::Type(arg_te) = &ti_args[t_pos] else {
                                continue;
                            };
                            (ti.mod_id, arg_te.clone())
                        };
                        let (exp_mod, exp_te) =
                            self.expand_type_alias_for_unify(ti_mod, ti_target);
                        let TypeExprKind::Tuple(pat_elems) = &exp_te.kind else {
                            continue;
                        };
                        if pat_elems.len() != outer_elems.len() {
                            continue;
                        }
                        any_impl = true;
                        for (j, pe) in pat_elems.iter().enumerate() {
                            let (pe_mod, pe_exp) =
                                self.expand_type_alias_for_unify(exp_mod, pe.clone());
                            if let Ok(cty) = self.sema.resolve_type(&pe_exp, pe_mod, None)
                                && self.sema.types.is_int(cty)
                            {
                                top_hints[j] = match top_hints[j] {
                                    None => Some(Some(cty)),
                                    Some(Some(prev)) if prev == cty => Some(Some(cty)),
                                    _ => Some(None),
                                };
                            } else {
                                top_hints[j] = Some(None);
                            }
                            if let TypeExprKind::Tuple(inner_pats) = &pe_exp.kind
                                && inner_pats.len() == nested_hints[j].len()
                            {
                                for (k, ipe) in inner_pats.iter().enumerate() {
                                    let (ipe_mod, ipe_exp) =
                                        self.expand_type_alias_for_unify(pe_mod, ipe.clone());
                                    if let Ok(cty) =
                                        self.sema.resolve_type(&ipe_exp, ipe_mod, None)
                                        && self.sema.types.is_int(cty)
                                    {
                                        nested_hints[j][k] = match nested_hints[j][k] {
                                            None => Some(Some(cty)),
                                            Some(Some(prev)) if prev == cty => Some(Some(cty)),
                                            _ => Some(None),
                                        };
                                    } else {
                                        nested_hints[j][k] = Some(None);
                                    }
                                }
                            }
                        }
                    }
                    let has_any_useful_hint = any_impl
                        && (outer_elems.iter().enumerate().any(|(j, oe)| {
                            (is_untyped_num_lit(oe) || is_untyped_int_expr(oe))
                                && matches!(top_hints[j], Some(Some(_)))
                        }) || outer_elems.iter().enumerate().any(|(j, oe)| {
                            if let ExprKind::Tuple(ie) = &oe.kind {
                                ie.iter().enumerate().any(|(k, x)| {
                                    (is_untyped_num_lit(x) || is_untyped_int_expr(x))
                                        && matches!(nested_hints[j].get(k), Some(Some(Some(_))))
                                })
                            } else {
                                false
                            }
                        }));
                    if has_any_useful_hint {
                        let build_res = (|| -> Result<HirExpr, RustError> {
                            let mut h_outer = Vec::with_capacity(outer_elems.len());
                            let mut t_outer = Vec::with_capacity(outer_elems.len());
                            for (j, oe) in outer_elems.iter().enumerate() {
                                if let ExprKind::Tuple(ie) = &oe.kind
                                    && nested_hints[j].iter().any(|h| matches!(h, Some(Some(_))))
                                {
                                    let mut h_inner = Vec::with_capacity(ie.len());
                                    let mut t_inner = Vec::with_capacity(ie.len());
                                    for (k, x) in ie.iter().enumerate() {
                                        let xh = if is_untyped_num_lit(x) || is_untyped_int_expr(x)
                                        {
                                            nested_hints[j][k].flatten()
                                        } else {
                                            None
                                        };
                                        let hx = self.check_expr(x, xh)?;
                                        t_inner.push(hx.ty);
                                        h_inner.push(hx);
                                    }
                                    let ity = self.sema.types.intern_tuple(t_inner);
                                    t_outer.push(ity);
                                    h_outer.push(HirExpr {
                                        kind: HirExprKind::TupleInit(h_inner),
                                        ty: ity,
                                        span: oe.span,
                                    });
                                } else {
                                    let oh = if is_untyped_num_lit(oe) || is_untyped_int_expr(oe) {
                                        top_hints[j].flatten()
                                    } else {
                                        None
                                    };
                                    let ho = self.check_expr(oe, oh)?;
                                    t_outer.push(ho.ty);
                                    h_outer.push(ho);
                                }
                            }
                            let oty = self.sema.types.intern_tuple(t_outer);
                            Ok(HirExpr {
                                kind: HirExprKind::TupleInit(h_outer),
                                ty: oty,
                                span: a.span,
                            })
                        })();
                        tuple_slot_hir = Some(build_res);
                    }
                }
                let mut fn_path_csig_saved: Option<Option<(Vec<TypeId>, Option<TypeId>)>> = None;
                if hint.is_none()
                    && self.expected_closure_sig.is_none()
                    && let ExprKind::Path {
                        segs: asegs,
                        parent_ty_args: apta,
                        ty_args: ata,
                    } = &a.kind
                    && asegs.len() >= 2
                    && apta.is_empty()
                    && ata.is_empty()
                    && let TypeExprKind::Path {
                        segs: psegs,
                        args: pargs,
                    } = &pte.kind
                    && psegs.len() == 1
                    && pargs.is_empty()
                    && !inf_types.contains_key(&psegs[0])
                    && let TypeExprKind::Path {
                        segs: imp_tsegs,
                        args: imp_targs,
                    } = &imp.block.target.kind
                    && let Some(eff_gid) = self
                        .sema
                        .resolve_generic_type_path(imp_tsegs, imp.mod_id)
                        .map(|g| self.unwrap_generic_type_alias(g))
                    && let Some(f_pos) = imp_targs.iter().position(|ga| {
                        matches!(
                            ga,
                            GenericArg::Type(TypeExpr {
                                kind: TypeExprKind::Path { segs: ts, args: ta },
                                ..
                            }) if ts.len() == 1 && ta.is_empty() && ts[0] == psegs[0]
                        )
                    })
                {
                    let mut known_target_args: Vec<Option<TypeId>> =
                        Vec::with_capacity(imp_targs.len());
                    for ga in imp_targs {
                        let resolved = match ga {
                            GenericArg::Type(te) => self.try_resolve_under(
                                te,
                                imp.mod_id,
                                None,
                                None,
                                &inf_types,
                                &inf_consts,
                            ),
                            _ => None,
                        };
                        known_target_args.push(resolved);
                    }
                    if known_target_args.iter().any(Option::is_some) {
                        let n_ti = self.sema.trait_impls.len();
                        let mut found_params: Option<Vec<TypeId>> = None;
                        for ti_idx in 0..n_ti {
                            let (ti_mod, ti_gens, ti_targs) = {
                                let timp = &self.sema.trait_impls[ti_idx];
                                let TypeExprKind::Path { segs: ts, args: ta } =
                                    &timp.block.target.kind
                                else {
                                    continue;
                                };
                                if ta.len() != imp_targs.len()
                                    || self
                                        .sema
                                        .resolve_generic_type_path(ts, timp.mod_id)
                                        .map(|g| self.unwrap_generic_type_alias(g))
                                        != Some(eff_gid)
                                {
                                    continue;
                                }
                                (timp.mod_id, timp.block.generics.clone(), ta.clone())
                            };
                            let Some(GenericArg::Type(TypeExpr {
                                kind:
                                    TypeExprKind::Path {
                                        segs: fts,
                                        args: fta,
                                    },
                                ..
                            })) = ti_targs.get(f_pos)
                            else {
                                continue;
                            };
                            if fts.len() != 1 || !fta.is_empty() {
                                continue;
                            }
                            let Some(GenericParam::Type {
                                fn_bound: Some(fb), ..
                            }) = ti_gens.iter().find(|gp| {
                                matches!(gp, GenericParam::Type { name, .. } if name == &fts[0])
                            })
                            else {
                                continue;
                            };
                            if fb.params.is_empty() {
                                continue;
                            }
                            let mut ti_t = BTreeMap::new();
                            let mut ti_c = BTreeMap::new();
                            for (ta, kt_opt) in ti_targs.iter().zip(known_target_args.iter()) {
                                if let (GenericArg::Type(te), Some(kt)) = (ta, *kt_opt) {
                                    self.sema.unify_type_expr(
                                        te, kt, &ti_gens, &mut ti_t, &mut ti_c, ti_mod, None,
                                    );
                                }
                            }
                            let mut rps = Vec::with_capacity(fb.params.len());
                            let mut ok = true;
                            for fbp in &fb.params {
                                if let Some(rt) =
                                    self.try_resolve_under(fbp, ti_mod, None, None, &ti_t, &ti_c)
                                {
                                    rps.push(rt);
                                } else {
                                    ok = false;
                                    break;
                                }
                            }
                            if ok && !rps.is_empty() {
                                found_params = Some(rps);
                                break;
                            }
                        }
                        if let Some(rps) = found_params {
                            fn_path_csig_saved =
                                Some(self.expected_closure_sig.replace((rps, None)));
                        }
                    }
                }
                let ha_res = if let Some(tres) = tuple_slot_hir {
                    tres
                } else if i == 0
                    && hint.is_none()
                    && let Some(super::PendingArgHint::IterItem(item_ty)) = pending_arg0
                {
                    self.check_iter_expr_with_item_hint(a, item_ty)
                } else if hint.is_none() {
                    let mut combined_where = fdecl.where_trait_bounds.clone();
                    combined_where.extend(imp.block.where_trait_bounds.iter().cloned());
                    if let Some(tb_res) = self.try_check_trait_bound_arg_with_known_args(
                        a,
                        pte,
                        &all_generics,
                        &combined_where,
                        imp.mod_id,
                        None,
                        None,
                        &mut inf_types,
                        &mut inf_consts,
                    ) {
                        tb_res
                    } else {
                        self.check_generic_arg_expr(
                            a,
                            pte,
                            hint,
                            imp.mod_id,
                            None,
                            None,
                            &inf_types,
                            &inf_consts,
                        )
                    }
                } else {
                    self.check_generic_arg_expr(
                        a,
                        pte,
                        hint,
                        imp.mod_id,
                        None,
                        None,
                        &inf_types,
                        &inf_consts,
                    )
                };
                if let Some(prev_cs) = fn_path_csig_saved {
                    self.expected_closure_sig = prev_cs;
                }
                self.arg_future_output = saved_rfo;
                let ha = ha_res?;
                let before_u = inf_types.len();
                self.sema.unify_type_expr(
                    pte,
                    ha.ty,
                    &all_generics,
                    &mut inf_types,
                    &mut inf_consts,
                    imp.mod_id,
                    None,
                );
                if inf_types.len() == before_u
                    && let TypeExprKind::Ref { inner: p_in, .. } = &pte.kind
                    && let TypeKind::Ref { inner: a_in, .. } = self.sema.types.get(ha.ty).clone()
                    && let Some(dtid) = self.sema.core_trait_id("ops", "Deref")
                {
                    let mut cur = a_in;
                    let mut steps = 0;
                    while steps < 4 {
                        if let Some(dt) = self.sema.resolve_assoc_type(cur, Some(dtid), "Target")
                            && dt != cur
                        {
                            self.sema.unify_type_expr(
                                p_in,
                                dt,
                                &all_generics,
                                &mut inf_types,
                                &mut inf_consts,
                                imp.mod_id,
                                None,
                            );
                            if inf_types.len() > before_u {
                                break;
                            }
                            cur = dt;
                            steps += 1;
                        } else {
                            break;
                        }
                    }
                }
                checked_args[i] = Some(ha);
            }
        }
        // Propagate impl/fn trait and where associated-type bounds (e.g. `L: Iterator<Item = T>`)
        // before checking deferred closure arguments that refer to `T` (e.g. `F: Fn(&T) -> U`).
        if args
            .iter()
            .zip(param_tes.iter())
            .any(|(a, pte)| is_deferred_fn_arg(a, pte))
        {
            self.propagate_trait_bound_args(
                &all_generics,
                &mut inf_types,
                &mut inf_consts,
                imp.mod_id,
            );
            let mut pre_where_assoc = imp.block.where_assoc_bounds.clone();
            pre_where_assoc.extend(fdecl.where_assoc_bounds.iter().cloned());
            let mut pre_where_traits = imp.block.where_trait_bounds.clone();
            pre_where_traits.extend(fdecl.where_trait_bounds.iter().cloned());
            if !pre_where_assoc.is_empty() || !pre_where_traits.is_empty() {
                self.propagate_where_bounds(
                    &pre_where_assoc,
                    &pre_where_traits,
                    &all_generics,
                    imp.mod_id,
                    None,
                    None,
                    &mut inf_types,
                    &mut inf_consts,
                    false,
                );
            }
        }
        for (i, (a, pte)) in args.iter().zip(param_tes.iter()).enumerate() {
            if !is_deferred_fn_arg(a, pte) {
                continue;
            }
            let exp_hint =
                self.try_resolve_under(pte, imp.mod_id, None, None, &inf_types, &inf_consts);
            let csig = self
                .closure_hint_for_param(
                    pte,
                    &all_generics,
                    imp.mod_id,
                    None,
                    None,
                    &inf_types,
                    &inf_consts,
                    fdecl.ret.as_ref().zip(expected),
                )
                .or_else(|| {
                    let unwrapped = match &pte.kind {
                        TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                        _ => pte,
                    };
                    let TypeExprKind::Path { segs, args } = &unwrapped.kind else {
                        return None;
                    };
                    if segs.len() != 1 || !args.is_empty() {
                        return None;
                    }
                    let impl_fn_te = fdecl
                        .where_trait_bounds
                        .iter()
                        .chain(imp.block.where_trait_bounds.iter())
                        .find_map(|(lhs, tp, ta)| {
                            if tp.len() == 1
                                && tp[0] == "__fn_bound"
                                && matches!(
                                    &lhs.kind,
                                    TypeExprKind::Path { segs: lsegs, args: largs }
                                        if lsegs.len() == 1 && largs.is_empty() && lsegs[0] == segs[0]
                                )
                                && let Some(GenericArg::Type(fte)) = ta.first()
                            {
                                Some(fte)
                            } else {
                                None
                            }
                        })?;
                    self.closure_hint_for_param(
                        impl_fn_te,
                        &all_generics,
                        imp.mod_id,
                        None,
                        None,
                        &inf_types,
                        &inf_consts,
                        fdecl.ret.as_ref().zip(expected),
                    )
                })
                .or_else(|| {
                    let unwrapped = match &pte.kind {
                        TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                        _ => pte,
                    };
                    let TypeExprKind::Path { segs, args } = &unwrapped.kind else {
                        return None;
                    };
                    if segs.len() != 1 || !args.is_empty() {
                        return None;
                    }
                    for gp in &all_generics {
                        if let GenericParam::Type {
                            name,
                            assoc_bounds,
                            ..
                        } = gp
                            && name == &segs[0]
                        {
                            for (_, _, ate) in assoc_bounds {
                                if let Some(resolved_at) = self.try_resolve_under(
                                    ate,
                                    imp.mod_id,
                                    None,
                                    None,
                                    &inf_types,
                                    &inf_consts,
                                ) && let TypeKind::DynTrait(dt) =
                                    self.sema.types.get(resolved_at).clone()
                                    && let Some((ps, ret)) = dt.fn_sig
                                {
                                    return Some((ps, Some(ret)));
                                }
                            }
                        }
                    }
                    for (lhs, _, _, ate) in fdecl
                        .where_assoc_bounds
                        .iter()
                        .chain(imp.block.where_assoc_bounds.iter())
                    {
                        if matches!(
                            &lhs.kind,
                            TypeExprKind::Path { segs: lsegs, args: largs }
                                if lsegs.len() == 1 && largs.is_empty() && lsegs[0] == segs[0]
                        ) && let Some(resolved_at) = self.try_resolve_under(
                            ate,
                            imp.mod_id,
                            None,
                            None,
                            &inf_types,
                            &inf_consts,
                        ) && let TypeKind::DynTrait(dt) = self.sema.types.get(resolved_at).clone()
                            && let Some((ps, ret)) = dt.fn_sig
                        {
                            return Some((ps, Some(ret)));
                        }
                    }
                    None
                });
            let saved = self.expected_closure_sig.take();
            let saved_rfo = self.arg_future_output.take();
            let saved_prok = self.provisional_result_ok;
            let saved_prer = self.provisional_result_err;
            let fn_bound_opt: Option<&FnBound> = match &match &pte.kind {
                TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                _ => pte,
            }
            .kind
            {
                TypeExprKind::ImplFn(fb) => Some(fb),
                TypeExprKind::Path { segs, args } if segs.len() == 1 && args.is_empty() => {
                    all_generics
                        .iter()
                        .find_map(|gp| match gp {
                            GenericParam::Type {
                                name,
                                fn_bound: Some(fb),
                                ..
                            } if name == &segs[0] => Some(fb),
                            _ => None,
                        })
                        .or_else(|| {
                            fdecl
                                .where_trait_bounds
                                .iter()
                                .chain(imp.block.where_trait_bounds.iter())
                                .find_map(|(lhs, tp, ta)| {
                                    if tp.len() == 1
                                        && tp[0] == "__fn_bound"
                                        && matches!(
                                            &lhs.kind,
                                            TypeExprKind::Path { segs: ls, args: la }
                                                if ls.len() == 1 && la.is_empty() && ls[0] == segs[0]
                                        )
                                        && let Some(GenericArg::Type(TypeExpr {
                                            kind: TypeExprKind::ImplFn(fb),
                                            ..
                                        })) = ta.first()
                                    {
                                        Some(fb)
                                    } else {
                                        None
                                    }
                                })
                        })
                }
                _ => None,
            };
            if let Some(fb) = fn_bound_opt
                && let Some(ret_te) = fb.ret.as_deref()
                && let TypeExprKind::Path {
                    segs: rsegs,
                    args: rargs,
                } = &ret_te.kind
                && rsegs.last().map(String::as_str) == Some("Result")
                && rargs.len() == 2
            {
                if let GenericArg::Type(ok_te) = &rargs[0]
                    && let Some(ok_ty) = self.try_resolve_under(
                        ok_te,
                        imp.mod_id,
                        None,
                        None,
                        &inf_types,
                        &inf_consts,
                    )
                {
                    self.provisional_result_ok = Some(ok_ty);
                }
                if let GenericArg::Type(err_te) = &rargs[1]
                    && let Some(err_ty) = self.try_resolve_under(
                        err_te,
                        imp.mod_id,
                        None,
                        None,
                        &inf_types,
                        &inf_consts,
                    )
                {
                    self.provisional_result_err = Some(err_ty);
                }
            }
            let saved_matching = saved.as_ref().and_then(|(sp, sret)| {
                (sp.is_empty()
                    || matches!(
                        &a.kind,
                        ExprKind::Closure { params, .. } if params.len() == sp.len()
                    ))
                .then(|| (sp.clone(), *sret))
            });
            let (arg_inner_csig_assoc, arg_inner_err_assoc) = {
                let mut combined_where = fdecl.where_trait_bounds.clone();
                combined_where.extend(imp.block.where_trait_bounds.iter().cloned());
                self.inner_closure_hint_for_param(
                    pte,
                    &all_generics,
                    &combined_where,
                    imp.mod_id,
                    None,
                    None,
                    &inf_types,
                    &inf_consts,
                )
            };
            let saved_rpit_inner_assoc =
                arg_inner_csig_assoc.map(|ics| self.rpit_inner_fn_sig.replace(ics));
            if self.provisional_result_err.is_none()
                && let Some(err_ty) = arg_inner_err_assoc
            {
                self.provisional_result_err = Some(err_ty);
            }
            let ret_is_non_fn_rpit_a = fdecl
                .ret
                .as_ref()
                .is_some_and(|rt| matches!(&rt.kind, TypeExprKind::ImplTrait { .. }));
            self.expected_closure_sig = match (csig, saved_matching) {
                (Some((cp, None)), Some((sp, Some(sret))))
                    if !ret_is_non_fn_rpit_a && (sp.is_empty() || cp == sp) =>
                {
                    Some((cp, Some(sret)))
                }
                (Some((cp, cret)), Some((sp, sret)))
                    if !ret_is_non_fn_rpit_a && cp.is_empty() && !sp.is_empty() =>
                {
                    Some((sp, cret.or(sret)))
                }
                (Some(c), _) => Some(c),
                (None, s) => box_dyn_fn_sig
                    .clone()
                    .or(if ret_is_non_fn_rpit_a { None } else { s }),
            };
            let ha_res = if exp_hint.is_none() {
                let mut combined_where = fdecl.where_trait_bounds.clone();
                combined_where.extend(imp.block.where_trait_bounds.iter().cloned());
                if let Some(tb_res) = self.try_check_trait_bound_arg_with_known_args(
                    a,
                    pte,
                    &all_generics,
                    &combined_where,
                    imp.mod_id,
                    None,
                    None,
                    &mut inf_types,
                    &mut inf_consts,
                ) {
                    tb_res
                } else {
                    self.check_expr(a, exp_hint)
                }
            } else {
                self.check_expr(a, exp_hint)
            };
            self.provisional_result_ok = saved_prok;
            self.provisional_result_err = saved_prer;
            self.arg_future_output = saved_rfo;
            self.expected_closure_sig = saved;
            if let Some(prev_inner) = saved_rpit_inner_assoc {
                self.rpit_inner_fn_sig = prev_inner;
            }
            let ha = ha_res?;
            self.sema.unify_type_expr(
                pte,
                ha.ty,
                &all_generics,
                &mut inf_types,
                &mut inf_consts,
                imp.mod_id,
                None,
            );
            self.unify_fn_bound_ret(
                pte,
                ha.ty,
                &all_generics,
                &mut inf_types,
                &mut inf_consts,
                imp.mod_id,
                None,
                &[],
            );
            if let TypeExprKind::Path {
                segs: psegs,
                args: pargs,
            } = &match &pte.kind {
                TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                _ => pte,
            }
            .kind
                && psegs.len() == 1
                && pargs.is_empty()
                && let Some(impl_fn_te) = fdecl
                    .where_trait_bounds
                    .iter()
                    .chain(imp.block.where_trait_bounds.iter())
                    .find_map(|(lhs, tp, ta)| {
                        if tp.len() == 1
                            && tp[0] == "__fn_bound"
                            && matches!(
                                &lhs.kind,
                                TypeExprKind::Path { segs: lsegs, args: largs }
                                    if lsegs.len() == 1 && largs.is_empty() && lsegs[0] == psegs[0]
                            )
                            && let Some(GenericArg::Type(fte)) = ta.first()
                        {
                            Some(fte)
                        } else {
                            None
                        }
                    })
            {
                self.unify_fn_bound_ret(
                    impl_fn_te,
                    ha.ty,
                    &all_generics,
                    &mut inf_types,
                    &mut inf_consts,
                    imp.mod_id,
                    None,
                    &[],
                );
            }
            checked_args[i] = Some(ha);
        }

        self.propagate_trait_bound_args(&all_generics, &mut inf_types, &mut inf_consts, imp.mod_id);
        for (lhs_te, tpath, bargs) in imp
            .block
            .where_trait_bounds
            .iter()
            .chain(fdecl.where_trait_bounds.iter())
        {
            if bargs.is_empty() {
                continue;
            }
            let Some(tid) = self.sema.resolve_trait_path(tpath, imp.mod_id) else {
                continue;
            };
            let Some(bound_ty) =
                self.try_resolve_under(lhs_te, imp.mod_id, None, None, &inf_types, &inf_consts)
            else {
                continue;
            };
            if let Some(thints) = self.ty_trait_bound_hints.get(&bound_ty).cloned() {
                for (htid, hargs) in &thints {
                    if *htid != tid || hargs.len() != bargs.len() {
                        continue;
                    }
                    let compat = bargs.iter().zip(hargs.iter()).all(|(ga, &ht)| {
                        let GenericArg::Type(te) = ga else {
                            return true;
                        };
                        match self.try_resolve_under(
                            te,
                            imp.mod_id,
                            None,
                            None,
                            &inf_types,
                            &inf_consts,
                        ) {
                            Some(rt) => rt == ht,
                            None => true,
                        }
                    });
                    if compat {
                        for (ga, &ht) in bargs.iter().zip(hargs.iter()) {
                            if let GenericArg::Type(te) = ga {
                                self.sema.unify_type_expr(
                                    te,
                                    ht,
                                    &all_generics,
                                    &mut inf_types,
                                    &mut inf_consts,
                                    imp.mod_id,
                                    None,
                                );
                            }
                        }
                    }
                }
            }
        }
        let mut combined_where_assoc = imp.block.where_assoc_bounds.clone();
        combined_where_assoc.extend(fdecl.where_assoc_bounds.iter().cloned());
        let mut combined_where_traits = imp.block.where_trait_bounds.clone();
        combined_where_traits.extend(fdecl.where_trait_bounds.iter().cloned());
        if !combined_where_assoc.is_empty() || !combined_where_traits.is_empty() {
            self.propagate_where_bounds(
                &combined_where_assoc,
                &combined_where_traits,
                &all_generics,
                imp.mod_id,
                None,
                None,
                &mut inf_types,
                &mut inf_consts,
                true,
            );
        }
        if expected.is_none()
            && let Some(ref ret_te) = fdecl.ret
            && let TypeExprKind::ImplTrait { assoc_bounds, .. } = &ret_te.kind
            && let Some((_, _, raw_out_te)) =
                assoc_bounds.iter().find(|(_, aname, _)| aname == "Output")
        {
            let out_te = replace_self_type_expr(raw_out_te, &imp.block.target);
            let (unify_mod, exp_out) = self.expand_type_alias_for_unify(imp.mod_id, out_te);
            if let Some(fut_out) = outer_rfo {
                self.sema.unify_type_expr(
                    &exp_out,
                    fut_out,
                    &all_generics,
                    &mut inf_types,
                    &mut inf_consts,
                    unify_mod,
                    None,
                );
                if unify_mod != imp.mod_id
                    && let TypeExprKind::Path { segs, args: rargs } = &exp_out.kind
                    && matches!(segs.last().map(String::as_str), Some("Result" | "Option"))
                    && let Some(GenericArg::Type(ok_te)) = rargs.first()
                    && let TypeKind::Enum(et) = self.sema.types.get(fut_out).clone()
                    && let Some(ok_v) = et
                        .variants
                        .iter()
                        .find(|v| matches!(v.name.as_str(), "Ok" | "Some") && v.fields.len() == 1)
                {
                    self.sema.unify_type_expr(
                        ok_te,
                        ok_v.fields[0].ty,
                        &all_generics,
                        &mut inf_types,
                        &mut inf_consts,
                        imp.mod_id,
                        None,
                    );
                }
            }
            if let Some(ok_ty) = outer_try_ok
                && let TypeExprKind::Path { segs, args: rargs } = &exp_out.kind
                && matches!(segs.last().map(String::as_str), Some("Result" | "Option"))
                && let Some(GenericArg::Type(ok_te)) = rargs.first()
            {
                let before = inf_types.len() + inf_consts.len();
                self.sema.unify_type_expr(
                    ok_te,
                    ok_ty,
                    &all_generics,
                    &mut inf_types,
                    &mut inf_consts,
                    imp.mod_id,
                    None,
                );
                if inf_types.len() + inf_consts.len() == before && unify_mod != imp.mod_id {
                    self.sema.unify_type_expr(
                        ok_te,
                        ok_ty,
                        &all_generics,
                        &mut inf_types,
                        &mut inf_consts,
                        unify_mod,
                        None,
                    );
                }
            }
        }
        if let Some(exp_ty) = expected
            && let Some(ref ret_te) = fdecl.ret
        {
            let eff_ret = replace_self_type_expr(ret_te, &imp.block.target);
            self.infer_ret_via_deref_target(
                &eff_ret,
                exp_ty,
                &all_generics,
                imp.mod_id,
                None,
                &mut inf_types,
                &mut inf_consts,
            );
        }
        if !fdecl.where_assoc_bounds.is_empty() || !fdecl.where_trait_bounds.is_empty() {
            self.propagate_where_bounds(
                &fdecl.where_assoc_bounds,
                &fdecl.where_trait_bounds,
                &all_generics,
                imp.mod_id,
                None,
                None,
                &mut inf_types,
                &mut inf_consts,
                true,
            );
        }
        // Fill still-unbound impl generic parameters from defaults declared on the target
        // struct/enum definition (e.g. `struct Builder<'a, S = (), V = BubbleSortValidator>`).
        if let TypeExprKind::Path {
            segs: tsegs,
            args: targs,
        } = &imp.block.target.kind
            && let Some(raw_tgid) = self.sema.resolve_generic_type_path(tsegs, imp.mod_id)
        {
            let eff_tgid = self.unwrap_generic_type_alias(raw_tgid);
            let (gt_mod, gt_gens) = {
                let gt = &self.sema.generic_types[eff_tgid.0 as usize];
                (gt.mod_id, gt.generics.clone())
            };
            for (ta, gt_gp) in targs.iter().zip(gt_gens.iter()) {
                if let (
                    GenericArg::Type(TypeExpr {
                        kind: TypeExprKind::Path { segs: ps, args: pa },
                        ..
                    }),
                    GenericParam::Type {
                        default: Some(def_te),
                        ..
                    },
                ) = (ta, gt_gp)
                    && ps.len() == 1
                    && pa.is_empty()
                    && !inf_types.contains_key(&ps[0])
                {
                    self.sema.push_subst(SubstEnv {
                        types: inf_types.clone(),
                        consts: inf_consts.clone(),
                        ..SubstEnv::default()
                    });
                    let def_r = self.sema.resolve_type(def_te, gt_mod, None).ok();
                    self.sema.pop_subst();
                    if let Some(dt) = def_r {
                        inf_types.insert(ps[0].clone(), dt);
                    }
                }
            }
            // Infer remaining error type param `E` on local serde deserializers such as
            // `SeqDeserializer::new(content)` / `MapDeserializer::new(content)` from the
            // enclosing `Result<_, E>` return type via `type Error = E;`.
            if all_generics.iter().any(
                |gp| matches!(gp, GenericParam::Type { name, .. } if !inf_types.contains_key(name)),
            ) {
                let ret_err = self.provisional_result_err.or_else(|| {
                    match self.sema.types.get(self.ret_ty) {
                        TypeKind::Enum(et) => et
                            .variants
                            .iter()
                            .find(|v| v.name == "Err" && v.fields.len() == 1)
                            .map(|v| v.fields[0].ty),
                        _ => None,
                    }
                });
                if let Some(re) = ret_err {
                    let n_ti = self.sema.trait_impls.len();
                    for ti in 0..n_ti {
                        let (imp_mod, imp_gens, imp_target, err_te) = {
                            let timp = &self.sema.trait_impls[ti];
                            let TypeExprKind::Path {
                                segs: t_segs,
                                args: t_args,
                            } = &timp.block.target.kind
                            else {
                                continue;
                            };
                            if t_args.is_empty()
                                || self
                                    .sema
                                    .resolve_generic_type_path(t_segs, timp.mod_id)
                                    .map(|g| self.unwrap_generic_type_alias(g))
                                    != Some(eff_tgid)
                            {
                                continue;
                            }
                            let Some(ete) = timp.block.items.iter().find_map(|it| match &it.kind {
                                ItemKind::TypeAlias { name, ty, .. } if name == "Error" => {
                                    Some(ty.clone())
                                }
                                _ => None,
                            }) else {
                                continue;
                            };
                            (
                                timp.mod_id,
                                timp.block.generics.clone(),
                                timp.block.target.clone(),
                                ete,
                            )
                        };
                        let mut timp_t = BTreeMap::new();
                        let mut timp_c = BTreeMap::new();
                        self.sema.unify_type_expr(
                            &err_te,
                            re,
                            &imp_gens,
                            &mut timp_t,
                            &mut timp_c,
                            imp_mod,
                            None,
                        );
                        if let TypeExprKind::Path { args: ti_args, .. } = &imp_target.kind {
                            for (ta, ti_arg) in targs.iter().zip(ti_args.iter()) {
                                if let (
                                    GenericArg::Type(TypeExpr {
                                        kind: TypeExprKind::Path { segs: ps, args: pa },
                                        ..
                                    }),
                                    GenericArg::Type(ti_te),
                                ) = (ta, ti_arg)
                                    && ps.len() == 1
                                    && pa.is_empty()
                                    && !inf_types.contains_key(&ps[0])
                                    && let Some(rt) = self.try_resolve_under(
                                        ti_te, imp_mod, None, None, &timp_t, &timp_c,
                                    )
                                {
                                    inf_types.insert(ps[0].clone(), rt);
                                }
                            }
                        }
                    }
                }
            }
            if all_generics.iter().any(|gp| match gp {
                GenericParam::Type { name, .. } => !inf_types.contains_key(name),
                GenericParam::Const { name, .. } => !inf_consts.contains_key(name),
            }) && let Some((req_tid, req_args)) = self.expected_iter_elem_trait_bound.clone()
                && let TypeExprKind::Path { args: targs, .. } = &imp.block.target.kind
                && !targs.is_empty()
            {
                self.sema.sync_trait_impl_index();
                if let Some(req_impls) = self.sema.trait_impls_by_trait.get(&req_tid).cloned() {
                    // Direct impl: `eff_tgid<...> : ReqTrait<req_args...>` (e.g. `EmptyElement<Coord, DB>: Drawable<DB>`).
                    for ti in &req_impls {
                        let (d_mod, d_gens, d_target, d_targs) = {
                            let timp = &self.sema.trait_impls[*ti];
                            let TypeExprKind::Path { segs: ds, args: da } = &timp.block.target.kind
                            else {
                                continue;
                            };
                            if da.is_empty()
                                || self
                                    .sema
                                    .resolve_generic_type_path(ds, timp.mod_id)
                                    .map(|g| self.unwrap_generic_type_alias(g))
                                    != Some(eff_tgid)
                            {
                                continue;
                            }
                            let Some((_, ref d_ta)) = timp.block.trait_path else {
                                continue;
                            };
                            (
                                timp.mod_id,
                                timp.block.generics.clone(),
                                timp.block.target.clone(),
                                d_ta.clone(),
                            )
                        };
                        let mut d_t = BTreeMap::new();
                        let mut d_c = BTreeMap::new();
                        for (ga, req_opt) in d_targs.iter().zip(req_args.iter()) {
                            if let (GenericArg::Type(te), Some(rt)) = (ga, *req_opt) {
                                self.sema.unify_type_expr(
                                    te, rt, &d_gens, &mut d_t, &mut d_c, d_mod, None,
                                );
                            }
                        }
                        if let TypeExprKind::Path {
                            args: d_targ_args, ..
                        } = &d_target.kind
                        {
                            for (ta, d_arg) in targs.iter().zip(d_targ_args.iter()) {
                                if let (GenericArg::Type(ta_te), GenericArg::Type(d_te)) =
                                    (ta, d_arg)
                                    && let Some(rt) =
                                        self.try_resolve_under(d_te, d_mod, None, None, &d_t, &d_c)
                                {
                                    self.sema.unify_type_expr(
                                        ta_te,
                                        rt,
                                        &all_generics,
                                        &mut inf_types,
                                        &mut inf_consts,
                                        imp.mod_id,
                                        None,
                                    );
                                }
                            }
                        }
                    }
                    // Indirect impl via `Iterator::Item`: `eff_tgid<...> : Iterator<Item = ItemG<...>>`
                    // where `ItemG<...> : ReqTrait<req_args...>` (e.g. `LineSeries<DB, Coord>`).
                    if all_generics.iter().any(|gp| match gp {
                        GenericParam::Type { name, .. } => !inf_types.contains_key(name),
                        GenericParam::Const { name, .. } => !inf_consts.contains_key(name),
                    }) && let Some(iter_tid) = self.sema.core_trait_id("iter", "Iterator")
                        && let Some(iter_impls) =
                            self.sema.trait_impls_by_trait.get(&iter_tid).cloned()
                    {
                        for iti in iter_impls {
                            let (it_mod, it_gens, it_target, item_te) = {
                                let timp = &self.sema.trait_impls[iti];
                                let TypeExprKind::Path {
                                    segs: its,
                                    args: ita,
                                } = &timp.block.target.kind
                                else {
                                    continue;
                                };
                                if ita.is_empty()
                                    || self
                                        .sema
                                        .resolve_generic_type_path(its, timp.mod_id)
                                        .map(|g| self.unwrap_generic_type_alias(g))
                                        != Some(eff_tgid)
                                {
                                    continue;
                                }
                                let Some(ite) =
                                    timp.block.items.iter().find_map(|it| match &it.kind {
                                        ItemKind::TypeAlias { name, ty, .. } if name == "Item" => {
                                            Some(ty.clone())
                                        }
                                        _ => None,
                                    })
                                else {
                                    continue;
                                };
                                (
                                    timp.mod_id,
                                    timp.block.generics.clone(),
                                    timp.block.target.clone(),
                                    ite,
                                )
                            };
                            let TypeExprKind::Path {
                                segs: item_segs,
                                args: item_args,
                            } = &item_te.kind
                            else {
                                continue;
                            };
                            let Some(item_gid) = self
                                .sema
                                .resolve_generic_type_path(item_segs, it_mod)
                                .map(|g| self.unwrap_generic_type_alias(g))
                            else {
                                continue;
                            };
                            for ti in &req_impls {
                                let (d_mod, d_gens, d_target, d_targs) = {
                                    let timp = &self.sema.trait_impls[*ti];
                                    let TypeExprKind::Path { segs: ds, args: da } =
                                        &timp.block.target.kind
                                    else {
                                        continue;
                                    };
                                    if da.is_empty()
                                        || self
                                            .sema
                                            .resolve_generic_type_path(ds, timp.mod_id)
                                            .map(|g| self.unwrap_generic_type_alias(g))
                                            != Some(item_gid)
                                    {
                                        continue;
                                    }
                                    let Some((_, ref d_ta)) = timp.block.trait_path else {
                                        continue;
                                    };
                                    (
                                        timp.mod_id,
                                        timp.block.generics.clone(),
                                        timp.block.target.clone(),
                                        d_ta.clone(),
                                    )
                                };
                                let mut d_t = BTreeMap::new();
                                let mut d_c = BTreeMap::new();
                                for (ga, req_opt) in d_targs.iter().zip(req_args.iter()) {
                                    if let (GenericArg::Type(te), Some(rt)) = (ga, *req_opt) {
                                        self.sema.unify_type_expr(
                                            te, rt, &d_gens, &mut d_t, &mut d_c, d_mod, None,
                                        );
                                    }
                                }
                                let mut it_t = BTreeMap::new();
                                let mut it_c = BTreeMap::new();
                                if let TypeExprKind::Path {
                                    args: d_targ_args, ..
                                } = &d_target.kind
                                {
                                    for (iarg, d_arg) in item_args.iter().zip(d_targ_args.iter()) {
                                        if let (GenericArg::Type(i_te), GenericArg::Type(d_te)) =
                                            (iarg, d_arg)
                                            && let Some(rt) = self.try_resolve_under(
                                                d_te, d_mod, None, None, &d_t, &d_c,
                                            )
                                        {
                                            self.sema.unify_type_expr(
                                                i_te, rt, &it_gens, &mut it_t, &mut it_c, it_mod,
                                                None,
                                            );
                                        }
                                    }
                                }
                                if let TypeExprKind::Path {
                                    args: it_targ_args, ..
                                } = &it_target.kind
                                {
                                    for (ta, it_arg) in targs.iter().zip(it_targ_args.iter()) {
                                        if let (GenericArg::Type(ta_te), GenericArg::Type(it_te)) =
                                            (ta, it_arg)
                                            && let Some(rt) = self.try_resolve_under(
                                                it_te, it_mod, None, None, &it_t, &it_c,
                                            )
                                        {
                                            self.sema.unify_type_expr(
                                                ta_te,
                                                rt,
                                                &all_generics,
                                                &mut inf_types,
                                                &mut inf_consts,
                                                imp.mod_id,
                                                None,
                                            );
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if all_generics.iter().any(|gp| match gp {
                GenericParam::Type { name, .. } => !inf_types.contains_key(name),
                GenericParam::Const { name, .. } => !inf_consts.contains_key(name),
            }) && let TypeExprKind::Path { args: targs, .. } = &imp.block.target.kind
                && !targs.is_empty()
            {
                let mut target_assocs: Vec<(Option<TraitId>, String, TypeId)> = Vec::new();
                if let Some(item_ty) = self.rpit_iter_item
                    && (expected.is_none() || self.rpit_iter_wrapped)
                {
                    target_assocs.push((
                        self.sema.core_trait_id("iter", "Iterator"),
                        String::from("Item"),
                        item_ty,
                    ));
                }
                if let Some((ep_mod, ep_te, ep_sub)) =
                    self.expected_partial_ty.clone().or_else(|| {
                        (self.scopes.len() <= 2)
                            .then(|| self.partial_rpit_ret.clone())
                            .flatten()
                    })
                    && let TypeExprKind::ImplTrait { assoc_bounds, .. } = &ep_te.kind
                {
                    for (ab_path, ab_name, ab_rhs) in assoc_bounds {
                        let req_tid = self.sema.resolve_trait_path(ab_path, ep_mod);
                        let saved_sub = core::mem::take(&mut self.sema.subst_stack);
                        if let Some(sub) = ep_sub.as_ref() {
                            self.sema.subst_stack.push(sub.clone());
                        }
                        let rhs_ty = self.sema.resolve_type(ab_rhs, ep_mod, self.self_ty).ok();
                        self.sema.subst_stack = saved_sub;
                        if let Some(rhs_ty) = rhs_ty {
                            target_assocs.push((req_tid, ab_name.clone(), rhs_ty));
                        }
                    }
                }
                for (req_tid, ab_name, rhs_ty) in target_assocs {
                    let n_ti = self.sema.trait_impls.len();
                    for ti in 0..n_ti {
                        let (imp_mod_ti, imp_gens_ti, imp_target_ti, assoc_te) = {
                            let timp = &self.sema.trait_impls[ti];
                            if let Some(rtid) = req_tid
                                && timp.trait_id != Some(rtid)
                            {
                                continue;
                            }
                            let TypeExprKind::Path {
                                segs: t_segs,
                                args: t_args,
                            } = &timp.block.target.kind
                            else {
                                continue;
                            };
                            if t_args.is_empty()
                                || self
                                    .sema
                                    .resolve_generic_type_path(t_segs, timp.mod_id)
                                    .map(|g| self.unwrap_generic_type_alias(g))
                                    != Some(eff_tgid)
                            {
                                continue;
                            }
                            let Some(ate) = timp.block.items.iter().find_map(|it| match &it.kind {
                                ItemKind::TypeAlias { name, ty, .. } if name == &ab_name => {
                                    Some(ty.clone())
                                }
                                _ => None,
                            }) else {
                                continue;
                            };
                            (
                                timp.mod_id,
                                timp.block.generics.clone(),
                                timp.block.target.clone(),
                                ate,
                            )
                        };
                        let mut timp_t = BTreeMap::new();
                        let mut timp_c = BTreeMap::new();
                        self.sema.unify_type_expr(
                            &assoc_te,
                            rhs_ty,
                            &imp_gens_ti,
                            &mut timp_t,
                            &mut timp_c,
                            imp_mod_ti,
                            None,
                        );
                        if self
                            .try_resolve_under(&assoc_te, imp_mod_ti, None, None, &timp_t, &timp_c)
                            != Some(rhs_ty)
                        {
                            continue;
                        }
                        if let TypeExprKind::Path { args: ti_args, .. } = &imp_target_ti.kind {
                            for (ta, ti_arg) in targs.iter().zip(ti_args.iter()) {
                                if let (
                                    GenericArg::Type(TypeExpr {
                                        kind: TypeExprKind::Path { segs: ps, args: pa },
                                        ..
                                    }),
                                    GenericArg::Type(ti_te),
                                ) = (ta, ti_arg)
                                    && ps.len() == 1
                                    && pa.is_empty()
                                    && !inf_types.contains_key(&ps[0])
                                    && let Some(rt) = self.try_resolve_under(
                                        ti_te, imp_mod_ti, None, None, &timp_t, &timp_c,
                                    )
                                {
                                    inf_types.insert(ps[0].clone(), rt);
                                }
                            }
                        }
                    }
                }
            }
        }
        let (full_subst, mono_args) = self.finalize_generic_bindings(
            &fdecl.name,
            &all_generics,
            &inf_types,
            &inf_consts,
            imp.mod_id,
            span,
        )?;
        self.sema.push_subst(full_subst.clone());
        let target_res = self.sema.resolve_type(&imp.block.target, imp.mod_id, None);
        self.sema.pop_subst();
        let target_ty = target_res?;

        let fid = self.sema.instantiate_mono_fn(
            MonoFnKey::ImplMethod {
                impl_idx: imp_idx,
                method_name: fdecl.name.clone(),
            },
            mono_args,
            imp.mod_id,
            imp.file,
            Some(target_ty),
            fdecl,
            fattrs,
            full_subst,
            span,
        )?;
        self.sema.ensure_rpit_fn_checked(fid)?;
        let sig = self.sema.fn_sigs[fid.0 as usize].clone();

        let mut hargs = Vec::with_capacity(args.len());
        for (ha_opt, &pt) in checked_args.into_iter().zip(sig.params.iter()) {
            hargs.push(self.coerce_expr(ha_opt.unwrap(), pt)?);
        }
        Ok(HirExpr {
            kind: HirExprKind::CallDirect {
                callee: fid,
                args: hargs,
            },
            ty: sig.ret,
            span,
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn instantiate_trait_method_direct(
        &mut self,
        impl_idx: usize,
        impl_subst: SubstEnv,
        fdecl: &FnDecl,
        fattrs: &[Attr],
        fn_mod: usize,
        fn_file: FileId,
        target_self: TypeId,
        method_name: &str,
        span: Span,
    ) -> Result<FnId, RustError> {
        let impl_generics = self.sema.trait_impls[impl_idx].block.generics.clone();
        let mut mono_args = Vec::with_capacity(impl_generics.len() + fdecl.generics.len());
        for gp in impl_generics.iter().chain(fdecl.generics.iter()) {
            match gp {
                GenericParam::Type { name, .. } => {
                    if let Some(&tid) = impl_subst.types.get(name) {
                        mono_args.push(MonoArg::Type(tid));
                    }
                }
                GenericParam::Const { name, .. } => {
                    if let Some(&(val, _)) = impl_subst.consts.get(name) {
                        mono_args.push(MonoArg::Const(val));
                    }
                }
            }
        }
        let fid = self.sema.instantiate_mono_fn(
            MonoFnKey::TraitMethod {
                impl_idx,
                method_name: String::from(method_name),
            },
            mono_args,
            fn_mod,
            fn_file,
            Some(target_self),
            fdecl,
            fattrs,
            impl_subst,
            span,
        )?;
        self.sema.ensure_rpit_fn_checked(fid)?;
        Ok(fid)
    }

    #[allow(clippy::too_many_arguments)]
    fn solve_where_trait_bound_fwd(
        &mut self,
        lhs_ty: TypeId,
        req_tid: TraitId,
        known_targs: &[Option<MonoArg>],
        depth: u32,
    ) -> Option<Vec<Option<MonoArg>>> {
        if depth > 3 {
            return None;
        }
        self.sema.sync_trait_impl_index();
        let cand_idxs = self.sema.collect_trait_impl_candidates(req_tid, lhs_ty);
        if cand_idxs.is_empty() {
            return None;
        }
        let tr_mod = self.sema.traits[req_tid.0 as usize].mod_id;
        let tr_gens = self.sema.traits[req_tid.0 as usize].decl.generics.clone();
        let mut unique_match: Option<Vec<Option<MonoArg>>> = if known_targs.len() == 1
            && known_targs[0].is_none()
            && matches!(
                self.sema.types.get(lhs_ty),
                TypeKind::Bool
                    | TypeKind::Char
                    | TypeKind::Int(_)
                    | TypeKind::Float(_)
                    | TypeKind::Str
            )
            && (Some(req_tid) == self.sema.core_trait_id("cmp", "PartialEq")
                || Some(req_tid) == self.sema.core_trait_id("cmp", "PartialOrd"))
        {
            Some(vec![Some(MonoArg::Type(lhs_ty))])
        } else {
            None
        };
        for idx in cand_idxs {
            let imp = self.sema.trait_impls[idx].clone();
            let Some((_, ref imp_targs)) = imp.block.trait_path else {
                continue;
            };
            if imp_targs.len() > known_targs.len()
                || known_targs.len() > tr_gens.len()
                || (imp_targs.len() < known_targs.len()
                    && !(imp_targs.len()..known_targs.len()).all(|k| {
                        matches!(
                            tr_gens.get(k),
                            Some(GenericParam::Type {
                                default: Some(_),
                                ..
                            })
                        )
                    }))
                || imp_targs.iter().any(|ga| matches!(ga, GenericArg::Type(te) if super::super::type_expr_has_impl_trait(te)))
            {
                continue;
            }
            let mut imp_inf_t = BTreeMap::new();
            let mut imp_inf_c = BTreeMap::new();
            self.sema.unify_type_expr(
                &imp.block.target,
                lhs_ty,
                &imp.block.generics,
                &mut imp_inf_t,
                &mut imp_inf_c,
                imp.mod_id,
                None,
            );
            if self.try_resolve_under(
                &imp.block.target,
                imp.mod_id,
                None,
                None,
                &imp_inf_t,
                &imp_inf_c,
            ) != Some(lhs_ty)
            {
                continue;
            }
            for (ia, kt) in imp_targs.iter().zip(known_targs.iter()) {
                match (ia, kt) {
                    (GenericArg::Type(ite), Some(MonoArg::Type(rt))) => {
                        self.sema.unify_type_expr(
                            ite,
                            *rt,
                            &imp.block.generics,
                            &mut imp_inf_t,
                            &mut imp_inf_c,
                            imp.mod_id,
                            Some(lhs_ty),
                        );
                    }
                    (_, Some(MonoArg::Const(rv))) => {
                        let cname = match ia {
                            GenericArg::Type(TypeExpr {
                                kind: TypeExprKind::Path { segs, args },
                                ..
                            }) if segs.len() == 1 && args.is_empty() => Some(segs[0].as_str()),
                            GenericArg::Const(Expr {
                                kind: ExprKind::Path { segs, .. },
                                ..
                            }) if segs.len() == 1 => Some(segs[0].as_str()),
                            _ => None,
                        };
                        if let Some(cname) = cname && let Some(GenericParam::Const {
                            ty: cty_te,
                            ..
                        }) = imp.block.generics.iter().find(
                            |gp| matches!(gp, GenericParam::Const { name, .. } if name == cname),
                        ) {
                            let cty = self
                                .try_resolve_under(
                                    cty_te,
                                    imp.mod_id,
                                    Some(lhs_ty),
                                    None,
                                    &imp_inf_t,
                                    &imp_inf_c,
                                )
                                .unwrap_or(TY_I128);
                            imp_inf_c.insert(String::from(cname), (*rv, cty));
                        }
                    }
                    _ => {}
                }
            }
            let mut all_known_match = true;
            for (gidx, (ia, kt)) in imp_targs.iter().zip(known_targs.iter()).enumerate() {
                match (ia, kt) {
                    (GenericArg::Type(ite), Some(MonoArg::Type(rt))) => {
                        if let Some(r) = self.try_resolve_under(
                            ite,
                            imp.mod_id,
                            Some(lhs_ty),
                            None,
                            &imp_inf_t,
                            &imp_inf_c,
                        ) && r != *rt
                        {
                            all_known_match = false;
                            break;
                        }
                    }
                    (_, Some(MonoArg::Const(rv))) => {
                        let cty = match tr_gens.get(gidx) {
                            Some(GenericParam::Const { ty: cty_te, .. }) => self
                                .sema
                                .resolve_type(cty_te, tr_mod, None)
                                .unwrap_or(TY_I128),
                            _ => TY_I128,
                        };
                        self.sema.push_subst(SubstEnv {
                            types: imp_inf_t.clone(),
                            consts: imp_inf_c.clone(),
                            ..SubstEnv::default()
                        });
                        let ev = self.sema.eval_generic_const_arg(
                            ia,
                            cty,
                            imp.mod_id,
                            Some(lhs_ty),
                            Span::DUMMY,
                        );
                        self.sema.pop_subst();
                        if ev.ok() != Some(*rv) {
                            all_known_match = false;
                            break;
                        }
                    }
                    _ => {}
                }
            }
            if !all_known_match {
                continue;
            }
            // Solve nested `where` trait bounds (and inline generic trait bounds) on this impl
            // when some impl generic params are still unbound (e.g. `impl<T, R> MessageEncode<T, R>
            // for TableEncoder where T: StructEncodeMetadata<R>`).
            let any_unbound = imp.block.generics.iter().any(|gp| match gp {
                GenericParam::Type { name, .. } => !imp_inf_t.contains_key(name),
                GenericParam::Const { name, .. } => !imp_inf_c.contains_key(name),
            });
            if any_unbound && depth < 3 {
                let mut nested_bounds: Vec<(TypeExpr, Vec<String>, Vec<GenericArg>)> =
                    imp.block.where_trait_bounds.clone();
                for gp in &imp.block.generics {
                    if let GenericParam::Type {
                        name,
                        trait_bound_args,
                        ..
                    } = gp
                    {
                        for (bp, ba) in trait_bound_args {
                            nested_bounds.push((
                                TypeExpr {
                                    kind: TypeExprKind::Path {
                                        segs: vec![name.clone()],
                                        args: Vec::new(),
                                    },
                                    span: Span::DUMMY,
                                },
                                bp.clone(),
                                ba.clone(),
                            ));
                        }
                    }
                }
                for (w_lhs, w_tp, w_ta) in &nested_bounds {
                    let Some(w_lhs_ty) = self.try_resolve_under(
                        w_lhs,
                        imp.mod_id,
                        Some(lhs_ty),
                        None,
                        &imp_inf_t,
                        &imp_inf_c,
                    ) else {
                        continue;
                    };
                    let Some(w_tid) = self.sema.resolve_trait_path(w_tp, imp.mod_id) else {
                        continue;
                    };
                    let w_tr_mod = self.sema.traits[w_tid.0 as usize].mod_id;
                    let w_tr_gens = self.sema.traits[w_tid.0 as usize].decl.generics.clone();
                    let w_known: Vec<Option<MonoArg>> = w_ta
                        .iter()
                        .enumerate()
                        .map(|(gi, ga)| {
                            if let Some(GenericParam::Const { ty: cty_te, .. }) = w_tr_gens.get(gi)
                            {
                                let cty = self
                                    .sema
                                    .resolve_type(cty_te, w_tr_mod, None)
                                    .unwrap_or(TY_I128);
                                self.sema.push_subst(SubstEnv {
                                    types: imp_inf_t.clone(),
                                    consts: imp_inf_c.clone(),
                                    ..SubstEnv::default()
                                });
                                let ev = self.sema.eval_generic_const_arg(
                                    ga,
                                    cty,
                                    imp.mod_id,
                                    Some(lhs_ty),
                                    Span::DUMMY,
                                );
                                self.sema.pop_subst();
                                ev.ok().map(MonoArg::Const)
                            } else if let GenericArg::Type(ate) = ga {
                                self.try_resolve_under(
                                    ate,
                                    imp.mod_id,
                                    Some(lhs_ty),
                                    None,
                                    &imp_inf_t,
                                    &imp_inf_c,
                                )
                                .map(MonoArg::Type)
                            } else {
                                None
                            }
                        })
                        .collect();
                    if w_known.is_empty() || !w_known.iter().any(Option::is_none) {
                        continue;
                    }
                    if let Some(w_res) =
                        self.solve_where_trait_bound_fwd(w_lhs_ty, w_tid, &w_known, depth + 1)
                    {
                        for (ga, rt) in w_ta.iter().zip(w_res.iter()) {
                            if let (GenericArg::Type(ate), Some(MonoArg::Type(rty))) = (ga, rt) {
                                self.sema.unify_type_expr(
                                    ate,
                                    *rty,
                                    &imp.block.generics,
                                    &mut imp_inf_t,
                                    &mut imp_inf_c,
                                    imp.mod_id,
                                    Some(lhs_ty),
                                );
                            }
                        }
                    }
                }
            }
            let mut imp_sub = SubstEnv {
                types: imp_inf_t.clone(),
                consts: imp_inf_c.clone(),
                ..SubstEnv::default()
            };
            if !imp.block.generics.is_empty() {
                self.sema.bind_generic_trait_bound_args(
                    &imp.block.generics,
                    imp.mod_id,
                    Some(lhs_ty),
                    &mut imp_sub,
                );
            }
            if !imp.block.where_trait_bounds.is_empty() {
                self.sema.bind_where_trait_bound_args(
                    &imp.block.where_trait_bounds,
                    imp.mod_id,
                    Some(lhs_ty),
                    &mut imp_sub,
                );
            }
            let mut resolved = Vec::with_capacity(known_targs.len());
            let mut filled_new = false;
            let mut conflict = false;
            for (gidx, (ia, kt)) in imp_targs.iter().zip(known_targs.iter()).enumerate() {
                let r = if matches!(tr_gens.get(gidx), Some(GenericParam::Const { .. })) {
                    kt.clone()
                } else if let GenericArg::Type(ite) = ia {
                    self.try_resolve_under(
                        ite,
                        imp.mod_id,
                        Some(lhs_ty),
                        Some(&imp_sub),
                        &BTreeMap::new(),
                        &BTreeMap::new(),
                    )
                    .map(MonoArg::Type)
                } else {
                    None
                };
                if let (Some(k), Some(rv)) = (kt.as_ref(), r.as_ref())
                    && k != rv
                {
                    conflict = true;
                    break;
                }
                if kt.is_none() && r.is_some() {
                    filled_new = true;
                }
                resolved.push(r);
            }
            if !conflict && resolved.len() < known_targs.len() {
                let mut tr_sub = SubstEnv::default();
                for (k, gp) in tr_gens.iter().enumerate() {
                    if let (GenericParam::Type { name, .. }, Some(Some(MonoArg::Type(rt)))) =
                        (gp, resolved.get(k))
                    {
                        tr_sub.types.insert(name.clone(), *rt);
                    }
                }
                for (gidx, kt) in known_targs.iter().enumerate().skip(resolved.len()) {
                    let r = if let Some(GenericParam::Type {
                        name,
                        default: Some(def_te),
                        ..
                    }) = tr_gens.get(gidx)
                    {
                        self.sema.push_subst(tr_sub.clone());
                        let res = self.sema.resolve_type(def_te, tr_mod, Some(lhs_ty)).ok();
                        self.sema.pop_subst();
                        if let Some(rt) = res {
                            tr_sub.types.insert(name.clone(), rt);
                        }
                        res.map(MonoArg::Type)
                    } else {
                        None
                    };
                    if let (Some(k), Some(rv)) = (kt.as_ref(), r.as_ref())
                        && k != rv
                    {
                        conflict = true;
                        break;
                    }
                    if kt.is_none() && r.is_some() {
                        filled_new = true;
                    }
                    resolved.push(r);
                }
            }
            if conflict || !filled_new {
                continue;
            }
            if let Some(ref prev) = unique_match {
                if *prev != resolved {
                    return None;
                }
            } else {
                unique_match = Some(resolved);
            }
        }
        unique_match
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn propagate_where_bounds(
        &mut self,
        where_assoc: &[(TypeExpr, Vec<String>, String, TypeExpr)],
        where_traits: &[(TypeExpr, Vec<String>, Vec<GenericArg>)],
        generics: &[GenericParam],
        tpl_mod: usize,
        self_ty: Option<TypeId>,
        base_subst: Option<&SubstEnv>,
        inf_types: &mut BTreeMap<String, TypeId>,
        inf_consts: &mut BTreeMap<String, (i128, TypeId)>,
        allow_fwd: bool,
    ) {
        for _ in 0..3 {
            let before = inf_types.len() + inf_consts.len();
            for (lhs_te, tpath, assoc_name, rhs_te) in where_assoc {
                let Some(lhs_ty) = self
                    .try_resolve_under(lhs_te, tpl_mod, self_ty, base_subst, inf_types, inf_consts)
                else {
                    continue;
                };
                let req_tid = self.sema.resolve_trait_path(tpath, tpl_mod);
                if let Some(actual) = self.sema.resolve_assoc_type(lhs_ty, req_tid, assoc_name) {
                    self.sema.unify_type_expr(
                        rhs_te, actual, generics, inf_types, inf_consts, tpl_mod, self_ty,
                    );
                }
            }
            for (lhs_te, tpath, targs) in where_traits {
                if let Some(lhs_ty) = self
                    .try_resolve_under(lhs_te, tpl_mod, self_ty, base_subst, inf_types, inf_consts)
                {
                    if allow_fwd
                        && !targs.is_empty()
                        && let Some(req_tid) = self.sema.resolve_trait_path(tpath, tpl_mod)
                    {
                        if targs.len() == 1
                            && (Some(req_tid) == self.sema.core_trait_id("borrow", "Borrow")
                                || Some(req_tid) == self.sema.core_trait_id("borrow", "BorrowMut"))
                            && let GenericArg::Type(ate) = &targs[0]
                        {
                            let b_before = inf_types.len() + inf_consts.len();
                            self.sema.unify_type_expr(
                                ate, lhs_ty, generics, inf_types, inf_consts, tpl_mod, self_ty,
                            );
                            if inf_types.len() + inf_consts.len() == b_before {
                                let mut cur = lhs_ty;
                                for _ in 0..4 {
                                    let next = self
                                        .sema
                                        .types
                                        .deref_inner(cur)
                                        .or_else(|| self.sema.box_inner_ty(cur))
                                        .or_else(|| self.sema.rc_inner_ty(cur));
                                    let Some(nt) = next else {
                                        break;
                                    };
                                    if nt == cur {
                                        break;
                                    }
                                    self.sema.unify_type_expr(
                                        ate, nt, generics, inf_types, inf_consts, tpl_mod, self_ty,
                                    );
                                    if inf_types.len() + inf_consts.len() > b_before {
                                        break;
                                    }
                                    cur = nt;
                                }
                            }
                        }
                        if targs.len() == 1
                            && Some(req_tid) == self.sema.core_trait_id("convert", "Into")
                            && let GenericArg::Type(ate) = &targs[0]
                            && self
                                .try_resolve_under(
                                    ate, tpl_mod, self_ty, base_subst, inf_types, inf_consts,
                                )
                                .is_none()
                        {
                            self.sema.unify_type_expr(
                                ate, lhs_ty, generics, inf_types, inf_consts, tpl_mod, self_ty,
                            );
                        }
                        let tr_mod = self.sema.traits[req_tid.0 as usize].mod_id;
                        let tr_gens = self.sema.traits[req_tid.0 as usize].decl.generics.clone();
                        let known: Vec<Option<MonoArg>> = targs
                            .iter()
                            .enumerate()
                            .map(|(gi, ga)| {
                                if let Some(GenericParam::Const { ty: cty_te, .. }) =
                                    tr_gens.get(gi)
                                {
                                    let cty = self
                                        .sema
                                        .resolve_type(cty_te, tr_mod, None)
                                        .unwrap_or(TY_I128);
                                    let mut merged = base_subst.cloned().unwrap_or_default();
                                    for (k, &v) in inf_types.iter() {
                                        merged.types.insert(k.clone(), v);
                                    }
                                    for (k, &v) in inf_consts.iter() {
                                        merged.consts.insert(k.clone(), v);
                                    }
                                    self.sema.push_subst(merged);
                                    let ev = self.sema.eval_generic_const_arg(
                                        ga,
                                        cty,
                                        tpl_mod,
                                        self_ty,
                                        Span::DUMMY,
                                    );
                                    self.sema.pop_subst();
                                    ev.ok().map(MonoArg::Const)
                                } else if let GenericArg::Type(ate) = ga {
                                    self.try_resolve_under(
                                        ate, tpl_mod, self_ty, base_subst, inf_types, inf_consts,
                                    )
                                    .map(MonoArg::Type)
                                } else {
                                    None
                                }
                            })
                            .collect();
                        let allow_all_none = known.iter().any(Option::is_some)
                            || !matches!(
                                self.sema.traits[req_tid.0 as usize].decl.name.as_str(),
                                "From"
                                    | "Into"
                                    | "TryFrom"
                                    | "TryInto"
                                    | "AsRef"
                                    | "AsMut"
                                    | "Borrow"
                                    | "BorrowMut"
                                    | "PartialEq"
                                    | "PartialOrd"
                                    | "Add"
                                    | "Sub"
                                    | "Mul"
                                    | "Div"
                                    | "Rem"
                                    | "BitAnd"
                                    | "BitOr"
                                    | "BitXor"
                                    | "Shl"
                                    | "Shr"
                                    | "Index"
                                    | "IndexMut"
                                    | "Fn"
                                    | "FnMut"
                                    | "FnOnce"
                            );
                        if known.len() == targs.len()
                            && allow_all_none
                            && known.iter().any(Option::is_none)
                            && let Some(solved) =
                                self.solve_where_trait_bound_fwd(lhs_ty, req_tid, &known, 0)
                        {
                            for (ga, rt) in targs.iter().zip(solved.iter()) {
                                if let (GenericArg::Type(ate), Some(MonoArg::Type(rty))) = (ga, rt)
                                {
                                    self.sema.unify_type_expr(
                                        ate, *rty, generics, inf_types, inf_consts, tpl_mod,
                                        self_ty,
                                    );
                                }
                            }
                        }
                    }
                    continue;
                }
                let Some(req_tid) = self.sema.resolve_trait_path(tpath, tpl_mod) else {
                    continue;
                };
                if Some(req_tid) == self.sema.core_trait_id("iter", "FromIterator")
                    && !matches!(&lhs_te.kind, TypeExprKind::Path { args, .. } if !args.is_empty())
                {
                    continue;
                }
                let mut req_targs = Vec::with_capacity(targs.len());
                let mut all_targs_ok = true;
                for ga in targs {
                    if let GenericArg::Type(ate) = ga {
                        if let Some(t) = self.try_resolve_under(
                            ate, tpl_mod, self_ty, base_subst, inf_types, inf_consts,
                        ) {
                            req_targs.push(t);
                        } else {
                            all_targs_ok = false;
                            break;
                        }
                    }
                }
                if !all_targs_ok || req_targs.is_empty() {
                    continue;
                }
                if tpath.last().map(String::as_str) == Some("Accumulate")
                    && self.nom_parser_ie.is_some()
                    && let Some(ok_ty) = self.try_ok_hint
                {
                    self.sema.unify_type_expr(
                        lhs_te, ok_ty, generics, inf_types, inf_consts, tpl_mod, self_ty,
                    );
                    continue;
                }
                let lhs_outer_gid = match &lhs_te.kind {
                    TypeExprKind::Path { segs, .. } => {
                        self.sema.resolve_generic_type_path(segs, tpl_mod)
                    }
                    _ => None,
                };
                let n = self.sema.trait_impls.len();
                for idx in 0..n {
                    if self.sema.trait_impls[idx].trait_id != Some(req_tid) {
                        continue;
                    }
                    let imp = self.sema.trait_impls[idx].clone();
                    if let Some(lgid) = lhs_outer_gid
                        && let TypeExprKind::Path { segs: tsegs, .. } = &imp.block.target.kind
                        && self.sema.resolve_generic_type_path(tsegs, imp.mod_id) != Some(lgid)
                    {
                        continue;
                    }
                    let Some((_, ref imp_targs)) = imp.block.trait_path else {
                        continue;
                    };
                    if imp_targs.len() != req_targs.len() {
                        continue;
                    }
                    let mut imp_inf_t = BTreeMap::new();
                    let mut imp_inf_c = BTreeMap::new();
                    for (ia, &rt) in imp_targs.iter().zip(req_targs.iter()) {
                        if let GenericArg::Type(ite) = ia {
                            self.sema.unify_type_expr(
                                ite,
                                rt,
                                &imp.block.generics,
                                &mut imp_inf_t,
                                &mut imp_inf_c,
                                imp.mod_id,
                                None,
                            );
                        }
                    }
                    let all_imp_bound = imp.block.generics.iter().all(|gp| match gp {
                        GenericParam::Type { name, .. } => imp_inf_t.contains_key(name),
                        GenericParam::Const { name, .. } => imp_inf_c.contains_key(name),
                    });
                    if !all_imp_bound {
                        continue;
                    }
                    // Verify resolved impl trait args actually equal `req_targs`.
                    let mut targs_match = true;
                    for (ia, &rt) in imp_targs.iter().zip(req_targs.iter()) {
                        if let GenericArg::Type(ite) = ia
                            && self.try_resolve_under(
                                ite, imp.mod_id, None, None, &imp_inf_t, &imp_inf_c,
                            ) != Some(rt)
                        {
                            targs_match = false;
                            break;
                        }
                    }
                    if !targs_match {
                        continue;
                    }
                    if let Some(resolved_target) = self.try_resolve_under(
                        &imp.block.target,
                        imp.mod_id,
                        None,
                        None,
                        &imp_inf_t,
                        &imp_inf_c,
                    ) {
                        self.sema.unify_type_expr(
                            lhs_te,
                            resolved_target,
                            generics,
                            inf_types,
                            inf_consts,
                            tpl_mod,
                            self_ty,
                        );
                        if self
                            .try_resolve_under(
                                lhs_te, tpl_mod, self_ty, base_subst, inf_types, inf_consts,
                            )
                            .is_some()
                        {
                            break;
                        }
                    }
                }
            }
            if inf_types.len() + inf_consts.len() == before {
                break;
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn try_check_trait_bound_arg_with_known_args(
        &mut self,
        a: &Expr,
        pte: &TypeExpr,
        generics: &[GenericParam],
        where_trait_bounds: &[(TypeExpr, Vec<String>, Vec<GenericArg>)],
        tpl_mod: usize,
        self_ty: Option<TypeId>,
        eff_impl_subst: Option<&SubstEnv>,
        inf_types: &mut BTreeMap<String, TypeId>,
        inf_consts: &mut BTreeMap<String, (i128, TypeId)>,
    ) -> Option<Result<HirExpr, RustError>> {
        let TypeExprKind::Path {
            segs: psegs,
            args: pargs,
        } = &pte.kind
        else {
            return None;
        };
        if psegs.len() != 1 || !pargs.is_empty() {
            return None;
        }
        let pname = &psegs[0];
        if inf_types.contains_key(pname) {
            return None;
        }
        let mut bounds: Vec<(Vec<String>, Vec<GenericArg>)> = Vec::new();
        for gp in generics {
            if let GenericParam::Type {
                name,
                trait_bound_args,
                ..
            } = gp
                && name == pname
            {
                bounds.extend(trait_bound_args.iter().cloned());
            }
        }
        for (lhs, tp, ta) in where_trait_bounds {
            if !ta.is_empty()
                && matches!(
                    &lhs.kind,
                    TypeExprKind::Path { segs, args }
                        if segs.len() == 1 && args.is_empty() && &segs[0] == pname
                )
            {
                bounds.push((tp.clone(), ta.clone()));
            }
        }
        if bounds.is_empty() {
            // Also check 0-arg trait bounds (e.g. `H: Heuristic`) when `a` is `Wrapper::new(|x| ...)`
            // and there is a unique blanket impl `impl<F: Fn(P...) -> R> Heuristic for Wrapper<F>`.
            let mut zero_arg_tids: Vec<TraitId> = Vec::new();
            for gp in generics {
                if let GenericParam::Type {
                    name, trait_bounds, ..
                } = gp
                    && name == pname
                {
                    for tp in trait_bounds {
                        if let Some(tid) = self.sema.resolve_trait_path(tp, tpl_mod) {
                            zero_arg_tids.push(tid);
                        }
                    }
                }
            }
            for (lhs, tp, ta) in where_trait_bounds {
                if ta.is_empty()
                    && matches!(
                        &lhs.kind,
                        TypeExprKind::Path { segs, args }
                            if segs.len() == 1 && args.is_empty() && &segs[0] == pname
                    )
                    && let Some(tid) = self.sema.resolve_trait_path(tp, tpl_mod)
                {
                    zero_arg_tids.push(tid);
                }
            }
            if !zero_arg_tids.is_empty()
                && let ExprKind::Call {
                    callee: w_callee,
                    args: w_args,
                } = &a.kind
                && w_args.len() == 1
                && let ExprKind::Closure {
                    params: cparams, ..
                } = &w_args[0].kind
                && cparams.iter().any(|cp| cp.ty.is_none())
                && let ExprKind::Path {
                    segs: wsegs,
                    parent_ty_args: wpta,
                    ty_args: wta,
                } = &w_callee.kind
                && wsegs.len() >= 2
                && wpta.is_empty()
                && wta.is_empty()
                && let Some(raw_wgid) = self
                    .sema
                    .resolve_generic_type_path(&wsegs[..wsegs.len() - 1], self.mod_id)
            {
                let wgid = self.unwrap_generic_type_alias(raw_wgid);
                self.sema.sync_trait_impl_index();
                for btid in zero_arg_tids {
                    let Some(idxs) = self.sema.trait_impls_by_trait.get(&btid).cloned() else {
                        continue;
                    };
                    let mut found_sig: Option<(Vec<TypeId>, Option<TypeId>)> = None;
                    let mut ambig = false;
                    for imp_idx in idxs {
                        let (imp_mod, block) = {
                            let imp = &self.sema.trait_impls[imp_idx];
                            (imp.mod_id, alloc::rc::Rc::clone(&imp.block))
                        };
                        let TypeExprKind::Path {
                            segs: tsegs,
                            args: targs,
                        } = &block.target.kind
                        else {
                            continue;
                        };
                        if targs.len() != 1
                            || self
                                .sema
                                .resolve_generic_type_path(tsegs, imp_mod)
                                .map(|g| self.unwrap_generic_type_alias(g))
                                != Some(wgid)
                        {
                            continue;
                        }
                        let GenericArg::Type(TypeExpr {
                            kind:
                                TypeExprKind::Path {
                                    segs: fsegs,
                                    args: fargs,
                                },
                            ..
                        }) = &targs[0]
                        else {
                            continue;
                        };
                        if fsegs.len() != 1 || !fargs.is_empty() {
                            continue;
                        }
                        let fb_opt = block
                            .generics
                            .iter()
                            .find_map(|gp| match gp {
                                GenericParam::Type {
                                    name,
                                    fn_bound: Some(fb),
                                    ..
                                } if name == &fsegs[0] => Some(fb.clone()),
                                _ => None,
                            })
                            .or_else(|| {
                                block.where_trait_bounds.iter().find_map(|(lhs, tp, ta)| {
                                    if tp.len() == 1
                                        && tp[0] == "__fn_bound"
                                        && matches!(
                                            &lhs.kind,
                                            TypeExprKind::Path { segs: ls, args: la }
                                                if ls.len() == 1
                                                    && la.is_empty()
                                                    && ls[0] == fsegs[0]
                                        )
                                        && let Some(GenericArg::Type(TypeExpr {
                                            kind: TypeExprKind::ImplFn(fb),
                                            ..
                                        })) = ta.first()
                                    {
                                        Some(fb.clone())
                                    } else {
                                        None
                                    }
                                })
                            });
                        let Some(fb) = fb_opt else {
                            continue;
                        };
                        if fb.params.len() != cparams.len() {
                            continue;
                        }
                        let saved_subst = core::mem::take(&mut self.sema.subst_stack);
                        let mut ps = Vec::with_capacity(fb.params.len());
                        let mut ok = true;
                        for pte in &fb.params {
                            if let Ok(pt) = self.sema.resolve_type(pte, imp_mod, None) {
                                ps.push(pt);
                            } else {
                                ok = false;
                                break;
                            }
                        }
                        let ret_opt = if ok {
                            match &fb.ret {
                                Some(rte) => self.sema.resolve_type(rte, imp_mod, None).ok(),
                                None => Some(TY_UNIT),
                            }
                        } else {
                            None
                        };
                        self.sema.subst_stack = saved_subst;
                        if ok {
                            let sig = (ps, ret_opt);
                            if let Some(ref prev) = found_sig {
                                if prev != &sig {
                                    ambig = true;
                                    break;
                                }
                            } else {
                                found_sig = Some(sig);
                            }
                        }
                    }
                    if !ambig && let Some(csig) = found_sig {
                        let saved_csig = self.expected_closure_sig.take();
                        self.expected_closure_sig = Some(csig);
                        let res = self.check_expr(a, None);
                        self.expected_closure_sig = saved_csig;
                        return Some(res);
                    }
                }
            }
            return None;
        }
        self.sema.sync_trait_impl_index();
        for (tpath, bargs) in bounds {
            if bargs.is_empty() {
                continue;
            }
            let Some(btid) = self.sema.resolve_trait_path(&tpath, tpl_mod) else {
                continue;
            };
            let known_bargs: Vec<Option<TypeId>> = bargs
                .iter()
                .map(|ga| match ga {
                    GenericArg::Type(te) => self.try_resolve_under(
                        te,
                        tpl_mod,
                        self_ty,
                        eff_impl_subst,
                        inf_types,
                        inf_consts,
                    ),
                    GenericArg::Const(_) => None,
                })
                .collect();
            if !known_bargs.iter().any(Option::is_some) {
                continue;
            }
            {
                let (ref_mut_opt, inner_expr) = match &a.kind {
                    ExprKind::Unary {
                        op: UnaryOp::AddrOf,
                        expr,
                    } => (Some(false), expr.as_ref()),
                    ExprKind::Unary {
                        op: UnaryOp::AddrOfMut,
                        expr,
                    } => (Some(true), expr.as_ref()),
                    _ => (None, a),
                };
                let is_default_call = matches!(
                    &inner_expr.kind,
                    ExprKind::Call { callee, args: ca }
                        if ca.is_empty()
                            && matches!(
                                &callee.kind,
                                ExprKind::Path { segs, parent_ty_args, ty_args }
                                    if parent_ty_args.is_empty()
                                        && ty_args.is_empty()
                                        && segs.len() >= 2
                                        && segs[segs.len() - 2] == "Default"
                                        && segs[segs.len() - 1] == "default"
                            )
                );
                if is_default_call {
                    let def_tid = self.sema.core_trait_id("default", "Default");
                    let concrete_bargs: Vec<TypeId> =
                        known_bargs.iter().flatten().copied().collect();
                    if let Some(&bt) = concrete_bargs.first()
                        && def_tid.is_none_or(|dt| self.sema.type_implements_trait(bt, dt))
                    {
                        let cand_ty = match ref_mut_opt {
                            Some(m) => self.sema.types.intern_ref(m, bt),
                            None => bt,
                        };
                        if self
                            .sema
                            .type_implements_trait_with_args(cand_ty, btid, &concrete_bargs)
                        {
                            return Some(self.check_expr(a, Some(cand_ty)));
                        }
                    }
                }
            }
            if let ExprKind::Tuple(elems) = &a.kind
                && elems.len() >= 2
            {
                let Some((elem_tid, arg_map)) =
                    self.find_tuple_trait_elem_bound(btid, elems.len(), known_bargs.len())
                else {
                    continue;
                };
                let has_closure_elem = elems.iter().any(|e| match &e.kind {
                    ExprKind::MethodCall { args: ma, .. } | ExprKind::Call { args: ma, .. } => ma
                        .iter()
                        .any(|x| matches!(x.kind, ExprKind::Closure { .. })),
                    _ => false,
                });
                if !has_closure_elem {
                    continue;
                }
                let mut cur_bargs = known_bargs.clone();
                let mut hir_elems: Vec<Option<HirExpr>> = vec![None; elems.len()];
                let mut first_err: Option<RustError> = None;
                for pass in 0..=elems.len() {
                    let mut progressed = false;
                    let is_last = pass == elems.len();
                    for (k, elem_expr) in elems.iter().enumerate() {
                        if hir_elems[k].is_some() {
                            continue;
                        }
                        let elem_known: Vec<Option<TypeId>> = arg_map
                            .iter()
                            .map(|opt_idx| {
                                opt_idx.and_then(|idx| cur_bargs.get(idx).copied().flatten())
                            })
                            .collect();
                        let csig_opt = self.try_infer_trait_bound_closure_sig(
                            elem_expr,
                            elem_tid,
                            &elem_known,
                        );
                        let should_check = match &csig_opt {
                            Some((_, true)) => true,
                            Some((_, false)) => is_last,
                            None => true,
                        };
                        if !should_check {
                            continue;
                        }
                        let saved_csig = self.expected_closure_sig.take();
                        if let Some((csig, _)) = csig_opt {
                            self.expected_closure_sig = Some(csig);
                        }
                        let res = self.check_expr(elem_expr, None);
                        self.expected_closure_sig = saved_csig;
                        match res {
                            Ok(he) => {
                                let mut elem_out = elem_known;
                                self.update_trait_args_from_impl(elem_tid, he.ty, &mut elem_out);
                                for (opt_idx, resolved_t) in arg_map.iter().zip(elem_out.iter()) {
                                    if let (Some(idx), Some(ty)) = (opt_idx, resolved_t)
                                        && cur_bargs.get(*idx).copied().flatten().is_none()
                                        && let Some(slot) = cur_bargs.get_mut(*idx)
                                    {
                                        *slot = Some(*ty);
                                    }
                                }
                                hir_elems[k] = Some(he);
                                progressed = true;
                            }
                            Err(e) => {
                                first_err = Some(e);
                                break;
                            }
                        }
                    }
                    if first_err.is_some() || hir_elems.iter().all(Option::is_some) || !progressed {
                        break;
                    }
                }
                if let Some(e) = first_err {
                    return Some(Err(e));
                }
                if hir_elems.iter().all(Option::is_some) {
                    for (ga, opt_ty) in bargs.iter().zip(cur_bargs.iter()) {
                        if let (GenericArg::Type(te), Some(ty)) = (ga, opt_ty) {
                            self.sema.unify_type_expr(
                                te, *ty, generics, inf_types, inf_consts, tpl_mod, self_ty,
                            );
                        }
                    }
                    let vals: Vec<HirExpr> = hir_elems.into_iter().flatten().collect();
                    let tys: Vec<TypeId> = vals.iter().map(|h| h.ty).collect();
                    let tup_ty = self.sema.types.intern_tuple(tys);
                    return Some(Ok(HirExpr {
                        kind: HirExprKind::TupleInit(vals),
                        ty: tup_ty,
                        span: a.span,
                    }));
                }
            } else if let Some((csig, true)) =
                self.try_infer_trait_bound_closure_sig(a, btid, &known_bargs)
            {
                let saved_csig = self.expected_closure_sig.take();
                self.expected_closure_sig = Some(csig);
                let res = self.check_expr(a, None);
                self.expected_closure_sig = saved_csig;
                if let Ok(ref he) = res {
                    let mut cur_bargs = known_bargs.clone();
                    self.update_trait_args_from_impl(btid, he.ty, &mut cur_bargs);
                    for (ga, opt_ty) in bargs.iter().zip(cur_bargs.iter()) {
                        if let (GenericArg::Type(te), Some(ty)) = (ga, opt_ty) {
                            self.sema.unify_type_expr(
                                te, *ty, generics, inf_types, inf_consts, tpl_mod, self_ty,
                            );
                        }
                    }
                }
                return Some(res);
            }
        }
        None
    }

    fn find_tuple_trait_elem_bound(
        &self,
        btid: TraitId,
        arity: usize,
        num_targs: usize,
    ) -> Option<(TraitId, Vec<Option<usize>>)> {
        let idxs = self.sema.trait_impls_by_trait.get(&btid)?;
        for &imp_idx in idxs {
            let imp = &self.sema.trait_impls[imp_idx];
            let TypeExprKind::Tuple(t_elems) = &imp.block.target.kind else {
                continue;
            };
            if t_elems.len() != arity {
                continue;
            }
            let Some((_, ref imp_targs)) = imp.block.trait_path else {
                continue;
            };
            if imp_targs.len() != num_targs {
                continue;
            }
            let targ_names: Vec<Option<&str>> = imp_targs
                .iter()
                .map(|ga| match ga {
                    GenericArg::Type(TypeExpr {
                        kind: TypeExprKind::Path { segs, args },
                        ..
                    }) if segs.len() == 1 && args.is_empty() => Some(segs[0].as_str()),
                    _ => None,
                })
                .collect();
            let TypeExprKind::Path {
                segs: e0_segs,
                args: e0_args,
            } = &t_elems[0].kind
            else {
                continue;
            };
            if e0_segs.len() != 1 || !e0_args.is_empty() {
                continue;
            }
            let e0_name = e0_segs[0].as_str();
            let bound_opt = imp
                .block
                .generics
                .iter()
                .find_map(|gp| match gp {
                    GenericParam::Type {
                        name,
                        trait_bound_args,
                        ..
                    } if name == e0_name => trait_bound_args.first().cloned(),
                    _ => None,
                })
                .or_else(|| {
                    imp.block
                        .where_trait_bounds
                        .iter()
                        .find_map(|(lhs, tp, ta)| {
                            if !ta.is_empty()
                                && matches!(
                                    &lhs.kind,
                                    TypeExprKind::Path { segs, args }
                                        if segs.len() == 1 && args.is_empty() && segs[0] == e0_name
                                )
                            {
                                Some((tp.clone(), ta.clone()))
                            } else {
                                None
                            }
                        })
                });
            let Some((et_path, et_args)) = bound_opt else {
                continue;
            };
            let Some(elem_tid) = self.sema.resolve_trait_path(&et_path, imp.mod_id) else {
                continue;
            };
            let arg_map: Vec<Option<usize>> = et_args
                .iter()
                .map(|ga| match ga {
                    GenericArg::Type(TypeExpr {
                        kind: TypeExprKind::Path { segs, args },
                        ..
                    }) if segs.len() == 1 && args.is_empty() => targ_names
                        .iter()
                        .position(|tn| *tn == Some(segs[0].as_str())),
                    _ => None,
                })
                .collect();
            return Some((elem_tid, arg_map));
        }
        None
    }

    fn update_trait_args_from_impl(
        &mut self,
        req_tid: TraitId,
        concrete_ty: TypeId,
        known_targs: &mut [Option<TypeId>],
    ) {
        if known_targs.iter().all(Option::is_some) {
            return;
        }
        let cands = self
            .sema
            .collect_trait_impl_candidates(req_tid, concrete_ty);
        for imp_idx in cands {
            let (imp_mod, block) = {
                let imp = &self.sema.trait_impls[imp_idx];
                (imp.mod_id, alloc::rc::Rc::clone(&imp.block))
            };
            let Some((_, ref imp_targs)) = block.trait_path else {
                continue;
            };
            if imp_targs.len() != known_targs.len() {
                continue;
            }
            let Some(subst) =
                self.sema
                    .match_impl_target(&block.generics, &block.target, concrete_ty, imp_mod)
            else {
                continue;
            };
            let mut matched = true;
            let mut out: Vec<Option<TypeId>> = Vec::with_capacity(known_targs.len());
            self.sema.push_subst(subst);
            for (ga, known) in imp_targs.iter().zip(known_targs.iter()) {
                let resolved = match ga {
                    GenericArg::Type(te) => {
                        self.sema.resolve_type(te, imp_mod, Some(concrete_ty)).ok()
                    }
                    GenericArg::Const(_) => None,
                };
                if let (Some(k), Some(r)) = (known, resolved)
                    && *k != r
                {
                    matched = false;
                    break;
                }
                out.push(resolved);
            }
            self.sema.pop_subst();
            if matched {
                for (slot, r) in known_targs.iter_mut().zip(out) {
                    if slot.is_none() && r.is_some() {
                        *slot = r;
                    }
                }
                return;
            }
        }
    }

    #[allow(clippy::type_complexity)]
    fn try_infer_trait_bound_closure_sig(
        &mut self,
        expr: &Expr,
        req_tid: TraitId,
        known_targs: &[Option<TypeId>],
    ) -> Option<((Vec<TypeId>, Option<TypeId>), bool)> {
        let find_fn_bound = |pte: &TypeExpr,
                             gens: &[GenericParam],
                             where_tb: &[(TypeExpr, Vec<String>, Vec<GenericArg>)]|
         -> Option<FnBound> {
            let unwrapped = match &pte.kind {
                TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                _ => pte,
            };
            match &unwrapped.kind {
                TypeExprKind::ImplFn(fb) => Some(fb.clone()),
                TypeExprKind::Path { segs, args } if segs.len() == 1 && args.is_empty() => gens
                    .iter()
                    .find_map(|gp| match gp {
                        GenericParam::Type {
                            name,
                            fn_bound: Some(fb),
                            ..
                        } if name == &segs[0] => Some(fb.clone()),
                        _ => None,
                    })
                    .or_else(|| {
                        where_tb.iter().find_map(|(lhs, tp, ta)| {
                            if tp.len() == 1
                                && tp[0] == "__fn_bound"
                                && matches!(
                                    &lhs.kind,
                                    TypeExprKind::Path { segs: ls, args: la }
                                        if ls.len() == 1 && la.is_empty() && ls[0] == segs[0]
                                )
                                && let Some(GenericArg::Type(TypeExpr {
                                    kind: TypeExprKind::ImplFn(fb),
                                    ..
                                })) = ta.first()
                            {
                                Some(fb.clone())
                            } else {
                                None
                            }
                        })
                    }),
                _ => None,
            }
        };
        let match_target_via_trait = |this: &mut Self,
                                      ret_gid: GenericTypeId,
                                      ret_args: &[GenericArg],
                                      fn_gens: &[GenericParam],
                                      fn_mod: usize,
                                      fn_t: &mut BTreeMap<String, TypeId>,
                                      fn_c: &mut BTreeMap<String, (i128, TypeId)>|
         -> bool {
            let Some(idxs) = this.sema.trait_impls_by_trait.get(&req_tid).cloned() else {
                return false;
            };
            for imp_idx in idxs {
                let (imp_mod, block) = {
                    let imp = &this.sema.trait_impls[imp_idx];
                    (imp.mod_id, alloc::rc::Rc::clone(&imp.block))
                };
                let TypeExprKind::Path {
                    segs: tsegs,
                    args: targs,
                } = &block.target.kind
                else {
                    continue;
                };
                let Some(tgid) = this
                    .sema
                    .resolve_generic_type_path(tsegs, imp_mod)
                    .map(|g| this.unwrap_generic_type_alias(g))
                else {
                    continue;
                };
                if tgid != ret_gid || targs.len() != ret_args.len() {
                    continue;
                }
                let Some((_, ref imp_targs)) = block.trait_path else {
                    continue;
                };
                if imp_targs.len() != known_targs.len() {
                    continue;
                }
                let mut ti_t = BTreeMap::new();
                let mut ti_c = BTreeMap::new();
                for (ga, known) in imp_targs.iter().zip(known_targs.iter()) {
                    if let (GenericArg::Type(te), Some(kty)) = (ga, known) {
                        this.sema.unify_type_expr(
                            te,
                            *kty,
                            &block.generics,
                            &mut ti_t,
                            &mut ti_c,
                            imp_mod,
                            None,
                        );
                    }
                }
                if ti_t.is_empty() && ti_c.is_empty() {
                    continue;
                }
                let mut bound_any = false;
                for (rga, tga) in ret_args.iter().zip(targs.iter()) {
                    if let (GenericArg::Type(rte), GenericArg::Type(tte)) = (rga, tga)
                        && let Some(kty) =
                            this.try_resolve_under(tte, imp_mod, None, None, &ti_t, &ti_c)
                    {
                        this.sema
                            .unify_type_expr(rte, kty, fn_gens, fn_t, fn_c, fn_mod, None);
                        bound_any = true;
                    }
                }
                if bound_any {
                    return true;
                }
            }
            false
        };

        match &expr.kind {
            ExprKind::MethodCall {
                receiver,
                method,
                ty_args,
                args,
            } if ty_args.is_empty()
                && args.len() == 1
                && matches!(args[0].kind, ExprKind::Closure { .. }) =>
            {
                let raw_rty = self.quick_infer_expr_ty(receiver)?;
                let rty = self.sema.types.deref_inner(raw_rty).unwrap_or(raw_rty);
                let (_, imp_subst, fdecl, _, fn_mod, _) = self
                    .sema
                    .find_generic_impl_method(rty, method)
                    .or_else(|| self.sema.find_trait_impl_method(rty, method, None))?;
                let ret_te = fdecl.ret.as_ref()?;
                let (umod, exp_ret) = self.expand_type_alias_for_unify(fn_mod, ret_te.clone());
                let TypeExprKind::Path {
                    segs: rsegs,
                    args: rargs,
                } = &exp_ret.kind
                else {
                    return None;
                };
                let ret_gid = self
                    .sema
                    .resolve_generic_type_path(rsegs, umod)
                    .map(|g| self.unwrap_generic_type_alias(g))?;
                let mut fn_t = BTreeMap::new();
                let mut fn_c = BTreeMap::new();
                if !match_target_via_trait(
                    self,
                    ret_gid,
                    rargs,
                    &fdecl.generics,
                    fn_mod,
                    &mut fn_t,
                    &mut fn_c,
                ) {
                    return None;
                }
                let p1_te = fdecl.params.get(1).and_then(|p| match p {
                    FnParam::Typed { ty, .. } => Some(ty),
                    _ => None,
                })?;
                let fb = find_fn_bound(p1_te, &fdecl.generics, &fdecl.where_trait_bounds)?;
                let mut resolved_ps = Vec::with_capacity(fb.params.len());
                let mut ready = true;
                for fp in &fb.params {
                    if let Some(pt) = self.try_resolve_under(
                        fp,
                        fn_mod,
                        Some(rty),
                        Some(&imp_subst),
                        &fn_t,
                        &fn_c,
                    ) {
                        resolved_ps.push(pt);
                    } else {
                        ready = false;
                        break;
                    }
                }
                let resolved_ret = fb.ret.as_deref().and_then(|fr| {
                    self.try_resolve_under(fr, fn_mod, Some(rty), Some(&imp_subst), &fn_t, &fn_c)
                });
                Some(((resolved_ps, resolved_ret), ready))
            }
            ExprKind::Call { callee, args }
                if args.len() == 1 && matches!(args[0].kind, ExprKind::Closure { .. }) =>
            {
                let ExprKind::Path {
                    segs,
                    parent_ty_args,
                    ty_args,
                } = &callee.kind
                else {
                    return None;
                };
                if segs.len() < 2 || !parent_ty_args.is_empty() || !ty_args.is_empty() {
                    return None;
                }
                let gid = self
                    .sema
                    .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                    .map(|g| self.unwrap_generic_type_alias(g))?;
                let fn_name = segs.last()?.as_str();
                let (_, imp, fdecl, _) = self
                    .sema
                    .find_generic_impl_for_type_template(gid, fn_name)?;
                let TypeExprKind::Path {
                    args: target_args, ..
                } = &imp.block.target.kind
                else {
                    return None;
                };
                let mut all_gens = imp.block.generics.clone();
                all_gens.extend(fdecl.generics.iter().cloned());
                let mut all_where = fdecl.where_trait_bounds.clone();
                all_where.extend(imp.block.where_trait_bounds.iter().cloned());
                let mut fn_t = BTreeMap::new();
                let mut fn_c = BTreeMap::new();
                if !match_target_via_trait(
                    self,
                    gid,
                    target_args,
                    &all_gens,
                    imp.mod_id,
                    &mut fn_t,
                    &mut fn_c,
                ) {
                    return None;
                }
                let p0_te = fdecl.params.first().and_then(|p| match p {
                    FnParam::Typed { ty, .. } => Some(ty),
                    _ => None,
                })?;
                let fb = find_fn_bound(p0_te, &all_gens, &all_where)?;
                let mut resolved_ps = Vec::with_capacity(fb.params.len());
                let mut ready = true;
                for fp in &fb.params {
                    if let Some(pt) =
                        self.try_resolve_under(fp, imp.mod_id, None, None, &fn_t, &fn_c)
                    {
                        resolved_ps.push(pt);
                    } else {
                        ready = false;
                        break;
                    }
                }
                let resolved_ret = fb.ret.as_deref().and_then(|fr| {
                    self.try_resolve_under(fr, imp.mod_id, None, None, &fn_t, &fn_c)
                });
                Some(((resolved_ps, resolved_ret), ready))
            }
            _ => None,
        }
    }

    fn infer_some_option_from_trait_bound(
        &mut self,
        a: &Expr,
        pte: &TypeExpr,
        decl: &FnDecl,
        tpl_mod: usize,
    ) -> Option<TypeId> {
        let ExprKind::Call {
            callee,
            args: cargs,
        } = &a.kind
        else {
            return None;
        };
        if cargs.len() != 1 {
            return None;
        }
        let inner_needs_hint = super::expr_needs_inference_hint(&cargs[0])
            || matches!(
                &cargs[0].kind,
                ExprKind::MethodCall {
                    method,
                    ty_args,
                    args: margs,
                    ..
                } if matches!(method.as_str(), "into" | "try_into" | "collect" | "parse")
                    && ty_args.is_empty()
                    && margs.is_empty()
            );
        if !inner_needs_hint {
            return None;
        }
        let ExprKind::Path {
            segs: csegs,
            parent_ty_args: cpta,
            ty_args: cta,
        } = &callee.kind
        else {
            return None;
        };
        if !cpta.is_empty() || !cta.is_empty() || csegs.last().map(String::as_str) != Some("Some") {
            return None;
        }
        let TypeExprKind::Path { segs, args: pargs } = &pte.kind else {
            return None;
        };
        if segs.len() != 1 || !pargs.is_empty() {
            return None;
        }
        let gp_name = &segs[0];
        let GenericParam::Type { trait_bounds, .. } = decl
            .generics
            .iter()
            .find(|gp| matches!(gp, GenericParam::Type { name, .. } if name == gp_name))?
        else {
            return None;
        };
        let opt_gid = self.sema.core_option_gid()?;
        let mut bound_paths: Vec<&[String]> = trait_bounds.iter().map(Vec::as_slice).collect();
        for (lhs, tp, targs) in &decl.where_trait_bounds {
            if targs.is_empty()
                && matches!(
                    &lhs.kind,
                    TypeExprKind::Path { segs: ws, args: wa }
                        if ws.len() == 1 && wa.is_empty() && &ws[0] == gp_name
                )
            {
                bound_paths.push(tp.as_slice());
            }
        }
        for bpath in bound_paths {
            if let Some(btid) = self.sema.resolve_trait_path(bpath, tpl_mod)
                && let Some(spec_ty) =
                    self.find_unique_concrete_trait_target_for_method(opt_gid, "", Some(btid))
            {
                return Some(spec_ty);
            }
        }
        None
    }

    pub(super) fn seed_nom_parser_generics(
        &self,
        decl: &FnDecl,
        tpl_mod: usize,
        inf_types: &mut BTreeMap<String, TypeId>,
    ) -> bool {
        let Some((nom_i, raw_nom_e)) = self.nom_parser_ie else {
            return false;
        };
        if decl.generics.is_empty() {
            return false;
        }
        // In winnow 0.5.x, `Parser::parse_next` returns `PResult<O, E> = Result<O, ErrMode<E>>`,
        // so `E` is the inner error inside `ErrMode<E>` rather than `ErrMode<E>` itself.
        let is_presult_winnow = {
            let mut found_presult = false;
            let parser_tid = self
                .sema
                .resolve_trait_path(&[String::from("Parser")], tpl_mod)
                .or_else(|| {
                    self.sema.resolve_trait_path(
                        &[String::from("crate"), String::from("Parser")],
                        tpl_mod,
                    )
                });
            if let Some(tid) = parser_tid {
                found_presult = self.sema.traits[tid.0 as usize]
                    .decl
                    .items
                    .iter()
                    .any(|it| {
                        matches!(
                            it,
                            TraitItem::Fn(fd)
                                if fd.name == "parse_next"
                                    && matches!(
                                        fd.ret.as_ref().map(|r| &r.kind),
                                        Some(TypeExprKind::Path { segs, .. })
                                            if matches!(
                                                segs.last().map(String::as_str),
                                                Some("PResult" | "ModalResult")
                                            )
                                    )
                        )
                    });
            }
            found_presult
        };
        let nom_e = if is_presult_winnow
            && let Some((egid, emargs)) = self.sema.mono_type_origin.get(&raw_nom_e)
            && self.sema.generic_types[egid.0 as usize].name == "ErrMode"
            && emargs.len() == 1
            && let MonoArg::Type(inner_e) = emargs[0]
        {
            inner_e
        } else {
            raw_nom_e
        };
        let is_gp = |s: &str| {
            decl.generics
                .iter()
                .any(|gp| matches!(gp, GenericParam::Type { name, .. } if name == s))
        };
        let bare_gp = |te: &TypeExpr| -> Option<String> {
            match &te.kind {
                TypeExprKind::Path { segs, args }
                    if segs.len() == 1 && args.is_empty() && is_gp(&segs[0]) =>
                {
                    Some(segs[0].clone())
                }
                _ => None,
            }
        };
        let mut added = false;
        let bind =
            |inf: &mut BTreeMap<String, TypeId>, gname: String, ty: TypeId, flag: &mut bool| {
                if let alloc::collections::btree_map::Entry::Vacant(e) = inf.entry(gname) {
                    e.insert(ty);
                    *flag = true;
                }
            };
        let inspect_iresult =
            |te: &TypeExpr, inf: &mut BTreeMap<String, TypeId>, flag: &mut bool| {
                if let TypeExprKind::Path { segs, args } = &te.kind
                    && segs.last().map(String::as_str) == Some("IResult")
                {
                    if let Some(GenericArg::Type(i_te)) = args.first()
                        && let Some(gn) = bare_gp(i_te)
                    {
                        bind(inf, gn, nom_i, flag);
                    }
                    if let Some(GenericArg::Type(e_te)) = args.get(2)
                        && let Some(gn) = bare_gp(e_te)
                    {
                        bind(inf, gn, nom_e, flag);
                    }
                }
            };
        if let Some(ret_te) = &decl.ret {
            match &ret_te.kind {
                TypeExprKind::ImplFn(fb) => {
                    if let Some(fr) = fb.ret.as_deref() {
                        inspect_iresult(fr, inf_types, &mut added);
                        if added
                            && fb.params.len() == 1
                            && let Some(gn) = bare_gp(&fb.params[0])
                        {
                            bind(inf_types, gn, nom_i, &mut added);
                        }
                    }
                }
                TypeExprKind::ImplTrait {
                    bound_args,
                    assoc_bounds,
                    ..
                } => {
                    for (bp, ba) in bound_args {
                        if bp.last().map(String::as_str) == Some("Parser") {
                            if let Some(GenericArg::Type(i_te)) = ba.first()
                                && let Some(gn) = bare_gp(i_te)
                            {
                                bind(inf_types, gn, nom_i, &mut added);
                            }
                            if ba.len() >= 3
                                && let Some(GenericArg::Type(e_te)) = ba.get(2)
                                && let Some(gn) = bare_gp(e_te)
                            {
                                bind(inf_types, gn, nom_e, &mut added);
                            }
                        }
                    }
                    for (bp, aname, ate) in assoc_bounds {
                        if bp.last().map(String::as_str) == Some("Parser") {
                            if aname == "Error"
                                && let Some(gn) = bare_gp(ate)
                            {
                                bind(inf_types, gn, nom_e, &mut added);
                            } else if aname == "Output"
                                && let Some(ok_ty) = self.try_ok_hint
                                && let Some(gn) = bare_gp(ate)
                            {
                                bind(inf_types, gn, ok_ty, &mut added);
                            }
                        }
                    }
                }
                _ => inspect_iresult(ret_te, inf_types, &mut added),
            }
        }
        for gp in &decl.generics {
            if let GenericParam::Type {
                name,
                trait_bound_args,
                ..
            } = gp
            {
                for (bp, ba) in trait_bound_args {
                    if matches!(
                        bp.last().map(String::as_str),
                        Some("ParseError" | "ParserError")
                    ) {
                        bind(inf_types, name.clone(), nom_e, &mut added);
                        if let Some(GenericArg::Type(i_te)) = ba.first()
                            && let Some(gn) = bare_gp(i_te)
                        {
                            bind(inf_types, gn, nom_i, &mut added);
                        }
                    }
                }
            }
        }
        for (lhs, bp, ba) in &decl.where_trait_bounds {
            if matches!(
                bp.last().map(String::as_str),
                Some("ParseError" | "ParserError")
            ) {
                if let Some(gn) = bare_gp(lhs) {
                    bind(inf_types, gn, nom_e, &mut added);
                }
                if let Some(GenericArg::Type(i_te)) = ba.first()
                    && let Some(gn) = bare_gp(i_te)
                {
                    bind(inf_types, gn, nom_i, &mut added);
                }
            }
        }
        added
    }
}
