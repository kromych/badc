//! Pass B phase classification and closure/expected-type hint computation.

use super::*;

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

impl<'a> BodyChecker<'a> {
    pub(super) fn compute_pass_b_arg_phase(
        &mut self,
        ctx: &GenericCallCtx<'_>,
        state: &GenericCallState,
        i: usize,
        a: &Expr,
        pte: &TypeExpr,
    ) -> u8 {
        let GenericCallCtx {
            tpl_mod,
            self_ty,
            eff_impl_subst,
            decl,
            ..
        } = *ctx;
        if expr_is_closure_like(a) {
            let peeled_a = peel_closure_arg(a);
            let (all_params_ready, body_needs_hint) = match &peeled_a.kind {
                ExprKind::Closure {
                    params, ret, body, ..
                } => {
                    let all_typed = params
                        .iter()
                        .all(|cp| cp.ty.as_ref().is_some_and(|te| !type_expr_has_infer(te)));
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
                                &state.inf_types,
                                &state.inf_consts,
                                None,
                            )
                            .or_else(|| {
                                let TypeExprKind::Path { segs, args } = &unwrapped.kind else {
                                    return None;
                                };
                                if segs.len() != 1 || !args.is_empty() {
                                    return None;
                                }
                                let impl_fn_te =
                                    decl.where_trait_bounds.iter().find_map(|(lhs, tp, ta)| {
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
                                    })?;
                                self.closure_hint_for_param(
                                    impl_fn_te,
                                    &decl.generics,
                                    tpl_mod,
                                    self_ty,
                                    eff_impl_subst,
                                    &state.inf_types,
                                    &state.inf_consts,
                                    None,
                                )
                            });
                        fbs.is_some_and(|(ps, _)| ps.len() == params.len())
                    };
                    let bnh = ret.is_none()
                        && (super::super::ast_util::expr_needs_inference_hint(body)
                            || (self.expr_has_unbound_generic_ret(body)
                                && self.quick_infer_expr_ty(body).is_none()));
                    (params_ready, bnh)
                }
                _ => (true, false),
            };
            if all_params_ready && !body_needs_hint {
                0u8
            } else if all_params_ready {
                if decl.name == "map_or_else" && i == 0 {
                    4u8
                } else {
                    1u8
                }
            } else {
                2u8
            }
        } else if is_bare_none_path(a)
            || is_empty_arr(a)
            || state.defer_phase2[i]
            || matches!(
                &a.kind,
                ExprKind::Path { segs, args: __pa }
                    if segs.len() >= 2
                        && __pa.parent_ty_args().is_empty()
                        && __pa.ty_args().is_empty()
                        && matches!(
                            segs.last().map(String::as_str),
                            Some("from" | "try_from" | "into" | "try_into")
                        )
            )
            || matches!(
                &a.kind,
                ExprKind::Call { callee, args: ca }
                    if ca.len() == 1
                        && matches!(
                            &callee.kind,
                            ExprKind::Path { segs, args: __pa }
                                if __pa.parent_ty_args().is_empty()
                                    && __pa.ty_args().is_empty()
                                    && segs.last().is_some_and(|s| matches!(s.as_str(), "Ok" | "Err"))
                        )
            )
        {
            4u8
        } else {
            3u8
        }
    }

    pub(super) fn compute_pass_b_arg_hints(
        &mut self,
        ctx: &GenericCallCtx<'_>,
        state: &mut GenericCallState,
        i: usize,
        a: &Expr,
        pte: &TypeExpr,
    ) -> PassBArgHints {
        let GenericCallCtx {
            tpl_mod,
            self_ty,
            impl_generics,
            eff_impl_subst,
            decl,
            expected,
            param_tes,
            ..
        } = *ctx;
        let try_ok_is_nested_result_closure = state.try_ok_is_nested_result_closure;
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
            {
                self.unify_partial_type_exprs(
                    fb_ret,
                    tpl_mod,
                    cret,
                    self.mod_id,
                    &decl.generics,
                    &mut state.inf_types,
                    &mut state.inf_consts,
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
                &state.inf_types,
                &state.inf_consts,
            )
            .map(|eh| {
                let null_mut_opt = if let ExprKind::Call {
                    callee,
                    args: cargs,
                } = &a.kind
                    && cargs.is_empty()
                    && let ExprKind::Path { segs, args: __pa } = &callee.kind
                    && __pa.ty_args().is_empty()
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
                            state.inf_types.insert(segs[0].clone(), ptr_ty);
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
                let GenericParam::Type(__tp) =
                    decl.generics.iter().chain(impl_generics.iter()).find(
                        |gp| matches!(gp, GenericParam::Type(__tp1) if { let TypeGenericParam { name, .. } = __tp1.as_ref(); name == &segs[0] }),
                    )?
                else {
                    return None;
                }; let TypeGenericParam {
                    trait_bound_args,
                    assoc_bounds,
                    ..
                } = __tp.as_ref();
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
                                &state.inf_types,
                                &state.inf_consts,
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
                                let GenericParam::Type(__tp) = decl.generics.iter().chain(impl_generics.iter()).find(
                                    |gp| {
                                        matches!(
                                            gp,
                                            GenericParam::Type(__tp2)
                                                if { let TypeGenericParam { name, .. } = __tp2.as_ref(); name == &isegs[0] })
                                    },
                                )?
                                else {
                                    return None;
                                }; let TypeGenericParam {
                                    trait_bound_args: ibargs,
                                    ..
                                } = __tp.as_ref();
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
                                            &state.inf_types,
                                            &state.inf_consts,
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
                            &state.inf_types,
                            &state.inf_consts,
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
                                    &state.inf_types,
                                    &state.inf_consts,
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
                            && let Some(spec_ty) = self.find_unique_concrete_trait_target_with_args(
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
        if ((decl.name == "or_else"
            && match &a.kind {
                ExprKind::Closure { body, .. } => {
                    super::super::ast_util::expr_needs_inference_hint(body)
                        || self.expr_has_unbound_generic_ret(body)
                }
                _ => true,
            })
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
            if exp_hint.is_none() {
                exp_hint = self.try_resolve_under(
                    pte,
                    tpl_mod,
                    self_ty,
                    eff_impl_subst,
                    &state.inf_types,
                    &state.inf_consts,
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
                        .any(|gp| matches!(gp, GenericParam::Const(__cp) if { let ConstGenericParam { name, .. } = __cp.as_ref(); !state.inf_consts.contains_key(name) }))
                {
                    let fb_opt = match &pte.kind {
                        TypeExprKind::ImplFn(fb) => Some(fb.as_ref().clone()),
                        TypeExprKind::Path { segs, args: pa }
                            if segs.len() == 1 && pa.is_empty() =>
                        {
                            decl.generics.iter().find_map(|gp| match gp {
                                GenericParam::Type(__tp) if let TypeGenericParam {
                                    name,
                                    fn_bound: Some(fb),
                                    ..
                                } = __tp.as_ref() && name == &segs[0] => Some(fb.clone()),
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
                            let ExprKind::Path { segs: lsegs, args: __pa } = &len_e.kind
                            else {
                                continue;
                            }; let lpta = __pa.parent_ty_args(); let lta = __pa.ty_args();
                            if lsegs.len() != 1
                                || !lpta.is_empty()
                                || !lta.is_empty()
                                || state.inf_consts.contains_key(&lsegs[0])
                            {
                                continue;
                            }
                            let const_name = &lsegs[0];
                            if !decl.generics.iter().any(|gp| {
                                matches!(gp, GenericParam::Const(__cp) if { let ConstGenericParam { name, .. } = __cp.as_ref(); name == const_name })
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
                                            && super::super::ast_util::is_var_path(inner, pname)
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
                                state.inf_consts.insert(const_name.clone(), (len as i128, TY_USIZE));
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
            let fb_sig_opt: Option<(Vec<TypeExpr>, Option<TypeExpr>, usize)> = match &unwrapped_pte
                .kind
            {
                TypeExprKind::ImplFn(fb) => {
                    Some((fb.params.clone(), fb.ret.as_deref().cloned(), tpl_mod))
                }
                TypeExprKind::FnPtr(__fp) => {
                    let FnPtrTypeExpr {
                        params: fps, ret, ..
                    } = __fp.as_ref();
                    Some((fps.clone(), ret.as_deref().cloned(), tpl_mod))
                }
                TypeExprKind::Path { segs, args: pa } if segs.len() == 1 && pa.is_empty() => decl
                    .generics
                    .iter()
                    .find_map(|g| match g {
                        GenericParam::Type(__tp)
                            if let TypeGenericParam {
                                name,
                                fn_bound: Some(fb),
                                ..
                            } = __tp.as_ref()
                                && name == &segs[0] =>
                        {
                            Some((fb.params.clone(), fb.ret.as_deref().cloned(), tpl_mod))
                        }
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
                                Some((fb.params.clone(), fb.ret.as_deref().cloned(), tpl_mod))
                            } else {
                                None
                            }
                        })
                    }),
                _ => None,
            };
            if let Some((fb_params, fb_ret_opt, fb_mod)) = fb_sig_opt
                && fb_params.len() == cparams.len()
            {
                for (cp, fbp) in cparams.iter().zip(fb_params.iter()) {
                    if let Some(c_te) = &cp.ty
                        && !type_expr_has_infer(c_te)
                        && let Ok(cty) = self.sema.resolve_type(c_te, self.mod_id, self.self_ty)
                    {
                        self.sema.unify_type_expr(
                            fbp,
                            cty,
                            &decl.generics,
                            &mut state.inf_types,
                            &mut state.inf_consts,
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
                        &state.inf_types,
                        &state.inf_consts,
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
                        &mut state.inf_types,
                        &mut state.inf_consts,
                        fb_mod,
                        self_ty,
                    );
                }
                // For `window.with_optional_element_state(id, |state, window| {
                //     let mut state = state.map(|state| state.unwrap_or(ImgState { ... })); ... })`
                // infer `S` when an unresolved `Option<S>` or `Option<Option<S>>` closure param
                // calls `.unwrap_or(default)` or `.map(|s| s.unwrap_or(default))`.
                if fb_params.iter().any(|fbp| {
                    self.try_resolve_under(
                        fbp,
                        fb_mod,
                        self_ty,
                        eff_impl_subst,
                        &state.inf_types,
                        &state.inf_consts,
                    )
                    .is_none()
                }) && let Some(ogid) = self.sema.core_option_gid()
                {
                    fn find_opt_unwrap_default<'b>(
                        expr: &'b Expr,
                        var: &str,
                    ) -> Option<(&'b Expr, usize)> {
                        let extract_unwrap_arg = |e: &'b Expr, v: &str| -> Option<&'b Expr> {
                            let ExprKind::MethodCall(__mc) = &e.kind else {
                                return None;
                            };
                            let MethodCallExpr {
                                receiver,
                                method,
                                args,
                                ..
                            } = __mc.as_ref();
                            if !super::super::ast_util::is_var_path(receiver, v) || args.len() != 1
                            {
                                return None;
                            }
                            if method == "unwrap_or" {
                                Some(&args[0])
                            } else if method == "unwrap_or_else"
                                && let ExprKind::Closure { params, body, .. } = &args[0].kind
                                && params.is_empty()
                            {
                                Some(body.as_ref())
                            } else {
                                None
                            }
                        };
                        if let Some(d) = extract_unwrap_arg(expr, var) {
                            return Some((d, 1));
                        }
                        if let ExprKind::MethodCall(__mc) = &expr.kind
                            && let MethodCallExpr {
                                receiver,
                                method,
                                args,
                                ..
                            } = __mc.as_ref()
                            && method == "map"
                            && args.len() == 1
                            && super::super::ast_util::is_var_path(receiver, var)
                            && let ExprKind::Closure { params, body, .. } = &args[0].kind
                            && params.len() == 1
                            && let PatKind::Ident {
                                name: inner_v,
                                subpat: None,
                                ..
                            } = &params[0].pat.kind
                        {
                            let mut inner_b = body.as_ref();
                            while let ExprKind::Block { block, .. } = &inner_b.kind {
                                if block.stmts.is_empty()
                                    && let Some(t) = block.tail.as_deref()
                                {
                                    inner_b = t;
                                } else {
                                    break;
                                }
                            }
                            if let Some(d) = extract_unwrap_arg(inner_b, inner_v) {
                                return Some((d, 2));
                            }
                        }
                        if let ExprKind::Block { block, .. } = &expr.kind {
                            for st in &block.stmts {
                                match &st.kind {
                                    StmtKind::Let(__ls)
                                        if let LetStmt { init: Some(ie), .. } = __ls.as_ref() =>
                                    {
                                        if let Some(r) = find_opt_unwrap_default(ie, var) {
                                            return Some(r);
                                        }
                                    }
                                    StmtKind::Expr { expr: se, .. } => {
                                        if let Some(r) = find_opt_unwrap_default(se, var) {
                                            return Some(r);
                                        }
                                    }
                                    _ => {}
                                }
                            }
                            if let Some(t) = block.tail.as_deref() {
                                return find_opt_unwrap_default(t, var);
                            }
                        }
                        None
                    }
                    for (cp, fbp) in cparams.iter().zip(fb_params.iter()) {
                        let PatKind::Ident {
                            name: cp_name,
                            subpat: None,
                            ..
                        } = &cp.pat.kind
                        else {
                            continue;
                        };
                        if self
                            .try_resolve_under(
                                fbp,
                                fb_mod,
                                self_ty,
                                eff_impl_subst,
                                &state.inf_types,
                                &state.inf_consts,
                            )
                            .is_some()
                        {
                            continue;
                        }
                        if let Some((def_e, depth)) = find_opt_unwrap_default(cbody, cp_name)
                            && let Some(mut wrapped_ty) = self.quick_infer_expr_ty(def_e)
                        {
                            let mut ok = true;
                            for _ in 0..depth {
                                if let Ok(ot) = self.sema.instantiate_generic_type_mono(
                                    ogid,
                                    vec![MonoArg::Type(wrapped_ty)],
                                    a.span,
                                ) {
                                    wrapped_ty = ot;
                                } else {
                                    ok = false;
                                    break;
                                }
                            }
                            if ok {
                                self.sema.unify_type_expr(
                                    fbp,
                                    wrapped_ty,
                                    &decl.generics,
                                    &mut state.inf_types,
                                    &mut state.inf_consts,
                                    fb_mod,
                                    self_ty,
                                );
                            }
                        }
                    }
                }
            }
        }
        let borrow_closure_hint_b =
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
        let mut csig = {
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
                &state.inf_types,
                &state.inf_consts,
                eff_ret_exp,
            )
            .or_else(|| borrow_closure_hint_b(self, impl_fn_te))
        });
        if csig.as_ref().is_none_or(|(ps, _)| ps.is_empty())
            && matches!(a.kind, ExprKind::Closure { .. })
        {
            let before = state.inf_types.len() + state.inf_consts.len();
            self.infer_generics_from_closure_fn_bound(
                a,
                pte,
                &decl.generics,
                &decl.where_trait_bounds,
                tpl_mod,
                self_ty,
                &mut state.inf_types,
                &mut state.inf_consts,
            );
            if state.inf_types.len() + state.inf_consts.len() > before {
                csig = self
                    .closure_hint_for_param(
                        pte,
                        &decl.generics,
                        tpl_mod,
                        self_ty,
                        eff_impl_subst,
                        &state.inf_types,
                        &state.inf_consts,
                        eff_ret_exp,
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
                    })
                    .or(csig);
            }
        }
        let mut csig = csig.or_else(|| {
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
        if csig
            .as_ref()
            .is_none_or(|(ps, r)| ps.is_empty() && r.is_none())
        {
            let erased_gat_hint: Option<(Vec<TypeId>, Option<TypeId>)> = (|| {
                // Erased-GAT callable fallback (e.g. `nom::Check::map((), Some)` and
                // `nom::Check::bind(|| None)` where `Check::Output<T> = ()` erases `T`).
                let is_bare_enum_variant = matches!(
                    &a.kind,
                    ExprKind::Path { segs, args: __pa }
                        if __pa.parent_ty_args().is_empty()
                            && __pa.ty_args().is_empty()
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
                    TypeExprKind::ImplFn(fb) => Some(fb.as_ref()),
                    TypeExprKind::Path { segs, args } if segs.len() == 1 && args.is_empty() => {
                        decl.generics.iter().find_map(|gp| match gp {
                            GenericParam::Type(__tp)
                                if let TypeGenericParam {
                                    name,
                                    fn_bound: Some(fb),
                                    ..
                                } = __tp.as_ref()
                                    && name == &segs[0] =>
                            {
                                Some(fb)
                            }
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
                        || state.inf_types.contains_key(&r_segs[0])
                    {
                        return None;
                    }
                    let ret_is_erased_unit_gat = decl.ret.as_ref().is_some_and(|dr| {
                                let mentions_t = match &dr.kind {
                                    TypeExprKind::Path { args: pa, .. } => pa.iter().any(|ga| {
                                        matches!(
                                            ga,
                                            GenericArg::Type(t)
                                                if super::super::ast_util::type_expr_mentions_ident_directly(
                                                    t,
                                                    &r_segs[0],
                                                )
                                        )
                                    }),
                                    TypeExprKind::Qualified(__qt) => { let QualifiedTypeExpr { args: pa, .. } = __qt.as_ref(); pa.iter().any(|ga| {
                                            matches!(
                                                ga,
                                                GenericArg::Type(t)
                                                    if super::super::ast_util::type_expr_mentions_ident_directly(
                                                        t,
                                                        &r_segs[0],
                                                    )
                                            )
                                        }) }
                                    _ => false,
                                };
                                if !mentions_t {
                                    return false;
                                }
                                let mut probe = state.inf_types.clone();
                                probe.insert(r_segs[0].clone(), TY_UNIT);
                                self.try_resolve_under(
                                    dr,
                                    tpl_mod,
                                    self_ty,
                                    eff_impl_subst,
                                    &probe,
                                    &state.inf_consts,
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
                    || state.inf_types.contains_key(&p0_segs[0])
                {
                    return None;
                }
                let erased_unit_arg = state.checked_args.iter().enumerate().any(|(j, ca)| {
                            j != i
                                && ca.as_ref().is_some_and(|h| h.ty == TY_UNIT)
                                && (super::super::ast_util::type_expr_mentions_ident_directly(
                                    &param_tes[j],
                                    &p0_segs[0],
                                ) || match &param_tes[j].kind {
                                    TypeExprKind::Path { args: pa, .. } => {  pa.iter().any(|ga| {
                                        matches!(
                                            ga,
                                            GenericArg::Type(t)
                                                if super::super::ast_util::type_expr_mentions_ident_directly(
                                                    t,
                                                    &p0_segs[0],
                                                )
                                        )
                                    }) },
                                    TypeExprKind::Qualified(__qt) => { let QualifiedTypeExpr { args: pa, .. } = __qt.as_ref(); pa.iter().any(|ga| {
                                        matches!(
                                            ga,
                                            GenericArg::Type(t)
                                                if super::super::ast_util::type_expr_mentions_ident_directly(
                                                    t,
                                                    &p0_segs[0],
                                                )
                                        )
                                    }) },
                                    _ => false,
                                })
                        });
                erased_unit_arg.then(|| (vec![TY_UNIT], None))
            })();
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
                    let opt_res_wrap =
                        matches!(dsegs.last().map(String::as_str), Some("Option" | "Result"))
                            && matches!(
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
                for (k, &v) in &state.inf_types {
                    pr_sub.types.insert(k.clone(), v);
                }
                for (k, &v) in &state.inf_consts {
                    pr_sub.consts.insert(k.clone(), v);
                }
                let pr_sub_opt = Some(pr_sub);
                fb.ret.as_deref().map(|r| map_fb_ret(r, &pr_sub_opt))
            } else if let TypeExprKind::Path { segs, args: pargs } = &unwrapped.kind
                && segs.len() == 1
                && pargs.is_empty()
            {
                let mut pr_sub = eff_impl_subst.cloned().unwrap_or_default();
                for (k, &v) in &state.inf_types {
                    pr_sub.types.insert(k.clone(), v);
                }
                for (k, &v) in &state.inf_consts {
                    pr_sub.consts.insert(k.clone(), v);
                }
                let pr_sub_opt = Some(pr_sub);
                let direct = decl.generics.iter().find_map(|g| match g {
                    GenericParam::Type(__tp)
                        if let TypeGenericParam {
                            name,
                            fn_bound: Some(fb),
                            ..
                        } = __tp.as_ref()
                            && name == &segs[0] =>
                    {
                        fb.ret.as_deref().map(|r| map_fb_ret(r, &pr_sub_opt))
                    }
                    _ => None,
                });
                direct.or_else(|| {
                    let tbounds: Vec<Vec<String>> = decl
                        .generics
                        .iter()
                        .find_map(|g| match g {
                            GenericParam::Type(__tp)
                                if let TypeGenericParam {
                                    name, trait_bounds, ..
                                } = __tp.as_ref()
                                    && name == &segs[0] =>
                            {
                                Some(trait_bounds.clone())
                            }
                            _ => None,
                        })
                        .unwrap_or_default();
                    self.sema.sync_trait_impl_index();
                    for tb in &tbounds {
                        let Some(req_tid) = self.sema.resolve_trait_path(tb, tpl_mod) else {
                            continue;
                        };
                        let Some(idxs) = self.sema.trait_fn_bound_blanket_impls.get(&req_tid)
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
                            if let Some(r) = ti.block.generics.iter().find_map(|g| match g {
                                GenericParam::Type(__tp)
                                    if let TypeGenericParam {
                                        name,
                                        fn_bound: Some(fb),
                                        ..
                                    } = __tp.as_ref()
                                        && name == bname =>
                                {
                                    fb.ret.as_deref().cloned()
                                }
                                _ => None,
                            }) {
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
                &state.inf_types,
                &state.inf_consts,
            );
        }
        PassBArgHints {
            exp_hint,
            csig,
            partial_ret,
        }
    }
}
