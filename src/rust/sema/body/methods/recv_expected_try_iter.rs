//! Receiver expected-type inference: try-ok/err hints, iterators, arrays, and zero-arg generics.

use super::*;

impl<'a> BodyChecker<'a> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn infer_method_recv_expected_try_iter(
        &mut self,
        receiver: &Expr,
        method: &str,
        ty_args: &[GenericArg],
        args: &[Expr],
        expected: Option<TypeId>,
        span: Span,
        recv_exp_out: &mut Option<TypeId>,
    ) {
        let mut recv_exp = *recv_exp_out;
        let try_err = if method == "map_err" {
            self.try_err_hint
        } else {
            None
        };
        let try_ok = if self.nom_parser_ie.is_some() && method == "context" {
            self.try_ok_hint
        } else {
            self.try_ok_hint.take().or_else(|| {
                if matches!(
                    method,
                    "map_err"
                        | "or_else"
                        | "read_error"
                        | "context"
                        | "with_context"
                        | "or_raise"
                        | "or_error"
                ) && let Some(exp_ty) = expected
                    && let TypeKind::Enum(et) = self.sema.types.get(exp_ty)
                    && let Some(ok_v) = et
                        .variants
                        .iter()
                        .find(|v| v.name == "Ok" && v.fields.len() == 1)
                {
                    Some(ok_v.fields[0].ty)
                } else {
                    None
                }
            })
        };
        if recv_exp.is_none()
            && method == "map_err"
            && args.len() == 1
            && (self.expr_has_unbound_generic_ret(receiver)
                || matches!(
                    &receiver.kind,
                    ExprKind::Call { callee, .. } if matches!(callee.kind, ExprKind::Call { .. })
                ))
            && let Some(out_err) = expected
                .and_then(|exp_ty| match self.sema.types.get(exp_ty) {
                    TypeKind::Enum(et) => et
                        .variants
                        .iter()
                        .find(|v| v.name == "Err" && v.fields.len() == 1)
                        .map(|v| v.fields[0].ty),
                    _ => None,
                })
                .or(try_err)
            && let ExprKind::Closure { params, body, .. } = &args[0].kind
            && {
                let mut tail = body.as_ref();
                while let ExprKind::Block { block, .. } = &tail.kind {
                    if let Some(t) = block.tail.as_deref() {
                        tail = t;
                    } else {
                        break;
                    }
                }
                let is_map_src = matches!(
                    &tail.kind,
                    ExprKind::MethodCall(__mc) if { let MethodCallExpr { method: cm, .. } = __mc.as_ref(); cm == "map_src" });
                let is_endomorphic_err_chain = if !is_map_src
                    && params.len() == 1
                    && let PatKind::Ident {
                        name: pname,
                        subpat: None,
                        ..
                    } = &params[0].pat.kind
                {
                    let mut cur = tail;
                    let mut methods_on_e: Vec<&str> = Vec::new();
                    for _ in 0..8 {
                        if let ExprKind::MethodCall(__mc) = &cur.kind
                            && let MethodCallExpr {
                                receiver: mr,
                                method: mm,
                                ..
                            } = __mc.as_ref()
                        {
                            methods_on_e.push(mm.as_str());
                            cur = mr.as_ref();
                        } else {
                            break;
                        }
                    }
                    !methods_on_e.is_empty()
                        && super::super::is_var_path(cur, pname)
                        && methods_on_e.iter().all(|m| {
                            self.sema
                                .get_inherent_method(out_err, m)
                                .is_some_and(|fid| self.sema.fn_sigs[fid.0 as usize].ret == out_err)
                                || self.sema.find_generic_impl_method(out_err, m).is_some_and(
                                    |(_, _, fdecl, _, fn_mod, _)| {
                                        fdecl.ret.as_ref().is_some_and(|rt| {
                                            matches!(&rt.kind, TypeExprKind::Path { segs, .. } if segs.as_slice() == ["Self"])
                                                || self
                                                    .sema
                                                    .resolve_type(rt, fn_mod, Some(out_err))
                                                    .ok()
                                                    == Some(out_err)
                                        })
                                    },
                                )
                        })
                } else {
                    false
                };
                let is_generic_pass_through = if !is_map_src
                    && !is_endomorphic_err_chain
                    && params.len() == 1
                    && let PatKind::Ident {
                        name: pname,
                        subpat: None,
                        ..
                    } = &params[0].pat.kind
                    && let ExprKind::MethodCall(__mc) = &tail.kind
                    && let MethodCallExpr {
                        receiver: mrecv,
                        method: mm,
                        args: margs,
                        ..
                    } = __mc.as_ref()
                    && let Some(arg_pos) = margs
                        .iter()
                        .position(|a| super::super::is_var_path(a, pname))
                    && let Some(rty) = self.quick_infer_expr_ty(mrecv)
                {
                    let rbase = self.sema.types.deref_inner(rty).unwrap_or(rty);
                    let is_identity_generic_method = |fd: &FnDecl| {
                        let param_idx = arg_pos
                            + usize::from(matches!(
                                fd.params.first(),
                                Some(FnParam::SelfParam { .. })
                            ));
                        matches!(
                            (
                                fd.params.get(param_idx),
                                &fd.ret,
                            ),
                            (
                                Some(FnParam::Typed {
                                    ty: TypeExpr {
                                        kind: TypeExprKind::Path { segs: ps, args: pa },
                                        ..
                                    },
                                    ..
                                }),
                                Some(TypeExpr {
                                    kind: TypeExprKind::Path { segs: rs, args: ra },
                                    ..
                                }),
                            ) if ps.len() == 1
                                && pa.is_empty()
                                && rs.len() == 1
                                && ra.is_empty()
                                && rs[0] == ps[0]
                                && fd.generics.iter().any(|gp| {
                                    matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == &ps[0] })
                                })
                        )
                    };
                    self.sema
                        .find_generic_impl_method(rbase, mm)
                        .is_some_and(|(_, _, fd, ..)| is_identity_generic_method(&fd))
                } else {
                    false
                };
                is_map_src || is_endomorphic_err_chain || is_generic_pass_through
            }
            && let Some(res_gid) = self.sema.core_result_gid()
        {
            recv_exp = self
                .sema
                .instantiate_generic_type_mono(
                    res_gid,
                    vec![
                        MonoArg::Type(try_ok.unwrap_or(TY_UNIT)),
                        MonoArg::Type(out_err),
                    ],
                    span,
                )
                .ok();
        }
        if recv_exp.is_none()
            && method == "map_err"
            && args.len() == 1
            && matches!(
                &receiver.kind,
                ExprKind::MethodCall(__mc)
                    if { let MethodCallExpr { method: rm, args: rargs, .. } = __mc.as_ref(); rm == "map_err"
                        && rargs.len() == 1
                        && matches!(
                            &rargs[0].kind,
                            ExprKind::Path { segs, .. }
                                if matches!(segs.last().map(String::as_str), Some("into" | "from"))
                        ) })
            && let Some(err_t) = match &args[0].kind {
                ExprKind::Path { segs, .. } => self
                    .sema
                    .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                    .and_then(|(ety, vidx)| match self.sema.types.get(ety) {
                        TypeKind::Enum(et)
                            if et.variants.get(vidx).is_some_and(|v| v.fields.len() == 1) =>
                        {
                            Some(et.variants[vidx].fields[0].ty)
                        }
                        _ => None,
                    })
                    .or_else(|| {
                        self.sema
                            .resolve_type_path(segs, self.mod_id, self.self_ty)
                            .and_then(|sty| match self.sema.types.get(sty) {
                                TypeKind::Struct(st) if st.is_tuple && st.fields.len() == 1 => {
                                    Some(st.fields[0].ty)
                                }
                                _ => None,
                            })
                    })
                    .or_else(|| {
                        self.sema
                            .resolve_fn_path(segs, self.mod_id, self.self_ty)
                            .and_then(|fid| {
                                let ps = &self.sema.fn_sigs[fid.0 as usize].params;
                                (ps.len() == 1).then(|| ps[0])
                            })
                    }),
                _ => None,
            }
        {
            self.try_err_hint = Some(err_t);
            if let Some(ok_ty) = try_ok
                && let Some(res_gid) = self.sema.core_result_gid()
            {
                recv_exp = self
                    .sema
                    .instantiate_generic_type_mono(
                        res_gid,
                        vec![MonoArg::Type(ok_ty), MonoArg::Type(err_t)],
                        span,
                    )
                    .ok();
            }
        }
        if recv_exp.is_none()
            && let Some(ok_ty) = try_ok
        {
            if method == "transpose"
                && args.is_empty()
                && let TypeKind::Enum(et) = self.sema.types.get(ok_ty).clone()
                && let Some(sv) = et
                    .variants
                    .iter()
                    .find(|v| v.name == "Some" && v.fields.len() == 1)
            {
                self.try_ok_hint = Some(sv.fields[0].ty);
            } else if method == "optional"
                && args.is_empty()
                && let TypeKind::Enum(et) = self.sema.types.get(ok_ty).clone()
                && let Some(sv) = et
                    .variants
                    .iter()
                    .find(|v| v.name == "Some" && v.fields.len() == 1)
                && let Some(res_gid) = self.sema.core_result_gid()
            {
                recv_exp = self
                    .sema
                    .instantiate_generic_type_mono(
                        res_gid,
                        vec![MonoArg::Type(sv.fields[0].ty), MonoArg::Type(TY_UNIT)],
                        span,
                    )
                    .ok();
            } else if method == "map_err"
                && args.len() == 1
                && let Some(res_gid) = self.sema.core_result_gid()
                && let Some(err_t) = match &args[0].kind {
                    ExprKind::Path { segs, .. } => self
                        .sema
                        .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                        .and_then(|(ety, vidx)| match self.sema.types.get(ety) {
                            TypeKind::Enum(et)
                                if et.variants.get(vidx).is_some_and(|v| v.fields.len() == 1) =>
                            {
                                Some(et.variants[vidx].fields[0].ty)
                            }
                            _ => None,
                        })
                        .or_else(|| {
                            self.sema
                                .resolve_type_path(segs, self.mod_id, self.self_ty)
                                .and_then(|sty| match self.sema.types.get(sty) {
                                    TypeKind::Struct(st) if st.is_tuple && st.fields.len() == 1 => {
                                        Some(st.fields[0].ty)
                                    }
                                    _ => None,
                                })
                        })
                        .or_else(|| {
                            self.sema
                                .resolve_fn_path(segs, self.mod_id, self.self_ty)
                                .and_then(|fid| {
                                    let ps = &self.sema.fn_sigs[fid.0 as usize].params;
                                    (ps.len() == 1).then(|| ps[0])
                                })
                        }),
                    _ => None,
                }
                && matches!(
                    &receiver.kind,
                    ExprKind::MethodCall(__mc)
                        if { let MethodCallExpr { method: rm, args: rargs, .. } = __mc.as_ref(); rm == "map_err"
                            && rargs.len() == 1
                            && matches!(
                                &rargs[0].kind,
                                ExprKind::Path { segs, .. }
                                    if matches!(segs.last().map(String::as_str), Some("into" | "from"))
                            ) })
            {
                recv_exp = self
                    .sema
                    .instantiate_generic_type_mono(
                        res_gid,
                        vec![MonoArg::Type(ok_ty), MonoArg::Type(err_t)],
                        span,
                    )
                    .ok();
            } else if (method == "ok" && args.is_empty())
                || (matches!(
                    method,
                    "map_err"
                        | "or_else"
                        | "read_error"
                        | "context"
                        | "with_context"
                        | "or_raise"
                        | "or_error"
                ) && (matches!(
                    &receiver.kind,
                    ExprKind::MethodCall(__mc)
                        if { let MethodCallExpr { method: rm, .. } = __mc.as_ref(); matches!(
                            rm.as_str(),
                            "map_err"
                                | "or_else"
                                | "map"
                                | "and_then"
                                | "find_map"
                                | "filter"
                                | "get"
                                | "get_mut"
                                | "collect"
                                | "try_collect"
                                | "ok_or"
                                | "ok_or_else"
                                | "ok_or_raise"
                                | "transpose"
                                | "try_into"
                                | "parse"
                                | "map_or"
                                | "map_or_else"
                        ) })
                    || matches!(
                        &receiver.kind,
                        ExprKind::Field { field: FieldName::Named(fnm), .. } if fnm == "await"
                    )
                    || matches!(
                        &receiver.kind,
                        ExprKind::Call { callee, .. }
                            if matches!(
                                &callee.kind,
                                ExprKind::Path { segs, .. }
                                    if segs.last().is_some_and(|s| matches!(s.as_str(), "try_into" | "try_from"))
                            )
                    )
                    || matches!(
                        &receiver.kind,
                        ExprKind::If { .. } | ExprKind::IfLet(_) | ExprKind::Match { .. }
                    )))
            {
                self.try_ok_hint = Some(ok_ty);
            } else if matches!(
                method,
                "map_err"
                    | "or_else"
                    | "read_error"
                    | "context"
                    | "with_context"
                    | "or_raise"
                    | "or_error"
            ) && !matches!(
                receiver.kind,
                ExprKind::Match { .. }
                    | ExprKind::If { .. }
                    | ExprKind::IfLet(_)
                    | ExprKind::Loop { .. }
                    | ExprKind::Try(_)
            ) && (expr_needs_inference_hint(receiver)
                || self.expr_has_unbound_generic_ret(receiver))
                && let Some(res_gid) = self.sema.core_result_gid()
            {
                let err_t_opt = if method == "map_err" && args.len() == 1 {
                    match &args[0].kind {
                        ExprKind::Path { segs, .. } => self
                            .sema
                            .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                            .and_then(|(ety, vidx)| match self.sema.types.get(ety) {
                                TypeKind::Enum(et)
                                    if et
                                        .variants
                                        .get(vidx)
                                        .is_some_and(|v| v.fields.len() == 1) =>
                                {
                                    Some(et.variants[vidx].fields[0].ty)
                                }
                                _ => None,
                            })
                            .or_else(|| {
                                self.sema
                                    .resolve_type_path(segs, self.mod_id, self.self_ty)
                                    .and_then(|sty| match self.sema.types.get(sty) {
                                        TypeKind::Struct(st)
                                            if st.is_tuple && st.fields.len() == 1 =>
                                        {
                                            Some(st.fields[0].ty)
                                        }
                                        _ => None,
                                    })
                            })
                            .or_else(|| {
                                self.sema
                                    .resolve_fn_path(segs, self.mod_id, self.self_ty)
                                    .and_then(|fid| {
                                        let ps = &self.sema.fn_sigs[fid.0 as usize].params;
                                        (ps.len() == 1).then(|| ps[0])
                                    })
                            }),
                        ExprKind::Closure { params, .. } if params.len() == 1 => {
                            let p0 = &params[0];
                            p0.ty
                                .as_ref()
                                .filter(|te| !super::super::ast_util::type_expr_has_infer(te))
                                .and_then(|te| {
                                    self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                                })
                                .or_else(|| match &p0.pat.kind {
                                    PatKind::Path(segs) => self
                                        .sema
                                        .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                                        .map(|(ety, _)| ety)
                                        .or_else(|| {
                                            self.sema.resolve_type_path(
                                                segs,
                                                self.mod_id,
                                                self.self_ty,
                                            )
                                        }),
                                    PatKind::TupleStruct(__ts) => {
                                        let TupleStructPat { path: segs, .. } = __ts.as_ref();
                                        self.sema
                                            .resolve_enum_variant_path(
                                                segs,
                                                self.mod_id,
                                                self.self_ty,
                                            )
                                            .map(|(ety, _)| ety)
                                            .or_else(|| {
                                                self.sema.resolve_type_path(
                                                    segs,
                                                    self.mod_id,
                                                    self.self_ty,
                                                )
                                            })
                                    }
                                    PatKind::Struct(__sp) => {
                                        let StructPat { path: segs, .. } = __sp.as_ref();
                                        self.sema
                                            .resolve_enum_variant_path(
                                                segs,
                                                self.mod_id,
                                                self.self_ty,
                                            )
                                            .map(|(ety, _)| ety)
                                            .or_else(|| {
                                                self.sema.resolve_type_path(
                                                    segs,
                                                    self.mod_id,
                                                    self.self_ty,
                                                )
                                            })
                                    }
                                    _ => None,
                                })
                        }
                        _ => None,
                    }
                } else {
                    None
                };
                if let Some(err_t) = err_t_opt {
                    recv_exp = self
                        .sema
                        .instantiate_generic_type_mono(
                            res_gid,
                            vec![MonoArg::Type(ok_ty), MonoArg::Type(err_t)],
                            span,
                        )
                        .ok();
                } else {
                    self.try_ok_hint = Some(ok_ty);
                }
            } else if matches!(method, "ok_or" | "ok_or_else" | "ok_or_raise")
                && let Some(opt_gid) = self.sema.core_option_gid()
            {
                recv_exp = self
                    .sema
                    .instantiate_generic_type_mono(opt_gid, vec![MonoArg::Type(ok_ty)], span)
                    .ok();
            }
        }
        if recv_exp.is_none()
            && self.try_ok_hint.is_none()
            && (args.is_empty() || (method == "expect" && args.len() == 1))
            && let Some(exp_ty) = expected
            && exp_ty != TY_BOOL
            && !self
                .sema
                .mono_type_origin
                .get(&exp_ty)
                .is_some_and(|(og, _)| {
                    Some(*og) == self.sema.core_result_gid()
                        || Some(*og) == self.sema.core_option_gid()
                })
            && (matches!(
                &receiver.kind,
                ExprKind::MethodCall(__mc)
                    if { let MethodCallExpr { method: rm, ty_args: rta, args: ra, .. } = __mc.as_ref(); rta.is_empty()
                        && ra.is_empty()
                        && matches!(
                            rm.as_str(),
                            "try_into"
                                | "parse"
                                | "last_chunk"
                                | "first_chunk"
                                | "last_chunk_mut"
                                | "first_chunk_mut"
                                | "split_first_chunk"
                                | "split_first_chunk_mut"
                                | "split_last_chunk"
                                | "split_last_chunk_mut"
                        ) })
                || matches!(
                    &receiver.kind,
                    ExprKind::Call { callee, .. }
                        if matches!(
                            &callee.kind,
                            ExprKind::Path { segs, args: __pa }
                                if __pa.parent_ty_args().is_empty()
                                    && __pa.ty_args().is_empty()
                                    && segs.last().is_some_and(|s| matches!(s.as_str(), "try_into" | "try_from"))
                        )
                ))
        {
            self.try_ok_hint = Some(exp_ty);
        }
        if recv_exp.is_none()
            && self.try_ok_hint.is_none()
            && ((method == "map" && args.len() == 1) || (method == "map_or" && args.len() == 2))
            && let ExprKind::Path { segs, args: __pa } = &args[usize::from(method == "map_or")].kind
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
            && let Some((ety, vidx)) =
                self.sema
                    .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
            && let TypeKind::Enum(et) = self.sema.types.get(ety)
            && et.variants.get(vidx).is_some_and(|v| v.fields.len() == 1)
        {
            self.try_ok_hint = Some(et.variants[vidx].fields[0].ty);
        }
        if recv_exp.is_none()
            && expected.is_none()
            && matches!(method, "unwrap_or_else" | "or_else")
            && args.len() == 1
            && let ExprKind::Closure {
                params: cparams,
                body: cbody,
                ..
            } = &args[0].kind
            && cparams.is_empty()
            && let Some(bty) = self.quick_infer_expr_ty(cbody)
            && bty != TY_UNIT
            && bty != TY_NEVER
            && !self.sema.types.is_unsized(bty)
        {
            if method == "or_else" {
                recv_exp = Some(bty);
            } else if self.try_ok_hint.is_none() {
                self.try_ok_hint = Some(bty);
            }
        }
        if method == "and_then"
            && self.try_err_hint.is_none()
            && args.len() == 1
            && matches!(
                &receiver.kind,
                ExprKind::MethodCall(__mc)
                    if { let MethodCallExpr { method: rm, args: rargs, .. } = __mc.as_ref(); rm == "map_err"
                        && rargs.len() == 1
                        && matches!(
                            &rargs[0].kind,
                            ExprKind::Path { segs, .. }
                                if matches!(segs.last().map(String::as_str), Some("into" | "from"))
                        ) })
            && !self.is_inferring_ret
        {
            let err_from_ret = match self.sema.types.get(self.ret_ty) {
                TypeKind::Enum(et) => et
                    .variants
                    .iter()
                    .find(|v| v.name == "Err" && v.fields.len() == 1)
                    .map(|v| v.fields[0].ty)
                    .or_else(|| {
                        let some_ty = et
                            .variants
                            .iter()
                            .find(|v| v.name == "Some" && v.fields.len() == 1)?
                            .fields[0]
                            .ty;
                        if let TypeKind::Enum(inner_et) = self.sema.types.get(some_ty) {
                            inner_et
                                .variants
                                .iter()
                                .find(|v| v.name == "Err" && v.fields.len() == 1)
                                .map(|v| v.fields[0].ty)
                        } else {
                            None
                        }
                    }),
                _ => None,
            };
            if let Some(et) = err_from_ret {
                self.try_err_hint = Some(et);
            }
        }
        if recv_exp.is_none()
            && method == "get"
            && args.len() == 1
            && let Some(arg_ty) = self.quick_infer_expr_ty(&args[0])
        {
            let mut inner = receiver;
            let mut peeled_try = false;
            loop {
                match &inner.kind {
                    ExprKind::Try(e) => {
                        peeled_try = true;
                        inner = e;
                    }
                    ExprKind::MethodCall(__mc1)
                        if let MethodCallExpr {
                            receiver: r2,
                            method: m2,
                            ..
                        } = __mc1.as_ref()
                            && matches!(
                                m2.as_str(),
                                "read_error" | "context" | "with_context" | "map_err"
                            ) =>
                    {
                        inner = r2;
                    }
                    _ => break,
                }
            }
            if let ExprKind::MethodCall(__mc) = &inner.kind
                && let MethodCallExpr {
                    method: inner_m,
                    ty_args: rta,
                    ..
                } = __mc.as_ref()
                && rta.len() == 1
                && let GenericArg::Type(TypeExpr {
                    kind: TypeExprKind::Path { segs, args: pa },
                    ..
                }) = &rta[0]
                && pa.len() == 1
                && matches!(&pa[0], GenericArg::Type(te) if super::super::ast_util::type_expr_has_infer(te))
                && let Some(gid) = self.sema.resolve_generic_type_path(segs, self.mod_id)
                && let eff_gid = self.unwrap_generic_type_alias(gid)
                && self.sema.generic_types[eff_gid.0 as usize].generics.len() == 1
                && let Ok(inst_ty) =
                    self.sema
                        .instantiate_generic_type_mono(gid, vec![MonoArg::Type(arg_ty)], span)
                && self.sema.find_generic_impl_method(inst_ty, "get").is_some()
            {
                let hinted_ty = if peeled_try && matches!(inner_m.as_str(), "read_at" | "read") {
                    self.sema.types.intern_ref(false, inst_ty)
                } else {
                    inst_ty
                };
                recv_exp = Some(hinted_ty);
            }
        }
        // Propagate generic impl associated-type constraints (e.g. `Ptr::as_ref` / `as_mut`
        // requiring `I: Invariants<Alignment = Aligned, Validity = Valid>`) back into an
        // unbound generic receiver method like `ptr.recall_validity().as_ref()`.
        if recv_exp.is_none()
            && let ExprKind::MethodCall(__mc) = &receiver.kind
            && let MethodCallExpr {
                receiver: inner_recv,
                ..
            } = __mc.as_ref()
            && self.expr_has_unbound_generic_ret(receiver)
            && let Some(inner_ty) = self.quick_infer_expr_ty(inner_recv)
        {
            recv_exp = self.infer_invariants_ptr_hint(inner_ty, method, span);
        }
        if recv_exp.is_none()
            && method == "map"
            && args.len() == 1
            && let Some(exp_ty) = expected
            && let TypeKind::Enum(et) = self.sema.types.get(exp_ty).clone()
            && let Some(sv) = et
                .variants
                .iter()
                .find(|v| v.name == "Some" && v.fields.len() == 1)
            && let ExprKind::Closure { params, body, .. } = &args[0].kind
            && params.len() == 1
            && let PatKind::Ident {
                name: pname,
                subpat: None,
                ..
            } = &params[0].pat.kind
            && matches!(
                &body.kind,
                ExprKind::Unary { op: UnaryOp::Deref, expr: de } if super::super::is_var_path(de, pname)
            )
            && let ExprKind::MethodCall(__mc) = &receiver.kind
            && let MethodCallExpr {
                receiver: ok_recv,
                method: ok_m,
                args: ok_args,
                ..
            } = __mc.as_ref()
            && ok_m == "ok"
            && ok_args.is_empty()
            && matches!(
                &ok_recv.kind,
                ExprKind::MethodCall(__mc)
                    if { let MethodCallExpr { method: dm, ty_args: dta, .. } = __mc.as_ref(); dm == "downcast" && dta.is_empty() })
            && let Some(bgid) = self.sema.resolve_generic_type_path(
                &[
                    String::new(),
                    String::from("core"),
                    String::from("boxed"),
                    String::from("Box"),
                ],
                self.mod_id,
            )
            && let Some(ogid) = self.sema.core_option_gid()
            && let Ok(box_ty) = self.sema.instantiate_generic_type_mono(
                bgid,
                vec![MonoArg::Type(sv.fields[0].ty)],
                span,
            )
            && let Ok(opt_box) =
                self.sema
                    .instantiate_generic_type_mono(ogid, vec![MonoArg::Type(box_ty)], span)
        {
            recv_exp = Some(opt_box);
        }
        if recv_exp.is_none()
            && method == "map"
            && args.len() == 1
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let Some((ogid, omargs)) = self.sema.mono_type_origin.get(&exp_ty).cloned()
            && Some(ogid) == self.sema.core_option_gid()
            && let Some(&MonoArg::Type(out_elem)) = omargs.first()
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
            && !matches!(
                &cbody.kind,
                ExprKind::MethodCall(__mc) if { let MethodCallExpr {
                    receiver: cr,
                    method: cm,
                    ..
                } = __mc.as_ref(); super::super::is_var_path(cr, pname)
                    && matches!(
                        cm.as_str(),
                        "unwrap" | "expect" | "unwrap_or" | "unwrap_or_else" | "unwrap_or_default"
                    ) })
            && self.expr_has_unbound_generic_ret(receiver)
            && let Some(in_elem) = self.unwrap_var_use(cbody, pname, out_elem).or_else(|| {
                let ExprKind::Field {
                    base: fb,
                    field: ffield,
                } = &cbody.kind
                else {
                    return None;
                };
                if !super::super::is_var_path(fb, pname) {
                    return None;
                }
                let mut cur = receiver;
                loop {
                    match &cur.kind {
                        ExprKind::Try(inner) => cur = inner,
                        ExprKind::MethodCall(__mc2)
                            if let MethodCallExpr {
                                receiver: r2,
                                method: m2,
                                ..
                            } = __mc2.as_ref()
                                && matches!(
                                    m2.as_str(),
                                    "unwrap" | "expect" | "ok_or" | "ok_or_else" | "ok_or_raise"
                                ) =>
                        {
                            cur = r2;
                        }
                        _ => break,
                    }
                }
                let ExprKind::MethodCall(__mc) = &cur.kind else {
                    return None;
                };
                let MethodCallExpr { ty_args: rta, .. } = __mc.as_ref();
                if rta.len() != 1 {
                    return None;
                }
                let GenericArg::Type(TypeExpr {
                    kind:
                        TypeExprKind::Path {
                            segs: osegs,
                            args: oargs,
                        },
                    ..
                }) = &rta[0]
                else {
                    return None;
                };
                if oargs.len() != 1
                    || self
                        .sema
                        .resolve_generic_type_path(osegs, self.mod_id)
                        .map(|g| self.unwrap_generic_type_alias(g))
                        != Some(ogid)
                {
                    return None;
                }
                let GenericArg::Type(TypeExpr {
                    kind:
                        TypeExprKind::Path {
                            segs: isegs,
                            args: iargs,
                        },
                    ..
                }) = &oargs[0]
                else {
                    return None;
                };
                if !iargs.iter().any(
                    |ga| matches!(ga, GenericArg::Type(t) if super::super::type_expr_has_infer(t)),
                ) {
                    return None;
                }
                let raw_igid = self.sema.resolve_generic_type_path(isegs, self.mod_id)?;
                let igid = self.unwrap_generic_type_alias(raw_igid);
                let tpl = self.sema.generic_types[igid.0 as usize].clone();
                let field_te = match (&tpl.kind, ffield) {
                    (
                        crate::rust::sema::generics::GenericTypeKind::Struct(sd),
                        FieldName::Index(idx),
                    ) => match &sd.kind {
                        StructKind::Tuple(tfs) => tfs.get(*idx as usize).map(|f| f.ty.clone()),
                        _ => None,
                    },
                    (
                        crate::rust::sema::generics::GenericTypeKind::Struct(sd),
                        FieldName::Named(fnm),
                    ) => match &sd.kind {
                        StructKind::Named(nfs) => {
                            nfs.iter().find(|f| f.name == *fnm).map(|f| f.ty.clone())
                        }
                        _ => None,
                    },
                    _ => None,
                }?;
                let mut inf_t = BTreeMap::new();
                let mut inf_c = BTreeMap::new();
                self.sema.unify_type_expr(
                    &field_te,
                    out_elem,
                    &tpl.generics,
                    &mut inf_t,
                    &mut inf_c,
                    tpl.mod_id,
                    None,
                );
                let (_, margs) = self
                    .finalize_generic_bindings(
                        &tpl.name,
                        &tpl.generics,
                        &inf_t,
                        &inf_c,
                        tpl.mod_id,
                        span,
                    )
                    .ok()?;
                self.sema
                    .instantiate_generic_type_mono(igid, margs, span)
                    .ok()
            })
            && !self.sema.types.is_unsized(in_elem)
            && let Ok(in_opt) =
                self.sema
                    .instantiate_generic_type_mono(ogid, vec![MonoArg::Type(in_elem)], span)
        {
            recv_exp = Some(in_opt);
        }
        // Propagate array length `N` from expected `[U; N]` into `array::from_fn(|i| ...).map(f)`.
        if recv_exp.is_none()
            && method == "map"
            && args.len() == 1
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let TypeKind::Array { len: arr_len, .. } = *self.sema.types.get(exp_ty)
            && let ExprKind::Call {
                callee: rcallee,
                args: rargs,
            } = &receiver.kind
            && rargs.len() == 1
            && let ExprKind::Path {
                segs: rsegs,
                args: __pa,
            } = &rcallee.kind
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
            && rsegs.last().map(String::as_str) == Some("from_fn")
            && let ExprKind::Closure {
                params: cparams,
                body: cbody,
                ..
            } = &rargs[0].kind
            && cparams.len() == 1
        {
            let mark = self.hint_env.len();
            self.push_pat_hint_bindings(&cparams[0].pat, TY_USIZE, "");
            let elem_ty = self
                .quick_infer_expr_ty(cbody)
                .or_else(|| super::super::ast_util::is_untyped_int_expr(cbody).then_some(TY_USIZE));
            self.hint_env.truncate(mark);
            if let Some(et) = elem_ty
                && !self.sema.types.is_unsized(et)
            {
                recv_exp = Some(self.sema.types.intern_array(et, arr_len));
            }
        }
        // Propagate element type from `.map(FnPath)` (e.g. `repeat_n(2, n).map(AtomicU8::new)`)
        // into `repeat_n` / `repeat` / `once` when arg 0 is an untyped numeric literal.
        if recv_exp.is_none()
            && method == "map"
            && args.len() == 1
            && ty_args.is_empty()
            && let ExprKind::Call {
                callee: rcallee,
                args: rargs,
            } = &receiver.kind
            && !rargs.is_empty()
            && (super::super::ast_util::is_untyped_int_expr(&rargs[0])
                || super::super::ast_util::is_untyped_float_expr(&rargs[0]))
            && let ExprKind::Path {
                segs: rsegs,
                args: __pa,
            } = &rcallee.kind
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
            && let Some(iter_struct) = match rsegs.last().map(String::as_str) {
                Some("repeat_n") if rargs.len() == 2 => Some("RepeatN"),
                Some("repeat") if rargs.len() == 1 => Some("Repeat"),
                Some("once") if rargs.len() == 1 => Some("Once"),
                _ => None,
            }
            && let ExprKind::Path {
                segs: fsegs,
                args: __pa,
            } = &args[0].kind
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
        {
            let fn_param0: Option<TypeId> = self
                .sema
                .resolve_fn_path(fsegs, self.mod_id, self.self_ty)
                .and_then(|fid| {
                    let sig = &self.sema.fn_sigs[fid.0 as usize];
                    (sig.params.len() == 1).then_some(sig.params[0])
                })
                .or_else(|| {
                    if fsegs.len() >= 2
                        && let Some(owner) = self.sema.resolve_type_path_or_assoc(
                            &fsegs[..fsegs.len() - 1],
                            self.mod_id,
                            self.self_ty,
                        )
                        && let Some(fid) =
                            self.sema.get_inherent_method(owner, fsegs.last().unwrap())
                    {
                        let sig = &self.sema.fn_sigs[fid.0 as usize];
                        (sig.params.len() == 1).then_some(sig.params[0])
                    } else {
                        None
                    }
                });
            if let Some(p0) = fn_param0
                && self.sema.types.is_numeric(p0)
                && let Some(igid) = self.sema.resolve_generic_type_path(
                    &[
                        String::new(),
                        String::from("core"),
                        String::from("iter"),
                        String::from(iter_struct),
                    ],
                    self.mod_id,
                )
                && let Ok(ity) =
                    self.sema
                        .instantiate_generic_type_mono(igid, vec![MonoArg::Type(p0)], span)
            {
                recv_exp = Some(ity);
            }
        }
        if recv_exp.is_none()
            && method == "ok"
            && args.is_empty()
            && self.expr_has_unbound_generic_ret(receiver)
            && !match &receiver.kind {
                ExprKind::Call { args: rargs, .. } => rargs
                    .iter()
                    .any(|a| matches!(a.kind, ExprKind::Closure { .. })),
                ExprKind::MethodCall(__mc) => {
                    let MethodCallExpr { args: rargs, .. } = __mc.as_ref();
                    rargs
                        .iter()
                        .any(|a| matches!(a.kind, ExprKind::Closure { .. }))
                }
                _ => false,
            }
            && let Some(exp_ty) = expected
            && let TypeKind::Enum(et) = self.sema.types.get(exp_ty).clone()
            && let Some(sv) = et
                .variants
                .iter()
                .find(|v| v.name == "Some" && v.fields.len() == 1)
            && let Some(rgid) = self.sema.core_result_gid()
            && let Ok(res_ty) = self.sema.instantiate_generic_type_mono(
                rgid,
                vec![MonoArg::Type(sv.fields[0].ty), MonoArg::Type(TY_UNIT)],
                span,
            )
        {
            recv_exp = Some(res_ty);
        }
        if recv_exp.is_none()
            && let Some(exp_ty) = expected
            && let Some((egid, emargs)) = self.sema.mono_type_origin.get(&exp_ty).cloned()
            && let Some(&MonoArg::Type(inner_iter)) = emargs.first()
        {
            let ename = self.sema.generic_types[egid.0 as usize].name.as_str();
            let matches_adaptor = matches!(
                (method, ename),
                ("take", "Take")
                    | ("skip", "Skip")
                    | ("rev", "Rev")
                    | ("cycle", "Cycle")
                    | ("peekable", "Peekable")
                    | ("fuse", "Fuse")
                    | ("copied", "Copied")
                    | ("cloned", "Cloned")
                    | ("enumerate", "Enumerate")
            );
            if matches_adaptor {
                recv_exp = Some(inner_iter);
            }
        }
        if recv_exp.is_none()
            && matches!(method, "iter" | "iter_mut")
            && args.is_empty()
            && let Some(exp_ty) = expected
            && let Some((egid, emargs)) = self.sema.mono_type_origin.get(&exp_ty).cloned()
            && matches!(
                self.sema.generic_types[egid.0 as usize].name.as_str(),
                "SliceIter" | "SliceIterMut"
            )
            && let Some(&MonoArg::Type(elem_ty)) = emargs.first()
            && matches!(&receiver.kind, ExprKind::Array(es) if es.is_empty())
        {
            recv_exp = Some(self.sema.types.intern_array(elem_ty, 0));
        }
        if recv_exp.is_none()
            && method == "into_iter"
            && args.is_empty()
            && let Some(exp_ty) = expected
            && let Some((egid, emargs)) = self.sema.mono_type_origin.get(&exp_ty).cloned()
            && self.sema.generic_types[egid.0 as usize].name == "IntoIter"
            && emargs.len() == 2
            && let (MonoArg::Type(elem_ty), MonoArg::Const(n)) = (&emargs[0], &emargs[1])
            && matches!(receiver.kind, ExprKind::Array(_))
        {
            recv_exp = Some(self.sema.types.intern_array(*elem_ty, *n as u64));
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
            && method == "rev"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let Some((egid, emargs)) = self.sema.mono_type_origin.get(&exp_ty).cloned()
            && self.sema.generic_types[egid.0 as usize].name == "Rev"
            && let [MonoArg::Type(inner_iter)] = emargs.as_slice()
        {
            recv_exp = Some(*inner_iter);
        }
        if recv_exp.is_none()
            && method == "into_iter"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let Some((egid, emargs)) = self.sema.mono_type_origin.get(&exp_ty).cloned()
            && self.sema.generic_types[egid.0 as usize].name == "IntoIter"
            && let Some(MonoArg::Type(arg_ty)) = emargs.first()
            && let ExprKind::MethodCall(__mc) = &receiver.kind
            && let MethodCallExpr {
                method: inner_m,
                ty_args: inner_ta,
                args: inner_args,
                ..
            } = __mc.as_ref()
            && inner_m == "collect"
            && inner_args.is_empty()
            && inner_ta.len() == 1
            && let GenericArg::Type(TypeExpr {
                kind: TypeExprKind::Path { segs, args: pargs },
                ..
            }) = &inner_ta[0]
            && pargs.len() == 1
            && matches!(pargs[0], GenericArg::Type(ref te) if super::super::type_expr_has_infer(te))
            && let Some(cgid) = self.sema.resolve_generic_type_path(segs, self.mod_id)
            && let Ok(cty) =
                self.sema
                    .instantiate_generic_type_mono(cgid, vec![MonoArg::Type(*arg_ty)], span)
        {
            recv_exp = Some(cty);
        }
        if recv_exp.is_none()
            && method == "collect"
            && args.is_empty()
            && let ExprKind::MethodCall(__mc) = &receiver.kind
            && let MethodCallExpr {
                receiver: inner_recv,
                method: inner_m,
                args: inner_args,
                ..
            } = __mc.as_ref()
            && inner_m == "into_iter"
            && inner_args.is_empty()
            && matches!(&inner_recv.kind, ExprKind::Array(es) if es.is_empty())
        {
            let target_b = expected.or_else(|| {
                if let Some(GenericArg::Type(te)) = ty_args.first() {
                    self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                } else {
                    None
                }
            });
            if let Some(b_ty) = target_b
                && let Some(fi_tid) = self.sema.core_trait_id("iter", "FromIterator")
            {
                let mut found_elem = None;
                self.sema.sync_trait_impl_index();
                let fi_impls = self
                    .sema
                    .trait_impls_by_trait
                    .get(&fi_tid)
                    .cloned()
                    .unwrap_or_default();
                for idx in fi_impls {
                    let imp_mod = self.sema.trait_impls[idx].mod_id;
                    let imp_block = alloc::rc::Rc::clone(&self.sema.trait_impls[idx].block);
                    if let Some(subst) = self.sema.match_impl_target(
                        &imp_block.generics,
                        &imp_block.target,
                        b_ty,
                        imp_mod,
                    ) && let Some((_, ref targs)) = imp_block.trait_path
                        && let Some(GenericArg::Type(elem_te)) = targs.first()
                    {
                        self.sema.push_subst(subst);
                        let et = self.sema.resolve_type(elem_te, imp_mod, Some(b_ty)).ok();
                        self.sema.pop_subst();
                        if let Some(et) = et {
                            found_elem = Some(et);
                            break;
                        }
                    }
                }
                if let Some(elem_ty) = found_elem
                    && let Some(arr_iter_gid) = self.sema.resolve_generic_type_path(
                        &[
                            String::new(),
                            String::from("core"),
                            String::from("array"),
                            String::from("IntoIter"),
                        ],
                        self.mod_id,
                    )
                    && let Ok(ity) = self.sema.instantiate_generic_type_mono(
                        arr_iter_gid,
                        vec![MonoArg::Type(elem_ty), MonoArg::Const(0)],
                        span,
                    )
                {
                    recv_exp = Some(ity);
                }
            }
        }
        if recv_exp.is_none()
            && method == "collect"
            && args.is_empty()
            && let Some(exp_ty) = expected
            && let ExprKind::Range {
                start: Some(_),
                end: Some(_),
                inclusive,
            } = &receiver.kind
            && let Some(core_mod) = self.sema.core_mod_id
            && let Some(&ops_mod) = self.sema.modules[core_mod].submodules.get("ops")
        {
            let elem_ty = self
                .sema
                .core_trait_id("iter", "IntoIterator")
                .and_then(|iitid| self.sema.resolve_assoc_type(exp_ty, Some(iitid), "Item"))
                .or_else(|| {
                    self.sema
                        .mono_type_origin
                        .get(&exp_ty)
                        .and_then(|(_, margs)| {
                            margs.first().and_then(|ma| match ma {
                                MonoArg::Type(t) => Some(*t),
                                _ => None,
                            })
                        })
                });
            let rname = if *inclusive {
                "RangeInclusive"
            } else {
                "Range"
            };
            if let Some(et) = elem_ty
                && let Some(&rgid) = self.sema.modules[ops_mod].generic_types.get(rname)
                && let Ok(rty) =
                    self.sema
                        .instantiate_generic_type_mono(rgid, vec![MonoArg::Type(et)], span)
            {
                recv_exp = Some(rty);
            }
        }
        if recv_exp.is_none()
            && matches!(
                method,
                "map" | "flat_map" | "filter" | "filter_map" | "for_each" | "try_for_each"
            )
            && args.len() == 1
            && let ExprKind::Range {
                start: Some(lo),
                end: Some(hi),
                inclusive,
            } = &receiver.kind
            && super::super::is_untyped_int_expr(lo)
            && super::super::is_untyped_int_expr(hi)
            && let ExprKind::Closure {
                params: cparams,
                body: cbody,
                ..
            } = &args[0].kind
            && cparams.len() == 1
            && cparams[0].ty.is_none()
            && let PatKind::Ident {
                name: pname,
                subpat: None,
                ..
            } = &cparams[0].pat.kind
            && let Some(raw_et) = self.scan_expr_for_var_hint(pname, cbody)
            && let et = self.sema.types.deref_inner(raw_et).unwrap_or(raw_et)
            && self.sema.types.is_int(et)
            && let Some(core_mod) = self.sema.core_mod_id
            && let Some(&ops_mod) = self.sema.modules[core_mod].submodules.get("ops")
            && let Some(&rgid) = self.sema.modules[ops_mod].generic_types.get(if *inclusive {
                "RangeInclusive"
            } else {
                "Range"
            })
            && let Ok(rty) =
                self.sema
                    .instantiate_generic_type_mono(rgid, vec![MonoArg::Type(et)], span)
        {
            recv_exp = Some(rty);
        }
        if recv_exp.is_none()
            && matches!(method, "reborrow_shared" | "reborrow")
            && args.is_empty()
            && let Some(exp_ty) = expected
            && matches!(receiver.kind, ExprKind::MethodCall(_))
            && let Some((pgid, pmargs)) = self.sema.mono_type_origin.get(&exp_ty).cloned()
            && self.sema.generic_types[pgid.0 as usize].name == "Ptr"
            && pmargs.len() == 2
            && let MonoArg::Type(pt_ty) = pmargs[0]
            && let Ok(ptr_hint) = self.sema.instantiate_generic_type_mono(
                pgid,
                vec![MonoArg::Type(pt_ty), pmargs[1].clone()],
                span,
            )
        {
            recv_exp = Some(ptr_hint);
        }
        if recv_exp.is_none()
            && method == "read"
            && args.is_empty()
            && let ExprKind::MethodCall(__mc) = &receiver.kind
            && let MethodCallExpr {
                method: rm,
                ty_args: rta,
                args: rargs,
                ..
            } = __mc.as_ref()
            && rm == "recall_validity"
            && rargs.is_empty()
            && matches!(
                rta.first(),
                Some(GenericArg::Type(te)) if super::super::ast_util::type_expr_has_infer(te)
            )
        {
            self.sema.sync_generic_impl_index();
            if let Some(cands) = self.sema.generic_impl_method_index.get("read").cloned() {
                for (gi, _) in cands {
                    let imp = self.sema.generic_impls[gi].clone();
                    let TypeExprKind::Path { segs: tsegs, .. } = &imp.block.target.kind else {
                        continue;
                    };
                    if tsegs.last().map(String::as_str) != Some("Ptr") {
                        continue;
                    }
                    let Some(pgid) = self
                        .sema
                        .resolve_generic_type_path(tsegs, imp.mod_id)
                        .map(|g| self.unwrap_generic_type_alias(g))
                    else {
                        continue;
                    };
                    let val_te_opt = imp
                        .block
                        .where_assoc_bounds
                        .iter()
                        .find_map(|(_, _, aname, te)| (aname == "Validity").then_some(te))
                        .or_else(|| {
                            imp.block.generics.iter().find_map(|gp| match gp {
                                GenericParam::Type(__tp) => {
                                    let TypeGenericParam { assoc_bounds, .. } = __tp.as_ref();
                                    assoc_bounds.iter().find_map(|(_, aname, te)| {
                                        (aname == "Validity").then_some(te)
                                    })
                                }
                                _ => None,
                            })
                        });
                    if let Some(val_te) = val_te_opt
                        && let Ok(val_ty) = self.sema.resolve_type(val_te, imp.mod_id, None)
                    {
                        let inv_tup = self.sema.types.intern_tuple(vec![TY_UNIT, TY_UNIT, val_ty]);
                        if let Ok(ptr_hint) = self.sema.instantiate_generic_type_mono(
                            pgid,
                            vec![MonoArg::Type(TY_UNIT), MonoArg::Type(inv_tup)],
                            span,
                        ) {
                            recv_exp = Some(ptr_hint);
                            break;
                        }
                    }
                }
            }
        }
        if recv_exp.is_none()
            && method == "as_ptr"
            && args.is_empty()
            && let Some(exp_ty) = expected
            && let TypeKind::Ptr { inner, .. } = self.sema.types.get(exp_ty).clone()
            && !self.sema.types.is_unsized(inner)
            && matches!(receiver.kind, ExprKind::MethodCall(_))
            && let Some(cm) = self.sema.core_mod_id
            && let Some(&ptr_mod) = self.sema.modules[cm].submodules.get("ptr")
            && let Some(&nn_gid) = self.sema.modules[ptr_mod].generic_types.get("NonNull")
            && let Ok(nn_ty) =
                self.sema
                    .instantiate_generic_type_mono(nn_gid, vec![MonoArg::Type(inner)], span)
        {
            recv_exp = Some(nn_ty);
        }
        if recv_exp.is_none()
            && method == "to_vec"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let Some(elem_ty) = self.sema.vec_elem_ty(exp_ty)
        {
            match &receiver.kind {
                ExprKind::Array(es) => {
                    recv_exp = Some(self.sema.types.intern_array(elem_ty, es.len() as u64));
                }
                ExprKind::ArrayRepeat { .. } => {
                    recv_exp = Some(self.sema.types.intern_slice(elem_ty));
                }
                ExprKind::Unary {
                    op: op @ (UnaryOp::AddrOf | UnaryOp::AddrOfMut),
                    expr,
                } => {
                    if let ExprKind::Array(es) = &expr.kind {
                        let arr_ty = self.sema.types.intern_array(elem_ty, es.len() as u64);
                        recv_exp = Some(
                            self.sema
                                .types
                                .intern_ref(*op == UnaryOp::AddrOfMut, arr_ty),
                        );
                    }
                }
                _ => {}
            }
        }
        if recv_exp.is_none()
            && method == "map"
            && ty_args.is_empty()
            && args.len() == 1
            && let Some(exp_ty) = expected
            && let Some(it_tid) = self.sema.core_trait_id("iter", "Iterator")
            && let Some(item_ty) = self.sema.resolve_assoc_type(exp_ty, Some(it_tid), "Item")
            && let ExprKind::Closure {
                params: cparams,
                body: cbody,
                ..
            } = &args[0].kind
            && cparams.len() == 1
            && let Some(in_ty) = cparams[0]
                .ty
                .as_ref()
                .filter(|te| !super::super::type_expr_has_infer(te))
                .and_then(|te| self.sema.resolve_type(te, self.mod_id, self.self_ty).ok())
                .or_else(|| self.infer_closure_param_ty_from_ret(&cparams[0].pat, cbody, item_ty))
            && let Some(rh) = self.infer_iter_expr_hint(receiver, in_ty)
        {
            recv_exp = Some(rh);
        }
        if recv_exp.is_none()
            && ty_args.is_empty()
            && let ExprKind::Array(es) = &receiver.kind
            && (es.is_empty()
                || (es.iter().all(is_untyped_int_expr)
                    && !matches!(
                        method,
                        "iter"
                            | "iter_mut"
                            | "into_iter"
                            | "len"
                            | "is_empty"
                            | "as_slice"
                            | "as_mut_slice"
                            | "as_ptr"
                            | "as_mut_ptr"
                            | "clone"
                            | "to_vec"
                            | "contains"
                            | "starts_with"
                            | "ends_with"
                            | "split"
                            | "first"
                            | "last"
                            | "get"
                            | "get_mut"
                            | "swap"
                            | "reverse"
                            | "sort"
                            | "chunks"
                            | "windows"
                            | "copy_from_slice"
                            | "clone_from_slice"
                            | "fill"
                            | "map"
                    )))
        {
            // Empty or untyped-int array literal calling a slice trait method,
            // e.g. `[].trim()`, `[].as_bstr()`, `[1, 2, 3].contains_slice(...)`.
            let only_int_elem = !es.is_empty();
            self.sema.sync_trait_impl_index();
            let mut in_scope_tids: Vec<TraitId> = Vec::new();
            let mut mcur = Some(self.mod_id);
            while let Some(mid) = mcur {
                for &tid in self.sema.modules[mid].traits.values() {
                    if !in_scope_tids.contains(&tid) {
                        in_scope_tids.push(tid);
                    }
                }
                if !self.sema.modules[mid].is_transparent_scope {
                    break;
                }
                mcur = self.sema.modules[mid].parent;
            }
            let find_unique_slice_elem = |only_in_scope: bool| -> Option<TypeId> {
                let mut uniq: Option<TypeId> = None;
                for imp in &self.sema.trait_impls {
                    let Some(tid) = imp.trait_id else {
                        continue;
                    };
                    if only_in_scope && !in_scope_tids.contains(&tid) {
                        continue;
                    }
                    let Some(rt) = imp.resolved_target else {
                        continue;
                    };
                    let TypeKind::Slice(elem) = *self.sema.types.get(rt) else {
                        continue;
                    };
                    if self.sema.types.is_unsized(elem)
                        || (only_int_elem && !self.sema.types.is_int(elem))
                    {
                        continue;
                    }
                    let has_m = self.sema.traits[tid.0 as usize]
                        .decl
                        .items
                        .iter()
                        .any(|it| matches!(it, TraitItem::Fn(f) if f.name == method))
                        || imp
                            .block
                            .items
                            .iter()
                            .any(|it| matches!(&it.kind, ItemKind::Fn(f) if f.name == method));
                    if !has_m {
                        continue;
                    }
                    if let Some(prev) = uniq {
                        if prev != elem {
                            return None;
                        }
                    } else {
                        uniq = Some(elem);
                    }
                }
                uniq
            };
            let matched_elem = if only_int_elem {
                find_unique_slice_elem(true)
            } else {
                find_unique_slice_elem(true).or_else(|| find_unique_slice_elem(false))
            };
            if let Some(elem) = matched_elem {
                recv_exp = Some(self.sema.types.intern_array(elem, es.len() as u64));
            }
        }
        if recv_exp.is_none()
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let Some((exp_gid, exp_margs)) = self.sema.mono_type_origin.get(&exp_ty).cloned()
            && exp_margs.len() == 1
            && let MonoArg::Type(val_ty) = exp_margs[0]
            && !self.sema.types.is_unsized(val_ty)
            && let ExprKind::Call {
                callee: rcallee,
                args: rargs,
            } = &receiver.kind
            && rargs.len() == 1
            && expr_needs_inference_hint(&rargs[0])
            && let ExprKind::Path {
                segs: rsegs,
                args: __pa,
            } = &rcallee.kind
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
            && let Some(raw_sgid) = self.sema.resolve_generic_type_path(rsegs, self.mod_id)
        {
            // E.g. `Just(vec![]).sboxed()` expecting `SBoxedStrategy<Vec<u8>>` where
            // `impl<T> Strategy for Just<T> { type Value = T; }` and `fn sboxed(self) -> SBoxedStrategy<Self::Value>`.
            let sgid = self.unwrap_generic_type_alias(raw_sgid);
            let is_1param_tuple_struct = {
                let tpl = &self.sema.generic_types[sgid.0 as usize];
                tpl.generics.len() == 1
                    && matches!(
                        &tpl.kind,
                        crate::rust::sema::generics::GenericTypeKind::Struct(sd)
                            if matches!(&sd.kind, StructKind::Tuple(fs) if fs.len() == 1)
                    )
            };
            if is_1param_tuple_struct {
                self.sema.sync_trait_impl_index();
                let exp_ugid = self.unwrap_generic_type_alias(exp_gid);
                let mut matched_assoc = false;
                for imp in &self.sema.trait_impls {
                    let Some(tid) = imp.trait_id else {
                        continue;
                    };
                    let TypeExprKind::Path {
                        segs: tsegs,
                        args: targs,
                    } = &imp.block.target.kind
                    else {
                        continue;
                    };
                    if targs.len() != 1
                        || self
                            .sema
                            .resolve_generic_type_path(tsegs, imp.mod_id)
                            .map(|g| self.unwrap_generic_type_alias(g))
                            != Some(sgid)
                    {
                        continue;
                    }
                    let GenericArg::Type(TypeExpr {
                        kind:
                            TypeExprKind::Path {
                                segs: gsegs,
                                args: gargs,
                            },
                        ..
                    }) = &targs[0]
                    else {
                        continue;
                    };
                    if gsegs.len() != 1 || !gargs.is_empty() {
                        continue;
                    }
                    let tr = &self.sema.traits[tid.0 as usize];
                    let ret_te_opt = tr.decl.items.iter().find_map(|it| match it {
                        TraitItem::Fn(f) if f.name == method => f.ret.as_ref(),
                        _ => None,
                    });
                    let Some(TypeExpr {
                        kind:
                            TypeExprKind::Path {
                                segs: r_segs,
                                args: r_args,
                            },
                        ..
                    }) = ret_te_opt
                    else {
                        continue;
                    };
                    if r_args.len() != 1
                        || self
                            .sema
                            .resolve_generic_type_path(r_segs, tr.mod_id)
                            .map(|g| self.unwrap_generic_type_alias(g))
                            != Some(exp_ugid)
                    {
                        continue;
                    }
                    if let GenericArg::Type(TypeExpr {
                        kind:
                            TypeExprKind::Path {
                                segs: asegs,
                                args: aargs,
                            },
                        ..
                    }) = &r_args[0]
                        && asegs.len() == 2
                        && asegs[0] == "Self"
                        && aargs.is_empty()
                    {
                        let assoc_name = &asegs[1];
                        let maps_to_t = imp.block.items.iter().any(|it| {
                            matches!(
                                &it.kind,
                                ItemKind::TypeAlias(__ta)
                                    if matches!(__ta.as_ref(), TypeAliasDecl { name, ty: TypeExpr { kind: TypeExprKind::Path { segs: ts, args: ta }, .. }, .. } if name == assoc_name && ts.len() == 1 && ta.is_empty() && ts[0] == gsegs[0]))
                        });
                        if maps_to_t {
                            matched_assoc = true;
                            break;
                        }
                    }
                }
                if matched_assoc
                    && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                        sgid,
                        vec![MonoArg::Type(val_ty)],
                        receiver.span,
                    )
                {
                    recv_exp = Some(rt);
                }
            }
        }
        *recv_exp_out = recv_exp;
    }
}
