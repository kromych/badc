//! Argument deferral planning and pre-unification before Pass A / Pass B checking.

use super::*;

impl<'a> BodyChecker<'a> {
    pub(super) fn plan_generic_call_deferrals(
        &mut self,
        ctx: &GenericCallCtx<'_>,
        state: &mut GenericCallState,
    ) {
        let GenericCallCtx {
            tpl_mod,
            self_ty,
            eff_impl_subst,
            decl,
            args,
            expected,
            span,
            param_tes,
            ..
        } = *ctx;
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
            if let ExprKind::MethodCall(__mc) = &inner_a.kind
                && let MethodCallExpr {
                    receiver,
                    method,
                    ty_args,
                    args: margs,
                } = __mc.as_ref()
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
                    &mut state.inf_types,
                    &mut state.inf_consts,
                    tpl_mod,
                    self_ty,
                );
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
            }
        }

        let mut checked_args: Vec<Option<HirExpr>> = vec![None; args.len()];

        if decl.name == "alt"
            && args.len() == 1
            && let ExprKind::Tuple(arm_es) = &args[0].kind
            && arm_es.len() >= 2
            && let Some((nom_i, _)) = self.nom_parser_ie
            && arm_es.iter().any(|ae| {
                super::super::ast_util::expr_needs_inference_hint(ae)
                    || self.expr_has_unbound_generic_ret(ae)
            })
        {
            let mut arm_hirs: Vec<Option<HirExpr>> = vec![None; arm_es.len()];
            let mut arm_ret: Option<TypeId> = state.incoming_closure_ret;
            let mut deferred = vec![false; arm_es.len()];
            for (ai, ae) in arm_es.iter().enumerate() {
                if super::super::ast_util::expr_needs_inference_hint(ae) {
                    deferred[ai] = true;
                } else {
                    let wl_snap = self.sema.mono_worklist.len();
                    let prev_csig = if let Some(aret) = arm_ret {
                        let p = self.expected_closure_sig.take();
                        self.expected_closure_sig = Some((vec![nom_i], Some(aret)));
                        Some(p)
                    } else {
                        None
                    };
                    let res = self.check_expr(ae, None);
                    if let Some(p) = prev_csig {
                        self.expected_closure_sig = p;
                    }
                    if let Ok(ha) = res {
                        if arm_ret.is_none() {
                            arm_ret =
                                self.sema.closures.get(&ha.ty).map(|c| c.ret).or_else(
                                    || match self.sema.types.get(ha.ty) {
                                        TypeKind::FnPtr(fp) => Some(fp.ret),
                                        _ => None,
                                    },
                                );
                        }
                        arm_hirs[ai] = Some(ha);
                    } else {
                        self.sema.discard_mono_worklist_from(wl_snap);
                        deferred[ai] = true;
                    }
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
                        &mut state.inf_types,
                        &mut state.inf_consts,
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
                    ExprKind::Path { segs, args: __pa }
                        if __pa.parent_ty_args().is_empty()
                            && __pa.ty_args().is_empty()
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
                    ExprKind::Path { segs, args: __pa }
                        if __pa.parent_ty_args().is_empty()
                            && __pa.ty_args().is_empty()
                            && segs.last().map(String::as_str) == Some("Some")
                )
            {
                defer_to_b[i] = true;
            } else if has_closure_arg
                && let ExprKind::Call { callee, args: ca } = &a.kind
                && ca.len() == 1
                && matches!(
                    &callee.kind,
                    ExprKind::Path { segs, args: __pa }
                        if __pa.parent_ty_args().is_empty()
                            && __pa.ty_args().is_empty()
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
                                        ExprKind::Path { segs: isegs, args: __pa }
                                            if __pa.ty_args().is_empty()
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
                            GenericParam::Type(__tp) if matches!(__tp.as_ref(), TypeGenericParam {
                                name,
                                fn_bound: Some(_),
                                ..
                            } if name == &segs[0]))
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
                        ExprKind::Path { segs: a_segs, args: __pa } if __pa.parent_ty_args().is_empty()
                            && __pa.ty_args().is_empty()
                            && self
                                .sema
                                .resolve_generic_fn_path(a_segs, self.mod_id)
                                .is_some()
                    ) {
                    decl.generics
                        .iter()
                        .any(|g| matches!(g, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == &segs[0] }))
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
                                &match &a.kind {
                                    ExprKind::Unary {
                                        op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                        expr,
                                    } => expr.as_ref(),
                                    _ => a,
                                }
                                .kind,
                                ExprKind::Path { segs, args: __pa } if __pa.parent_ty_args().is_empty()
                                    && __pa.ty_args().is_empty()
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
                                                .is_some()
                                            || matches!(
                                                segs.last().map(String::as_str),
                                                Some("from" | "try_from" | "into" | "try_into")
                                            )))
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
        let mut extra_unbound_defer = Vec::new();
        for (i, (a, pte)) in args.iter().zip(param_tes.iter()).enumerate() {
            if !defer_to_b[i]
                && !is_trait_bound_arg_param(decl, pte)
                && self.expr_has_unbound_generic_ret(a)
                && self.quick_infer_expr_ty(a).is_none()
                && self
                    .try_resolve_under(
                        pte,
                        tpl_mod,
                        self_ty,
                        eff_impl_subst,
                        &state.inf_types,
                        &state.inf_consts,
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
        let mut defer_phase2 = vec![false; args.len()];
        // Defer args containing a bare `None` inside a closure/call when a sibling
        // arg can bind a shared associated-type param first (e.g. `or(map(..., |i| (i, None)), map(..., ...))`).
        let has_any_assoc_bounds = !decl.where_assoc_bounds.is_empty()
            || decl.generics.iter().any(|gp| {
                matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { assoc_bounds, .. } = __tp.as_ref(); !assoc_bounds.is_empty() })
            });
        if args.len() >= 2 && (has_any_assoc_bounds || decl.name == "map_or") {
            fn expr_has_bare_none_rec(e: &Expr) -> bool {
                if is_bare_none_path(e) {
                    return true;
                }
                match &e.kind {
                    ExprKind::Call { args, .. } => args.iter().any(expr_has_bare_none_rec),
                    ExprKind::MethodCall(__mc) => {
                        let MethodCallExpr { receiver, args, .. } = __mc.as_ref();
                        expr_has_bare_none_rec(receiver) || args.iter().any(expr_has_bare_none_rec)
                    }
                    ExprKind::Closure { body, .. } => expr_has_bare_none_rec(body),
                    ExprKind::Tuple(es) | ExprKind::Array(es) => {
                        es.iter().any(expr_has_bare_none_rec)
                    }
                    ExprKind::Block { block, .. } => {
                        block.stmts.iter().any(|st| match &st.kind {
                            StmtKind::Let(__ls)
                                if let LetStmt { init: Some(ie), .. } = __ls.as_ref() =>
                            {
                                expr_has_bare_none_rec(ie)
                            }
                            StmtKind::Expr { expr: se, .. } => expr_has_bare_none_rec(se),
                            _ => false,
                        }) || block.tail.as_deref().is_some_and(expr_has_bare_none_rec)
                    }
                    ExprKind::If {
                        then_blk,
                        else_expr,
                        ..
                    } => {
                        then_blk.stmts.iter().any(|st| match &st.kind {
                            StmtKind::Let(__ls)
                                if let LetStmt { init: Some(ie), .. } = __ls.as_ref() =>
                            {
                                expr_has_bare_none_rec(ie)
                            }
                            StmtKind::Expr { expr: se, .. } => expr_has_bare_none_rec(se),
                            _ => false,
                        }) || then_blk.tail.as_deref().is_some_and(expr_has_bare_none_rec)
                            || else_expr.as_deref().is_some_and(expr_has_bare_none_rec)
                    }
                    ExprKind::IfLet(__il) => {
                        let IfLetExpr {
                            then_blk,
                            else_expr,
                            ..
                        } = __il.as_ref();
                        then_blk.stmts.iter().any(|st| match &st.kind {
                            StmtKind::Let(__ls)
                                if let LetStmt { init: Some(ie), .. } = __ls.as_ref() =>
                            {
                                expr_has_bare_none_rec(ie)
                            }
                            StmtKind::Expr { expr: se, .. } => expr_has_bare_none_rec(se),
                            _ => false,
                        }) || then_blk.tail.as_deref().is_some_and(expr_has_bare_none_rec)
                            || else_expr.as_deref().is_some_and(expr_has_bare_none_rec)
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
        if decl.name == "map_or"
            && args.len() == 2
            && !defer_to_b[0]
            && defer_to_b[1]
            && self.expr_has_unbound_generic_ret(&args[0])
        {
            defer_to_b[0] = true;
            defer_phase2[0] = true;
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
            && !state.inf_types.contains_key(&u_segs[0])
            && let ExprKind::Path {
                segs: fsegs,
                args: __pa,
            } = &args[1].kind
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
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
                state.inf_types.insert(u_segs[0].clone(), int_ty);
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
                    deferred_fbs.push(fb.as_ref());
                } else if let TypeExprKind::Path { segs, args: pargs } = &unwrapped_j.kind
                    && segs.len() == 1
                    && pargs.is_empty()
                    && let Some(fb) = decl.generics.iter().find_map(|g| match g {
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
                                    ExprKind::Path { segs, args: __pa }
                                        if __pa.parent_ty_args().is_empty()
                                            && __pa.ty_args().is_empty()
                                            && matches!(segs.last().map(String::as_str), Some("Ok" | "Err"))
                                )
                    )
                };
                for (i, (a, pte)) in args.iter().zip(param_tes.iter()).enumerate() {
                    if defer_to_b[i]
                        || (!super::super::ast_util::expr_needs_inference_hint(a)
                            && !is_result_ctor(a))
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
                                &state.inf_types,
                                &state.inf_consts,
                            )
                            .is_none()
                    {
                        let pname = &segs[0];
                        let in_ret = deferred_fbs.iter().any(|fb| {
                            fb.ret.as_deref().is_some_and(|r| {
                                super::super::ast_util::type_expr_mentions_ident_directly(r, pname)
                            })
                        });
                        let in_param = deferred_fbs.iter().any(|fb| {
                            fb.params.iter().any(|p| {
                                super::super::ast_util::type_expr_mentions_ident_directly(p, pname)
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
                            &state.inf_types,
                            &state.inf_consts,
                        )
                        .is_none()
                    {
                        let mentions_deferred_ret_only_gp = decl.generics.iter().any(|gp| {
                            let GenericParam::Type(__tp) = gp else {
                                return false;
                            };
                            let TypeGenericParam { name: gp_name, .. } = __tp.as_ref();
                            if state.inf_types.contains_key(gp_name)
                                || !super::super::ast_util::type_expr_mentions_ident_directly(
                                    pte, gp_name,
                                )
                            {
                                return false;
                            }
                            let in_ret = deferred_fbs.iter().any(|fb| {
                                fb.ret.as_deref().is_some_and(|r| {
                                    super::super::ast_util::type_expr_mentions_ident_directly(
                                        r, gp_name,
                                    )
                                })
                            });
                            let in_param = deferred_fbs.iter().any(|fb| {
                                fb.params.iter().any(|p| {
                                    super::super::ast_util::type_expr_mentions_ident_directly(
                                        p, gp_name,
                                    )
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
                && !state.inf_types.contains_key(&st_segs[0])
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
                    state.inf_types.insert(st_segs[0].clone(), st_ty);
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
                && !state.inf_types.contains_key(&b_segs[0])
                && let ExprKind::Closure {
                    params: cparams,
                    body: cbody,
                    ..
                } = &args[1].kind
                && cparams.len() == 2
            {
                if let Some(acc_te) = &cparams[0].ty {
                    if !type_expr_has_infer(acc_te) {
                        if let Ok(acc_ty) =
                            self.sema.resolve_type(acc_te, self.mod_id, self.self_ty)
                        {
                            state.inf_types.insert(b_segs[0].clone(), acc_ty);
                        }
                    } else if let PatKind::Ident {
                        name: vn,
                        subpat: None,
                        ..
                    } = &cparams[0].pat.kind
                    {
                        let mark = self.hint_env.len();
                        if let Some(st) = self_ty
                            && let Some(it_tid) = self.sema.core_trait_id("iter", "Iterator")
                            && let Some(it_ty) =
                                self.sema.resolve_assoc_type(st, Some(it_tid), "Item")
                        {
                            self.push_pat_hint_bindings(&cparams[1].pat, it_ty, "");
                        }
                        let inferred =
                            self.infer_partial_closure_param_from_body(vn, acc_te, cbody);
                        self.hint_env.truncate(mark);
                        if let Some(acc_ty) = inferred {
                            state.inf_types.insert(b_segs[0].clone(), acc_ty);
                        }
                    }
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
                                    && !super::super::expr_needs_inference_hint(ie)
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
                        state.inf_types.insert(b_segs[0].clone(), b_ty);
                    }
                } else if let PatKind::Ident {
                    name: vn,
                    subpat: None,
                    ..
                } = &cparams[0].pat.kind
                    && let Some(init_gid) = self.extract_unannotated_ctor_gid(&args[0])
                {
                    let mark = self.hint_env.len();
                    if let Some(st) = self_ty
                        && let Some(it_tid) = self.sema.core_trait_id("iter", "Iterator")
                        && let Some(it_ty) = self.sema.resolve_assoc_type(st, Some(it_tid), "Item")
                    {
                        self.push_pat_hint_bindings(&cparams[1].pat, it_ty, "");
                    }
                    let prev_tgid = self.hint_target_gid.replace(init_gid);
                    let prev_inf_ret = self.is_inferring_ret;
                    self.is_inferring_ret = true;
                    let inferred_b = self
                        .scan_expr_for_var_hint(vn, cbody)
                        .or_else(|| {
                            self.infer_collection_ctor_hint(
                                vn,
                                &args[0],
                                &[],
                                Some(cbody),
                                expected,
                                false,
                            )
                        })
                        .or_else(|| {
                            self.infer_collection_ctor_hint(
                                vn,
                                &args[0],
                                &[],
                                Some(cbody),
                                expected,
                                true,
                            )
                        });
                    self.is_inferring_ret = prev_inf_ret;
                    self.hint_target_gid = prev_tgid;
                    self.hint_env.truncate(mark);
                    if let Some(b_ty) = inferred_b {
                        state.inf_types.insert(b_segs[0].clone(), b_ty);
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
                && !state.inf_types.contains_key(&u_segs[0])
                && let Some(fb) = match &param_tes[1].kind {
                    TypeExprKind::ImplFn(fb) => Some(fb.as_ref()),
                    TypeExprKind::Path { segs, args: pargs }
                        if segs.len() == 1 && pargs.is_empty() =>
                    {
                        decl.generics.iter().find_map(|g| match g {
                            GenericParam::Type(__tp) if let TypeGenericParam {
                                name,
                                fn_bound: Some(fb),
                                ..
                            } = __tp.as_ref() && name == &segs[0] => Some(fb),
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
                    &state.inf_types,
                    &state.inf_consts,
                )
                && let ExprKind::Path { segs: f_segs, args: __pa } = &args[1].kind
                && __pa.parent_ty_args().is_empty()
                && __pa.ty_args().is_empty()
                && let Some(f_var) = f_segs.last().map(String::as_str)
                && matches!(f_var, "Ok" | "Err")
                && let ExprKind::Call {
                    callee: d_callee,
                    args: d_args,
                } = &args[0].kind
                && d_args.len() == 1
                && let ExprKind::Path { segs: d_segs, args: __pa } = &d_callee.kind
                && __pa.parent_ty_args().is_empty()
                && __pa.ty_args().is_empty()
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
                    state.inf_types.insert(u_segs[0].clone(), res_ty);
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
                && !state.inf_types.contains_key(&u_segs[0])
                && let ExprKind::Call {
                    callee: d_callee,
                    args: d_args,
                } = &args[0].kind
                && d_args.is_empty()
                && let ExprKind::Path {
                    segs: d_segs,
                    args: __pa,
                } = &d_callee.kind
                && __pa.parent_ty_args().is_empty()
                && __pa.ty_args().is_empty()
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
                && super::super::ast_util::is_var_path(cbody, cname)
                && let Some(fb) = match &param_tes[1].kind {
                    TypeExprKind::ImplFn(fb) => Some(fb.as_ref()),
                    TypeExprKind::Path { segs, args: pargs }
                        if segs.len() == 1 && pargs.is_empty() =>
                    {
                        decl.generics.iter().find_map(|g| match g {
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
                    &state.inf_types,
                    &state.inf_consts,
                )
                && let Some(inner_t) = self.sema.types.deref_inner(f_param_ty)
            {
                let ptr_ty = self.sema.types.intern_ptr(null_kind == "null_mut", inner_t);
                state.inf_types.insert(u_segs[0].clone(), ptr_ty);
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
                && !state.inf_types.contains_key(&u_segs[0])
                && let Some(fb) = match &param_tes[1].kind {
                    TypeExprKind::ImplFn(fb) => Some(fb.as_ref()),
                    TypeExprKind::Path { segs, args: pargs }
                        if segs.len() == 1 && pargs.is_empty() =>
                    {
                        decl.generics.iter().find_map(|g| match g {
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
                    &state.inf_types,
                    &state.inf_consts,
                )
                && let ExprKind::Call {
                    callee: d_callee,
                    args: d_args,
                } = &args[0].kind
                && d_args.len() == 1
                && let ExprKind::Path {
                    segs: d_segs,
                    args: __pa,
                } = &d_callee.kind
                && __pa.parent_ty_args().is_empty()
                && __pa.ty_args().is_empty()
                && let Some((d_egid, d_vidx)) = self
                    .sema
                    .resolve_generic_enum_variant_path(d_segs, self.mod_id)
            {
                let c_variant_info = match &args[1].kind {
                    ExprKind::Path {
                        segs: c_segs,
                        args: __pa,
                    } if __pa.parent_ty_args().is_empty() && __pa.ty_args().is_empty() => {
                        Some((c_segs.clone(), None))
                    }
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
                                args: __pa,
                            } = &c_callee.kind
                            && __pa.parent_ty_args().is_empty()
                            && __pa.ty_args().is_empty()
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
                                state.inf_types.insert(u_segs[0].clone(), ety);
                            }
                        }
                    }
                }
            }
        }
        state.checked_args = checked_args;
        state.defer_to_b = defer_to_b;
        state.defer_phase2 = defer_phase2;
    }
}
