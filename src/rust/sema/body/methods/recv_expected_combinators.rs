//! Receiver expected-type inference: combinator (`map`/`and_then`/`or`) and builder chains.

use super::*;

impl<'a> BodyChecker<'a> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn infer_method_recv_expected_combinators(
        &mut self,
        receiver: &Expr,
        method: &str,
        ty_args: &[GenericArg],
        args: &[Expr],
        expected: Option<TypeId>,
        span: Span,
        recv_exp_out: &mut Option<TypeId>,
        map_recv_try_ok_out: &mut Option<TypeId>,
    ) {
        let mut recv_exp = *recv_exp_out;
        let mut map_recv_try_ok = *map_recv_try_ok_out;
        if recv_exp.is_none()
            && method == "pipe"
            && args.len() == 1
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let ExprKind::Path { segs, args: __pa } = &args[0].kind
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
        {
            if let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id) {
                let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
                if tpl.decl.params.len() == 1
                    && let Some(FnParam::Typed { ty: p0_te, .. }) = tpl.decl.params.first()
                    && let Some(ret_te) = &tpl.decl.ret
                {
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    self.sema.unify_type_expr(
                        ret_te,
                        exp_ty,
                        &tpl.decl.generics,
                        &mut inf_t,
                        &mut inf_c,
                        tpl.mod_id,
                        None,
                    );
                    if let Some(res_ret) =
                        self.try_resolve_under(ret_te, tpl.mod_id, None, None, &inf_t, &inf_c)
                        && res_ret == exp_ty
                        && let Some(p0_ty) =
                            self.try_resolve_under(p0_te, tpl.mod_id, None, None, &inf_t, &inf_c)
                    {
                        recv_exp = Some(p0_ty);
                    }
                }
            } else if segs.len() >= 2
                && let Some(raw_gid) = self
                    .sema
                    .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                && let Some((_, imp, fdecl, _)) = self.sema.find_generic_impl_for_type_template(
                    self.unwrap_generic_type_alias(raw_gid),
                    segs.last().unwrap(),
                )
                && fdecl.params.len() == 1
                && let Some(FnParam::Typed { ty: p0_te, .. }) = fdecl.params.first()
                && let Some(ret_te) = &fdecl.ret
            {
                let ret_rep =
                    super::super::ast_util::replace_self_type_expr(ret_te, &imp.block.target);
                let mut all_gens = imp.block.generics.clone();
                all_gens.extend(fdecl.generics.iter().cloned());
                let mut inf_t = BTreeMap::new();
                let mut inf_c = BTreeMap::new();
                self.sema.unify_type_expr(
                    &ret_rep, exp_ty, &all_gens, &mut inf_t, &mut inf_c, imp.mod_id, None,
                );
                let p0_rep =
                    super::super::ast_util::replace_self_type_expr(p0_te, &imp.block.target);
                if let Some(res_ret) =
                    self.try_resolve_under(&ret_rep, imp.mod_id, None, None, &inf_t, &inf_c)
                    && res_ret == exp_ty
                    && let Some(p0_ty) =
                        self.try_resolve_under(&p0_rep, imp.mod_id, None, None, &inf_t, &inf_c)
                {
                    recv_exp = Some(p0_ty);
                }
            } else if let TypeKind::Enum(et) = self.sema.types.get(exp_ty).clone()
                && let Some(vidx) = self
                    .sema
                    .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                    .filter(|(ety, _)| *ety == exp_ty)
                    .map(|(_, idx)| idx)
                    .or_else(|| {
                        let (gid, idx) = self
                            .sema
                            .resolve_generic_enum_variant_path(segs, self.mod_id)?;
                        let (egid, _) = self.sema.mono_type_origin.get(&exp_ty)?;
                        (self.unwrap_generic_type_alias(gid) == *egid).then_some(idx)
                    })
                && let Some(v) = et.variants.get(vidx)
                && v.is_tuple
                && v.fields.len() == 1
            {
                recv_exp = Some(v.fields[0].ty);
            } else if let TypeKind::Struct(st) = self.sema.types.get(exp_ty).clone()
                && st.is_tuple
                && st.fields.len() == 1
                && (self.sema.resolve_type_path(segs, self.mod_id, self.self_ty) == Some(exp_ty)
                    || self
                        .sema
                        .resolve_generic_type_path(segs, self.mod_id)
                        .is_some_and(|gid| {
                            self.sema
                                .mono_type_origin
                                .get(&exp_ty)
                                .is_some_and(|(egid, _)| {
                                    self.unwrap_generic_type_alias(gid) == *egid
                                })
                        }))
            {
                recv_exp = Some(st.fields[0].ty);
            }
        }
        if recv_exp.is_none()
            && method == "map"
            && args.len() == 1
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let Some((egid, emargs)) = self.sema.mono_type_origin.get(&exp_ty).cloned()
            && Some(egid) == self.sema.core_option_gid()
            && let Some(&MonoArg::Type(mapped_ty)) = emargs.first()
            && let ExprKind::Closure {
                params: cparams,
                body: cbody,
                ..
            } = &args[0].kind
            && cparams.len() == 1
            && let PatKind::Ident {
                name: pname,
                subpat: None,
                ..
            } = &cparams[0].pat.kind
        {
            let mut body_e = cbody.as_ref();
            while let ExprKind::Block { block, .. } = &body_e.kind
                && block.stmts.is_empty()
                && let Some(t) = block.tail.as_deref()
            {
                body_e = t;
            }
            if let ExprKind::Field {
                base,
                field: FieldName::Named(fname),
            } = &body_e.kind
                && super::super::is_var_path(base, pname)
            {
                let inner_recv = match &receiver.kind {
                    ExprKind::Try(i) => i.as_ref(),
                    _ => receiver,
                };
                if let ExprKind::Call { callee, .. } = &inner_recv.kind
                    && let ExprKind::Path { segs, .. } = &callee.kind
                    && segs.len() >= 2
                    && let Some(raw_gid) = self
                        .sema
                        .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                {
                    let sgid = self.unwrap_generic_type_alias(raw_gid);
                    let stpl = self.sema.generic_types[sgid.0 as usize].clone();
                    if stpl.generics.len() == 1
                        && let GenericParam::Type(__tp) = &stpl.generics[0]
                        && let TypeGenericParam { name: tparam, .. } = __tp.as_ref()
                        && let GenericTypeKind::Struct(sd) = &stpl.kind
                        && let StructKind::Named(nfs) = &sd.kind
                        && nfs.iter().any(|f| {
                            f.name == *fname
                                && matches!(
                                    &f.ty.kind,
                                    TypeExprKind::Path { segs, args }
                                        if segs.len() == 1 && args.is_empty() && &segs[0] == tparam
                                )
                        })
                        && let Ok(struct_ty) = self.sema.instantiate_generic_type_mono(
                            sgid,
                            vec![MonoArg::Type(mapped_ty)],
                            span,
                        )
                        && let Some(opt_gid) = self.sema.core_option_gid()
                        && let Ok(opt_struct_ty) = self.sema.instantiate_generic_type_mono(
                            opt_gid,
                            vec![MonoArg::Type(struct_ty)],
                            span,
                        )
                    {
                        recv_exp = Some(opt_struct_ty);
                    }
                }
            }
        }
        if recv_exp.is_none()
            && matches!(method, "inspect" | "inspect_err")
            && args.len() == 1
            && ty_args.is_empty()
        {
            if let Some(exp_ty) = expected {
                recv_exp = Some(exp_ty);
            } else if map_recv_try_ok.is_none() {
                map_recv_try_ok = self.try_ok_hint;
            }
        } else if recv_exp.is_none()
            && method == "or_raise"
            && args.len() == 1
            && ty_args.is_empty()
            && map_recv_try_ok.is_none()
        {
            map_recv_try_ok = self.try_ok_hint;
        }
        if recv_exp.is_none()
            && method == "flatten"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let Some((egid, emargs)) = self.sema.mono_type_origin.get(&exp_ty).cloned()
            && self.sema.generic_types[egid.0 as usize].name == "Flatten"
            && let Some(MonoArg::Type(outer_iter)) = emargs.first()
        {
            recv_exp = Some(*outer_iter);
        }
        if recv_exp.is_none()
            && method == "flatten"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && self.receiver_is_option_like(receiver)
            && self
                .sema
                .mono_type_origin
                .get(&exp_ty)
                .is_some_and(|(gid, _)| Some(*gid) == self.sema.core_option_gid())
            && let Some(opt_gid) = self.sema.core_option_gid()
            && let Ok(opt_opt) =
                self.sema
                    .instantiate_generic_type_mono(opt_gid, vec![MonoArg::Type(exp_ty)], span)
        {
            recv_exp = Some(opt_opt);
        }
        if recv_exp.is_none()
            && matches!(method, "or" | "or_else")
            && args.len() == 1
            && let Some(exp_ty) = expected
            && self
                .sema
                .mono_type_origin
                .get(&exp_ty)
                .is_some_and(|(gid, _)| Some(*gid) == self.sema.core_option_gid())
        {
            let recv_is_map_result_ctor = matches!(
                &receiver.kind,
                ExprKind::MethodCall(__mc)
                    if { let MethodCallExpr { method: rm, args: rargs, .. } = __mc.as_ref(); rm == "map"
                        && rargs.len() == 1
                        && matches!(
                            &rargs[0].kind,
                            ExprKind::Path { segs, args: __pa }
                                if __pa.parent_ty_args().is_empty()
                                    && __pa.ty_args().is_empty()
                                    && matches!(segs.last().map(String::as_str), Some("Ok" | "Err"))
                        ) });
            let alt_opt = if recv_is_map_result_ctor {
                if method == "or" {
                    self.quick_infer_expr_ty(&args[0])
                } else if let ExprKind::Closure { body, .. } = &args[0].kind {
                    self.quick_infer_expr_ty(body)
                } else {
                    None
                }
                .filter(|&ct| {
                    self.sema
                        .mono_type_origin
                        .get(&ct)
                        .is_some_and(|(gid, _)| Some(*gid) == self.sema.core_option_gid())
                })
            } else {
                None
            };
            recv_exp = alt_opt.or(Some(exp_ty));
        }
        if recv_exp.is_none()
            && expected.is_none()
            && matches!(method, "or" | "or_else")
            && args.len() == 1
            && expr_needs_inference_hint(receiver)
        {
            let cand = if method == "or" {
                self.quick_infer_expr_ty(&args[0])
            } else if let ExprKind::Closure { body, .. } = &args[0].kind {
                // `Result::or_else` changes the error type `E -> F`, so only forward
                // `Option<T>` (not `Result<T, F>`) to the receiver.
                self.quick_infer_expr_ty(body).filter(|&ct| {
                    self.sema
                        .mono_type_origin
                        .get(&ct)
                        .is_some_and(|(gid, _)| Some(*gid) == self.sema.core_option_gid())
                })
            } else if let Some(ft) = self.quick_infer_expr_ty(&args[0])
                && let TypeKind::FnPtr(fp) = self.sema.types.get(ft)
            {
                let ret = fp.ret;
                self.sema
                    .mono_type_origin
                    .get(&ret)
                    .is_some_and(|(gid, _)| Some(*gid) == self.sema.core_option_gid())
                    .then_some(ret)
            } else {
                None
            };
            if cand.is_some() {
                recv_exp = cand;
            }
        }
        if recv_exp.is_none()
            && method == "and_then"
            && args.len() == 1
            && let Some(res_gid) = self.sema.core_result_gid()
        {
            let mut eff_recv = receiver;
            while let ExprKind::Block { block, .. } = &eff_recv.kind {
                if let Some(t) = block.tail.as_deref() {
                    eff_recv = t;
                } else {
                    break;
                }
            }
            let ok_ty_from_recv = if let ExprKind::Call {
                callee,
                args: ok_args,
            } = &eff_recv.kind
                && ok_args.len() == 1
                && let ExprKind::Path { segs, args: __pa } = &callee.kind
                && __pa.parent_ty_args().is_empty()
                && __pa.ty_args().is_empty()
                && segs.last().map(String::as_str) == Some("Ok")
            {
                self.quick_infer_expr_ty(&ok_args[0])
            } else if matches!(
                &eff_recv.kind,
                ExprKind::MethodCall(__mc)
                    if { let MethodCallExpr { method: rm, args: rargs, .. } = __mc.as_ref(); rm == "map"
                        && rargs.len() == 1
                        && matches!(&rargs[0].kind, ExprKind::Closure { body, .. }
                            if matches!(&body.kind, ExprKind::Tuple(es) if es.is_empty())) })
            {
                Some(TY_UNIT)
            } else if let ExprKind::Block { block, .. } = &receiver.kind
                && let Some(tail) = block.tail.as_deref()
                && let ExprKind::Path { segs, args: __pa } = &tail.kind
                && segs.len() == 1
                && __pa.parent_ty_args().is_empty()
                && __pa.ty_args().is_empty()
            {
                let mut ok_e = None;
                for st in block.stmts.iter().rev() {
                    if let StmtKind::Let(__ls) = &st.kind
                        && let LetStmt {
                            pat:
                                Pat {
                                    kind: PatKind::Ident { name, .. },
                                    ..
                                },
                            init:
                                Some(Expr {
                                    kind: ExprKind::Call { callee, args: oa },
                                    ..
                                }),
                            ..
                        } = __ls.as_ref()
                        && name == &segs[0]
                        && oa.len() == 1
                        && matches!(
                            &callee.kind,
                            ExprKind::Path { segs: cs, args: __pa }
                                if __pa.parent_ty_args().is_empty()
                                    && __pa.ty_args().is_empty()
                                    && cs.last().map(String::as_str) == Some("Ok")
                        )
                    {
                        ok_e = Some(&oa[0]);
                        break;
                    }
                }
                ok_e.and_then(|e| self.quick_infer_expr_ty(e))
            } else if let Some(exp_ty) = expected
                && let TypeKind::Enum(et) = self.sema.types.get(exp_ty).clone()
                && let Some(ok_v) = et
                    .variants
                    .iter()
                    .find(|v| v.name == "Ok" && v.fields.len() == 1)
                && let ExprKind::Closure {
                    params: cparams,
                    body: cbody,
                    ..
                } = &args[0].kind
                && cparams.len() == 1
                && let PatKind::Ident {
                    name: pname,
                    subpat: None,
                    ..
                } = &cparams[0].pat.kind
                && {
                    let mut inner_cb = cbody.as_ref();
                    while let ExprKind::Block { block, .. } = &inner_cb.kind {
                        if let Some(t) = block.tail.as_deref() {
                            inner_cb = t;
                        } else {
                            break;
                        }
                    }
                    matches!(
                        &inner_cb.kind,
                        ExprKind::MethodCall(__mc)
                            if { let MethodCallExpr { method: cm, args: cargs, .. } = __mc.as_ref(); cm == "map"
                                && cargs.len() == 1
                                && matches!(&cargs[0].kind, ExprKind::Closure { body: inner_b, .. }
                                    if super::super::is_var_path(inner_b, pname)) })
                }
            {
                Some(ok_v.fields[0].ty)
            } else {
                None
            };
            if let Some(ok_ty) = ok_ty_from_recv {
                let err_ty = expected
                    .and_then(|exp_ty| match self.sema.types.get(exp_ty) {
                        TypeKind::Enum(et) => et
                            .variants
                            .iter()
                            .find(|v| v.name == "Err" && v.fields.len() == 1)
                            .map(|v| v.fields[0].ty),
                        _ => None,
                    })
                    .or_else(|| {
                        let ExprKind::Closure {
                            params: cparams,
                            body: cbody,
                            ..
                        } = &args[0].kind
                        else {
                            return None;
                        };
                        let mark = self.hint_env.len();
                        if let Some(cp0) = cparams.first() {
                            self.push_pat_hint_bindings(&cp0.pat, ok_ty, "");
                        }
                        let c_ret = self.quick_infer_expr_ty(cbody);
                        self.hint_env.truncate(mark);
                        c_ret.and_then(|rt| match self.sema.types.get(rt) {
                            TypeKind::Enum(et) => et
                                .variants
                                .iter()
                                .find(|v| v.name == "Err" && v.fields.len() == 1)
                                .map(|v| v.fields[0].ty),
                            _ => None,
                        })
                    });
                if let Some(et) = err_ty
                    && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                        res_gid,
                        vec![MonoArg::Type(ok_ty), MonoArg::Type(et)],
                        span,
                    )
                {
                    recv_exp = Some(rt);
                }
            }
        }
        if recv_exp.is_none()
            && method == "map"
            && args.len() == 1
            && let Some(res_gid) = self.sema.core_result_gid()
            && let Some(exp_ty) = expected
            && let TypeKind::Enum(et) = self.sema.types.get(exp_ty).clone()
            && let Some(ok_v) = et
                .variants
                .iter()
                .find(|v| v.name == "Ok" && v.fields.len() == 1)
            && let Some(err_v) = et
                .variants
                .iter()
                .find(|v| v.name == "Err" && v.fields.len() == 1)
            && let ExprKind::Closure {
                params: cparams,
                body: cbody,
                ..
            } = &args[0].kind
            && cparams.len() == 1
            && let PatKind::Ident {
                name: pname,
                subpat: None,
                ..
            } = &cparams[0].pat.kind
            && let ExprKind::Call {
                callee: ccallee,
                args: cargs,
            } = &cbody.kind
            && let Some(pidx) = cargs
                .iter()
                .position(|ca| super::super::is_var_path(ca, pname))
            && let ExprKind::Path {
                segs: fsegs,
                args: __pa,
            } = &ccallee.kind
            && fsegs.len() >= 2
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
            && let Some(fgid) = self
                .sema
                .resolve_generic_type_path(&fsegs[..fsegs.len() - 1], self.mod_id)
            && let eff_fgid = self.unwrap_generic_type_alias(fgid)
            && {
                self.sema.sync_generic_impl_index();
                true
            }
            && let Some((_, imp, fdecl, _)) = self
                .sema
                .find_generic_impl_for_type_template(eff_fgid, fsegs.last().unwrap())
            && let Some(ret_te) = &fdecl.ret
        {
            let mut all_gens = imp.block.generics.clone();
            all_gens.extend(fdecl.generics.iter().cloned());
            let mut inf_t = BTreeMap::new();
            let mut inf_c = BTreeMap::new();
            let ret_repl =
                super::super::ast_util::replace_self_type_expr(ret_te, &imp.block.target);
            self.sema.unify_type_expr(
                &ret_repl,
                ok_v.fields[0].ty,
                &all_gens,
                &mut inf_t,
                &mut inf_c,
                imp.mod_id,
                None,
            );
            let typed_params: Vec<&TypeExpr> = fdecl
                .params
                .iter()
                .filter_map(|p| match p {
                    FnParam::Typed { ty, .. } => Some(ty),
                    _ => None,
                })
                .collect();
            if let Some(in_ok_ty) = typed_params
                .get(pidx)
                .and_then(|pte| self.try_resolve_under(pte, imp.mod_id, None, None, &inf_t, &inf_c))
                && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                    res_gid,
                    vec![MonoArg::Type(in_ok_ty), MonoArg::Type(err_v.fields[0].ty)],
                    span,
                )
            {
                recv_exp = Some(rt);
            }
        }
        if recv_exp.is_none()
            && method == "map"
            && args.len() == 1
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let ExprKind::Closure {
                params: cparams,
                body: cbody,
                ..
            } = &args[0].kind
            && cparams.len() == 1
            && let PatKind::Ident {
                name: pname,
                subpat: None,
                ..
            } = &cparams[0].pat.kind
            && let Some(true) = {
                let mut cur = cbody.as_ref();
                while let ExprKind::Block { block, .. } = &cur.kind {
                    if block.stmts.is_empty()
                        && let Some(t) = block.tail.as_deref()
                    {
                        cur = t;
                    } else {
                        break;
                    }
                }
                match &cur.kind {
                    ExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: inner,
                    } if super::super::ast_util::is_var_path(inner, pname) => Some(true),
                    _ => None,
                }
            }
            && let TypeKind::Enum(exp_et) = self.sema.types.get(exp_ty).clone()
            && let Some((out_ty, err_ty_opt)) = exp_et
                .variants
                .iter()
                .find(|v| v.name == "Ok" && v.fields.len() == 1)
                .and_then(|ok_v| {
                    exp_et
                        .variants
                        .iter()
                        .find(|v| v.name == "Err" && v.fields.len() == 1)
                        .map(|err_v| (ok_v.fields[0].ty, Some(err_v.fields[0].ty)))
                })
                .or_else(|| {
                    exp_et
                        .variants
                        .iter()
                        .find(|v| v.name == "Some" && v.fields.len() == 1)
                        .map(|sv| (sv.fields[0].ty, None))
                })
            && let ExprKind::MethodCall(__mc) = &receiver.kind
            && let MethodCallExpr {
                receiver: inner_r,
                method: inner_m,
                ty_args: inner_ta,
                ..
            } = __mc.as_ref()
            && inner_ta.is_empty()
            && let Some(inner_rty_raw) = self.quick_infer_expr_ty(inner_r)
        {
            let inner_rty = self
                .sema
                .types
                .deref_inner(inner_rty_raw)
                .unwrap_or(inner_rty_raw);
            if let Some((_, imp_subst, fdecl, _, fn_mod, _)) = self
                .sema
                .find_generic_impl_method(inner_rty, inner_m)
                .or_else(|| self.sema.find_trait_impl_method(inner_rty, inner_m, None))
                && fdecl.generics.len() == 1
                && let GenericParam::Type(__tp) = &fdecl.generics[0]
                && let TypeGenericParam { name: gp_name, .. } = __tp.as_ref()
                && let Some(ret_te) = &fdecl.ret
                && let TypeExprKind::Path {
                    segs: rsegs,
                    args: rargs,
                } = &ret_te.kind
                && matches!(rsegs.last().map(String::as_str), Some("Result" | "Option"))
                && let Some(GenericArg::Type(wrap_te)) = rargs.first()
            {
                let mut inf_t = BTreeMap::new();
                inf_t.insert(gp_name.clone(), out_ty);
                let empty_c = BTreeMap::new();
                if let Some(wrap_ty) = self.try_resolve_under(
                    wrap_te,
                    fn_mod,
                    Some(inner_rty),
                    Some(&imp_subst),
                    &inf_t,
                    &empty_c,
                ) && let Some(deref_tid) = self.sema.core_trait_id("ops", "Deref")
                    && self
                        .sema
                        .resolve_assoc_type(wrap_ty, Some(deref_tid), "Target")
                        == Some(out_ty)
                {
                    if let Some(err_ty) = err_ty_opt {
                        if let Some(res_gid) = self.sema.core_result_gid()
                            && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                                res_gid,
                                vec![MonoArg::Type(wrap_ty), MonoArg::Type(err_ty)],
                                span,
                            )
                        {
                            recv_exp = Some(rt);
                        }
                    } else if let Some(opt_gid) = self.sema.core_option_gid()
                        && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                            opt_gid,
                            vec![MonoArg::Type(wrap_ty)],
                            span,
                        )
                    {
                        recv_exp = Some(ot);
                    }
                }
            }
        }
        if recv_exp.is_none()
            && method == "map"
            && args.len() == 1
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let ExprKind::Path { segs, args: __pa } = &args[0].kind
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
            && let TypeKind::Enum(exp_et) = self.sema.types.get(exp_ty).clone()
        {
            let ok_err = exp_et
                .variants
                .iter()
                .find(|v| v.name == "Ok" && v.fields.len() == 1)
                .and_then(|ok_v| {
                    exp_et
                        .variants
                        .iter()
                        .find(|v| v.name == "Err" && v.fields.len() == 1)
                        .map(|err_v| (ok_v.fields[0].ty, Some(err_v.fields[0].ty)))
                })
                .or_else(|| {
                    exp_et
                        .variants
                        .iter()
                        .find(|v| v.name == "Some" && v.fields.len() == 1)
                        .map(|sv| (sv.fields[0].ty, None))
                });
            if let Some((out_ty, err_ty_opt)) = ok_err {
                let in_ty = match self.sema.types.get(out_ty).clone() {
                    TypeKind::Struct(st)
                        if st.is_tuple
                            && st.fields.len() == 1
                            && (self.sema.resolve_type_path(segs, self.mod_id, self.self_ty)
                                == Some(out_ty)
                                || self
                                    .sema
                                    .resolve_generic_type_path(segs, self.mod_id)
                                    .is_some_and(|gid| {
                                        self.sema.mono_type_origin.get(&out_ty).is_some_and(
                                            |(egid, _)| {
                                                self.unwrap_generic_type_alias(gid) == *egid
                                            },
                                        )
                                    })) =>
                    {
                        Some(st.fields[0].ty)
                    }
                    TypeKind::Enum(out_et) => self
                        .sema
                        .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                        .filter(|(ety, _)| *ety == out_ty)
                        .map(|(_, idx)| idx)
                        .or_else(|| {
                            let (gid, idx) = self
                                .sema
                                .resolve_generic_enum_variant_path(segs, self.mod_id)?;
                            let (egid, _) = self.sema.mono_type_origin.get(&out_ty)?;
                            (self.unwrap_generic_type_alias(gid) == *egid).then_some(idx)
                        })
                        .and_then(|vidx| out_et.variants.get(vidx))
                        .filter(|v| v.is_tuple && v.fields.len() == 1)
                        .map(|v| v.fields[0].ty),
                    _ => None,
                }
                .or_else(|| {
                    // `Option::map(T::from)` / `Result::map(T::from)` when `T` has a unique
                    // concrete `From<S>` impl (excluding reflexive `From<T> for T`).
                    if segs.len() >= 2
                        && segs.last().map(String::as_str) == Some("from")
                        && self.sema.resolve_type_path(
                            &segs[..segs.len() - 1],
                            self.mod_id,
                            self.self_ty,
                        ) == Some(out_ty)
                        && let Some(from_tid) = self.sema.core_trait_id("convert", "From")
                    {
                        self.sema.sync_trait_impl_index();
                        let cands = self.sema.collect_trait_impl_candidates(from_tid, out_ty);
                        let mut uniq: Option<TypeId> = None;
                        let mut multi = false;
                        for imp_idx in cands {
                            let imp_mod = self.sema.trait_impls[imp_idx].mod_id;
                            let blk = alloc::rc::Rc::clone(&self.sema.trait_impls[imp_idx].block);
                            let Some(GenericArg::Type(from_te)) =
                                blk.trait_path.as_ref().and_then(|(_, ta)| ta.first())
                            else {
                                continue;
                            };
                            let Some(subst) = self.sema.match_impl_target(
                                &blk.generics,
                                &blk.target,
                                out_ty,
                                imp_mod,
                            ) else {
                                continue;
                            };
                            self.sema.push_subst(subst);
                            let resolved = self.sema.resolve_type(from_te, imp_mod, Some(out_ty));
                            self.sema.pop_subst();
                            if let Ok(src_ty) = resolved
                                && src_ty != out_ty
                                && !self.sema.types.is_unsized(src_ty)
                            {
                                if uniq.is_some_and(|p| p != src_ty) {
                                    multi = true;
                                    break;
                                }
                                uniq = Some(src_ty);
                            }
                        }
                        (!multi).then_some(uniq).flatten()
                    } else {
                        None
                    }
                });
                if let Some(in_ok_ty) = in_ty {
                    if let Some(err_ty) = err_ty_opt
                        && let Some(res_gid) = self.sema.core_result_gid()
                        && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                            res_gid,
                            vec![MonoArg::Type(in_ok_ty), MonoArg::Type(err_ty)],
                            span,
                        )
                    {
                        recv_exp = Some(rt);
                    } else if err_ty_opt.is_none()
                        && let Some(opt_gid) = self.sema.core_option_gid()
                        && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                            opt_gid,
                            vec![MonoArg::Type(in_ok_ty)],
                            span,
                        )
                    {
                        recv_exp = Some(ot);
                    }
                }
            }
        }
        if recv_exp.is_none()
            && method == "map"
            && args.len() == 1
            && let Some(exp_ty) = expected
            && let TypeKind::Enum(et) = self.sema.types.get(exp_ty).clone()
            && let Some(err_v) = et
                .variants
                .iter()
                .find(|v| v.name == "Err" && v.fields.len() == 1)
            && let ExprKind::MethodCall(__mc) = &receiver.kind
            && let MethodCallExpr {
                receiver: inner_r,
                method: inner_m,
                args: inner_a,
                ..
            } = __mc.as_ref()
            && inner_m == "and_then"
            && inner_a.len() == 1
            && let ExprKind::Call {
                callee,
                args: ok_args,
            } = &inner_r.kind
            && ok_args.len() == 1
            && let ExprKind::Path { segs, .. } = &callee.kind
            && segs.last().map(String::as_str) == Some("Ok")
            && let Some(ok_ty) = self.quick_infer_expr_ty(&ok_args[0])
            && let Some(res_gid) = self.sema.core_result_gid()
            && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                res_gid,
                vec![MonoArg::Type(ok_ty), MonoArg::Type(err_v.fields[0].ty)],
                span,
            )
        {
            recv_exp = Some(rt);
        }
        if recv_exp.is_none()
            && matches!(method, "context" | "with_context")
            && self.receiver_is_option_like(receiver)
            && let Some(ok_ty) = expected
                .and_then(|exp_ty| match self.sema.types.get(exp_ty) {
                    TypeKind::Enum(et) => et
                        .variants
                        .iter()
                        .find(|v| v.name == "Ok" && v.fields.len() == 1)
                        .map(|v| v.fields[0].ty),
                    _ => None,
                })
                .or(self.try_ok_hint)
            && let Some(opt_gid) = self.sema.core_option_gid()
            && let Ok(ot) =
                self.sema
                    .instantiate_generic_type_mono(opt_gid, vec![MonoArg::Type(ok_ty)], span)
        {
            recv_exp = Some(ot);
        }
        if recv_exp.is_none()
            && matches!(method, "context" | "with_context")
            && let ExprKind::Call {
                callee,
                args: err_args,
            } = &receiver.kind
            && err_args.len() == 1
            && let ExprKind::Path { segs, args: __pa } = &callee.kind
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
            && segs.last().map(String::as_str) == Some("Err")
            && let Some(err_ty) = self.quick_infer_expr_ty(&err_args[0])
            && let Some(res_gid) = self.sema.core_result_gid()
        {
            let ok_ty = expected
                .and_then(|exp_ty| match self.sema.types.get(exp_ty) {
                    TypeKind::Enum(et) => et
                        .variants
                        .iter()
                        .find(|v| v.name == "Ok" && v.fields.len() == 1)
                        .map(|v| v.fields[0].ty),
                    _ => None,
                })
                .or(self.try_ok_hint)
                .unwrap_or(TY_UNIT);
            if let Ok(rt) = self.sema.instantiate_generic_type_mono(
                res_gid,
                vec![MonoArg::Type(ok_ty), MonoArg::Type(err_ty)],
                span,
            ) {
                recv_exp = Some(rt);
            }
        }
        if recv_exp.is_none()
            && method == "to_owned"
            && args.is_empty()
            && ty_args.is_empty()
            && self.expr_has_unbound_generic_ret(receiver)
            && let Some(exp_ty) = expected
            && let Some(elem) = self.sema.vec_elem_ty(exp_ty)
            && !self.sema.types.is_unsized(elem)
        {
            let sl = self.sema.types.intern_slice(elem);
            recv_exp = Some(self.sema.types.intern_ref(false, sl));
        }
        if recv_exp.is_none()
            && matches!(method, "map_or" | "map_or_else")
            && args.len() == 2
            && (self.expr_has_unbound_generic_ret(receiver) || expr_needs_inference_hint(receiver))
            && let ExprKind::Closure {
                params: cparams,
                body: cbody,
                ..
            } = &args[1].kind
            && cparams.len() == 1
            && cparams[0].ty.is_none()
            && let PatKind::Ident {
                name: cname,
                subpat: None,
                ..
            } = &cparams[0].pat.kind
        {
            let from_exp_ctor = expected.and_then(|exp_ty| {
                if let ExprKind::Tuple(tes) = &cbody.kind
                    && let TypeKind::Tuple(tt) = self.sema.types.get(exp_ty).clone()
                    && tes.len() == tt.elems.len()
                {
                    for (te, &et) in tes.iter().zip(tt.elems.iter()) {
                        if let Some(t) = self.unwrap_var_use(te, cname, et) {
                            return Some(t);
                        }
                    }
                }
                let ExprKind::Call {
                    callee: ccal,
                    args: cargs,
                } = &cbody.kind
                else {
                    return None;
                };
                let ExprKind::Path { segs: csegs, .. } = &ccal.kind else {
                    return None;
                };
                let vname = csegs.last()?;
                match self.sema.types.get(exp_ty).clone() {
                    TypeKind::Enum(en) => {
                        let v = en.variants.iter().find(|v| v.name == *vname)?;
                        for (ca, vf) in cargs.iter().zip(v.fields.iter()) {
                            if let Some(t) = self.unwrap_var_use(ca, cname, vf.ty) {
                                return Some(t);
                            }
                        }
                        None
                    }
                    TypeKind::Struct(st) if st.is_tuple && st.name == *vname => {
                        for (ca, sf) in cargs.iter().zip(st.fields.iter()) {
                            if let Some(t) = self.unwrap_var_use(ca, cname, sf.ty) {
                                return Some(t);
                            }
                        }
                        None
                    }
                    _ => None,
                }
            });
            if let Some(pt) = from_exp_ctor.or_else(|| self.scan_expr_for_var_hint(cname, cbody))
                && !self.sema.types.is_unsized(pt)
            {
                if self.receiver_is_option_like(receiver)
                    && let Some(opt_gid) = self.sema.core_option_gid()
                    && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                        opt_gid,
                        vec![MonoArg::Type(pt)],
                        span,
                    )
                {
                    recv_exp = Some(ot);
                } else if !self.receiver_is_option_like(receiver)
                    && let Some(res_gid) = self.sema.core_result_gid()
                    && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                        res_gid,
                        vec![MonoArg::Type(pt), MonoArg::Type(TY_UNIT)],
                        span,
                    )
                {
                    recv_exp = Some(rt);
                }
            }
        }
        if recv_exp.is_none()
            && matches!(method, "map" | "and_then")
            && args.len() == 1
            && (self.expr_has_unbound_generic_ret(receiver) || expr_needs_inference_hint(receiver))
            && let ExprKind::Closure {
                params: cparams,
                body: cbody,
                ..
            } = &args[0].kind
            && cparams.len() == 1
            && cparams[0].ty.is_none()
            && let PatKind::Ident {
                name: cname,
                subpat: None,
                ..
            } = &cparams[0].pat.kind
            && let Some(pt) = self.scan_expr_for_var_hint(cname, cbody)
            && !self.sema.types.is_unsized(pt)
            && !matches!(
                &receiver.kind,
                ExprKind::MethodCall(__mc)
                    if { let MethodCallExpr { method: rm, args: rargs, .. } = __mc.as_ref(); matches!(rm.as_str(), "and_then" | "map")
                        && rargs.len() == 1
                        && matches!(
                            &rargs[0].kind,
                            ExprKind::Closure { body: rbody, .. }
                                if (rm == "and_then" && !self.expr_has_unbound_generic_ret(receiver))
                                    || (rm == "map"
                                        && !expr_needs_inference_hint(rbody)
                                        && !self.expr_has_unbound_generic_ret(rbody))
                        ) })
        {
            let cbody_is_option = method == "and_then" && {
                let mark = self.hint_env.len();
                self.hint_env.push((cname.clone(), Some(pt)));
                let is_opt = self.quick_infer_expr_ty(cbody).is_some_and(|ct| {
                    self.sema
                        .mono_type_origin
                        .get(&ct)
                        .is_some_and(|(gid, _)| Some(*gid) == self.sema.core_option_gid())
                });
                self.hint_env.truncate(mark);
                is_opt
            };
            if (self.receiver_is_option_like(receiver)
                || cbody_is_option
                || expected.is_some_and(|et| {
                    self.sema
                        .mono_type_origin
                        .get(&et)
                        .is_some_and(|(gid, _)| Some(*gid) == self.sema.core_option_gid())
                }))
                && let Some(opt_gid) = self.sema.core_option_gid()
                && let Ok(ot) =
                    self.sema
                        .instantiate_generic_type_mono(opt_gid, vec![MonoArg::Type(pt)], span)
            {
                recv_exp = Some(ot);
            } else if !self.receiver_is_option_like(receiver) && !cbody_is_option {
                let err_ty_opt = expected
                    .and_then(|et| match self.sema.types.get(et) {
                        TypeKind::Enum(en) => en
                            .variants
                            .iter()
                            .find(|v| v.name == "Err" && v.fields.len() == 1)
                            .map(|v| v.fields[0].ty),
                        _ => None,
                    })
                    .or_else(|| {
                        let ExprKind::Call { callee, .. } = &receiver.kind else {
                            return None;
                        };
                        let ExprKind::Path { segs, .. } = &callee.kind else {
                            return None;
                        };
                        let gfid = self.sema.resolve_generic_fn_path(segs, self.mod_id)?;
                        let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
                        let ret_te = tpl.decl.ret.as_ref()?;
                        let (umod, exp_rt) =
                            self.expand_type_alias_for_unify(tpl.mod_id, ret_te.clone());
                        let TypeExprKind::Path {
                            segs: rsegs,
                            args: rargs,
                        } = &exp_rt.kind
                        else {
                            return None;
                        };
                        if rargs.len() != 2
                            || self
                                .sema
                                .resolve_generic_type_path(rsegs, umod)
                                .map(|g| self.unwrap_generic_type_alias(g))
                                != self.sema.core_result_gid()
                        {
                            return None;
                        }
                        if let GenericArg::Type(err_te) = &rargs[1] {
                            self.sema.resolve_type(err_te, umod, None).ok()
                        } else {
                            None
                        }
                    });
                if let Some(err_ty) = err_ty_opt
                    && let Some(res_gid) = self.sema.core_result_gid()
                    && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                        res_gid,
                        vec![MonoArg::Type(pt), MonoArg::Type(err_ty)],
                        span,
                    )
                {
                    recv_exp = Some(rt);
                    if map_recv_try_ok.is_none() {
                        map_recv_try_ok = Some(pt);
                    }
                } else if map_recv_try_ok.is_none()
                    && matches!(
                        &receiver.kind,
                        ExprKind::MethodCall(__mc)
                            if { let MethodCallExpr { method: rm, .. } = __mc.as_ref(); matches!(rm.as_str(), "map_err" | "try_into" | "or_else") })
                {
                    map_recv_try_ok = Some(pt);
                }
            }
        }
        if recv_exp.is_none()
            && method == "map"
            && args.len() == 1
            && let ExprKind::MethodCall(__mc) = &receiver.kind
            && let MethodCallExpr {
                receiver: inner_r,
                method: inner_m,
                ty_args: inner_ta,
                ..
            } = __mc.as_ref()
            && inner_ta.is_empty()
            && let ExprKind::Closure {
                params: cparams,
                body: cbody,
                ..
            } = &args[0].kind
            && cparams.len() == 1
            && cparams[0].ty.is_none()
            && let PatKind::Ident {
                name: ename,
                subpat: None,
                ..
            } = &cparams[0].pat.kind
            && let Some(raw_obj_ty) = self.quick_infer_expr_ty(inner_r)
        {
            fn find_iter_closure_param_ty(var: &str, e: &Expr) -> Option<TypeExpr> {
                match &e.kind {
                    ExprKind::MethodCall(__mc) => {
                        let MethodCallExpr {
                            receiver,
                            method,
                            args,
                            ..
                        } = __mc.as_ref();
                        if super::super::is_var_path(receiver, var)
                            && matches!(
                                method.as_str(),
                                "map" | "flat_map" | "filter_map" | "for_each"
                            )
                            && args.len() == 1
                            && let ExprKind::Closure { params, .. } = &args[0].kind
                            && params.len() == 1
                            && let Some(pte) = &params[0].ty
                            && !super::super::ast_util::type_expr_has_infer(pte)
                        {
                            return Some(pte.clone());
                        }
                        find_iter_closure_param_ty(var, receiver)
                    }
                    ExprKind::Block { block, .. } => block
                        .tail
                        .as_deref()
                        .and_then(|t| find_iter_closure_param_ty(var, t)),
                    _ => None,
                }
            }
            if let Some(elem_te) = find_iter_closure_param_ty(ename, cbody)
                && let Ok(elem_ty) = self.sema.resolve_type(&elem_te, self.mod_id, self.self_ty)
            {
                let obj_ty = self
                    .sema
                    .types
                    .deref_inner(raw_obj_ty)
                    .unwrap_or(raw_obj_ty);
                if let Some((_, imp_sub, fdecl, _, fn_mod, _)) = self
                    .sema
                    .find_generic_impl_method(obj_ty, inner_m)
                    .or_else(|| self.sema.find_trait_impl_method(obj_ty, inner_m, None))
                    && fdecl.generics.len() == 1
                    && let Some(GenericParam::Type(__tp)) = fdecl.generics.first()
                    && let TypeGenericParam { name: gname, .. } = __tp.as_ref()
                    && let Some(ret_te) = &fdecl.ret
                    && let TypeExprKind::Path {
                        segs: rsegs,
                        args: rargs,
                    } = &ret_te.kind
                    && rargs.len() == 1
                    && let GenericArg::Type(inner_ret_te) = &rargs[0]
                    && self
                        .sema
                        .resolve_generic_type_path(rsegs, fn_mod)
                        .map(|g| self.unwrap_generic_type_alias(g))
                        == self.sema.core_option_gid()
                    && let Some(it_tid) = self.sema.core_trait_id("iter", "Iterator")
                {
                    let cands: Vec<TypeId> = match self.sema.types.deref_inner(elem_ty) {
                        Some(di) if !self.sema.types.is_unsized(di) => vec![di, elem_ty],
                        _ => vec![elem_ty],
                    };
                    for cand_t in cands {
                        let mut sub_t = BTreeMap::new();
                        sub_t.insert(gname.clone(), cand_t);
                        if let Some(iter_ty) = self.try_resolve_under(
                            inner_ret_te,
                            fn_mod,
                            Some(obj_ty),
                            Some(&imp_sub),
                            &sub_t,
                            &BTreeMap::new(),
                        ) && self.sema.resolve_assoc_type(iter_ty, Some(it_tid), "Item")
                            == Some(elem_ty)
                            && let Some(opt_gid) = self.sema.core_option_gid()
                            && let Ok(opt_iter) = self.sema.instantiate_generic_type_mono(
                                opt_gid,
                                vec![MonoArg::Type(iter_ty)],
                                span,
                            )
                        {
                            recv_exp = Some(opt_iter);
                            break;
                        }
                    }
                }
            }
        }
        if recv_exp.is_none()
            && method == "map"
            && args.len() == 1
            && let ExprKind::Array(elems) = &receiver.kind
            && !elems.is_empty()
            && elems.iter().all(is_untyped_int_expr)
        {
            let elem_hint = match &args[0].kind {
                ExprKind::Closure {
                    params: cparams,
                    body: cbody,
                    ..
                } if cparams.len() == 1 => {
                    if let PatKind::Ident {
                        name: pname,
                        subpat: None,
                        ..
                    } = &cparams[0].pat.kind
                    {
                        self.scan_expr_for_var_hint(pname, cbody)
                    } else {
                        None
                    }
                }
                ExprKind::Path { segs, args: __pa }
                    if __pa.parent_ty_args().is_empty() && __pa.ty_args().is_empty() =>
                {
                    if segs.len() == 1
                        && let Some((_, lty)) = self.lookup_local(&segs[0])
                    {
                        self.sema
                            .closures
                            .get(&lty)
                            .and_then(|ci| (ci.params.len() == 1).then(|| ci.params[0]))
                            .or_else(|| match self.sema.types.get(lty) {
                                TypeKind::FnPtr(fp) if fp.params.len() == 1 => Some(fp.params[0]),
                                _ => None,
                            })
                    } else {
                        self.sema
                            .resolve_fn_path(segs, self.mod_id, self.self_ty)
                            .and_then(|fid| {
                                let ps = &self.sema.fn_sigs[fid.0 as usize].params;
                                (ps.len() == 1).then(|| ps[0])
                            })
                            .or_else(|| {
                                self.sema
                                    .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                                    .and_then(|(ety, vi)| match self.sema.types.get(ety) {
                                        TypeKind::Enum(et) if et.variants[vi].fields.len() == 1 => {
                                            Some(et.variants[vi].fields[0].ty)
                                        }
                                        _ => None,
                                    })
                            })
                            .or_else(|| {
                                self.sema
                                    .resolve_type_path(segs, self.mod_id, self.self_ty)
                                    .and_then(|st_ty| match self.sema.types.get(st_ty) {
                                        TypeKind::Struct(st)
                                            if st.is_tuple && st.fields.len() == 1 =>
                                        {
                                            Some(st.fields[0].ty)
                                        }
                                        _ => None,
                                    })
                            })
                    }
                }
                _ => None,
            };
            if let Some(et) = elem_hint
                && self.sema.types.is_int(et)
            {
                recv_exp = Some(self.sema.types.intern_array(et, elems.len() as u64));
            }
        }
        if recv_exp.is_none()
            && method == "try_into"
            && args.is_empty()
            && let Some(exp_ty) = expected
            && let Some(ok_ty) = {
                if let TypeKind::Enum(et) = self.sema.types.get(exp_ty)
                    && let Some(ok_v) = et
                        .variants
                        .iter()
                        .find(|v| v.name == "Ok" && v.fields.len() == 1)
                {
                    Some(ok_v.fields[0].ty)
                } else {
                    None
                }
            }
            && let Some(box_inner) = self.sema.box_inner_ty(ok_ty)
            && let TypeKind::Array { elem, .. } = self.sema.types.get(box_inner).clone()
            && let Some(bgid) = self.sema.mono_type_origin.get(&ok_ty).map(|(g, _)| *g)
        {
            let sl = self.sema.types.intern_slice(elem);
            if let Ok(bsl) =
                self.sema
                    .instantiate_generic_type_mono(bgid, vec![MonoArg::Type(sl)], span)
            {
                recv_exp = Some(bsl);
            }
        }
        if recv_exp.is_none()
            && method == "into_boxed_slice"
            && args.is_empty()
            && let Some(exp_ty) = expected
            && let Some(box_inner) = self.sema.box_inner_ty(exp_ty)
            && let TypeKind::Slice(elem) = self.sema.types.get(box_inner).clone()
            && let Some(vgid) = self.sema.core_vec_gid()
            && let Ok(vty) =
                self.sema
                    .instantiate_generic_type_mono(vgid, vec![MonoArg::Type(elem)], span)
        {
            recv_exp = Some(vty);
        }
        if recv_exp.is_none()
            && matches!(method, "iter" | "iter_mut" | "into_iter")
            && args.is_empty()
            && matches!(&receiver.kind, ExprKind::Array(es) if es.is_empty())
            && let Some(exp_ty) = expected
            && let Some((egid, emargs)) = self.sema.mono_type_origin.get(&exp_ty).cloned()
            && matches!(
                self.sema.generic_types[egid.0 as usize].name.as_str(),
                "SliceIter" | "SliceIterMut" | "ArrayIntoIter" | "Iter" | "IterMut"
            )
            && let Some(&MonoArg::Type(elem)) = emargs.first()
        {
            recv_exp = Some(self.sema.types.intern_array(elem, 0));
        }
        if recv_exp.is_none()
            && method == "into_iter"
            && args.is_empty()
            && let Some(exp_ty) = expected
            && let Some((egid, emargs)) = self.sema.mono_type_origin.get(&exp_ty).cloned()
            && self.sema.generic_types[egid.0 as usize].name == "VecIntoIter"
            && let Some(&MonoArg::Type(elem)) = emargs.first()
            && let Some(vgid) = self.sema.core_vec_gid()
            && let Ok(vty) =
                self.sema
                    .instantiate_generic_type_mono(vgid, vec![MonoArg::Type(elem)], span)
        {
            recv_exp = Some(vty);
        }
        if recv_exp.is_none()
            && matches!(method, "or" | "or_else" | "xor" | "filter" | "inspect")
            && (is_bare_none_path(receiver)
                || expr_needs_inference_hint(receiver)
                || self.expr_has_unbound_generic_ret(receiver))
        {
            // `Result::or` / `Result::or_else` change the error type `E -> F`,
            // so do not forward a `Result<T, F>` expected type to the receiver.
            let forward_exp = expected.filter(|&et| {
                !(matches!(method, "or" | "or_else")
                    && self
                        .sema
                        .mono_type_origin
                        .get(&et)
                        .is_some_and(|(gid, _)| Some(*gid) == self.sema.core_result_gid()))
            });
            recv_exp = forward_exp.or_else(|| {
                if matches!(method, "or" | "xor") {
                    args.first().and_then(|a| self.quick_infer_expr_ty(a))
                } else {
                    None
                }
            });
        }
        if recv_exp.is_none()
            && matches!(method, "cloned" | "copied")
            && args.is_empty()
            && let Some(exp_ty) = expected
            && let Some((bgid, bmargs)) = self.sema.mono_type_origin.get(&exp_ty).cloned()
        {
            let bname = self.sema.generic_types[bgid.0 as usize].name.as_str();
            if matches!(bname, "Bound" | "Option")
                && bmargs.len() == 1
                && let MonoArg::Type(inner_t) = bmargs[0]
            {
                let ref_t = self.sema.types.intern_ref(false, inner_t);
                if let Ok(bt) =
                    self.sema
                        .instantiate_generic_type_mono(bgid, vec![MonoArg::Type(ref_t)], span)
                {
                    recv_exp = Some(bt);
                }
            } else if Some(bgid) == self.sema.core_result_gid()
                && bmargs.len() == 2
                && let MonoArg::Type(ok_t) = bmargs[0]
            {
                let ref_ok = self.sema.types.intern_ref(false, ok_t);
                if let Ok(rt) = self.sema.instantiate_generic_type_mono(
                    bgid,
                    vec![MonoArg::Type(ref_ok), bmargs[1].clone()],
                    span,
                ) {
                    recv_exp = Some(rt);
                }
            }
        }
        if recv_exp.is_none()
            && method == "transpose"
            && args.is_empty()
            && let Some(exp_ty) = expected
            && let TypeKind::Enum(et) = self.sema.types.get(exp_ty).clone()
        {
            if let (Some(ok_v), Some(err_v)) = (
                et.variants
                    .iter()
                    .find(|v| v.name == "Ok" && v.fields.len() == 1),
                et.variants
                    .iter()
                    .find(|v| v.name == "Err" && v.fields.len() == 1),
            ) && let TypeKind::Enum(inner_et) = self.sema.types.get(ok_v.fields[0].ty).clone()
                && let Some(some_v) = inner_et
                    .variants
                    .iter()
                    .find(|v| v.name == "Some" && v.fields.len() == 1)
                && let (Some(opt_gid), Some(res_gid)) =
                    (self.sema.core_option_gid(), self.sema.core_result_gid())
                && let Ok(res_ty) = self.sema.instantiate_generic_type_mono(
                    res_gid,
                    vec![
                        MonoArg::Type(some_v.fields[0].ty),
                        MonoArg::Type(err_v.fields[0].ty),
                    ],
                    span,
                )
                && let Ok(opt_res_ty) = self.sema.instantiate_generic_type_mono(
                    opt_gid,
                    vec![MonoArg::Type(res_ty)],
                    span,
                )
            {
                recv_exp = Some(opt_res_ty);
            } else if let Some(some_v) = et
                .variants
                .iter()
                .find(|v| v.name == "Some" && v.fields.len() == 1)
                && let TypeKind::Enum(inner_et) = self.sema.types.get(some_v.fields[0].ty).clone()
                && let (Some(ok_v), Some(err_v)) = (
                    inner_et
                        .variants
                        .iter()
                        .find(|v| v.name == "Ok" && v.fields.len() == 1),
                    inner_et
                        .variants
                        .iter()
                        .find(|v| v.name == "Err" && v.fields.len() == 1),
                )
                && let (Some(opt_gid), Some(res_gid)) =
                    (self.sema.core_option_gid(), self.sema.core_result_gid())
                && let Ok(opt_ty) = self.sema.instantiate_generic_type_mono(
                    opt_gid,
                    vec![MonoArg::Type(ok_v.fields[0].ty)],
                    span,
                )
                && let Ok(res_opt_ty) = self.sema.instantiate_generic_type_mono(
                    res_gid,
                    vec![MonoArg::Type(opt_ty), MonoArg::Type(err_v.fields[0].ty)],
                    span,
                )
            {
                recv_exp = Some(res_opt_ty);
            }
        }
        if recv_exp.is_none()
            && let Some(exp_ty) = expected
            && let ExprKind::Call {
                callee: rcallee,
                args: rargs,
            } = &receiver.kind
            && let ExprKind::Path {
                segs: rsegs,
                args: __pa,
            } = &rcallee.kind
            && rsegs.len() >= 2
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
            && let Some(raw_gid) = self
                .sema
                .resolve_generic_type_path(&rsegs[..rsegs.len() - 1], self.mod_id)
        {
            let eff_gid = self.unwrap_generic_type_alias(raw_gid);
            let ctor_name = rsegs.last().unwrap().as_str();
            if let Some((_, m_imp, m_fdecl, _)) = self
                .sema
                .find_generic_impl_for_type_template(eff_gid, method)
                && let Some(ref m_ret_te) = m_fdecl.ret
                && let Some((_, c_imp, c_fdecl, _)) = self
                    .sema
                    .find_generic_impl_for_type_template(eff_gid, ctor_name)
                && let TypeExprKind::Path {
                    args: ref m_targs, ..
                } = m_imp.block.target.kind
                && let TypeExprKind::Path {
                    args: ref c_targs, ..
                } = c_imp.block.target.kind
                && m_targs.len() == c_targs.len()
            {
                let mut m_all_gens = m_imp.block.generics.clone();
                m_all_gens.extend(m_fdecl.generics.iter().cloned());
                let mut m_inf_t = BTreeMap::new();
                let mut m_inf_c = BTreeMap::new();
                self.sema.unify_type_expr(
                    m_ret_te,
                    exp_ty,
                    &m_all_gens,
                    &mut m_inf_t,
                    &mut m_inf_c,
                    m_imp.mod_id,
                    None,
                );
                let mut c_inf_t = BTreeMap::new();
                let mut c_inf_c = BTreeMap::new();
                for (m_ga, c_ga) in m_targs.iter().zip(c_targs.iter()) {
                    if let (GenericArg::Type(m_te), GenericArg::Type(c_te)) = (m_ga, c_ga)
                        && let Some(mt) = self.try_resolve_under(
                            m_te,
                            m_imp.mod_id,
                            None,
                            None,
                            &m_inf_t,
                            &m_inf_c,
                        )
                    {
                        self.sema.unify_type_expr(
                            c_te,
                            mt,
                            &c_imp.block.generics,
                            &mut c_inf_t,
                            &mut c_inf_c,
                            c_imp.mod_id,
                            None,
                        );
                    }
                }
                for (cp, ca) in c_fdecl.params.iter().zip(rargs.iter()) {
                    if let FnParam::Typed { ty: pte, .. } = cp
                        && let Some(aty) = self.quick_infer_expr_ty(ca)
                    {
                        self.sema.unify_type_expr(
                            pte,
                            aty,
                            &c_imp.block.generics,
                            &mut c_inf_t,
                            &mut c_inf_c,
                            c_imp.mod_id,
                            None,
                        );
                    }
                }
                if !c_inf_t.is_empty() {
                    let mut subst = SubstEnv {
                        types: c_inf_t,
                        consts: c_inf_c,
                        ..SubstEnv::default()
                    };
                    self.sema.bind_generic_trait_bound_args(
                        &c_imp.block.generics,
                        c_imp.mod_id,
                        None,
                        &mut subst,
                    );
                    self.sema.push_subst(subst);
                    let target_res = self
                        .sema
                        .resolve_type(&c_imp.block.target, c_imp.mod_id, None)
                        .ok();
                    self.sema.pop_subst();
                    if let Some(tty) = target_res {
                        recv_exp = Some(tty);
                    }
                }
            }
        }
        // Chained builder with unbound generic method return inferred from a closure argument's
        // return type (e.g. `chipset_builder.arc_mutex_device(name).on_pci_bus(..).add(|s| ...)`).
        if recv_exp.is_none()
            && args.len() == 1
            && let ExprKind::Closure { body: cbody, .. } = &args[0].kind
            && matches!(receiver.kind, ExprKind::MethodCall(_))
            && let Some(cbody_ty) = match &cbody.kind {
                ExprKind::Async(__ae) => {
                    let AsyncExpr { body, .. } = __ae.as_ref();
                    let blk_expr = Expr {
                        kind: ExprKind::Block {
                            label: None,
                            is_unsafe: false,
                            block: Box::new(body.clone()),
                        },
                        span: cbody.span,
                    };
                    self.quick_infer_expr_ty(&blk_expr)
                }
                _ => self.quick_infer_expr_ty(cbody),
            }
        {
            let mut root_call = receiver;
            for _ in 0..8 {
                if let ExprKind::MethodCall(__mc) = &root_call.kind
                    && let MethodCallExpr {
                        receiver: inner_r,
                        method: cur_m,
                        ..
                    } = __mc.as_ref()
                    && !matches!(
                        cur_m.as_str(),
                        "and_then" | "map" | "flat_map" | "filter_map" | "or_else" | "map_err"
                    )
                    && matches!(inner_r.kind, ExprKind::MethodCall(_))
                    && self.expr_has_unbound_generic_ret(inner_r)
                {
                    root_call = inner_r;
                } else {
                    break;
                }
            }
            if let ExprKind::MethodCall(__mc) = &root_call.kind
                && let MethodCallExpr {
                    receiver: r_obj,
                    method: r_method,
                    ty_args: r_ta,
                    ..
                } = __mc.as_ref()
                && r_ta.is_empty()
                && self.expr_has_unbound_generic_ret(root_call)
                && let Some(r_obj_ty) = self.quick_infer_expr_ty(r_obj)
            {
                let r_obj_base = self.sema.types.deref_inner(r_obj_ty).unwrap_or(r_obj_ty);
                if let Some((_, r_imp_subst, r_fdecl, _, r_imp_mod, _)) =
                    self.sema.find_generic_impl_method(r_obj_base, r_method)
                    && let Some(ref r_ret_te) = r_fdecl.ret
                    && let TypeExprKind::Path {
                        segs: ret_segs,
                        args: ret_args,
                    } = &r_ret_te.kind
                    && let Some(raw_ret_gid) =
                        self.sema.resolve_generic_type_path(ret_segs, r_imp_mod)
                {
                    let eff_ret_gid = self.unwrap_generic_type_alias(raw_ret_gid);
                    if let Some((_, m_imp, m_fdecl, _)) = self
                        .sema
                        .find_generic_impl_for_type_template(eff_ret_gid, method)
                        && let Some(FnParam::Typed { ty: p1_te, .. }) = m_fdecl.params.get(1)
                    {
                        let fn_ret_te = match &p1_te.kind {
                            TypeExprKind::ImplFn(fb) => fb.ret.as_deref(),
                            TypeExprKind::Path {
                                segs: psegs,
                                args: pargs,
                            } if psegs.len() == 1 && pargs.is_empty() => {
                                m_fdecl.generics.iter().find_map(|gp| match gp {
                                    GenericParam::Type(__tp)
                                        if let TypeGenericParam {
                                            name: fn_p,
                                            fn_bound: Some(fb),
                                            ..
                                        } = __tp.as_ref()
                                            && fn_p == &psegs[0] =>
                                    {
                                        fb.ret.as_deref()
                                    }
                                    _ => None,
                                })
                            }
                            _ => None,
                        };
                        if let Some(fb_ret_te) = fn_ret_te {
                            let mut m_all_gens = m_imp.block.generics.clone();
                            m_all_gens.extend(m_fdecl.generics.iter().cloned());
                            let mut m_inf_t = BTreeMap::new();
                            let mut m_inf_c = BTreeMap::new();
                            self.sema.unify_type_expr(
                                fb_ret_te,
                                cbody_ty,
                                &m_all_gens,
                                &mut m_inf_t,
                                &mut m_inf_c,
                                m_imp.mod_id,
                                None,
                            );
                            let mut r_subst = r_imp_subst;
                            if let TypeExprKind::Path {
                                args: ref m_targs, ..
                            } = m_imp.block.target.kind
                            {
                                let mut resolved_m_args: Vec<Option<TypeId>> = Vec::new();
                                for ga in m_targs {
                                    if let GenericArg::Type(te) = ga {
                                        resolved_m_args.push(self.try_resolve_under(
                                            te,
                                            m_imp.mod_id,
                                            None,
                                            None,
                                            &m_inf_t,
                                            &m_inf_c,
                                        ));
                                    }
                                }
                                let unbound_r_names: Vec<String> = r_fdecl
                                    .generics
                                    .iter()
                                    .filter_map(|gp| match gp {
                                        GenericParam::Type(__tp)
                                            if let TypeGenericParam { name, .. } =
                                                __tp.as_ref()
                                                && !r_subst.types.contains_key(name) =>
                                        {
                                            Some(name.clone())
                                        }
                                        _ => None,
                                    })
                                    .collect();
                                let mut bound_any_unbound = false;
                                if unbound_r_names.len() == 1 {
                                    let inferred_t = resolved_m_args.into_iter().flatten().next();
                                    if let Some(it) = inferred_t {
                                        r_subst.types.insert(unbound_r_names[0].clone(), it);
                                        bound_any_unbound = true;
                                    }
                                } else {
                                    for (r_ga, m_opt) in ret_args.iter().zip(resolved_m_args.iter())
                                    {
                                        if let (
                                            GenericArg::Type(TypeExpr {
                                                kind: TypeExprKind::Path { segs, args: pa },
                                                ..
                                            }),
                                            Some(mt),
                                        ) = (r_ga, m_opt)
                                            && segs.len() == 1
                                            && pa.is_empty()
                                            && unbound_r_names.contains(&segs[0])
                                        {
                                            r_subst.types.insert(segs[0].clone(), *mt);
                                            bound_any_unbound = true;
                                        }
                                    }
                                }
                                if !bound_any_unbound {
                                    r_subst.types.clear();
                                }
                            }
                            if !r_subst.types.is_empty() {
                                self.sema.push_subst(r_subst);
                                let res_ty = self
                                    .sema
                                    .resolve_type(r_ret_te, r_imp_mod, Some(r_obj_base))
                                    .ok();
                                self.sema.pop_subst();
                                if let Some(rt) = res_ty {
                                    recv_exp = Some(rt);
                                }
                            }
                        }
                    }
                }
            }
        }
        // Forward `expected` through `Self`-returning fluent builder methods when the receiver
        // has an unbound generic return type (e.g. `builder.arc_mutex_device(..).on_pci_bus(..)`
        // or `Canvas::default().background_color(...).x_bounds(...)`).
        if recv_exp.is_none()
            && let Some(exp_ty) = expected
            && matches!(
                receiver.kind,
                ExprKind::MethodCall(_) | ExprKind::Call { .. }
            )
            && ({
                let mut r_cur = receiver;
                while let ExprKind::MethodCall(__mc) = &r_cur.kind
                    && let MethodCallExpr { receiver: ir, .. } = __mc.as_ref()
                {
                    r_cur = ir;
                }
                self.expr_has_unbound_generic_ret(receiver)
                    || self.expr_has_unbound_generic_ret(r_cur)
                    || matches!(
                        &r_cur.kind,
                        ExprKind::Call { callee, args: rargs }
                            if rargs.is_empty()
                                && matches!(
                                    &callee.kind,
                                    ExprKind::Path { segs, args: __pa }
                                        if segs.len() >= 2
                                            && __pa.parent_ty_args().is_empty()
                                            && __pa.ty_args().is_empty()
                                            && segs.last().map(String::as_str) == Some("default")
                                )
                    )
            })
            && let Some((_, imp_subst, bfdecl, _, fn_mod, _)) =
                self.sema.find_generic_impl_method(exp_ty, method)
            && let Some(ref ret_te) = bfdecl.ret
            && (matches!(
                &ret_te.kind,
                TypeExprKind::Path { segs, args: ra }
                    if segs.len() == 1 && ra.is_empty() && segs[0] == "Self"
            ) || self.try_resolve_under(
                ret_te,
                fn_mod,
                Some(exp_ty),
                Some(&imp_subst),
                &BTreeMap::new(),
                &BTreeMap::new(),
            ) == Some(exp_ty))
        {
            recv_exp = Some(exp_ty);
        }
        if recv_exp.is_none()
            && matches!(method, "as_ref" | "as_mut")
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let TypeKind::Ref {
                inner: exp_inner, ..
            } = *self.sema.types.get(exp_ty)
            && !self.sema.types.is_unsized(exp_inner)
            && self.expr_has_unbound_generic_ret(receiver)
            && let ExprKind::MethodCall(__mc) = &receiver.kind
            && let MethodCallExpr {
                receiver: mr,
                method: mm,
                ty_args: mta,
                ..
            } = __mc.as_ref()
            && mta.is_empty()
            && let Some(mr_ty) = self.quick_infer_expr_ty(mr)
            && let Some((_, _, mfdecl, _, mfn_mod, _)) = {
                let mut cur_d = self.sema.types.deref_inner(mr_ty).unwrap_or(mr_ty);
                let mut found = self
                    .sema
                    .find_generic_impl_method(cur_d, mm)
                    .or_else(|| self.sema.find_trait_impl_method(cur_d, mm, None));
                if found.is_none()
                    && let Some(deref_tid) = self.sema.core_trait_id("ops", "Deref")
                {
                    for _ in 0..4 {
                        let Some(dt) =
                            self.sema
                                .resolve_assoc_type(cur_d, Some(deref_tid), "Target")
                        else {
                            break;
                        };
                        let dt_inner = self.sema.types.deref_inner(dt).unwrap_or(dt);
                        if dt_inner == cur_d {
                            break;
                        }
                        cur_d = dt_inner;
                        if let Some(m) = self
                            .sema
                            .find_generic_impl_method(cur_d, mm)
                            .or_else(|| self.sema.find_trait_impl_method(cur_d, mm, None))
                        {
                            found = Some(m);
                            break;
                        }
                    }
                }
                found
            }
            && let Some(TypeExpr {
                kind: TypeExprKind::Path { segs: rsegs, .. },
                ..
            }) = &mfdecl.ret
            && let Some(nn_gid) = self
                .sema
                .resolve_generic_type_path(rsegs, mfn_mod)
                .map(|g| self.unwrap_generic_type_alias(g))
            && self.sema.generic_types[nn_gid.0 as usize].name == "NonNull"
            && let Ok(nn_ty) = self.sema.instantiate_generic_type_mono(
                nn_gid,
                vec![MonoArg::Type(exp_inner)],
                span,
            )
        {
            recv_exp = Some(nn_ty);
        }
        // `ptr_fn(...).write(val)` where `ptr_fn(...)` returns `NonNull<T>` (or `*mut T`):
        // infer `T` from `val` (e.g. `instance.vmctx_plus_offset_raw(...).write(VmPtr::from(ptr))`).
        if recv_exp.is_none()
            && method == "write"
            && ty_args.is_empty()
            && args.len() == 1
            && let ExprKind::MethodCall(__mc) = &receiver.kind
            && let MethodCallExpr {
                receiver: mrecv,
                method: mname,
                ty_args: mta,
                ..
            } = __mc.as_ref()
            && mta.is_empty()
            && let Some(val_ty) = self.quick_infer_expr_ty(&args[0]).or_else(|| {
                let ExprKind::Call {
                    callee: fc,
                    args: fa,
                } = &args[0].kind
                else {
                    return None;
                };
                if fa.len() != 1 {
                    return None;
                }
                let ExprKind::Path {
                    segs: fsegs,
                    args: __pa,
                } = &fc.kind
                else {
                    return None;
                };
                let fpta = __pa.parent_ty_args();
                let fta = __pa.ty_args();
                if fsegs.len() < 2
                    || !fpta.is_empty()
                    || !fta.is_empty()
                    || fsegs.last().map(String::as_str) != Some("from")
                {
                    return None;
                }
                let target_gid = self
                    .sema
                    .resolve_generic_type_path(&fsegs[..fsegs.len() - 1], self.mod_id)
                    .map(|g| self.unwrap_generic_type_alias(g))?;
                let src_ty = self.quick_infer_expr_ty(&fa[0])?;
                let from_tid = self.sema.core_trait_id("convert", "From")?;
                self.sema.sync_trait_impl_index();
                let cands = self
                    .sema
                    .trait_impls_by_trait_head
                    .get(&(
                        from_tid,
                        crate::rust::sema::ImplTargetHead::Generic(target_gid),
                    ))
                    .cloned()
                    .unwrap_or_default();
                for imp_idx in cands {
                    let imp_mod = self.sema.trait_impls[imp_idx].mod_id;
                    let blk = alloc::rc::Rc::clone(&self.sema.trait_impls[imp_idx].block);
                    let Some(GenericArg::Type(from_te)) =
                        blk.trait_path.as_ref().and_then(|(_, ta)| ta.first())
                    else {
                        continue;
                    };
                    let mut fi_t = BTreeMap::new();
                    let mut fi_c = BTreeMap::new();
                    self.sema.unify_type_expr(
                        from_te,
                        src_ty,
                        &blk.generics,
                        &mut fi_t,
                        &mut fi_c,
                        imp_mod,
                        None,
                    );
                    if let Some(res_ty) =
                        self.try_resolve_under(&blk.target, imp_mod, None, None, &fi_t, &fi_c)
                    {
                        return Some(res_ty);
                    }
                }
                None
            })
            && !self.sema.types.is_unsized(val_ty)
            && let Some(mrecv_ty) = self.quick_infer_expr_ty(mrecv)
            && let Some((mfn_ret, mfn_mod)) = {
                let mut mrecv_cur = mrecv_ty;
                let mut found = None;
                for _ in 0..4 {
                    let next_opt = self
                        .sema
                        .find_generic_impl_method(mrecv_cur, mname)
                        .map(|(_, _, fd, _, mm, _)| (fd.ret, mm))
                        .or_else(|| {
                            self.sema
                                .find_trait_impl_method(mrecv_cur, mname, None)
                                .map(|(_, _, fd, _, mm, _)| (fd.ret, mm))
                        })
                        .or_else(|| {
                            self.sema
                                .get_inherent_method(mrecv_cur, mname)
                                .and_then(|fid| {
                                    self.sema.pending_fns.iter().find_map(|pf| {
                                        (pf.fn_id == fid).then(|| (pf.decl.ret.clone(), pf.mod_id))
                                    })
                                })
                        });
                    if next_opt.is_some() {
                        found = next_opt;
                        break;
                    }
                    let next_cur = self
                        .sema
                        .types
                        .deref_inner(mrecv_cur)
                        .or_else(|| self.peek_deref_target_ty(mrecv_cur));
                    match next_cur {
                        Some(nc) if nc != mrecv_cur => mrecv_cur = nc,
                        _ => break,
                    }
                }
                found
            }
            && let Some(TypeExpr {
                kind:
                    TypeExprKind::Path {
                        segs: rsegs,
                        args: rargs,
                    },
                ..
            }) = mfn_ret
            && rargs.len() == 1
            && let Some(nn_gid) = self
                .sema
                .resolve_generic_type_path(&rsegs, mfn_mod)
                .map(|g| self.unwrap_generic_type_alias(g))
            && self.sema.generic_types[nn_gid.0 as usize].name == "NonNull"
            && let Ok(nn_ty) =
                self.sema
                    .instantiate_generic_type_mono(nn_gid, vec![MonoArg::Type(val_ty)], span)
        {
            recv_exp = Some(nn_ty);
        }
        if recv_exp.is_none()
            && let Some(exp_ty) = expected
            && matches!(
                &receiver.kind,
                ExprKind::MethodCall(_) | ExprKind::Path { .. } | ExprKind::Call { .. }
            )
            && !matches!(
                method,
                "unwrap"
                    | "expect"
                    | "unwrap_or"
                    | "unwrap_or_else"
                    | "unwrap_or_default"
                    | "ok"
                    | "err"
                    | "map"
                    | "and_then"
                    | "or_else"
                    | "map_err"
                    | "ok_or"
                    | "ok_or_else"
                    | "ok_or_raise"
                    | "context"
                    | "with_context"
                    | "into"
                    | "try_into"
                    | "as_ref"
                    | "as_mut"
                    | "collect"
                    | "next"
                    | "cast"
                    | "cast_const"
                    | "cast_mut"
            )
            && ({
                let mut r_cur = receiver;
                while let ExprKind::MethodCall(__mc) = &r_cur.kind
                    && let MethodCallExpr { receiver: ir, .. } = __mc.as_ref()
                {
                    r_cur = ir;
                }
                self.expr_has_unbound_generic_ret(receiver)
                    || self.expr_has_unbound_generic_ret(r_cur)
                    || matches!(
                        &receiver.kind,
                        ExprKind::MethodCall(__mc)
                            if { let MethodCallExpr { ty_args: rta, .. } = __mc.as_ref(); rta.iter().any(|ga| matches!(ga, GenericArg::Type(te) if super::super::type_expr_has_infer(te))) })
            })
        {
            let opt_gid = self.sema.core_option_gid();
            let res_gid = self.sema.core_result_gid();
            let arg_quick_tys: Vec<Option<TypeId>> =
                args.iter().map(|a| self.quick_infer_expr_ty(a)).collect();
            let mut recv_method_ref_ret: Option<bool> = None;
            let recv_call_ret_gid: Option<GenericTypeId> = if let ExprKind::Call { callee, .. } =
                &receiver.kind
                && let ExprKind::Path { segs, args: __pa } = &callee.kind
                && __pa.parent_ty_args().is_empty()
                && __pa.ty_args().is_empty()
                && let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id)
            {
                let gf = &self.sema.generic_fns[gfid.0 as usize];
                gf.decl.ret.as_ref().and_then(|rt| {
                    if let TypeExprKind::Path { segs: rsegs, .. } = &rt.kind {
                        self.sema
                            .resolve_generic_type_path(rsegs, gf.mod_id)
                            .map(|g| self.unwrap_generic_type_alias(g))
                    } else {
                        None
                    }
                })
            } else if let ExprKind::MethodCall(__mc) = &receiver.kind
                && let MethodCallExpr {
                    receiver: mrecv,
                    method: mname,
                    ty_args: mta,
                    ..
                } = __mc.as_ref()
                && mta.len() == 1
                && let GenericArg::Type(TypeExpr {
                    kind: TypeExprKind::Path { segs: tsegs, .. },
                    ..
                }) = &mta[0]
                && let Some(tgid) = self
                    .sema
                    .resolve_generic_type_path(tsegs, self.mod_id)
                    .map(|g| self.unwrap_generic_type_alias(g))
            {
                if let Some(mr_ty) = self.quick_infer_expr_ty(mrecv) {
                    let mr_base = self.sema.types.deref_inner(mr_ty).unwrap_or(mr_ty);
                    let ret_opt = self
                        .sema
                        .find_generic_impl_method(mr_base, mname)
                        .and_then(|(_, _, fd, ..)| fd.ret)
                        .or_else(|| {
                            self.sema
                                .find_trait_impl_method(mr_base, mname, None)
                                .and_then(|(_, _, fd, ..)| fd.ret)
                        });
                    if let Some(TypeExpr {
                        kind: TypeExprKind::Ref { mutable, .. },
                        ..
                    }) = ret_opt
                    {
                        recv_method_ref_ret = Some(mutable);
                    }
                }
                Some(tgid)
            } else {
                None
            };
            let mut matched_ty: Option<TypeId> = None;
            let mut ambiguous = false;
            self.sema.sync_generic_impl_index();
            if recv_call_ret_gid.is_some() {
                self.sema.sync_trait_impl_index();
            }
            let gi_cands: Vec<usize> = self
                .sema
                .generic_impl_method_index
                .get(method)
                .map(|v| {
                    let mut seen = Vec::new();
                    for &(gi, _) in v {
                        if !seen.contains(&gi) {
                            seen.push(gi);
                        }
                    }
                    seen
                })
                .unwrap_or_default();
            for gi in gi_cands {
                let (imp_mod, imp_gens, imp_target, fdecl) = {
                    let imp = &self.sema.generic_impls[gi];
                    if let TypeExprKind::Path { segs: isegs, .. } = &imp.block.target.kind
                        && let Some(igid) = self.sema.resolve_generic_type_path(isegs, imp.mod_id)
                    {
                        if Some(igid) == opt_gid || Some(igid) == res_gid {
                            continue;
                        }
                        if let Some(rgid) = recv_call_ret_gid
                            && self.unwrap_generic_type_alias(igid) != rgid
                            && !self.sema.trait_impl_assoc_by_head.contains_key(&(
                                String::from("Target"),
                                crate::rust::sema::ImplTargetHead::Generic(rgid),
                            ))
                        {
                            continue;
                        }
                    }
                    let Some(fd) = imp.block.items.iter().find_map(|it| match &it.kind {
                        ItemKind::Fn(f)
                            if f.name == method
                                && f.params.len() == args.len() + 1
                                && matches!(f.params.first(), Some(FnParam::SelfParam { .. })) =>
                        {
                            Some(f.clone())
                        }
                        _ => None,
                    }) else {
                        continue;
                    };
                    (
                        imp.mod_id,
                        imp.block.generics.clone(),
                        imp.block.target.clone(),
                        fd,
                    )
                };
                let Some(ref ret_te) = fdecl.ret else {
                    continue;
                };
                let ret_replaced =
                    super::super::ast_util::replace_self_type_expr(ret_te, &imp_target);
                let mut all_gens = imp_gens.clone();
                all_gens.extend(fdecl.generics.iter().cloned());
                let mut inf_t = BTreeMap::new();
                let mut inf_c = BTreeMap::new();
                self.sema.unify_type_expr(
                    &ret_replaced,
                    exp_ty,
                    &all_gens,
                    &mut inf_t,
                    &mut inf_c,
                    imp_mod,
                    None,
                );
                for (p, at_opt) in fdecl.params.iter().skip(1).zip(arg_quick_tys.iter()) {
                    if let FnParam::Typed { ty: pte, .. } = p
                        && let Some(at) = *at_opt
                    {
                        self.sema.unify_type_expr(
                            pte, at, &all_gens, &mut inf_t, &mut inf_c, imp_mod, None,
                        );
                    }
                }
                let mut subst = SubstEnv {
                    types: inf_t,
                    consts: inf_c,
                    ..SubstEnv::default()
                };
                for gp in &imp_gens {
                    if let GenericParam::Type(__tp) = gp
                        && let TypeGenericParam {
                            name,
                            default: Some(def_te),
                            ..
                        } = __tp.as_ref()
                        && !subst.types.contains_key(name)
                    {
                        self.sema.push_subst(subst.clone());
                        let def_r = self.sema.resolve_type(def_te, imp_mod, None).ok();
                        self.sema.pop_subst();
                        if let Some(dt) = def_r {
                            subst.types.insert(name.clone(), dt);
                        }
                    }
                }
                if let TypeExprKind::Path {
                    segs: tsegs,
                    args: targs,
                } = &imp_target.kind
                    && let Some(raw_tgid) = self.sema.resolve_generic_type_path(tsegs, imp_mod)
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
                            && !subst.types.contains_key(&ps[0])
                        {
                            self.sema.push_subst(subst.clone());
                            let def_r = self.sema.resolve_type(def_te, gt_mod, None).ok();
                            self.sema.pop_subst();
                            if let Some(dt) = def_r {
                                subst.types.insert(ps[0].clone(), dt);
                            }
                        }
                    }
                }
                let imp_where_tb = self.sema.generic_impls[gi].block.where_trait_bounds.clone();
                self.sema
                    .bind_generic_trait_bound_args(&imp_gens, imp_mod, None, &mut subst);
                self.sema.push_subst(subst.clone());
                let target_res = self.sema.resolve_type(&imp_target, imp_mod, None).ok();
                let bounds_ok = if let Some(tty) = target_res {
                    self.sema.satisfies_subst_bounds_for_self(
                        &subst,
                        &imp_gens,
                        imp_mod,
                        Some(tty),
                        0,
                    ) && self.sema.satisfies_where_trait_bounds(
                        &subst,
                        &imp_gens,
                        &imp_where_tb,
                        imp_mod,
                        Some(tty),
                        0,
                    )
                } else {
                    false
                };
                if !bounds_ok {
                    self.sema.pop_subst();
                    continue;
                }
                let mut args_compat = true;
                if let Some(tty) = target_res {
                    for (p, (a, at_opt)) in fdecl
                        .params
                        .iter()
                        .skip(1)
                        .zip(args.iter().zip(arg_quick_tys.iter()))
                    {
                        if let FnParam::Typed { ty: pte, .. } = p
                            && let Ok(pt) = self.sema.resolve_type(pte, imp_mod, Some(tty))
                        {
                            if is_untyped_int_expr(a) {
                                if !self.sema.types.is_int(pt) {
                                    args_compat = false;
                                    break;
                                }
                            } else if super::super::ast_util::is_untyped_float_expr(a) {
                                if !self.sema.types.is_float(pt) {
                                    args_compat = false;
                                    break;
                                }
                            } else if let Some(at) = *at_opt
                                && at != TY_NEVER
                            {
                                let pt_d = self.sema.types.deref_inner(pt);
                                let at_d = self.sema.types.deref_inner(at);
                                let compat = pt == at
                                    || pt_d == Some(at)
                                    || at_d == Some(pt)
                                    || (pt_d.is_some() && pt_d == at_d)
                                    || matches!(
                                        self.sema.types.get(pt),
                                        TypeKind::Ref { inner, .. }
                                            if matches!(
                                                self.sema.types.get(*inner),
                                                TypeKind::Slice(_)
                                                    | TypeKind::Str
                                                    | TypeKind::DynTrait(_)
                                            )
                                    )
                                    || (matches!(self.sema.types.get(pt), TypeKind::Ptr { .. })
                                        && matches!(
                                            self.sema.types.get(at),
                                            TypeKind::Ptr { .. } | TypeKind::Ref { .. }
                                        ))
                                    || self.sema.core_trait_id("ops", "Deref").is_some_and(
                                        |dtid| {
                                            let ai = at_d.unwrap_or(at);
                                            self.sema
                                                .resolve_assoc_type(ai, Some(dtid), "Target")
                                                .is_some_and(|dt| dt == pt || pt_d == Some(dt))
                                        },
                                    );
                                if !compat {
                                    args_compat = false;
                                    break;
                                }
                            }
                        }
                    }
                }
                let ret_compat = if let Some(tty) = target_res
                    && !crate::rust::sema::type_expr_has_impl_trait(&ret_replaced)
                {
                    if let Ok(rty) = self.sema.resolve_type(&ret_replaced, imp_mod, Some(tty)) {
                        let rty_d = self.sema.types.deref_inner(rty);
                        let exp_d = self.sema.types.deref_inner(exp_ty);
                        rty == exp_ty
                            || rty_d == Some(exp_ty)
                            || exp_d == Some(rty)
                            || (rty_d.is_some() && rty_d == exp_d)
                            || matches!(
                                (self.sema.types.get(rty), self.sema.types.get(exp_ty)),
                                (TypeKind::Ptr { .. }, TypeKind::Ptr { .. })
                                    | (TypeKind::Ref { .. }, TypeKind::Ptr { .. })
                            )
                            || matches!(
                                self.sema.types.get(exp_ty),
                                TypeKind::Ref { inner, .. }
                                    if matches!(
                                        self.sema.types.get(*inner),
                                        TypeKind::Slice(_)
                                            | TypeKind::Str
                                            | TypeKind::DynTrait(_)
                                    )
                            )
                            || self.sema.box_inner_ty(exp_ty).is_some_and(|bi| {
                                matches!(
                                    self.sema.types.get(bi),
                                    TypeKind::DynTrait(_) | TypeKind::Slice(_)
                                ) && self.sema.box_inner_ty(rty).is_some()
                            })
                    } else {
                        false
                    }
                } else {
                    true
                };
                self.sema.pop_subst();
                if !args_compat || !ret_compat {
                    continue;
                }
                if let Some(tty) = target_res {
                    if matched_ty.is_some_and(|prev| prev != tty) {
                        ambiguous = true;
                        break;
                    }
                    matched_ty = Some(tty);
                }
            }
            if !ambiguous && let Some(tty) = matched_ty {
                recv_exp = Some(
                    if let Some(is_mut) = recv_method_ref_ret
                        && !matches!(self.sema.types.get(tty), TypeKind::Ref { .. })
                    {
                        self.sema.types.intern_ref(is_mut, tty)
                    } else {
                        tty
                    },
                );
            }
            if recv_exp.is_none() {
                let mut tr_matched: Option<TypeId> = None;
                let mut tr_ambig = false;
                let n_traits = self.sema.traits.len();
                let self_param_te = TypeExpr {
                    kind: TypeExprKind::Path {
                        segs: vec![String::from("__RevSelf")],
                        args: ThinVec::new(),
                    },
                    span,
                };
                for tid_i in 0..n_traits {
                    let (tr_mod, tr_gens, fdecl) = {
                        let tr = &self.sema.traits[tid_i];
                        let Some(fd) = tr.decl.items.iter().find_map(|it| match it {
                            TraitItem::Fn(f)
                                if f.name == method
                                    && f.params.len() == args.len() + 1
                                    && matches!(
                                        f.params.first(),
                                        Some(FnParam::SelfParam { .. })
                                    ) =>
                            {
                                Some(f.clone())
                            }
                            _ => None,
                        }) else {
                            continue;
                        };
                        (tr.mod_id, tr.decl.generics.clone(), fd)
                    };
                    let Some(ref ret_te) = fdecl.ret else {
                        continue;
                    };
                    if !super::super::ast_util::type_expr_mentions_ident(ret_te, "Self") {
                        continue;
                    }
                    let ret_replaced =
                        super::super::ast_util::replace_self_type_expr(ret_te, &self_param_te);
                    let mut all_gens = vec![GenericParam::Type(Box::new(TypeGenericParam {
                        name: String::from("__RevSelf"),
                        trait_bounds: Vec::new(),
                        trait_bound_args: Vec::new(),
                        assoc_bounds: Vec::new(),
                        fn_bound: None,
                        default: None,
                        span,
                    }))];
                    all_gens.extend(tr_gens);
                    all_gens.extend(fdecl.generics.iter().cloned());
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    self.sema.unify_type_expr(
                        &ret_replaced,
                        exp_ty,
                        &all_gens,
                        &mut inf_t,
                        &mut inf_c,
                        tr_mod,
                        None,
                    );
                    if let Some(&tty) = inf_t.get("__RevSelf")
                        && !self.sema.types.is_unsized(tty)
                    {
                        if tr_matched.is_some_and(|prev| prev != tty) {
                            tr_ambig = true;
                            break;
                        }
                        tr_matched = Some(tty);
                    }
                }
                if !tr_ambig && let Some(tty) = tr_matched {
                    recv_exp = Some(tty);
                }
            }
        }
        if recv_exp.is_none()
            && !args.is_empty()
            && let ExprKind::Call {
                callee,
                args: cargs,
            } = &receiver.kind
            && let ExprKind::Path { segs, args: __pa } = &callee.kind
            && segs.len() >= 2
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
            && let Some(raw_gid) = self
                .sema
                .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
            && self.expr_has_unbound_generic_ret(receiver)
        {
            let eff_gid = self.unwrap_generic_type_alias(raw_gid);
            let ctor_name = segs[segs.len() - 1].as_str();
            let (gt_mod, gt_gens) = {
                let gt = &self.sema.generic_types[eff_gid.0 as usize];
                (gt.mod_id, gt.generics.clone())
            };
            let mut gt_types: BTreeMap<String, TypeId> = BTreeMap::new();
            let mut gt_consts: BTreeMap<String, (i128, TypeId)> = BTreeMap::new();
            self.sema.sync_generic_impl_index();
            let collect_gi = |name: &str| -> Vec<usize> {
                self.sema
                    .generic_impl_method_index
                    .get(name)
                    .map(|v| {
                        let mut seen = Vec::new();
                        for &(gi, _) in v {
                            if !seen.contains(&gi) {
                                seen.push(gi);
                            }
                        }
                        seen
                    })
                    .unwrap_or_default()
            };
            let ctor_gis = collect_gi(ctor_name);
            let meth_gis = collect_gi(method);
            let mut absorb = |gis: &[usize],
                              fn_name: &str,
                              expect_self: bool,
                              call_args: &[Expr],
                              exp_ret: Option<TypeId>|
             -> usize {
                let mut added = 0usize;
                for &gi in gis {
                    let (imp_mod, imp_gens, imp_target, fdecl) = {
                        let imp = &self.sema.generic_impls[gi];
                        let TypeExprKind::Path { segs: tsegs, .. } = &imp.block.target.kind else {
                            continue;
                        };
                        if self
                            .sema
                            .resolve_generic_type_path(tsegs, imp.mod_id)
                            .map(|g| self.unwrap_generic_type_alias(g))
                            != Some(eff_gid)
                        {
                            continue;
                        }
                        let want_len = call_args.len() + usize::from(expect_self);
                        let Some(fd) = imp.block.items.iter().find_map(|it| match &it.kind {
                            ItemKind::Fn(f)
                                if f.name == fn_name
                                    && f.params.len() == want_len
                                    && matches!(
                                        f.params.first(),
                                        Some(FnParam::SelfParam { .. })
                                    ) == expect_self =>
                            {
                                Some(f.clone())
                            }
                            _ => None,
                        }) else {
                            continue;
                        };
                        (
                            imp.mod_id,
                            imp.block.generics.clone(),
                            imp.block.target.clone(),
                            fd,
                        )
                    };
                    let mut all_gens = imp_gens.clone();
                    all_gens.extend(fdecl.generics.iter().cloned());
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    if let Some(exp_ty) = exp_ret
                        && let Some(ref ret_te) = fdecl.ret
                    {
                        let ret_rep =
                            super::super::ast_util::replace_self_type_expr(ret_te, &imp_target);
                        self.sema.unify_type_expr(
                            &ret_rep, exp_ty, &all_gens, &mut inf_t, &mut inf_c, imp_mod, None,
                        );
                    }
                    let skip_n = usize::from(expect_self);
                    for (p, a) in fdecl.params.iter().skip(skip_n).zip(call_args.iter()) {
                        if let FnParam::Typed { ty: pte, .. } = p
                            && let Some(at) = self.quick_infer_expr_ty(a)
                        {
                            self.sema.unify_type_expr(
                                pte, at, &all_gens, &mut inf_t, &mut inf_c, imp_mod, None,
                            );
                        }
                    }
                    let mut subst = SubstEnv {
                        types: inf_t,
                        consts: inf_c,
                        ..SubstEnv::default()
                    };
                    self.sema
                        .bind_generic_trait_bound_args(&imp_gens, imp_mod, None, &mut subst);
                    if let TypeExprKind::Path { args: targs, .. } = &imp_target.kind {
                        for (ta, gp) in targs.iter().zip(gt_gens.iter()) {
                            match (ta, gp) {
                                (GenericArg::Type(te), GenericParam::Type(__tp))
                                    if let TypeGenericParam { name, .. } = __tp.as_ref()
                                        && !gt_types.contains_key(name) =>
                                {
                                    self.sema.push_subst(subst.clone());
                                    let r = self.sema.resolve_type(te, imp_mod, None).ok();
                                    self.sema.pop_subst();
                                    if let Some(ty) = r {
                                        gt_types.insert(name.clone(), ty);
                                        added += 1;
                                    }
                                }
                                (GenericArg::Const(ce), GenericParam::Const(__cp))
                                    if let ConstGenericParam { name, .. } = __cp.as_ref()
                                        && !gt_consts.contains_key(name) =>
                                {
                                    self.sema.push_subst(subst.clone());
                                    let r = self.sema.eval_const_expr(ce, None, imp_mod, None).ok();
                                    self.sema.pop_subst();
                                    if let Some((cv, cty)) = r
                                        && let Some(iv) = cv.as_i128()
                                    {
                                        gt_consts.insert(name.clone(), (iv, cty));
                                        added += 1;
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }
                added
            };
            absorb(&ctor_gis, ctor_name, false, cargs, None);
            let meth_bound_any = absorb(&meth_gis, method, true, args, expected) > 0;
            let mut gt_subst = SubstEnv {
                types: gt_types,
                consts: gt_consts,
                ..SubstEnv::default()
            };
            if meth_bound_any {
                for gp in &gt_gens {
                    if let GenericParam::Type(__tp) = gp
                        && let TypeGenericParam {
                            name,
                            default: Some(def_te),
                            ..
                        } = __tp.as_ref()
                        && !gt_subst.types.contains_key(name)
                    {
                        self.sema.push_subst(gt_subst.clone());
                        let r = self.sema.resolve_type(def_te, gt_mod, None).ok();
                        self.sema.pop_subst();
                        if let Some(dt) = r {
                            gt_subst.types.insert(name.clone(), dt);
                        }
                    }
                }
            }
            let mut mono_args = Vec::new();
            let mut complete = meth_bound_any && !gt_gens.is_empty();
            for gp in &gt_gens {
                match gp {
                    GenericParam::Type(__tp) => {
                        let TypeGenericParam { name, .. } = __tp.as_ref();
                        if let Some(&ty) = gt_subst.types.get(name) {
                            mono_args.push(MonoArg::Type(ty));
                        } else {
                            complete = false;
                            break;
                        }
                    }
                    GenericParam::Const(__cp) => {
                        let ConstGenericParam { name, .. } = __cp.as_ref();
                        if let Some(&(iv, _)) = gt_subst.consts.get(name) {
                            mono_args.push(MonoArg::Const(iv));
                        } else {
                            complete = false;
                            break;
                        }
                    }
                }
            }
            if complete
                && let Ok(tty) =
                    self.sema
                        .instantiate_generic_type_mono(eff_gid, mono_args, receiver.span)
            {
                recv_exp = Some(tty);
            }
        }
        if recv_exp.is_none()
            && matches!(method, "as_array" | "as_array_mut" | "as_mut_array")
            && args.is_empty()
            && let Some(exp_ty) = expected
            && let TypeKind::Enum(et) = self.sema.types.get(exp_ty).clone()
            && let Some(sv) = et
                .variants
                .iter()
                .find(|v| v.name == "Some" && v.fields.len() == 1)
            && let TypeKind::Ref { mutable, inner } = *self.sema.types.get(sv.fields[0].ty)
            && let TypeKind::Array { elem, .. } = *self.sema.types.get(inner)
        {
            let sl = self.sema.types.intern_slice(elem);
            recv_exp = Some(self.sema.types.intern_ref(mutable, sl));
        }
        if recv_exp.is_none()
            && matches!(method, "map" | "and_then" | "inspect")
            && args.len() == 1
            && let ExprKind::MethodCall(__mc) = &receiver.kind
            && let MethodCallExpr {
                method: rm,
                ty_args: rta,
                ..
            } = __mc.as_ref()
            && rta.is_empty()
            && matches!(
                rm.as_str(),
                "as_array"
                    | "as_array_mut"
                    | "as_mut_array"
                    | "first_chunk"
                    | "last_chunk"
                    | "first_chunk_mut"
                    | "last_chunk_mut"
            )
            && let ExprKind::Closure {
                params: cp,
                body: cb,
                ..
            } = &args[0].kind
            && cp.len() == 1
        {
            let pat_info = match &cp[0].pat.kind {
                PatKind::Ident {
                    name, subpat: None, ..
                } => Some((name.as_str(), false)),
                PatKind::Ref { inner, .. } => match &inner.kind {
                    PatKind::Ident {
                        name, subpat: None, ..
                    } => Some((name.as_str(), true)),
                    _ => None,
                },
                _ => None,
            };
            if let Some((pname, peeled_ref)) = pat_info
                && let Some(raw_ty) = self.scan_expr_for_var_hint(pname, cb)
                && !self.sema.types.is_unsized(raw_ty)
                && let Some(opt_gid) = self.sema.core_option_gid()
            {
                let inner_ty = if peeled_ref {
                    let is_mut = rm.contains("mut");
                    self.sema.types.intern_ref(is_mut, raw_ty)
                } else {
                    raw_ty
                };
                if let Ok(ot) = self.sema.instantiate_generic_type_mono(
                    opt_gid,
                    vec![MonoArg::Type(inner_ty)],
                    span,
                ) {
                    recv_exp = Some(ot);
                }
            }
        }
        *recv_exp_out = recv_exp;
        *map_recv_try_ok_out = map_recv_try_ok;
    }
}
