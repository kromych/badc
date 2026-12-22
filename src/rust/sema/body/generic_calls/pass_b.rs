//! Pass B deferred argument checking (closures, generic fn paths, and bare `None` args).

use super::*;

impl<'a> BodyChecker<'a> {
    pub(super) fn run_pass_b(
        &mut self,
        ctx: &GenericCallCtx<'_>,
        state: &mut GenericCallState,
    ) -> Result<(), RustError> {
        let GenericCallCtx {
            tpl_mod,
            eff_impl_subst,
            decl,
            args,
            param_tes,
            ..
        } = *ctx;
        if self.seed_nom_parser_generics(decl, tpl_mod, &mut state.inf_types) {
            if let Some(isub) = eff_impl_subst {
                self.sema.push_subst(isub.clone());
            }
            self.propagate_trait_bound_args(
                &decl.generics,
                &mut state.inf_types,
                &mut state.inf_consts,
                tpl_mod,
            );
            if eff_impl_subst.is_some() {
                self.sema.pop_subst();
            }
        }

        // Pass B: closure, generic fn path, and bare `None` arguments (in that order, so
        // concrete-return closures whose params are already resolvable unify shared type
        // parameters before dependent closures, bare `None`, and standalone `None` args).
        for phase in 0u8..5u8 {
            for (i, (a, pte)) in args.iter().zip(param_tes.iter()).enumerate() {
                if !state.defer_to_b[i] || state.checked_args[i].is_some() {
                    continue;
                }
                let arg_phase = self.compute_pass_b_arg_phase(ctx, state, i, a, pte);
                if arg_phase > phase {
                    continue;
                }
                let hints = self.compute_pass_b_arg_hints(ctx, state, i, a, pte);
                self.eval_pass_b_arg(ctx, state, i, a, pte, hints)?;
            }
        }
        Ok(())
    }

