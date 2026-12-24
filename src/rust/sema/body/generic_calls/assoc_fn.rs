//! Uninstantiated associated-function calls and direct trait-method instantiation.

use super::*;

impl<'a> BodyChecker<'a> {
    #[allow(clippy::too_many_arguments)]
    pub(in super::super) fn call_uninstantiated_assoc_fn(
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
        for p in fdecl.params.iter() {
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
                        if let Some(GenericParam::Const(__cp)) =
                            imp.block.generics.iter().find(|gp| {
                                matches!(gp, GenericParam::Const(__cp1) if { let ConstGenericParam { name, .. } = __cp1.as_ref(); name == &segs[0] })
                            }) && let ConstGenericParam { name, ty, .. } = __cp.as_ref()
                        {
                            let cty = self.sema.resolve_type(ty, imp.mod_id, None)?;
                            inf_consts.insert(name.clone(), (*val, cty));
                        }
                    }
                    _ => {}
                }
            }
        }
        if let Some((al_mod, al_te, al_sub)) = self.pending_alias_target_rhs.take() {
            self.sema.push_subst(al_sub);
            self.unify_partial_type_exprs(
                &imp.block.target,
                imp.mod_id,
                &al_te,
                al_mod,
                &imp.block.generics,
                &mut inf_types,
                &mut inf_consts,
                None,
            );
            self.sema.pop_subst();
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
                |gp| matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); !inf_types.contains_key(name) }),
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
                                    ItemKind::TypeAlias(__ta) if let TypeAliasDecl { name, ty, .. } = __ta.as_ref() && name == "Target" => {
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
                        |gp| matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == &esegs[0] }),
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
                        GenericParam::Type(__tp)
                            if { let TypeGenericParam { name, trait_bounds, .. } = __tp.as_ref(); name == pname
                                && trait_bounds
                                    .iter()
                                    .any(|b| b.last().map(String::as_str) == Some("?Sized")) })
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
        } else if let Some(ok_ty) = self.try_ok_hint
            && let Some(ret_te) = &fdecl.ret
            && !crate::rust::sema::type_expr_has_impl_trait(ret_te)
        {
            let ret_replaced = replace_self_type_expr(ret_te, &imp.block.target);
            let (umod, exp_rt) = self.expand_type_alias_for_unify(imp.mod_id, ret_replaced);
            if let TypeExprKind::Path { segs, args: rargs } = &exp_rt.kind
                && !rargs.is_empty()
                && let GenericArg::Type(ok_te) = &rargs[0]
                && self
                    .sema
                    .resolve_generic_type_path(segs, umod)
                    .map(|g| self.unwrap_generic_type_alias(g))
                    .is_some_and(|ug| {
                        Some(ug) == self.sema.core_result_gid()
                            || Some(ug) == self.sema.core_option_gid()
                    })
            {
                self.sema.unify_type_expr(
                    ok_te,
                    ok_ty,
                    &all_generics,
                    &mut inf_types,
                    &mut inf_consts,
                    umod,
                    None,
                );
            }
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
                && let Some(GenericParam::Type(__tp)) = all_generics
                    .iter()
                    .find(|gp| matches!(gp, GenericParam::Type(__tp2) if { let TypeGenericParam { name, .. } = __tp2.as_ref(); name == &psegs[0] })) && let TypeGenericParam {
                    fn_bound: Some(fb), ..
                } = __tp.as_ref()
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
                                && !super::super::ast_util::expr_needs_inference_hint(oa)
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
                        GenericParam::Type(__tp) if matches!(__tp.as_ref(), TypeGenericParam {
                            name,
                            fn_bound: Some(_),
                            ..
                        } if name == &segs[0]))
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
        let mut deferred_untyped = vec![false; args.len()];
        for (i, (a, pte)) in args.iter().zip(param_tes.iter()).enumerate() {
            if is_deferred_fn_arg(a, pte) {
                continue;
            }
            deferred_untyped[i] = is_untyped_num_lit(a)
                || is_bare_none_path(a)
                || matches!(&a.kind, ExprKind::Array(es) if es.is_empty())
                || (super::super::expr_needs_inference_hint(a)
                    && self
                        .try_resolve_under(pte, imp.mod_id, None, None, &inf_types, &inf_consts)
                        .is_none());
        }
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
                if deferred_untyped[i] != pass_untyped {
                    continue;
                }
                let mut hint =
                    self.try_resolve_under(pte, imp.mod_id, None, None, &inf_types, &inf_consts);
                if hint.is_none()
                    && let ExprKind::MethodCall(__mc) = &a.kind
                    && let MethodCallExpr {
                        receiver: br,
                        method: bm,
                        ty_args: bta,
                        args: bargs,
                        ..
                    } = __mc.as_ref()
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
                            let GenericParam::Type(__tp) = all_generics.iter().find(|gp| {
                                matches!(gp, GenericParam::Type(__tp3) if { let TypeGenericParam { name, .. } = __tp3.as_ref(); name == &segs[0] })
                            })?
                            else {
                                return None;
                            }; let TypeGenericParam {
                                trait_bound_args, ..
                            } = __tp.as_ref();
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
                            let ExprKind::MethodCall(__mc) = &a.kind
                            else {
                                return None;
                            }; let MethodCallExpr {
                                method,
                                ty_args: mta,
                                args: margs,
                                ..
                            } = __mc.as_ref();
                            if method != "cast" || !mta.is_empty() || !margs.is_empty() {
                                return None;
                            }
                            let TypeExprKind::Path { segs, args: pargs } = &pte.kind else {
                                return None;
                            };
                            if segs.len() != 1 || !pargs.is_empty() {
                                return None;
                            }
                            let GenericParam::Type(__tp) = all_generics.iter().find(|gp| {
                                matches!(gp, GenericParam::Type(__tp4) if { let TypeGenericParam { name, .. } = __tp4.as_ref(); name == &segs[0] })
                            })?
                            else {
                                return None;
                            }; let TypeGenericParam {
                                trait_bound_args, ..
                            } = __tp.as_ref();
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
                    && let Some(GenericParam::Type(__tp)) = all_generics.iter().find(
                        |gp| matches!(gp, GenericParam::Type(__tp5) if { let TypeGenericParam { name, .. } = __tp5.as_ref(); name == &psegs[0] }),
                    ) && let TypeGenericParam {
                        trait_bound_args, ..
                    } = __tp.as_ref()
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
                        .or_else(|| matches!(a.kind, ExprKind::Async(_)).then_some(bin));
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
                if hint.is_none()
                    && self.arg_future_output.is_none()
                    && let TypeExprKind::Path {
                        segs: psegs,
                        args: pargs,
                    } = &pte.kind
                    && psegs.len() == 1
                    && pargs.is_empty()
                    && let Some(GenericParam::Type(__tp)) = all_generics.iter().find(
                        |gp| matches!(gp, GenericParam::Type(__tp6) if { let TypeGenericParam { name, .. } = __tp6.as_ref(); name == &psegs[0] }),
                    ) && let TypeGenericParam { assoc_bounds, .. } = __tp.as_ref()
                {
                    for (tpath, aname, ate) in assoc_bounds {
                        if tpath.last().map(String::as_str) == Some("Future")
                            && aname == "Output"
                            && let Some(out_ty) = self.try_resolve_under(
                                ate,
                                imp.mod_id,
                                None,
                                None,
                                &inf_types,
                                &inf_consts,
                            )
                        {
                            self.arg_future_output = Some(out_ty);
                            break;
                        }
                    }
                } else if let TypeExprKind::ImplTrait(__it) = &pte.kind && let ImplTraitTypeExpr { assoc_bounds, .. } = __it.as_ref() {
                    for (tpath, aname, ate) in assoc_bounds {
                        if tpath.last().map(String::as_str) == Some("Future")
                            && aname == "Output"
                            && let Some(out_ty) = self.try_resolve_under(
                                ate,
                                imp.mod_id,
                                None,
                                None,
                                &inf_types,
                                &inf_consts,
                            )
                        {
                            self.arg_future_output = Some(out_ty);
                            break;
                        }
                    }
                }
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
                        args: __pa,
                    } = &a.kind
                    && asegs.len() >= 2
                    && __pa.parent_ty_args().is_empty()
                    && __pa.ty_args().is_empty()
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
                            let Some(GenericParam::Type(__tp)) = ti_gens.iter().find(|gp| {
                                matches!(gp, GenericParam::Type(__tp7) if { let TypeGenericParam { name, .. } = __tp7.as_ref(); name == &fts[0] })
                            })
                            else {
                                continue;
                            };
                            let TypeGenericParam {
                                fn_bound: Some(fb), ..
                            } = __tp.as_ref()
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
                let assoc_iter_item_hint: Option<TypeId> = if hint.is_none()
                    && let TypeExprKind::Path {
                        segs: p_segs,
                        args: p_args,
                    } = &pte.kind
                    && p_segs.len() == 1
                    && p_args.is_empty()
                    && let ExprKind::MethodCall(__mc) = &a.kind
                    && let MethodCallExpr {
                        method: mm,
                        args: margs,
                        ..
                    } = __mc.as_ref()
                    && matches!(mm.as_str(), "map" | "flat_map" | "filter_map")
                    && margs.len() == 1
                    && (super::super::expr_needs_inference_hint(&margs[0])
                        || self.expr_has_unbound_generic_ret(&margs[0])
                        || matches!(
                            &margs[0].kind,
                            ExprKind::Closure { ret: None, body, .. }
                                if self.expr_has_unbound_generic_ret(body)
                        )) {
                    let p_name = &p_segs[0];
                    fdecl
                        .where_trait_bounds
                        .iter()
                        .chain(imp.block.where_trait_bounds.iter())
                        .find_map(|(lhs_te, tpath, targs)| {
                            let is_p_item = match &lhs_te.kind {
                                TypeExprKind::Path { segs, args } => {
                                    segs.len() == 2
                                        && args.is_empty()
                                        && &segs[0] == p_name
                                        && segs[1] == "Item"
                                }
                                TypeExprKind::Qualified(__qt) => {
                                    let QualifiedTypeExpr {
                                        self_ty: ty,
                                        assoc: item,
                                        ..
                                    } = __qt.as_ref();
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
                                && matches!(
                                    tpath.last().map(String::as_str),
                                    Some("Into" | "Borrow")
                                )
                                && let Some(GenericArg::Type(target_te)) = targs.first()
                            {
                                self.try_resolve_under(
                                    target_te,
                                    imp.mod_id,
                                    None,
                                    None,
                                    &inf_types,
                                    &inf_consts,
                                )
                                .filter(|&t| !self.sema.types.is_unsized(t))
                            } else {
                                None
                            }
                        })
                } else {
                    None
                };
                let ha_res = if let Some(tres) = tuple_slot_hir {
                    tres
                } else if let Some(item_ty) = (i == 0 && hint.is_none())
                    .then_some(match pending_arg0 {
                        Some(super::super::PendingArgHint::IterItem(t)) => Some(t),
                        _ => None,
                    })
                    .flatten()
                    .or(assoc_iter_item_hint)
                {
                    self.check_iter_expr_with_item_hint(a, item_ty)
                } else if i == 0
                    && hint.is_none()
                    && let Some(bin) = box_dyn_inner
                    && let Some(item_ty) = match self.sema.types.get(bin) {
                        TypeKind::DynTrait(dt) => dt
                            .assoc_bindings
                            .iter()
                            .find(|(an, _)| an == "Item")
                            .map(|(_, t)| *t),
                        _ => None,
                    }
                    && !self.sema.types.is_unsized(item_ty)
                    && matches!(
                        &a.kind,
                        ExprKind::MethodCall(__mc)
                            if { let MethodCallExpr { method, args: margs, .. } = __mc.as_ref(); method == "map"
                                && margs.len() == 1
                                && matches!(
                                    &margs[0].kind,
                                    ExprKind::Closure { body: cbody, .. }
                                        if !matches!(cbody.kind, ExprKind::Async(_))
                                            && !matches!(
                                                &cbody.kind,
                                                ExprKind::Block { block: cb, .. }
                                                    if cb.tail.as_deref().is_some_and(|t| matches!(t.kind, ExprKind::Async(_)))
                                            )
                                ) })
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
                    if !matches!(a.kind, ExprKind::Closure { .. }) {
                        return None;
                    }
                    let mut wb = fdecl.where_trait_bounds.clone();
                    wb.extend(imp.block.where_trait_bounds.iter().cloned());
                    let before = inf_types.len() + inf_consts.len();
                    self.infer_generics_from_closure_fn_bound(
                        a,
                        pte,
                        &all_generics,
                        &wb,
                        imp.mod_id,
                        None,
                        &mut inf_types,
                        &mut inf_consts,
                    );
                    if inf_types.len() + inf_consts.len() == before {
                        return None;
                    }
                    self.closure_hint_for_param(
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
                        let impl_fn_te = wb.iter().find_map(|(lhs, tp, ta)| {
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
                        if let GenericParam::Type(__tp) = gp && let TypeGenericParam {
                            name,
                            assoc_bounds,
                            ..
                        } = __tp.as_ref()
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
            if exp_hint.is_none()
                && let TypeExprKind::Path {
                    segs: psegs,
                    args: pargs,
                } = &pte.kind
                && psegs.len() == 1
                && pargs.is_empty()
                && let Some(GenericParam::Type(__tp)) = all_generics
                    .iter()
                    .find(|gp| matches!(gp, GenericParam::Type(__tp8) if { let TypeGenericParam { name, .. } = __tp8.as_ref(); name == &psegs[0] })) && let TypeGenericParam { assoc_bounds, .. } = __tp.as_ref()
            {
                for (tpath, aname, ate) in assoc_bounds {
                    if tpath.last().map(String::as_str) == Some("Future")
                        && aname == "Output"
                        && let Some(out_ty) = self.try_resolve_under(
                            ate,
                            imp.mod_id,
                            None,
                            None,
                            &inf_types,
                            &inf_consts,
                        )
                    {
                        self.arg_future_output = Some(out_ty);
                        break;
                    }
                }
            }
            let saved_prok = self.provisional_result_ok;
            let saved_prer = self.provisional_result_err;
            let fn_bound_opt: Option<&FnBound> = match &match &pte.kind {
                TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                _ => pte,
            }
            .kind
            {
                TypeExprKind::ImplFn(fb) => Some(fb.as_ref()),
                TypeExprKind::Path { segs, args } if segs.len() == 1 && args.is_empty() => {
                    all_generics
                        .iter()
                        .find_map(|gp| match gp {
                            GenericParam::Type(__tp) if let TypeGenericParam {
                                name,
                                fn_bound: Some(fb),
                                ..
                            } = __tp.as_ref() && name == &segs[0] => Some(fb),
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
                                        Some(fb.as_ref())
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
                .is_some_and(|rt| matches!(&rt.kind, TypeExprKind::ImplTrait(_)));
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
            && let TypeExprKind::ImplTrait(__it) = &ret_te.kind
            && let ImplTraitTypeExpr { assoc_bounds, .. } = __it.as_ref()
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
        // Infer unbound impl/fn generic params from associated-type constraints on checked args
        // (e.g. `Lower::<I>::new(f, abi: Callee<I::ABIMachineSpec>, emit_info: I::Info, ...)`).
        if all_generics.iter().any(
            |gp| matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); !inf_types.contains_key(name) }),
        ) {
            fn collect_assoc_reqs_assoc(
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
                    TypeExprKind::Qualified(__qt) if let QualifiedTypeExpr {
                        self_ty: qself,
                        assoc,
                        ..
                    } = __qt.as_ref() && matches!(
                        &qself.kind,
                        TypeExprKind::Path { segs, args }
                            if segs.len() == 1 && args.is_empty() && segs[0] == gp_name
                    ) =>
                    {
                        out.push((assoc.clone(), aty));
                    }
                    TypeExprKind::Ref { inner, .. } => {
                        if let Some(ai) = this.sema.types.deref_inner(aty) {
                            collect_assoc_reqs_assoc(this, inner, ai, gp_name, tpl_mod, out);
                        }
                    }
                    TypeExprKind::Tuple(elems) => {
                        if let TypeKind::Tuple(tt) = this.sema.types.get(aty).clone()
                            && elems.len() == tt.elems.len()
                        {
                            for (pe, &ae) in elems.iter().zip(tt.elems.iter()) {
                                collect_assoc_reqs_assoc(this, pe, ae, gp_name, tpl_mod, out);
                            }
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
                                        collect_assoc_reqs_assoc(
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
            for gp in &all_generics {
                let GenericParam::Type(__tp) = gp
                else {
                    continue;
                }; let TypeGenericParam {
                    name: gp_name,
                    trait_bounds,
                    trait_bound_args,
                    ..
                } = __tp.as_ref();
                if inf_types.contains_key(gp_name) {
                    continue;
                }
                let mut assoc_reqs: Vec<(String, TypeId)> = Vec::new();
                for (pte, ha_opt) in param_tes.iter().zip(checked_args.iter()) {
                    if let Some(ha) = ha_opt {
                        collect_assoc_reqs_assoc(
                            self,
                            pte,
                            ha.ty,
                            gp_name,
                            imp.mod_id,
                            &mut assoc_reqs,
                        );
                    }
                }
                if assoc_reqs.is_empty() {
                    continue;
                }
                let mut bound_tids: Vec<TraitId> = Vec::new();
                for bp in trait_bounds {
                    if let Some(tid) = self.sema.resolve_trait_path(bp, imp.mod_id)
                        && !bound_tids.contains(&tid)
                    {
                        bound_tids.push(tid);
                    }
                }
                for (bp, _) in trait_bound_args {
                    if let Some(tid) = self.sema.resolve_trait_path(bp, imp.mod_id)
                        && !bound_tids.contains(&tid)
                    {
                        bound_tids.push(tid);
                    }
                }
                let matches_all = |sema: &mut crate::rust::sema::Sema, cand: TypeId| -> bool {
                    assoc_reqs.iter().all(|(aname, aty)| {
                        sema.resolve_assoc_type(cand, None, aname) == Some(*aty)
                            || bound_tids.iter().any(|&btid| {
                                sema.resolve_assoc_type(cand, Some(btid), aname) == Some(*aty)
                            })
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
                // Also include direct associated types of scope types (e.g. `B::MInst`).
                let base_scope_len = scope_cands.len();
                for si in 0..base_scope_len {
                    let st = scope_cands[si];
                    if let Some(minst) = self.sema.resolve_assoc_type(st, None, "MInst")
                        && !scope_cands.contains(&minst)
                    {
                        scope_cands.push(minst);
                    }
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
                }
            }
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
                    GenericParam::Type(__tp),
                ) = (ta, gt_gp)
                    && let TypeGenericParam {
                        default: Some(def_te),
                        ..
                    } = __tp.as_ref()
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
                |gp| matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); !inf_types.contains_key(name) }),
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
                                ItemKind::TypeAlias(__ta) if let TypeAliasDecl { name, ty, .. } = __ta.as_ref() && name == "Error" => {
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
                GenericParam::Type(__tp) => {
                    let TypeGenericParam { name, .. } = __tp.as_ref();
                    !inf_types.contains_key(name)
                }
                GenericParam::Const(__cp) => {
                    let ConstGenericParam { name, .. } = __cp.as_ref();
                    !inf_consts.contains_key(name)
                }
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
                        GenericParam::Type(__tp) => {
                            let TypeGenericParam { name, .. } = __tp.as_ref();
                            !inf_types.contains_key(name)
                        }
                        GenericParam::Const(__cp) => {
                            let ConstGenericParam { name, .. } = __cp.as_ref();
                            !inf_consts.contains_key(name)
                        }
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
                                        ItemKind::TypeAlias(__ta)
                                            if let TypeAliasDecl { name, ty, .. } =
                                                __ta.as_ref()
                                                && name == "Item" =>
                                        {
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
                GenericParam::Type(__tp) => {
                    let TypeGenericParam { name, .. } = __tp.as_ref();
                    !inf_types.contains_key(name)
                }
                GenericParam::Const(__cp) => {
                    let ConstGenericParam { name, .. } = __cp.as_ref();
                    !inf_consts.contains_key(name)
                }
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
                    && let TypeExprKind::ImplTrait(__it) = &ep_te.kind
                    && let ImplTraitTypeExpr { assoc_bounds, .. } = __it.as_ref()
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
                                ItemKind::TypeAlias(__ta)
                                    if let TypeAliasDecl { name, ty, .. } = __ta.as_ref()
                                        && name == &ab_name =>
                                {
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
    pub(in super::super) fn instantiate_trait_method_direct(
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
                GenericParam::Type(__tp) => {
                    let TypeGenericParam { name, .. } = __tp.as_ref();
                    if let Some(&tid) = impl_subst.types.get(name) {
                        mono_args.push(MonoArg::Type(tid));
                    }
                }
                GenericParam::Const(__cp) => {
                    let ConstGenericParam { name, .. } = __cp.as_ref();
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
}
