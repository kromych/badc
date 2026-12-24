//! Pass A pre-untyped seeding and initial expected-type hint computation.

use super::*;

impl<'a> BodyChecker<'a> {
    pub(super) fn seed_pass_a_untyped(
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
            param_tes,
            span,
            ..
        } = *ctx;
        if let Some(hint) = self.solved_hint(self.current_expr_key)
            && hint.span == span
        {
            for (i, gp) in decl.generics.iter().enumerate() {
                let by_position = hint.fn_args.get(i).and_then(Option::as_ref);
                match gp {
                    GenericParam::Type(tp) => {
                        if let Some(&MonoArg::Type(t)) = by_position {
                            state.inf_types.insert(tp.name.clone(), t);
                        } else if let Some(&t) = hint.generic_types.get(&tp.name) {
                            state.inf_types.entry(tp.name.clone()).or_insert(t);
                        }
                    }
                    GenericParam::Const(cp) => {
                        if let Some(&MonoArg::Const(v)) = by_position {
                            state.inf_consts.insert(cp.name.clone(), (v, TY_USIZE));
                        } else if let Some(&c) = hint.generic_consts.get(&cp.name) {
                            state.inf_consts.entry(cp.name.clone()).or_insert(c);
                        }
                    }
                }
            }
        }
        let try_ok_is_nested_result_closure = state.try_ok_is_nested_result_closure;
        let outer_try_ok = state.outer_try_ok;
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
            let (unify_mod, exp_rt) = self.expand_type_alias_for_unify(tpl_mod, ret_te.clone());
            if let TypeExprKind::Path { segs, args: rargs } = &exp_rt.kind
                && segs.last().map(String::as_str) == Some("Result")
                && let Some(GenericArg::Type(ok_te)) = rargs.first()
            {
                let before = state.inf_types.len() + state.inf_consts.len();
                self.sema.unify_type_expr(
                    ok_te,
                    ok_ty,
                    &decl.generics,
                    &mut state.inf_types,
                    &mut state.inf_consts,
                    tpl_mod,
                    self_ty,
                );
                if state.inf_types.len() + state.inf_consts.len() == before && unify_mod != tpl_mod
                {
                    self.sema.unify_type_expr(
                        ok_te,
                        ok_ty,
                        &decl.generics,
                        &mut state.inf_types,
                        &mut state.inf_consts,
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
            && (is_untyped_int_expr(&args[0]) || super::super::expr_needs_inference_hint(&args[0]))
            && let TypeExprKind::Path {
                segs: b_segs,
                args: b_args,
            } = &param_tes[0].kind
            && b_segs.len() == 1
            && b_args.is_empty()
            && !state.inf_types.contains_key(&b_segs[0])
        {
            let try_ok = outer_try_ok.or_else(|| {
                expected.and_then(|et| match self.sema.types.get(et) {
                    TypeKind::Enum(en) => en
                        .variants
                        .iter()
                        .find(|v| matches!(v.name.as_str(), "Ok" | "Some") && v.fields.len() == 1)
                        .map(|v| v.fields[0].ty),
                    _ => None,
                })
            });
            if let Some(bt) = try_ok
                && (!is_untyped_int_expr(&args[0]) || self.sema.types.is_int(bt))
            {
                state.inf_types.insert(b_segs[0].clone(), bt);
            }
        }
        // Resolve associated-type bounds on already-inferred parameters (e.g.
        // `where N: TryIntoCtx<Ctx, Error = E>`) before letting `?`'s outer error type
        // (`self.try_err_hint`) bind `E`.
        if self.try_err_hint.is_some() && !state.inf_types.is_empty() {
            self.propagate_trait_bound_args(
                &decl.generics,
                &mut state.inf_types,
                &mut state.inf_consts,
                tpl_mod,
            );
            if !decl.where_assoc_bounds.is_empty() {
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
        // Before Pass A2 checks deferred error-variant arguments (e.g.
        // `opt.ok_or(Error::PacketBufferOverflow)?` or `opt.ok_or(Error::PacketParse(...))?`),
        // unify any still-unbound `Err` type parameter in `decl.ret` (`Result<_, E>`)
        // against `self.try_err_hint`.
        if let Some(try_err_ty) = self.try_err_hint
            && let Some(ret_te) = &decl.ret
        {
            let (unify_mod, exp_rt) = self.expand_type_alias_for_unify(tpl_mod, ret_te.clone());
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
                if !state.defer_to_b.iter().any(|&d| d) || err_is_wrapper {
                    let before_try_err = state.inf_types.len() + state.inf_consts.len();
                    self.sema.unify_type_expr(
                        err_te,
                        try_err_ty,
                        &decl.generics,
                        &mut state.inf_types,
                        &mut state.inf_consts,
                        unify_mod,
                        self_ty,
                    );
                    if state.inf_types.len() + state.inf_consts.len() == before_try_err
                        && let Some(boxed_err) = self.sema.box_inner_ty(try_err_ty)
                    {
                        self.sema.unify_type_expr(
                            err_te,
                            boxed_err,
                            &decl.generics,
                            &mut state.inf_types,
                            &mut state.inf_consts,
                            unify_mod,
                            self_ty,
                        );
                    }
                    if state.inf_types.len() + state.inf_consts.len() == before_try_err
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
                            let block = alloc::rc::Rc::clone(&self.sema.trait_impls[ti_idx].block);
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
                                &mut state.inf_types,
                                &mut state.inf_consts,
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
                && let Some(GenericParam::Type(__tp)) = decl
                    .generics
                    .iter()
                    .find(|gp| matches!(gp, GenericParam::Type(__tp1) if { let TypeGenericParam { name, .. } = __tp1.as_ref(); name == &psegs[0] })) && let TypeGenericParam {
                    fn_bound: Some(fb), ..
                } = __tp.as_ref()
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
                            let mut tmp_t = state.inf_types.clone();
                            let mut tmp_c = state.inf_consts.clone();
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
                                if state.inf_types.contains_key(&k) {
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
                                                GenericParam::Type(__tp)
                                                if matches!(__tp.as_ref(), TypeGenericParam { fn_bound: Some(ofb), .. } if ofb.ret.as_deref().is_some_and(|rt| {
                                                    super::super::ast_util::type_expr_mentions_ident(rt, &k)
                                                })))
                                        }) {
                                            continue;
                                        }
                                state.inf_types.insert(k, v);
                            }
                            for (k, v) in tmp_c {
                                state.inf_consts.entry(k).or_insert(v);
                            }
                        } else if cparams.len() == 1
                            && super::super::ast_util::is_var_path(cbody, pname)
                            && let Some(ret_te) = fb.ret.as_deref()
                            && let Some(ret_ty) = self.try_resolve_under(
                                ret_te,
                                tpl_mod,
                                self_ty,
                                eff_impl_subst,
                                &state.inf_types,
                                &state.inf_consts,
                            )
                            && !self.sema.types.is_unsized(ret_ty)
                        {
                            self.sema.unify_type_expr(
                                fbp,
                                ret_ty,
                                &decl.generics,
                                &mut state.inf_types,
                                &mut state.inf_consts,
                                tpl_mod,
                                self_ty,
                            );
                        }
                    }
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn compute_pass_a_initial_hint(
        &mut self,
        ctx: &GenericCallCtx<'_>,
        key: &MonoFnKey,
        state: &mut GenericCallState,
        pass_untyped: bool,
        i: usize,
        a: &Expr,
        pte: &TypeExpr,
    ) -> Option<TypeId> {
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
        let pending_arg0 = state.pending_arg0;
        // Propagate trait-bound type arguments and `where` bounds from already-bound
        // generics (e.g. `V = u32x4` with `V: MultiLane<A>` -> `A = [u32; 4]`, or
        // `Program: LineProgram<R>` -> `R`) before checking `a`.
        self.propagate_trait_bound_args(
            &decl.generics,
            &mut state.inf_types,
            &mut state.inf_consts,
            tpl_mod,
        );
        if pass_untyped
            && (!decl.where_assoc_bounds.is_empty() || !decl.where_trait_bounds.is_empty())
        {
            self.propagate_where_bounds(
                &decl.where_assoc_bounds,
                &decl.where_trait_bounds,
                &decl.generics,
                tpl_mod,
                self_ty,
                eff_impl_subst,
                &mut state.inf_types,
                &mut state.inf_consts,
                true,
            );
        }
        let mut hint = self
            .try_resolve_under_with_generics(
                pte,
                &decl.generics,
                tpl_mod,
                self_ty,
                eff_impl_subst,
                &state.inf_types,
                &state.inf_consts,
            )
            .or(
                if i == 0
                    && let Some(super::super::PendingArgHint::Type(t)) = pending_arg0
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
                    &state.inf_types,
                    &state.inf_consts,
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
                    &state.inf_types,
                    &state.inf_consts,
                )
            })
            .or_else(|| {
                if matches!(
                    decl.name.as_str(),
                    "eq" | "ne" | "partial_cmp" | "lt" | "le" | "gt" | "ge"
                ) && (super::super::expr_needs_inference_hint(a)
                    || self.expr_has_unbound_generic_ret(a))
                    && let Some(st) = self_ty
                    && let Some(it_tid) = self.sema.core_trait_id("iter", "Iterator")
                    && let Some(item_ty) = self.sema.resolve_assoc_type(st, Some(it_tid), "Item")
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
                    &state.inf_types,
                    &state.inf_consts,
                )
            })
            .or_else(|| {
                // For `range.contains(&x.try_into()?)` where `Idx: PartialOrd<U>` and `pte` is `&U`,
                // hint `&Idx` when the referenced expression needs an inference hint.
                let TypeExprKind::Ref {
                    mutable: false,
                    inner: ip,
                } = &pte.kind
                else {
                    return None;
                };
                let TypeExprKind::Path {
                    segs: isegs,
                    args: iargs,
                } = &ip.kind
                else {
                    return None;
                };
                if isegs.len() != 1 || !iargs.is_empty() {
                    return None;
                }
                let ExprKind::Unary {
                    op: UnaryOp::AddrOf,
                    expr: inner_a,
                } = &a.kind
                else {
                    return None;
                };
                if !super::super::expr_needs_inference_hint(inner_a)
                    && !self.expr_has_unbound_generic_ret(inner_a)
                    && !is_untyped_int_expr(inner_a)
                {
                    return None;
                }
                let uparam = isegs[0].as_str();
                let inner_returns_ref = matches!(
                    &inner_a.kind,
                    ExprKind::MethodCall(__mc)
                        if { let MethodCallExpr { method, args, .. } = __mc.as_ref(); matches!(method.as_str(), "as_ref" | "as_mut") && args.is_empty() });
                for (blhs, btp, bta) in &decl.where_trait_bounds {
                    if matches!(
                        btp.last().map(String::as_str),
                        Some("PartialOrd" | "PartialEq")
                    ) && bta.len() == 1
                        && let GenericArg::Type(TypeExpr {
                            kind: TypeExprKind::Path { segs: rs, args: ra },
                            ..
                        }) = &bta[0]
                        && rs.len() == 1
                        && ra.is_empty()
                        && rs[0] == uparam
                        && let Some(lty) = self.try_resolve_under(
                            blhs,
                            tpl_mod,
                            self_ty,
                            eff_impl_subst,
                            &state.inf_types,
                            &state.inf_consts,
                        )
                        && !self.sema.types.is_unsized(lty)
                        && (!inner_returns_ref
                            || matches!(self.sema.types.get(lty), TypeKind::Ref { .. }))
                    {
                        return Some(self.sema.types.intern_ref(false, lty));
                    }
                }
                None
            })
            .or_else(|| {
                // For `buffer.edit([(0..0, "x")], ...)` where `I: IntoIterator<Item = (Range<S>, T)>`
                // and `S: ToOffset` has a unique matching integer type (`usize`).
                let ExprKind::Array(es) = &a.kind else {
                    return None;
                };
                if es.is_empty() {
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
                let iparam = psegs[0].as_str();
                let find_assoc = |param: &str, traits: &[&str], aname_want: &str| {
                    decl.where_assoc_bounds
                        .iter()
                        .find_map(|(lhs, tp, aname, rhs)| {
                            (matches!(
                                &lhs.kind,
                                TypeExprKind::Path { segs, args }
                                    if segs.len() == 1 && args.is_empty() && segs[0] == param
                            ) && tp.last().is_some_and(|t| traits.contains(&t.as_str()))
                                && aname == aname_want)
                                .then_some(rhs)
                        })
                        .or_else(|| {
                            decl.generics.iter().find_map(|gp| {
                                if let GenericParam::Type(__tp) = gp && let TypeGenericParam {
                                    name, assoc_bounds, ..
                                } = __tp.as_ref()
                                    && name == param
                                {
                                    assoc_bounds.iter().find_map(|(tp, aname, rhs)| {
                                        (tp.last().is_some_and(|t| traits.contains(&t.as_str()))
                                            && aname == aname_want)
                                            .then_some(rhs)
                                    })
                                } else {
                                    None
                                }
                            })
                        })
                };
                let item_te = find_assoc(iparam, &["IntoIterator"], "Item").or_else(|| {
                    let iter_te = find_assoc(iparam, &["IntoIterator"], "IntoIter")?;
                    if let TypeExprKind::Path { segs, args } = &iter_te.kind
                        && segs.len() == 1
                        && args.is_empty()
                    {
                        find_assoc(
                            &segs[0],
                            &["Iterator", "ExactSizeIterator", "DoubleEndedIterator"],
                            "Item",
                        )
                    } else {
                        None
                    }
                })?;
                let TypeExprKind::Tuple(ites) = &item_te.kind else {
                    return None;
                };
                if ites.len() != 2 {
                    return None;
                }
                let TypeExprKind::Path {
                    segs: rsegs,
                    args: rargs,
                } = &ites[0].kind
                else {
                    return None;
                };
                if rsegs.last().map(String::as_str) != Some("Range") || rargs.len() != 1 {
                    return None;
                }
                let GenericArg::Type(TypeExpr {
                    kind:
                        TypeExprKind::Path {
                            segs: ssegs,
                            args: sargs,
                        },
                    ..
                }) = &rargs[0]
                else {
                    return None;
                };
                if ssegs.len() != 1 || !sargs.is_empty() {
                    return None;
                }
                let has_untyped_range = es.iter().any(|el| {
                    matches!(
                        &el.kind,
                        ExprKind::Tuple(tes)
                            if tes.len() == 2
                                && matches!(
                                    &tes[0].kind,
                                    ExprKind::Range {
                                        start,
                                        end,
                                        inclusive: false,
                                    } if start.as_deref().is_some_and(is_untyped_int_expr)
                                        || end.as_deref().is_some_and(is_untyped_int_expr)
                                )
                    )
                });
                if !has_untyped_range {
                    return None;
                }
                let elem_t = self.unique_int_for_param_bounds_with_where(
                    &ssegs[0],
                    &decl.generics,
                    &decl.where_trait_bounds,
                    tpl_mod,
                )?;
                let second_t = es.iter().find_map(|el| {
                    if let ExprKind::Tuple(tes) = &el.kind
                        && tes.len() == 2
                    {
                        self.quick_infer_expr_ty(&tes[1])
                    } else {
                        None
                    }
                })?;
                let cm = self.sema.core_mod_id?;
                let &ops_mod = self.sema.modules[cm].submodules.get("ops")?;
                let &rgid = self.sema.modules[ops_mod].generic_types.get("Range")?;
                let rty = self
                    .sema
                    .instantiate_generic_type_mono(rgid, vec![MonoArg::Type(elem_t)], a.span)
                    .ok()?;
                let tup_ty = self.sema.types.intern_tuple(vec![rty, second_t]);
                Some(self.sema.types.intern_array(tup_ty, es.len() as u64))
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
                        if let GenericParam::Type(__tp) = gp && let TypeGenericParam {
                            name,
                            trait_bound_args,
                            ..
                        } = __tp.as_ref()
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
                    &state.inf_types,
                    &state.inf_consts,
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
                        if let ExprKind::Path { segs: csegs, args: __pa } = &callee.kind
                            && __pa.parent_ty_args().is_empty()
                            && __pa.ty_args().is_empty()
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
                                    super::super::ast_util::expr_has_untyped_num_lit(ca)
                                        || super::super::ast_util::expr_needs_inference_hint(ca)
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
                                        super::super::ast_util::expr_has_untyped_num_lit(ca)
                                            || super::super::ast_util::expr_needs_inference_hint(ca)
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
                    ExprKind::StructLit(__sl) if let StructLitExpr {
                        path,
                        ty_args: sta,
                        fields,
                        ..
                    } = __sl.as_ref() && sta.is_empty()
                        && fields.iter().any(|(_, fe)| {
                            super::super::ast_util::expr_has_untyped_num_lit(fe)
                                || super::super::ast_util::expr_needs_inference_hint(fe)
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
                let GenericParam::Type(__tp) = decl
                    .generics
                    .iter()
                    .find(|gp| matches!(gp, GenericParam::Type(__tp2) if { let TypeGenericParam { name, .. } = __tp2.as_ref(); name == &segs[0] }))?
                else {
                    return None;
                }; let TypeGenericParam {
                    trait_bounds,
                    trait_bound_args,
                    ..
                } = __tp.as_ref();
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
                            &state.inf_types,
                            &state.inf_consts,
                        )
                    {
                        if self
                            .sema
                            .mono_type_origin
                            .get(&target_ty)
                            .is_some_and(|(og, _)| *og == opt_gid)
                        {
                            return Some(target_ty);
                        }
                        if let Some(from_tid) = self.sema.core_trait_id("convert", "From") {
                            self.sema.sync_trait_impl_index();
                            let mut uniq_opt: Option<TypeId> = None;
                            let mut multi_opt = false;
                            for imp_idx in
                                self.sema.collect_trait_impl_candidates(from_tid, target_ty)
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
                                if let Some((_, f_targs)) = &blk.trait_path
                                    && let Some(GenericArg::Type(src_te)) = f_targs.first()
                                    && let Ok(src_ty) =
                                        self.sema.resolve_type(src_te, imp_mod, Some(target_ty))
                                    && self
                                        .sema
                                        .mono_type_origin
                                        .get(&src_ty)
                                        .is_some_and(|(og, _)| *og == opt_gid)
                                {
                                    if uniq_opt.is_some_and(|u| u != src_ty) {
                                        multi_opt = true;
                                        break;
                                    }
                                    uniq_opt = Some(src_ty);
                                }
                            }
                            if !multi_opt && let Some(src_ty) = uniq_opt {
                                return Some(src_ty);
                            }
                        }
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
                for tb in trait_bounds
                    .iter()
                    .chain(trait_bound_args.iter().map(|(p, _)| p))
                {
                    if let Some(btid) = self.sema.resolve_trait_path(tb, tpl_mod)
                        && let Some(spec_ty) = self.find_unique_concrete_trait_target_for_method(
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
                let GenericParam::Type(__tp) = decl
                    .generics
                    .iter()
                    .find(|gp| matches!(gp, GenericParam::Type(__tp3) if { let TypeGenericParam { name, .. } = __tp3.as_ref(); name == &segs[0] }))?
                else {
                    return None;
                }; let TypeGenericParam {
                    trait_bound_args, ..
                } = __tp.as_ref();
                let is_none = is_bare_none_path(inner_a);
                let null_mut_opt = if !is_none
                    && let ExprKind::Call {
                        callee,
                        args: cargs,
                    } = &inner_a.kind
                    && cargs.is_empty()
                    && let ExprKind::Path { segs: csegs, args: __pa } = &callee.kind
                    && __pa.parent_ty_args().is_empty()
                    && __pa.ty_args().is_empty()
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
                        &state.inf_types,
                        &state.inf_consts,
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
                let GenericParam::Type(__tp) = decl
                    .generics
                    .iter()
                    .find(|gp| matches!(gp, GenericParam::Type(__tp4) if { let TypeGenericParam { name, .. } = __tp4.as_ref(); name == &segs[0] }))?
                else {
                    return None;
                }; let TypeGenericParam {
                    trait_bound_args, ..
                } = __tp.as_ref();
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
                                &state.inf_types,
                                &state.inf_consts,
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
                    let Some(idxs) = self.sema.trait_impls_by_trait.get(&btid).cloned() else {
                        continue;
                    };
                    let mut unique_target: Option<TypeId> = None;
                    let mut multi = false;
                    for ti_idx in idxs {
                        let imp_mod = self.sema.trait_impls[ti_idx].mod_id;
                        let block = alloc::rc::Rc::clone(&self.sema.trait_impls[ti_idx].block);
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
                let GenericParam::Type(__tp) = decl
                    .generics
                    .iter()
                    .find(|gp| matches!(gp, GenericParam::Type(__tp5) if { let TypeGenericParam { name, .. } = __tp5.as_ref(); name == &segs[0] }))?
                else {
                    return None;
                }; let TypeGenericParam {
                    trait_bounds,
                    trait_bound_args,
                    ..
                } = __tp.as_ref();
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
                    let mut resolved_targs: Vec<Option<TypeId>> = Vec::with_capacity(targs.len());
                    for ga in targs {
                        if let GenericArg::Type(te) = ga {
                            resolved_targs.push(self.try_resolve_under(
                                te,
                                tpl_mod,
                                self_ty,
                                eff_impl_subst,
                                &state.inf_types,
                                &state.inf_consts,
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
                        let block = alloc::rc::Rc::clone(&self.sema.trait_impls[ti_idx].block);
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
                        for (ite, &rty_opt) in imp_type_args.iter().zip(resolved_targs.iter()) {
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
                        && let Some(spec_ty) = self.find_unique_concrete_trait_target_for_method(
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
                let ExprKind::MethodCall(__mc) = &a.kind
                else {
                    return None;
                }; let MethodCallExpr {
                    receiver: mrecv,
                    method: mmeth,
                    ty_args: mta,
                    args: margs,
                    ..
                } = __mc.as_ref();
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
                    TypeExprKind::Path { segs, .. } if segs.as_slice() == ["Self"] => match key {
                        MonoFnKey::ImplMethod { impl_idx, .. } => {
                            let imp = &self.sema.generic_impls[*impl_idx];
                            if let TypeExprKind::Path { segs: tsegs, .. } = &imp.block.target.kind {
                                self.sema
                                    .resolve_generic_type_path(tsegs, imp.mod_id)
                                    .map(|g| self.unwrap_generic_type_alias(g))
                            } else {
                                None
                            }
                        }
                        _ => None,
                    },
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
                    if self
                        .sema
                        .mono_type_origin
                        .get(&cur)
                        .is_some_and(|(og, _)| self.unwrap_generic_type_alias(*og) == target_gid)
                    {
                        return Some(self.sema.types.intern_ref(*p_mut, cur));
                    }
                    let next = self
                        .sema
                        .box_inner_ty(cur)
                        .or_else(|| {
                            self.sema.mono_type_origin.get(&cur).and_then(|(og, ma)| {
                                let gname = self.sema.generic_types[og.0 as usize].name.as_str();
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
                let ExprKind::Path { segs: asegs, args: __pa } = &a.kind
                else {
                    return None;
                }; let apargs = __pa.parent_ty_args(); let atargs = __pa.ty_args();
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
                                            segs: vec![String::from("$pd_inner")],
                                            args: ThinVec::new(),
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
                synth_gens.push(GenericParam::Type(Box::new(TypeGenericParam {
                    name: String::from("$pd_inner"),
                    bounds: Vec::new(),
                    fn_bound: None,
                    trait_bounds: Vec::new(),
                    trait_bound_args: Vec::new(),
                    assoc_bounds: Vec::new(),
                    default: None,
                    span,
                })));
                let mut tmp_types = state.inf_types.clone();
                let mut tmp_consts = state.inf_consts.clone();
                self.sema.unify_type_expr(
                    &patched_ret,
                    exp_ty,
                    &synth_gens,
                    &mut tmp_types,
                    &mut tmp_consts,
                    tpl_mod,
                    self_ty,
                );
                let inner_ty = tmp_types.get("$pd_inner").copied()?;
                self.sema
                    .instantiate_generic_type_mono(pgid, vec![MonoArg::Type(inner_ty)], a.span)
                    .ok()
            })
            .or_else(|| {
                // Infer generic ctor or struct-literal arg (e.g.
                // `BorrowedStrDeserializer::new(...)` or `OptionVisitor { marker: PhantomData }`)
                // when `pte` is an unbound param `D` and `decl.ret` mentions `D::Assoc` matched
                // against `expected` (e.g. `Result<V::Value, D::Error>` vs `Result<_, Error>`).
                let raw_gid = match &a.kind {
                    ExprKind::Call { callee, .. } => {
                        let ExprKind::Path { segs: asegs, args: __pa } = &callee.kind
                        else {
                            return None;
                        }; let apargs = __pa.parent_ty_args(); let atargs = __pa.ty_args();
                        if asegs.len() < 2 || !apargs.is_empty() || !atargs.is_empty() {
                            return None;
                        }
                        self.sema
                            .resolve_generic_type_path(&asegs[..asegs.len() - 1], self.mod_id)?
                    }
                    ExprKind::StructLit(__sl) => { let StructLitExpr {
                        path: asegs,
                        ty_args: apargs,
                        ..
                    } = __sl.as_ref();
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
                                            segs: vec![String::from("$assoc_ty")],
                                            args: ThinVec::new(),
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
                                        let (nt, h) = replace_t_assoc_named(t, tname, assoc_out);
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
                                    let (ne, h) = replace_t_assoc_named(e, tname, assoc_out);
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
                let (patched_ret, hit) = replace_t_assoc_named(ret_te, tname, &mut assoc_name);
                let assoc_name = assoc_name.filter(|_| hit)?;
                let mut synth_gens = decl.generics.clone();
                synth_gens.push(GenericParam::Type(Box::new(TypeGenericParam {
                    name: String::from("$assoc_ty"),
                    bounds: Vec::new(),
                    fn_bound: None,
                    trait_bounds: Vec::new(),
                    trait_bound_args: Vec::new(),
                    assoc_bounds: Vec::new(),
                    default: None,
                    span,
                })));
                let mut tmp_types = state.inf_types.clone();
                let mut tmp_consts = state.inf_consts.clone();
                self.sema.unify_type_expr(
                    &patched_ret,
                    exp_ty,
                    &synth_gens,
                    &mut tmp_types,
                    &mut tmp_consts,
                    tpl_mod,
                    self_ty,
                );
                let assoc_ty = tmp_types.get("$assoc_ty").copied()?;
                let param_tbounds: Vec<Vec<String>> = decl
                    .generics
                    .iter()
                    .find_map(|gp| match gp {
                        GenericParam::Type(__tp) if let TypeGenericParam {
                            name,
                            trait_bounds,
                            trait_bound_args,
                            ..
                        } = __tp.as_ref() && name == tname => Some(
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
                    if !req_tids.is_empty() && !imp_tid.is_some_and(|t| req_tids.contains(&t)) {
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
                    let Some(assoc_rhs) = block.items.iter().find_map(|it| match &it.kind {
                        ItemKind::TypeAlias(__ta) if let TypeAliasDecl { name, ty, .. } = __ta.as_ref() && *name == assoc_name => {
                            Some(ty.clone())
                        }
                        _ => None,
                    }) else {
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
                    if self.try_resolve_under(&assoc_rhs, imp_mod, None, None, &c_inf_t, &c_inf_c)
                        != Some(assoc_ty)
                    {
                        continue;
                    }
                    let mut margs = Vec::with_capacity(targs.len());
                    let mut ok = !targs.is_empty();
                    for ta in targs {
                        match ta {
                            GenericArg::Type(te) => {
                                if let Some(rt) = self
                                    .try_resolve_under(te, imp_mod, None, None, &c_inf_t, &c_inf_c)
                                {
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
                        ExprKind::Path { segs, args: __pa }
                            if __pa.ty_args().is_empty()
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
                ExprKind::Index { base, index } if matches!(index.kind, ExprKind::Range { .. }) => {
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
            && !state.inf_types.contains_key(&psegs[0])
            && let Some(GenericParam::Type(__tp)) = decl
                .generics
                .iter()
                .find(|gp| matches!(gp, GenericParam::Type(__tp6) if { let TypeGenericParam { name, .. } = __tp6.as_ref(); name == &psegs[0] })) && let TypeGenericParam { trait_bounds, .. } = __tp.as_ref()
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
                    GenericParam::Type(__tp)
                        if let TypeGenericParam {
                            name,
                            fn_bound: Some(fb),
                            ..
                        } = __tp.as_ref()
                            && name == &cpsegs[0] =>
                    {
                        Some(fb)
                    }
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
                        &state.inf_types,
                        &state.inf_consts,
                    ) {
                        self.push_pat_hint_bindings(&cp.pat, pt, "");
                    }
                }
                let inferred_ret = cret_ty
                    .as_ref()
                    .filter(|rt| !type_expr_has_infer(rt))
                    .and_then(|rt| self.sema.resolve_type(rt, self.mod_id, self.self_ty).ok())
                    .or_else(|| self.quick_infer_expr_ty(cbody))
                    .or_else(|| {
                        if !is_untyped_int_arg {
                            return None;
                        }
                        let ExprKind::MethodCall(__mc) = &cbody.kind else {
                            return None;
                        };
                        let MethodCallExpr {
                            receiver: irecv,
                            method: imethod,
                            ty_args: ita,
                            args: iargs,
                            ..
                        } = __mc.as_ref();
                        if imethod != "into" || !ita.is_empty() || !iargs.is_empty() {
                            return None;
                        }
                        let src_ty = self.quick_infer_expr_ty(irecv)?;
                        let from_tid = self.sema.core_trait_id("convert", "From")?;
                        let int_cands = [
                            TY_U8, TY_U16, TY_U32, TY_U64, TY_U128, TY_USIZE, TY_I8, TY_I16,
                            TY_I32, TY_I64, TY_I128, TY_ISIZE,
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
                        &mut state.inf_types,
                        &mut state.inf_consts,
                        tpl_mod,
                        self_ty,
                    );
                    hint = self.try_resolve_under(
                        pte,
                        tpl_mod,
                        self_ty,
                        eff_impl_subst,
                        &state.inf_types,
                        &state.inf_consts,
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
                || super::super::ast_util::expr_needs_inference_hint(a)
                || self.expr_has_unbound_generic_ret(a)
                || matches!(
                    &a.kind,
                    ExprKind::Tuple(es)
                        if es.iter().any(|e| {
                            is_untyped_int_expr(e)
                                || super::super::ast_util::expr_needs_inference_hint(e)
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
                    GenericParam::Type(__tp)
                        if let TypeGenericParam {
                            name,
                            fn_bound: Some(fb),
                            ..
                        } = __tp.as_ref()
                            && name == &cpsegs[0] =>
                    {
                        Some(fb)
                    }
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
                            &state.inf_types,
                            &state.inf_consts,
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
                            && !super::super::ast_util::expr_needs_inference_hint(e)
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
                            || super::super::ast_util::expr_needs_inference_hint(e)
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
                                    self.scan_expr_for_var_hint(pname, cbody).and_then(|raw| {
                                        let u = if fp_is_ref {
                                            self.sema.types.deref_inner(raw).unwrap_or(raw)
                                        } else {
                                            raw
                                        };
                                        if is_untyped_int_expr(e) {
                                            self.sema.types.is_int(u).then_some(u)
                                        } else {
                                            Some(u)
                                        }
                                    })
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
                } else if (super::super::ast_util::expr_needs_inference_hint(a)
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
        hint
    }
}