    fn eval_pass_b_arg(
        &mut self,
        ctx: &GenericCallCtx<'_>,
        state: &mut GenericCallState,
        i: usize,
        a: &Expr,
        pte: &TypeExpr,
        hints: PassBArgHints,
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
        let PassBArgHints {
            mut exp_hint,
            csig,
            partial_ret,
        } = hints;
        let outer_rfo = state.outer_rfo;
        let outer_try_ok = state.outer_try_ok;
        let pending_arg0 = state.pending_arg0;
        let saved = self.expected_closure_sig.take();
        let saved_pr = self.expected_closure_partial_ret.take();
        let saved_ep = self.expected_partial_ty.take();
        let saved_prok = self.provisional_result_ok;
        let saved_prer = self.provisional_result_err;
        let saved_rfo = self.arg_future_output.take();
        let mut set_arg_rfo_b = false;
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
        let is_closure_ret_passthrough_b = matches!(a.kind, ExprKind::Closure { .. }) && {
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
                    "pin" | "new" | "new_unchecked" | "Ok" | "Some"
                )
                && matches!(a.kind, ExprKind::Async(_)))
                || is_async_closure_id_wrapper
                || is_closure_ret_passthrough_b)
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
            && let Some(GenericParam::Type(__tp)) = decl
                .generics
                .iter()
                .find(|gp| matches!(gp, GenericParam::Type(__tp1) if { let TypeGenericParam { name, .. } = __tp1.as_ref(); name == &psegs[0] })) && let TypeGenericParam {
                assoc_bounds,
                fn_bound,
                ..
            } = __tp.as_ref()
        {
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
                && let Some(GenericParam::Type(__tp)) = decl
                    .generics
                    .iter()
                    .find(|gp| matches!(gp, GenericParam::Type(__tp2) if { let TypeGenericParam { name, .. } = __tp2.as_ref(); name == &rsegs[0] })) && let TypeGenericParam {
                    assoc_bounds: fut_abs,
                    ..
                } = __tp.as_ref()
            {
                for (tpath, aname, ate) in fut_abs {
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
                        TypeExprKind::Qualified(__qt)
                            if { let QualifiedTypeExpr { self_ty: qst, assoc, .. } = __qt.as_ref(); assoc == "Output"
                                && matches!(&qst.kind, TypeExprKind::Path { segs: bs, args: ba } if bs.len() == 1 && ba.is_empty() && &bs[0] == p_name) })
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
                            &state.inf_types,
                            &state.inf_consts,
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
                            &state.inf_types,
                            &state.inf_consts,
                        )
                    {
                        self.provisional_result_err = Some(err_ty);
                    }
                } else if rargs.len() == 1
                    && let Some(agid) = self.sema.resolve_generic_type_path(rsegs, tpl_mod)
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
                                            matches!(gp, GenericParam::Type(__tp3) if { let TypeGenericParam { name, .. } = __tp3.as_ref(); name == &es[0] })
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
        }
        let ret_is_non_fn_rpit_b = decl
            .ret
            .as_ref()
            .is_some_and(|rt| matches!(&rt.kind, TypeExprKind::ImplTrait(_)));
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
                                        matches!(gp, GenericParam::Type(__tp4) if { let TypeGenericParam { name, .. } = __tp4.as_ref(); name == &es[0] })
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
        let (arg_inner_csig_b, arg_inner_err_b) = self.inner_closure_hint_for_param(
            pte,
            &decl.generics,
            &decl.where_trait_bounds,
            tpl_mod,
            self_ty,
            eff_impl_subst,
            &state.inf_types,
            &state.inf_consts,
        );
        let saved_rpit_inner_b = arg_inner_csig_b.map(|ics| self.rpit_inner_fn_sig.replace(ics));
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
                "[BADC_TRACE_PASS_B] fn={} merged_csig=Option<()> saved={:?} inf_types={:?}",
                decl.name,
                saved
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
        let partial_ret_is_bare_unbound = partial_ret.as_ref().is_some_and(|(_, te, _)| {
            matches!(
                &te.kind,
                TypeExprKind::Path { segs, args }
                    if segs.len() == 1
                        && args.is_empty()
                        && !state.inf_types.contains_key(&segs[0])
                        && decl.generics.iter().any(|gp| {
                            matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == &segs[0] })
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
                        args: __pa,
                    } = &dcallee.kind
                    && dsegs.len() >= 2
                    && __pa.parent_ty_args().is_empty()
                    && __pa.ty_args().is_empty()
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
                                })]
                                .into(),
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
        let exp_hint_is_dyn_iter = exp_hint.is_some_and(
            |ht| matches!(self.sema.types.get(ht), TypeKind::DynTrait(dt) if dt.name == "Iterator"),
        );
        let param_iter_item_hint = if exp_hint.is_none() || exp_hint_is_dyn_iter {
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
                                        resolve_iter_item_te_b(self, target_te)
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
        let saved_try_ok_b = self.try_ok_hint;
        if self.nom_parser_ie.is_some()
            && matches!(
                decl.name.as_str(),
                "repeat" | "separated" | "separated0" | "separated1" | "repeat_till"
            )
        {
            self.try_ok_hint = None;
        } else if !is_closure_ret_passthrough_b
            && self.try_ok_hint.is_some()
            && matches!(
                match &a.kind {
                    ExprKind::Unary {
                        op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                        expr: inner,
                    } => &inner.kind,
                    k => k,
                },
                ExprKind::Closure { .. }
            )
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
                self.try_ok_hint = Some(ok_ty);
            }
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
                            GenericParam::Type(__tp)
                                if matches!(__tp.as_ref(), TypeGenericParam { name, fn_bound: Some(fb), .. } if name == &ps[0] && fb.is_async))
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
            && let (_, exp_decl_ret) = self.expand_type_alias_for_unify(tpl_mod, decl_ret.clone())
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
                    TypeExprKind::Path { segs: ps, args: pa } if ps.len() == 1 && pa.is_empty() => {
                        decl.generics.iter().any(|g| {
                            matches!(
                                g,
                                GenericParam::Type(__tp)
                                    if matches!(__tp.as_ref(), TypeGenericParam { name, fn_bound: Some(fb), .. } if name == &ps[0] && fb_matches(fb)))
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
            && self
                .expected_closure_sig
                .as_ref()
                .is_none_or(|(_, r)| r.is_none())
            && let ExprKind::Path {
                segs: a_segs,
                args: __pa,
            } = &a.kind
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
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
            && decl.ret.as_ref().is_some_and(|rt| {
                type_expr_mentions_ident(rt, &ps[0])
                    || decl.generics.iter().any(|gp| {
                        matches!(
                        gp,
                        GenericParam::Type(__tp) if matches!(__tp.as_ref(), TypeGenericParam {
                            name,
                            fn_bound: Some(fb),
                            ..
                        } if name == &ps[0]
                            && fb.ret.as_deref().is_some_and(|fbr| {
                                matches!(
                                    &fbr.kind,
                                    TypeExprKind::Path { segs: rs, args: ra }
                                        if rs.len() == 1
                                            && ra.is_empty()
                                            && type_expr_mentions_ident(rt, &rs[0])
                                )
                            })))
                    })
            })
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
        if state.defer_phase2[i]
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
                            ExprKind::Path { segs, args: __pa }
                                if __pa.ty_args().is_empty()
                                    && segs.last().map(String::as_str) == Some("null")
                        )
            )
            && let TypeExprKind::Path { segs: ps, args: pa } = &pte.kind
            && ps.len() == 1
            && pa.is_empty()
            && decl
                .generics
                .iter()
                .any(|g| matches!(g, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == &ps[0] }))
        {
            let const_ptr = self.sema.types.intern_ptr(false, inner);
            exp_hint = Some(const_ptr);
            state.inf_types.insert(ps[0].clone(), const_ptr);
        }
        if i == 0
            && exp_hint.is_none()
            && let Some(super::super::PendingArgHint::Type(t)) = pending_arg0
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
                        &state.inf_types,
                        &state.inf_consts,
                    )?;
                    Some((tname, aname.clone(), aty))
                })
                .or_else(|| {
                    decl.generics.iter().find_map(|gp| {
                        let GenericParam::Type(__tp) = gp else {
                            return None;
                        };
                        let TypeGenericParam {
                            name, assoc_bounds, ..
                        } = __tp.as_ref();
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
                                &state.inf_types,
                                &state.inf_consts,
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
        } else if exp_hint.is_none()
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
                exp_hint,
                tpl_mod,
                self_ty,
                eff_impl_subst,
                &state.inf_types,
                &state.inf_consts,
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
