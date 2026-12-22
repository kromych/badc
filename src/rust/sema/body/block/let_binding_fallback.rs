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
        if hint_ty.is_none()
            && let Some(inferred) = crate::rust::sema::infer_cx::solve_expr::solve_local_binding_ty(
                self,
                name,
                ie,
                rem,
                block.tail.as_deref(),
                expected,
            )
        {
            hint_ty = Some(inferred);
        }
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
                        ExprKind::Path { segs, args: __pa }
                            if segs.len() >= 2 && __pa.parent_ty_args().len() == 2 =>
                        {
                            let parent_ty_args = __pa.parent_ty_args();
                            Some((&segs[..segs.len() - 1], parent_ty_args))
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
                    && matches!(gs[0], GenericParam::Type(_))
                    && matches!(gs[1], GenericParam::Const(_))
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
                args: __pa,
            } = &callee.kind
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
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
                    StmtKind::Let(__ls) if let LetStmt { init: Some(e), .. } = __ls.as_ref() => {
                        Some(e)
                    }
                    _ => None,
                };
                let Some(e_r) = expr_opt else {
                    continue;
                };
                if let ExprKind::MethodCall(__mc) = &e_r.kind
                    && let MethodCallExpr {
                        receiver: mrecv,
                        method: mm,
                        args: margs,
                        ..
                    } = __mc.as_ref()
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
                    ExprKind::MethodCall(__mc)
                        if let MethodCallExpr {
                            receiver,
                            method,
                            args,
                            ..
                        } = __mc.as_ref()
                            && args.is_empty()
                            && matches!(method.as_str(), "ok" | "unwrap" | "expect") =>
                    {
                        cur = receiver.as_ref();
                    }
                    _ => break,
                }
            }
            !matches!(
                &cur.kind,
                ExprKind::Call { args, .. } if !args.is_empty()
            ) && !matches!(
                &cur.kind,
                ExprKind::MethodCall(mc) if !mc.args.is_empty()
            ) && !matches!(
                &cur.kind,
                ExprKind::MethodCall(__mc)
                    if { let MethodCallExpr { method, args, .. } = __mc.as_ref(); method == "collect" && args.is_empty() })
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
                    StmtKind::Let(__ls) if let LetStmt { init: Some(e), .. } = __ls.as_ref() => {
                        Some(e)
                    }
                    _ => None,
                };
                let (wl_pat, wl_scrut, wl_body) = match expr_opt.map(|e| &e.kind) {
                    Some(ExprKind::WhileLet(wl)) => (&wl.pat, &wl.scrutinee, &wl.body),
                    Some(ExprKind::IfLet(il)) => (&il.pat, &il.scrutinee, &il.then_blk),
                    _ => continue,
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
                if let PatKind::TupleStruct(__ts) = &wl_pat.kind
                    && let TupleStructPat {
                        path: wpath,
                        elems: welems,
                        ..
                    } = __ts.as_ref()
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
                        if let Some(GenericParam::Type(__tp)) = pa_tpl.generics.first()
                            && let TypeGenericParam { name: g0, .. } = __tp.as_ref()
                        {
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
            && let ExprKind::MethodCall(__mc) = &ie.kind
            && let MethodCallExpr {
                receiver: p2_recv,
                method: p2_m,
                args: p2_args,
                ..
            } = __mc.as_ref()
            && p2_m == "parse2"
            && p2_args.len() == 1
            && let ExprKind::Path {
                segs: p_segs,
                args: __pa,
            } = &p2_recv.kind
            && p_segs.len() >= 2
            && __pa.parent_ty_args().len() == 2
            && matches!(&__pa.parent_ty_args()[0], GenericArg::Type(t) if type_expr_has_infer(t))
            && let GenericArg::Type(p_arg1) = &__pa.parent_ty_args()[1]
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
                    StmtKind::Let(__ls) if let LetStmt { init: Some(e), .. } = __ls.as_ref() => {
                        Some(e)
                    }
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
                    let PatKind::TupleStruct(__ts) = &arm.pat.kind else {
                        return None;
                    };
                    let TupleStructPat { path, elems, .. } = __ts.as_ref();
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
                ExprKind::MethodCall(__mc6)
                    if let MethodCallExpr {
                        receiver,
                        method,
                        ty_args,
                        args,
                    } = __mc6.as_ref()
                        && ty_args.is_empty()
                        && ((method == "unwrap" && args.is_empty())
                            || (method == "expect" && args.len() == 1)) =>
                {
                    (receiver.as_ref(), true)
                }
                _ => (ie, false),
            };
            if let ExprKind::MethodCall(__mc) = &inner_call.kind
                && let MethodCallExpr {
                    receiver: dc_recv,
                    method: dc_m,
                    ty_args: dc_ta,
                    args: dc_args,
                } = __mc.as_ref()
                && matches!(dc_m.as_str(), "downcast_ref" | "downcast_mut")
                && dc_ta.is_empty()
                && dc_args.is_empty()
                && let Some(raw_rty) = self.quick_infer_expr_ty(dc_recv)
                && let rty = self.sema.types.deref_inner(raw_rty).unwrap_or(raw_rty)
                && let Some((_, imp_subst, fdecl, _, imp_mod, _)) =
                    self.sema.find_generic_impl_method(rty, dc_m)
                && fdecl.generics.len() == 1
                && let GenericParam::Type(__tp) = &fdecl.generics[0]
                && let TypeGenericParam { name: tp_name, .. } = __tp.as_ref()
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
                    args: __pa,
                } = &p_callee.kind
                && p_segs.len() >= 2
                && matches!(
                    p_segs.last().map(String::as_str),
                    Some("parse_terminated" | "parse_separated_nonempty")
                )
                && __pa.parent_ty_args().len() == 2
                && matches!(&__pa.parent_ty_args()[0], GenericArg::Type(t) if type_expr_has_infer(t))
                && let GenericArg::Type(p_arg1) = &__pa.parent_ty_args()[1]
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
                        ExprKind::MethodCall(__mc) => {
                            let MethodCallExpr {
                                receiver,
                                method,
                                args,
                                ..
                            } = __mc.as_ref();
                            if method == "extend" && args.len() == 1 && is_var_path(&args[0], var) {
                                return Some(receiver);
                            }
                            find_extend_recv(var, receiver)
                                .or_else(|| args.iter().find_map(|a| find_extend_recv(var, a)))
                        }
                        ExprKind::Block { block: b, .. } | ExprKind::Loop { body: b, .. } => {
                            find_extend_recv_stmts(var, &b.stmts, b.tail.as_deref())
                        }
                        ExprKind::While(__wh) => {
                            let WhileExpr { body: b, .. } = __wh.as_ref();
                            find_extend_recv_stmts(var, &b.stmts, b.tail.as_deref())
                        }
                        ExprKind::WhileLet(__wl) => {
                            let WhileLetExpr { body: b, .. } = __wl.as_ref();
                            find_extend_recv_stmts(var, &b.stmts, b.tail.as_deref())
                        }
                        ExprKind::For(__fe) => {
                            let ForExpr { body: b, .. } = __fe.as_ref();
                            find_extend_recv_stmts(var, &b.stmts, b.tail.as_deref())
                        }
                        ExprKind::If {
                            then_blk,
                            else_expr,
                            ..
                        } => find_extend_recv_stmts(var, &then_blk.stmts, then_blk.tail.as_deref())
                            .or_else(|| {
                                else_expr
                                    .as_deref()
                                    .and_then(|el| find_extend_recv(var, el))
                            }),
                        ExprKind::IfLet(__il) => {
                            let IfLetExpr {
                                then_blk,
                                else_expr,
                                ..
                            } = __il.as_ref();
                            find_extend_recv_stmts(var, &then_blk.stmts, then_blk.tail.as_deref())
                                .or_else(|| {
                                    else_expr
                                        .as_deref()
                                        .and_then(|el| find_extend_recv(var, el))
                                })
                        }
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
                            StmtKind::Let(__ls)
                                if let LetStmt {
                                    init: Some(init_e), ..
                                } = __ls.as_ref() =>
                            {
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
                                                StmtKind::Let(__ls)
                                                    if matches!(__ls.as_ref(), LetStmt { pat, init: Some(Expr { kind: ExprKind::MethodCall(__mc), .. }), .. } if { let MethodCallExpr { receiver, method, args, .. } = __mc.as_ref(); ast_util::pat_binds_name(pat, name)
                                                        && is_var_path(receiver, name)
                                                        && matches!(method.as_str(), "unwrap" | "expect")
                                                        && args.len() <= 1 }))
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
                                                                && let ExprKind::Path { segs, args: __pa } = &callee.kind
                                                                && __pa.parent_ty_args().is_empty()
                                                                && __pa.ty_args().is_empty()
                                                            {
                                                                return Some(segs.as_slice());
                                                            }
                                                            None
                                                        }
                                                        ExprKind::If {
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
                                                        ExprKind::IfLet(__il) => { let IfLetExpr {
                                                            then_blk,
                                                            else_expr,
                                                            ..
                                                        } = __il.as_ref(); find_pixel_ctor_in_stmts(
                                                            &then_blk.stmts,
                                                            then_blk.tail.as_deref(),
                                                            pvar,
                                                        )
                                                        .or_else(|| {
                                                            else_expr.as_deref().and_then(|el| {
                                                                find_pixel_ctor_in_expr(el, pvar)
                                                            })
                                                        }) },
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
                                                    if let ExprKind::For(__fe) = &cand_e.kind && let ForExpr {
                                                        pat: fpat,
                                                        iter: fiter,
                                                        body: fbody,
                                                        ..
                                                    } = __fe.as_ref()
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
            && let ExprKind::MethodCall(__mc) = &ie.kind
            && let MethodCallExpr {
                receiver: col_recv,
                method: col_m,
                args: col_args,
                ..
            } = __mc.as_ref()
            && col_m == "collect"
            && col_args.is_empty()
            && let ExprKind::MethodCall(__mc) = &col_recv.kind
            && let MethodCallExpr {
                receiver: map_recv,
                method: map_m,
                args: map_args,
                ..
            } = __mc.as_ref()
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
                args: __pa,
            } = &vcal.kind
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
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
                    ExprKind::MethodCall(__mc) => {
                        let MethodCallExpr {
                            receiver,
                            method,
                            args,
                            ..
                        } = __mc.as_ref();
                        if method == "push"
                            && args.len() == 1
                            && let ExprKind::MethodCall(__mc) = &receiver.kind
                            && let MethodCallExpr {
                                receiver: ur,
                                method: um,
                                ..
                            } = __mc.as_ref()
                            && matches!(um.as_str(), "unwrap" | "expect")
                            && let ExprKind::MethodCall(__mc) = &ur.kind
                            && let MethodCallExpr {
                                receiver: gr,
                                method: gm,
                                ..
                            } = __mc.as_ref()
                            && gm == "get_mut"
                            && is_var_path(gr, var)
                        {
                            return Some(&args[0]);
                        }
                        find_get_mut_push_arg(var, receiver)
                            .or_else(|| args.iter().find_map(|a| find_get_mut_push_arg(var, a)))
                    }
                    ExprKind::Block { block: b, .. } | ExprKind::Loop { body: b, .. } => {
                        find_get_mut_push_stmts(var, &b.stmts, b.tail.as_deref())
                    }
                    ExprKind::While(__wh) => {
                        let WhileExpr { body: b, .. } = __wh.as_ref();
                        find_get_mut_push_stmts(var, &b.stmts, b.tail.as_deref())
                    }
                    ExprKind::WhileLet(__wl) => {
                        let WhileLetExpr { body: b, .. } = __wl.as_ref();
                        find_get_mut_push_stmts(var, &b.stmts, b.tail.as_deref())
                    }
                    ExprKind::For(__fe) => {
                        let ForExpr { body: b, .. } = __fe.as_ref();
                        find_get_mut_push_stmts(var, &b.stmts, b.tail.as_deref())
                    }
                    ExprKind::If {
                        then_blk,
                        else_expr,
                        ..
                    } => find_get_mut_push_stmts(var, &then_blk.stmts, then_blk.tail.as_deref())
                        .or_else(|| {
                            else_expr
                                .as_deref()
                                .and_then(|el| find_get_mut_push_arg(var, el))
                        }),
                    ExprKind::IfLet(__il) => {
                        let IfLetExpr {
                            then_blk,
                            else_expr,
                            ..
                        } = __il.as_ref();
                        find_get_mut_push_stmts(var, &then_blk.stmts, then_blk.tail.as_deref())
                            .or_else(|| {
                                else_expr
                                    .as_deref()
                                    .and_then(|el| find_get_mut_push_arg(var, el))
                            })
                    }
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
                        StmtKind::Let(__ls)
                            if let LetStmt {
                                init: Some(init_e), ..
                            } = __ls.as_ref() =>
                        {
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
                    if let Some(GenericParam::Type(__tp)) = tpl_gens.first()
                        && let TypeGenericParam { name: gn0, .. } = __tp.as_ref()
                    {
                        sub.types.insert(gn0.clone(), key_ty);
                    }
                    if let Some(GenericParam::Type(__tp)) = tpl_gens.get(1)
                        && let TypeGenericParam { name: gn1, .. } = __tp.as_ref()
                    {
                        sub.types.insert(gn1.clone(), vec_ty);
                    }
                    let mut ok_defs = true;
                    for gp in tpl_gens.iter().skip(2) {
                        if let GenericParam::Type(__tp) = gp
                            && let TypeGenericParam {
                                name: gnk,
                                default: Some(def_te),
                                ..
                            } = __tp.as_ref()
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
                kind: ExprKind::MethodCall(__mc),
                ..
            }) = block.tail.as_deref()
            && let MethodCallExpr {
                method: tm,
                args: targs,
                ..
            } = __mc.as_ref()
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
            && let ExprKind::MethodCall(__mc) = &ie.kind
            && let MethodCallExpr {
                method: m_tr,
                args: a_tr,
                ..
            } = __mc.as_ref()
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
                if let StmtKind::Let(__ls) = &st.kind
                    && let LetStmt {
                        pat: sp,
                        init: Some(sinit),
                        ..
                    } = __ls.as_ref()
                    && ast_util::pat_binds_name(sp, name)
                    && let ExprKind::Match { arms, .. } = &sinit.kind
                    && arms.iter().any(|arm| {
                        fn has_ok_flatten(e: &Expr, v: &str) -> bool {
                            match &e.kind {
                                ExprKind::MethodCall(__mc)
                                    if let MethodCallExpr {
                                        receiver,
                                        method,
                                        args,
                                        ..
                                    } = __mc.as_ref()
                                        && method == "flatten"
                                        && args.is_empty()
                                        && matches!(
                                        &receiver.kind,
                                        ExprKind::MethodCall(__mc) if { let MethodCallExpr {
                                            receiver: r2,
                                            method: m2,
                                            args: a2,
                                            ..
                                        } = __mc.as_ref(); m2 == "ok"
                                            && a2.is_empty()
                                            && is_var_path(r2, v) }) =>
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
                args: __pa,
            } = &ie.kind
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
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
                    ExprKind::MethodCall(__mc) => {
                        let MethodCallExpr { receiver, args, .. } = __mc.as_ref();
                        find_call_to_var(var, arity, receiver)
                            .or_else(|| args.iter().find_map(|a| find_call_to_var(var, arity, a)))
                    }
                    ExprKind::Closure { body, .. } => find_call_to_var(var, arity, body),
                    ExprKind::Block { block: b, .. } | ExprKind::Loop { body: b, .. } => {
                        find_call_in_stmts(var, arity, &b.stmts, b.tail.as_deref())
                    }
                    ExprKind::While(__wh) => {
                        let WhileExpr { body: b, .. } = __wh.as_ref();
                        find_call_in_stmts(var, arity, &b.stmts, b.tail.as_deref())
                    }
                    ExprKind::WhileLet(__wl) => {
                        let WhileLetExpr { body: b, .. } = __wl.as_ref();
                        find_call_in_stmts(var, arity, &b.stmts, b.tail.as_deref())
                    }
                    ExprKind::For(__fe) => {
                        let ForExpr { body: b, .. } = __fe.as_ref();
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
                        StmtKind::Let(__ls)
                            if let LetStmt {
                                init: Some(init_e), ..
                            } = __ls.as_ref() =>
                        {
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
            && let ExprKind::StructLit(__sl) = &ie.kind && let StructLitExpr {
                path: sl_path,
                ty_args: sl_targs,
                ..
            } = __sl.as_ref()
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
                    ExprKind::MethodCall(__mc)
                        if { let MethodCallExpr { args, .. } = __mc.as_ref(); args.iter().any(|a| is_var_path(a, name)) })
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
                    ItemKind::TypeAlias(__ta) if let TypeAliasDecl { name: an, ty, .. } = __ta.as_ref() && an == "Value" => Some(ty.clone()),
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
                && let ExprKind::MethodCall(__mc) = &ie.kind
                && let MethodCallExpr { args: margs, .. } = __mc.as_ref()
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
                if let ExprKind::MethodCall(__mc) = &ctail.kind
                    && let MethodCallExpr {
                        method: cm,
                        ty_args: cta,
                        args: ca,
                        ..
                    } = __mc.as_ref()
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
                    ExprKind::MethodCall(__mc)
                        if { let MethodCallExpr { method: cm, args: ca, .. } = __mc.as_ref(); cm == "collect" && ca.is_empty() })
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
                    .filter(|g| matches!(g, GenericParam::Type(__tp) if matches!(__tp.as_ref(), TypeGenericParam { default: None, .. })))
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
                    ExprKind::MethodCall(__mc)
                        if let MethodCallExpr {
                            receiver,
                            method,
                            args,
                            ..
                        } = __mc.as_ref()
                            && matches!(method.as_str(), "map_bound" | "map_bound_ref")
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
                    } => then_blk
                        .tail
                        .as_deref()
                        .and_then(extract_map_bound_recv)
                        .or_else(|| else_expr.as_deref().and_then(extract_map_bound_recv)),
                    ExprKind::IfLet(__il) => {
                        let IfLetExpr {
                            then_blk,
                            else_expr,
                            ..
                        } = __il.as_ref();
                        then_blk
                            .tail
                            .as_deref()
                            .and_then(extract_map_bound_recv)
                            .or_else(|| else_expr.as_deref().and_then(extract_map_bound_recv))
                    }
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
                    if let StmtKind::Let(__ls) = &rst.kind
                        && let LetStmt {
                            pat: rpat,
                            init:
                                Some(Expr {
                                    kind: ExprKind::MethodCall(__mc),
                                    ..
                                }),
                            ..
                        } = __ls.as_ref()
                        && let MethodCallExpr {
                            receiver: rrecv,
                            method: rmeth,
                            ..
                        } = __mc.as_ref()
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
        // `let mut domain_accents = std::array::from_fn(|slot| ...);` where an earlier
        // indexing use returned `&[T]` instead of the downstream `[T; N]` array type.
        if !hint_ty.is_some_and(|t| matches!(self.sema.types.get(t), TypeKind::Array { .. }))
            && let ExprKind::Call { callee, args } = &ie.kind
            && args.len() == 1
            && matches!(
                &callee.kind,
                ExprKind::Path { segs, args: __pa }
                    if __pa.parent_ty_args().is_empty()
                        && __pa.ty_args().is_empty()
                        && segs.last().map(String::as_str) == Some("from_fn")
            )
        {
            fn find_array_struct_field_hint(
                this: &mut BodyChecker<'_>,
                var: &str,
                e: &Expr,
            ) -> Option<TypeId> {
                match &e.kind {
                    ExprKind::StructLit(__sl) => {
                        let StructLitExpr {
                            path, fields, base, ..
                        } = __sl.as_ref();
                        if let Some(st_ty) =
                            this.sema.resolve_type_path(path, this.mod_id, this.self_ty)
                            && let TypeKind::Struct(st) = this.sema.types.get(st_ty).clone()
                        {
                            for (fname, fval) in fields {
                                if is_var_path(fval, var)
                                    && let Some(fi) = st.fields.iter().find(|sf| sf.name == *fname)
                                    && matches!(this.sema.types.get(fi.ty), TypeKind::Array { .. })
                                {
                                    return Some(fi.ty);
                                }
                            }
                        }
                        for (_, fval) in fields {
                            if let Some(t) = find_array_struct_field_hint(this, var, fval) {
                                return Some(t);
                            }
                        }
                        base.as_deref()
                            .and_then(|b| find_array_struct_field_hint(this, var, b))
                    }
                    ExprKind::Call { args, .. } => args
                        .iter()
                        .find_map(|a| find_array_struct_field_hint(this, var, a)),
                    ExprKind::MethodCall(__mc) => {
                        let MethodCallExpr { receiver, args, .. } = __mc.as_ref();
                        find_array_struct_field_hint(this, var, receiver).or_else(|| {
                            args.iter()
                                .find_map(|a| find_array_struct_field_hint(this, var, a))
                        })
                    }
                    ExprKind::Assign { rhs, .. } => find_array_struct_field_hint(this, var, rhs),
                    ExprKind::Block { block, .. } => block
                        .stmts
                        .iter()
                        .find_map(|s| match &s.kind {
                            StmtKind::Expr { expr, .. } => {
                                find_array_struct_field_hint(this, var, expr)
                            }
                            StmtKind::Let(__ls)
                                if let LetStmt { init: Some(i), .. } = __ls.as_ref() =>
                            {
                                find_array_struct_field_hint(this, var, i)
                            }
                            _ => None,
                        })
                        .or_else(|| {
                            block
                                .tail
                                .as_deref()
                                .and_then(|t| find_array_struct_field_hint(this, var, t))
                        }),
                    ExprKind::If {
                        then_blk,
                        else_expr,
                        ..
                    } => then_blk
                        .stmts
                        .iter()
                        .find_map(|s| match &s.kind {
                            StmtKind::Expr { expr, .. } => {
                                find_array_struct_field_hint(this, var, expr)
                            }
                            StmtKind::Let(__ls)
                                if let LetStmt { init: Some(i), .. } = __ls.as_ref() =>
                            {
                                find_array_struct_field_hint(this, var, i)
                            }
                            _ => None,
                        })
                        .or_else(|| {
                            then_blk
                                .tail
                                .as_deref()
                                .and_then(|t| find_array_struct_field_hint(this, var, t))
                        })
                        .or_else(|| {
                            else_expr
                                .as_deref()
                                .and_then(|ee| find_array_struct_field_hint(this, var, ee))
                        }),
                    ExprKind::IfLet(__il) => {
                        let IfLetExpr {
                            then_blk,
                            else_expr,
                            ..
                        } = __il.as_ref();
                        then_blk
                            .stmts
                            .iter()
                            .find_map(|s| match &s.kind {
                                StmtKind::Expr { expr, .. } => {
                                    find_array_struct_field_hint(this, var, expr)
                                }
                                StmtKind::Let(__ls)
                                    if let LetStmt { init: Some(i), .. } = __ls.as_ref() =>
                                {
                                    find_array_struct_field_hint(this, var, i)
                                }
                                _ => None,
                            })
                            .or_else(|| {
                                then_blk
                                    .tail
                                    .as_deref()
                                    .and_then(|t| find_array_struct_field_hint(this, var, t))
                            })
                            .or_else(|| {
                                else_expr
                                    .as_deref()
                                    .and_then(|ee| find_array_struct_field_hint(this, var, ee))
                            })
                    }
                    _ => None,
                }
            }
            if let Some(arr_ty) = rem
                .iter()
                .find_map(|s| match &s.kind {
                    StmtKind::Expr { expr, .. } => find_array_struct_field_hint(self, name, expr),
                    StmtKind::Let(__ls) if let LetStmt { init: Some(i), .. } = __ls.as_ref() => {
                        find_array_struct_field_hint(self, name, i)
                    }
                    _ => None,
                })
                .or_else(|| {
                    block
                        .tail
                        .as_deref()
                        .and_then(|t| find_array_struct_field_hint(self, name, t))
                })
            {
                hint_ty = Some(arr_ty);
            }
        }
        // `let x = if ... { Some((concrete, untyped_or_ctor)) } else { None };`
        // (e.g. `usecase/lexer.rs`, `sankey/theme.rs`): seed concrete tuple slots into
        // `hint_partial_tuple_slots` so `if let Some((a, b)) = x` / `&mut x` resolves `Option<(A, B)>`.
        if (hint_ty.is_none()
            || hint_ty.is_some_and(|ht| {
                self.sema
                    .mono_type_origin
                    .get(&ht)
                    .is_some_and(|(og, margs)| {
                        Some(*og) == self.sema.core_option_gid()
                            && matches!(
                                margs.first(),
                                Some(MonoArg::Type(t))
                                    if matches!(self.sema.types.get(*t), TypeKind::Tuple(tt) if tt.elems.contains(&TY_I32))
                            )
                    })
            }))
            && matches!(ie.kind, ExprKind::If { .. } | ExprKind::IfLet(_))
        {
            #[allow(clippy::type_complexity)]
            let some_tup_ctx: Option<(Option<(&Pat, &Expr)>, &[Expr])> = match &ie.kind {
                ExprKind::If { then_blk, .. } => then_blk.tail.as_deref().and_then(|t| {
                    if let ExprKind::Call { callee, args } = &t.kind
                        && args.len() == 1
                        && matches!(
                            &callee.kind,
                            ExprKind::Path { segs, .. } if segs.last().map(String::as_str) == Some("Some")
                        )
                        && let ExprKind::Tuple(es) = &args[0].kind
                        && es.len() >= 2
                        && es.iter().any(|e| {
                            is_untyped_int_expr(e)
                                || is_untyped_float_expr(e)
                                || expr_needs_inference_hint(e)
                        })
                    {
                        Some((None, es.as_slice()))
                    } else {
                        None
                    }
                }),
                ExprKind::IfLet(__il) => { let IfLetExpr {
                    pat: il_pat,
                    scrutinee: il_scrut,
                    then_blk,
                    ..
                } = __il.as_ref(); then_blk.tail.as_deref().and_then(|t| {
                    if let ExprKind::Call { callee, args } = &t.kind
                        && args.len() == 1
                        && matches!(
                            &callee.kind,
                            ExprKind::Path { segs, .. } if segs.last().map(String::as_str) == Some("Some")
                        )
                        && let ExprKind::Tuple(es) = &args[0].kind
                        && es.len() >= 2
                        && es.iter().any(|e| {
                            is_untyped_int_expr(e)
                                || is_untyped_float_expr(e)
                                || expr_needs_inference_hint(e)
                        })
                    {
                        Some((Some((il_pat, il_scrut.as_ref())), es.as_slice()))
                    } else {
                        None
                    }
                }) },
                _ => None,
            };
            if let Some((il_ctx, tup_es)) = some_tup_ctx {
                let mark = self.hint_env.len();
                if let Some((il_pat, il_scrut)) = il_ctx
                    && let Some(sty) = self.quick_infer_expr_ty(il_scrut)
                {
                    self.push_pat_hint_bindings(il_pat, sty, "");
                }
                let slots: Vec<Option<TypeId>> = tup_es
                    .iter()
                    .map(|e| {
                        if is_untyped_int_expr(e)
                            || is_untyped_float_expr(e)
                            || expr_needs_inference_hint(e)
                        {
                            None
                        } else {
                            self.quick_infer_expr_ty(e)
                        }
                    })
                    .collect();
                self.hint_env.truncate(mark);
                if slots.iter().any(Option::is_some) && slots.iter().any(Option::is_none) {
                    let prev_slots = core::mem::replace(&mut self.hint_partial_tuple_slots, slots);
                    let prev_tg = self.hint_target_gid;
                    self.hint_target_gid = self.sema.core_option_gid();
                    let inferred = self.infer_local_hint(name, rem, block.tail.as_deref(), expected);
                    self.hint_target_gid = prev_tg;
                    self.hint_partial_tuple_slots = prev_slots;
                    if let Some(opt_ty) = inferred {
                        hint_ty = Some(opt_ty);
                    }
                }
            }
        }
        // `let mut stack = vec![(e0, ..., 0)];` or `let mut stack = Vec::new(); stack.push((e0, ..., 3));`
        // where tuple element `j` is an untyped int literal and downstream `while let Some((...)) = stack.last_mut()`
        // or `stack.push((..., concrete))` fixes element `j`'s integer type.
        if (hint_ty.is_none()
            || hint_ty.is_some_and(|ht| {
                self.sema.vec_elem_ty(ht).is_some_and(|el| {
                    matches!(self.sema.types.get(el), TypeKind::Tuple(tt) if tt.elems.contains(&TY_I32))
                })
            }))
            && let Some(vgid) = self.sema.core_vec_gid()
        {
            let mut init_for_ctx: Option<(&Pat, &Expr)> = None;
            let init_tup_es: Option<&[Expr]> = match &ie.kind {
                ExprKind::Block { block: vb, .. }
                    if vb.tail.as_deref().is_some_and(|vt| {
                        is_var_path(vt, "__v")
                            || is_var_path(vt, "__vec_lit")
                            || is_var_path(vt, "__vec_buf")
                    }) =>
                {
                    vb.stmts.iter().find_map(|st| {
                        if let StmtKind::Expr {
                            expr:
                                Expr {
                                    kind: ExprKind::MethodCall(__mc),
                                    ..
                                },
                            ..
                        } = &st.kind && let MethodCallExpr { method, args, .. } = __mc.as_ref()
                            && method == "push"
                            && args.len() == 1
                            && let ExprKind::Tuple(es) = &args[0].kind
                            && es.iter().any(|e| is_untyped_int_expr(e) || is_untyped_float_expr(e))
                        {
                            Some(es.as_slice())
                        } else {
                            None
                        }
                    })
                }
                ExprKind::Call { callee, args }
                    if args.is_empty()
                        && matches!(
                            &callee.kind,
                            ExprKind::Path { segs, args: __pa }
                                if __pa.parent_ty_args().is_empty()
                                    && __pa.ty_args().is_empty()
                                    && segs.len() >= 2
                                    && segs[segs.len() - 2] == "Vec"
                                    && matches!(segs.last().map(String::as_str), Some("new" | "with_capacity"))
                        ) =>
                {
                    #[allow(clippy::type_complexity)]
                    fn find_vec_untyped_tuple_push_expr<'b>(
                        var: &str,
                        e: &'b Expr,
                        cur_for: Option<(&'b Pat, &'b Expr)>,
                    ) -> Option<(Option<(&'b Pat, &'b Expr)>, &'b [Expr])> {
                        match &e.kind {
                            ExprKind::MethodCall(__mc) if let MethodCallExpr {
                                receiver,
                                method,
                                args,
                                ..
                            } = __mc.as_ref() && method == "push"
                                && args.len() == 1
                                && is_var_path(receiver, var) =>
                            {
                                if let ExprKind::Tuple(es) = &args[0].kind
                                    && es.iter().any(|x| {
                                        is_untyped_int_expr(x) || is_untyped_float_expr(x)
                                    })
                                {
                                    return Some((cur_for, es.as_slice()));
                                }
                            }
                            ExprKind::For(__fe) => { let ForExpr {
                                pat: fpat,
                                iter: fiter,
                                body,
                                ..
                            } = __fe.as_ref();
                                return find_vec_untyped_tuple_push(
                                    var,
                                    &body.stmts,
                                    body.tail.as_deref(),
                                    Some((fpat, fiter.as_ref())),
                                );
                            }
                            ExprKind::If {
                                then_blk,
                                else_expr,
                                ..
                            } => {
                                if let Some(res) = find_vec_untyped_tuple_push(
                                    var,
                                    &then_blk.stmts,
                                    then_blk.tail.as_deref(),
                                    cur_for,
                                ) {
                                    return Some(res);
                                }
                                if let Some(ee) = else_expr.as_deref() {
                                    return find_vec_untyped_tuple_push_expr(var, ee, cur_for);
                                }
                            }
                            ExprKind::IfLet(__il) => { let IfLetExpr {
                                then_blk,
                                else_expr,
                                ..
                            } = __il.as_ref(); if let Some(res) = find_vec_untyped_tuple_push(
                                    var,
                                    &then_blk.stmts,
                                    then_blk.tail.as_deref(),
                                    cur_for,
                                ) {
                                    return Some(res);
                                }
                                if let Some(ee) = else_expr.as_deref() {
                                    return find_vec_untyped_tuple_push_expr(var, ee, cur_for);
                                } }
                            ExprKind::Loop { body, .. }
                            | ExprKind::Block { block: body, .. } => {
                                return find_vec_untyped_tuple_push(
                                    var,
                                    &body.stmts,
                                    body.tail.as_deref(),
                                    cur_for,
                                );
                            }
                            ExprKind::While(__wh) => { let WhileExpr { body, .. } = __wh.as_ref(); return find_vec_untyped_tuple_push(
                                    var,
                                    &body.stmts,
                                    body.tail.as_deref(),
                                    cur_for,
                                ); }
                            ExprKind::WhileLet(__wl) => { let WhileLetExpr { body, .. } = __wl.as_ref(); return find_vec_untyped_tuple_push(
                                    var,
                                    &body.stmts,
                                    body.tail.as_deref(),
                                    cur_for,
                                ); }
                            _ => {}
                        }
                        None
                    }
                    #[allow(clippy::type_complexity)]
                    fn find_vec_untyped_tuple_push<'b>(
                        var: &str,
                        stmts: &'b [Stmt],
                        tail: Option<&'b Expr>,
                        cur_for: Option<(&'b Pat, &'b Expr)>,
                    ) -> Option<(Option<(&'b Pat, &'b Expr)>, &'b [Expr])> {
                        for s in stmts {
                            let StmtKind::Expr { expr, .. } = &s.kind else {
                                continue;
                            };
                            if let Some(res) = find_vec_untyped_tuple_push_expr(var, expr, cur_for)
                            {
                                return Some(res);
                            }
                        }
                        tail.and_then(|t| find_vec_untyped_tuple_push_expr(var, t, cur_for))
                    }
                    find_vec_untyped_tuple_push(name, rem, block.tail.as_deref(), None).map(
                        |(fc, es)| {
                            init_for_ctx = fc;
                            es
                        },
                    )
                }
                _ => None,
            };
            if let Some(tup_es) = init_tup_es {
                // Scan `rem` and `block.tail` for `while let Some((p0, ...)) = name.last_mut()/pop()`
                // or `name.push((a0, ...))` to infer any untyped int/float slots of `tup_es`.
                fn find_vec_tuple_slot_hint_expr(
                    this: &mut BodyChecker<'_>,
                    var: &str,
                    arity: usize,
                    slot_idx: usize,
                    e: &Expr,
                ) -> Option<TypeId> {
                    match &e.kind {
                        ExprKind::WhileLet(__wl) => { let WhileLetExpr {
                            pat,
                            scrutinee,
                            body,
                            ..
                        } = __wl.as_ref();
                            if let ExprKind::MethodCall(__mc) = &scrutinee.kind && let MethodCallExpr {
                                receiver,
                                method,
                                args,
                                ..
                            } = __mc.as_ref()
                                && args.is_empty()
                                && matches!(
                                    method.as_str(),
                                    "last_mut" | "last" | "pop" | "first_mut" | "first"
                                )
                                && is_var_path(receiver, var)
                                && let PatKind::TupleStruct(__ts) = &pat.kind && let TupleStructPat { path, elems, .. } = __ts.as_ref()
                                && elems.len() == 1
                                && path.last().map(String::as_str) == Some("Some")
                                && let PatKind::Tuple {
                                    elems: telems,
                                    rest_pos: None,
                                } = &elems[0].kind
                                && telems.len() == arity
                            {
                                let is_ref_m = matches!(
                                    method.as_str(),
                                    "last_mut" | "last" | "first_mut" | "first"
                                );
                                if let PatKind::Ident {
                                    name: bname,
                                    subpat: None,
                                    ..
                                } = &telems[slot_idx].kind
                                    && let Some(raw_t) = this.scan_stmts_for_var_hint(
                                        bname,
                                        &body.stmts,
                                        body.tail.as_deref(),
                                        None,
                                    )
                                {
                                    let t = if is_ref_m {
                                        this.sema.types.deref_inner(raw_t).unwrap_or(raw_t)
                                    } else {
                                        raw_t
                                    };
                                    if this.sema.types.is_int(t) || this.sema.types.is_float(t) {
                                        return Some(t);
                                    }
                                }
                                if let Some(t) = find_vec_tuple_slot_hint(
                                    this,
                                    var,
                                    arity,
                                    slot_idx,
                                    &body.stmts,
                                    body.tail.as_deref(),
                                ) {
                                    return Some(t);
                                }
                            }
                        }
                        ExprKind::MethodCall(__mc) if let MethodCallExpr {
                            receiver,
                            method,
                            args,
                            ..
                        } = __mc.as_ref() && method == "push"
                            && args.len() == 1
                            && is_var_path(receiver, var)
                            && let ExprKind::Tuple(pes) = &args[0].kind
                            && pes.len() == arity
                            && !is_untyped_int_expr(&pes[slot_idx])
                            && !is_untyped_float_expr(&pes[slot_idx]) =>
                        {
                            if let Some(t) = this.quick_infer_expr_ty(&pes[slot_idx])
                                && (this.sema.types.is_int(t) || this.sema.types.is_float(t))
                            {
                                return Some(t);
                            }
                        }
                        ExprKind::For(__fe) => { let ForExpr {
                            pat: fpat,
                            iter: fiter,
                            body,
                            ..
                        } = __fe.as_ref();
                            let mark = this.hint_env.len();
                            if let Some(ity) = this.infer_for_iter_elem_ty(fiter, false) {
                                this.push_pat_hint_bindings(fpat, ity, var);
                            }
                            let r = find_vec_tuple_slot_hint(
                                this,
                                var,
                                arity,
                                slot_idx,
                                &body.stmts,
                                body.tail.as_deref(),
                            );
                            this.hint_env.truncate(mark);
                            if r.is_some() {
                                return r;
                            }
                        }
                        ExprKind::If {
                            then_blk,
                            else_expr,
                            ..
                        } => {
                            if let Some(t) = find_vec_tuple_slot_hint(
                                this,
                                var,
                                arity,
                                slot_idx,
                                &then_blk.stmts,
                                then_blk.tail.as_deref(),
                            ) {
                                return Some(t);
                            }
                            if let Some(ee) = else_expr.as_deref()
                                && let Some(t) =
                                    find_vec_tuple_slot_hint_expr(this, var, arity, slot_idx, ee)
                            {
                                return Some(t);
                            }
                        }
                        ExprKind::IfLet(__il) => { let IfLetExpr {
                            then_blk,
                            else_expr,
                            ..
                        } = __il.as_ref(); if let Some(t) = find_vec_tuple_slot_hint(
                                this,
                                var,
                                arity,
                                slot_idx,
                                &then_blk.stmts,
                                then_blk.tail.as_deref(),
                            ) {
                                return Some(t);
                            }
                            if let Some(ee) = else_expr.as_deref()
                                && let Some(t) =
                                    find_vec_tuple_slot_hint_expr(this, var, arity, slot_idx, ee)
                            {
                                return Some(t);
                            } }
                        ExprKind::Loop { body, .. }
                        | ExprKind::Block { block: body, .. } => {
                            if let Some(t) = find_vec_tuple_slot_hint(
                                this,
                                var,
                                arity,
                                slot_idx,
                                &body.stmts,
                                body.tail.as_deref(),
                            ) {
                                return Some(t);
                            }
                        }
                        ExprKind::While(__wh) => { let WhileExpr { body, .. } = __wh.as_ref(); if let Some(t) = find_vec_tuple_slot_hint(
                                this,
                                var,
                                arity,
                                slot_idx,
                                &body.stmts,
                                body.tail.as_deref(),
                            ) {
                                return Some(t);
                            } }
                        _ => {}
                    }
                    None
                }
                fn find_vec_tuple_slot_hint(
                    this: &mut BodyChecker<'_>,
                    var: &str,
                    arity: usize,
                    slot_idx: usize,
                    stmts: &[Stmt],
                    tail: Option<&Expr>,
                ) -> Option<TypeId> {
                    for s in stmts {
                        let StmtKind::Expr { expr, .. } = &s.kind else {
                            continue;
                        };
                        if let Some(t) =
                            find_vec_tuple_slot_hint_expr(this, var, arity, slot_idx, expr)
                        {
                            return Some(t);
                        }
                    }
                    tail.and_then(|t| find_vec_tuple_slot_hint_expr(this, var, arity, slot_idx, t))
                }
                let mut base_slots: Vec<Option<TypeId>> = if let Some(ht) = hint_ty
                    && let Some(el) = self.sema.vec_elem_ty(ht)
                    && let TypeKind::Tuple(tt) = self.sema.types.get(el).clone()
                    && tt.elems.len() == tup_es.len()
                {
                    tt.elems.into_iter().map(Some).collect()
                } else {
                    let mark = self.hint_env.len();
                    if let Some((fpat, fiter)) = init_for_ctx
                        && let Some(ity) = self.infer_for_iter_elem_ty(fiter, false)
                    {
                        self.push_pat_hint_bindings(fpat, ity, name);
                    }
                    let slots = tup_es
                        .iter()
                        .map(|e| {
                            if is_untyped_int_expr(e) || is_untyped_float_expr(e) {
                                None
                            } else {
                                self.quick_infer_expr_ty(e)
                            }
                        })
                        .collect();
                    self.hint_env.truncate(mark);
                    slots
                };
                let mut patched_any = false;
                for (si, se) in tup_es.iter().enumerate() {
                    if (is_untyped_int_expr(se) || is_untyped_float_expr(se))
                        && let Some(st) = find_vec_tuple_slot_hint(
                            self,
                            name,
                            tup_es.len(),
                            si,
                            rem,
                            block.tail.as_deref(),
                        )
                    {
                        base_slots[si] = Some(st);
                        patched_any = true;
                    }
                }
                if patched_any && base_slots.iter().all(Option::is_some) {
                    let elem_ty = self
                        .sema
                        .types
                        .intern_tuple(base_slots.into_iter().flatten().collect());
                    if let Ok(vty) = self.sema.instantiate_generic_type_mono(
                        vgid,
                        vec![MonoArg::Type(elem_ty)],
                        ie.span,
                    ) {
                        hint_ty = Some(vty);
                    }
                }
            }
        }

        (hint_ty, iter_item_hint)
    }
}
