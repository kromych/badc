//! Fallback inference passes for unannotated `let` ident bindings when initial hints miss.

use super::*;

impl<'a> BodyChecker<'a> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn infer_let_binding_fallbacks(
        &mut self,
        name: &str,
        ie: &Expr,
        rem: &[Stmt],
        block: &Block,
        expected: Option<TypeId>,
        partial_ann: Option<&TypeExpr>,
        mut hint_ty: Option<TypeId>,
        mut iter_item_hint: Option<TypeId>,
    ) -> (Option<TypeId>, Option<TypeId>) {
        if hint_ty.is_none() {
            // Infer tuple-typed locals with untyped int fields from
            // `var.idx` usages (e.g. `let mut run = (NO_BLOCK, 0); run.1 > cap`,
            // `let len = match ... { ... => (Len::Char, 2) }; i += len.1`).
            let sample_tup: Option<&[Expr]> = match &ie.kind {
                ExprKind::Tuple(es) if !es.is_empty() => Some(es.as_slice()),
                ExprKind::Match { arms, .. } => arms.iter().find_map(|a| match &a.body.kind {
                    ExprKind::Tuple(es) if !es.is_empty() => Some(es.as_slice()),
                    _ => None,
                }),
                _ => None,
            };
            if let Some(es) = sample_tup
                && (es.iter().any(is_untyped_int_expr) || es.iter().any(is_untyped_float_expr))
            {
                let mut tys = Vec::with_capacity(es.len());
                let mut any_inferred = false;
                let mut all_ok = true;
                for (j, e) in es.iter().enumerate() {
                    if is_untyped_int_expr(e) {
                        if let Some(ft) = self
                            .scan_stmts_for_tuple_field_hint(
                                name,
                                j as u32,
                                rem,
                                block.tail.as_deref(),
                            )
                            .filter(|&t| self.sema.types.is_int(t))
                        {
                            tys.push(ft);
                            any_inferred = true;
                        } else {
                            tys.push(TY_I32);
                        }
                    } else if is_untyped_float_expr(e) {
                        if let Some(ft) = self
                            .scan_stmts_for_tuple_field_hint(
                                name,
                                j as u32,
                                rem,
                                block.tail.as_deref(),
                            )
                            .filter(|&t| self.sema.types.is_float(t))
                        {
                            tys.push(ft);
                            any_inferred = true;
                        } else {
                            tys.push(TY_F64);
                        }
                    } else if let Some(et) = self.quick_infer_expr_ty(e) {
                        tys.push(et);
                    } else {
                        all_ok = false;
                        break;
                    }
                }
                if all_ok && any_inferred {
                    hint_ty = Some(self.sema.types.intern_tuple(tys));
                }
            }
        }
        if hint_ty.is_none()
            && let Some((pa_segs, pa_args)) = partial_ann
                .and_then(|te| match &te.kind {
                    TypeExprKind::Path { segs, args } => Some((segs.as_slice(), args.as_slice())),
                    _ => None,
                })
                .or_else(|| match &ie.kind {
                    ExprKind::Call { callee, args } if args.is_empty() => match &callee.kind {
                        ExprKind::Path {
                            segs,
                            parent_ty_args,
                            ..
                        } if segs.len() >= 2 && parent_ty_args.len() == 2 => {
                            Some((&segs[..segs.len() - 1], parent_ty_args.as_slice()))
                        }
                        _ => None,
                    },
                    _ => None,
                })
            && pa_args.len() == 2
            && matches!(&pa_args[0], GenericArg::Type(t) if type_expr_has_infer(t))
            && let Some(pa_gid) = self
                .sema
                .resolve_generic_type_path(pa_segs, self.mod_id)
                .map(|g| self.unwrap_generic_type_alias(g))
            && {
                let gs = &self.sema.generic_types[pa_gid.0 as usize].generics;
                gs.len() == 2
                    && matches!(gs[0], GenericParam::Type { .. })
                    && matches!(gs[1], GenericParam::Const { .. })
            }
            && let Some(cap_val) = match &pa_args[1] {
                GenericArg::Const(ce) => self
                    .sema
                    .eval_const_expr(ce, Some(TY_USIZE), self.mod_id, self.self_ty)
                    .ok()
                    .and_then(|(cv, _)| cv.as_i128()),
                GenericArg::Type(TypeExpr {
                    kind:
                        TypeExprKind::Path {
                            segs: csegs,
                            args: cargs,
                        },
                    ..
                }) if cargs.is_empty() => self
                    .sema
                    .resolve_const_path(csegs, self.mod_id, self.self_ty)
                    .and_then(|(cv, _)| cv.as_i128()),
                _ => None,
            }
            && let Some(elem) = self
                .scan_stmts_for_method_args(
                    name,
                    &["push", "try_push"],
                    1,
                    rem,
                    block.tail.as_deref(),
                    false,
                )
                .and_then(|ts| ts.first().copied())
            && let Ok(ht) = self.sema.instantiate_generic_type_mono(
                pa_gid,
                vec![MonoArg::Type(elem), MonoArg::Const(cap_val)],
                ie.span,
            )
        {
            hint_ty = Some(ht);
        }
        if hint_ty.is_none()
            && let ExprKind::Try(try_inner) = &ie.kind
            && let ExprKind::Call { callee, .. } = &try_inner.kind
            && let ExprKind::Path {
                segs: csegs,
                parent_ty_args: cpta,
                ty_args: cta,
            } = &callee.kind
            && cpta.is_empty()
            && cta.is_empty()
            && let Some(gfid) = self.sema.resolve_generic_fn_path(csegs, self.mod_id)
            && let tpl = self.sema.generic_fns[gfid.0 as usize].clone()
            && !tpl.decl.generics.is_empty()
            && let Some(ref ret_te) = tpl.decl.ret
            && let (umod, exp_rt) = self.expand_type_alias_for_unify(tpl.mod_id, ret_te.clone())
            && let TypeExprKind::Path {
                segs: rsegs,
                args: rargs,
            } = &exp_rt.kind
            && matches!(
                rsegs.last().map(String::as_str),
                Some("Result" | "CoreResult" | "Option")
            )
            && let Some(GenericArg::Type(ok_te)) = rargs.first()
            && let TypeExprKind::Path {
                segs: vsegs,
                args: vargs,
            } = &ok_te.kind
            && vargs.len() == 1
            && let Some(vgid) = self.sema.core_vec_gid()
            && self
                .sema
                .resolve_generic_type_path(vsegs, umod)
                .or_else(|| self.sema.resolve_generic_type_path(vsegs, tpl.mod_id))
                .is_some_and(|g| self.unwrap_generic_type_alias(g) == vgid)
            && let GenericArg::Type(elem_te) = &vargs[0]
            && let TypeExprKind::Tuple(elem_slots) = &elem_te.kind
        {
            // `let mut xs = reprs(&attrs)?; xs.sort_by(|a: &(_, R), _| ...);`
            let mut inf_t = BTreeMap::new();
            let mut inf_c = BTreeMap::new();
            for st_r in rem {
                let expr_opt = match &st_r.kind {
                    StmtKind::Expr { expr, .. } => Some(expr),
                    StmtKind::Let { init: Some(e), .. } => Some(e),
                    _ => None,
                };
                let Some(e_r) = expr_opt else {
                    continue;
                };
                if let ExprKind::MethodCall {
                    receiver: mrecv,
                    method: mm,
                    args: margs,
                    ..
                } = &e_r.kind
                    && matches!(mm.as_str(), "sort_by" | "sort_unstable_by" | "sort_by_key")
                    && margs.len() == 1
                    && is_var_path(mrecv, name)
                    && let ExprKind::Closure {
                        params: cparams, ..
                    } = &margs[0].kind
                    && let Some(mut pte) = cparams.first().and_then(|cp| cp.ty.as_ref())
                {
                    while let TypeExprKind::Ref { inner, .. } = &pte.kind {
                        pte = inner;
                    }
                    if let TypeExprKind::Tuple(pslots) = &pte.kind
                        && pslots.len() == elem_slots.len()
                    {
                        for (eslot, pslot) in elem_slots.iter().zip(pslots.iter()) {
                            if !type_expr_has_infer(pslot)
                                && let Ok(pty) =
                                    self.sema.resolve_type(pslot, self.mod_id, self.self_ty)
                            {
                                self.sema.unify_type_expr(
                                    eslot,
                                    pty,
                                    &tpl.decl.generics,
                                    &mut inf_t,
                                    &mut inf_c,
                                    tpl.mod_id,
                                    None,
                                );
                            }
                        }
                    }
                }
            }
            if !inf_t.is_empty()
                && let Some(resolved_vec) =
                    self.try_resolve_under(ok_te, tpl.mod_id, None, None, &inf_t, &inf_c)
            {
                hint_ty = Some(resolved_vec);
            }
        }
        if hint_ty.is_none()
            && let Some(TypeExpr {
                kind:
                    TypeExprKind::Path {
                        segs: pa_segs,
                        args: pa_args,
                    },
                ..
            }) = partial_ann
            && let Some(vty) =
                self.infer_partial_vec_struct_hint(pa_segs, pa_args, ie, rem, block.tail.as_deref())
        {
            hint_ty = Some(vty);
        }
        let ie_core_is_zero_arg = {
            let mut cur = ie;
            for _ in 0..4 {
                match &cur.kind {
                    ExprKind::Try(inner) => cur = inner.as_ref(),
                    ExprKind::MethodCall {
                        receiver,
                        method,
                        args,
                        ..
                    } if args.is_empty()
                        && matches!(method.as_str(), "ok" | "unwrap" | "expect") =>
                    {
                        cur = receiver.as_ref();
                    }
                    _ => break,
                }
            }
            !matches!(
                &cur.kind,
                ExprKind::Call { args, .. }
                    | ExprKind::MethodCall { args, .. }
                    if !args.is_empty()
            ) && !matches!(
                &cur.kind,
                ExprKind::MethodCall { method, args, .. }
                    if method == "collect" && args.is_empty()
            )
        };
        if hint_ty.is_none()
            && ie_core_is_zero_arg
            && let Some(TypeExpr {
                kind:
                    TypeExprKind::Path {
                        segs: pa_segs,
                        args: pa_args,
                    },
                ..
            }) = partial_ann
            && pa_args.len() >= 2
            && pa_args
                .iter()
                .any(|ga| matches!(ga, GenericArg::Type(t) if !type_expr_has_infer(t)))
            && pa_args
                .iter()
                .any(|ga| matches!(ga, GenericArg::Type(t) if type_expr_has_infer(t)))
            && let Some(pa_gid) = self
                .sema
                .resolve_generic_type_path(pa_segs, self.mod_id)
                .map(|g| self.unwrap_generic_type_alias(g))
            && Some(pa_gid) != self.sema.core_result_gid()
            && Some(pa_gid) != self.sema.core_option_gid()
        {
            let mut filled = Vec::with_capacity(pa_args.len());
            let mut ok = true;
            for ga in pa_args {
                match ga {
                    GenericArg::Type(te) if !type_expr_has_infer(te) => {
                        if let Ok(rt) = self.sema.resolve_type(te, self.mod_id, self.self_ty) {
                            filled.push(MonoArg::Type(rt));
                        } else {
                            ok = false;
                            break;
                        }
                    }
                    GenericArg::Type(_) => {
                        filled.push(MonoArg::Type(TY_UNIT));
                    }
                    _ => {
                        ok = false;
                        break;
                    }
                }
            }
            if ok
                && let Ok(ht) = self
                    .sema
                    .instantiate_generic_type_mono(pa_gid, filled, ie.span)
            {
                hint_ty = Some(ht);
            }
        }
        // `let mut keys_res: anyhow::Result<_> = Ok(Vec::new());`
        // followed by `while let Ok(keys) = &mut keys_res { keys.push(...); }`.
        let hint_is_unit_result = hint_ty.is_some_and(|ht| {
                                        matches!(
                                            self.sema.types.get(ht),
                                            TypeKind::Enum(en)
                                                if en.variants.iter().any(|v| v.name == "Ok" && v.fields.len() == 1 && v.fields[0].ty == TY_UNIT)
                                        )
                                    });
        if (hint_ty.is_none() || hint_is_unit_result)
            && let Some(TypeExpr {
                kind:
                    TypeExprKind::Path {
                        segs: pa_segs,
                        args: pa_args,
                    },
                ..
            }) = partial_ann
            && pa_args.len() == 1
            && matches!(
                &pa_args[0],
                GenericArg::Type(t) if type_expr_has_infer(t)
            )
            && let Some(raw_pa_gid) = self.sema.resolve_generic_type_path(pa_segs, self.mod_id)
            && Some(self.unwrap_generic_type_alias(raw_pa_gid)) == self.sema.core_result_gid()
            && let ExprKind::Call {
                callee: ok_cal,
                args: ok_args,
            } = &ie.kind
            && ok_args.len() == 1
            && let ExprKind::Path { segs: ok_segs, .. } = &ok_cal.kind
            && ok_segs.last().map(String::as_str) == Some("Ok")
        {
            let ok_inner_gid = match &ok_args[0].kind {
                ExprKind::Call { callee: vc, .. } => {
                    if let ExprKind::Path { segs: vsegs, .. } = &vc.kind
                        && vsegs.len() >= 2
                    {
                        self.sema
                            .resolve_generic_type_path(&vsegs[..vsegs.len() - 1], self.mod_id)
                            .map(|g| self.unwrap_generic_type_alias(g))
                    } else {
                        None
                    }
                }
                _ => None,
            };
            for rst in rem {
                let expr_opt = match &rst.kind {
                    StmtKind::Expr { expr, .. } => Some(expr),
                    StmtKind::Let { init: Some(e), .. } => Some(e),
                    _ => None,
                };
                let Some(Expr {
                    kind:
                        ExprKind::WhileLet {
                            pat: wl_pat,
                            scrutinee: wl_scrut,
                            body: wl_body,
                            ..
                        }
                        | ExprKind::IfLet {
                            pat: wl_pat,
                            scrutinee: wl_scrut,
                            then_blk: wl_body,
                            ..
                        },
                    ..
                }) = expr_opt
                else {
                    continue;
                };
                let scrut_base = match &wl_scrut.kind {
                    ExprKind::Unary {
                        op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                        expr: s,
                    } => s.as_ref(),
                    _ => wl_scrut.as_ref(),
                };
                if !is_var_path(scrut_base, name) {
                    continue;
                }
                if let PatKind::TupleStruct {
                    path: wpath,
                    elems: welems,
                    ..
                } = &wl_pat.kind
                    && welems.len() == 1
                    && wpath.last().map(String::as_str) == Some("Ok")
                    && let PatKind::Ident {
                        name: inner_v,
                        subpat: None,
                        ..
                    } = &welems[0].kind
                {
                    let saved_tg = self.hint_target_gid;
                    self.hint_target_gid = ok_inner_gid;
                    let inner_ty = self.infer_local_hint(
                        inner_v,
                        &wl_body.stmts,
                        wl_body.tail.as_deref(),
                        None,
                    );
                    self.hint_target_gid = saved_tg;
                    if let Some(vt) = inner_ty {
                        let pa_tpl = self.sema.generic_types[raw_pa_gid.0 as usize].clone();
                        let mut pa_inf_t = BTreeMap::new();
                        if let Some(GenericParam::Type { name: g0, .. }) = pa_tpl.generics.first() {
                            pa_inf_t.insert(g0.clone(), vt);
                        }
                        if let Ok((_, pa_margs)) = self.finalize_generic_bindings(
                            &pa_tpl.name,
                            &pa_tpl.generics,
                            &pa_inf_t,
                            &BTreeMap::new(),
                            pa_tpl.mod_id,
                            ie.span,
                        ) && let Ok(ht) = self
                            .sema
                            .instantiate_generic_type_mono(raw_pa_gid, pa_margs, ie.span)
                        {
                            hint_ty = Some(ht);
                            break;
                        }
                    }
                }
            }
        }
        // `let parse_result = Punctuated::<_, Comma>::parse_terminated.parse2(...);`
        // followed by `match parse_result { Ok(meta) => { for arg in meta { ... } } }`.
        if hint_ty.is_none()
            && let ExprKind::MethodCall {
                receiver: p2_recv,
                method: p2_m,
                args: p2_args,
                ..
            } = &ie.kind
            && p2_m == "parse2"
            && p2_args.len() == 1
            && let ExprKind::Path {
                segs: p_segs,
                parent_ty_args: p_pta,
                ..
            } = &p2_recv.kind
            && p_segs.len() >= 2
            && p_pta.len() == 2
            && matches!(&p_pta[0], GenericArg::Type(t) if type_expr_has_infer(t))
            && let GenericArg::Type(p_arg1) = &p_pta[1]
            && !type_expr_has_infer(p_arg1)
            && let Ok(punct_ty) = self.sema.resolve_type(p_arg1, self.mod_id, self.self_ty)
            && let Some(p_gid) = self
                .sema
                .resolve_generic_type_path(&p_segs[..p_segs.len() - 1], self.mod_id)
                .map(|g| self.unwrap_generic_type_alias(g))
            && let Some(res_gid) = self.sema.core_result_gid()
        {
            for expr_opt in rem
                .iter()
                .map(|rst| match &rst.kind {
                    StmtKind::Expr { expr, .. } => Some(expr),
                    StmtKind::Let { init: Some(e), .. } => Some(e),
                    _ => None,
                })
                .chain(core::iter::once(block.tail.as_deref()))
            {
                let Some(Expr {
                    kind: ExprKind::Match { scrutinee, arms },
                    ..
                }) = expr_opt
                else {
                    continue;
                };
                if !is_var_path(scrutinee, name) {
                    continue;
                }
                let elem_ty_opt = arms.iter().find_map(|arm| {
                    let PatKind::TupleStruct { path, elems, .. } = &arm.pat.kind else {
                        return None;
                    };
                    if elems.len() != 1 || path.last().map(String::as_str) != Some("Ok") {
                        return None;
                    }
                    let PatKind::Ident {
                        name: meta_v,
                        subpat: None,
                        ..
                    } = &elems[0].kind
                    else {
                        return None;
                    };
                    let saved_tg = self.hint_target_gid.take();
                    let saved_ps = core::mem::replace(&mut self.hint_prefer_slice, true);
                    let raw = self.scan_expr_for_var_hint(meta_v, &arm.body);
                    self.hint_target_gid = saved_tg;
                    self.hint_prefer_slice = saved_ps;
                    raw.and_then(|rt| match self.sema.types.get(rt) {
                        TypeKind::Slice(e) => Some(*e),
                        TypeKind::Ref { inner, .. } => match self.sema.types.get(*inner) {
                            TypeKind::Slice(e) => Some(*e),
                            _ => None,
                        },
                        _ => self.sema.vec_elem_ty(rt),
                    })
                });
                if let Some(et) = elem_ty_opt
                    && let Ok(pt) = self.sema.instantiate_generic_type_mono(
                        p_gid,
                        vec![MonoArg::Type(et), MonoArg::Type(punct_ty)],
                        ie.span,
                    )
                    && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                        res_gid,
                        vec![MonoArg::Type(pt), MonoArg::Type(TY_UNIT)],
                        ie.span,
                    )
                {
                    hint_ty = Some(rt);
                    break;
                }
            }
        }
        // `let matches = matches.downcast_ref().unwrap();` (or `matches.downcast_ref()?;`)
        // followed by `matches.as_slice()` where `downcast_ref<T>(&self) -> Option<AnyVecRef<T, M>>`.
        {
            let (inner_call, unwrapped) = match &ie.kind {
                ExprKind::Try(inner) => (inner.as_ref(), true),
                ExprKind::MethodCall {
                    receiver,
                    method,
                    ty_args,
                    args,
                } if ty_args.is_empty()
                    && ((method == "unwrap" && args.is_empty())
                        || (method == "expect" && args.len() == 1)) =>
                {
                    (receiver.as_ref(), true)
                }
                _ => (ie, false),
            };
            if let ExprKind::MethodCall {
                receiver: dc_recv,
                method: dc_m,
                ty_args: dc_ta,
                args: dc_args,
            } = &inner_call.kind
                && matches!(dc_m.as_str(), "downcast_ref" | "downcast_mut")
                && dc_ta.is_empty()
                && dc_args.is_empty()
                && let Some(raw_rty) = self.quick_infer_expr_ty(dc_recv)
                && let rty = self.sema.types.deref_inner(raw_rty).unwrap_or(raw_rty)
                && let Some((_, imp_subst, fdecl, _, imp_mod, _)) =
                    self.sema.find_generic_impl_method(rty, dc_m)
                && fdecl.generics.len() == 1
                && let GenericParam::Type { name: tp_name, .. } = &fdecl.generics[0]
                && let Some(TypeExpr {
                    kind:
                        TypeExprKind::Path {
                            segs: rsegs,
                            args: rargs,
                        },
                    ..
                }) = &fdecl.ret
                && rsegs.last().map(String::as_str) == Some("Option")
                && rargs.len() == 1
                && let GenericArg::Type(ok_te) = &rargs[0]
            {
                let elem_opt = hint_ty
                    .and_then(|ht| {
                        self.sema.vec_elem_ty(ht).or_else(|| {
                            let inner = self.sema.types.deref_inner(ht).unwrap_or(ht);
                            match self.sema.types.get(inner) {
                                TypeKind::Slice(e) => Some(*e),
                                _ => None,
                            }
                        })
                    })
                    .or_else(|| {
                        let saved_tg = self.hint_target_gid.take();
                        let saved_ps = core::mem::replace(&mut self.hint_prefer_slice, true);
                        let raw = self.scan_stmts_for_var_hint(
                            name,
                            rem,
                            block.tail.as_deref(),
                            expected,
                        );
                        self.hint_target_gid = saved_tg;
                        self.hint_prefer_slice = saved_ps;
                        raw.and_then(|rt| {
                            let inner = self.sema.types.deref_inner(rt).unwrap_or(rt);
                            match self.sema.types.get(inner) {
                                TypeKind::Slice(e) => Some(*e),
                                _ => self.sema.vec_elem_ty(rt),
                            }
                        })
                    });
                if let Some(elem_ty) = elem_opt
                    && !self.sema.types.is_unsized(elem_ty)
                {
                    let mut sub = imp_subst;
                    sub.types.insert(tp_name.clone(), elem_ty);
                    self.sema.push_subst(sub);
                    let resolved_ok = self.sema.resolve_type(ok_te, imp_mod, Some(rty)).ok();
                    self.sema.pop_subst();
                    if let Some(ok_ty) = resolved_ok {
                        if unwrapped {
                            hint_ty = Some(ok_ty);
                        } else if let Some(ogid) = self.sema.core_option_gid()
                            && let Ok(opt_ty) = self.sema.instantiate_generic_type_mono(
                                ogid,
                                vec![MonoArg::Type(ok_ty)],
                                ie.span,
                            )
                        {
                            hint_ty = Some(opt_ty);
                        }
                    }
                }
            }
        }
        // `let list = Punctuated::<_, Token![,]>::parse_terminated(&contents)?;`
        // followed by `paths.extend(list);` or `for item in list { ... }`.
        {
            let (call_expr, is_try) = match &ie.kind {
                ExprKind::Try(inner) => (inner.as_ref(), true),
                _ => (ie, false),
            };
            if let ExprKind::Call {
                callee: p_callee,
                args: p_args,
            } = &call_expr.kind
                && p_args.len() == 1
                && let ExprKind::Path {
                    segs: p_segs,
                    parent_ty_args: p_pta,
                    ..
                } = &p_callee.kind
                && p_segs.len() >= 2
                && matches!(
                    p_segs.last().map(String::as_str),
                    Some("parse_terminated" | "parse_separated_nonempty")
                )
                && p_pta.len() == 2
                && matches!(&p_pta[0], GenericArg::Type(t) if type_expr_has_infer(t))
                && let GenericArg::Type(p_arg1) = &p_pta[1]
                && !type_expr_has_infer(p_arg1)
                && let Ok(punct_ty) = self.sema.resolve_type(p_arg1, self.mod_id, self.self_ty)
                && let Some(p_gid) = self
                    .sema
                    .resolve_generic_type_path(&p_segs[..p_segs.len() - 1], self.mod_id)
                    .map(|g| self.unwrap_generic_type_alias(g))
                && hint_ty.is_none_or(|ht| {
                    let inner = self
                        .sema
                        .mono_type_origin
                        .get(&ht)
                        .and_then(|(g, m)| {
                            (Some(*g) == self.sema.core_result_gid())
                                .then(|| {
                                    m.first().and_then(|a| match a {
                                        MonoArg::Type(t) => Some(*t),
                                        _ => None,
                                    })
                                })
                                .flatten()
                        })
                        .unwrap_or(ht);
                    self.sema
                        .mono_type_origin
                        .get(&inner)
                        .is_none_or(|(og, _)| self.unwrap_generic_type_alias(*og) != p_gid)
                })
            {
                fn find_extend_recv<'a>(var: &str, e: &'a Expr) -> Option<&'a Expr> {
                    match &e.kind {
                        ExprKind::MethodCall {
                            receiver,
                            method,
                            args,
                            ..
                        } => {
                            if method == "extend" && args.len() == 1 && is_var_path(&args[0], var) {
                                return Some(receiver);
                            }
                            find_extend_recv(var, receiver)
                                .or_else(|| args.iter().find_map(|a| find_extend_recv(var, a)))
                        }
                        ExprKind::Block { block: b, .. }
                        | ExprKind::Loop { body: b, .. }
                        | ExprKind::While { body: b, .. }
                        | ExprKind::WhileLet { body: b, .. }
                        | ExprKind::For { body: b, .. } => {
                            find_extend_recv_stmts(var, &b.stmts, b.tail.as_deref())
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
                        } => find_extend_recv_stmts(var, &then_blk.stmts, then_blk.tail.as_deref())
                            .or_else(|| {
                                else_expr
                                    .as_deref()
                                    .and_then(|el| find_extend_recv(var, el))
                            }),
                        ExprKind::Match { arms, .. } => {
                            arms.iter().find_map(|a| find_extend_recv(var, &a.body))
                        }
                        ExprKind::Try(i) | ExprKind::Unary { expr: i, .. } => {
                            find_extend_recv(var, i)
                        }
                        _ => None,
                    }
                }
                fn find_extend_recv_stmts<'a>(
                    var: &str,
                    stmts: &'a [Stmt],
                    tail: Option<&'a Expr>,
                ) -> Option<&'a Expr> {
                    for st in stmts {
                        match &st.kind {
                            StmtKind::Expr { expr, .. } => {
                                if let Some(r) = find_extend_recv(var, expr) {
                                    return Some(r);
                                }
                            }
                            StmtKind::Let {
                                init: Some(init_e), ..
                            } => {
                                if let Some(r) = find_extend_recv(var, init_e) {
                                    return Some(r);
                                }
                            }
                            _ => {}
                        }
                    }
                    tail.and_then(|t| find_extend_recv(var, t))
                }
                let elem_ty_opt = find_extend_recv_stmts(name, rem, block.tail.as_deref())
                    .and_then(|recv| self.quick_infer_expr_ty(recv))
                    .and_then(|rty| {
                        let inner = self.sema.types.deref_inner(rty).unwrap_or(rty);
                        self.sema.vec_elem_ty(inner).or_else(|| {
                            let (gid, margs) = self.sema.mono_type_origin.get(&inner)?;
                            let tn = self.sema.generic_types[gid.0 as usize].name.as_str();
                            if matches!(
                                tn,
                                "HashSet"
                                    | "BTreeSet"
                                    | "IndexSet"
                                    | "VecDeque"
                                    | "SmallVec"
                                    | "Punctuated"
                            ) && let Some(&MonoArg::Type(et)) = margs.first()
                            {
                                Some(et)
                            } else {
                                None
                            }
                        })
                    })
                    .or_else(|| {
                        let saved_tg = self.hint_target_gid.take();
                        let saved_ps = core::mem::replace(&mut self.hint_prefer_slice, true);
                        let raw = self.scan_stmts_for_var_hint(
                            name,
                            rem,
                            block.tail.as_deref(),
                            expected,
                        );
                        self.hint_target_gid = saved_tg;
                        self.hint_prefer_slice = saved_ps;
                        raw.and_then(|rt| match self.sema.types.get(rt) {
                            TypeKind::Slice(e) => Some(*e),
                            TypeKind::Ref { inner, .. } => match self.sema.types.get(*inner) {
                                TypeKind::Slice(e) => Some(*e),
                                _ => None,
                            },
                            _ => self.sema.vec_elem_ty(rt),
                        })
                    });
                if let Some(et) = elem_ty_opt
                    && let Ok(pt) = self.sema.instantiate_generic_type_mono(
                        p_gid,
                        vec![MonoArg::Type(et), MonoArg::Type(punct_ty)],
                        ie.span,
                    )
                {
                    if is_try {
                        hint_ty = Some(pt);
                    } else if let Some(res_gid) = self.sema.core_result_gid()
                        && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                            res_gid,
                            vec![MonoArg::Type(pt), MonoArg::Type(TY_UNIT)],
                            ie.span,
                        )
                    {
                        hint_ty = Some(rt);
                    }
                }
            }
        }
        // `let frame_buffer = ImageBuffer::from_raw(w, h, buf);`
        // followed by `let frame_buffer = frame_buffer.unwrap();`
        // and `for (_, _, pixel) in ... { *pixel = *frame_buffer.get_pixel(...); }`.
        if hint_ty.is_none()
                                        && let ExprKind::Call {
                                            callee: fr_cal,
                                            args: fr_args,
                                        } = &ie.kind
                                        && fr_args.len() == 3
                                        && let ExprKind::Path { segs: fr_segs, .. } = &fr_cal.kind
                                        && fr_segs.len() >= 2
                                        && fr_segs.last().map(String::as_str) == Some("from_raw")
                                        && let Some(ib_gid) = self
                                            .sema
                                            .resolve_generic_type_path(
                                                &fr_segs[..fr_segs.len() - 1],
                                                self.mod_id,
                                            )
                                            .map(|g| self.unwrap_generic_type_alias(g))
                                        && self.sema.generic_types[ib_gid.0 as usize].generics.len()
                                            == 2
                                        && let Some(container_ty) =
                                            self.quick_infer_expr_ty(&fr_args[2])
                                        && let Some(opt_gid) = self.sema.core_option_gid()
                                        && let Some(unwrap_pos) = rem.iter().position(|rst| {
                                            matches!(
                                                &rst.kind,
                                                StmtKind::Let { pat, init: Some(Expr { kind: ExprKind::MethodCall { receiver, method, args, .. }, .. }), .. }
                                                    if ast_util::pat_binds_name(pat, name)
                                                        && is_var_path(receiver, name)
                                                        && matches!(method.as_str(), "unwrap" | "expect")
                                                        && args.len() <= 1
                                            )
                                        })
                                    {
                                            let saved_tg = self.hint_target_gid.replace(ib_gid);
                                            let mut pixel_ty_opt = self.scan_stmts_for_var_hint(
                                                name,
                                                &rem[unwrap_pos + 1..],
                                                block.tail.as_deref(),
                                                None,
                                            );
                                            self.hint_target_gid = saved_tg;
                                            if pixel_ty_opt.is_none()
                                                && let Some(sub_ty) = self
                                                    .sema
                                                    .vec_elem_ty(container_ty)
                                                    .or_else(|| {
                                                        let inner = self
                                                            .sema
                                                            .types
                                                            .deref_inner(container_ty)
                                                            .unwrap_or(container_ty);
                                                        match self.sema.types.get(inner) {
                                                            TypeKind::Slice(e) => Some(*e),
                                                            _ => None,
                                                        }
                                                    })
                                            {
                                                fn find_pixel_ctor_in_expr<'a>(
                                                    e: &'a Expr,
                                                    pvar: &str,
                                                ) -> Option<&'a [String]> {
                                                    match &e.kind {
                                                        ExprKind::Assign { lhs, rhs } => {
                                                            if let ExprKind::Unary {
                                                                op: UnaryOp::Deref,
                                                                expr: inner,
                                                            } = &lhs.kind
                                                                && is_var_path(inner, pvar)
                                                                && let ExprKind::Call {
                                                                    callee,
                                                                    args,
                                                                } = &rhs.kind
                                                                && args.len() == 1
                                                                && matches!(
                                                                    &args[0].kind,
                                                                    ExprKind::Array(es) if !es.is_empty()
                                                                )
                                                                && let ExprKind::Path {
                                                                    segs,
                                                                    parent_ty_args,
                                                                    ty_args,
                                                                } = &callee.kind
                                                                && parent_ty_args.is_empty()
                                                                && ty_args.is_empty()
                                                            {
                                                                return Some(segs.as_slice());
                                                            }
                                                            None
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
                                                        } => find_pixel_ctor_in_stmts(
                                                            &then_blk.stmts,
                                                            then_blk.tail.as_deref(),
                                                            pvar,
                                                        )
                                                        .or_else(|| {
                                                            else_expr.as_deref().and_then(|el| {
                                                                find_pixel_ctor_in_expr(el, pvar)
                                                            })
                                                        }),
                                                        ExprKind::Block { block: b, .. } => {
                                                            find_pixel_ctor_in_stmts(
                                                                &b.stmts,
                                                                b.tail.as_deref(),
                                                                pvar,
                                                            )
                                                        }
                                                        _ => None,
                                                    }
                                                }
                                                fn find_pixel_ctor_in_stmts<'a>(
                                                    stmts: &'a [Stmt],
                                                    tail: Option<&'a Expr>,
                                                    pvar: &str,
                                                ) -> Option<&'a [String]> {
                                                    for st in stmts {
                                                        if let StmtKind::Expr { expr, .. } =
                                                            &st.kind
                                                            && let Some(s) =
                                                                find_pixel_ctor_in_expr(expr, pvar)
                                                        {
                                                            return Some(s);
                                                        }
                                                    }
                                                    tail.and_then(|t| {
                                                        find_pixel_ctor_in_expr(t, pvar)
                                                    })
                                                }
                                                for cand_e in rem[unwrap_pos + 1..]
                                                    .iter()
                                                    .filter_map(|rst| match &rst.kind {
                                                        StmtKind::Expr { expr, .. } => Some(expr),
                                                        _ => None,
                                                    })
                                                    .chain(block.tail.as_deref())
                                                {
                                                    if let ExprKind::For {
                                                        pat: fpat,
                                                        iter: fiter,
                                                        body: fbody,
                                                        ..
                                                    } = &cand_e.kind
                                                        && (ast_util::expr_mentions_ident(
                                                            fiter, name,
                                                        ) || fbody.stmts.iter().any(|s| {
                                                            ast_util::stmt_mentions_ident(s, name)
                                                        }) || fbody.tail.as_deref().is_some_and(
                                                            |t| {
                                                                ast_util::expr_mentions_ident(
                                                                    t, name,
                                                                )
                                                            },
                                                        ))
                                                        && let PatKind::Tuple { elems, .. } =
                                                            &fpat.kind
                                                    {
                                                        for ep in elems {
                                                            if let PatKind::Ident {
                                                                name: pvar,
                                                                subpat: None,
                                                                ..
                                                            } = &ep.kind
                                                                && let Some(psegs) =
                                                                    find_pixel_ctor_in_stmts(
                                                                        &fbody.stmts,
                                                                        fbody.tail.as_deref(),
                                                                        pvar,
                                                                    )
                                                                && let Some(pgid) = self
                                                                    .sema
                                                                    .resolve_generic_type_path(
                                                                        psegs,
                                                                        self.mod_id,
                                                                    )
                                                                    .map(|g| {
                                                                        self.unwrap_generic_type_alias(
                                                                            g,
                                                                        )
                                                                    })
                                                                && self.sema.generic_types
                                                                    [pgid.0 as usize]
                                                                    .generics
                                                                    .len()
                                                                    == 1
                                                                && let Ok(pty) = self
                                                                    .sema
                                                                    .instantiate_generic_type_mono(
                                                                        pgid,
                                                                        vec![MonoArg::Type(sub_ty)],
                                                                        ie.span,
                                                                    )
                                                            {
                                                                pixel_ty_opt = Some(pty);
                                                                break;
                                                            }
                                                        }
                                                    }
                                                    if pixel_ty_opt.is_some() {
                                                        break;
                                                    }
                                                }
                                            }
                                            if let Some(pix_ty) = pixel_ty_opt {
                                                let final_ib = if self
                                                    .sema
                                                    .mono_type_origin
                                                    .get(&pix_ty)
                                                    .is_some_and(|(og, _)| *og == ib_gid)
                                                {
                                                    Some(pix_ty)
                                                } else {
                                                    self.sema
                                                        .instantiate_generic_type_mono(
                                                            ib_gid,
                                                            vec![
                                                                MonoArg::Type(pix_ty),
                                                                MonoArg::Type(container_ty),
                                                            ],
                                                            ie.span,
                                                        )
                                                        .ok()
                                                };
                                                if let Some(ib_ty) = final_ib
                                                    && let Ok(opt_ib) =
                                                        self.sema.instantiate_generic_type_mono(
                                                            opt_gid,
                                                            vec![MonoArg::Type(ib_ty)],
                                                            ie.span,
                                                        )
                                                {
                                                    hint_ty = Some(opt_ib);
                                                }
                                            }
                                    }
        // `let mut map: HashMap<_, _> = iter.map(|p| (p, Vec::new())).collect();`
        // followed by `map.get_mut(...).unwrap().push(elem);`.
        if hint_ty.is_none()
            && let Some(TypeExpr {
                kind:
                    TypeExprKind::Path {
                        segs: pa_segs,
                        args: pa_args,
                    },
                ..
            }) = partial_ann
            && pa_args.len() == 2
            && pa_args
                .iter()
                .all(|ga| matches!(ga, GenericArg::Type(t) if type_expr_has_infer(t)))
            && let Some(pa_gid) = self
                .sema
                .resolve_generic_type_path(pa_segs, self.mod_id)
                .map(|g| self.unwrap_generic_type_alias(g))
            && matches!(
                self.sema.generic_types[pa_gid.0 as usize].name.as_str(),
                "HashMap" | "BTreeMap" | "IndexMap"
            )
            && let ExprKind::MethodCall {
                receiver: col_recv,
                method: col_m,
                args: col_args,
                ..
            } = &ie.kind
            && col_m == "collect"
            && col_args.is_empty()
            && let ExprKind::MethodCall {
                receiver: map_recv,
                method: map_m,
                args: map_args,
                ..
            } = &col_recv.kind
            && map_m == "map"
            && map_args.len() == 1
            && let ExprKind::Closure {
                params: cparams,
                body: cbody,
                ..
            } = &map_args[0].kind
            && cparams.len() == 1
            && let PatKind::Ident {
                name: cname,
                subpat: None,
                ..
            } = &cparams[0].pat.kind
            && let ExprKind::Tuple(tup_es) = &cbody.kind
            && tup_es.len() == 2
            && is_var_path(&tup_es[0], cname)
            && let ExprKind::Call {
                callee: vcal,
                args: vargs,
            } = &tup_es[1].kind
            && vargs.is_empty()
            && let ExprKind::Path {
                segs: vsegs,
                parent_ty_args: vpta,
                ty_args: vta,
            } = &vcal.kind
            && vpta.is_empty()
            && vta.is_empty()
            && vsegs.len() >= 2
            && matches!(vsegs.last().map(String::as_str), Some("new" | "default"))
            && let Some(vgid) = self
                .sema
                .resolve_generic_type_path(&vsegs[..vsegs.len() - 1], self.mod_id)
                .map(|g| self.unwrap_generic_type_alias(g))
            && Some(vgid) == self.sema.core_vec_gid()
            && let Some(map_iter_ty) = self.quick_infer_expr_ty(map_recv)
            && let Some(key_ty) = self
                .sema
                .core_trait_id("iter", "Iterator")
                .and_then(|tid| self.sema.resolve_assoc_type(map_iter_ty, Some(tid), "Item"))
                .or_else(|| {
                    self.sema
                        .core_trait_id("iter", "IntoIterator")
                        .and_then(|tid| {
                            self.sema.resolve_assoc_type(map_iter_ty, Some(tid), "Item")
                        })
                })
        {
            fn find_get_mut_push_arg<'a>(var: &str, e: &'a Expr) -> Option<&'a Expr> {
                match &e.kind {
                    ExprKind::MethodCall {
                        receiver,
                        method,
                        args,
                        ..
                    } => {
                        if method == "push"
                            && args.len() == 1
                            && let ExprKind::MethodCall {
                                receiver: ur,
                                method: um,
                                ..
                            } = &receiver.kind
                            && matches!(um.as_str(), "unwrap" | "expect")
                            && let ExprKind::MethodCall {
                                receiver: gr,
                                method: gm,
                                ..
                            } = &ur.kind
                            && gm == "get_mut"
                            && is_var_path(gr, var)
                        {
                            return Some(&args[0]);
                        }
                        find_get_mut_push_arg(var, receiver)
                            .or_else(|| args.iter().find_map(|a| find_get_mut_push_arg(var, a)))
                    }
                    ExprKind::Block { block: b, .. }
                    | ExprKind::Loop { body: b, .. }
                    | ExprKind::While { body: b, .. }
                    | ExprKind::WhileLet { body: b, .. }
                    | ExprKind::For { body: b, .. } => {
                        find_get_mut_push_stmts(var, &b.stmts, b.tail.as_deref())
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
                    } => find_get_mut_push_stmts(var, &then_blk.stmts, then_blk.tail.as_deref())
                        .or_else(|| {
                            else_expr
                                .as_deref()
                                .and_then(|el| find_get_mut_push_arg(var, el))
                        }),
                    ExprKind::Match { arms, .. } => arms
                        .iter()
                        .find_map(|a| find_get_mut_push_arg(var, &a.body)),
                    ExprKind::Try(i) | ExprKind::Unary { expr: i, .. } => {
                        find_get_mut_push_arg(var, i)
                    }
                    _ => None,
                }
            }
            fn find_get_mut_push_stmts<'a>(
                var: &str,
                stmts: &'a [Stmt],
                tail: Option<&'a Expr>,
            ) -> Option<&'a Expr> {
                for st in stmts {
                    match &st.kind {
                        StmtKind::Expr { expr, .. } => {
                            if let Some(a) = find_get_mut_push_arg(var, expr) {
                                return Some(a);
                            }
                        }
                        StmtKind::Let {
                            init: Some(init_e), ..
                        } => {
                            if let Some(a) = find_get_mut_push_arg(var, init_e) {
                                return Some(a);
                            }
                        }
                        _ => {}
                    }
                }
                tail.and_then(|t| find_get_mut_push_arg(var, t))
            }
            if let Some(push_e) = find_get_mut_push_stmts(name, rem, block.tail.as_deref())
                && let Some(elem_ty) = self.quick_infer_expr_ty(push_e)
                && let Ok(vec_ty) = self.sema.instantiate_generic_type_mono(
                    vgid,
                    vec![MonoArg::Type(elem_ty)],
                    ie.span,
                )
                && let Some(map_margs) = {
                    let tpl_mod = self.sema.generic_types[pa_gid.0 as usize].mod_id;
                    let tpl_gens = self.sema.generic_types[pa_gid.0 as usize].generics.clone();
                    let mut margs = vec![MonoArg::Type(key_ty), MonoArg::Type(vec_ty)];
                    let mut sub = SubstEnv::default();
                    if let Some(GenericParam::Type { name: gn0, .. }) = tpl_gens.first() {
                        sub.types.insert(gn0.clone(), key_ty);
                    }
                    if let Some(GenericParam::Type { name: gn1, .. }) = tpl_gens.get(1) {
                        sub.types.insert(gn1.clone(), vec_ty);
                    }
                    let mut ok_defs = true;
                    for gp in tpl_gens.iter().skip(2) {
                        if let GenericParam::Type {
                            name: gnk,
                            default: Some(def_te),
                            ..
                        } = gp
                        {
                            self.sema.push_subst(sub.clone());
                            let r = self.sema.resolve_type(def_te, tpl_mod, None).ok();
                            self.sema.pop_subst();
                            if let Some(dt) = r {
                                sub.types.insert(gnk.clone(), dt);
                                margs.push(MonoArg::Type(dt));
                            } else {
                                ok_defs = false;
                                break;
                            }
                        } else {
                            ok_defs = false;
                            break;
                        }
                    }
                    ok_defs.then_some(margs)
                }
                && let Ok(map_ty) = self
                    .sema
                    .instantiate_generic_type_mono(pa_gid, map_margs, ie.span)
            {
                hint_ty = Some(map_ty);
            }
        }
        // `let result = foo()?; ...try_fold(result, ...)` returning `Result<T, E>`.
        if hint_ty.is_none()
            && matches!(&ie.kind, ExprKind::Try(_))
            && let Some(Expr {
                kind:
                    ExprKind::MethodCall {
                        method: tm,
                        args: targs,
                        ..
                    },
                ..
            }) = block.tail.as_deref()
            && tm == "try_fold"
            && targs.len() == 2
            && is_var_path(&targs[0], name)
            && let Some(ret_ok) = {
                let rty = expected.unwrap_or(self.ret_ty);
                match self.sema.types.get(rty) {
                    TypeKind::Enum(et) => et
                        .variants
                        .iter()
                        .find(|v| v.name == "Ok" && v.fields.len() == 1)
                        .map(|v| v.fields[0].ty),
                    _ => None,
                }
            }
        {
            hint_ty = Some(ret_ok);
        }
        // `let x = (!input.is_empty()).then(|| input.parse()).transpose();`
        // shadowed by `let (x, ..) = match (x, ..) { .. => (x.ok().flatten(), ..) };`
        // followed by uses of `x` expecting `Option<T>`.
        if hint_ty.is_none()
            && let ExprKind::MethodCall {
                method: m_tr,
                args: a_tr,
                ..
            } = &ie.kind
            && m_tr == "transpose"
            && a_tr.is_empty()
            && let Some(err_ty) = {
                let rty = expected.unwrap_or(self.ret_ty);
                match self.sema.types.get(rty) {
                    TypeKind::Enum(et) => et
                        .variants
                        .iter()
                        .find(|v| v.name == "Err" && v.fields.len() == 1)
                        .map(|v| v.fields[0].ty),
                    _ => None,
                }
            }
        {
            for (si, st) in rem.iter().enumerate() {
                if let StmtKind::Let {
                    pat: sp,
                    init: Some(sinit),
                    ..
                } = &st.kind
                    && ast_util::pat_binds_name(sp, name)
                    && let ExprKind::Match { arms, .. } = &sinit.kind
                    && arms.iter().any(|arm| {
                        fn has_ok_flatten(e: &Expr, v: &str) -> bool {
                            match &e.kind {
                                ExprKind::MethodCall {
                                    receiver,
                                    method,
                                    args,
                                    ..
                                } if method == "flatten"
                                    && args.is_empty()
                                    && matches!(
                                        &receiver.kind,
                                        ExprKind::MethodCall {
                                            receiver: r2,
                                            method: m2,
                                            args: a2,
                                            ..
                                        } if m2 == "ok"
                                            && a2.is_empty()
                                            && is_var_path(r2, v)
                                    ) =>
                                {
                                    true
                                }
                                ExprKind::Tuple(es) => es.iter().any(|x| has_ok_flatten(x, v)),
                                _ => false,
                            }
                        }
                        has_ok_flatten(&arm.body, name)
                    })
                    && let Some(post_ty) = self.scan_stmts_for_var_hint(
                        name,
                        &rem[si + 1..],
                        block.tail.as_deref(),
                        expected,
                    )
                    && let Some(res_gid) = self.sema.core_result_gid()
                    && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                        res_gid,
                        vec![MonoArg::Type(post_ty), MonoArg::Type(err_ty)],
                        ie.span,
                    )
                {
                    hint_ty = Some(rt);
                    break;
                }
            }
        }
        // `let f = generic_fn; ... f(a0, a1, ...)`: infer generic args
        // from a later call to `f` and synthesize an expected `FnPtr`.
        if hint_ty.is_none()
            && let ExprKind::Path {
                segs: fsegs,
                parent_ty_args: fpta,
                ty_args: fta,
            } = &ie.kind
            && fpta.is_empty()
            && fta.is_empty()
            && let Some(gfid) = self.sema.resolve_generic_fn_path(fsegs, self.mod_id)
        {
            let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
            fn find_call_to_var<'a>(var: &str, arity: usize, e: &'a Expr) -> Option<&'a [Expr]> {
                match &e.kind {
                    ExprKind::Call { callee, args } => {
                        if is_var_path(callee, var) && args.len() == arity {
                            return Some(args.as_slice());
                        }
                        find_call_to_var(var, arity, callee)
                            .or_else(|| args.iter().find_map(|a| find_call_to_var(var, arity, a)))
                    }
                    ExprKind::MethodCall { receiver, args, .. } => {
                        find_call_to_var(var, arity, receiver)
                            .or_else(|| args.iter().find_map(|a| find_call_to_var(var, arity, a)))
                    }
                    ExprKind::Closure { body, .. } => find_call_to_var(var, arity, body),
                    ExprKind::Block { block: b, .. }
                    | ExprKind::Loop { body: b, .. }
                    | ExprKind::While { body: b, .. }
                    | ExprKind::WhileLet { body: b, .. }
                    | ExprKind::For { body: b, .. } => {
                        find_call_in_stmts(var, arity, &b.stmts, b.tail.as_deref())
                    }
                    ExprKind::If {
                        cond,
                        then_blk,
                        else_expr,
                    } => find_call_to_var(var, arity, cond)
                        .or_else(|| {
                            find_call_in_stmts(
                                var,
                                arity,
                                &then_blk.stmts,
                                then_blk.tail.as_deref(),
                            )
                        })
                        .or_else(|| {
                            else_expr
                                .as_deref()
                                .and_then(|el| find_call_to_var(var, arity, el))
                        }),
                    ExprKind::Match {
                        scrutinee, arms, ..
                    } => find_call_to_var(var, arity, scrutinee).or_else(|| {
                        arms.iter()
                            .find_map(|a| find_call_to_var(var, arity, &a.body))
                    }),
                    ExprKind::Tuple(es) | ExprKind::Array(es) => {
                        es.iter().find_map(|x| find_call_to_var(var, arity, x))
                    }
                    ExprKind::Try(i)
                    | ExprKind::Unary { expr: i, .. }
                    | ExprKind::Cast { expr: i, .. } => find_call_to_var(var, arity, i),
                    _ => None,
                }
            }
            fn find_call_in_stmts<'a>(
                var: &str,
                arity: usize,
                stmts: &'a [Stmt],
                tail: Option<&'a Expr>,
            ) -> Option<&'a [Expr]> {
                for st in stmts {
                    match &st.kind {
                        StmtKind::Expr { expr, .. } => {
                            if let Some(a) = find_call_to_var(var, arity, expr) {
                                return Some(a);
                            }
                        }
                        StmtKind::Let {
                            init: Some(init_e), ..
                        } => {
                            if let Some(a) = find_call_to_var(var, arity, init_e) {
                                return Some(a);
                            }
                        }
                        _ => {}
                    }
                }
                tail.and_then(|t| find_call_to_var(var, arity, t))
            }
            if let Some(cargs) =
                find_call_in_stmts(name, tpl.decl.params.len(), rem, block.tail.as_deref())
            {
                let mut inf_t = BTreeMap::new();
                let mut inf_c = BTreeMap::new();
                for (p, a) in tpl.decl.params.iter().zip(cargs.iter()) {
                    if let FnParam::Typed { ty: pte, .. } = p
                        && let Some(aty) = self.quick_infer_expr_ty(a)
                    {
                        self.sema.unify_type_expr(
                            pte,
                            aty,
                            &tpl.decl.generics,
                            &mut inf_t,
                            &mut inf_c,
                            tpl.mod_id,
                            None,
                        );
                    }
                }
                let mut fn_params = Vec::with_capacity(tpl.decl.params.len());
                let mut ok = true;
                for p in &tpl.decl.params {
                    if let FnParam::Typed { ty: pte, .. } = p
                        && let Some(pt) =
                            self.try_resolve_under(pte, tpl.mod_id, None, None, &inf_t, &inf_c)
                    {
                        fn_params.push(pt);
                    } else {
                        ok = false;
                        break;
                    }
                }
                if ok {
                    let fn_ret = match &tpl.decl.ret {
                        Some(rte) => self
                            .try_resolve_under(rte, tpl.mod_id, None, None, &inf_t, &inf_c)
                            .unwrap_or(TY_UNIT),
                        None => TY_UNIT,
                    };
                    hint_ty = Some(self.sema.types.intern_fn_ptr(FnPtrType {
                        params: fn_params,
                        ret: fn_ret,
                        is_c_abi: false,
                        is_variadic: false,
                    }));
                }
            }
        }
        if hint_ty.is_none()
            && let ExprKind::StructLit {
                path: sl_path,
                ty_args: sl_targs,
                ..
            } = &ie.kind
            && sl_targs.is_empty()
            && let Some(sl_gid) = self.sema.resolve_generic_type_path(sl_path, self.mod_id)
            && let Some(ret_ok) = {
                let rty = expected.unwrap_or(self.ret_ty);
                match self.sema.types.get(rty) {
                    TypeKind::Enum(et) => et
                        .variants
                        .iter()
                        .find(|v| v.name == "Ok" && v.fields.len() == 1)
                        .map(|v| v.fields[0].ty),
                    _ => None,
                }
            }
            && block.tail.as_deref().is_some_and(|t| {
                matches!(
                    &t.kind,
                    ExprKind::MethodCall { args, .. }
                        if args.iter().any(|a| is_var_path(a, name))
                )
            })
        {
            // Infer local `serde` Visitor structs like
            // `let visitor = VecVisitor { marker: PhantomData }; deserializer.deserialize_seq(visitor)`
            // by unifying `impl<T> Visitor for VecVisitor<T> { type Value = Vec<T>; }`
            // against the enclosing `Result<Vec<Concrete>, E>` Ok type.
            let sl_name = self.sema.generic_types[sl_gid.0 as usize].name.clone();
            let n_ti = self.sema.trait_impls.len();
            for ti in 0..n_ti {
                let imp = &self.sema.trait_impls[ti];
                let TypeExprKind::Path {
                    segs: tsegs,
                    args: targs,
                } = &imp.block.target.kind
                else {
                    continue;
                };
                if tsegs.last().map(String::as_str) != Some(sl_name.as_str()) || targs.is_empty() {
                    continue;
                }
                let Some(val_te) = imp.block.items.iter().find_map(|it| match &it.kind {
                    ItemKind::TypeAlias { name: an, ty, .. } if an == "Value" => Some(ty.clone()),
                    _ => None,
                }) else {
                    continue;
                };
                let imp_mod = imp.mod_id;
                let imp_gens = imp.block.generics.clone();
                let imp_target = imp.block.target.clone();
                let mut inf_t = BTreeMap::new();
                let mut inf_c = BTreeMap::new();
                self.sema.unify_type_expr(
                    &val_te, ret_ok, &imp_gens, &mut inf_t, &mut inf_c, imp_mod, None,
                );
                if let Some(inst) =
                    self.try_resolve_under(&imp_target, imp_mod, None, None, &inf_t, &inf_c)
                {
                    hint_ty = Some(inst);
                    break;
                }
            }
        }
        if hint_ty.is_none() {
            iter_item_hint =
                self.infer_iter_item_hint_from_uses(name, rem, block.tail.as_deref(), expected);
            if let Some(ih) = iter_item_hint
                && let ExprKind::MethodCall { args: margs, .. } = &ie.kind
                && let Some(Expr {
                    kind: ExprKind::Closure { body: cbody, .. },
                    ..
                }) = margs.last()
            {
                let mut ctail = cbody.as_ref();
                while let ExprKind::Block { block: cb, .. } = &ctail.kind {
                    if let Some(t) = cb.tail.as_deref() {
                        ctail = t;
                    } else {
                        break;
                    }
                }
                if let ExprKind::MethodCall {
                    method: cm,
                    ty_args: cta,
                    args: ca,
                    ..
                } = &ctail.kind
                    && cm == "collect"
                    && ca.is_empty()
                    && cta.len() == 1
                    && let GenericArg::Type(TypeExpr {
                        kind:
                            TypeExprKind::Path {
                                segs: csegs,
                                args: cpa,
                            },
                        ..
                    }) = &cta[0]
                    && cpa.len() == 1
                    && matches!(
                        &cpa[0],
                        GenericArg::Type(t) if type_expr_has_infer(t)
                    )
                    && let Some(cgid) = self.sema.resolve_generic_type_path(csegs, self.mod_id)
                    && self.sema.generic_types[cgid.0 as usize].generics.len() == 1
                    && let Ok(cty) = self.sema.instantiate_generic_type_mono(
                        cgid,
                        vec![MonoArg::Type(ih)],
                        ie.span,
                    )
                {
                    hint_ty = Some(cty);
                }
            }
            if let Some(ih) = iter_item_hint
                && hint_ty.is_none()
                && !self.sema.types.is_unsized(ih)
                && matches!(
                    &ie.kind,
                    ExprKind::MethodCall { method: cm, args: ca, .. }
                        if cm == "collect" && ca.is_empty()
                )
                && let Some(pt) = partial_ann
                && let TypeExprKind::Path {
                    segs: psegs,
                    args: pa,
                } = &pt.kind
                && pa.len() == 1
                && matches!(
                    &pa[0],
                    GenericArg::Type(t) if type_expr_has_infer(t)
                )
                && let Some(raw_cgid) = self.sema.resolve_generic_type_path(psegs, self.mod_id)
                && let cgid = self.unwrap_generic_type_alias(raw_cgid)
                && self.sema.generic_types[cgid.0 as usize]
                    .generics
                    .iter()
                    .filter(|g| matches!(g, GenericParam::Type { default: None, .. }))
                    .count()
                    == 1
                && let Ok(cty) = self.sema.instantiate_generic_type_mono(
                    raw_cgid,
                    vec![MonoArg::Type(ih)],
                    ie.span,
                )
            {
                hint_ty = Some(cty);
            }
        }
        if hint_ty.is_none() {
            // `let term = if ... { recv.map_bound(|ty| ty.into()) } else { ... };
            //  let instantiated = term.instantiate(tcx, args); ...`:
            // infer `term`'s concrete generic type from `instantiated`'s use.
            fn extract_map_bound_recv(e: &Expr) -> Option<&Expr> {
                match &e.kind {
                    ExprKind::MethodCall {
                        receiver,
                        method,
                        args,
                        ..
                    } if matches!(method.as_str(), "map_bound" | "map_bound_ref")
                        && args.len() == 1 =>
                    {
                        Some(receiver.as_ref())
                    }
                    ExprKind::Block { block, .. } => {
                        block.tail.as_deref().and_then(extract_map_bound_recv)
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
                    } => then_blk
                        .tail
                        .as_deref()
                        .and_then(extract_map_bound_recv)
                        .or_else(|| else_expr.as_deref().and_then(extract_map_bound_recv)),
                    ExprKind::Match { arms, .. } => {
                        arms.iter().find_map(|a| extract_map_bound_recv(&a.body))
                    }
                    _ => None,
                }
            }
            if let Some(mb_recv) = extract_map_bound_recv(ie)
                && let Some(rty) = self.quick_infer_expr_ty(mb_recv)
                && let Some((eb_gid, _)) = self.sema.mono_type_origin.get(&rty).cloned()
            {
                let eb_gid = self.unwrap_generic_type_alias(eb_gid);
                for (ri, rst) in rem.iter().enumerate() {
                    if let StmtKind::Let {
                        pat: rpat,
                        init:
                            Some(Expr {
                                kind:
                                    ExprKind::MethodCall {
                                        receiver: rrecv,
                                        method: rmeth,
                                        ..
                                    },
                                ..
                            }),
                        ..
                    } = &rst.kind
                        && is_var_path(rrecv, name)
                        && let PatKind::Ident {
                            name: out_var,
                            subpat: None,
                            ..
                        } = &rpat.kind
                        && let Some(out_ty) = self.infer_local_hint(
                            out_var,
                            &rem[ri + 1..],
                            block.tail.as_deref(),
                            expected,
                        )
                    {
                        self.sema.sync_generic_impl_index();
                        let cand_gis = self
                            .sema
                            .generic_impls_by_gid
                            .get(&eb_gid)
                            .cloned()
                            .unwrap_or_default();
                        for idx in cand_gis {
                            let imp_block = self.sema.generic_impls[idx].block.clone();
                            let imp_mod = self.sema.generic_impls[idx].mod_id;
                            for it in &imp_block.items {
                                if let ItemKind::Fn(f) = &it.kind
                                    && f.name == *rmeth
                                    && let Some(ret_te) = &f.ret
                                {
                                    let mut inf_t = BTreeMap::new();
                                    let mut inf_c = BTreeMap::new();
                                    self.sema.unify_type_expr(
                                        ret_te,
                                        out_ty,
                                        &imp_block.generics,
                                        &mut inf_t,
                                        &mut inf_c,
                                        imp_mod,
                                        None,
                                    );
                                    if let Some(target_ty) = self.try_resolve_under(
                                        &imp_block.target,
                                        imp_mod,
                                        None,
                                        None,
                                        &inf_t,
                                        &inf_c,
                                    ) && self
                                        .sema
                                        .mono_type_origin
                                        .get(&target_ty)
                                        .is_some_and(|(og, _)| *og == eb_gid)
                                    {
                                        hint_ty = Some(target_ty);
                                        break;
                                    }
                                }
                            }
                            if hint_ty.is_some() {
                                break;
                            }
                        }
                    }
                    if hint_ty.is_some() {
                        break;
                    }
                }
            }
        }
        if hint_ty.is_none()
            && let Some(tt) =
                self.infer_then_generic_tuple_hint(name, ie, rem, block.tail.as_deref())
        {
            hint_ty = Some(tt);
        }

        (hint_ty, iter_item_hint)
    }
}
