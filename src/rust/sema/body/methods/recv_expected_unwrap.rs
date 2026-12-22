//! Receiver expected-type inference: unwrap, `map_err`, and generic adaptor/builder chains.

use super::*;

impl<'a> BodyChecker<'a> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn infer_method_recv_expected_unwrap(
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
            && matches!(
                method,
                "unwrap"
                    | "expect"
                    | "panic_on_oom"
                    | "ok"
                    | "log_err"
                    | "with_context"
                    | "context"
                    | "into_wasmtime_result"
                    | "optional"
                    | "ok_or"
                    | "ok_or_else"
                    | "ok_or_raise"
                    | "unwrap_or"
                    | "unwrap_or_else"
                    | "unwrap_or_default"
            )
            && let Some(exp_ty) = expected
                .or_else(|| {
                    matches!(
                        method,
                        "ok" | "log_err" | "with_context" | "context" | "into_wasmtime_result" | "optional" | "ok_or" | "ok_or_else" | "ok_or_raise"
                    )
                    .then_some(self.try_ok_hint)
                    .flatten()
                })
                .or_else(|| {
                    (method == "unwrap_or"
                        && args.len() == 1
                        && !is_untyped_int_expr(&args[0])
                        && !super::super::ast_util::is_untyped_float_expr(&args[0]))
                    .then(|| self.quick_infer_expr_ty(&args[0]))
                    .flatten()
                    .filter(|&t| {
                        is_bare_none_path(receiver)
                            || !self.sema.types.deref_inner(t).is_some_and(|inner| {
                                matches!(self.sema.types.get(inner), TypeKind::Array { .. })
                                    || self.sema.core_trait_id("ops", "Deref").is_some_and(|dtid| {
                                        self.sema
                                            .resolve_assoc_type(inner, Some(dtid), "Target")
                                            .is_some()
                                    })
                            })
                    })
                })
                .or_else(|| {
                    if method != "unwrap_or" || args.len() != 1 {
                        return None;
                    }
                    let want_int = is_untyped_int_expr(&args[0]);
                    let want_float = !want_int && super::super::ast_util::is_untyped_float_expr(&args[0]);
                    if !want_int && !want_float {
                        return None;
                    }
                    let recv_needs_num_default = self.expr_has_unbound_generic_ret(receiver)
                        || matches!(
                            &receiver.kind,
                            ExprKind::MethodCall(__mc)
                                if { let MethodCallExpr { method: rm, .. } = __mc.as_ref(); matches!(rm.as_str(), "try_into" | "parse") })
                        || matches!(
                            &receiver.kind,
                            ExprKind::MethodCall(__mc) if { let MethodCallExpr {
                                method: rm,
                                args: rargs,
                                ..
                            } = __mc.as_ref(); rm == "map"
                                && rargs.len() == 1
                                && matches!(
                                    &rargs[0].kind,
                                    ExprKind::Closure { body, .. }
                                        if self.expr_has_unbound_generic_ret(body)
                                            || matches!(
                                                &body.kind,
                                                ExprKind::MethodCall(__mc1)
                                                    if { let MethodCallExpr { receiver: br, method: bm, .. } = __mc1.as_ref(); matches!(bm.as_str(), "expect" | "unwrap")
                                                        && matches!(
                                                            &br.kind,
                                                            ExprKind::MethodCall(__mc1)
                                                                if { let MethodCallExpr { method: pm, .. } = __mc1.as_ref(); matches!(pm.as_str(), "parse" | "try_into") }) })
                                ) });
                    if !recv_needs_num_default {
                        return None;
                    }
                    if let ExprKind::MethodCall(__mc) = &receiver.kind && let MethodCallExpr {
                        receiver: ir,
                        method: im,
                        ty_args: ita,
                        ..
                    } = __mc.as_ref()
                        && ita.is_empty()
                        && let Some(irty) = self.quick_infer_expr_ty(ir)
                    {
                        let base_ir = self.sema.types.deref_inner(irty).unwrap_or(irty);
                        let m_opt = self
                            .sema
                            .find_generic_impl_method(base_ir, im)
                            .map(|(_, _, fd, _, fm, _)| (fd, fm))
                            .or_else(|| {
                                self.sema
                                    .find_trait_impl_method(base_ir, im, None)
                                    .map(|(_, _, fd, _, fm, _)| (fd, fm))
                            });
                        if let Some((fdecl, fn_mod)) = m_opt
                            && let Some(ref ret_te) = fdecl.ret
                            && let TypeExprKind::Path { args: rargs, .. } = &ret_te.kind
                            && let Some(GenericArg::Type(TypeExpr {
                                kind: TypeExprKind::Path { segs: ps, args: pa },
                                ..
                            })) = rargs.first()
                            && ps.len() == 1
                            && pa.is_empty()
                            && let Some(GenericParam::Type(__tp)) = fdecl.generics.iter().find(|gp| {
                                matches!(gp, GenericParam::Type(__tp3) if { let TypeGenericParam { name, .. } = __tp3.as_ref(); name == &ps[0] })
                            }) && let TypeGenericParam {
                                trait_bounds,
                                trait_bound_args,
                                ..
                            } = __tp.as_ref()
                        {
                            let btids: Vec<TraitId> = trait_bounds
                                .iter()
                                .chain(trait_bound_args.iter().map(|(bp, _)| bp))
                                .filter_map(|bp| self.sema.resolve_trait_path(bp, fn_mod))
                                .collect();
                            if !btids.is_empty() {
                                let cands: &[TypeId] = if want_float {
                                    &[TY_F32, TY_F64]
                                } else {
                                    &[
                                        TY_I32, TY_U32, TY_I64, TY_U64, TY_ISIZE, TY_USIZE, TY_I16,
                                        TY_U16, TY_I8, TY_U8,
                                    ]
                                };
                                let mut uniq: Option<TypeId> = None;
                                let mut multi = false;
                                for &ct in cands {
                                    if btids
                                        .iter()
                                        .all(|&tid| self.sema.type_implements_trait(ct, tid))
                                    {
                                        if uniq.is_some() {
                                            multi = true;
                                            break;
                                        }
                                        uniq = Some(ct);
                                    }
                                }
                                if !multi && let Some(u) = uniq {
                                    return Some(u);
                                }
                            }
                        }
                    }
                    Some(if want_float { TY_F64 } else { TY_I32 })
                })
                .or_else(|| {
                    if method == "unwrap_or_else"
                        && args.len() == 1
                        && let ExprKind::Closure {
                            params: cp,
                            body: cb,
                            ..
                        } = &args[0].kind
                        && cp.is_empty()
                    {
                        self.quick_infer_expr_ty(cb).filter(|&t| t != TY_NEVER)
                    } else if method == "unwrap_or_else"
                        && args.len() == 1
                        && let Some(ft) = self.quick_infer_expr_ty(&args[0])
                        && let TypeKind::FnPtr(fp) = self.sema.types.get(ft)
                        && fp.params.is_empty()
                    {
                        Some(fp.ret)
                    } else {
                        None
                    }
                })
            && !(matches!(
                &receiver.kind,
                ExprKind::MethodCall(__mc) if { let MethodCallExpr { method: rm, .. } = __mc.as_ref(); rm == "or_else" }) && !matches!(method, "ok_or" | "ok_or_else" | "ok_or_raise"))
            && !matches!(
                &receiver.kind,
                ExprKind::Call { callee, .. }
                    if matches!(
                        &callee.kind,
                        ExprKind::Path { segs, args: __pa }
                            if segs.len() >= 2
                                && __pa.parent_ty_args().is_empty()
                                && __pa.ty_args().is_empty()
                                && segs.last().map(String::as_str) == Some("from")
                                && segs[segs.len() - 2].as_str() == "Result"
                    )
            )
            && (self.expr_has_unbound_generic_ret(receiver)
                || (method == "unwrap_or_else" && matches!(&receiver.kind, ExprKind::Try(_)))
                || matches!(
                    &receiver.kind,
                    ExprKind::MethodCall(__mc)
                        if { let MethodCallExpr { method: inner_m, .. } = __mc.as_ref(); matches!(
                            inner_m.as_str(),
                            "try_into"
                                | "parse"
                                | "ok"
                                | "log_err"
                                | "map"
                                | "find_map"
                                | "and_then"
                                | "filter"
                                | "inspect"
                                | "inspect_err"
                                | "get"
                                | "get_mut"
                                | "next"
                                | "next_back"
                                | "last"
                                | "as_array"
                                | "as_array_mut"
                                | "as_mut_array"
                                | "first_chunk"
                                | "last_chunk"
                                | "first_chunk_mut"
                                | "last_chunk_mut"
                                | "split_first_chunk"
                                | "split_first_chunk_mut"
                                | "split_last_chunk"
                                | "split_last_chunk_mut"
                                | "downcast"
                                | "downcast_ref"
                                | "downcast_mut"
                        ) })
                || matches!(
                    &receiver.kind,
                    ExprKind::MethodCall(__mc) if { let MethodCallExpr {
                        method: inner_m,
                        args: inner_args,
                        ..
                    } = __mc.as_ref(); inner_m == "try_with"
                        && inner_args.len() == 1
                        && matches!(inner_args[0].kind, ExprKind::Path { .. }) })
                || (method == "optional"
                    && (matches!(
                        &receiver.kind,
                        ExprKind::MethodCall(mc)
                            if mc.args.iter().any(|a| matches!(a.kind, ExprKind::Closure { .. }))
                    ) || matches!(
                        &receiver.kind,
                        ExprKind::Call {
                            args: inner_args,
                            ..
                        } if inner_args.iter().any(|a| matches!(a.kind, ExprKind::Closure { .. }))
                    )))
                || matches!(
                    &receiver.kind,
                    ExprKind::MethodCall(mc) if mc.args.iter().any(|a| {
                        super::super::ast_util::expr_has_untyped_num_lit(a)
                            || expr_needs_inference_hint(a)
                    })
                )
                || matches!(
                    &receiver.kind,
                    ExprKind::Call {
                        args: inner_args,
                        ..
                    } if inner_args.iter().any(|a| {
                        super::super::ast_util::expr_has_untyped_num_lit(a)
                            || expr_needs_inference_hint(a)
                    })
                )
                || matches!(
                    &receiver.kind,
                    ExprKind::Call { callee, args: cargs }
                        if cargs.is_empty() && matches!(callee.kind, ExprKind::Closure { .. })
                )
                || matches!(
                    &receiver.kind,
                    ExprKind::Call { callee, .. }
                        if matches!(
                            &callee.kind,
                            ExprKind::Path { segs, args: __pa }
                                if segs.len() >= 2
                                    && __pa.parent_ty_args().is_empty()
                                    && __pa.ty_args().is_empty()
                                    && !matches!(
                                        segs.last().map(String::as_str),
                                        Some("Some" | "Ok" | "Err")
                                    )
                                    && !(segs.last().map(String::as_str) == Some("from")
                                        && segs[segs.len() - 2].as_str() == "Result")
                        ) && (expr_needs_inference_hint(receiver)
                            || self.expr_has_unbound_generic_ret(receiver)
                            || matches!(
                                &callee.kind,
                                ExprKind::Path { segs, .. }
                                    if segs.len() >= 2
                                        && segs.last().map(String::as_str) == Some("from")
                                        && segs[segs.len() - 2].as_str() == "Option"
                            ))
                ))
        {
            let is_opt_recv = !matches!(
                method,
                "ok" | "log_err" | "with_context" | "context" | "optional" | "into_wasmtime_result"
            )
                && (self.receiver_is_option_like(receiver)
                    || (method == "unwrap_or_else"
                        && args.len() == 1
                        && matches!(&args[0].kind, ExprKind::Closure { params, .. } if params.is_empty())));
            let opt_inner_exp =
                if matches!(method, "ok_or" | "ok_or_else" | "ok_or_raise") && expected.is_some() {
                    if let TypeKind::Enum(et) = self.sema.types.get(exp_ty).clone()
                        && let Some(ok_v) = et
                            .variants
                            .iter()
                            .find(|v| v.name == "Ok" && v.fields.len() == 1)
                    {
                        ok_v.fields[0].ty
                    } else {
                        exp_ty
                    }
                } else {
                    exp_ty
                };
            if (is_opt_recv || matches!(method, "ok_or" | "ok_or_else" | "ok_or_raise"))
                && let Some(opt_gid) = self.sema.core_option_gid()
                && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                    opt_gid,
                    vec![MonoArg::Type(opt_inner_exp)],
                    span,
                )
            {
                recv_exp = Some(ot);
            } else if let Some(res_gid) = self.sema.core_result_gid() {
                let ok_ty_opt = if matches!(method, "ok" | "log_err") {
                    if expected.is_none() {
                        Some(exp_ty)
                    } else {
                        match self.sema.types.get(exp_ty) {
                            TypeKind::Enum(et) => et
                                .variants
                                .iter()
                                .find(|v| v.name == "Some" && v.fields.len() == 1)
                                .map(|v| v.fields[0].ty),
                            _ => None,
                        }
                    }
                } else if matches!(method, "with_context" | "context" | "into_wasmtime_result") {
                    if expected.is_none() {
                        Some(exp_ty)
                    } else {
                        match self.sema.types.get(exp_ty) {
                            TypeKind::Enum(et) => et
                                .variants
                                .iter()
                                .find(|v| v.name == "Ok" && v.fields.len() == 1)
                                .map(|v| v.fields[0].ty),
                            _ => None,
                        }
                    }
                } else if method == "optional" {
                    if expected.is_none() {
                        match self.sema.types.get(exp_ty) {
                            TypeKind::Enum(oet) => oet
                                .variants
                                .iter()
                                .find(|ov| ov.name == "Some" && ov.fields.len() == 1)
                                .map(|ov| ov.fields[0].ty),
                            _ => None,
                        }
                    } else {
                        match self.sema.types.get(exp_ty).clone() {
                            TypeKind::Enum(et) => et
                                .variants
                                .iter()
                                .find(|v| v.name == "Ok" && v.fields.len() == 1)
                                .and_then(|v| match self.sema.types.get(v.fields[0].ty) {
                                    TypeKind::Enum(oet) => oet
                                        .variants
                                        .iter()
                                        .find(|ov| ov.name == "Some" && ov.fields.len() == 1)
                                        .map(|ov| ov.fields[0].ty),
                                    _ => None,
                                }),
                            _ => None,
                        }
                    }
                } else {
                    Some(exp_ty)
                };
                if let Some(ok_ty) = ok_ty_opt {
                    if matches!(
                        &receiver.kind,
                        ExprKind::If { .. }
                            | ExprKind::IfLet(_)
                            | ExprKind::Match { .. }
                            | ExprKind::Block { .. }
                            | ExprKind::Loop { .. }
                    ) {
                        // Leave `recv_exp` unset so branch inference determines `Result<T, E>`
                        // directly instead of fabricating `TryFromSliceError`.
                    } else if matches!(
                        &receiver.kind,
                        ExprKind::MethodCall(__mc)
                            if { let MethodCallExpr { method: rm, .. } = __mc.as_ref(); matches!(rm.as_str(), "map_err" | "try_collect" | "with_context" | "context") }) || matches!(
                        method,
                        "panic_on_oom" | "with_context" | "context" | "into_wasmtime_result"
                    )
                        || (matches!(method, "unwrap" | "expect")
                        && (matches!(
                            &receiver.kind,
                            ExprKind::MethodCall(mc) if mc.args.iter().any(|a| {
                                super::super::ast_util::expr_has_untyped_num_lit(a)
                                    || expr_needs_inference_hint(a)
                            })
                        ) || matches!(
                            &receiver.kind,
                            ExprKind::Call {
                                args: inner_args,
                                ..
                            } if inner_args.iter().any(|a| {
                                super::super::ast_util::expr_has_untyped_num_lit(a)
                                    || expr_needs_inference_hint(a)
                            })
                        )))
                    {
                        map_recv_try_ok = Some(ok_ty);
                    } else if match &receiver.kind {
                        ExprKind::MethodCall(__mc) => { let MethodCallExpr { args: rargs, .. } = __mc.as_ref(); rargs
                            .iter()
                            .any(|a| matches!(a.kind, ExprKind::Closure { .. })) },
                        ExprKind::Call {
                            callee,
                            args: rargs,
                        } => {
                            matches!(callee.kind, ExprKind::Closure { .. })
                                || rargs
                                    .iter()
                                    .any(|a| matches!(a.kind, ExprKind::Closure { .. }))
                        }
                        _ => false,
                    } {
                        // Propagate `Ok` hint without fabricating `E` so closure-taking methods
                        // like `map` / `inspect_err` / `commit_if_ok` keep their real `E`.
                        map_recv_try_ok = Some(ok_ty);
                    } else if let ExprKind::MethodCall(__mc) = &receiver.kind && let MethodCallExpr {
                        method: rm,
                        ty_args: rta,
                        args: rargs,
                        ..
                    } = __mc.as_ref()
                        && rm == "collect"
                        && rargs.is_empty()
                        && rta.len() == 1
                        && let GenericArg::Type(TypeExpr {
                            kind:
                                TypeExprKind::Path {
                                    segs: rsegs,
                                    args: ret_args,
                                },
                            ..
                        }) = &rta[0]
                        && rsegs.last().map(String::as_str) == Some("Result")
                        && (matches!(
                            ret_args.as_slice(),
                            [_, GenericArg::Type(err_te)] if super::super::type_expr_has_infer(err_te)
                        ) || (ret_args.len() == 1
                            && self
                                .sema
                                .resolve_generic_type_path(rsegs, self.mod_id)
                                .is_some_and(|agid| {
                                    Some(self.unwrap_generic_type_alias(agid))
                                        == self.sema.core_result_gid()
                                })))
                    {
                        // Leave `recv_exp` unset so `.collect::<Result<_, _>>()` or a 1-arg
                        // `Result` alias (e.g. `gix_error::Result<Vec<_>>`) keeps its real `E`
                        // instead of fabricating `TryFromSliceError`.
                    } else {
                        let err_ty = if let ExprKind::Call { callee, args } = &receiver.kind
                            && args.len() == 1
                            && let ExprKind::Path { segs, args: __pa } = &callee.kind
                            && __pa.parent_ty_args().is_empty()
                            && __pa.ty_args().is_empty()
                            && segs.last().map(String::as_str) == Some("Err")
                            && let Some(et) = self.quick_infer_expr_ty(&args[0])
                        {
                            et
                        } else if let ExprKind::MethodCall(__mc) = &receiver.kind && let MethodCallExpr {
                            method: rm,
                            ty_args: rta,
                            args: rargs,
                            ..
                        } = __mc.as_ref()
                            && rm == "collect"
                            && rargs.is_empty()
                            && rta.len() == 1
                            && let GenericArg::Type(TypeExpr {
                                kind:
                                    TypeExprKind::Path {
                                        segs: rsegs,
                                        args: ret_args,
                                    },
                                ..
                            }) = &rta[0]
                            && rsegs.last().map(String::as_str) == Some("Result")
                            && ret_args.len() == 2
                            && let GenericArg::Type(err_te) = &ret_args[1]
                            && !super::super::type_expr_has_infer(err_te)
                            && let Ok(explicit_err) =
                                self.sema.resolve_type(err_te, self.mod_id, self.self_ty)
                        {
                            explicit_err
                        } else if let ExprKind::MethodCall(__mc) = &receiver.kind && let MethodCallExpr {
                            method: rm,
                            args: rargs,
                            ..
                        } = __mc.as_ref()
                            && rm == "pipe"
                            && rargs.len() == 1
                            && let ExprKind::Path { segs, args: __pa } = &rargs[0].kind
                            && __pa.parent_ty_args().is_empty()
                            && __pa.ty_args().is_empty()
                            && let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id)
                            && let tpl = self.sema.generic_fns[gfid.0 as usize].clone()
                            && let Some(ret_te) = &tpl.decl.ret
                            && let TypeExprKind::Path {
                                segs: rsegs,
                                args: ret_args,
                            } = &ret_te.kind
                            && rsegs.last().map(String::as_str) == Some("Result")
                            && ret_args.len() == 2
                            && let (GenericArg::Type(ok_te), GenericArg::Type(err_te)) =
                                (&ret_args[0], &ret_args[1])
                            && let Some(resolved_err) = {
                                let mut inf_t = BTreeMap::new();
                                let mut inf_c = BTreeMap::new();
                                self.sema.unify_type_expr(
                                    ok_te,
                                    ok_ty,
                                    &tpl.decl.generics,
                                    &mut inf_t,
                                    &mut inf_c,
                                    tpl.mod_id,
                                    None,
                                );
                                self.try_resolve_under(
                                    err_te, tpl.mod_id, None, None, &inf_t, &inf_c,
                                )
                            }
                        {
                            resolved_err
                        } else {
                            self.sema
                                .resolve_type_path(
                                    &[
                                        String::new(),
                                        String::from("core"),
                                        String::from("array"),
                                        String::from("TryFromSliceError"),
                                    ],
                                    self.mod_id,
                                    None,
                                )
                                .unwrap_or(TY_UNIT)
                        };
                        if let Ok(rt) = self.sema.instantiate_generic_type_mono(
                            res_gid,
                            vec![MonoArg::Type(ok_ty), MonoArg::Type(err_ty)],
                            span,
                        ) {
                            recv_exp = Some(rt);
                        }
                    }
                }
            }
        }
        if recv_exp.is_none()
            && matches!(
                method,
                "unwrap" | "expect" | "unwrap_or" | "unwrap_or_else" | "unwrap_or_default"
            )
            && let Some(exp_ty) = expected
            && matches!(
                &receiver.kind,
                ExprKind::MethodCall(__mc) if { let MethodCallExpr { method: rm, .. } = __mc.as_ref(); rm == "or_else" })
        {
            map_recv_try_ok = Some(exp_ty);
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
            && !(matches!(
                &receiver.kind,
                ExprKind::MethodCall(__mc)
                    if { let MethodCallExpr { method: rm, args: rargs, .. } = __mc.as_ref(); rm == "and_then"
                        && rargs.len() == 1
                        && matches!(&rargs[0].kind, ExprKind::Closure { .. }) })
                && !self.expr_has_unbound_generic_ret(receiver))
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
            } else if !self.receiver_is_option_like(receiver)
                && !cbody_is_option
                && let Some(et) = expected
                && let Some(err_ty) = match self.sema.types.get(et) {
                    TypeKind::Enum(en) => en
                        .variants
                        .iter()
                        .find(|v| v.name == "Err" && v.fields.len() == 1)
                        .map(|v| v.fields[0].ty),
                    _ => None,
                }
                && let Some(res_gid) = self.sema.core_result_gid()
                && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                    res_gid,
                    vec![MonoArg::Type(pt), MonoArg::Type(err_ty)],
                    span,
                )
            {
                recv_exp = Some(rt);
            }
        }
        if recv_exp.is_none()
            && matches!(method, "map" | "and_then")
            && args.len() == 1
            && (self.expr_has_unbound_generic_ret(receiver) || expr_needs_inference_hint(receiver))
            && let ExprKind::QualifiedPath(__qe) = &args[0].kind
            && let QualifiedPathExpr {
                self_ty: qself,
                trait_path: qtrait,
                item: qitem,
                ty_args: qta,
                ..
            } = __qe.as_ref()
            && qta.is_empty()
            && let Ok(concrete) = self.sema.resolve_type(qself, self.mod_id, self.self_ty)
        {
            let req_tid = qtrait
                .as_deref()
                .and_then(|tp| self.sema.resolve_trait_path(tp, self.mod_id));
            let param0_ty = if req_tid.is_none()
                && let Some(fid) = self.sema.get_inherent_method(concrete, qitem)
                && self.sema.fn_sigs[fid.0 as usize].params.len() == 1
            {
                Some(self.sema.fn_sigs[fid.0 as usize].params[0])
            } else if let Some((_, imp_subst, fdecl, _, fn_mod, _)) = self
                .sema
                .find_trait_impl_method(concrete, qitem, req_tid)
                .or_else(|| {
                    req_tid
                        .is_none()
                        .then(|| self.sema.find_generic_impl_method(concrete, qitem))
                        .flatten()
                })
                && fdecl.params.len() == 1
                && let FnParam::Typed { ty: p0_te, .. } = &fdecl.params[0]
            {
                self.sema.push_subst(imp_subst);
                let pt = self.sema.resolve_type(p0_te, fn_mod, Some(concrete)).ok();
                self.sema.pop_subst();
                pt
            } else {
                None
            };
            if let Some(p0) = param0_ty
                && self.receiver_is_option_like(receiver)
                && let Some(opt_gid) = self.sema.core_option_gid()
            {
                recv_exp = self
                    .sema
                    .instantiate_generic_type_mono(opt_gid, vec![MonoArg::Type(p0)], span)
                    .ok();
            }
        }
        if recv_exp.is_none()
            && matches!(method, "map" | "and_then")
            && args.len() == 1
            && (self.expr_has_unbound_generic_ret(receiver) || expr_needs_inference_hint(receiver))
            && let ExprKind::Path { segs, args: __pa } = &args[0].kind
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
        {
            let param0_ty = if segs.len() == 1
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
            } else if let Some((enum_ty, v_idx)) =
                self.sema
                    .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                && let TypeKind::Enum(et) = self.sema.types.get(enum_ty)
                && et.variants[v_idx].fields.len() == 1
            {
                Some(et.variants[v_idx].fields[0].ty)
            } else if let Some(st_ty) = self.sema.resolve_type_path(segs, self.mod_id, self.self_ty)
                && let TypeKind::Struct(st) = self.sema.types.get(st_ty)
                && st.is_tuple
                && st.fields.len() == 1
            {
                Some(st.fields[0].ty)
            } else if let Some(fid) = self.sema.resolve_fn_path(segs, self.mod_id, self.self_ty)
                && self.sema.fn_sigs[fid.0 as usize].params.len() == 1
            {
                Some(self.sema.fn_sigs[fid.0 as usize].params[0])
            } else if segs.len() >= 2
                && let Some(owner_ty) =
                    self.sema
                        .resolve_type_path(&segs[..segs.len() - 1], self.mod_id, self.self_ty)
                && let Some(p0) = self
                    .sema
                    .get_inherent_method(owner_ty, segs.last().unwrap())
                    .and_then(|fid| {
                        let ps = &self.sema.fn_sigs[fid.0 as usize].params;
                        (ps.len() == 1).then(|| ps[0])
                    })
                    .or_else(|| {
                        let mname = segs.last().unwrap().as_str();
                        let (imp_idx, imp_subst, fdecl, _, fn_mod, _) =
                            self.sema.find_trait_impl_method(owner_ty, mname, None)?;
                        if let Some(tid) = self.sema.trait_impls[imp_idx].trait_id
                            && !self.sema.traits[tid.0 as usize].decl.generics.is_empty()
                        {
                            self.sema.sync_trait_impl_index();
                            let cands = self.sema.collect_trait_impl_candidates(tid, owner_ty);
                            let mut matches = 0usize;
                            for cidx in cands {
                                let (rt, imod, blk) = {
                                    let ci = &self.sema.trait_impls[cidx];
                                    (
                                        ci.resolved_target,
                                        ci.mod_id,
                                        alloc::rc::Rc::clone(&ci.block),
                                    )
                                };
                                if rt == Some(owner_ty)
                                    || (rt.is_none()
                                        && self
                                            .sema
                                            .match_impl_target(
                                                &blk.generics,
                                                &blk.target,
                                                owner_ty,
                                                imod,
                                            )
                                            .is_some())
                                {
                                    matches += 1;
                                    if matches > 1 {
                                        return None;
                                    }
                                }
                            }
                        }
                        (fdecl.params.len() == 1).then_some(())?;
                        let FnParam::Typed { ty: p0_te, .. } = &fdecl.params[0] else {
                            return None;
                        };
                        self.sema.push_subst(imp_subst);
                        let pt = self.sema.resolve_type(p0_te, fn_mod, Some(owner_ty)).ok();
                        self.sema.pop_subst();
                        pt
                    })
            {
                Some(p0)
            } else if segs.len() == 2
                && matches!(
                    segs[1].as_str(),
                    "from_le_bytes" | "from_be_bytes" | "from_ne_bytes"
                )
                && let Some(prim) =
                    self.sema
                        .resolve_type_path(&segs[..1], self.mod_id, self.self_ty)
                && self.sema.types.is_numeric(prim)
            {
                let n = self.sema.types.size_of(prim);
                Some(self.sema.types.intern_array(TY_U8, n))
            } else {
                let ctx_ty = expected.unwrap_or(self.ret_ty);
                let inner_ok = match self.sema.types.get(ctx_ty).clone() {
                    TypeKind::Enum(et) => et
                        .variants
                        .iter()
                        .find(|v| (v.name == "Ok" || v.name == "Some") && v.fields.len() == 1)
                        .map(|v| v.fields[0].ty),
                    _ => None,
                };
                if let Some(ok_ty) = inner_ok {
                    if segs.last().map(String::as_str) == Some("Some")
                        && let Some((gid, margs)) = self.sema.mono_type_origin.get(&ok_ty).cloned()
                        && self.sema.generic_types[gid.0 as usize].name == "Option"
                        && let Some(MonoArg::Type(t)) = margs.first()
                    {
                        Some(*t)
                    } else if segs.len() >= 2 && segs.last().map(String::as_str) == Some("new") {
                        self.sema
                            .box_inner_ty(ok_ty)
                            .or_else(|| self.sema.rc_inner_ty(ok_ty))
                    } else if let Some((egid, v_idx)) = self
                        .sema
                        .resolve_generic_enum_variant_path(segs, self.mod_id)
                        && self
                            .sema
                            .mono_type_origin
                            .get(&ok_ty)
                            .is_some_and(|(og, _)| *og == self.unwrap_generic_type_alias(egid))
                        && let TypeKind::Enum(ok_et) = self.sema.types.get(ok_ty)
                        && let Some(var) = ok_et.variants.get(v_idx)
                        && var.fields.len() == 1
                    {
                        Some(var.fields[0].ty)
                    } else if let Some(gid) = self.sema.resolve_generic_type_path(segs, self.mod_id)
                        && self
                            .sema
                            .mono_type_origin
                            .get(&ok_ty)
                            .is_some_and(|(og, _)| *og == self.unwrap_generic_type_alias(gid))
                        && let TypeKind::Struct(st) = self.sema.types.get(ok_ty)
                        && st.is_tuple
                        && st.fields.len() == 1
                    {
                        Some(st.fields[0].ty)
                    } else {
                        None
                    }
                } else {
                    None
                }
            };
            if let Some(p0) = param0_ty {
                if self.receiver_is_option_like(receiver)
                    && let Some(opt_gid) = self.sema.core_option_gid()
                {
                    recv_exp = self
                        .sema
                        .instantiate_generic_type_mono(opt_gid, vec![MonoArg::Type(p0)], span)
                        .ok();
                } else {
                    let ctx_ty = expected.unwrap_or(self.ret_ty);
                    if let TypeKind::Enum(et) = self.sema.types.get(ctx_ty).clone() {
                        if let Some(ev) = et
                            .variants
                            .iter()
                            .find(|v| v.name == "Err" && v.fields.len() == 1)
                            && expected.is_some()
                            && ev.fields[0].ty != TY_UNIT
                            && let Some(res_gid) = self.sema.core_result_gid()
                        {
                            recv_exp = self
                                .sema
                                .instantiate_generic_type_mono(
                                    res_gid,
                                    vec![MonoArg::Type(p0), MonoArg::Type(ev.fields[0].ty)],
                                    span,
                                )
                                .ok();
                        } else if et
                            .variants
                            .iter()
                            .any(|v| v.name == "Err" && v.fields.len() == 1)
                        {
                            map_recv_try_ok = Some(p0);
                        } else if et
                            .variants
                            .iter()
                            .any(|v| v.name == "Some" && v.fields.len() == 1)
                            && let Some(opt_gid) = self.sema.core_option_gid()
                        {
                            recv_exp = self
                                .sema
                                .instantiate_generic_type_mono(
                                    opt_gid,
                                    vec![MonoArg::Type(p0)],
                                    span,
                                )
                                .ok();
                        }
                    }
                }
            }
        }
        if recv_exp.is_none()
            && method == "map"
            && args.len() == 1
            && let Some(exp_ty) = expected
            && let ExprKind::Closure {
                params: cparams,
                body: cbody,
                ..
            } = &args[0].kind
            && cparams.len() == 1
            && cparams[0].ty.is_none()
            && let PatKind::Tuple {
                elems: map_pats,
                rest_pos: None,
            } = &cparams[0].pat.kind
            && !map_pats.is_empty()
            && let Some(ret_slot) = map_pats.iter().position(|p| {
                matches!(&p.kind, PatKind::Ident { name, subpat: None, .. } if super::super::ast_util::is_var_path(cbody, name))
            })
            && let ExprKind::MethodCall(__mc) = &receiver.kind && let MethodCallExpr {
                receiver: inner_iter,
                method: inner_m,
                args: inner_args,
                ..
            } = __mc.as_ref()
            && inner_m == "try_fold"
            && inner_args.len() == 2
            && let ExprKind::Tuple(init_es) = &inner_args[0].kind
            && init_es.len() == map_pats.len()
            && let ExprKind::Closure {
                params: tf_params,
                body: tf_body,
                ..
            } = &inner_args[1].kind
            && tf_params.len() == 2
            && let PatKind::Tuple {
                elems: tf_acc_pats,
                rest_pos: None,
            } = &tf_params[0].pat.kind
            && tf_acc_pats.len() == map_pats.len()
            && let TypeKind::Enum(exp_et) = self.sema.types.get(exp_ty).clone()
        {
            let ok_err = exp_et
                .variants
                .iter()
                .find(|v| v.name == "Ok" && v.fields.len() == 1)
                .and_then(|okv| {
                    exp_et
                        .variants
                        .iter()
                        .find(|v| v.name == "Err" && v.fields.len() == 1)
                        .map(|errv| (okv.fields[0].ty, Some(errv.fields[0].ty)))
                })
                .or_else(|| {
                    exp_et
                        .variants
                        .iter()
                        .find(|v| v.name == "Some" && v.fields.len() == 1)
                        .map(|sv| (sv.fields[0].ty, None))
                });
            if let Some((ok_slot_ty, err_ty_opt)) = ok_err {
                let mark = self.hint_env.len();
                self.push_pat_hint_bindings(&tf_acc_pats[ret_slot], ok_slot_ty, "");
                if let Some(iter_ty) = self.quick_infer_expr_ty(inner_iter)
                    && let Some(iter_tid) = self.sema.core_trait_id("iter", "Iterator")
                    && let Some(item_ty) = self
                        .sema
                        .resolve_assoc_type(iter_ty, Some(iter_tid), "Item")
                {
                    self.push_pat_hint_bindings(&tf_params[1].pat, item_ty, "");
                }
                let mut acc_tys = Vec::with_capacity(init_es.len());
                let mut all_ok = true;
                for (j, (ie, ap)) in init_es.iter().zip(tf_acc_pats.iter()).enumerate() {
                    if j == ret_slot {
                        acc_tys.push(ok_slot_ty);
                    } else if let Some(qt) = self.quick_infer_expr_ty(ie) {
                        acc_tys.push(qt);
                    } else if let PatKind::Ident {
                        name: aname,
                        subpat: None,
                        ..
                    } = &ap.kind
                        && let Some(ht) = self.scan_expr_for_var_hint(aname, tf_body)
                    {
                        acc_tys.push(ht);
                    } else {
                        all_ok = false;
                        break;
                    }
                }
                self.hint_env.truncate(mark);
                if all_ok {
                    let acc_tup = self.sema.types.intern_tuple(acc_tys);
                    if let Some(err_ty) = err_ty_opt {
                        if let Some(rgid) = self.sema.core_result_gid()
                            && let Ok(rty) = self.sema.instantiate_generic_type_mono(
                                rgid,
                                vec![MonoArg::Type(acc_tup), MonoArg::Type(err_ty)],
                                span,
                            )
                        {
                            recv_exp = Some(rty);
                        }
                    } else if let Some(ogid) = self.sema.core_option_gid()
                        && let Ok(oty) = self.sema.instantiate_generic_type_mono(
                            ogid,
                            vec![MonoArg::Type(acc_tup)],
                            span,
                        )
                    {
                        recv_exp = Some(oty);
                    }
                }
            }
        }
        if recv_exp.is_none()
            && map_recv_try_ok.is_none()
            && method == "map"
            && args.len() == 1
            && let ExprKind::Closure {
                params: cparams,
                body: cbody,
                ..
            } = &args[0].kind
            && cparams.len() == 1
            && cparams[0].ty.is_none()
            && let PatKind::Ident {
                name: p0_name,
                subpat: None,
                ..
            } = &cparams[0].pat.kind
            && self.expr_has_unbound_generic_ret(receiver)
        {
            let prev_tgid = self.hint_target_gid;
            if let ExprKind::MethodCall(__mc) = &receiver.kind
                && let MethodCallExpr {
                    receiver: mr,
                    method: mm,
                    ..
                } = __mc.as_ref()
                && let Some(mr_ty) = self.quick_infer_expr_ty(mr)
            {
                let base_mr = self.sema.types.deref_inner(mr_ty).unwrap_or(mr_ty);
                let ret_te_opt = self
                    .sema
                    .find_generic_impl_method(base_mr, mm)
                    .and_then(|(_, _, fdecl, _, fmod, _)| Some((fdecl.ret?, fmod)));
                if let Some((ret_te, fmod)) = ret_te_opt
                    && let TypeExprKind::Path { segs, args: rargs } = &ret_te.kind
                    && matches!(segs.last().map(String::as_str), Some("Result" | "Option"))
                    && let Some(GenericArg::Type(TypeExpr {
                        kind: TypeExprKind::Path { segs: isegs, .. },
                        ..
                    })) = rargs.first()
                    && let Some(igid) = self.sema.resolve_generic_type_path(isegs, fmod)
                {
                    self.hint_target_gid = Some(self.unwrap_generic_type_alias(igid));
                }
            }
            let inferred_p0 = self.scan_expr_for_var_hint(p0_name, cbody);
            self.hint_target_gid = prev_tgid;
            if let Some(p0_ty) = inferred_p0
                && !self.sema.types.is_unsized(p0_ty)
            {
                if self.receiver_is_option_like(receiver)
                    && let Some(ogid) = self.sema.core_option_gid()
                {
                    recv_exp = self
                        .sema
                        .instantiate_generic_type_mono(ogid, vec![MonoArg::Type(p0_ty)], span)
                        .ok();
                } else {
                    map_recv_try_ok = Some(p0_ty);
                }
            }
        }
        if recv_exp.is_none()
            && matches!(method, "map" | "filter_map" | "flat_map" | "for_each")
            && args.len() == 1
            && let ExprKind::Range {
                start,
                end,
                inclusive,
            } = &receiver.kind
            && (start.as_deref().is_some_and(is_untyped_int_expr)
                || end.as_deref().is_some_and(is_untyped_int_expr))
            && let ExprKind::Path { segs, args: __pa } = &args[0].kind
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
            && let Some(arg_int_ty) = (if segs.len() == 1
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
                        let sig = &self.sema.fn_sigs[fid.0 as usize];
                        (sig.params.len() == 1).then(|| sig.params[0])
                    })
                    .or_else(|| {
                        self.sema
                            .resolve_type_path(segs, self.mod_id, self.self_ty)
                            .and_then(|ty| match self.sema.types.get(ty) {
                                TypeKind::Struct(st)
                                    if st.fields.len() == 1 && st.fields[0].name == "0" =>
                                {
                                    Some(st.fields[0].ty)
                                }
                                _ => None,
                            })
                    })
                    .or_else(|| {
                        self.sema
                            .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                            .and_then(|(ety, vidx)| match self.sema.types.get(ety) {
                                TypeKind::Enum(et) if et.variants[vidx].fields.len() == 1 => {
                                    Some(et.variants[vidx].fields[0].ty)
                                }
                                _ => None,
                            })
                    })
            })
            .filter(|&t| self.sema.types.is_int(t))
            && let Some(cm) = self.sema.core_mod_id
            && let Some(&ops_mod) = self.sema.modules[cm].submodules.get("ops")
        {
            let rname = match (start.is_some(), end.is_some(), *inclusive) {
                (true, true, false) => Some("Range"),
                (true, true, true) => Some("RangeInclusive"),
                (true, false, false) => Some("RangeFrom"),
                _ => None,
            };
            if let Some(rn) = rname
                && let Some(&rgid) = self.sema.modules[ops_mod].generic_types.get(rn)
                && let Ok(rty) = self.sema.instantiate_generic_type_mono(
                    rgid,
                    vec![MonoArg::Type(arg_int_ty)],
                    receiver.span,
                )
            {
                recv_exp = Some(rty);
            }
        }
        if recv_exp.is_none()
            && method == "map"
            && args.len() == 1
            && (self.expr_has_unbound_generic_ret(receiver) || expr_needs_inference_hint(receiver))
            && let ExprKind::Closure {
                params: cparams, ..
            } = &args[0].kind
            && cparams.len() == 1
            && cparams[0].ty.is_none()
            && let ExprKind::MethodCall(__mc) = &receiver.kind
            && let MethodCallExpr {
                receiver: inner_iter,
                method: inner_m,
                ..
            } = __mc.as_ref()
            && !matches!(
                inner_m.as_str(),
                "fold"
                    | "try_fold"
                    | "reduce"
                    | "try_reduce"
                    | "try_for_each"
                    | "tuples"
                    | "tuple_combinations"
                    | "tuple_windows"
            )
            && let Some(iter_ty) = self.quick_infer_expr_ty(inner_iter)
            && let Some(iter_tid) = self.sema.core_trait_id("iter", "Iterator")
            && let Some(item_ty) = self
                .sema
                .resolve_assoc_type(iter_ty, Some(iter_tid), "Item")
            && let Some(opt_gid) = self.sema.core_option_gid()
        {
            let inner_ty = match &cparams[0].pat.kind {
                PatKind::Tuple { elems, .. } if !elems.is_empty() => {
                    Some(self.sema.types.intern_tuple(vec![item_ty; elems.len()]))
                }
                PatKind::Slice(__sl)
                    if let SlicePat {
                        prefix,
                        rest: None,
                        suffix,
                    } = __sl.as_ref() =>
                {
                    Some(
                        self.sema
                            .types
                            .intern_array(item_ty, (prefix.len() + suffix.len()) as u64),
                    )
                }
                _ => None,
            };
            if let Some(it) = inner_ty
                && let Ok(ot) =
                    self.sema
                        .instantiate_generic_type_mono(opt_gid, vec![MonoArg::Type(it)], span)
            {
                recv_exp = Some(ot);
            }
        }
        if recv_exp.is_none()
            && method == "flat_map"
            && args.len() == 1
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
            && let Some(in_ty) = self.scan_expr_for_var_hint(pname, cbody)
            && !self.sema.types.is_unsized(in_ty)
            && let Some(opt_inner) = {
                if let TypeKind::Enum(et) = self.sema.types.get(exp_ty) {
                    et.variants
                        .iter()
                        .find(|v| v.name == "Some" && v.fields.len() == 1)
                        .map(|v| v.fields[0].ty)
                } else {
                    Some(exp_ty)
                }
            }
            && let Some((wgid, wmargs)) = self.sema.mono_type_origin.get(&opt_inner).cloned()
            && wmargs.len() == 1
            && let Ok(wty) = self.sema.instantiate_generic_type_mono(
                wgid,
                vec![MonoArg::Type(in_ty)],
                receiver.span,
            )
        {
            recv_exp = Some(wty);
        }
        if recv_exp.is_none()
            && method == "and_then"
            && args.len() == 1
            && let Some(exp_ty) = expected
            && let TypeKind::Enum(et) = self.sema.types.get(exp_ty).clone()
            && let Some(sv) = et
                .variants
                .iter()
                .find(|v| v.name == "Some" && v.fields.len() == 1)
            && let Some((wgid, wmargs)) = self.sema.mono_type_origin.get(&sv.fields[0].ty).cloned()
            && wmargs.len() == 1
            && let MonoArg::Type(inner_out) = wmargs[0]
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
            && let ExprKind::MethodCall(__mc) = &cbody.kind
            && let MethodCallExpr {
                receiver: inner_r,
                method: inner_m,
                args: inner_args,
                ..
            } = __mc.as_ref()
            && super::super::is_var_path(inner_r, pname)
            && matches!(inner_m.as_str(), "flat_map" | "map")
            && inner_args.len() == 1
            && let ExprKind::Path {
                segs: fsegs,
                args: __pa,
            } = &inner_args[0].kind
            && fsegs.len() >= 2
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
            && let Some((igid, imargs)) = self.sema.mono_type_origin.get(&inner_out).cloned()
            && self.sema.generic_types[igid.0 as usize].name == fsegs[fsegs.len() - 2]
            && imargs.len() == 1
            && let MonoArg::Type(elem_in) = imargs[0]
            && let Some(opt_gid) = self.sema.core_option_gid()
            && let Ok(wty) = self.sema.instantiate_generic_type_mono(
                wgid,
                vec![MonoArg::Type(elem_in)],
                receiver.span,
            )
            && let Ok(opt_wty) = self.sema.instantiate_generic_type_mono(
                opt_gid,
                vec![MonoArg::Type(wty)],
                receiver.span,
            )
        {
            recv_exp = Some(opt_wty);
        }
        if recv_exp.is_none()
            && matches!(
                method,
                "any"
                    | "all"
                    | "for_each"
                    | "map"
                    | "filter"
                    | "find"
                    | "position"
                    | "try_for_each"
                    | "flat_map"
                    | "filter_map"
            )
            && args.len() == 1
            && let ExprKind::Closure {
                params: cparams, ..
            } = &args[0].kind
            && cparams.len() == 1
            && cparams[0].ty.is_none()
            && let ExprKind::MethodCall(__mc) = &receiver.kind
            && let MethodCallExpr {
                receiver: slice_expr,
                method: inner_m,
                ty_args: inner_ta,
                args: inner_args,
            } = __mc.as_ref()
            && inner_m == "array_windows"
            && inner_ta.is_empty()
            && inner_args.is_empty()
            && let Some(slice_ty) = self.quick_infer_expr_ty(slice_expr)
        {
            let mut pat = &cparams[0].pat;
            while let PatKind::Ref { inner, .. } = &pat.kind {
                pat = inner.as_ref();
            }
            if let PatKind::Slice(__sl) = &pat.kind
                && let SlicePat {
                    prefix,
                    rest: None,
                    suffix,
                } = __sl.as_ref()
                && !(prefix.is_empty() && suffix.is_empty())
            {
                let inner_slice = self.sema.types.deref_inner(slice_ty).unwrap_or(slice_ty);
                let elem_ty = self.sema.vec_elem_ty(inner_slice).or_else(|| {
                    match self.sema.types.get(inner_slice) {
                        TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                        _ => None,
                    }
                });
                let aw_segs = [
                    String::new(),
                    String::from("core"),
                    String::from("slice"),
                    String::from("ArrayWindows"),
                ];
                if let Some(et) = elem_ty
                    && let Some(aw_gid) = self.sema.resolve_generic_type_path(&aw_segs, self.mod_id)
                    && let Ok(awt) = self.sema.instantiate_generic_type_mono(
                        aw_gid,
                        vec![
                            MonoArg::Type(et),
                            MonoArg::Const((prefix.len() + suffix.len()) as i128),
                        ],
                        span,
                    )
                {
                    recv_exp = Some(awt);
                }
            }
        }
        if recv_exp.is_none()
            && method == "map"
            && args.len() == 1
            && let Some(exp_ty) = expected
            && let TypeKind::Array {
                elem: dst_elem,
                len: dst_len,
            } = self.sema.types.get(exp_ty).clone()
            && matches!(
                &args[0].kind,
                ExprKind::Path { segs, args: __pa }
                    if __pa.parent_ty_args().is_empty()
                        && __pa.ty_args().is_empty()
                        && matches!(segs.last().map(String::as_str), Some("into" | "from"))
            )
            && match &receiver.kind {
                ExprKind::ArrayRepeat { value, .. } => is_untyped_int_expr(value),
                ExprKind::Array(es) => !es.is_empty() && es.iter().all(is_untyped_int_expr),
                _ => false,
            }
            && let Some(from_tid) = self.sema.core_trait_id("convert", "From")
        {
            let int_cands = [
                TY_U8, TY_U16, TY_U32, TY_U64, TY_U128, TY_USIZE, TY_I8, TY_I16, TY_I32, TY_I64,
                TY_I128, TY_ISIZE,
            ];
            let mut uniq: Option<TypeId> = None;
            let mut ambig = false;
            for &ic in &int_cands {
                if self
                    .sema
                    .find_trait_impl_method_with_trait_args(dst_elem, "from", Some(from_tid), &[ic])
                    .is_some()
                {
                    if uniq.is_some() {
                        ambig = true;
                        break;
                    }
                    uniq = Some(ic);
                }
            }
            if !ambig && let Some(src_elem) = uniq {
                recv_exp = Some(self.sema.types.intern_array(src_elem, dst_len));
            }
        }
        if recv_exp.is_none()
            && let ExprKind::MethodCall(__mc) = &receiver.kind
            && let MethodCallExpr {
                receiver: inner_recv,
                method: inner_m,
                ty_args: inner_ta,
                args: inner_args,
            } = __mc.as_ref()
            && matches!(inner_m.as_str(), "as_ref" | "as_mut")
            && inner_ta.is_empty()
            && inner_args.is_empty()
            && let Some(raw_x_ty) = self.quick_infer_expr_ty(inner_recv)
        {
            let is_mut = inner_m == "as_mut";
            let tr_name = if is_mut { "AsMut" } else { "AsRef" };
            if let Some(as_tid) = self.sema.core_trait_id("convert", tr_name) {
                let mut x_cands = vec![raw_x_ty];
                let mut cur = raw_x_ty;
                while let Some(inner) = self.sema.types.deref_inner(cur) {
                    x_cands.push(inner);
                    cur = inner;
                }
                let bound_as_target: Option<TypeId> = x_cands.iter().find_map(|xc| {
                    let hs = self.ty_trait_bound_hints.get(xc)?;
                    let mut uniq: Option<TypeId> = None;
                    for (htid, hargs) in hs {
                        if *htid == as_tid && hargs.len() == 1 {
                            if uniq.is_some_and(|u| u != hargs[0]) {
                                return None;
                            }
                            uniq = Some(hargs[0]);
                        }
                    }
                    uniq
                });
                if let Some(bt) = bound_as_target {
                    recv_exp = Some(self.sema.types.intern_ref(is_mut, bt));
                }
                if recv_exp.is_none() {
                    let imp_idxs = self
                        .sema
                        .trait_impls_by_trait
                        .get(&as_tid)
                        .cloned()
                        .unwrap_or_default();
                    let mut matched_target: Option<TypeId> = None;
                    let mut multi = false;
                    for x_ty in x_cands {
                        for &idx in &imp_idxs {
                            let (imp_mod, imp_gens, imp_target, imp_targs, imp_resolved) = {
                                let imp = &self.sema.trait_impls[idx];
                                (
                                    imp.mod_id,
                                    imp.block.generics.clone(),
                                    imp.block.target.clone(),
                                    imp.block
                                        .trait_path
                                        .as_ref()
                                        .map_or_else(Vec::new, |(_, a)| a.clone()),
                                    imp.resolved_target,
                                )
                            };
                            if let Some(rt) = imp_resolved
                                && rt != x_ty
                            {
                                continue;
                            }
                            let subst_opt = if imp_resolved == Some(x_ty) {
                                Some(SubstEnv::default())
                            } else {
                                self.sema
                                    .match_impl_target(&imp_gens, &imp_target, x_ty, imp_mod)
                            };
                            let Some(subst) = subst_opt else {
                                continue;
                            };
                            if let Some(GenericArg::Type(t_te)) = imp_targs.first() {
                                self.sema.push_subst(subst);
                                let t_res = self.sema.resolve_type(t_te, imp_mod, Some(x_ty)).ok();
                                self.sema.pop_subst();
                                if let Some(target_t) = t_res {
                                    let ref_t = self.sema.types.intern_ref(is_mut, target_t);
                                    let is_builtin_slice_m =
                                        matches!(self.sema.types.get(target_t), TypeKind::Slice(_))
                                            && matches!(
                                                method,
                                                "iter"
                                                    | "iter_mut"
                                                    | "len"
                                                    | "is_empty"
                                                    | "first"
                                                    | "last"
                                                    | "split_first"
                                                    | "split_last"
                                                    | "chunks"
                                                    | "chunks_exact"
                                                    | "windows"
                                                    | "starts_with"
                                                    | "ends_with"
                                                    | "contains"
                                                    | "as_ptr"
                                                    | "as_mut_ptr"
                                            );
                                    let has_method = is_builtin_slice_m
                                        || self
                                            .sema
                                            .get_inherent_method(target_t, method)
                                            .is_some()
                                        || self.sema.get_inherent_method(ref_t, method).is_some()
                                        || self
                                            .sema
                                            .find_generic_impl_method(target_t, method)
                                            .is_some()
                                        || self
                                            .sema
                                            .find_generic_impl_method(ref_t, method)
                                            .is_some()
                                        || self
                                            .sema
                                            .find_trait_impl_method_ex(
                                                target_t,
                                                method,
                                                None,
                                                &[],
                                                true,
                                            )
                                            .is_some_and(|(ii, ..)| {
                                                self.sema.trait_impls[ii].trait_id.is_some_and(
                                                    |tid| {
                                                        self.sema.traits[tid.0 as usize].mod_id
                                                            == self.mod_id
                                                            || self.sema.modules[self.mod_id]
                                                                .traits
                                                                .values()
                                                                .any(|&t| t == tid)
                                                    },
                                                )
                                            });
                                    if has_method {
                                        if matched_target.is_some_and(|prev| prev != ref_t) {
                                            multi = true;
                                            break;
                                        }
                                        matched_target = Some(ref_t);
                                    }
                                }
                            }
                        }
                        if multi || matched_target.is_some() {
                            break;
                        }
                    }
                    if !multi && let Some(ref_t) = matched_target {
                        recv_exp = Some(ref_t);
                    }
                }
            }
        }
        if recv_exp.is_none()
            && method == "try_into"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
        {
            let target_ty = match self.sema.types.get(exp_ty).clone() {
                TypeKind::Enum(et) => et
                    .variants
                    .iter()
                    .find(|v| matches!(v.name.as_str(), "Ok" | "Some") && v.fields.len() == 1)
                    .map(|v| v.fields[0].ty),
                _ => None,
            };
            if let Some(tt) = target_ty {
                if let ExprKind::Index { index, .. } = &receiver.kind
                    && matches!(index.kind, ExprKind::Range { .. })
                    && let TypeKind::Ref { mutable, inner } = self.sema.types.get(tt).clone()
                    && let TypeKind::Array { elem, .. } = self.sema.types.get(inner).clone()
                {
                    let sl = self.sema.types.intern_slice(elem);
                    recv_exp = Some(self.sema.types.intern_ref(mutable, sl));
                } else if let TypeKind::Array { elem, .. } = self.sema.types.get(tt).clone()
                    && matches!(
                        &receiver.kind,
                        ExprKind::MethodCall(__mc)
                            if { let MethodCallExpr { method: rm, args: rargs, .. } = __mc.as_ref(); rm == "collect" && rargs.is_empty() })
                    && let Some(vgid) = self.sema.core_vec_gid()
                    && let Ok(vt) = self.sema.instantiate_generic_type_mono(
                        vgid,
                        vec![MonoArg::Type(elem)],
                        span,
                    )
                {
                    recv_exp = Some(vt);
                } else if super::super::ast_util::is_untyped_int_expr(receiver)
                    && !self.sema.types.is_int(tt)
                    && let Some(tf_tid) = self.sema.core_trait_id("convert", "TryFrom")
                {
                    let mut uniq_int: Option<TypeId> = None;
                    let mut multi = false;
                    for int_ty in [
                        TY_I8, TY_I16, TY_I32, TY_I64, TY_I128, TY_ISIZE, TY_U8, TY_U16, TY_U32,
                        TY_U64, TY_U128, TY_USIZE,
                    ] {
                        if self
                            .sema
                            .type_implements_trait_with_args(tt, tf_tid, &[int_ty])
                        {
                            if uniq_int.is_some() {
                                multi = true;
                                break;
                            }
                            uniq_int = Some(int_ty);
                        }
                    }
                    if !multi && let Some(int_ty) = uniq_int {
                        recv_exp = Some(int_ty);
                    }
                }
            }
        }
        if recv_exp.is_none()
            && let Some(exp_ty) = expected
            && let TypeKind::Enum(et) = self.sema.types.get(exp_ty).clone()
            && let Some(ok_v) = et
                .variants
                .iter()
                .find(|v| v.name == "Ok" && v.fields.len() == 1)
            && let ExprKind::Call {
                callee,
                args: cargs,
            } = &receiver.kind
            && cargs.len() == 1
            && let ExprKind::Path { segs, args: __pa } = &callee.kind
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
            && segs.last().map(String::as_str) == Some("Err")
            && let Some(err_ty) = self.quick_infer_expr_ty(&cargs[0])
            && let Some(res_gid) = self.sema.core_result_gid()
            && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                res_gid,
                vec![MonoArg::Type(ok_v.fields[0].ty), MonoArg::Type(err_ty)],
                span,
            )
        {
            recv_exp = Some(rt);
        }
        if recv_exp.is_none()
            && method == "map_err"
            && args.len() == 1
            && matches!(
                &receiver.kind,
                ExprKind::Match { .. } | ExprKind::If { .. } | ExprKind::IfLet(_)
            )
            && let Some(exp_ty) = expected
            && let TypeKind::Enum(et) = self.sema.types.get(exp_ty).clone()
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
                name: ename,
                subpat: None,
                ..
            } = &cparams[0].pat.kind
        {
            // When `map_err(|e| e.with_span(...).at(...))` preserves the exact error
            // type `E`, forward `expected` (`Result<T, E>`) directly to a `match`/`if`
            // receiver (e.g. `darling`'s `match *__item { ... }.map_err(|e| e.with_span(...))`).
            let mut root = cbody.as_ref();
            while let ExprKind::MethodCall(__mc) = &root.kind
                && let MethodCallExpr { receiver: r, .. } = __mc.as_ref()
            {
                root = r.as_ref();
            }
            let is_root_var = super::super::ast_util::is_var_path(root, ename);
            if is_root_var || super::super::ast_util::expr_mentions_ident(cbody, ename) {
                let err_ty = err_v.fields[0].ty;
                let param_matches_err = is_root_var
                    || self
                        .scan_expr_for_var_hint(ename, cbody)
                        .is_none_or(|pt| pt == err_ty);
                if param_matches_err {
                    let mark = self.hint_env.len();
                    self.hint_env.push((ename.clone(), Some(err_ty)));
                    let body_ty = self.quick_infer_expr_ty(cbody);
                    self.hint_env.truncate(mark);
                    if body_ty == Some(err_ty) {
                        recv_exp = Some(exp_ty);
                    }
                }
            }
        }
        if recv_exp.is_none()
            && method == "map_err"
            && !matches!(
                &receiver.kind,
                ExprKind::Match { .. }
                    | ExprKind::If { .. }
                    | ExprKind::IfLet(_)
                    | ExprKind::Loop { .. }
            )
            && !matches!(
                &receiver.kind,
                ExprKind::MethodCall(__mc)
                    if { let MethodCallExpr { method: rm, .. } = __mc.as_ref(); matches!(rm.as_str(), "or_else" | "map_err" | "ok_or" | "ok_or_else" | "ok_or_raise") })
            && let Some(exp_ty) = expected
            && let TypeKind::Enum(et) = self.sema.types.get(exp_ty).clone()
            && let Some(ok_v) = et
                .variants
                .iter()
                .find(|v| v.name == "Ok" && v.fields.len() == 1)
            && (self.expr_has_unbound_generic_ret(receiver)
                || matches!(
                    &receiver.kind,
                    ExprKind::MethodCall(__mc)
                        if { let MethodCallExpr { method: inner_m, .. } = __mc.as_ref(); matches!(
                            inner_m.as_str(),
                            "try_into"
                                | "parse"
                                | "ok"
                                | "log_err"
                                | "map"
                                | "find_map"
                                | "and_then"
                                | "or_else"
                                | "filter"
                                | "get"
                                | "get_mut"
                        ) })
                || matches!(
                    &receiver.kind,
                    ExprKind::Call { callee, args: cargs }
                        if cargs.is_empty() && matches!(callee.kind, ExprKind::Closure { .. })
                )
                || matches!(
                    &receiver.kind,
                    ExprKind::Call { callee, .. }
                        if matches!(
                            &callee.kind,
                            ExprKind::Path { segs, args: __pa }
                                if segs.len() >= 2
                                    && __pa.parent_ty_args().is_empty()
                                    && __pa.ty_args().is_empty()
                                    && !matches!(
                                        segs.last().map(String::as_str),
                                        Some("Some" | "Ok" | "Err")
                                    )
                                    && !(segs.last().map(String::as_str) == Some("from")
                                        && segs[segs.len() - 2].as_str() == "Result")
                        ) && expr_needs_inference_hint(receiver)
                ))
            && let Some(res_gid) = self.sema.core_result_gid()
        {
            let inferred_err_from_arg = if args.len() == 1 {
                let exp_err_ty = et
                    .variants
                    .iter()
                    .find(|v| v.name == "Err" && v.fields.len() == 1)
                    .map(|v| v.fields[0].ty);
                match &args[0].kind {
                    ExprKind::Path { segs, args: __pa } => {
                        let parent_ty_args = __pa.parent_ty_args();
                        self.sema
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
                                let err_ty = exp_err_ty?;
                                let (egid, vidx) = self
                                    .sema
                                    .resolve_generic_enum_variant_path(segs, self.mod_id)?;
                                if self
                                    .sema
                                    .mono_type_origin
                                    .get(&err_ty)
                                    .is_some_and(|(og, _)| {
                                        *og == self.unwrap_generic_type_alias(egid)
                                    })
                                    && let TypeKind::Enum(err_et) = self.sema.types.get(err_ty)
                                    && err_et
                                        .variants
                                        .get(vidx)
                                        .is_some_and(|v| v.fields.len() == 1)
                                {
                                    Some(err_et.variants[vidx].fields[0].ty)
                                } else {
                                    None
                                }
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
                            })
                            .or_else(|| {
                                if segs.len() >= 2 && !parent_ty_args.is_empty() {
                                    let pte = TypeExpr {
                                        kind: TypeExprKind::Path {
                                            segs: segs[..segs.len() - 1].to_vec(),
                                            args: parent_ty_args.to_vec().into(),
                                        },
                                        span,
                                    };
                                    let sty = self
                                        .sema
                                        .resolve_type(&pte, self.mod_id, self.self_ty)
                                        .ok()?;
                                    let mname = segs.last()?.as_str();
                                    let has_self_method =
                                        self.sema.get_inherent_method(sty, mname).is_some_and(
                                            |fid| {
                                                let sig = &self.sema.fn_sigs[fid.0 as usize];
                                                sig.self_param.is_some() && sig.params.len() == 1
                                            },
                                        ) || self
                                            .sema
                                            .find_generic_impl_method(sty, mname)
                                            .is_some_and(|(_, _, fdecl, ..)| {
                                                fdecl.params.len() == 1
                                                    && matches!(
                                                        fdecl.params.first(),
                                                        Some(FnParam::SelfParam {
                                                            is_ref: false,
                                                            ..
                                                        })
                                                    )
                                            });
                                    has_self_method.then_some(sty)
                                } else {
                                    None
                                }
                            })
                    }
                    ExprKind::Closure { params, body, .. } if params.len() == 1 => {
                        let p0 = &params[0];
                        p0.ty
                            .as_ref()
                            .filter(|te| !super::super::ast_util::type_expr_has_infer(te))
                            .and_then(|te| {
                                self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                            })
                            .or_else(|| match &p0.pat.kind {
                                PatKind::Path(segs) => {  self
                                    .sema
                                    .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                                    .map(|(ety, _)| ety)
                                    .or_else(|| {
                                        self.sema.resolve_type_path(segs, self.mod_id, self.self_ty)
                                    }) },
                                PatKind::TupleStruct(__ts) => { let TupleStructPat { path: segs, .. } = __ts.as_ref(); self
                                    .sema
                                    .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                                    .map(|(ety, _)| ety)
                                    .or_else(|| {
                                        self.sema.resolve_type_path(segs, self.mod_id, self.self_ty)
                                    }) },
                                PatKind::Struct(__sp) => { let StructPat { path: segs, .. } = __sp.as_ref(); self
                                    .sema
                                    .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                                    .map(|(ety, _)| ety)
                                    .or_else(|| {
                                        self.sema.resolve_type_path(segs, self.mod_id, self.self_ty)
                                    }) },
                                _ => None,
                            })
                            .or_else(|| {
                                let out_err = exp_err_ty?;
                                let PatKind::Ident {
                                    name: pname,
                                    subpat: None,
                                    ..
                                } = &p0.pat.kind
                                else {
                                    return None;
                                };
                                let mut tail = body.as_ref();
                                while let ExprKind::Block { block, .. } = &tail.kind {
                                    if let Some(t) = block.tail.as_deref() {
                                        tail = t;
                                    } else {
                                        break;
                                    }
                                }
                                if super::super::is_var_path(tail, pname) {
                                    return Some(out_err);
                                }
                                if let Some(scanned_err) = self.scan_expr_for_var_hint(pname, body)
                                    && !self.sema.types.is_unsized(scanned_err)
                                {
                                    return Some(scanned_err);
                                }
                                if let ExprKind::MethodCall(__mc) = &tail.kind && let MethodCallExpr {
                                    receiver: mrecv,
                                    method: mm,
                                    args: margs,
                                    ..
                                } = __mc.as_ref()
                                    && let Some(arg_pos) =
                                        margs.iter().position(|a| super::super::is_var_path(a, pname))
                                    && let Some(rty) = self.quick_infer_expr_ty(mrecv)
                                {
                                    let rbase = self.sema.types.deref_inner(rty).unwrap_or(rty);
                                    let is_id_method = self
                                        .sema
                                        .find_generic_impl_method(rbase, mm)
                                        .is_some_and(|(_, _, fd, ..)| {
                                            let param_idx = arg_pos
                                                + usize::from(matches!(
                                                    fd.params.first(),
                                                    Some(FnParam::SelfParam { .. })
                                                ));
                                            matches!(
                                                (fd.params.get(param_idx), &fd.ret),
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
                                                    && fd.generics.iter().any(|gp| matches!(
                                                        gp,
                                                        GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == &ps[0] }))
                                            )
                                        });
                                    if is_id_method {
                                        return Some(out_err);
                                    }
                                }
                                None
                            })
                    }
                    _ => None,
                }
            } else {
                None
            };
            if let Some(err_hint) = inferred_err_from_arg
                && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                    res_gid,
                    vec![MonoArg::Type(ok_v.fields[0].ty), MonoArg::Type(err_hint)],
                    span,
                )
            {
                recv_exp = Some(rt);
            }
        }
        if recv_exp.is_none()
            && method == "map"
            && args.len() == 1
            && let ExprKind::Array(es) = &receiver.kind
            && !es.is_empty()
            && es.iter().all(is_untyped_int_expr)
            && let ExprKind::Closure { params, body, .. } = &args[0].kind
            && params.len() == 1
            && let PatKind::Ident {
                name: pname,
                subpat: None,
                ..
            } = &params[0].pat.kind
            && let Some(elem_ty) = self.scan_expr_for_var_hint(pname, body)
            && self.sema.types.is_int(elem_ty)
        {
            recv_exp = Some(self.sema.types.intern_array(elem_ty, es.len() as u64));
        }
        // Propagate `expected` through builder / iterator-adaptor chains rooted at a free fn or
        // method call: (a) `self -> Self` (`elaborate(...).filter_only_self()`), and
        // (b) `self -> Wrapper<..., Self>` (`...filter_to_traits()` -> `FilterToTraits<I, Self>`).
        if recv_exp.is_none()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && matches!(
                receiver.kind,
                ExprKind::Call { .. } | ExprKind::MethodCall(_)
            )
            && !self.sema.types.is_unsized(exp_ty)
        {
            if self
                .sema
                .find_generic_impl_method(exp_ty, method)
                .is_some_and(|(_, _, fdecl, _, _, _)| {
                    fdecl.ret.as_ref().is_some_and(|rt| {
                        matches!(&rt.kind, TypeExprKind::Path { segs, .. } if segs.as_slice() == ["Self"])
                    })
                })
            {
                recv_exp = Some(exp_ty);
            } else if let Some((egid, emargs)) = self.sema.mono_type_origin.get(&exp_ty).cloned() {
                let eff_egid = self.unwrap_generic_type_alias(egid);
                for (mi, ma) in emargs.iter().enumerate() {
                    if let MonoArg::Type(cand_ty) = *ma
                        && !self.sema.types.is_unsized(cand_ty)
                        && let Some((_, _, fdecl, _, fn_mod, _)) =
                            self.sema.find_generic_impl_method(cand_ty, method)
                        && let Some(TypeExpr {
                            kind: TypeExprKind::Path { segs: rsegs, args: rargs },
                            ..
                        }) = &fdecl.ret
                        && self
                            .sema
                            .resolve_generic_type_path(rsegs, fn_mod)
                            .is_some_and(|g| self.unwrap_generic_type_alias(g) == eff_egid)
                        && matches!(
                            rargs.get(mi),
                            Some(GenericArg::Type(TypeExpr {
                                kind: TypeExprKind::Path { segs, args },
                                ..
                            })) if segs.as_slice() == ["Self"] && args.is_empty()
                        )
                    {
                        recv_exp = Some(cand_ty);
                        break;
                    }
                }
            }
        }
        // Builder chain rooted at a generic type constructor `Type::ctor(...).m1(...).m2(...)`:
        // 1) If `expected` is a concrete instantiation of `Type` and `method` returns `Self`,
        //    propagate `expected` down the builder chain.
        // 2) If `expected` is `None` and `method` is uniquely implemented on a concrete
        //    specialized impl of `Type` (e.g. `impl<'a> Snippet<'a, Patch<'a>> { fn patches(...) }`),
        //    propagate that unique concrete instantiation down the chain.
        if recv_exp.is_none()
            && let Some(chain_gid) = {
                let mut cur = receiver;
                for _ in 0..16 {
                    match &cur.kind {
                        ExprKind::MethodCall(__mc) => {
                            let MethodCallExpr { receiver: r, .. } = __mc.as_ref();
                            cur = r
                        }
                        _ => break,
                    }
                }
                if let ExprKind::Call { callee, .. } = &cur.kind
                    && let ExprKind::Path { segs, args: __pa } = &callee.kind
                    && segs.len() >= 2
                    && __pa.parent_ty_args().is_empty()
                    && __pa.ty_args().is_empty()
                {
                    self.sema
                        .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                        .map(|g| self.unwrap_generic_type_alias(g))
                } else {
                    None
                }
            }
        {
            if let Some(exp_ty) = expected
                && self
                    .sema
                    .mono_type_origin
                    .get(&exp_ty)
                    .is_some_and(|(og, _)| self.unwrap_generic_type_alias(*og) == chain_gid)
                && self
                    .sema
                    .find_generic_impl_method(exp_ty, method)
                    .is_some_and(|(_, _, fdecl, _, _, _)| {
                        fdecl.ret.as_ref().is_some_and(|rt| {
                            matches!(&rt.kind, TypeExprKind::Path { segs, .. } if segs.as_slice() == ["Self"])
                        })
                    })
            {
                recv_exp = Some(exp_ty);
            } else if expected.is_none()
                && !self.sema.generic_impls.iter().any(|imp| {
                    !imp.block.generics.is_empty()
                        && imp
                            .block
                            .items
                            .iter()
                            .any(|it| matches!(&it.kind, ItemKind::Fn(f) if f.name == method))
                        && matches!(
                            &imp.block.target.kind,
                            TypeExprKind::Path { segs, .. }
                                if self
                                    .sema
                                    .resolve_generic_type_path(segs, imp.mod_id)
                                    .is_some_and(|g| self.unwrap_generic_type_alias(g) == chain_gid)
                        )
                })
            {
                let mut unique_ty: Option<TypeId> = None;
                let mut ambiguous = false;
                for ((ty, mname), _) in &self.sema.inherent_methods {
                    if mname == method
                        && self
                            .sema
                            .mono_type_origin
                            .get(ty)
                            .is_some_and(|(og, _)| self.unwrap_generic_type_alias(*og) == chain_gid)
                    {
                        if let Some(prev) = unique_ty {
                            if prev != *ty {
                                ambiguous = true;
                                break;
                            }
                        } else {
                            unique_ty = Some(*ty);
                        }
                    }
                }
                if !ambiguous && unique_ty.is_none() {
                    let n_imp = self.sema.generic_impls.len();
                    for idx in 0..n_imp {
                        let imp = &self.sema.generic_impls[idx];
                        if !imp.block.generics.is_empty() {
                            continue;
                        }
                        let has_m = imp
                            .block
                            .items
                            .iter()
                            .any(|it| matches!(&it.kind, ItemKind::Fn(f) if f.name == method));
                        if !has_m {
                            continue;
                        }
                        let imp_mod = imp.mod_id;
                        let imp_target = imp.block.target.clone();
                        let matches_gid = match &imp_target.kind {
                            TypeExprKind::Path { segs: tsegs, .. } => self
                                .sema
                                .resolve_generic_type_path(tsegs, imp_mod)
                                .is_some_and(|g| self.unwrap_generic_type_alias(g) == chain_gid),
                            _ => false,
                        };
                        if matches_gid
                            && let Ok(ct) = self.sema.resolve_type(&imp_target, imp_mod, None)
                        {
                            if let Some(prev) = unique_ty {
                                if prev != ct {
                                    ambiguous = true;
                                    break;
                                }
                            } else {
                                unique_ty = Some(ct);
                            }
                        }
                    }
                }
                if !ambiguous && let Some(ct) = unique_ty {
                    recv_exp = Some(ct);
                }
            }
        }
        if recv_exp.is_none()
            && let Some(recv_gid) = {
                let mut inner_r = receiver;
                let mut unwrapped_res_or_opt = false;
                for _ in 0..16 {
                    match &inner_r.kind {
                        ExprKind::Try(e) => {
                            inner_r = e.as_ref();
                            unwrapped_res_or_opt = true;
                        }
                        ExprKind::MethodCall(__mc)
                            if let MethodCallExpr {
                                receiver: r,
                                method: m,
                                ..
                            } = __mc.as_ref()
                                && matches!(m.as_str(), "unwrap" | "expect") =>
                        {
                            inner_r = r.as_ref();
                            unwrapped_res_or_opt = true;
                        }
                        ExprKind::MethodCall(__mc) => {
                            let MethodCallExpr { receiver: r, .. } = __mc.as_ref();
                            inner_r = r.as_ref();
                        }
                        _ => break,
                    }
                }
                if !unwrapped_res_or_opt
                    && let ExprKind::Block { block: vb, .. } = &inner_r.kind
                    && vb.tail.as_deref().is_some_and(|t| {
                        super::super::ast_util::is_var_path(t, "__vec_lit")
                            || super::super::ast_util::is_var_path(t, "__vec_buf")
                            || super::super::ast_util::is_var_path(t, "__v")
                    })
                {
                    self.sema.core_vec_gid()
                } else if let ExprKind::Call { callee, .. } = &inner_r.kind
                    && let ExprKind::Path { segs, args: __pa } = &callee.kind
                    && __pa.parent_ty_args().is_empty()
                    && __pa.ty_args().is_empty()
                {
                    if !unwrapped_res_or_opt && segs.len() >= 2 {
                        self.sema
                            .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                            .map(|g| {
                                let eff = self.unwrap_generic_type_alias(g);
                                let ctor = segs.last().unwrap().as_str();
                                self.sema
                                    .find_generic_impl_for_type_template(eff, ctor)
                                    .and_then(|(_, imp, fdecl, _)| {
                                        let ret_te = fdecl.ret.as_ref()?;
                                        if let TypeExprKind::Path { segs: rsegs, .. } = &ret_te.kind
                                            && !(rsegs.len() == 1 && rsegs[0] == "Self")
                                        {
                                            self.sema
                                                .resolve_generic_type_path(rsegs, imp.mod_id)
                                                .map(|rg| self.unwrap_generic_type_alias(rg))
                                        } else {
                                            None
                                        }
                                    })
                                    .unwrap_or(eff)
                            })
                    } else {
                        None
                    }
                    .or_else(|| {
                        let gfid = self.sema.resolve_generic_fn_path(segs, self.mod_id)?;
                        let tpl = &self.sema.generic_fns[gfid.0 as usize];
                        let ret_te = tpl.decl.ret.as_ref()?;
                        let inner_te = if unwrapped_res_or_opt {
                            match &ret_te.kind {
                                TypeExprKind::Path {
                                    segs: rsegs,
                                    args: rargs,
                                } if matches!(
                                    rsegs.last().map(String::as_str),
                                    Some("Result" | "Option")
                                ) && let Some(GenericArg::Type(ok_te)) = rargs.first() =>
                                {
                                    ok_te
                                }
                                _ => return None,
                            }
                        } else {
                            ret_te
                        };
                        match &inner_te.kind {
                            TypeExprKind::Path { segs: isegs, .. } => self
                                .sema
                                .resolve_generic_type_path(isegs, tpl.mod_id)
                                .map(|g| self.unwrap_generic_type_alias(g)),
                            _ => None,
                        }
                    })
                } else {
                    None
                }
            }
        {
            // Infer receiver type for builder/wrapper chains like `RcVecBuilder::new().build()`,
            // `PopoverMenu::new(...).with_handle(h).menu(|w, cx| ...)`, or
            // `vec![None; cols].into_table_row(cols)` using O(1) generic-impl and trait-impl
            // indices instead of scanning all impls.
            self.sema.sync_generic_impl_index();
            let g_idxs: Vec<usize> = self
                .sema
                .generic_impls_by_gid
                .get(&recv_gid)
                .cloned()
                .unwrap_or_default();
            if let Some(exp_ty) = expected {
                for &idx in &g_idxs {
                    let imp_mod = self.sema.generic_impls[idx].mod_id;
                    let imp_target = self.sema.generic_impls[idx].block.target.clone();
                    let ret_opt = self.sema.generic_impls[idx]
                        .block
                        .items
                        .iter()
                        .find_map(|it| {
                            if let ItemKind::Fn(f) = &it.kind
                                && f.name == method
                            {
                                f.ret.clone()
                            } else {
                                None
                            }
                        });
                    let Some(ret_te) = ret_opt else {
                        continue;
                    };
                    let imp_generics = self.sema.generic_impls[idx].block.generics.clone();
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    let ret_replaced = replace_self_type_expr(&ret_te, &imp_target);
                    self.sema.unify_type_expr(
                        &ret_replaced,
                        exp_ty,
                        &imp_generics,
                        &mut inf_t,
                        &mut inf_c,
                        imp_mod,
                        None,
                    );
                    if let Some(resolved_recv) =
                        self.try_resolve_under(&imp_target, imp_mod, None, None, &inf_t, &inf_c)
                    {
                        recv_exp = Some(resolved_recv);
                        break;
                    }
                }
                if recv_exp.is_none() {
                    self.sema.sync_trait_impl_index();
                    let t_idxs: Vec<usize> = self
                        .sema
                        .trait_impl_by_generic_target
                        .get(&(recv_gid, String::from(method)))
                        .cloned()
                        .unwrap_or_default();
                    for idx in t_idxs {
                        let (imp_mod, imp_target, imp_generics, ret_te) = {
                            let imp = &self.sema.trait_impls[idx];
                            let Some((fdecl, _, _, _)) =
                                self.sema.lookup_trait_impl_or_default_method(imp, method)
                            else {
                                continue;
                            };
                            let Some(rt) = fdecl.ret.clone() else {
                                continue;
                            };
                            (
                                imp.mod_id,
                                imp.block.target.clone(),
                                imp.block.generics.clone(),
                                rt,
                            )
                        };
                        let mut inf_t = BTreeMap::new();
                        let mut inf_c = BTreeMap::new();
                        let ret_replaced = replace_self_type_expr(&ret_te, &imp_target);
                        self.sema.unify_type_expr(
                            &ret_replaced,
                            exp_ty,
                            &imp_generics,
                            &mut inf_t,
                            &mut inf_c,
                            imp_mod,
                            None,
                        );
                        if let Some(resolved_recv) =
                            self.try_resolve_under(&imp_target, imp_mod, None, None, &inf_t, &inf_c)
                        {
                            recv_exp = Some(resolved_recv);
                            break;
                        }
                    }
                }
            }
            if recv_exp.is_none() && !args.is_empty() {
                for &idx in &g_idxs {
                    let (imp_mod, imp_target, imp_generics, fdecl_opt) = {
                        let imp = &self.sema.generic_impls[idx];
                        let f = imp.block.items.iter().find_map(|it| match &it.kind {
                            ItemKind::Fn(f) if f.name == method => Some(f.clone()),
                            _ => None,
                        });
                        (
                            imp.mod_id,
                            imp.block.target.clone(),
                            imp.block.generics.clone(),
                            f,
                        )
                    };
                    let Some(fdecl) = fdecl_opt else {
                        continue;
                    };
                    let non_self_params: Vec<&TypeExpr> = fdecl
                        .params
                        .iter()
                        .filter_map(|p| match p {
                            FnParam::Typed { ty, .. } => Some(ty),
                            FnParam::SelfParam { .. } => None,
                        })
                        .collect();
                    if non_self_params.len() != args.len() {
                        continue;
                    }
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    for (pte, arg) in non_self_params.iter().zip(args.iter()) {
                        if let ExprKind::Closure { body: cbody, .. } = &arg.kind {
                            let fb_ret: Option<&TypeExpr> = match &pte.kind {
                                TypeExprKind::ImplFn(fb) => fb.ret.as_deref(),
                                TypeExprKind::Path { segs, args: pa }
                                    if segs.len() == 1 && pa.is_empty() =>
                                {
                                    fdecl
                                        .generics
                                        .iter()
                                        .find_map(|gp| match gp {
                                            GenericParam::Type(__tp) if let TypeGenericParam {
                                                name,
                                                fn_bound: Some(fb),
                                                ..
                                            } = __tp.as_ref() && name == &segs[0] => fb.ret.as_deref(),
                                            _ => None,
                                        })
                                        .or_else(|| {
                                            fdecl.where_trait_bounds.iter().find_map(
                                                |(lhs, tp, ta)| {
                                                    if tp.len() == 1
                                                        && tp[0] == "__fn_bound"
                                                        && matches!(
                                                            &lhs.kind,
                                                            TypeExprKind::Path { segs: ls, args: la }
                                                                if ls.len() == 1
                                                                    && la.is_empty()
                                                                    && ls[0] == segs[0]
                                                        )
                                                        && let Some(GenericArg::Type(TypeExpr {
                                                            kind: TypeExprKind::ImplFn(fb),
                                                            ..
                                                        })) = ta.first()
                                                    {
                                                        fb.ret.as_deref()
                                                    } else {
                                                        None
                                                    }
                                                },
                                            )
                                        })
                                }
                                _ => None,
                            };
                            if let Some(ret_te) = fb_ret
                                && let Some(cret_ty) = self.quick_infer_expr_ty(cbody)
                            {
                                let ret_rep = replace_self_type_expr(ret_te, &imp_target);
                                self.sema.unify_type_expr(
                                    &ret_rep,
                                    cret_ty,
                                    &imp_generics,
                                    &mut inf_t,
                                    &mut inf_c,
                                    imp_mod,
                                    None,
                                );
                            }
                        } else if let Some(aty) = self.quick_infer_expr_ty(arg) {
                            let pte_rep = replace_self_type_expr(pte, &imp_target);
                            self.sema.unify_type_expr(
                                &pte_rep,
                                aty,
                                &imp_generics,
                                &mut inf_t,
                                &mut inf_c,
                                imp_mod,
                                None,
                            );
                        }
                    }
                    if (!inf_t.is_empty() || !inf_c.is_empty())
                        && let Some(resolved_recv) =
                            self.try_resolve_under(&imp_target, imp_mod, None, None, &inf_t, &inf_c)
                    {
                        recv_exp = Some(resolved_recv);
                        break;
                    }
                }
            }
        }
        if recv_exp.is_none()
            && method == "shared"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let Some((sgid, margs)) = self.sema.mono_type_origin.get(&exp_ty).cloned()
            && self.sema.generic_types[self.unwrap_generic_type_alias(sgid).0 as usize].name
                == "Shared"
            && let Some(&MonoArg::Type(inner_fut)) = margs.first()
        {
            recv_exp = Some(inner_fut);
        }
        if recv_exp.is_none()
            && matches!(method, "into_lower" | "into_upper")
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let Some((_, margs)) = self.sema.mono_type_origin.get(&exp_ty).cloned()
            && margs.len() == 1
            && let MonoArg::Type(inner_ty) = margs[0]
        {
            recv_exp = Some(inner_ty);
        }
        if recv_exp.is_none()
            && method == "with_tag"
            && args.len() == 1
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
        {
            recv_exp = Some(exp_ty);
        }
        if recv_exp.is_none()
            && method == "to_wasmtime_result"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let TypeKind::Enum(outer_et) = self.sema.types.get(exp_ty).clone()
            && let Some(ok_outer) = outer_et
                .variants
                .iter()
                .find(|v| v.name == "Ok" && v.fields.len() == 1)
            && let TypeKind::Enum(inner_et) = self.sema.types.get(ok_outer.fields[0].ty).clone()
            && let Some(ok_inner) = inner_et
                .variants
                .iter()
                .find(|v| v.name == "Ok" && v.fields.len() == 1)
            && let Some(res_gid) = self.sema.core_result_gid()
        {
            let inner_ok_ty = ok_inner.fields[0].ty;
            let anyhow_err_ty = self
                .sema
                .resolve_type_path(
                    &[String::from("anyhow"), String::from("Error")],
                    self.mod_id,
                    None,
                )
                .or_else(|| {
                    self.sema
                        .resolve_extern_crate(self.mod_id, "anyhow")
                        .and_then(|am| self.sema.modules[am].types.get("Error").copied())
                });
            if let Some(aerr) = anyhow_err_ty
                && let Ok(rty) = self.sema.instantiate_generic_type_mono(
                    res_gid,
                    vec![MonoArg::Type(inner_ok_ty), MonoArg::Type(aerr)],
                    span,
                )
            {
                recv_exp = Some(rty);
            }
        }
        *recv_exp_out = recv_exp;
        *map_recv_try_ok_out = map_recv_try_ok;
    }
}
