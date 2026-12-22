//! Pass A argument checking (non-deferred arguments, then untyped literals and `.cast()`).

use super::*;

impl<'a> BodyChecker<'a> {
    pub(super) fn run_pass_a(
        &mut self,
        ctx: &GenericCallCtx<'_>,
        key: &MonoFnKey,
        state: &mut GenericCallState,
    ) -> Result<(), RustError> {
        let GenericCallCtx {
            self_ty,
            decl,
            args,
            param_tes,
            ..
        } = *ctx;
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
                        ExprKind::Path { segs, args: __pa }
                            if segs.len() >= 2
                                && __pa.parent_ty_args().is_empty()
                                && __pa.ty_args().is_empty() =>
                        {
                            sema.resolve_generic_enum_variant_path(segs, mod_id)
                                .is_some()
                                || (sema
                                    .resolve_enum_variant_path(segs, mod_id, self_ty)
                                    .is_none()
                                    && super::super::ast_util::expr_needs_inference_hint(e))
                        }
                        ExprKind::Call { callee, .. }
                            if matches!(
                                &callee.kind,
                                ExprKind::Path { segs, args: __pa }
                                    if segs.len() >= 2
                                        && __pa.parent_ty_args().is_empty()
                                        && __pa.ty_args().is_empty()
                                        && sema.resolve_generic_enum_variant_path(segs, mod_id).is_some()
                            ) =>
                        {
                            true
                        }
                        ExprKind::StructLit(__sl)
                            if let StructLitExpr { path, .. } = __sl.as_ref()
                                && (sema
                                    .resolve_enum_variant_path(path, mod_id, self_ty)
                                    .is_some()
                                    || sema.resolve_type_path(path, mod_id, self_ty).is_some()) =>
                        {
                            false
                        }
                        _ => super::super::ast_util::expr_needs_inference_hint(e),
                    })
                || matches!(
                    &e.kind,
                    ExprKind::MethodCall(__mc)
                        if { let MethodCallExpr { method, ty_args, args, .. } = __mc.as_ref(); method == "cast" && ty_args.is_empty() && args.is_empty() })
        };
        let outer_rfo = self.arg_future_output;
        let outer_try_ok = self.try_ok_hint;
        if decl.name == "parse_terminated"
            && let Some(ok_t) = outer_try_ok
            && let Some(GenericParam::Type(__tp)) = decl.generics.first()
            && let TypeGenericParam { name, .. } = __tp.as_ref()
        {
            state.inf_types.entry(name.clone()).or_insert(ok_t);
        }
        let pending_arg0 = self.pending_arg0_hint.take();
        state.outer_rfo = outer_rfo;
        state.outer_try_ok = outer_try_ok;
        state.pending_arg0 = pending_arg0;
        // For calls like `div.when_some(state.read(cx).handle_to_track(), |this, handle| this.track_scroll(handle)...)`
        // where a Pass-A arg has an unbound generic return whose parameter type depends on a
        // generic param `T` that is also a parameter of a deferred closure arg, scan the closure
        // body with its already-resolvable params (`this: Self`) in `hint_env` to seed `T`.
        let any_a_unbound = args
            .iter()
            .zip(param_tes.iter())
            .enumerate()
            .any(|(i, (a, pte))| {
                !state.defer_to_b[i]
                    && state.checked_args[i].is_none()
                    && self.expr_has_unbound_generic_ret(a)
                    && self
                        .try_resolve_under(
                            pte,
                            ctx.tpl_mod,
                            ctx.self_ty,
                            ctx.eff_impl_subst,
                            &state.inf_types,
                            &state.inf_consts,
                        )
                        .is_none()
            });
        if any_a_unbound {
            for (j, (ca, cpte)) in args.iter().zip(param_tes.iter()).enumerate() {
                if !state.defer_to_b[j] {
                    continue;
                }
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
                let fb_params_opt: Option<Vec<TypeExpr>> = match &unwrapped.kind {
                    TypeExprKind::ImplFn(fb) => Some(fb.params.clone()),
                    TypeExprKind::FnPtr(__fp) => {
                        let FnPtrTypeExpr { params: fps, .. } = __fp.as_ref();
                        Some(fps.clone())
                    }
                    TypeExprKind::Path { segs, args: pa } if segs.len() == 1 && pa.is_empty() => {
                        decl.generics.iter().find_map(|g| match g {
                            GenericParam::Type(__tp)
                                if let TypeGenericParam {
                                    name,
                                    fn_bound: Some(fb),
                                    ..
                                } = __tp.as_ref()
                                    && name == &segs[0] =>
                            {
                                Some(fb.params.clone())
                            }
                            _ => None,
                        })
                    }
                    _ => None,
                };
                let Some(fb_params) = fb_params_opt else {
                    continue;
                };
                if fb_params.len() != cparams.len() {
                    continue;
                }
                let mark = self.hint_env.len();
                let mut unresolved_slots = Vec::new();
                for (cp, fbp) in cparams.iter().zip(fb_params.iter()) {
                    if let Some(resolved_p) = self.try_resolve_under(
                        fbp,
                        ctx.tpl_mod,
                        ctx.self_ty,
                        ctx.eff_impl_subst,
                        &state.inf_types,
                        &state.inf_consts,
                    ) {
                        self.push_pat_hint_bindings(&cp.pat, resolved_p, "");
                    } else if let PatKind::Ident {
                        name: cp_name,
                        subpat: None,
                        ..
                    } = &cp.pat.kind
                    {
                        unresolved_slots.push((cp_name.clone(), fbp));
                    }
                }
                for (cp_name, fbp) in unresolved_slots {
                    if let Some(inferred_ty) = self.scan_expr_for_var_hint(&cp_name, cbody) {
                        self.sema.unify_type_expr(
                            fbp,
                            inferred_ty,
                            &decl.generics,
                            &mut state.inf_types,
                            &mut state.inf_consts,
                            ctx.tpl_mod,
                            ctx.self_ty,
                        );
                    }
                }
                self.hint_env.truncate(mark);
            }
        }
        for pass_untyped in [false, true] {
            if pass_untyped {
                self.seed_pass_a_untyped(ctx, state);
            }
            for (i, (a, pte)) in args.iter().zip(param_tes.iter()).enumerate() {
                if state.defer_to_b[i] || state.checked_args[i].is_some() {
                    continue;
                }
                let def_a = is_deferred_a(a, self.sema, self.mod_id)
                    || (is_trait_bound_arg_param(decl, pte)
                        && self.expr_has_unbound_generic_ret(a));
                if def_a != pass_untyped {
                    continue;
                }
                let hint =
                    self.compute_pass_a_initial_hint(ctx, key, state, pass_untyped, i, a, pte);
                self.eval_pass_a_arg(ctx, state, i, a, pte, hint)?;
            }
        }
        Ok(())
    }

    fn eval_pass_a_arg(
        &mut self,
        ctx: &GenericCallCtx<'_>,
        state: &mut GenericCallState,
        i: usize,
        a: &Expr,
        pte: &TypeExpr,
        mut hint: Option<TypeId>,
    ) -> Result<(), RustError> {
        let GenericCallCtx {
            tpl_mod,
            self_ty,
            eff_impl_subst,
            decl,
            args,
            expected,
            span,
            ..
        } = *ctx;
        let try_ok_is_nested_result_closure = state.try_ok_is_nested_result_closure;
        let outer_rfo = state.outer_rfo;
        let pending_arg0 = state.pending_arg0;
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
                &mut state.inf_types,
                &mut state.inf_consts,
                tpl_mod,
                self_ty,
            );
            if hint.is_none() {
                hint = self.try_resolve_under(
                    pte,
                    tpl_mod,
                    self_ty,
                    eff_impl_subst,
                    &state.inf_types,
                    &state.inf_consts,
                );
            }
        }
        let borrow_closure_hint =
            |this: &mut Self, target_te: &TypeExpr| -> Option<(Vec<TypeId>, Option<TypeId>)> {
                let mut borrow_inf_t = state.inf_types.clone();
                let added = this.fill_borrow_target_types(
                    &decl.generics,
                    &decl.where_trait_bounds,
                    tpl_mod,
                    self_ty,
                    eff_impl_subst,
                    &state.inf_types,
                    &state.inf_consts,
                    &mut borrow_inf_t,
                );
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
                    &state.inf_consts,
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
                &state.inf_types,
                &state.inf_consts,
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
                &state.inf_types,
                &state.inf_consts,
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
                if let GenericParam::Type(__tp) = gp
                    && let TypeGenericParam {
                        name, assoc_bounds, ..
                    } = __tp.as_ref()
                    && name == &segs[0]
                {
                    for (_, _, ate) in assoc_bounds {
                        if let Some(resolved_at) = self.try_resolve_under(
                            ate,
                            tpl_mod,
                            self_ty,
                            eff_impl_subst,
                            &state.inf_types,
                            &state.inf_consts,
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
                    &state.inf_types,
                    &state.inf_consts,
                ) && let TypeKind::DynTrait(dt) = self.sema.types.get(resolved_at).clone()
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
            &state.inf_types,
            &state.inf_consts,
        );
        let saved_rpit_inner = arg_inner_csig.map(|ics| self.rpit_inner_fn_sig.replace(ics));
        if self.provisional_result_err.is_none()
            && let Some(err_ty) = arg_inner_err
        {
            self.provisional_result_err = Some(err_ty);
        }
        let saved_csig = self.expected_closure_sig.take();
        let ret_is_non_fn_rpit = decl
            .ret
            .as_ref()
            .is_some_and(|rt| matches!(&rt.kind, TypeExprKind::ImplTrait(_)));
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
                        StmtKind::Let(__ls) => {
                            let LetStmt { init, else_blk, .. } = __ls.as_ref();
                            init.as_ref().is_some_and(poll_body_needs_ret_hint)
                                || else_blk.as_ref().is_some_and(blk_needs_ret_hint)
                        }
                        StmtKind::Item(_) => false,
                    }) || b.tail.as_deref().is_some_and(poll_body_needs_ret_hint)
                }
                match &e.kind {
                    ExprKind::Block { block, .. } => blk_needs_ret_hint(block),
                    ExprKind::Loop { body, .. } => blk_needs_ret_hint(body),
                    ExprKind::While(__wh) => {
                        let WhileExpr { body, .. } = __wh.as_ref();
                        blk_needs_ret_hint(body)
                    }
                    ExprKind::WhileLet(__wl) => {
                        let WhileLetExpr { body, .. } = __wl.as_ref();
                        blk_needs_ret_hint(body)
                    }
                    ExprKind::For(__fe) => {
                        let ForExpr { body, .. } = __fe.as_ref();
                        blk_needs_ret_hint(body)
                    }
                    ExprKind::Return { value: Some(v) } => poll_body_needs_ret_hint(v),
                    ExprKind::MethodCall(__mc)
                        if let MethodCallExpr { method, args, .. } = __mc.as_ref()
                            && args.is_empty()
                            && matches!(method.as_str(), "into" | "try_into") =>
                    {
                        true
                    }
                    ExprKind::If {
                        then_blk,
                        else_expr,
                        ..
                    } => {
                        blk_needs_ret_hint(then_blk)
                            || else_expr.as_deref().is_some_and(poll_body_needs_ret_hint)
                    }
                    ExprKind::IfLet(__il) => {
                        let IfLetExpr {
                            then_blk,
                            else_expr,
                            ..
                        } = __il.as_ref();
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
                        super::super::expr_needs_inference_hint(&args[0])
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
                    GenericParam::Type(__tp)
                        if let TypeGenericParam {
                            name,
                            trait_bound_args,
                            ..
                        } = __tp.as_ref()
                            && name == pname =>
                    {
                        trait_bound_args.iter().find_map(|(bp, ba)| {
                            (bp.last().map(String::as_str) == Some("ContainsToken"))
                                .then(|| match ba.first() {
                                    Some(GenericArg::Type(t)) => Some(t.clone()),
                                    _ => None,
                                })
                                .flatten()
                        })
                    }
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
                    &state.inf_types,
                    &state.inf_consts,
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
                            GenericParam::Type(__tp)
                                if { let TypeGenericParam { name, trait_bound_args, .. } = __tp.as_ref(); name == &psegs[0]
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
                                    }) })
                    }) || decl.where_trait_bounds.iter().any(|(lhs, bp, _)| {
                        let last = bp.last().map(String::as_str);
                        matches!(last, Some("Parser" | "ModalParser"))
                            && (last == Some("ModalParser")
                                || self
                                    .sema
                                    .resolve_trait_path(bp, tpl_mod)
                                    .is_some_and(|tid| {
                                        self.sema.traits[tid.0 as usize].decl.items.iter().any(
                                            |it| {
                                                matches!(
                                                    it,
                                                    TraitItem::Fn(fd)
                                                        if fd.name == "parse_next"
                                                )
                                            },
                                        )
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
        #[cfg(feature = "std")]
        if std::env::var_os("BADC_TRACE_ERRORS").is_some()
            && self.sema.modules[self.mod_id]
                .path_prefix
                .contains("git_store")
            && let Some((_, Some(rt))) = merged_csig
            && self.sema.types.type_name(rt) == "Option<()>"
        {
            eprintln!(
                "[BADC_TRACE_PASS_A] fn={} merged_csig=Option<()> saved={:?} inf_types={:?}",
                decl.name,
                saved_csig
                    .as_ref()
                    .and_then(|(_, r)| r.map(|t| self.sema.types.type_name(t))),
                state
                    .inf_types
                    .iter()
                    .map(|(k, v)| (k.as_str(), self.sema.types.type_name(*v)))
                    .collect::<Vec<_>>()
            );
        }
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
            let from_where = decl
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
                        self.try_resolve_under(
                            lhs_te,
                            tpl_mod,
                            self_ty,
                            eff_impl_subst,
                            &state.inf_types,
                            &state.inf_consts,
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
                            &state.inf_types,
                            &state.inf_consts,
                        )
                    } else {
                        None
                    }
                });
            from_where.or_else(|| {
                decl.generics.iter().find_map(|gp| {
                    let GenericParam::Type(__tp) = gp else {
                        return None;
                    };
                    let TypeGenericParam {
                        name,
                        trait_bound_args,
                        ..
                    } = __tp.as_ref();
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
                                &state.inf_types,
                                &state.inf_consts,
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
            && super::super::ast_util::expr_needs_inference_hint(a)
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
            && let TypeExprKind::DynTrait(__dt) = &dyn_te.kind
            && let DynTraitTypeExpr {
                fn_bound: Some(fb), ..
            } = __dt.as_ref()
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
                        ExprKind::Call { .. } | ExprKind::MethodCall(_)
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
                            &mut state.inf_types,
                            &mut state.inf_consts,
                            umod,
                            self_ty,
                        );
                        if self
                            .try_resolve_under(
                                pte,
                                tpl_mod,
                                self_ty,
                                eff_impl_subst,
                                &state.inf_types,
                                &state.inf_consts,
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
                &state.inf_types,
                &state.inf_consts,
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
            && let Some(GenericParam::Type(__tp)) = decl
                .generics
                .iter()
                .find(|gp| matches!(gp, GenericParam::Type(__tp1) if { let TypeGenericParam { name, .. } = __tp1.as_ref(); name == &psegs[0] })) && let TypeGenericParam { trait_bounds, .. } = __tp.as_ref()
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
                            && let Ok((cv, _)) =
                                self.sema
                                    .eval_const_expr(len_expr, Some(TY_USIZE), imp_mod, None)
                            && cv.as_i128() == Some(0)
                            && let Ok(arr_ty) = self.sema.resolve_type(&imp_target, imp_mod, None)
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
                    GenericParam::Type(__tp)
                        if let TypeGenericParam {
                            name,
                            trait_bound_args,
                            ..
                        } = __tp.as_ref()
                            && name == pname =>
                    {
                        trait_bound_args.iter().find_map(|(bp, ba)| {
                            (bp.last().map(String::as_str) == Some("Into"))
                                .then(|| match ba.first() {
                                    Some(GenericArg::Type(t)) => Some(t.clone()),
                                    _ => None,
                                })
                                .flatten()
                        })
                    }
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
                    &state.inf_types,
                    &state.inf_consts,
                )
                && let Some(from_tid) = self.sema.core_trait_id("convert", "From")
            {
                self.sema.sync_trait_impl_index();
                let mut uniq_int: Option<TypeId> = None;
                let mut multi_int = false;
                for imp_idx in self.sema.collect_trait_impl_candidates(from_tid, target_ty) {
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
        if hint.is_none() {
            let (t_param_name, is_ref_param) = match &pte.kind {
                TypeExprKind::Ref {
                    mutable: false,
                    inner,
                } => match &inner.kind {
                    TypeExprKind::Path { segs, args } if segs.len() == 1 && args.is_empty() => {
                        (Some(segs[0].as_str()), true)
                    }
                    _ => (None, false),
                },
                TypeExprKind::Path { segs, args } if segs.len() == 1 && args.is_empty() => {
                    (Some(segs[0].as_str()), false)
                }
                _ => (None, false),
            };
            if let Some(tname) = t_param_name
                && !is_ref_param
            {
                let mut peeled_a = a;
                while let ExprKind::MethodCall(__mc) = &peeled_a.kind
                    && let MethodCallExpr {
                        receiver, method, ..
                    } = __mc.as_ref()
                {
                    if matches!(method.as_str(), "with_tag") {
                        peeled_a = receiver.as_ref();
                    } else {
                        break;
                    }
                }
                if let ExprKind::Call {
                    callee,
                    args: cargs,
                } = &peeled_a.kind
                    && let ExprKind::Path { segs, args: __pa } = &callee.kind
                    && segs.len() >= 2
                    && __pa.parent_ty_args().is_empty()
                    && __pa.ty_args().is_empty()
                    && let Some(raw_pgid) = self
                        .sema
                        .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                    && let pgid = self.unwrap_generic_type_alias(raw_pgid)
                {
                    if self.sema.generic_types[pgid.0 as usize].generics.len() == 1 {
                        let gp_bound_args = decl.generics.iter().find_map(|gp| match gp {
                            GenericParam::Type(__tp)
                                if let TypeGenericParam {
                                    name,
                                    trait_bound_args,
                                    ..
                                } = __tp.as_ref()
                                    && name == tname =>
                            {
                                Some(trait_bound_args.as_slice())
                            }
                            _ => None,
                        });
                        for (tpath, targs) in
                            gp_bound_args
                                .into_iter()
                                .flatten()
                                .map(|(tp, ta)| (tp, ta))
                                .chain(decl.where_trait_bounds.iter().filter_map(
                                    |(lhs_te, tp, ta)| {
                                        matches!(
                                            &lhs_te.kind,
                                            TypeExprKind::Path { segs: ls, args: la }
                                                if ls.len() == 1 && la.is_empty() && ls[0] == tname
                                        )
                                        .then_some((tp, ta))
                                    },
                                ))
                        {
                            if tpath.last().map(String::as_str) == Some("Pointer")
                                && let Some(GenericArg::Type(target_te)) = targs.first()
                                && let Some(target_ty) = self.try_resolve_under(
                                    target_te,
                                    tpl_mod,
                                    self_ty,
                                    eff_impl_subst,
                                    &state.inf_types,
                                    &state.inf_consts,
                                )
                                && !self.sema.types.is_unsized(target_ty)
                                && let Ok(pty) = self.sema.instantiate_generic_type_mono(
                                    pgid,
                                    vec![MonoArg::Type(target_ty)],
                                    a.span,
                                )
                            {
                                hint = Some(pty);
                                break;
                            }
                        }
                    }
                    if hint.is_none()
                        && cargs.is_empty()
                        && matches!(segs.last().map(String::as_str), Some("default" | "new"))
                        && !self.ty_trait_bound_hints.is_empty()
                    {
                        let mut req_tids: Vec<TraitId> = Vec::new();
                        for gp in &decl.generics {
                            if let GenericParam::Type(__tp) = gp
                                && let TypeGenericParam {
                                    name,
                                    trait_bounds,
                                    trait_bound_args,
                                    ..
                                } = __tp.as_ref()
                                && name == tname
                            {
                                for tp in trait_bounds {
                                    if let Some(tid) = self.sema.resolve_trait_path(tp, tpl_mod) {
                                        req_tids.push(tid);
                                    }
                                }
                                for (tp, _) in trait_bound_args {
                                    if let Some(tid) = self.sema.resolve_trait_path(tp, tpl_mod) {
                                        req_tids.push(tid);
                                    }
                                }
                            }
                        }
                        for (lhs_te, tp, _) in &decl.where_trait_bounds {
                            if matches!(
                                &lhs_te.kind,
                                TypeExprKind::Path { segs: ls, args: la }
                                    if ls.len() == 1 && la.is_empty() && ls[0] == tname
                            ) && let Some(tid) = self.sema.resolve_trait_path(tp, tpl_mod)
                            {
                                req_tids.push(tid);
                            }
                        }
                        if !req_tids.is_empty() {
                            let mut uniq: Option<TypeId> = None;
                            let mut multi = false;
                            for (&cand_ty, bounds) in &self.ty_trait_bound_hints {
                                if self.sema.mono_type_origin.get(&cand_ty).is_some_and(
                                    |(og, _)| self.unwrap_generic_type_alias(*og) == pgid,
                                ) && req_tids
                                    .iter()
                                    .any(|rt| bounds.iter().any(|(bt, _)| bt == rt))
                                {
                                    if uniq.is_some_and(|u| u != cand_ty) {
                                        multi = true;
                                        break;
                                    }
                                    uniq = Some(cand_ty);
                                }
                            }
                            if !multi && let Some(cty) = uniq {
                                hint = Some(cty);
                            }
                        }
                    }
                }
            }
            if !decl.where_trait_bounds.is_empty() {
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
                                &state.inf_types,
                                &state.inf_consts,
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
        }
        if hint.is_none() && decl.name == "is_safe" && !decl.generics.is_empty() {
            let mut tmp_t = state.inf_types.clone();
            for gp in &decl.generics {
                if let GenericParam::Type(__tp) = gp
                    && let TypeGenericParam { name, .. } = __tp.as_ref()
                {
                    tmp_t.entry(name.clone()).or_insert(TY_UNIT);
                }
            }
            hint = self.try_resolve_under(
                pte,
                tpl_mod,
                self_ty,
                eff_impl_subst,
                &tmp_t,
                &state.inf_consts,
            );
        }
        let saved_prok = self.provisional_result_ok;
        let saved_prer = self.provisional_result_err;
        let saved_rfo = self.arg_future_output.take();
        let mut set_arg_rfo = false;
        let is_async_closure_id_wrapper = args.len() == 1
            && matches!(
                &a.kind,
                ExprKind::Closure { body, .. }
                    if matches!(body.kind, ExprKind::Async(_))
            )
            && matches!(
                (&pte.kind, decl.ret.as_ref().map(|r| &r.kind)),
                (
                    TypeExprKind::Path { segs: ps, args: pa },
                    Some(TypeExprKind::Path { segs: rs, args: ra })
                ) if ps.len() == 1 && pa.is_empty() && rs == ps && ra.is_empty()
            );
        let is_closure_ret_passthrough = matches!(a.kind, ExprKind::Closure { .. }) && {
            let unw = match &pte.kind {
                TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                _ => pte,
            };
            let fb_ret_name = match &unw.kind {
                TypeExprKind::ImplFn(fb) => fb.ret.as_deref(),
                TypeExprKind::Path { segs, args: pa } if segs.len() == 1 && pa.is_empty() => {
                    decl.generics.iter().find_map(|g| match g {
                        GenericParam::Type(__tp)
                            if let TypeGenericParam {
                                name,
                                fn_bound: Some(fb),
                                ..
                            } = __tp.as_ref()
                                && name == &segs[0] =>
                        {
                            fb.ret.as_deref()
                        }
                        _ => None,
                    })
                }
                _ => None,
            }
            .and_then(|rt| match &rt.kind {
                TypeExprKind::Path { segs, args } if segs.len() == 1 && args.is_empty() => {
                    Some(segs[0].as_str())
                }
                _ => None,
            });
            fb_ret_name.is_some_and(|rname| match decl.ret.as_ref().map(|r| &r.kind) {
                Some(TypeExprKind::Path { segs, args }) if segs.len() == 1 && args.is_empty() => {
                    segs[0] == rname
                }
                Some(TypeExprKind::Path { segs, args })
                    if matches!(segs.last().map(String::as_str), Some("Result" | "Option"))
                        && let Some(GenericArg::Type(TypeExpr {
                            kind:
                                TypeExprKind::Path {
                                    segs: asg,
                                    args: aa,
                                },
                            ..
                        })) = args.first() =>
                {
                    asg.len() == 1 && aa.is_empty() && asg[0] == rname
                }
                _ => false,
            })
        };
        if saved_rfo.is_some()
            && ((args.len() == 1
                && matches!(
                    decl.name.as_str(),
                    "pin" | "new" | "new_unchecked" | "maybe_done" | "Ok" | "Some"
                )
                && matches!(a.kind, ExprKind::Async(_)))
                || is_async_closure_id_wrapper
                || is_closure_ret_passthrough)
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
            && let Some(GenericParam::Type(__tp)) = decl
                .generics
                .iter()
                .find(|gp| matches!(gp, GenericParam::Type(__tp2) if { let TypeGenericParam { name, .. } = __tp2.as_ref(); name == &psegs[0] })) && let TypeGenericParam { assoc_bounds, .. } = __tp.as_ref()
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
                        &state.inf_types,
                        &state.inf_consts,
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
                        &state.inf_types,
                        &state.inf_consts,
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
                    &state.inf_types,
                    &state.inf_consts,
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
                    TypeExprKind::Qualified(__qt)
                        if { let QualifiedTypeExpr { self_ty: qst, assoc, .. } = __qt.as_ref(); assoc == "Output"
                            && matches!(&qst.kind, TypeExprKind::Path { segs: bs, args: ba } if bs.len() == 1 && ba.is_empty() && &bs[0] == p_name) })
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
            && let Some(GenericParam::Type(__tp)) = decl
                .generics
                .iter()
                .find(|gp| matches!(gp, GenericParam::Type(__tp3) if { let TypeGenericParam { name, .. } = __tp3.as_ref(); name == &psegs[0] })) && let TypeGenericParam {
                fn_bound: Some(fb), ..
            } = __tp.as_ref()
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
                    GenericParam::Type(__tp) if { let TypeGenericParam {
                        name,
                        trait_bounds,
                        assoc_bounds,
                        ..
                    } = __tp.as_ref(); name == &rsegs[0]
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
                                }))) })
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
                kind: TypeExprKind::ImplTrait(__it),
                ..
            }) = &decl.ret
            && let ImplTraitTypeExpr {
                assoc_bounds: ret_abs,
                ..
            } = __it.as_ref()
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
                    TypeExprKind::Qualified(__qt)
                        if { let QualifiedTypeExpr { self_ty: qst, assoc, .. } = __qt.as_ref(); assoc == "Output"
                            && matches!(&qst.kind, TypeExprKind::Path { segs: bs, args: ba } if bs.len() == 1 && ba.is_empty() && &bs[0] == p_name) }))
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
            && let Some(GenericParam::Type(__tp)) = decl
                .generics
                .iter()
                .find(|gp| matches!(gp, GenericParam::Type(__tp4) if { let TypeGenericParam { name, .. } = __tp4.as_ref(); name == &psegs[0] })) && let TypeGenericParam {
                fn_bound: Some(fb), ..
            } = __tp.as_ref()
            && let Some(fb_ret) = fb.ret.as_deref()
        {
            let (r_mod, exp_ret) = self.expand_type_alias_for_unify(tpl_mod, fb_ret.clone());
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
                            &state.inf_types,
                            &state.inf_consts,
                        )
                        .or_else(|| {
                            (r_mod != tpl_mod).then(|| {
                                self.try_resolve_under(
                                    ok_te,
                                    r_mod,
                                    self_ty,
                                    eff_impl_subst,
                                    &state.inf_types,
                                    &state.inf_consts,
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
                            &state.inf_types,
                            &state.inf_consts,
                        )
                        .or_else(|| {
                            (r_mod != tpl_mod).then(|| {
                                self.try_resolve_under(
                                    err_te,
                                    r_mod,
                                    self_ty,
                                    eff_impl_subst,
                                    &state.inf_types,
                                    &state.inf_consts,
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
                        &state.inf_types,
                        &state.inf_consts,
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
                        &state.inf_types,
                        &state.inf_consts,
                    )
                {
                    self.provisional_result_err = Some(err_ty);
                }
            } else if pargs.len() == 1
                && let Some(agid) = self.sema.resolve_generic_type_path(psegs, tpl_mod)
                && let crate::rust::sema::generics::GenericTypeKind::Alias(aliased) =
                    self.sema.generic_types[agid.0 as usize].kind.clone()
                && let alias_mod = self.sema.generic_types[agid.0 as usize].mod_id
                && let alias_gens = self.sema.generic_types[agid.0 as usize].generics.clone()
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
                                    && let Some(GenericParam::Type(__tp)) = alias_gens.iter().find(|gp| {
                                        matches!(gp, GenericParam::Type(__tp5) if { let TypeGenericParam { name, .. } = __tp5.as_ref(); name == &es[0] })
                                    }) && let TypeGenericParam {
                                        default: Some(def_te),
                                        ..
                                    } = __tp.as_ref()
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
                        &state.inf_types,
                        &state.inf_consts,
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
                                let ExprKind::Path { segs, args: __pa } = &callee.kind
                                else {
                                    return None;
                                }; let parent_ty_args = __pa.parent_ty_args();
                                if segs.len() < 2 || !parent_ty_args.is_empty() {
                                    return None;
                                }
                                this.sema
                                    .resolve_generic_type_path(&segs[..segs.len() - 1], this.mod_id)
                                    .map(|g| this.unwrap_generic_type_alias(g))?
                            }
                            ExprKind::StructLit(__sl) if let StructLitExpr { path, ty_args, .. } = __sl.as_ref() && ty_args.is_empty() => this
                                .sema
                                .resolve_generic_type_path(path, this.mod_id)
                                .map(|g| this.unwrap_generic_type_alias(g))?,
                            _ => return None,
                        };
                        let mut bounds: Vec<(Vec<String>, Vec<GenericArg>)> = Vec::new();
                        for gp in &decl.generics {
                            if let GenericParam::Type(__tp) = gp && let TypeGenericParam {
                                name,
                                trait_bound_args,
                                ..
                            } = __tp.as_ref()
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
                                        &state.inf_types,
                                        &state.inf_consts,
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
                        let ExprKind::MethodCall(__mc) = &a.kind
                        else {
                            return None;
                        }; let MethodCallExpr {
                            receiver: mrecv,
                            method: mm,
                            args: margs,
                            ..
                        } = __mc.as_ref();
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
                                    if let StmtKind::Let(__ls) = &st.kind && let LetStmt { pat, ty, init, .. } = __ls.as_ref() {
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
                        let mut local_t = state.inf_types.clone();
                        let mut local_c = state.inf_consts.clone();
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
        let hint_is_dyn_iter = hint.is_some_and(
            |ht| matches!(self.sema.types.get(ht), TypeKind::DynTrait(dt) if dt.name == "Iterator"),
        );
        let param_iter_item_hint = if hint.is_none() || hint_is_dyn_iter {
            match &pte.kind {
                TypeExprKind::ImplTrait(__it) => {
                    let ImplTraitTypeExpr { assoc_bounds, .. } = __it.as_ref();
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
                        let GenericParam::Type(__tp) = gp else {
                            return None;
                        };
                        let TypeGenericParam {
                            name, assoc_bounds, ..
                        } = __tp.as_ref();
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
                                ExprKind::MethodCall(__mc)
                                    if { let MethodCallExpr { method, args: margs, .. } = __mc.as_ref(); matches!(method.as_str(), "map" | "flat_map" | "filter_map")
                                        && margs.len() == 1
                                        && (matches!(
                                            &margs[0].kind,
                                            ExprKind::Path { segs, args: __pa }
                                                if __pa.parent_ty_args().is_empty()
                                                    && __pa.ty_args().is_empty()
                                                    && matches!(
                                                        segs.last().map(String::as_str),
                                                        Some("into" | "from")
                                                    )
                                        ) || super::super::expr_needs_inference_hint(&margs[0])
                                            || self.expr_has_unbound_generic_ret(&margs[0])
                                            || matches!(
                                                &margs[0].kind,
                                                ExprKind::Closure { ret: None, body, .. }
                                                    if self.expr_has_unbound_generic_ret(body)
                                            )) });
                            if !needs_into_target {
                                return None;
                            }
                            decl.where_trait_bounds
                                .iter()
                                .find_map(|(lhs_te, tpath, targs)| {
                                    let is_p_item = match &lhs_te.kind {
                                        TypeExprKind::Path { segs, args } => {
                                            segs.len() == 2
                                                && args.is_empty()
                                                && &segs[0] == p_name
                                                && segs[1] == "Item"
                                        }
                                        TypeExprKind::Qualified(__qt) => { let QualifiedTypeExpr {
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
                                        resolve_iter_item_te(self, target_te)
                                    } else {
                                        None
                                    }
                                })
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
            let r_te_opt = decl
                .generics
                .iter()
                .find_map(|gp| {
                    if let GenericParam::Type(__tp) = gp
                        && let TypeGenericParam {
                            name, assoc_bounds, ..
                        } = __tp.as_ref()
                        && name == s_name
                    {
                        assoc_bounds.iter().find_map(|(bp, an, rhs)| {
                            (bp.last().map(String::as_str) == Some("IntoIterator") && an == "Item")
                                .then_some(rhs)
                        })
                    } else {
                        None
                    }
                })
                .or_else(|| {
                    decl.where_assoc_bounds
                        .iter()
                        .find_map(|(lhs, bp, an, rhs)| {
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
                        if let GenericParam::Type(__tp) = gp
                            && let TypeGenericParam {
                                name,
                                trait_bound_args,
                                ..
                            } = __tp.as_ref()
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
                let check_bounds = |this: &mut Self, bp: &[String], bargs: &[GenericArg]| {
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
                                    &state.inf_types,
                                    &state.inf_consts,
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
                    if let GenericParam::Type(__tp) = gp
                        && let TypeGenericParam {
                            name,
                            trait_bound_args,
                            ..
                        } = __tp.as_ref()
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
        let a_is_closure_or_ref_closure = matches!(
            match &a.kind {
                ExprKind::Unary {
                    op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                    expr: inner,
                } => &inner.kind,
                k => k,
            },
            ExprKind::Closure { .. }
        );
        let saved_tok_acc_arg = if self.nom_parser_ie.is_some()
            && (matches!(
                decl.name.as_str(),
                "repeat" | "separated" | "separated0" | "separated1" | "repeat_till" | "opt"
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
        } else if a_is_closure_or_ref_closure
            && !is_closure_ret_passthrough
            && self.try_ok_hint.is_some()
        {
            let unw = match &pte.kind {
                TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                _ => pte,
            };
            let fb_ret_opt = match &unw.kind {
                TypeExprKind::ImplFn(fb) => fb.ret.as_deref(),
                TypeExprKind::Path { segs, args: pa } if segs.len() == 1 && pa.is_empty() => {
                    decl.generics.iter().find_map(|g| match g {
                        GenericParam::Type(__tp)
                            if let TypeGenericParam {
                                name,
                                fn_bound: Some(fb),
                                ..
                            } = __tp.as_ref()
                                && name == &segs[0] =>
                        {
                            fb.ret.as_deref()
                        }
                        _ => None,
                    })
                }
                _ => None,
            };
            if let Some(TypeExpr {
                kind:
                    TypeExprKind::Path {
                        segs: rsegs,
                        args: rargs,
                    },
                ..
            }) = fb_ret_opt
                && matches!(rsegs.last().map(String::as_str), Some("Result" | "Option"))
                && let Some(GenericArg::Type(ok_te)) = rargs.first()
                && let Some(ok_ty) = self.try_resolve_under(
                    ok_te,
                    tpl_mod,
                    self_ty,
                    eff_impl_subst,
                    &state.inf_types,
                    &state.inf_consts,
                )
            {
                let prev = self.try_ok_hint.replace(ok_ty);
                Some(prev)
            } else {
                None
            }
        } else {
            None
        };
        let saved_nom_and_then = if decl.name == "and_then"
            && i == 0
            && let Some((nom_i, nom_e)) = self.nom_parser_ie
            && let Some(recv_o) = eff_impl_subst
                .and_then(|s| s.types.get("O").copied())
                .or_else(|| state.inf_types.get("O").copied())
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
                let wl_snap = self.sema.mono_worklist.len();
                if let Ok(he) = self.check_expr(el, None) {
                    if alt_out.is_none() {
                        alt_out = self.resolve_winnow_parser_output(he.ty, nom_i, nom_e, 0);
                    }
                    slots[ei] = Some(he);
                } else {
                    self.sema.discard_mono_worklist_from(wl_snap);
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
                                args: __pa,
                            } = &el.kind
                            && __pa.parent_ty_args().is_empty()
                            && __pa.ty_args().is_empty()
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
            && matches!(
                pending_arg0,
                Some(super::super::PendingArgHint::IterItem(_))
            ))
        .then(|| match pending_arg0 {
            Some(super::super::PendingArgHint::IterItem(t)) => t,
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
                &mut state.inf_types,
                &mut state.inf_consts,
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
                &state.inf_types,
                &state.inf_consts,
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
                    GenericParam::Type(__tp) if matches!(__tp.as_ref(), TypeGenericParam {
                        name,
                        fn_bound: Some(_),
                        ..
                    } if name == &psegs[0]))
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
            let kt_borrows = |sema: &mut crate::rust::sema::Sema, q: TypeId| -> bool {
                q == kt
                    || borrow_tid.is_some_and(|btid| {
                        sema.find_trait_impl_method_with_trait_args(kt, "borrow", Some(btid), &[q])
                            .is_some()
                    })
            };
            while ha.ty != want_ref
                && let TypeKind::Ref { inner, .. } = self.sema.types.get(ha.ty).clone()
                && matches!(self.sema.types.get(inner), TypeKind::Ref { .. })
                && !kt_borrows(self.sema, inner)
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
            if ha.ty != want_ref
                && let TypeKind::Ref { inner, .. } = self.sema.types.get(ha.ty).clone()
                && !kt_borrows(self.sema, inner)
                && let Some(deref_tid) = self.sema.core_trait_id("ops", "Deref")
            {
                let mut cur = inner;
                for _ in 0..4 {
                    let Some(dt) = self.sema.resolve_assoc_type(cur, Some(deref_tid), "Target")
                    else {
                        break;
                    };
                    if dt == cur {
                        break;
                    }
                    if kt_borrows(self.sema, dt) {
                        let target_ref = self.sema.types.intern_ref(false, dt);
                        if let Ok(coerced) = self.coerce_expr(ha.clone(), target_ref) {
                            ha = coerced;
                        }
                        break;
                    }
                    cur = dt;
                }
            }
        }
        if let TypeExprKind::Ref {
            mutable: true,
            inner: p_in,
        } = &pte.kind
            && let TypeExprKind::Path {
                segs: psegs,
                args: pargs,
            } = &p_in.kind
            && psegs.len() == 1
            && pargs.is_empty()
            && !state.inf_types.contains_key(&psegs[0])
            && let TypeKind::Ref {
                mutable: true,
                inner: a_in,
            } = self.sema.types.get(ha.ty).clone()
            && let Some(def_tid) = self.sema.core_trait_id("default", "Default")
            && decl.generics.iter().any(|gp| {
                matches!(
                    gp,
                    GenericParam::Type(__tp)
                        if { let TypeGenericParam { name, trait_bounds, .. } = __tp.as_ref(); name == &psegs[0]
                            && trait_bounds.iter().any(|bp| {
                                self.sema.resolve_trait_path(bp, tpl_mod) == Some(def_tid)
                            }) })
            })
            && self
                .sema
                .find_trait_impl_method(a_in, "default", Some(def_tid))
                .is_none()
            && let Some(deref_tid) = self.sema.core_trait_id("ops", "Deref")
            && let Some(deref_mut_tid) = self.sema.core_trait_id("ops", "DerefMut")
        {
            let mut cur = a_in;
            for _ in 0..4 {
                if self
                    .sema
                    .find_trait_impl_method(cur, "deref_mut", Some(deref_mut_tid))
                    .is_none()
                {
                    break;
                }
                let Some(dt) = self.sema.resolve_assoc_type(cur, Some(deref_tid), "Target") else {
                    break;
                };
                if dt == cur {
                    break;
                }
                if self
                    .sema
                    .find_trait_impl_method(dt, "default", Some(def_tid))
                    .is_some()
                {
                    let target_ref = self.sema.types.intern_ref(true, dt);
                    if let Ok(coerced) = self.coerce_expr(ha.clone(), target_ref) {
                        ha = coerced;
                    }
                    break;
                }
                cur = dt;
            }
        }
        let before_inf = state.inf_types.len() + state.inf_consts.len();
        self.sema.unify_type_expr(
            pte,
            ha.ty,
            &decl.generics,
            &mut state.inf_types,
            &mut state.inf_consts,
            tpl_mod,
            self_ty,
        );
        if state.inf_types.len() + state.inf_consts.len() == before_inf
            && let TypeExprKind::Ref { inner: p_in, .. } = &pte.kind
            && let TypeKind::Ref { inner: a_in, .. } = self.sema.types.get(ha.ty).clone()
            && let Some(deref_tid) = self.sema.core_trait_id("ops", "Deref")
        {
            let mut cur = a_in;
            for _ in 0..3 {
                let Some(dt) = self.sema.resolve_assoc_type(cur, Some(deref_tid), "Target") else {
                    break;
                };
                if dt == cur {
                    break;
                }
                self.sema.unify_type_expr(
                    p_in,
                    dt,
                    &decl.generics,
                    &mut state.inf_types,
                    &mut state.inf_consts,
                    tpl_mod,
                    self_ty,
                );
                if state.inf_types.len() + state.inf_consts.len() > before_inf {
                    break;
                }
                cur = dt;
            }
        }
        self.unify_fn_bound_ret(
            pte,
            ha.ty,
            &decl.generics,
            &mut state.inf_types,
            &mut state.inf_consts,
            tpl_mod,
            self_ty,
            &state.pre_exp_inf_keys,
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
            && let Some(impl_fn_te) = decl.where_trait_bounds.iter().find_map(|(lhs, tp, ta)| {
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
                &mut state.inf_types,
                &mut state.inf_consts,
                tpl_mod,
                self_ty,
                &state.pre_exp_inf_keys,
            );
        }
        self.propagate_trait_bound_args(
            &decl.generics,
            &mut state.inf_types,
            &mut state.inf_consts,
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
                &mut state.inf_types,
                &mut state.inf_consts,
                false,
            );
        }
        state.checked_args[i] = Some(ha);
        Ok(())
    }
}
