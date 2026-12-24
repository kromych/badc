//! Receiver expected-type inference: entry point, numeric literals, and conversion methods.

use super::*;

impl<'a> BodyChecker<'a> {
    #[inline(never)]
    pub(super) fn infer_method_recv_expected(
        &mut self,
        receiver: &Expr,
        method: &str,
        ty_args: &[GenericArg],
        args: &[Expr],
        expected: Option<TypeId>,
        span: Span,
    ) -> Option<TypeId> {
        let mut map_recv_try_ok: Option<TypeId> = None;
        let mut recv_exp = if is_untyped_num_lit(receiver) || is_untyped_int_expr(receiver) {
            if matches!(
                method,
                "min"
                    | "max"
                    | "clamp"
                    | "wrapping_add"
                    | "wrapping_sub"
                    | "wrapping_mul"
                    | "saturating_add"
                    | "saturating_sub"
                    | "checked_add"
                    | "checked_sub"
            ) {
                expected
                    .filter(|&t| self.sema.types.is_numeric(t))
                    .or_else(|| args.first().and_then(|a| self.quick_infer_expr_ty(a)))
            } else {
                expected.filter(|&t| self.sema.types.is_numeric(t))
            }
        } else {
            None
        };
        if recv_exp.is_none()
            && method == "into_inner"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && !self.sema.types.is_unsized(exp_ty)
            && let ExprKind::MethodCall(__mc) = &receiver.kind
            && let MethodCallExpr {
                receiver: inner_recv,
                ..
            } = __mc.as_ref()
            && let Some(inner_rty_raw) = self.quick_infer_expr_ty(inner_recv)
        {
            let inner_rty = self
                .sema
                .types
                .deref_inner(inner_rty_raw)
                .unwrap_or(inner_rty_raw);
            if let Some((rgid, rmargs)) = self.sema.mono_type_origin.get(&inner_rty).cloned()
                && rmargs.len() == 1
                && matches!(rmargs[0], MonoArg::Type(_))
                && let Some((_, imp, fdecl, _)) = self
                    .sema
                    .find_generic_impl_for_type_template(rgid, "into_inner")
                && let Some(ret_te) = &fdecl.ret
                && let TypeExprKind::Path {
                    segs: rsegs,
                    args: rargs,
                } = &ret_te.kind
                && rsegs.len() == 1
                && rargs.is_empty()
                && imp
                    .block
                    .generics
                    .iter()
                    .any(|gp| matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name: gn, .. } = __tp.as_ref(); gn == &rsegs[0] }))
                && let Ok(cand) = self.sema.instantiate_generic_type_mono(
                    rgid,
                    vec![MonoArg::Type(exp_ty)],
                    receiver.span,
                )
            {
                recv_exp = Some(cand);
            }
        }
        if recv_exp.is_none()
            && method == "map"
            && args.len() == 1
            && ty_args.is_empty()
            && let ExprKind::Path {
                segs: v_segs,
                args: __pa,
            } = &args[0].kind
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
            && let ExprKind::MethodCall(__mc) = &receiver.kind
            && let MethodCallExpr {
                receiver: inner_recv,
                method: inner_m,
                args: inner_args,
                ..
            } = __mc.as_ref()
            && matches!(inner_m.as_str(), "map" | "and_then" | "or_else")
            && let Some(ir_ty) = self.quick_infer_expr_ty(inner_recv)
        {
            let opt_gid = self.sema.core_option_gid();
            let res_gid = self.sema.core_result_gid();
            let ir_origin = self.sema.mono_type_origin.get(&ir_ty).cloned();
            let ir_ok_ty = ir_origin.as_ref().and_then(|(rgid, rmargs)| {
                if Some(*rgid) == opt_gid || Some(*rgid) == res_gid {
                    match rmargs.first() {
                        Some(&MonoArg::Type(t)) => Some(t),
                        _ => None,
                    }
                } else {
                    None
                }
            });
            let v_arg_ty_opt: Option<TypeId> = if let Some((enum_ty, v_idx)) = self
                .sema
                .resolve_enum_variant_path(v_segs, self.mod_id, self.self_ty)
                && let TypeKind::Enum(et) = self.sema.types.get(enum_ty).clone()
                && let Some(var) = et.variants.get(v_idx)
                && var.fields.len() == 1
            {
                Some(var.fields[0].ty)
            } else if let Some((egid, v_idx)) = self
                .sema
                .resolve_generic_enum_variant_path(v_segs, self.mod_id)
            {
                let tpl = self.sema.generic_types[egid.0 as usize].clone();
                let v_f0_te = if let crate::rust::sema::generics::GenericTypeKind::Enum(ed) =
                    &tpl.kind
                    && let Some(vdecl) = ed.variants.get(v_idx)
                    && let StructKind::Tuple(tfs) = &vdecl.kind
                    && tfs.len() == 1
                {
                    Some(tfs[0].ty.clone())
                } else {
                    None
                };
                v_f0_te.and_then(|f0_te| {
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    if let Some(exp) = expected
                        && let Some((eg, em)) = self.sema.mono_type_origin.get(&exp).cloned()
                        && (Some(eg) == opt_gid || Some(eg) == res_gid)
                        && let Some(&MonoArg::Type(exp_ok)) = em.first()
                        && let Some((evg, evm)) = self.sema.mono_type_origin.get(&exp_ok).cloned()
                        && self.unwrap_generic_type_alias(evg)
                            == self.unwrap_generic_type_alias(egid)
                    {
                        for (gp, ma) in tpl.generics.iter().zip(evm.iter()) {
                            if let (GenericParam::Type(__tp), MonoArg::Type(t)) = (gp, ma)
                                && let TypeGenericParam { name, .. } = __tp.as_ref()
                            {
                                inf_t.insert(name.clone(), *t);
                            }
                        }
                    }
                    if let Some(ir_ok) = ir_ok_ty {
                        if inner_m == "or_else" {
                            self.sema.unify_type_expr(
                                &f0_te,
                                ir_ok,
                                &tpl.generics,
                                &mut inf_t,
                                &mut inf_c,
                                tpl.mod_id,
                                None,
                            );
                        }
                        if inner_m == "map"
                            && inner_args.len() == 1
                            && let ExprKind::Closure {
                                params: cparams,
                                body: cbody,
                                ..
                            } = &inner_args[0].kind
                            && cparams.len() == 1
                            && let PatKind::Ident {
                                name: pname,
                                subpat: None,
                                ..
                            } = &cparams[0].pat.kind
                            && let TypeExprKind::Tuple(v_elems) = &f0_te.kind
                            && let ExprKind::Tuple(c_elems) = &cbody.kind
                            && v_elems.len() == c_elems.len()
                        {
                            for (ve, ce) in v_elems.iter().zip(c_elems.iter()) {
                                if super::super::is_var_path(ce, pname) {
                                    self.sema.unify_type_expr(
                                        ve,
                                        ir_ok,
                                        &tpl.generics,
                                        &mut inf_t,
                                        &mut inf_c,
                                        tpl.mod_id,
                                        None,
                                    );
                                }
                            }
                        }
                    }
                    self.try_resolve_under(&f0_te, tpl.mod_id, None, None, &inf_t, &inf_c)
                })
            } else {
                None
            };
            if let (Some(v_arg_ty), Some((rgid, rmargs))) = (v_arg_ty_opt, ir_origin) {
                if Some(rgid) == opt_gid
                    && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                        rgid,
                        vec![MonoArg::Type(v_arg_ty)],
                        receiver.span,
                    )
                {
                    recv_exp = Some(ot);
                } else if Some(rgid) == res_gid
                    && let Some(&MonoArg::Type(err_ty)) = rmargs.get(1)
                    && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                        rgid,
                        vec![MonoArg::Type(v_arg_ty), MonoArg::Type(err_ty)],
                        receiver.span,
                    )
                {
                    recv_exp = Some(rt);
                }
            }
        }
        if recv_exp.is_none()
            && matches!(
                method,
                "filter"
                    | "map"
                    | "for_each"
                    | "any"
                    | "all"
                    | "find"
                    | "find_map"
                    | "flat_map"
                    | "filter_map"
                    | "position"
                    | "rposition"
                    | "min_by_key"
                    | "max_by_key"
                    | "inspect"
            )
            && args.len() == 1
            && let ExprKind::Closure {
                params: cparams,
                body: cbody,
                ..
            } = &args[0].kind
            && cparams.len() == 1
            && cparams[0].ty.is_none()
        {
            let cname = match &cparams[0].pat.kind {
                PatKind::Ident {
                    name, subpat: None, ..
                } => Some(name.as_str()),
                PatKind::Ref { inner, .. } => match &inner.kind {
                    PatKind::Ident {
                        name, subpat: None, ..
                    } => Some(name.as_str()),
                    _ => None,
                },
                _ => None,
            };
            let is_ref_elem_method = matches!(
                method,
                "filter" | "find" | "min_by_key" | "max_by_key" | "inspect"
            );
            if let Some(cname) = cname
                && let Some(raw_ht) = self.scan_expr_for_var_hint(cname, cbody)
                && let ht = if is_ref_elem_method {
                    self.sema.types.deref_inner(raw_ht).unwrap_or(raw_ht)
                } else {
                    raw_ht
                }
                && self.sema.types.is_int(ht)
            {
                if let ExprKind::Range {
                    start: Some(lo),
                    end,
                    inclusive,
                } = &receiver.kind
                    && is_untyped_int_expr(lo)
                    && end.as_deref().is_none_or(is_untyped_int_expr)
                    && let Some(cm) = self.sema.core_mod_id
                    && let Some(&ops_mod) = self.sema.modules[cm].submodules.get("ops")
                    && let rname = match (end.is_some(), *inclusive) {
                        (true, true) => "RangeInclusive",
                        (true, false) => "Range",
                        (false, false) => "RangeFrom",
                        _ => "",
                    }
                    && !rname.is_empty()
                    && let Some(&rgid) = self.sema.modules[ops_mod].generic_types.get(rname)
                    && let Ok(rty) = self.sema.instantiate_generic_type_mono(
                        rgid,
                        vec![MonoArg::Type(ht)],
                        receiver.span,
                    )
                {
                    recv_exp = Some(rty);
                } else if let ExprKind::MethodCall(__mc) = &receiver.kind
                    && let MethodCallExpr {
                        receiver: arr_expr,
                        method: inner_m,
                        ty_args: inner_ta,
                        args: inner_args,
                        ..
                    } = __mc.as_ref()
                    && inner_m == "into_iter"
                    && inner_ta.is_empty()
                    && inner_args.is_empty()
                    && let ExprKind::Array(es) = &arr_expr.kind
                    && !es.is_empty()
                    && es.iter().all(is_untyped_int_expr)
                    && let Some(cm) = self.sema.core_mod_id
                    && let Some(&arr_mod) = self.sema.modules[cm].submodules.get("array")
                    && let Some(&igid) = self.sema.modules[arr_mod].generic_types.get("IntoIter")
                    && let Ok(ity) = self.sema.instantiate_generic_type_mono(
                        igid,
                        vec![MonoArg::Type(ht), MonoArg::Const(es.len() as i128)],
                        receiver.span,
                    )
                {
                    recv_exp = Some(ity);
                }
            }
        }
        if recv_exp.is_none()
            && method == "map_err"
            && (matches!(
                &receiver.kind,
                ExprKind::MethodCall(__mc)
                    if { let MethodCallExpr { method: rm, args: rargs, ty_args: rta, .. } = __mc.as_ref(); matches!(rm.as_str(), "parse" | "try_into")
                        && rargs.is_empty()
                        && rta.is_empty() })
                || matches!(
                    &receiver.kind,
                    ExprKind::Call { callee, .. }
                        if matches!(
                            &callee.kind,
                            ExprKind::Path { segs, args: __pa }
                                if segs.len() >= 2
                                    && __pa.parent_ty_args().is_empty()
                                    && __pa.ty_args().is_empty()
                                    && self.sema.resolve_trait_path(&segs[..segs.len() - 1], self.mod_id).is_some()
                        )
                ))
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
                .or(self.try_ok_hint);
            if let Some(ok_t) = ok_ty {
                self.try_ok_hint = Some(ok_t);
            }
        }
        if recv_exp.is_none()
            && let Some(ctor_gid) = self.extract_unannotated_ctor_gid(receiver)
            && let Some(unique_ty) =
                self.find_unique_concrete_trait_target_for_method(ctor_gid, method, None)
        {
            recv_exp = Some(unique_ty);
        }
        if recv_exp.is_none()
            && matches!(method, "copied" | "cloned")
            && args.is_empty()
            && ty_args.is_empty()
            && matches!(
                &receiver.kind,
                ExprKind::MethodCall(__mc)
                    if { let MethodCallExpr { method: rm, args: rargs, ty_args: rta, .. } = __mc.as_ref(); matches!(rm.as_str(), "first_chunk" | "last_chunk")
                        && rargs.is_empty()
                        && rta.is_empty() })
            && let Some(opt_gid) = self.sema.core_option_gid()
        {
            let elem_ty = self.try_ok_hint.or_else(|| {
                expected.and_then(|exp_ty| match self.sema.types.get(exp_ty) {
                    TypeKind::Enum(et) => et
                        .variants
                        .iter()
                        .find(|v| v.name == "Some" && v.fields.len() == 1)
                        .map(|v| v.fields[0].ty),
                    _ => None,
                })
            });
            if let Some(et) = elem_ty
                && let ref_et = self.sema.types.intern_ref(false, et)
                && let Ok(opt_ref_ty) = self.sema.instantiate_generic_type_mono(
                    opt_gid,
                    vec![MonoArg::Type(ref_et)],
                    span,
                )
            {
                recv_exp = Some(opt_ref_ty);
            }
        }
        if recv_exp.is_none()
            && method == "into_iter"
            && args.is_empty()
            && ty_args.is_empty()
            && is_bare_none_path(receiver)
            && let Some(opt_gid) = self.sema.core_option_gid()
        {
            let item_ty_opt = expected
                .and_then(|exp_ty| {
                    let it_tid = self.sema.core_trait_id("iter", "Iterator")?;
                    self.sema.resolve_assoc_type(exp_ty, Some(it_tid), "Item")
                })
                .or(self.rpit_iter_item);
            if let Some(item_ty) = item_ty_opt
                && let Ok(opt_ty) = self.sema.instantiate_generic_type_mono(
                    opt_gid,
                    vec![MonoArg::Type(item_ty)],
                    span,
                )
            {
                recv_exp = Some(opt_ty);
            }
        }
        if recv_exp.is_none()
            && (!args.is_empty() || expected.is_some())
            && let ExprKind::StructLit(__sl) = &receiver.kind
            && let StructLitExpr {
                path,
                ty_args: sty_args,
                fields,
                ..
            } = __sl.as_ref()
            && sty_args.is_empty()
            && let Some(raw_gid) = self.sema.resolve_generic_type_path(path, self.mod_id)
        {
            let sgid = self.unwrap_generic_type_alias(raw_gid);
            let tpl = self.sema.generic_types[sgid.0 as usize].clone();
            if let GenericTypeKind::Struct(sd) = &tpl.kind
                && let StructKind::Named(sfields) = &sd.kind
            {
                let mut inf_t: BTreeMap<String, TypeId> = BTreeMap::new();
                let mut inf_c: BTreeMap<String, (i128, TypeId)> = BTreeMap::new();
                for (fname, fexpr) in fields {
                    if let Some(sf) = sfields.iter().find(|f| f.name == *fname)
                        && let Some(fty) = self.quick_infer_expr_ty(fexpr)
                    {
                        self.sema.unify_type_expr(
                            &sf.ty,
                            fty,
                            &tpl.generics,
                            &mut inf_t,
                            &mut inf_c,
                            tpl.mod_id,
                            None,
                        );
                    }
                }
                let missing_gp = tpl.generics.iter().any(|gp| match gp {
                    GenericParam::Type(__tp) => {
                        let TypeGenericParam { name, .. } = __tp.as_ref();
                        !inf_t.contains_key(name)
                    }
                    GenericParam::Const(__cp) => {
                        let ConstGenericParam { name, .. } = __cp.as_ref();
                        !inf_c.contains_key(name)
                    }
                });
                if missing_gp {
                    let arg_tys: Vec<Option<TypeId>> =
                        args.iter().map(|a| self.quick_infer_expr_ty(a)).collect();
                    let gim_len = self.sema.generic_impls.len();
                    for gi_idx in 0..gim_len {
                        let (gi_mod, gi_gens, gi_target, gi_fdecl) = {
                            let gi = &self.sema.generic_impls[gi_idx];
                            let TypeExprKind::Path { segs, .. } = &gi.block.target.kind else {
                                continue;
                            };
                            if !self
                                .sema
                                .resolve_generic_type_path(segs, gi.mod_id)
                                .is_some_and(|g| self.unwrap_generic_type_alias(g) == sgid)
                            {
                                continue;
                            }
                            let Some(fd) = gi.block.items.iter().find_map(|it| match &it.kind {
                                ItemKind::Fn(f) if f.name == method => Some(f.clone()),
                                _ => None,
                            }) else {
                                continue;
                            };
                            (
                                gi.mod_id,
                                gi.block.generics.clone(),
                                gi.block.target.clone(),
                                fd,
                            )
                        };
                        let param_tes: Vec<&TypeExpr> = gi_fdecl
                            .params
                            .iter()
                            .skip(1)
                            .filter_map(|p| match p {
                                FnParam::Typed { ty, .. } => Some(ty),
                                _ => None,
                            })
                            .collect();
                        if param_tes.len() != arg_tys.len() {
                            continue;
                        }
                        let mut imp_t: BTreeMap<String, TypeId> = BTreeMap::new();
                        let mut imp_c: BTreeMap<String, (i128, TypeId)> = BTreeMap::new();
                        if let TypeExprKind::Path { args: targs, .. } = &gi_target.kind {
                            for (ga, gp) in targs.iter().zip(tpl.generics.iter()) {
                                if let (GenericArg::Type(ate), GenericParam::Type(__tp)) = (ga, gp)
                                    && let TypeGenericParam { name, .. } = __tp.as_ref()
                                    && let Some(&known_t) = inf_t.get(name)
                                {
                                    self.sema.unify_type_expr(
                                        ate, known_t, &gi_gens, &mut imp_t, &mut imp_c, gi_mod,
                                        None,
                                    );
                                }
                            }
                        }
                        for (pte, at_opt) in param_tes.iter().zip(arg_tys.iter()) {
                            if let Some(at) = *at_opt {
                                self.sema.unify_type_expr(
                                    pte, at, &gi_gens, &mut imp_t, &mut imp_c, gi_mod, None,
                                );
                            }
                        }
                        if let Some(exp_ty) = expected
                            && let Some(ref ret_te) = gi_fdecl.ret
                        {
                            let ret_replaced =
                                super::super::ast_util::replace_self_type_expr(ret_te, &gi_target);
                            self.sema.unify_type_expr(
                                &ret_replaced,
                                exp_ty,
                                &gi_gens,
                                &mut imp_t,
                                &mut imp_c,
                                gi_mod,
                                None,
                            );
                        }
                        if let Some(resolved_recv) =
                            self.try_resolve_under(&gi_target, gi_mod, None, None, &imp_t, &imp_c)
                        {
                            recv_exp = Some(resolved_recv);
                            break;
                        }
                    }
                }
            }
        }
        if recv_exp.is_none()
            && method == "into"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
        {
            if is_bare_none_path(receiver)
                && self
                    .sema
                    .mono_type_origin
                    .get(&exp_ty)
                    .is_some_and(|(og, _)| Some(*og) == self.sema.core_option_gid())
            {
                recv_exp = Some(exp_ty);
            } else if let Some((pgid, _)) = self.sema.mono_type_origin.get(&exp_ty)
                && self.sema.generic_types[pgid.0 as usize].name == "Poll"
                && let TypeKind::Enum(et) = self.sema.types.get(exp_ty).clone()
                && let Some(rv) = et
                    .variants
                    .iter()
                    .find(|v| v.name == "Ready" && v.fields.len() == 1)
                && (super::super::ast_util::expr_needs_inference_hint(receiver)
                    || (matches!(
                        receiver.kind,
                        ExprKind::Match { .. } | ExprKind::If { .. } | ExprKind::IfLet(_)
                    ) && !super::super::ast_util::expr_mentions_ident(receiver, "Pending")
                        && !super::super::ast_util::expr_mentions_ident(receiver, "Ready"))
                    || matches!(
                        &receiver.kind,
                        ExprKind::Call { callee, args: cargs }
                            if cargs.len() == 1 && matches!(
                                &callee.kind,
                                ExprKind::Path { segs, args: __pa }
                                    if __pa.parent_ty_args().is_empty()
                                        && __pa.ty_args().is_empty()
                                        && segs.last().is_some_and(|s| matches!(s.as_str(), "Ok" | "Err" | "Some"))
                            )
                    ))
            {
                recv_exp = Some(rv.fields[0].ty);
            } else if matches!(
                self.sema.types.get(exp_ty),
                TypeKind::Enum(et) if et.name == "SocketAddr"
            ) && let ExprKind::Tuple(ts) = &receiver.kind
                && ts.len() == 2
                && let ExprKind::Array(es) = &ts[0].kind
                && es.iter().all(is_untyped_int_expr)
                && (is_untyped_int_expr(&ts[1]) || self.quick_infer_expr_ty(&ts[1]) == Some(TY_U16))
            {
                if es.len() == 4 {
                    let arr = self.sema.types.intern_array(TY_U8, 4);
                    recv_exp = Some(self.sema.types.intern_tuple(vec![arr, TY_U16]));
                } else if es.len() == 8 {
                    let arr = self.sema.types.intern_array(TY_U16, 8);
                    recv_exp = Some(self.sema.types.intern_tuple(vec![arr, TY_U16]));
                }
            } else if let Some(bin) = self
                .sema
                .box_inner_ty(exp_ty)
                .or_else(|| self.sema.rc_inner_ty(exp_ty))
                && !self.sema.types.is_unsized(bin)
                && (expr_needs_inference_hint(receiver)
                    || self.expr_has_unbound_generic_ret(receiver))
            {
                recv_exp = Some(bin);
            } else if let Some(elem) = self.sema.vec_elem_ty(exp_ty).or_else(|| {
                let bin = self
                    .sema
                    .box_inner_ty(exp_ty)
                    .or_else(|| self.sema.rc_inner_ty(exp_ty))?;
                match *self.sema.types.get(bin) {
                    TypeKind::Slice(e) => Some(e),
                    _ => None,
                }
            }) && !self.sema.types.is_unsized(elem)
                && let ExprKind::MethodCall(__mc) = &receiver.kind
                && let MethodCallExpr {
                    receiver: arr_recv,
                    method: rm,
                    args: rargs,
                    ..
                } = __mc.as_ref()
                && rm == "map"
                && rargs.len() == 1
            {
                let arr_len = match &arr_recv.kind {
                    ExprKind::Array(es) => Some(es.len() as u64),
                    ExprKind::ArrayRepeat { count, .. } => self
                        .sema
                        .eval_const_expr(count, Some(TY_USIZE), self.mod_id, self.self_ty)
                        .ok()
                        .and_then(|(cv, _)| cv.as_i128())
                        .filter(|&n| n >= 0)
                        .map(|n| n as u64),
                    _ => None,
                };
                if let Some(n) = arr_len {
                    recv_exp = Some(self.sema.types.intern_array(elem, n));
                }
            }
        }
        if recv_exp.is_none()
            && method == "to_socket_addrs"
            && args.is_empty()
            && ty_args.is_empty()
            && let ExprKind::Tuple(es) = &receiver.kind
            && es.len() == 2
            && is_untyped_int_expr(&es[1])
            && let Some(t0) = self.quick_infer_expr_ty(&es[0])
        {
            recv_exp = Some(self.sema.types.intern_tuple(vec![t0, TY_U16]));
        }
        if recv_exp.is_none()
            && matches!(method, "as_deref" | "as_deref_mut")
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let Some((rgid, rmargs)) = self.sema.mono_type_origin.get(&exp_ty).cloned()
            && Some(rgid) == self.sema.core_result_gid()
            && rmargs.len() == 2
            && let MonoArg::Type(e_ty) = rmargs[1]
            && let ExprKind::Call {
                callee: rc,
                args: ra,
            } = &receiver.kind
            && ra.len() == 1
            && let ExprKind::Path {
                segs: rsegs,
                args: __pa,
            } = &rc.kind
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
            && rsegs.last().map(String::as_str) == Some("Ok")
            && let Some(v_ty) = self.quick_infer_expr_ty(&ra[0])
            && let err_inner = self.sema.types.deref_inner(e_ty).unwrap_or(e_ty)
            && let Ok(res_ty) = self.sema.instantiate_generic_type_mono(
                rgid,
                vec![MonoArg::Type(v_ty), MonoArg::Type(err_inner)],
                receiver.span,
            )
        {
            recv_exp = Some(res_ty);
        }
        let into_recv_base = match &receiver.kind {
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr {
                    receiver: inner_r,
                    method: rm,
                    args: rargs,
                    ty_args: rta,
                    ..
                } = __mc.as_ref()
                    && rta.is_empty()
                    && ((rm == "unwrap" && rargs.is_empty())
                        || (rm == "expect" && rargs.len() == 1)) =>
            {
                inner_r.as_ref()
            }
            _ => receiver,
        };
        let into_recv_info: Option<(GenericTypeId, Option<(usize, &Expr)>)> =
            match &into_recv_base.kind {
                ExprKind::Call {
                    callee,
                    args: cargs,
                } => match &callee.kind {
                    ExprKind::Path { segs, args: __pa }
                        if __pa.parent_ty_args().is_empty() && __pa.ty_args().is_empty() =>
                    {
                        if segs.len() >= 2
                            && (self.expr_has_unbound_generic_ret(into_recv_base)
                                || expr_needs_inference_hint(into_recv_base))
                            && let Some(raw_gid) = self
                                .sema
                                .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                        {
                            Some((self.unwrap_generic_type_alias(raw_gid), None))
                        } else if let Some((egid, vidx)) = self
                            .sema
                            .resolve_generic_enum_variant_path(segs, self.mod_id)
                        {
                            Some((
                                self.unwrap_generic_type_alias(egid),
                                (cargs.len() == 1).then_some((vidx, &cargs[0])),
                            ))
                        } else {
                            self.sema
                                .resolve_generic_type_path(segs, self.mod_id)
                                .map(|raw_gid| (self.unwrap_generic_type_alias(raw_gid), None))
                        }
                    }
                    _ => None,
                },
                ExprKind::Path { segs, args: __pa }
                    if segs.len() >= 2 && __pa.parent_ty_args().is_empty() =>
                {
                    self.sema
                        .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                        .map(|g| (self.unwrap_generic_type_alias(g), None))
                }
                ExprKind::MethodCall(__mc)
                    if let MethodCallExpr {
                        receiver: cast_recv,
                        method: rm,
                        args: rargs,
                        ty_args: rta,
                        ..
                    } = __mc.as_ref()
                        && rm == "cast"
                        && rargs.is_empty()
                        && rta.is_empty() =>
                {
                    self.quick_infer_expr_ty(cast_recv)
                        .map(|rt| self.sema.types.deref_inner(rt).unwrap_or(rt))
                        .and_then(|rt| self.sema.mono_type_origin.get(&rt).map(|(g, _)| *g))
                        .map(|cgid| (self.unwrap_generic_type_alias(cgid), None))
                }
                ExprKind::MethodCall(__mc)
                    if let MethodCallExpr {
                        method: rm,
                        args: rargs,
                        ty_args: rta,
                        ..
                    } = __mc.as_ref()
                        && rm == "to_vec"
                        && rargs.is_empty()
                        && rta.is_empty() =>
                {
                    self.sema.core_vec_gid().map(|g| (g, None))
                }
                ExprKind::Block { block, .. }
                    if block.tail.as_deref().is_some_and(|t| {
                        super::super::is_var_path(t, "$vec_lit")
                            || super::super::is_var_path(t, "$vec_buf")
                            || super::super::is_var_path(t, "$v")
                    }) =>
                {
                    self.sema.core_vec_gid().map(|g| (g, None))
                }
                ExprKind::StructLit(__sl)
                    if let StructLitExpr {
                        path, ty_args: sta, ..
                    } = __sl.as_ref()
                        && sta.is_empty() =>
                {
                    self.sema
                        .resolve_generic_enum_variant_path(path, self.mod_id)
                        .map(|(egid, _)| (self.unwrap_generic_type_alias(egid), None))
                        .or_else(|| {
                            self.sema
                                .resolve_generic_type_path(path, self.mod_id)
                                .map(|g| (self.unwrap_generic_type_alias(g), None))
                        })
                }
                _ => None,
            };
        if recv_exp.is_none()
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let ExprKind::Path { segs, args: __pa } = &receiver.kind
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
            && let Some((raw_egid, _)) = self
                .sema
                .resolve_generic_enum_variant_path(segs, self.mod_id)
            && let eff_egid = self.unwrap_generic_type_alias(raw_egid)
            && let Some(cands) = self.sema.inherent_methods_by_name.get(method)
        {
            let mut uniq: Option<TypeId> = None;
            let mut multi = false;
            for &(owner_ty, fid) in cands {
                let sig = &self.sema.fn_sigs[fid.0 as usize];
                if sig.self_param.is_some()
                    && sig.params.len() == 1
                    && sig.ret == exp_ty
                    && self
                        .sema
                        .mono_type_origin
                        .get(&owner_ty)
                        .is_some_and(|(og, _)| self.unwrap_generic_type_alias(*og) == eff_egid)
                {
                    if uniq.is_some_and(|u| u != owner_ty) {
                        multi = true;
                        break;
                    }
                    uniq = Some(owner_ty);
                }
            }
            if !multi && let Some(owner_ty) = uniq {
                recv_exp = Some(owner_ty);
            }
        }
        if recv_exp.is_none()
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let ExprKind::Path { segs, args: __pa } = &receiver.kind
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
            && let Some((raw_egid, _)) = self
                .sema
                .resolve_generic_enum_variant_path(segs, self.mod_id)
        {
            let eff_egid = self.unwrap_generic_type_alias(raw_egid);
            let self_gp = vec![GenericParam::Type(Box::new(TypeGenericParam {
                name: String::from("Self"),
                bounds: Vec::new(),
                trait_bounds: Vec::new(),
                trait_bound_args: Vec::new(),
                assoc_bounds: Vec::new(),
                fn_bound: None,
                default: None,
                span,
            }))];
            let mut uniq: Option<TypeId> = None;
            let mut multi = false;
            let in_scope = self.traits_in_scope_for_method(method);
            for tid in in_scope {
                let tr_mod = self.sema.traits[tid.0 as usize].mod_id;
                let ret_te_opt =
                    self.sema.traits[tid.0 as usize]
                        .decl
                        .items
                        .iter()
                        .find_map(|it| match it {
                            TraitItem::Fn(fd)
                                if fd.name == method
                                    && fd.generics.is_empty()
                                    && fd.params.len() == 1
                                    && matches!(
                                        fd.params.first(),
                                        Some(FnParam::SelfParam { .. })
                                    ) =>
                            {
                                fd.ret.clone()
                            }
                            _ => None,
                        });
                let Some(ret_te) = ret_te_opt else {
                    continue;
                };
                if !super::super::ast_util::type_expr_mentions_ident(&ret_te, "Self") {
                    continue;
                }
                let (u_mod, exp_ret) = self.expand_type_alias_for_unify(tr_mod, ret_te);
                let mut inf_t = BTreeMap::new();
                let mut inf_c = BTreeMap::new();
                self.sema.unify_type_expr(
                    &exp_ret, exp_ty, &self_gp, &mut inf_t, &mut inf_c, u_mod, None,
                );
                if let Some(&cand_self) = inf_t.get("Self")
                    && self
                        .sema
                        .mono_type_origin
                        .get(&cand_self)
                        .is_some_and(|(og, _)| self.unwrap_generic_type_alias(*og) == eff_egid)
                {
                    if uniq.is_some_and(|u| u != cand_self) {
                        multi = true;
                        break;
                    }
                    uniq = Some(cand_self);
                }
            }
            if !multi && let Some(owner_ty) = uniq {
                recv_exp = Some(owner_ty);
            }
        }
        if recv_exp.is_none()
            && method == "into"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let Some((recv_gid, variant_arg)) = into_recv_info
            && let Some(from_tid) = self.sema.core_trait_id("convert", "From")
        {
            let variant_arg_ty =
                variant_arg.and_then(|(vidx, a)| self.quick_infer_expr_ty(a).map(|t| (vidx, t)));
            self.sema.sync_trait_impl_index();
            let from_impls = self
                .sema
                .trait_impls_by_trait
                .get(&from_tid)
                .cloned()
                .unwrap_or_default();
            for imp_idx in from_impls {
                let imp_mod = self.sema.trait_impls[imp_idx].mod_id;
                let block = alloc::rc::Rc::clone(&self.sema.trait_impls[imp_idx].block);
                let Some(GenericArg::Type(from_te)) = block
                    .trait_path
                    .as_ref()
                    .and_then(|(_, targs)| targs.first())
                else {
                    continue;
                };
                if let Some(subst) =
                    self.sema
                        .match_impl_target(&block.generics, &block.target, exp_ty, imp_mod)
                {
                    self.sema.push_subst(subst);
                    let resolved = self.sema.resolve_type(from_te, imp_mod, Some(exp_ty));
                    self.sema.pop_subst();
                    if let Ok(from_ty) = resolved
                        && self
                            .sema
                            .mono_type_origin
                            .get(&from_ty)
                            .is_some_and(|(og, _)| *og == recv_gid)
                    {
                        let variant_ok = match variant_arg_ty {
                            Some((vidx, aty)) => match self.sema.types.get(from_ty) {
                                TypeKind::Enum(et) => et
                                    .variants
                                    .get(vidx)
                                    .and_then(|v| v.fields.first())
                                    .is_none_or(|f| f.ty == aty),
                                _ => true,
                            },
                            None => true,
                        };
                        if variant_ok {
                            recv_exp = Some(from_ty);
                            break;
                        }
                    }
                }
            }
        }
        if recv_exp.is_none()
            && method == "into"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let ExprKind::Tuple(es) = &receiver.kind
            && !es.is_empty()
            && es
                .iter()
                .any(|e| is_untyped_int_expr(e) || super::super::ast_util::is_untyped_float_expr(e))
            && let Some(from_tid) = self.sema.core_trait_id("convert", "From")
        {
            // Infer tuple element types for `(v, 0.0).into()` from unique `impl From<(T, f32)> for Target`.
            self.sema.sync_trait_impl_index();
            let cands = self.sema.collect_trait_impl_candidates(from_tid, exp_ty);
            let mut matched: Option<TypeId> = None;
            let mut multi = false;
            for imp_idx in cands {
                let imp_mod = self.sema.trait_impls[imp_idx].mod_id;
                let block = alloc::rc::Rc::clone(&self.sema.trait_impls[imp_idx].block);
                let Some(GenericArg::Type(from_te)) = block
                    .trait_path
                    .as_ref()
                    .and_then(|(_, targs)| targs.first())
                else {
                    continue;
                };
                if let Some(subst) =
                    self.sema
                        .match_impl_target(&block.generics, &block.target, exp_ty, imp_mod)
                {
                    self.sema.push_subst(subst);
                    let resolved = self.sema.resolve_type(from_te, imp_mod, Some(exp_ty));
                    self.sema.pop_subst();
                    if let Ok(from_ty) = resolved
                        && let TypeKind::Tuple(tt) = self.sema.types.get(from_ty).clone()
                        && tt.elems.len() == es.len()
                    {
                        let mut compat = true;
                        for (e, &et) in es.iter().zip(tt.elems.iter()) {
                            if is_untyped_int_expr(e) {
                                if !self.sema.types.is_int(et) {
                                    compat = false;
                                    break;
                                }
                            } else if super::super::ast_util::is_untyped_float_expr(e) {
                                if !self.sema.types.is_float(et) {
                                    compat = false;
                                    break;
                                }
                            } else if let Some(qt) = self.quick_infer_expr_ty(e)
                                && qt != et
                            {
                                compat = false;
                                break;
                            }
                        }
                        if compat {
                            if matched.is_some_and(|m| m != from_ty) {
                                multi = true;
                                break;
                            }
                            matched = Some(from_ty);
                        }
                    }
                }
            }
            if !multi && matched.is_some() {
                recv_exp = matched;
            }
        }
        if recv_exp.is_none()
            && method == "into"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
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
            && let Some(from_tid) = self.sema.core_trait_id("convert", "From")
            && let Some(res_gid) = self.sema.core_result_gid()
        {
            self.sema.sync_trait_impl_index();
            let mut matched_res: Option<TypeId> = None;
            let mut multi = false;
            let imp_idxs = self
                .sema
                .trait_impls_by_trait
                .get(&from_tid)
                .cloned()
                .unwrap_or_default();
            for idx in imp_idxs {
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
                    && rt != exp_ty
                {
                    continue;
                }
                let subst_opt = if imp_resolved == Some(exp_ty) {
                    Some(SubstEnv::default())
                } else {
                    self.sema
                        .match_impl_target(&imp_gens, &imp_target, exp_ty, imp_mod)
                        .or_else(|| {
                            let GenericArg::Type(src_te) = imp_targs.first()? else {
                                return None;
                            };
                            let TypeExprKind::Path {
                                segs: ssegs,
                                args: sargs,
                            } = &src_te.kind
                            else {
                                return None;
                            };
                            if sargs.len() != 2
                                || self
                                    .sema
                                    .resolve_generic_type_path(ssegs, imp_mod)
                                    .map(|g| self.unwrap_generic_type_alias(g))
                                    != Some(res_gid)
                            {
                                return None;
                            }
                            let GenericArg::Type(err_te) = &sargs[1] else {
                                return None;
                            };
                            let mut inf_t = BTreeMap::new();
                            let mut inf_c = BTreeMap::new();
                            self.sema.unify_type_expr(
                                &imp_target,
                                exp_ty,
                                &imp_gens,
                                &mut inf_t,
                                &mut inf_c,
                                imp_mod,
                                None,
                            );
                            self.sema.unify_type_expr(
                                err_te,
                                err_ty,
                                &imp_gens,
                                &mut inf_t,
                                &mut inf_c,
                                imp_mod,
                                Some(exp_ty),
                            );
                            let resolved_t = self.try_resolve_under(
                                &imp_target,
                                imp_mod,
                                None,
                                None,
                                &inf_t,
                                &inf_c,
                            )?;
                            if resolved_t != exp_ty {
                                return None;
                            }
                            Some(SubstEnv {
                                types: inf_t,
                                consts: inf_c,
                                ..SubstEnv::default()
                            })
                        })
                };
                let Some(mut subst) = subst_opt else {
                    continue;
                };
                if let Some(GenericArg::Type(src_te)) = imp_targs.first() {
                    self.sema.push_subst(subst.clone());
                    let mut src_res = self.sema.resolve_type(src_te, imp_mod, Some(exp_ty)).ok();
                    self.sema.pop_subst();
                    if src_res.is_none()
                        && let TypeExprKind::Path {
                            segs: ssegs,
                            args: sargs,
                        } = &src_te.kind
                        && sargs.len() == 2
                        && let GenericArg::Type(err_te) = &sargs[1]
                        && self
                            .sema
                            .resolve_generic_type_path(ssegs, imp_mod)
                            .map(|g| self.unwrap_generic_type_alias(g))
                            == Some(res_gid)
                    {
                        let mut inf_t = subst.types.clone();
                        let mut inf_c = subst.consts.clone();
                        self.sema.unify_type_expr(
                            err_te,
                            err_ty,
                            &imp_gens,
                            &mut inf_t,
                            &mut inf_c,
                            imp_mod,
                            Some(exp_ty),
                        );
                        subst.types = inf_t;
                        subst.consts = inf_c;
                        self.sema.push_subst(subst);
                        src_res = self.sema.resolve_type(src_te, imp_mod, Some(exp_ty)).ok();
                        self.sema.pop_subst();
                    }
                    if let Some(src_ty) = src_res
                        && self
                            .sema
                            .mono_type_origin
                            .get(&src_ty)
                            .is_some_and(|(og, margs)| {
                                *og == res_gid
                                    && margs.len() == 2
                                    && matches!(margs[1], MonoArg::Type(et) if et == err_ty)
                            })
                    {
                        if matched_res.is_some_and(|p| p != src_ty) {
                            multi = true;
                            break;
                        }
                        matched_res = Some(src_ty);
                    }
                }
            }
            if !multi && let Some(src_ty) = matched_res {
                recv_exp = Some(src_ty);
            }
        }
        if recv_exp.is_none()
            && method == "into"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && is_bare_none_path(receiver)
            && let Some(opt_gid) = self.sema.core_option_gid()
            && let Some(from_tid) = self.sema.core_trait_id("convert", "From")
        {
            self.sema.sync_trait_impl_index();
            let cands = self.sema.collect_trait_impl_candidates(from_tid, exp_ty);
            let mut matched_opt: Option<TypeId> = None;
            let mut multi = false;
            for imp_idx in cands {
                let imp_mod = self.sema.trait_impls[imp_idx].mod_id;
                let block = alloc::rc::Rc::clone(&self.sema.trait_impls[imp_idx].block);
                let Some(GenericArg::Type(src_te)) = block
                    .trait_path
                    .as_ref()
                    .and_then(|(_, targs)| targs.first())
                else {
                    continue;
                };
                if let Some(subst) =
                    self.sema
                        .match_impl_target(&block.generics, &block.target, exp_ty, imp_mod)
                {
                    self.sema.push_subst(subst);
                    let src_res = self.sema.resolve_type(src_te, imp_mod, Some(exp_ty)).ok();
                    self.sema.pop_subst();
                    if let Some(src_ty) = src_res
                        && self
                            .sema
                            .mono_type_origin
                            .get(&src_ty)
                            .is_some_and(|(og, _)| *og == opt_gid)
                    {
                        if matched_opt.is_some_and(|p| p != src_ty) {
                            multi = true;
                            break;
                        }
                        matched_opt = Some(src_ty);
                    }
                }
            }
            if !multi && let Some(src_ty) = matched_opt {
                recv_exp = Some(src_ty);
            }
        }
        if recv_exp.is_none()
            && method != "into"
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && is_bare_none_path(receiver)
            && let Some(opt_gid) = self.sema.core_option_gid()
            && let Some((_, emargs)) = self.sema.mono_type_origin.get(&exp_ty)
            && emargs.len() == 1
            && let MonoArg::Type(inner_opt) = emargs[0]
            && self
                .sema
                .mono_type_origin
                .get(&inner_opt)
                .is_some_and(|(og, _)| *og == opt_gid)
        {
            recv_exp = Some(inner_opt);
        }
        if recv_exp.is_none()
            && method == "into"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let ExprKind::Array(es) = &receiver.kind
            && let Some((egid, emargs)) = self.sema.mono_type_origin.get(&exp_ty).cloned()
        {
            let gname = self.sema.generic_types[egid.0 as usize].name.as_str();
            if !es.is_empty()
                && matches!(gname, "HashMap" | "BTreeMap")
                && emargs.len() >= 2
                && let (MonoArg::Type(kty), MonoArg::Type(vty)) = (&emargs[0], &emargs[1])
                && !self.sema.types.is_unsized(*kty)
                && !self.sema.types.is_unsized(*vty)
            {
                let pair_ty = self.sema.types.intern_tuple(vec![*kty, *vty]);
                recv_exp = Some(self.sema.types.intern_array(pair_ty, es.len() as u64));
            } else if matches!(gname, "Vec" | "VecDeque" | "BTreeSet" | "HashSet")
                && let Some(MonoArg::Type(ety)) = emargs.first()
                && !self.sema.types.is_unsized(*ety)
            {
                recv_exp = Some(self.sema.types.intern_array(*ety, es.len() as u64));
            } else if matches!(gname, "Box" | "Arc" | "Rc")
                && let Some(MonoArg::Type(inner)) = emargs.first()
                && let TypeKind::Slice(ety) = self.sema.types.get(*inner).clone()
                && !self.sema.types.is_unsized(ety)
            {
                recv_exp = Some(self.sema.types.intern_array(ety, es.len() as u64));
            }
        }
        if recv_exp.is_none()
            && matches!(method, "get" | "get_mut")
            && args.len() == 1
            && ty_args.is_empty()
            && let ExprKind::Array(es) = &receiver.kind
            && !es.is_empty()
            && es.iter().any(is_untyped_int_expr)
            && let Some(elem_ty) = expected
                .and_then(|exp_ty| match self.sema.types.get(exp_ty) {
                    TypeKind::Enum(et) => et
                        .variants
                        .iter()
                        .find(|v| v.name == "Some" && v.fields.len() == 1)
                        .and_then(|v| self.sema.types.deref_inner(v.fields[0].ty)),
                    _ => None,
                })
                .or_else(|| {
                    self.try_ok_hint
                        .and_then(|t| self.sema.types.deref_inner(t))
                })
            && self.sema.types.is_numeric(elem_ty)
        {
            recv_exp = Some(self.sema.types.intern_array(elem_ty, es.len() as u64));
        }
        if recv_exp.is_none()
            && method == "into"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let ExprKind::MethodCall(__mc) = &receiver.kind
            && let MethodCallExpr {
                receiver: arr_e,
                method: rm,
                args: rargs,
                ty_args: rta,
                ..
            } = __mc.as_ref()
            && matches!(rm.as_str(), "as_slice" | "as_mut_slice")
            && rargs.is_empty()
            && rta.is_empty()
            && matches!(&arr_e.kind, ExprKind::Array(es) if es.is_empty())
            && let Some(from_tid) = self.sema.core_trait_id("convert", "From")
        {
            // `[].as_slice().into()` -> find unique `impl From<&[T]> for exp_ty`.
            self.sema.sync_trait_impl_index();
            let cands = self.sema.collect_trait_impl_candidates(from_tid, exp_ty);
            let mut matched: Option<TypeId> = None;
            let mut multi = false;
            for imp_idx in cands {
                let imp_mod = self.sema.trait_impls[imp_idx].mod_id;
                let block = alloc::rc::Rc::clone(&self.sema.trait_impls[imp_idx].block);
                let Some(GenericArg::Type(from_te)) = block
                    .trait_path
                    .as_ref()
                    .and_then(|(_, targs)| targs.first())
                else {
                    continue;
                };
                if let Some(subst) =
                    self.sema
                        .match_impl_target(&block.generics, &block.target, exp_ty, imp_mod)
                {
                    self.sema.push_subst(subst);
                    let resolved = self.sema.resolve_type(from_te, imp_mod, Some(exp_ty));
                    self.sema.pop_subst();
                    if let Ok(from_ty) = resolved
                        && let TypeKind::Ref { inner, .. } = self.sema.types.get(from_ty).clone()
                        && matches!(self.sema.types.get(inner), TypeKind::Slice(_))
                    {
                        if matched.is_some_and(|m| m != from_ty) {
                            multi = true;
                            break;
                        }
                        matched = Some(from_ty);
                    }
                }
            }
            if !multi && matched.is_some() {
                recv_exp = matched;
            }
        }
        if recv_exp.is_none()
            && matches!(method, "as_slice" | "as_mut_slice")
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let Some(inner) = self.sema.types.deref_inner(exp_ty)
            && let TypeKind::Slice(elem) = self.sema.types.get(inner).clone()
            && !self.sema.types.is_unsized(elem)
        {
            match &receiver.kind {
                ExprKind::Array(es) if es.is_empty() || es.iter().all(is_untyped_int_expr) => {
                    recv_exp = Some(self.sema.types.intern_array(elem, es.len() as u64));
                }
                ExprKind::ArrayRepeat { value, count } if is_untyped_int_expr(value) => {
                    if let Ok((cv, _)) =
                        self.sema
                            .eval_const_expr(count, Some(TY_USIZE), self.mod_id, self.self_ty)
                        && let Some(n) = cv.as_i128().filter(|&n| n >= 0)
                    {
                        recv_exp = Some(self.sema.types.intern_array(elem, n as u64));
                    }
                }
                ExprKind::Block { block, .. }
                    if block.tail.as_deref().is_some_and(|t| {
                        super::super::is_var_path(t, "$vec_lit")
                            || super::super::is_var_path(t, "$vec_buf")
                            || super::super::is_var_path(t, "$v")
                    }) =>
                {
                    if let Some(vgid) = self.sema.core_vec_gid()
                        && let Ok(vty) = self.sema.instantiate_generic_type_mono(
                            vgid,
                            vec![MonoArg::Type(elem)],
                            receiver.span,
                        )
                    {
                        recv_exp = Some(vty);
                    }
                }
                _ => {}
            }
        }
        if recv_exp.is_none()
            && method == "into"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && !(matches!(
                receiver.kind,
                ExprKind::Unary {
                    op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                    ..
                }
            ) && !matches!(self.sema.types.get(exp_ty), TypeKind::Ref { .. }))
            && !matches!(
                &receiver.kind,
                ExprKind::Try(inner)
                    if matches!(
                        &inner.kind,
                        ExprKind::MethodCall(__mc)
                            if { let MethodCallExpr { method, ty_args, .. } = __mc.as_ref(); matches!(method.as_str(), "collect" | "try_collect")
                                && !ty_args.is_empty() })
            )
            && self.expr_has_unbound_generic_ret(receiver)
        {
            recv_exp = Some(
                self.solved_hint(crate::rust::sema::infer_cx::solve_expr::expr_key(receiver))
                    .and_then(|h| h.expected_ty)
                    .unwrap_or(exp_ty),
            );
        }
        if recv_exp.is_none()
            && matches!(method, "as_ptr" | "as_mut_ptr")
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let TypeKind::Ptr { inner: elem, .. } = self.sema.types.get(exp_ty).clone()
            && !self.sema.types.is_unsized(elem)
        {
            match &receiver.kind {
                ExprKind::Array(es)
                    if !es.is_empty()
                        && es.iter().any(|e| {
                            is_untyped_int_expr(e)
                                || super::super::ast_util::is_untyped_float_expr(e)
                        }) =>
                {
                    recv_exp = Some(self.sema.types.intern_array(elem, es.len() as u64));
                }
                ExprKind::ArrayRepeat { value, count }
                    if is_untyped_int_expr(value)
                        || super::super::ast_util::is_untyped_float_expr(value) =>
                {
                    if let Ok((cv, _)) =
                        self.sema
                            .eval_const_expr(count, Some(TY_USIZE), self.mod_id, self.self_ty)
                        && let Some(n) = cv.as_i128()
                        && n >= 0
                    {
                        recv_exp = Some(self.sema.types.intern_array(elem, n as u64));
                    }
                }
                _ => {}
            }
        }
        if recv_exp.is_none()
            && matches!(method, "as_ref" | "as_mut")
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let TypeKind::Ref { inner, .. } = *self.sema.types.get(exp_ty)
            && !self.sema.types.is_unsized(inner)
            && let ExprKind::MethodCall(__mc) = &receiver.kind
            && let MethodCallExpr {
                receiver: cast_base,
                method: cast_m,
                ty_args: cast_ta,
                args: cast_args,
                ..
            } = __mc.as_ref()
            && cast_m == "cast"
            && cast_ta.is_empty()
            && cast_args.is_empty()
            && let Some(bty) = self.quick_infer_expr_ty(cast_base)
            && let Some(&(nn_gid, _)) = self.sema.mono_type_origin.get(&bty)
            && self.sema.generic_types[nn_gid.0 as usize].name == "NonNull"
            && let Ok(nn_ty) =
                self.sema
                    .instantiate_generic_type_mono(nn_gid, vec![MonoArg::Type(inner)], span)
        {
            recv_exp = Some(nn_ty);
        }
        if recv_exp.is_none()
            && matches!(method, "as_ref" | "as_mut")
            && args.is_empty()
            && ty_args.is_empty()
            && (expr_needs_inference_hint(receiver) || self.expr_has_unbound_generic_ret(receiver))
            && let Some(exp_ty) = expected
            && let Some((egid, emargs)) = self.sema.mono_type_origin.get(&exp_ty).cloned()
        {
            if Some(egid) == self.sema.core_option_gid()
                && let Some(&MonoArg::Type(ref_ty)) = emargs.first()
                && let Some(inner) = self.sema.types.deref_inner(ref_ty)
                && !self.sema.types.is_unsized(inner)
                && let Ok(opt_ty) =
                    self.sema
                        .instantiate_generic_type_mono(egid, vec![MonoArg::Type(inner)], span)
            {
                recv_exp = Some(opt_ty);
            } else if Some(egid) == self.sema.core_result_gid()
                && emargs.len() == 2
                && let (MonoArg::Type(ok_ref), MonoArg::Type(err_ref)) = (&emargs[0], &emargs[1])
                && let (Some(ok_in), Some(err_in)) = (
                    self.sema.types.deref_inner(*ok_ref),
                    self.sema.types.deref_inner(*err_ref),
                )
                && !self.sema.types.is_unsized(ok_in)
                && !self.sema.types.is_unsized(err_in)
                && let Ok(res_ty) = self.sema.instantiate_generic_type_mono(
                    egid,
                    vec![MonoArg::Type(ok_in), MonoArg::Type(err_in)],
                    span,
                )
            {
                recv_exp = Some(res_ty);
            }
        }
        if recv_exp.is_none()
            && matches!(method, "iter" | "iter_mut")
            && args.is_empty()
            && ty_args.is_empty()
            && matches!(&receiver.kind, ExprKind::Array(es) if es.is_empty())
            && let Some(exp_ty) = expected
            && let Some((egid, emargs)) = self.sema.mono_type_origin.get(&exp_ty).cloned()
            && matches!(
                self.sema.generic_types[egid.0 as usize].name.as_str(),
                "SliceIter" | "SliceIterMut" | "Iter" | "IterMut"
            )
            && let Some(&MonoArg::Type(elem_ty)) = emargs.first()
            && !self.sema.types.is_unsized(elem_ty)
        {
            recv_exp = Some(self.sema.types.intern_array(elem_ty, 0));
        }
        if recv_exp.is_none()
            && matches!(
                method,
                "map"
                    | "filter"
                    | "filter_map"
                    | "flat_map"
                    | "enumerate"
                    | "rev"
                    | "skip"
                    | "take"
                    | "cycle"
                    | "peekable"
                    | "fuse"
                    | "cloned"
                    | "copied"
                    | "inspect"
                    | "step_by"
            )
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let Some((egid, emargs)) = self.sema.mono_type_origin.get(&exp_ty).cloned()
            && let gname = self.sema.generic_types[egid.0 as usize].name.as_str()
            && matches!(
                (method, gname),
                ("map", "Map")
                    | ("filter", "Filter")
                    | ("filter_map", "FilterMap")
                    | ("flat_map", "FlatMap")
                    | ("enumerate", "Enumerate")
                    | ("rev", "Rev")
                    | ("skip", "Skip")
                    | ("take", "Take")
                    | ("cycle", "Cycle")
                    | ("peekable", "Peekable")
                    | ("fuse", "Fuse")
                    | ("cloned", "Cloned")
                    | ("copied", "Copied")
                    | ("inspect", "Inspect")
                    | ("step_by", "StepBy")
            )
            && let Some(&MonoArg::Type(inner_iter_ty)) = emargs.first()
            && {
                let is_core_iter = self.sema.core_mod_id.is_some_and(|cm| {
                    self.sema.modules[cm]
                        .submodules
                        .get("iter")
                        .and_then(|&im| self.sema.modules[im].generic_types.get(gname))
                        == Some(&egid)
                });
                let mut cur = receiver;
                let mut has_empty_arr = false;
                for _ in 0..8 {
                    match &cur.kind {
                        ExprKind::Array(es) if es.is_empty() => {
                            has_empty_arr = true;
                            break;
                        }
                        ExprKind::MethodCall(__mc) => {
                            let MethodCallExpr { receiver: r, .. } = __mc.as_ref();
                            cur = r
                        }
                        _ => break,
                    }
                }
                has_empty_arr || (is_core_iter && self.expr_has_unbound_generic_ret(receiver))
            }
        {
            recv_exp = Some(inner_iter_ty);
        }
        if recv_exp.is_none()
            && matches!(method, "as_ref" | "as_mut" | "as_slice" | "as_mut_slice")
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && matches!(&receiver.kind, ExprKind::Array(es) if es.is_empty())
            && let Some(inner) = self.sema.types.deref_inner(exp_ty)
            && let TypeKind::Slice(elem_ty) = self.sema.types.get(inner).clone()
        {
            recv_exp = Some(self.sema.types.intern_array(elem_ty, 0));
        }
        if recv_exp.is_none()
            && method == "into"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && matches!(&receiver.kind, ExprKind::Array(es) if es.is_empty())
            && let Some(from_tid) = self.sema.core_trait_id("convert", "From")
        {
            self.sema.sync_trait_impl_index();
            let from_impls = self
                .sema
                .trait_impls_by_trait
                .get(&from_tid)
                .cloned()
                .unwrap_or_default();
            for imp_idx in from_impls {
                let imp_mod = self.sema.trait_impls[imp_idx].mod_id;
                let block = alloc::rc::Rc::clone(&self.sema.trait_impls[imp_idx].block);
                let Some(GenericArg::Type(TypeExpr {
                    kind: TypeExprKind::Array(elem_te, _),
                    ..
                })) = block
                    .trait_path
                    .as_ref()
                    .and_then(|(_, targs)| targs.first())
                else {
                    continue;
                };
                let mut inf_t = BTreeMap::new();
                let mut inf_c = BTreeMap::new();
                self.sema.unify_type_expr(
                    &block.target,
                    exp_ty,
                    &block.generics,
                    &mut inf_t,
                    &mut inf_c,
                    imp_mod,
                    None,
                );
                if let Some(resolved_target) =
                    self.try_resolve_under(&block.target, imp_mod, None, None, &inf_t, &inf_c)
                    && resolved_target == exp_ty
                    && let Some(elem_ty) =
                        self.try_resolve_under(elem_te, imp_mod, Some(exp_ty), None, &inf_t, &inf_c)
                {
                    recv_exp = Some(self.sema.types.intern_array(elem_ty, 0));
                    break;
                }
            }
        }
        if recv_exp.is_none()
            && method == "into"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let Some(from_tid) = self.sema.core_trait_id("convert", "From")
        {
            if is_untyped_int_expr(receiver) {
                if self.sema.types.is_int(exp_ty) {
                    recv_exp = Some(exp_ty);
                } else {
                    for cand in [
                        TY_I32, TY_USIZE, TY_U32, TY_I64, TY_U64, TY_U8, TY_I8, TY_U16, TY_I16,
                        TY_ISIZE, TY_U128, TY_I128,
                    ] {
                        if self
                            .sema
                            .find_trait_impl_method_with_trait_args(
                                exp_ty,
                                "from",
                                Some(from_tid),
                                &[cand],
                            )
                            .is_some()
                        {
                            recv_exp = Some(cand);
                            break;
                        }
                    }
                }
            } else if super::super::ast_util::is_untyped_float_expr(receiver) {
                if self.sema.types.is_float(exp_ty) {
                    recv_exp = Some(exp_ty);
                } else {
                    for cand in [TY_F64, TY_F32] {
                        if self
                            .sema
                            .find_trait_impl_method_with_trait_args(
                                exp_ty,
                                "from",
                                Some(from_tid),
                                &[cand],
                            )
                            .is_some()
                        {
                            recv_exp = Some(cand);
                            break;
                        }
                    }
                }
            } else if let ExprKind::Range {
                start,
                end,
                inclusive,
            } = &receiver.kind
                && (start.as_deref().is_some_and(is_untyped_int_expr)
                    || end.as_deref().is_some_and(is_untyped_int_expr))
                && let Some(cm) = self.sema.core_mod_id
                && let Some(&ops_mod) = self.sema.modules[cm].submodules.get("ops")
            {
                let rname = match (start.is_some(), end.is_some(), *inclusive) {
                    (true, true, false) => Some("Range"),
                    (true, true, true) => Some("RangeInclusive"),
                    (true, false, false) => Some("RangeFrom"),
                    (false, true, false) => Some("RangeTo"),
                    (false, true, true) => Some("RangeToInclusive"),
                    _ => None,
                };
                if let Some(rn) = rname
                    && let Some(&rgid) = self.sema.modules[ops_mod].generic_types.get(rn)
                {
                    for cand in [
                        TY_I32, TY_USIZE, TY_U32, TY_I64, TY_U64, TY_U8, TY_I8, TY_U16, TY_I16,
                        TY_ISIZE,
                    ] {
                        if let Ok(rty) = self.sema.instantiate_generic_type_mono(
                            rgid,
                            vec![MonoArg::Type(cand)],
                            receiver.span,
                        ) && self
                            .sema
                            .find_trait_impl_method_with_trait_args(
                                exp_ty,
                                "from",
                                Some(from_tid),
                                &[rty],
                            )
                            .is_some()
                        {
                            recv_exp = Some(rty);
                            break;
                        }
                    }
                }
            } else if let Some(inner_box) = self
                .sema
                .box_inner_ty(exp_ty)
                .or_else(|| self.sema.rc_inner_ty(exp_ty))
                && let TypeKind::Slice(elem) = *self.sema.types.get(inner_box)
                && !self.sema.types.is_unsized(elem)
                && (matches!(
                    &receiver.kind,
                    ExprKind::Block { block: vb, .. }
                        if vb.tail.as_deref().is_some_and(|t| {
                            super::super::is_var_path(t, "$v")
                                || super::super::is_var_path(t, "$vec_lit")
                                || super::super::is_var_path(t, "$vec_buf")
                        })
                ) || matches!(
                    &receiver.kind,
                    ExprKind::Call { callee, .. }
                        if matches!(
                            &callee.kind,
                            ExprKind::Path { segs, args: __pa }
                                if __pa.parent_ty_args().is_empty()
                                    && __pa.ty_args().is_empty()
                                    && segs.len() >= 2
                                    && segs[segs.len() - 2] == "Vec"
                        )
                ))
                && let Some(vgid) = self.sema.core_vec_gid()
                && let Ok(vty) = self.sema.instantiate_generic_type_mono(
                    vgid,
                    vec![MonoArg::Type(elem)],
                    receiver.span,
                )
            {
                recv_exp = Some(vty);
            } else if let ExprKind::MethodCall(__mc) = &receiver.kind
                && let MethodCallExpr { args: margs, .. } = __mc.as_ref()
                && let Some(sl_gid) = margs.iter().find_map(|a| {
                    let ExprKind::StructLit(__sl) = &a.kind else {
                        return None;
                    };
                    let StructLitExpr { path, ty_args, .. } = __sl.as_ref();
                    if !ty_args.is_empty() {
                        return None;
                    }
                    self.sema
                        .resolve_generic_type_path(path, self.mod_id)
                        .map(|g| self.unwrap_generic_type_alias(g))
                })
            {
                let sl_name = self.sema.generic_types[sl_gid.0 as usize].name.clone();
                fn te_mentions_ident(te: &TypeExpr, needle: &str) -> bool {
                    match &te.kind {
                        TypeExprKind::Path { segs, args } => {
                            segs.last().map(String::as_str) == Some(needle)
                                || args.iter().any(|ga| match ga {
                                    GenericArg::Type(t) => te_mentions_ident(t, needle),
                                    _ => false,
                                })
                        }
                        TypeExprKind::Tuple(es) => es.iter().any(|t| te_mentions_ident(t, needle)),
                        TypeExprKind::Ref { inner, .. }
                        | TypeExprKind::Ptr { inner, .. }
                        | TypeExprKind::Slice(inner)
                        | TypeExprKind::Array(inner, _) => te_mentions_ident(inner, needle),
                        _ => false,
                    }
                }
                self.sema.sync_trait_impl_index();
                let from_impls = self
                    .sema
                    .trait_impls_by_trait
                    .get(&from_tid)
                    .cloned()
                    .unwrap_or_default();
                let mut uniq_src: Option<TypeId> = None;
                let mut multi = false;
                for imp_idx in from_impls {
                    let imp_mod = self.sema.trait_impls[imp_idx].mod_id;
                    let block = alloc::rc::Rc::clone(&self.sema.trait_impls[imp_idx].block);
                    let Some(GenericArg::Type(src_te)) = block
                        .trait_path
                        .as_ref()
                        .and_then(|(_, targs)| targs.first())
                    else {
                        continue;
                    };
                    if !te_mentions_ident(src_te, &sl_name) {
                        continue;
                    }
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    self.sema.unify_type_expr(
                        &block.target,
                        exp_ty,
                        &block.generics,
                        &mut inf_t,
                        &mut inf_c,
                        imp_mod,
                        None,
                    );
                    if let Some(resolved_target) =
                        self.try_resolve_under(&block.target, imp_mod, None, None, &inf_t, &inf_c)
                        && resolved_target == exp_ty
                        && let Some(src_ty) = self.try_resolve_under(
                            src_te,
                            imp_mod,
                            Some(exp_ty),
                            None,
                            &inf_t,
                            &inf_c,
                        )
                    {
                        if uniq_src.is_some_and(|u| u != src_ty) {
                            multi = true;
                            break;
                        }
                        uniq_src = Some(src_ty);
                    }
                }
                if !multi {
                    recv_exp = uniq_src;
                }
            }
        }
        self.infer_method_recv_expected_combinators(
            receiver,
            method,
            ty_args,
            args,
            expected,
            span,
            &mut recv_exp,
            &mut map_recv_try_ok,
        );
        self.infer_method_recv_expected_unwrap(
            receiver,
            method,
            ty_args,
            args,
            expected,
            span,
            &mut recv_exp,
            &mut map_recv_try_ok,
        );
        self.infer_method_recv_expected_try_iter(
            receiver,
            method,
            ty_args,
            args,
            expected,
            span,
            &mut recv_exp,
        );
        if recv_exp.is_none() && is_untyped_int_expr(receiver) {
            recv_exp = self.infer_int_ty_for_method(method);
        }
        if recv_exp.is_none()
            && self.try_ok_hint.is_none()
            && let Some(ok_ty) = map_recv_try_ok
        {
            self.try_ok_hint = Some(ok_ty);
        }
        recv_exp
    }
}
