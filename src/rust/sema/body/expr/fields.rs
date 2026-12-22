//! Field projection, range-value expressions, branch expected-type inference, and array/collect helpers.

use super::*;

impl<'a> BodyChecker<'a> {
    pub(super) fn check_field_expr(
        &mut self,
        base: &Expr,
        field: &FieldName,
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        if let Some(fname) = super::super::super::closures::field_name_key(field)
            && let ExprKind::Path { segs, args: __pa } = &base.kind
            && segs.len() == 1
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
            && self.lookup_local(&segs[0]).is_none()
            && let Some(hcap) = self.emit_captured_field_access(&segs[0], &fname, span)
        {
            return Ok(hcap);
        }
        let hb = if let (
            Some(exp),
            FieldName::Named(fname),
            ExprKind::Range {
                start,
                end,
                inclusive,
            },
        ) = (expected, field, &base.kind)
            && matches!(fname.as_str(), "start" | "end")
            && matches!(self.sema.types.get(exp), TypeKind::Int(_))
            && let Some(core_mod) = self.sema.core_mod_id
            && let Some(&ops_mod) = self.sema.modules[core_mod].submodules.get("ops")
            && let Some(rname) = match (start.is_some(), end.is_some(), *inclusive) {
                (true, true, false) => Some("Range"),
                (true, true, true) => Some("RangeInclusive"),
                (true, false, false) => Some("RangeFrom"),
                (false, true, false) => Some("RangeTo"),
                (false, true, true) => Some("RangeToInclusive"),
                _ => None,
            }
            && let Some(&rgid) = self.sema.modules[ops_mod].generic_types.get(rname)
            && let Ok(rty) =
                self.sema
                    .instantiate_generic_type_mono(rgid, vec![MonoArg::Type(exp)], span)
        {
            self.check_expr(base, Some(rty))?
        } else if let (Some(exp), FieldName::Index(0), ExprKind::MethodCall(__mc)) =
            (expected, field, &base.kind)
            && let MethodCallExpr {
                method,
                ty_args,
                args,
                ..
            } = __mc.as_ref()
            && method == "as_chunks"
            && ty_args.is_empty()
            && args.is_empty()
            && let TypeKind::Ref { inner: sl_ty, .. } = self.sema.types.get(exp).clone()
            && let TypeKind::Slice(arr_ty) = self.sema.types.get(sl_ty).clone()
            && let TypeKind::Array { elem, .. } = self.sema.types.get(arr_ty).clone()
        {
            let rem_slice = self.sema.types.intern_slice(elem);
            let rem_ref = self.sema.types.intern_ref(false, rem_slice);
            let tup_exp = self.sema.types.intern_tuple(vec![exp, rem_ref]);
            self.check_expr(base, Some(tup_exp))?
        } else if let (Some(exp), FieldName::Index(0)) = (expected, field)
            && let Some(mut_byte_rem) = {
                let inner_opt = match &base.kind {
                    ExprKind::Try(inner) => Some(inner.as_ref()),
                    ExprKind::MethodCall(__mc1)
                        if let MethodCallExpr {
                            receiver, method, ..
                        } = __mc1.as_ref()
                            && matches!(method.as_str(), "unwrap" | "expect") =>
                    {
                        Some(receiver.as_ref())
                    }
                    _ => None,
                };
                inner_opt.and_then(|mut cur| {
                    while let ExprKind::MethodCall(__mc) = &cur.kind
                        && let MethodCallExpr {
                            receiver, method, ..
                        } = __mc.as_ref()
                        && matches!(method.as_str(), "map_err" | "ok_or" | "ok_or_else")
                    {
                        cur = receiver;
                    }
                    if let ExprKind::Call { callee, args } = &cur.kind
                        && args.len() == 1
                        && let ExprKind::Path { segs, args: __pa } = &callee.kind
                        && __pa.parent_ty_args().is_empty()
                        && __pa.ty_args().is_empty()
                    {
                        match segs.last().map(String::as_str) {
                            Some(
                                "read_from_prefix" | "read_from_suffix" | "ref_from_prefix"
                                | "ref_from_suffix",
                            ) => Some(false),
                            Some("mut_from_prefix" | "mut_from_suffix") => Some(true),
                            _ => None,
                        }
                    } else {
                        None
                    }
                })
            }
        {
            let byte_slice = self.sema.types.intern_slice(TY_U8);
            let byte_ref = self.sema.types.intern_ref(mut_byte_rem, byte_slice);
            let tup_exp = self.sema.types.intern_tuple(vec![exp, byte_ref]);
            self.check_expr(base, Some(tup_exp))?
        } else if let (Some(exp), FieldName::Index(fidx)) = (expected, field)
            && let Some((callee, cargs, is_try)) = match &base.kind {
                ExprKind::Call { callee, args } => Some((callee.as_ref(), args.as_slice(), false)),
                ExprKind::Try(inner) => match &inner.kind {
                    ExprKind::Call { callee, args } => {
                        Some((callee.as_ref(), args.as_slice(), true))
                    }
                    _ => None,
                },
                _ => None,
            }
            && let ExprKind::Path { segs, args: __pa } = &callee.kind
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
            && let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id)
            && let Some(tup_exp) = {
                let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
                let tup_elems: Option<Vec<TypeExpr>> = tpl.decl.ret.as_ref().and_then(|ret_te| {
                    let (_, exp_ret) = self.expand_type_alias_for_unify(tpl.mod_id, ret_te.clone());
                    if is_try {
                        if let TypeExprKind::Path {
                            segs: rsegs,
                            args: rargs,
                        } = &exp_ret.kind
                            && matches!(rsegs.last().map(String::as_str), Some("Result" | "Option"))
                            && (rargs.len() == 1 || rargs.len() == 2)
                            && let GenericArg::Type(ok_te) = &rargs[0]
                            && let TypeExprKind::Tuple(elems) = &ok_te.kind
                        {
                            Some(elems.clone())
                        } else {
                            None
                        }
                    } else if let TypeExprKind::Tuple(elems) = &exp_ret.kind {
                        Some(elems.clone())
                    } else {
                        None
                    }
                });
                if let Some(elems) = tup_elems
                    && (*fidx as usize) < elems.len()
                {
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    let typed_params: Vec<&TypeExpr> = tpl
                        .decl
                        .params
                        .iter()
                        .filter_map(|p| match p {
                            FnParam::Typed { ty, .. } => Some(ty),
                            _ => None,
                        })
                        .collect();
                    for (ca, pte) in cargs.iter().zip(typed_params.iter()) {
                        if let Some(at) = self.quick_infer_expr_ty(ca) {
                            self.sema.unify_type_expr(
                                pte,
                                at,
                                &tpl.decl.generics,
                                &mut inf_t,
                                &mut inf_c,
                                tpl.mod_id,
                                None,
                            );
                        }
                    }
                    self.sema.unify_type_expr(
                        &elems[*fidx as usize],
                        exp,
                        &tpl.decl.generics,
                        &mut inf_t,
                        &mut inf_c,
                        tpl.mod_id,
                        None,
                    );
                    let mut resolved = Vec::with_capacity(elems.len());
                    let mut ok = !inf_t.is_empty() || !inf_c.is_empty();
                    if ok {
                        for el in &elems {
                            if let Some(rt) =
                                self.try_resolve_under(el, tpl.mod_id, None, None, &inf_t, &inf_c)
                            {
                                resolved.push(rt);
                            } else {
                                ok = false;
                                break;
                            }
                        }
                    }
                    if ok {
                        Some(self.sema.types.intern_tuple(resolved))
                    } else {
                        None
                    }
                } else {
                    None
                }
            }
        {
            self.check_expr(base, Some(tup_exp))?
        } else if let (Some(exp), FieldName::Index(0)) = (expected, field)
            && let ExprKind::Try(inner) = &base.kind
            && let ExprKind::Call {
                callee,
                args: cargs,
            } = &inner.kind
            && !cargs.is_empty()
            && let ExprKind::Path { segs, args: __pa } = &callee.kind
            && segs.len() >= 2
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
            && let Some(tid) = self
                .sema
                .resolve_trait_path(&segs[..segs.len() - 1], self.mod_id)
            && self.sema.type_implements_trait(exp, tid)
            && let Some(rem_ty) = self.quick_infer_expr_ty(&cargs[0])
        {
            let tup_exp = self.sema.types.intern_tuple(vec![exp, rem_ty]);
            self.check_expr(base, Some(tup_exp))?
        } else if let (Some(exp), FieldName::Index(fidx)) = (expected, field)
            && let Some(tup_exp) = {
                let (mut cur, is_try) = match &base.kind {
                    ExprKind::Try(inner) => (inner.as_ref(), true),
                    ExprKind::MethodCall(__mc2)
                        if let MethodCallExpr {
                            receiver, method, ..
                        } = __mc2.as_ref()
                            && matches!(method.as_str(), "unwrap" | "expect") =>
                    {
                        (receiver.as_ref(), true)
                    }
                    _ => (base, false),
                };
                if is_try {
                    while let ExprKind::MethodCall(__mc) = &cur.kind
                        && let MethodCallExpr {
                            receiver, method, ..
                        } = __mc.as_ref()
                        && matches!(
                            method.as_str(),
                            "map_err" | "ok_or" | "ok_or_else" | "context" | "with_context"
                        )
                    {
                        cur = receiver;
                    }
                }
                if let ExprKind::MethodCall(__mc) = &cur.kind
                    && let MethodCallExpr {
                        receiver: m_recv,
                        method: m_name,
                        ty_args: m_ta,
                        args: m_args,
                    } = __mc.as_ref()
                    && let Some(raw_rty) = self.quick_infer_expr_ty(m_recv)
                {
                    let rty = self.sema.types.deref_inner(raw_rty).unwrap_or(raw_rty);
                    self.sema
                        .find_generic_impl_method(rty, m_name)
                        .or_else(|| self.sema.find_trait_impl_method(rty, m_name, None))
                        .and_then(|(_, imp_subst, fdecl, _, fn_mod, _)| {
                            let ret_te = fdecl.ret.as_ref()?;
                            let (umod, exp_ret) =
                                self.expand_type_alias_for_unify(fn_mod, ret_te.clone());
                            let tup_tes = if is_try {
                                if let TypeExprKind::Path {
                                    segs: rsegs,
                                    args: rargs,
                                } = &exp_ret.kind
                                    && matches!(
                                        rsegs.last().map(String::as_str),
                                        Some("Result" | "Option")
                                    )
                                    && (rargs.len() == 1 || rargs.len() == 2)
                                    && let GenericArg::Type(ok_te) = &rargs[0]
                                    && let TypeExprKind::Tuple(tes) = &ok_te.kind
                                {
                                    tes.clone()
                                } else {
                                    return None;
                                }
                            } else if let TypeExprKind::Tuple(tes) = &exp_ret.kind {
                                tes.clone()
                            } else {
                                return None;
                            };
                            if (*fidx as usize) >= tup_tes.len() {
                                return None;
                            }
                            let mut inf_t = BTreeMap::new();
                            let mut inf_c = BTreeMap::new();
                            for (gp, ga) in fdecl.generics.iter().zip(m_ta.iter()) {
                                match (gp, ga) {
                                    (GenericParam::Type(__tp), GenericArg::Type(te))
                                        if let TypeGenericParam { name, .. } = __tp.as_ref()
                                            && !type_expr_has_infer(te) =>
                                    {
                                        if let Ok(t) =
                                            self.sema.resolve_type(te, self.mod_id, self.self_ty)
                                        {
                                            inf_t.insert(name.clone(), t);
                                        }
                                    }
                                    (GenericParam::Const(__cp), GenericArg::Const(ce)) => {
                                        let ConstGenericParam {
                                            name, ty: cty_te, ..
                                        } = __cp.as_ref();
                                        if let Ok(cty) =
                                            self.sema.resolve_type(cty_te, fn_mod, Some(rty))
                                            && let Ok((cv, _)) = self.sema.eval_const_expr(
                                                ce,
                                                Some(cty),
                                                self.mod_id,
                                                self.self_ty,
                                            )
                                            && let Some(v) = cv.as_i128()
                                        {
                                            inf_c.insert(name.clone(), (v, cty));
                                        }
                                    }
                                    _ => {}
                                }
                            }
                            let typed_params: Vec<&TypeExpr> = fdecl
                                .params
                                .iter()
                                .filter_map(|p| match p {
                                    FnParam::Typed { ty, .. } => Some(ty),
                                    _ => None,
                                })
                                .collect();
                            for (ca, pte) in m_args.iter().zip(typed_params.iter()) {
                                if let Some(at) = self.quick_infer_expr_ty(ca) {
                                    self.sema.unify_type_expr(
                                        pte,
                                        at,
                                        &fdecl.generics,
                                        &mut inf_t,
                                        &mut inf_c,
                                        fn_mod,
                                        Some(rty),
                                    );
                                }
                            }
                            let before = inf_t.len() + inf_c.len();
                            self.sema.unify_type_expr(
                                &tup_tes[*fidx as usize],
                                exp,
                                &fdecl.generics,
                                &mut inf_t,
                                &mut inf_c,
                                fn_mod,
                                Some(rty),
                            );
                            if inf_t.len() + inf_c.len() == before && umod != fn_mod {
                                self.sema.unify_type_expr(
                                    &tup_tes[*fidx as usize],
                                    exp,
                                    &fdecl.generics,
                                    &mut inf_t,
                                    &mut inf_c,
                                    umod,
                                    Some(rty),
                                );
                            }
                            if inf_t.is_empty() && inf_c.is_empty() {
                                return None;
                            }
                            let mut resolved = Vec::with_capacity(tup_tes.len());
                            for el in &tup_tes {
                                let rt = self
                                    .try_resolve_under(
                                        el,
                                        fn_mod,
                                        Some(rty),
                                        Some(&imp_subst),
                                        &inf_t,
                                        &inf_c,
                                    )
                                    .or_else(|| {
                                        (umod != fn_mod)
                                            .then(|| {
                                                self.try_resolve_under(
                                                    el,
                                                    umod,
                                                    Some(rty),
                                                    Some(&imp_subst),
                                                    &inf_t,
                                                    &inf_c,
                                                )
                                            })
                                            .flatten()
                                    })?;
                                resolved.push(rt);
                            }
                            Some(self.sema.types.intern_tuple(resolved))
                        })
                } else {
                    None
                }
            }
        {
            self.check_expr(base, Some(tup_exp))?
        } else if let (Some(exp), FieldName::Named(fname), ExprKind::MethodCall(__mc)) =
            (expected, field, &base.kind)
            && let MethodCallExpr {
                receiver: m_recv,
                method: m_name,
                ty_args: m_ta,
                args: m_args,
            } = __mc.as_ref()
            && m_ta.is_empty()
            && let Some(struct_exp) = {
                let mut b_hints: Vec<(TraitId, Vec<TypeId>)> = Vec::new();
                if let ExprKind::Path { segs, args: __pa } = &m_recv.kind
                    && segs.len() == 1
                    && __pa.parent_ty_args().is_empty()
                    && __pa.ty_args().is_empty()
                    && let Some(v) = self.param_trait_bound_hints.get(&segs[0])
                {
                    b_hints.extend(v.iter().cloned());
                }
                if b_hints.is_empty()
                    && let Some(raw_rty) = self.quick_infer_expr_ty(m_recv)
                {
                    let mut cur = raw_rty;
                    loop {
                        if let Some(v) = self.ty_trait_bound_hints.get(&cur) {
                            b_hints.extend(v.iter().cloned());
                        }
                        if let Some(inner) = self.sema.types.deref_inner(cur) {
                            cur = inner;
                        } else {
                            break;
                        }
                    }
                }
                let mut out: Option<TypeId> = None;
                for (btid, bargs) in &b_hints {
                    if bargs.len() != 1 || bargs[0] != exp {
                        continue;
                    }
                    let (tmod, tdecl) = {
                        let tr = &self.sema.traits[btid.0 as usize];
                        (tr.mod_id, tr.decl.clone())
                    };
                    let Some(GenericParam::Type(__tp)) = tdecl.generics.first() else {
                        continue;
                    };
                    let TypeGenericParam { name: g0, .. } = __tp.as_ref();
                    let Some(TraitItem::Fn(tf)) = tdecl.items.iter().find(|it| {
                        matches!(
                            it,
                            TraitItem::Fn(f)
                                if f.name == *m_name && f.params.len() == m_args.len() + 1
                        )
                    }) else {
                        continue;
                    };
                    let Some(TypeExpr {
                        kind:
                            TypeExprKind::Path {
                                segs: rsegs,
                                args: rargs,
                            },
                        ..
                    }) = tf.ret.as_ref()
                    else {
                        continue;
                    };
                    let Some(raw_sgid) = self.sema.resolve_generic_type_path(rsegs, tmod) else {
                        continue;
                    };
                    let sgid = self.unwrap_generic_type_alias(raw_sgid);
                    let stpl = self.sema.generic_types[sgid.0 as usize].clone();
                    let GenericTypeKind::Struct(sd) = &stpl.kind else {
                        continue;
                    };
                    let StructKind::Named(sfs) = &sd.kind else {
                        continue;
                    };
                    let Some(fdecl) = sfs.iter().find(|f| f.name == *fname) else {
                        continue;
                    };
                    let r_mentions_g0 = rargs.iter().any(|ga| {
                        matches!(
                            ga,
                            GenericArg::Type(TypeExpr {
                                kind: TypeExprKind::Path { segs, args },
                                ..
                            }) if segs.len() == 1 && args.is_empty() && segs[0] == *g0
                        )
                    });
                    if !r_mentions_g0 {
                        continue;
                    }
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    self.sema.unify_type_expr(
                        &fdecl.ty,
                        exp,
                        &stpl.generics,
                        &mut inf_t,
                        &mut inf_c,
                        stpl.mod_id,
                        None,
                    );
                    if inf_t.is_empty() && inf_c.is_empty() {
                        continue;
                    }
                    if let Ok((_, margs)) = self.finalize_generic_bindings(
                        &stpl.name,
                        &stpl.generics,
                        &inf_t,
                        &inf_c,
                        stpl.mod_id,
                        span,
                    ) && let Ok(inst) =
                        self.sema.instantiate_generic_type_mono(sgid, margs, span)
                    {
                        out = Some(inst);
                        break;
                    }
                }
                out
            }
        {
            self.check_expr(base, Some(struct_exp))?
        } else if let (Some(exp), FieldName::Named(fname), ExprKind::Call { callee, .. }) =
            (expected, field, &base.kind)
            && let ExprKind::Path { segs, args: __pa } = &callee.kind
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
            && let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id)
            && let Some(base_exp) = {
                let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
                tpl.decl.ret.as_ref().and_then(|ret_te| {
                    let (ref_mut, inner_te) = match &ret_te.kind {
                        TypeExprKind::Ref { mutable, inner } => (Some(*mutable), inner.as_ref()),
                        _ => (None, ret_te),
                    };
                    let TypeExprKind::Path {
                        segs: rsegs,
                        args: rargs,
                    } = &inner_te.kind
                    else {
                        return None;
                    };
                    let sgid = self
                        .sema
                        .resolve_generic_type_path(rsegs, tpl.mod_id)
                        .map(|g| self.unwrap_generic_type_alias(g))?;
                    let stpl = self.sema.generic_types[sgid.0 as usize].clone();
                    let crate::rust::sema::generics::GenericTypeKind::Struct(sd) = &stpl.kind
                    else {
                        return None;
                    };
                    let StructKind::Named(nfs) = &sd.kind else {
                        return None;
                    };
                    let fdecl = nfs.iter().find(|f| f.name == *fname)?;
                    let mut st_inf_t = BTreeMap::new();
                    let mut st_inf_c = BTreeMap::new();
                    self.sema.unify_type_expr(
                        &fdecl.ty,
                        exp,
                        &stpl.generics,
                        &mut st_inf_t,
                        &mut st_inf_c,
                        stpl.mod_id,
                        None,
                    );
                    if st_inf_t.is_empty() && st_inf_c.is_empty() {
                        return None;
                    }
                    let mut fn_inf_t = BTreeMap::new();
                    let mut fn_inf_c = BTreeMap::new();
                    for (sgp, rga) in stpl.generics.iter().zip(rargs.iter()) {
                        if let (GenericParam::Type(__tp), GenericArg::Type(arg_te)) = (sgp, rga)
                            && let TypeGenericParam { name: sgname, .. } = __tp.as_ref()
                            && let Some(&concrete) = st_inf_t.get(sgname)
                        {
                            self.sema.unify_type_expr(
                                arg_te,
                                concrete,
                                &tpl.decl.generics,
                                &mut fn_inf_t,
                                &mut fn_inf_c,
                                tpl.mod_id,
                                None,
                            );
                        }
                    }
                    let resolved_inner = self.try_resolve_under(
                        inner_te, tpl.mod_id, None, None, &fn_inf_t, &fn_inf_c,
                    )?;
                    Some(match ref_mut {
                        Some(m) => self.sema.types.intern_ref(m, resolved_inner),
                        None => resolved_inner,
                    })
                })
            }
        {
            self.check_expr(base, Some(base_exp))?
        } else if let (Some(exp), FieldName::Index(tidx), ExprKind::Tuple(elems)) =
            (expected, field, &base.kind)
            && (*tidx as usize) < elems.len()
        {
            let mut out = Vec::with_capacity(elems.len());
            let mut tys = Vec::with_capacity(elems.len());
            for (i, e) in elems.iter().enumerate() {
                let he = self.check_expr(e, if i == *tidx as usize { Some(exp) } else { None })?;
                tys.push(he.ty);
                out.push(he);
            }
            let tty = self.sema.types.intern_tuple(tys);
            HirExpr {
                kind: HirExprKind::TupleInit(out),
                ty: tty,
                span: base.span,
            }
        } else if let (Some(exp), FieldName::Named(fnm), ExprKind::StructLit(__sl)) =
            (expected, field, &base.kind)
            && let StructLitExpr {
                path,
                ty_args,
                fields,
                base: sl_base,
            } = __sl.as_ref()
        {
            self.check_struct_lit_with_field_hint(
                path,
                ty_args,
                fields,
                sl_base.as_deref(),
                None,
                Some((fnm.as_str(), exp)),
                base.span,
            )?
        } else if let Some(exp) = expected
            && let Some(gid) = {
                let mut cur = base;
                loop {
                    match &cur.kind {
                        ExprKind::Try(inner) => cur = inner,
                        ExprKind::MethodCall(__mc)
                            if let MethodCallExpr {
                                receiver, method, ..
                            } = __mc.as_ref()
                                && matches!(
                                    method.as_str(),
                                    "ok_or" | "ok_or_else" | "unwrap" | "expect"
                                ) =>
                        {
                            cur = receiver;
                        }
                        ExprKind::Match { scrutinee, arms }
                            if arms
                                .iter()
                                .any(|a| matches!(&a.pat.kind, PatKind::Ident { .. })) =>
                        {
                            cur = scrutinee;
                        }
                        _ => break,
                    }
                }
                if let ExprKind::Call { callee, .. } = &cur.kind
                    && let ExprKind::Path { segs, args: __pa } = &callee.kind
                    && segs.len() >= 2
                    && (__pa.parent_ty_args().is_empty()
                        || __pa
                            .parent_ty_args()
                            .iter()
                            .any(|ga| matches!(ga, GenericArg::Type(t) if type_expr_has_infer(t))))
                {
                    self.sema
                        .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                } else if let ExprKind::MethodCall(__mc) = &cur.kind
                    && let MethodCallExpr { ty_args, .. } = __mc.as_ref()
                    && ty_args.len() == 1
                    && let GenericArg::Type(TypeExpr {
                        kind: TypeExprKind::Path { segs, args },
                        ..
                    }) = &ty_args[0]
                    && args
                        .iter()
                        .any(|ga| matches!(ga, GenericArg::Type(t) if type_expr_has_infer(t)))
                {
                    self.sema.resolve_generic_type_path(segs, self.mod_id)
                } else {
                    None
                }
            }
        {
            let eff_gid = self.unwrap_generic_type_alias(gid);
            let tpl = self.sema.generic_types[eff_gid.0 as usize].clone();
            let field_te_opt = match (&tpl.kind, field) {
                (GenericTypeKind::Struct(sd), FieldName::Index(idx)) => match &sd.kind {
                    StructKind::Tuple(tfs) => tfs.get(*idx as usize).map(|f| f.ty.clone()),
                    _ => None,
                },
                (GenericTypeKind::Struct(sd), FieldName::Named(fnm)) => match &sd.kind {
                    StructKind::Named(nfs) => {
                        nfs.iter().find(|f| f.name == *fnm).map(|f| f.ty.clone())
                    }
                    _ => None,
                },
                _ => None,
            };
            let base_exp = if let Some(fte) = field_te_opt {
                let mut inf_t = BTreeMap::new();
                let mut inf_c = BTreeMap::new();
                self.sema.unify_type_expr(
                    &fte,
                    exp,
                    &tpl.generics,
                    &mut inf_t,
                    &mut inf_c,
                    tpl.mod_id,
                    None,
                );
                self.finalize_generic_bindings(
                    &tpl.name,
                    &tpl.generics,
                    &inf_t,
                    &inf_c,
                    tpl.mod_id,
                    span,
                )
                .ok()
                .and_then(|(_, margs)| {
                    self.sema
                        .instantiate_generic_type_mono(eff_gid, margs, span)
                        .ok()
                })
            } else {
                None
            };
            self.check_expr(base, base_exp)?
        } else if let (Some(exp), FieldName::Named(fnm)) = (expected, field)
            && fnm == "await"
            && let ExprKind::Call { callee, args } = &base.kind
            && args.len() == 1
            && matches!(args[0].kind, ExprKind::Closure { .. })
            && let ExprKind::Path { segs, args: __pa } = &callee.kind
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
            && segs.last().map(String::as_str) == Some("poll_fn")
            && !matches!(
                self.sema.types.get(exp),
                TypeKind::Enum(et)
                    if et.variants.iter().any(|v| v.name == "Err" && v.fields.len() == 1 && v.fields[0].ty == TY_UNIT)
            )
            && let Some(poll_gid) = self.sema.core_poll_gid()
            && let Ok(poll_exp) =
                self.sema
                    .instantiate_generic_type_mono(poll_gid, vec![MonoArg::Type(exp)], span)
        {
            let saved_csig = self.expected_closure_sig.clone();
            self.expected_closure_sig = Some((Vec::new(), Some(poll_exp)));
            let res = self.check_expr(base, None);
            self.expected_closure_sig = saved_csig;
            res?
        } else if let FieldName::Named(fnm) = field
            && fnm == "await"
            && let ExprKind::Call { callee, args } = &base.kind
            && args.is_empty()
            && let ExprKind::Path { segs, args: __pa } = &callee.kind
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
            && segs.last().map(String::as_str) == Some("pending")
            && let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id)
        {
            if let Some(exp) = expected
                && exp != TY_NEVER
                && let Some(pend_gid) = self.sema.generic_fns[gfid.0 as usize]
                    .decl
                    .ret
                    .as_ref()
                    .and_then(|rt| match &rt.kind {
                        TypeExprKind::Path { segs: rsegs, .. } => {
                            let fmod = self.sema.generic_fns[gfid.0 as usize].mod_id;
                            self.sema
                                .resolve_generic_type_path(rsegs, fmod)
                                .map(|g| self.unwrap_generic_type_alias(g))
                        }
                        _ => None,
                    })
                    .or_else(|| {
                        self.sema.resolve_generic_type_path(
                            &[
                                String::new(),
                                String::from("core"),
                                String::from("future"),
                                String::from("Pending"),
                            ],
                            self.mod_id,
                        )
                    })
                && let Ok(pend_exp) = self.sema.instantiate_generic_type_mono(
                    pend_gid,
                    vec![MonoArg::Type(exp)],
                    span,
                )
            {
                self.check_expr(base, Some(pend_exp))?
            } else {
                let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
                let never_arg = [GenericArg::Type(TypeExpr {
                    kind: TypeExprKind::Never,
                    span,
                })];
                self.call_generic_fn_or_method(
                    MonoFnKey::Free(gfid),
                    tpl.mod_id,
                    tpl.file,
                    None,
                    &[],
                    None,
                    &tpl.decl,
                    &tpl.attrs,
                    &never_arg,
                    None,
                    args,
                    None,
                    base.span,
                )?
            }
        } else if let (Some(exp), FieldName::Named(fnm)) = (expected, field)
            && fnm == "await"
            && let ExprKind::Async(__ae) = &base.kind
            && let AsyncExpr {
                is_move,
                ret,
                body,
                capture_all_locals,
            } = __ae.as_ref()
        {
            self.check_async_expr_with_out(
                *is_move,
                ret.as_deref(),
                body,
                *capture_all_locals,
                None,
                Some(exp),
                base.span,
            )?
        } else if let (Some(exp), FieldName::Named(fnm)) = (expected, field)
            && fnm == "await"
        {
            let saved_rfo = self.arg_future_output;
            self.arg_future_output = Some(exp);
            let res = self.check_expr(base, None);
            self.arg_future_output = saved_rfo;
            res?
        } else {
            self.check_expr(base, None)?
        };
        self.check_field_on_hir(hb, base.span, field, false, span)
    }

    pub(in super::super) fn check_field_on_hir(
        &mut self,
        mut hb: HirExpr,
        base_span: Span,
        field: &FieldName,
        mutable: bool,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        // Check `.await` before erroring when no field named `await` exists on the value.
        if let FieldName::Named(ref fnm) = *field
            && fnm == "await"
        {
            let has_await_field = match self.sema.types.get(hb.ty) {
                TypeKind::Struct(st) => st.fields.iter().any(|f| f.name == "await"),
                TypeKind::Union(ut) => ut.fields.iter().any(|f| f.name == "await"),
                _ => false,
            };
            if !has_await_field {
                if self.in_async {
                    return self.check_await_expr(hb, span);
                }
                if let Some(cm) = self.sema.core_mod_id
                    && let Some(&fmod) = self.sema.modules[cm].submodules.get("future")
                    && let Some(&gfid) = self.sema.modules[fmod].generic_fns.get("__await")
                {
                    let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
                    let mut inf_types = BTreeMap::new();
                    inf_types.insert(String::from("F"), hb.ty);
                    let fut_ty = hb.ty;
                    let fid = self.sema.instantiate_mono_fn(
                        MonoFnKey::Free(gfid),
                        vec![MonoArg::Type(fut_ty)],
                        tpl.mod_id,
                        tpl.file,
                        None,
                        &tpl.decl,
                        &tpl.attrs,
                        SubstEnv {
                            types: inf_types,
                            ..SubstEnv::default()
                        },
                        span,
                    )?;
                    let ret_ty = self.sema.fn_sigs[fid.0 as usize].ret;
                    return Ok(HirExpr {
                        kind: HirExprKind::CallDirect {
                            callee: fid,
                            args: vec![hb],
                        },
                        ty: ret_ty,
                        span,
                    });
                }
            }
        }
        // Auto-deref through references `&T` / `&mut T`, `Box<T>`, `Rc<T>`, `Arc<T>`.
        let is_internal_ptr = matches!(
            field,
            FieldName::Named(n) if n == "__ptr" || n == "__rc_ptr" || n == "__arc_ptr"
        );
        loop {
            if let TypeKind::Ref { inner, .. } = self.sema.types.get(hb.ty) {
                if self.sema.types.is_unsized(*inner)
                    && !matches!(self.sema.types.get(*inner), TypeKind::Struct(_))
                {
                    break;
                }
                let inner = *inner;
                hb = HirExpr {
                    kind: HirExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: Box::new(hb),
                    },
                    ty: inner,
                    span: base_span,
                };
                continue;
            }
            if !is_internal_ptr {
                if let Some(box_in) = self.sema.box_inner_ty(hb.ty)
                    && (!self.sema.types.is_unsized(box_in)
                        || matches!(self.sema.types.get(box_in), TypeKind::Struct(_)))
                {
                    let ptr_ty = self.sema.types.intern_ptr(true, box_in);
                    let ptr_expr = HirExpr {
                        kind: HirExprKind::Field {
                            base: Box::new(hb),
                            field_idx: 0,
                            offset: 0,
                            is_packed: false,
                        },
                        ty: ptr_ty,
                        span: base_span,
                    };
                    hb = HirExpr {
                        kind: HirExprKind::Unary {
                            op: UnaryOp::Deref,
                            expr: Box::new(ptr_expr),
                        },
                        ty: box_in,
                        span: base_span,
                    };
                    continue;
                }
                if let Some(rc_in) = self.sema.rc_inner_ty(hb.ty)
                    && let TypeKind::Struct(st) = self.sema.types.get(hb.ty).clone()
                    && let Some(rc_ptr_f) = st.fields.first()
                    && let Some(inner_box_ty) = self.sema.types.deref_inner(rc_ptr_f.ty)
                    && let TypeKind::Struct(ib) = self.sema.types.get(inner_box_ty).clone()
                    && let Some((val_idx, val_field)) = ib
                        .fields
                        .iter()
                        .enumerate()
                        .find(|(_, f)| f.name == "value")
                {
                    let ptr_expr = HirExpr {
                        kind: HirExprKind::Field {
                            base: Box::new(hb),
                            field_idx: 0,
                            offset: 0,
                            is_packed: false,
                        },
                        ty: rc_ptr_f.ty,
                        span: base_span,
                    };
                    let deref_box = HirExpr {
                        kind: HirExprKind::Unary {
                            op: UnaryOp::Deref,
                            expr: Box::new(ptr_expr),
                        },
                        ty: inner_box_ty,
                        span: base_span,
                    };
                    hb = HirExpr {
                        kind: HirExprKind::Field {
                            base: Box::new(deref_box),
                            field_idx: val_idx,
                            offset: val_field.offset,
                            is_packed: false,
                        },
                        ty: rc_in,
                        span: base_span,
                    };
                    continue;
                }
            }
            break;
        }
        let mut deref_steps = 0usize;
        loop {
            match self.sema.types.get(hb.ty).clone() {
                TypeKind::Ref { inner, .. }
                    if !self.sema.types.is_unsized(inner)
                        || matches!(self.sema.types.get(inner), TypeKind::Struct(_)) =>
                {
                    hb = HirExpr {
                        kind: HirExprKind::Unary {
                            op: UnaryOp::Deref,
                            expr: Box::new(hb),
                        },
                        ty: inner,
                        span: base_span,
                    };
                    continue;
                }
                TypeKind::Struct(st) => {
                    let target_name = match field {
                        FieldName::Named(n) => n.clone(),
                        FieldName::Index(i) => format!("{i}"),
                    };
                    if let Some((idx, fi)) = st
                        .fields
                        .iter()
                        .enumerate()
                        .find(|(_, f)| f.name == target_name)
                    {
                        // If a foreign newtype struct (e.g. `zeroize::Zeroizing<T>(T)`) has a
                        // private field at `idx` and implements `Deref`, auto-deref through it
                        // rather than hijacking access to the inner type's field (e.g. `.0`).
                        let is_foreign_private = self
                            .sema
                            .mono_type_origin
                            .get(&hb.ty)
                            .is_some_and(|&(gid, _)| {
                                let tpl = &self.sema.generic_types[gid.0 as usize];
                                let field_is_private = match &tpl.kind {
                                    GenericTypeKind::Struct(sd) => match &sd.kind {
                                        StructKind::Tuple(tfs) => {
                                            tfs.get(idx).is_some_and(|f| f.vis == Vis::Private)
                                        }
                                        StructKind::Named(nfs) => nfs
                                            .iter()
                                            .find(|f| f.name == target_name)
                                            .is_some_and(|f| f.vis == Vis::Private),
                                        StructKind::Unit => false,
                                    },
                                    _ => false,
                                };
                                if !field_is_private {
                                    return false;
                                }
                                let mut cur_m = self.mod_id;
                                loop {
                                    if cur_m == tpl.mod_id {
                                        return false;
                                    }
                                    match self.sema.modules[cur_m].parent {
                                        Some(p) => cur_m = p,
                                        None => return true,
                                    }
                                }
                            });
                        if is_foreign_private && deref_steps < 4 {
                            let allow_mut = mutable && self.hir_place_is_mutable(&hb);
                            if let Some((dref_call, target_ty)) =
                                self.try_call_deref_trait(hb.clone(), allow_mut, base_span)?
                                && (!self.sema.types.is_unsized(target_ty)
                                    || matches!(
                                        self.sema.types.get(target_ty),
                                        TypeKind::Struct(_)
                                    ))
                            {
                                deref_steps += 1;
                                hb = HirExpr {
                                    kind: HirExprKind::Unary {
                                        op: UnaryOp::Deref,
                                        expr: Box::new(dref_call),
                                    },
                                    ty: target_ty,
                                    span: base_span,
                                };
                                continue;
                            }
                        }
                        return Ok(HirExpr {
                            kind: HirExprKind::Field {
                                base: Box::new(hb),
                                field_idx: idx,
                                offset: fi.offset,
                                is_packed: st.repr.packed.is_some(),
                            },
                            ty: fi.ty,
                            span,
                        });
                    }
                    if !is_internal_ptr && deref_steps < 12 {
                        if let Some(box_in) = self.sema.box_inner_ty(hb.ty)
                            && (!self.sema.types.is_unsized(box_in)
                                || matches!(self.sema.types.get(box_in), TypeKind::Struct(_)))
                        {
                            let ptr_ty = self.sema.types.intern_ptr(true, box_in);
                            let ptr_expr = HirExpr {
                                kind: HirExprKind::Field {
                                    base: Box::new(hb),
                                    field_idx: 0,
                                    offset: 0,
                                    is_packed: false,
                                },
                                ty: ptr_ty,
                                span: base_span,
                            };
                            hb = HirExpr {
                                kind: HirExprKind::Unary {
                                    op: UnaryOp::Deref,
                                    expr: Box::new(ptr_expr),
                                },
                                ty: box_in,
                                span: base_span,
                            };
                            deref_steps += 1;
                            continue;
                        }
                        if let Some(rc_in) = self.sema.rc_inner_ty(hb.ty)
                            && let Some(rc_ptr_f) = st.fields.first()
                            && let Some(inner_box_ty) = self.sema.types.deref_inner(rc_ptr_f.ty)
                            && let TypeKind::Struct(ib) = self.sema.types.get(inner_box_ty).clone()
                            && let Some((val_idx, val_field)) = ib
                                .fields
                                .iter()
                                .enumerate()
                                .find(|(_, f)| f.name == "value")
                        {
                            let ptr_expr = HirExpr {
                                kind: HirExprKind::Field {
                                    base: Box::new(hb),
                                    field_idx: 0,
                                    offset: 0,
                                    is_packed: false,
                                },
                                ty: rc_ptr_f.ty,
                                span: base_span,
                            };
                            let deref_box = HirExpr {
                                kind: HirExprKind::Unary {
                                    op: UnaryOp::Deref,
                                    expr: Box::new(ptr_expr),
                                },
                                ty: inner_box_ty,
                                span: base_span,
                            };
                            hb = HirExpr {
                                kind: HirExprKind::Field {
                                    base: Box::new(deref_box),
                                    field_idx: val_idx,
                                    offset: val_field.offset,
                                    is_packed: false,
                                },
                                ty: rc_in,
                                span: base_span,
                            };
                            deref_steps += 1;
                            continue;
                        }
                    }
                    let allow_mut = mutable && self.hir_place_is_mutable(&hb);
                    if deref_steps < 12
                        && let Some((dref_call, target_ty)) =
                            self.try_call_deref_trait(hb.clone(), allow_mut, base_span)?
                        && (!self.sema.types.is_unsized(target_ty)
                            || matches!(self.sema.types.get(target_ty), TypeKind::Struct(_)))
                    {
                        deref_steps += 1;
                        hb = HirExpr {
                            kind: HirExprKind::Unary {
                                op: UnaryOp::Deref,
                                expr: Box::new(dref_call),
                            },
                            ty: target_ty,
                            span: base_span,
                        };
                        continue;
                    }
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        format!("no field `{target_name}` on struct `{}`", st.name),
                    ));
                }
                TypeKind::Union(ut) => {
                    let FieldName::Named(n) = field else {
                        return Err(RustError::new(
                            Phase::Sema,
                            span,
                            "union fields must be accessed by name",
                        ));
                    };
                    let Some((idx, fi)) = ut.fields.iter().enumerate().find(|(_, f)| f.name == *n)
                    else {
                        return Err(RustError::new(
                            Phase::Sema,
                            span,
                            format!("no field `{n}` on union `{}`", ut.name),
                        ));
                    };
                    return Ok(HirExpr {
                        kind: HirExprKind::UnionField {
                            base: Box::new(hb),
                            field_idx: idx,
                        },
                        ty: fi.ty,
                        span,
                    });
                }
                TypeKind::Tuple(tt) => {
                    let FieldName::Index(idx) = field else {
                        return Err(RustError::new(
                            Phase::Sema,
                            span,
                            "tuple elements must be accessed by integer index",
                        ));
                    };
                    let i = *idx as usize;
                    if i >= tt.elems.len() {
                        return Err(RustError::new(
                            Phase::Sema,
                            span,
                            format!(
                                "tuple index {i} out of bounds for tuple of length {}",
                                tt.elems.len()
                            ),
                        ));
                    }
                    return Ok(HirExpr {
                        kind: HirExprKind::Field {
                            base: Box::new(hb),
                            field_idx: i,
                            offset: tt.offsets[i],
                            is_packed: false,
                        },
                        ty: tt.elems[i],
                        span,
                    });
                }
                _ => {
                    let allow_mut = mutable && self.hir_place_is_mutable(&hb);
                    if deref_steps < 12
                        && let Some((dref_call, target_ty)) =
                            self.try_call_deref_trait(hb.clone(), allow_mut, base_span)?
                        && (!self.sema.types.is_unsized(target_ty)
                            || matches!(self.sema.types.get(target_ty), TypeKind::Struct(_)))
                    {
                        deref_steps += 1;
                        hb = HirExpr {
                            kind: HirExprKind::Unary {
                                op: UnaryOp::Deref,
                                expr: Box::new(dref_call),
                            },
                            ty: target_ty,
                            span: base_span,
                        };
                        continue;
                    }
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        format!(
                            "field access on non-aggregate type `{}`",
                            self.sema.types.type_name(hb.ty)
                        ),
                    ));
                }
            }
        }
    }

    pub(super) fn check_range_value_expr(
        &mut self,
        start: Option<&Expr>,
        end: Option<&Expr>,
        inclusive: bool,
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let Some(core_mod) = self.sema.core_mod_id else {
            return Err(RustError::new(
                Phase::Sema,
                span,
                "range expression requires core library",
            ));
        };
        let Some(&ops_mod) = self.sema.modules[core_mod].submodules.get("ops") else {
            return Err(RustError::new(
                Phase::Sema,
                span,
                "missing `core::ops` for range expression",
            ));
        };
        let exp_idx = expected.and_then(|et| {
            if let Some((gid, args)) = self.sema.mono_type_origin.get(&et)
                && matches!(
                    self.sema.generic_types[gid.0 as usize].name.as_str(),
                    "Range" | "RangeInclusive" | "RangeFrom" | "RangeTo" | "RangeToInclusive"
                )
                && let Some(MonoArg::Type(t)) = args.first()
            {
                Some(*t)
            } else if et == TY_USIZE {
                Some(TY_USIZE)
            } else {
                None
            }
        });
        match (start, end, inclusive) {
            (None, None, false) => {
                let rf_ty = *self.sema.modules[ops_mod]
                    .types
                    .get("RangeFull")
                    .ok_or_else(|| RustError::new(Phase::Sema, span, "missing RangeFull"))?;
                Ok(HirExpr {
                    kind: HirExprKind::StructInit { fields: Vec::new() },
                    ty: rf_ty,
                    span,
                })
            }
            (Some(s), Some(e), inc) => {
                let s_needs = is_untyped_num_lit(s) || expr_needs_inference_hint(s);
                let e_needs = is_untyped_num_lit(e) || expr_needs_inference_hint(e);
                let check_end_first = exp_idx.is_none()
                    && ((is_untyped_num_lit(s) && !is_untyped_num_lit(e)) || (s_needs && !e_needs));
                let (hs, he, ity) = if check_end_first {
                    let he = self.check_expr(e, None)?;
                    let ity = he.ty;
                    let hs = self.check_expr(s, Some(ity))?;
                    let hs = self.coerce_expr(hs, ity)?;
                    (hs, he, ity)
                } else {
                    let hs = self.check_expr(s, exp_idx)?;
                    let ity = hs.ty;
                    let he = self.check_expr(e, Some(ity))?;
                    let he = self.coerce_expr(he, ity)?;
                    (hs, he, ity)
                };
                let gname = if inc { "RangeInclusive" } else { "Range" };
                let gid = *self.sema.modules[ops_mod]
                    .generic_types
                    .get(gname)
                    .ok_or_else(|| RustError::new(Phase::Sema, span, "missing Range type"))?;
                let rty =
                    self.sema
                        .instantiate_generic_type_mono(gid, vec![MonoArg::Type(ity)], span)?;
                let mut fields = vec![(0, hs), (1, he)];
                if inc {
                    fields.push((
                        2,
                        HirExpr {
                            kind: HirExprKind::BoolLit(false),
                            ty: TY_BOOL,
                            span,
                        },
                    ));
                }
                Ok(HirExpr {
                    kind: HirExprKind::StructInit { fields },
                    ty: rty,
                    span,
                })
            }
            (Some(s), None, false) => {
                let hs = self.check_expr(s, exp_idx)?;
                let ity = hs.ty;
                let gid = *self.sema.modules[ops_mod]
                    .generic_types
                    .get("RangeFrom")
                    .ok_or_else(|| RustError::new(Phase::Sema, span, "missing RangeFrom"))?;
                let rty =
                    self.sema
                        .instantiate_generic_type_mono(gid, vec![MonoArg::Type(ity)], span)?;
                Ok(HirExpr {
                    kind: HirExprKind::StructInit {
                        fields: vec![(0, hs)],
                    },
                    ty: rty,
                    span,
                })
            }
            (None, Some(e), inc) => {
                let he = self.check_expr(e, exp_idx)?;
                let ity = he.ty;
                let gname = if inc { "RangeToInclusive" } else { "RangeTo" };
                let gid = *self.sema.modules[ops_mod]
                    .generic_types
                    .get(gname)
                    .ok_or_else(|| RustError::new(Phase::Sema, span, "missing RangeTo type"))?;
                let rty =
                    self.sema
                        .instantiate_generic_type_mono(gid, vec![MonoArg::Type(ity)], span)?;
                Ok(HirExpr {
                    kind: HirExprKind::StructInit {
                        fields: vec![(0, he)],
                    },
                    ty: rty,
                    span,
                })
            }
            _ => Err(RustError::new(
                Phase::Sema,
                span,
                "invalid inclusive range without end bound",
            )),
        }
    }

    /// Infer a common expected type across `if / else if / else` branches when
    /// `expected` is `None`:
    /// 1) Sibling `Ok(v)` / `Err(e)` branches -> `Result<V, E>` (e.g. `syscall!`).
    /// 2) Sibling tuple branches with complementary `None` / `Vec::new()` slots
    ///    -> `(T0, T1, ...)` (e.g. `(None, text)` vs `(Some(patch), text)`).
    pub(in super::super) fn instantiate_collect_container(
        &mut self,
        tgid: GenericTypeId,
        elem_ty: TypeId,
        span: Span,
    ) -> Option<TypeId> {
        let eff_tgid = self.unwrap_generic_type_alias(tgid);
        let eff_name = self.sema.generic_types[eff_tgid.0 as usize].name.clone();
        let (tmod, tgens) = {
            let tpl = &self.sema.generic_types[tgid.0 as usize];
            (tpl.mod_id, tpl.generics.clone())
        };
        let is_map = matches!(
            eff_name.as_str(),
            "BTreeMap" | "HashMap" | "IndexMap" | "UnordMap"
        );
        let mut margs = if is_map {
            let TypeKind::Tuple(tt) = self.sema.types.get(elem_ty) else {
                return None;
            };
            if tt.elems.len() != 2 {
                return None;
            }
            vec![MonoArg::Type(tt.elems[0]), MonoArg::Type(tt.elems[1])]
        } else if matches!(eff_name.as_str(), "Box" | "Rc" | "Arc") {
            let slice_ty = self.sema.types.intern_slice(elem_ty);
            vec![MonoArg::Type(slice_ty)]
        } else {
            vec![MonoArg::Type(elem_ty)]
        };
        let skip_n = margs.len();
        for gp in tgens.iter().skip(skip_n) {
            if let GenericParam::Type(__tp) = gp
                && let TypeGenericParam {
                    default: Some(def_te),
                    ..
                } = __tp.as_ref()
                && let Ok(dt) = self.sema.resolve_type(def_te, tmod, None)
            {
                margs.push(MonoArg::Type(dt));
            } else {
                return None;
            }
        }
        self.sema
            .instantiate_generic_type_mono(tgid, margs, span)
            .ok()
    }

    pub(super) fn infer_collect_vs_empty_match_ty(
        &mut self,
        items: &[(&Pat, Option<&Block>, &Expr)],
        sty: TypeId,
        span: Span,
    ) -> Option<TypeId> {
        let mut container_gid: Option<GenericTypeId> = None;
        let mut collect_elem: Option<TypeId> = None;
        for &(pat, blk_opt, expr_item) in items {
            if container_gid.is_none()
                && let Some(gid) = self.extract_unannotated_ctor_gid(expr_item)
                && matches!(
                    self.sema.generic_types[gid.0 as usize].name.as_str(),
                    "Vec"
                        | "HashSet"
                        | "BTreeSet"
                        | "VecDeque"
                        | "BinaryHeap"
                        | "IndexSet"
                        | "UnordSet"
                        | "BTreeMap"
                        | "HashMap"
                        | "IndexMap"
                )
            {
                container_gid = Some(gid);
            }
            if collect_elem.is_none()
                && let ExprKind::MethodCall(__mc) = &expr_item.kind
                && let MethodCallExpr {
                    receiver,
                    method,
                    ty_args,
                    args,
                } = __mc.as_ref()
                && method == "collect"
                && ty_args.is_empty()
                && args.is_empty()
            {
                let mark = self.hint_env.len();
                self.push_pat_hint_bindings(pat, sty, "");
                if let Some(b) = blk_opt {
                    for st in &b.stmts {
                        if let StmtKind::Let(__ls) = &st.kind
                            && let LetStmt { pat, ty, init, .. } = __ls.as_ref()
                        {
                            let bty = ty
                                .as_ref()
                                .filter(|te| !type_expr_has_infer(te))
                                .and_then(|te| {
                                    self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                                })
                                .or_else(|| {
                                    init.as_ref().and_then(|ie| self.quick_infer_expr_ty(ie))
                                });
                            if let Some(bt) = bty {
                                self.push_pat_hint_bindings(pat, bt, "");
                            }
                        }
                    }
                }
                collect_elem = self.infer_for_iter_elem_ty(receiver, false);
                self.hint_env.truncate(mark);
            }
        }
        let (tgid, et) = (container_gid?, collect_elem?);
        self.instantiate_collect_container(tgid, et, span)
    }

    pub(super) fn infer_if_branches_expected(
        &mut self,
        then_blk: &Block,
        else_expr: &Expr,
        span: Span,
    ) -> Option<TypeId> {
        self.infer_if_branches_expected_with_seed(then_blk, else_expr, &[], span)
    }

    pub(in super::super) fn infer_if_branches_expected_with_seed(
        &mut self,
        then_blk: &Block,
        else_expr: &Expr,
        seed_slots: &[Option<TypeId>],
        span: Span,
    ) -> Option<TypeId> {
        self.infer_if_branches_expected_with_seed_cond(None, then_blk, else_expr, seed_slots, span)
    }

    pub(super) fn infer_if_branches_expected_with_seed_cond(
        &mut self,
        outer_let_cond: Option<&Expr>,
        then_blk: &Block,
        else_expr: &Expr,
        seed_slots: &[Option<TypeId>],
        span: Span,
    ) -> Option<TypeId> {
        #[derive(Clone, Copy)]
        enum BranchEnv<'b> {
            Stmts(&'b [Stmt]),
            IfLet(&'b Pat, &'b Expr),
            IfCond(&'b Expr),
            ShadowCond(&'b Expr),
            MapParam(&'b Pat, &'b Expr),
        }
        fn collect_branches<'b>(
            envs: Vec<BranchEnv<'b>>,
            expr: &'b Expr,
            out: &mut Vec<(Vec<BranchEnv<'b>>, &'b Expr)>,
            depth: usize,
        ) {
            if depth >= 8 {
                out.push((envs, expr));
                return;
            }
            match &expr.kind {
                ExprKind::Block { block, .. } => {
                    if let Some(t) = block.tail.as_deref() {
                        let mut next = envs;
                        if !block.stmts.is_empty() {
                            next.push(BranchEnv::Stmts(&block.stmts));
                        }
                        collect_branches(next, t, out, depth + 1);
                    }
                }
                ExprKind::If {
                    cond,
                    then_blk: tb,
                    else_expr: Some(ee),
                    ..
                } => {
                    if let Some(t) = tb.tail.as_deref() {
                        let mut next = envs.clone();
                        if expr_contains_let(cond) {
                            next.push(BranchEnv::IfCond(cond));
                        }
                        if !tb.stmts.is_empty() {
                            next.push(BranchEnv::Stmts(&tb.stmts));
                        }
                        collect_branches(next, t, out, depth + 1);
                    }
                    collect_branches(envs, ee, out, depth + 1);
                }
                ExprKind::IfLet(__il)
                    if let IfLetExpr {
                        pat,
                        scrutinee,
                        then_blk: tb,
                        else_expr: Some(ee),
                    } = __il.as_ref() =>
                {
                    if let Some(t) = tb.tail.as_deref() {
                        let mut next = envs.clone();
                        next.push(BranchEnv::IfLet(pat, scrutinee));
                        if !tb.stmts.is_empty() {
                            next.push(BranchEnv::Stmts(&tb.stmts));
                        }
                        collect_branches(next, t, out, depth + 1);
                    }
                    collect_branches(envs, ee, out, depth + 1);
                }
                ExprKind::Try(inner)
                    if let ExprKind::MethodCall(__mc) = &inner.kind
                        && let MethodCallExpr {
                            receiver,
                            method,
                            args,
                            ..
                        } = __mc.as_ref()
                        && method == "map"
                        && args.len() == 1
                        && let ExprKind::Closure { params, body, .. } = &args[0].kind
                        && params.len() == 1 =>
                {
                    let mut next = envs;
                    next.push(BranchEnv::MapParam(&params[0].pat, receiver));
                    collect_branches(next, body, out, depth + 1);
                }
                _ => out.push((envs, expr)),
            }
        }
        let mut branches: Vec<(Vec<BranchEnv<'_>>, &Expr)> = Vec::new();
        if let Some(t) = then_blk.tail.as_deref() {
            let init_envs = if then_blk.stmts.is_empty() {
                Vec::new()
            } else {
                vec![BranchEnv::Stmts(then_blk.stmts.as_slice())]
            };
            collect_branches(init_envs, t, &mut branches, 0);
        }
        let else_init_envs = match outer_let_cond {
            Some(c) => vec![BranchEnv::ShadowCond(c)],
            None => Vec::new(),
        };
        collect_branches(else_init_envs, else_expr, &mut branches, 0);
        // Filter out unconditionally diverging branches (`return ...`, `break`, `continue`).
        let live: Vec<(Vec<BranchEnv<'_>>, &Expr)> = branches
            .into_iter()
            .filter(|(_, e)| {
                !matches!(
                    e.kind,
                    ExprKind::Return { .. }
                        | ExprKind::Break { .. }
                        | ExprKind::Continue { .. }
                        | ExprKind::Panic(_)
                )
            })
            .collect();
        if live.len() < 2 {
            return None;
        }

        // Helper to push local `let` and `if let` types from a branch's statements into `hint_env`.
        fn push_branch_lets(this: &mut BodyChecker<'_>, envs: &[BranchEnv<'_>]) {
            for &env in envs {
                match env {
                    BranchEnv::IfLet(pat, scrutinee) => {
                        if let Some(sty) = this.quick_infer_expr_ty(scrutinee) {
                            this.push_pat_hint_bindings(pat, sty, "");
                        }
                    }
                    BranchEnv::IfCond(cond) => {
                        this.push_cond_let_bindings(cond, "");
                    }
                    BranchEnv::ShadowCond(cond) => {
                        fn shadow_cond_lets(this: &mut BodyChecker<'_>, c: &Expr) {
                            match &c.kind {
                                ExprKind::Let { pat, .. } => {
                                    this.push_pat_shadow_none(pat, "");
                                }
                                ExprKind::Binary {
                                    op: BinOpKind::LogAnd,
                                    lhs,
                                    rhs,
                                } => {
                                    shadow_cond_lets(this, lhs);
                                    shadow_cond_lets(this, rhs);
                                }
                                _ => {}
                            }
                        }
                        shadow_cond_lets(this, cond);
                    }
                    BranchEnv::MapParam(pat, recv) => {
                        if let Some(rty) = this.quick_infer_expr_ty(recv)
                            && let TypeKind::Enum(et) = this.sema.types.get(rty).clone()
                            && let Some(ok_v) = et.variants.iter().find(|v| {
                                matches!(v.name.as_str(), "Ok" | "Some") && v.fields.len() == 1
                            })
                        {
                            this.push_pat_hint_bindings(pat, ok_v.fields[0].ty, "");
                        }
                    }
                    BranchEnv::Stmts(stmts) => {
                        for st in stmts {
                            if let StmtKind::Let(__ls) = &st.kind
                                && let LetStmt { pat, ty, init, .. } = __ls.as_ref()
                            {
                                let bty = ty
                                    .as_ref()
                                    .filter(|te| !type_expr_has_infer(te))
                                    .and_then(|te| {
                                        this.sema.resolve_type(te, this.mod_id, this.self_ty).ok()
                                    })
                                    .or_else(|| {
                                        init.as_ref().and_then(|ie| {
                                            let is_untyped_vec = matches!(
                                                &ie.kind,
                                                ExprKind::Block { block: vb, .. }
                                                    if vb.tail.as_deref().is_some_and(|t| {
                                                        super::super::is_var_path(t, "__v")
                                                            || super::super::is_var_path(t, "__vec_lit")
                                                            || super::super::is_var_path(t, "__vec_buf")
                                                    })
                                            )
                                                && super::super::ast_util::expr_has_untyped_num_lit(ie);
                                            if is_untyped_vec {
                                                None
                                            } else {
                                                this.quick_infer_expr_ty_ex(ie, false)
                                            }
                                        })
                                    });
                                if let Some(bt) = bty {
                                    this.push_pat_hint_bindings(pat, bt, "");
                                } else {
                                    this.push_pat_shadow_none(pat, "");
                                }
                            }
                        }
                    }
                }
            }
        }

        // Case 0: One branch needs an inference hint (e.g. `.sum()`, `.collect()`,
        // untyped int, or local `let v = expr?; ... v`) while another sibling branch
        // has a concrete inferrable type.
        let branch_tail_needs_hint =
            |this: &mut Self, stmt_lists: &[BranchEnv<'_>], tail: &Expr| -> bool {
                if expr_needs_inference_hint(tail) || this.expr_has_unbound_generic_ret(tail) {
                    return true;
                }
                if let ExprKind::Path { segs, args: __pa } = &tail.kind
                    && segs.len() == 1
                    && __pa.parent_ty_args().is_empty()
                    && __pa.ty_args().is_empty()
                {
                    let tname = &segs[0];
                    for &env in stmt_lists.iter().rev() {
                        let BranchEnv::Stmts(stmts) = env else {
                            continue;
                        };
                        for st in stmts.iter().rev() {
                            if let StmtKind::Let(__ls) = &st.kind
                                && let LetStmt {
                                    pat:
                                        Pat {
                                            kind:
                                                PatKind::Ident {
                                                    name, subpat: None, ..
                                                },
                                            ..
                                        },
                                    ty: None,
                                    init: Some(ie),
                                    ..
                                } = __ls.as_ref()
                                && name == tname
                            {
                                return expr_needs_inference_hint(ie)
                                    || this.expr_has_unbound_generic_ret(ie);
                            }
                        }
                    }
                }
                false
            };
        if seed_slots.is_empty()
            && live.iter().any(|(s, e)| branch_tail_needs_hint(self, s, e))
            && !matches!(live[0].1.kind, ExprKind::Tuple(_))
        {
            for (stmts, tail) in &live {
                if is_bare_none_path(tail)
                    || is_untyped_int_expr(tail)
                    || is_untyped_float_expr(tail)
                    || super::super::ast_util::expr_has_untyped_num_lit(tail)
                    || branch_tail_needs_hint(self, stmts, tail)
                {
                    continue;
                }
                let mark = self.hint_env.len();
                push_branch_lets(self, stmts);
                let cand = self.quick_infer_expr_ty(tail);
                self.hint_env.truncate(mark);
                if let Some(ct) = cand
                    && !self.sema.types.is_unsized(ct)
                    && !matches!(self.sema.types.get(ct), TypeKind::FnPtr(_))
                    && !self.sema.mono_type_origin.get(&ct).is_some_and(|(og, ma)| {
                        Some(*og) == self.sema.core_option_gid()
                            && matches!(
                                ma.first(),
                                Some(MonoArg::Type(it))
                                    if matches!(self.sema.types.get(*it), TypeKind::FnPtr(_))
                            )
                    })
                {
                    return Some(ct);
                }
            }
            // Combine `iter.collect()` in one branch with `Vec::new()` / `HashSet::new()` in a sibling.
            let mut container_gid: Option<GenericTypeId> = None;
            let mut collect_elem: Option<TypeId> = None;
            for (stmts, tail) in &live {
                if container_gid.is_none()
                    && let Some(gid) = self.extract_unannotated_ctor_gid(tail)
                    && matches!(
                        self.sema.generic_types[gid.0 as usize].name.as_str(),
                        "Vec"
                            | "HashSet"
                            | "BTreeSet"
                            | "VecDeque"
                            | "BinaryHeap"
                            | "IndexSet"
                            | "UnordSet"
                            | "BTreeMap"
                            | "HashMap"
                            | "IndexMap"
                    )
                {
                    container_gid = Some(gid);
                }
                if collect_elem.is_none()
                    && let ExprKind::MethodCall(__mc) = &tail.kind
                    && let MethodCallExpr {
                        receiver,
                        method,
                        ty_args,
                        args,
                    } = __mc.as_ref()
                    && method == "collect"
                    && ty_args.is_empty()
                    && args.is_empty()
                {
                    let mark = self.hint_env.len();
                    push_branch_lets(self, stmts);
                    collect_elem = self.infer_for_iter_elem_ty(receiver, false);
                    self.hint_env.truncate(mark);
                }
            }
            if let (Some(tgid), Some(et)) = (container_gid, collect_elem)
                && let Some(ct) = self.instantiate_collect_container(tgid, et, span)
            {
                return Some(ct);
            }
            if live.iter().any(|(_, e)| is_untyped_int_expr(e))
                && let Some(from_tid) = self.sema.core_trait_id("convert", "From")
            {
                fn collect_into_recvs<'b>(e: &'b Expr, out: &mut Vec<&'b Expr>) {
                    match &e.kind {
                        ExprKind::Block { block, .. } => {
                            if let Some(t) = block.tail.as_deref() {
                                collect_into_recvs(t, out);
                            }
                        }
                        ExprKind::Match { arms, .. } => {
                            for a in arms {
                                collect_into_recvs(&a.body, out);
                            }
                        }
                        ExprKind::If {
                            then_blk,
                            else_expr,
                            ..
                        } => {
                            if let Some(t) = then_blk.tail.as_deref() {
                                collect_into_recvs(t, out);
                            }
                            if let Some(ee) = else_expr.as_deref() {
                                collect_into_recvs(ee, out);
                            }
                        }
                        ExprKind::IfLet(__il) => {
                            let IfLetExpr {
                                then_blk,
                                else_expr,
                                ..
                            } = __il.as_ref();
                            if let Some(t) = then_blk.tail.as_deref() {
                                collect_into_recvs(t, out);
                            }
                            if let Some(ee) = else_expr.as_deref() {
                                collect_into_recvs(ee, out);
                            }
                        }
                        ExprKind::MethodCall(__mc)
                            if let MethodCallExpr {
                                receiver,
                                method,
                                ty_args,
                                args,
                            } = __mc.as_ref()
                                && method == "into"
                                && ty_args.is_empty()
                                && args.is_empty() =>
                        {
                            out.push(receiver);
                        }
                        _ => {}
                    }
                }
                let mut into_recvs = Vec::new();
                for (stmts, tail) in &live {
                    let mark = self.hint_env.len();
                    push_branch_lets(self, stmts);
                    into_recvs.clear();
                    collect_into_recvs(tail, &mut into_recvs);
                    for recv in &into_recvs {
                        if let Some(src_ty) = self.quick_infer_expr_ty(recv)
                            && !self.sema.types.is_int(src_ty)
                            && !self.sema.types.is_float(src_ty)
                        {
                            let mut uniq_int: Option<TypeId> = None;
                            let mut multi = false;
                            for int_ty in [
                                TY_I8, TY_I16, TY_I32, TY_I64, TY_I128, TY_ISIZE, TY_U8, TY_U16,
                                TY_U32, TY_U64, TY_U128, TY_USIZE,
                            ] {
                                if self.sema.type_implements_trait_with_args(
                                    int_ty,
                                    from_tid,
                                    &[src_ty],
                                ) {
                                    if uniq_int.is_some() {
                                        multi = true;
                                        break;
                                    }
                                    uniq_int = Some(int_ty);
                                }
                            }
                            if !multi && let Some(int_ty) = uniq_int {
                                self.hint_env.truncate(mark);
                                return Some(int_ty);
                            }
                        }
                    }
                    self.hint_env.truncate(mark);
                }
            }
        }

        // Case 1: Sibling `Ok(v)` / `Err(e)` branches -> `Result<V, E>`.
        let mut ok_ty: Option<TypeId> = None;
        let mut err_ty: Option<TypeId> = None;
        let mut all_ok_or_err = true;
        for (stmts, tail) in &live {
            let ExprKind::Call { callee, args } = &tail.kind else {
                all_ok_or_err = false;
                break;
            };
            let ExprKind::Path { segs, args: __pa } = &callee.kind else {
                all_ok_or_err = false;
                break;
            };
            let parent_ty_args = __pa.parent_ty_args();
            let ty_args = __pa.ty_args();
            if !parent_ty_args.is_empty() || !ty_args.is_empty() || args.len() != 1 {
                all_ok_or_err = false;
                break;
            }
            let mark = self.hint_env.len();
            push_branch_lets(self, stmts);
            match segs.last().map(String::as_str) {
                Some("Ok") => {
                    if ok_ty.is_none() {
                        ok_ty = self.quick_infer_expr_ty(&args[0]);
                    }
                }
                Some("Err") => {
                    if err_ty.is_none() {
                        err_ty = self.quick_infer_expr_ty(&args[0]);
                    }
                }
                _ => {
                    all_ok_or_err = false;
                }
            }
            self.hint_env.truncate(mark);
            if !all_ok_or_err {
                break;
            }
        }
        if all_ok_or_err
            && let (Some(ot), Some(et)) = (ok_ty, err_ty)
            && let Some(res_gid) = self.sema.core_result_gid()
            && let Ok(rty) = self.sema.instantiate_generic_type_mono(
                res_gid,
                vec![MonoArg::Type(ot), MonoArg::Type(et)],
                span,
            )
        {
            return Some(rty);
        }

        // Case 1b: Sibling 2-variant / 2-generic-param enum constructors
        // (e.g. `Either::Left(a)` / `Either::Right(b)` -> `Either<A, B>`, including
        // when bound to a local `let devices = Either::Left(...); (devices, len)`).
        fn resolve_branch_enum2_tail<'b>(envs: &[BranchEnv<'b>], e: &'b Expr) -> &'b Expr {
            if let ExprKind::Path { segs, args: __pa } = &e.kind
                && segs.len() == 1
                && __pa.parent_ty_args().is_empty()
                && __pa.ty_args().is_empty()
            {
                let vname = &segs[0];
                for &env in envs.iter().rev() {
                    if let BranchEnv::Stmts(stmts) = env {
                        for st in stmts.iter().rev() {
                            if let StmtKind::Let(__ls) = &st.kind
                                && let LetStmt {
                                    pat:
                                        Pat {
                                            kind:
                                                PatKind::Ident {
                                                    name, subpat: None, ..
                                                },
                                            ..
                                        },
                                    init: Some(ie),
                                    ..
                                } = __ls.as_ref()
                                && name == vname
                            {
                                return ie;
                            }
                        }
                    }
                }
            }
            e
        }
        let infer_enum2_across = |this: &mut BodyChecker<'_>,
                                  entries: &[(&[BranchEnv<'_>], &Expr)]|
         -> Option<TypeId> {
            let mut enum2_gid: Option<GenericTypeId> = None;
            let mut enum2_args: [Option<TypeId>; 2] = [None, None];
            for &(envs, raw_expr) in entries {
                let target = resolve_branch_enum2_tail(envs, raw_expr);
                let ExprKind::Call { callee, args } = &target.kind else {
                    return None;
                };
                let ExprKind::Path { segs, args: __pa } = &callee.kind else {
                    return None;
                };
                let parent_ty_args = __pa.parent_ty_args();
                let ty_args = __pa.ty_args();
                if !parent_ty_args.is_empty() || !ty_args.is_empty() || args.len() != 1 {
                    return None;
                }
                let (egid, vidx) = this
                    .sema
                    .resolve_generic_enum_variant_path(segs, this.mod_id)?;
                if vidx >= 2 || this.sema.generic_types[egid.0 as usize].generics.len() != 2 {
                    return None;
                }
                if let Some(prev) = enum2_gid {
                    if prev != egid {
                        return None;
                    }
                } else {
                    enum2_gid = Some(egid);
                }
                if enum2_args[vidx].is_none() {
                    let mark = this.hint_env.len();
                    push_branch_lets(this, envs);
                    enum2_args[vidx] = this.quick_infer_expr_ty(&args[0]);
                    this.hint_env.truncate(mark);
                }
            }
            let (Some(egid), Some(t0), Some(t1)) = (enum2_gid, enum2_args[0], enum2_args[1]) else {
                return None;
            };
            let tpl = this.sema.generic_types[egid.0 as usize].clone();
            let GenericTypeKind::Enum(ref edecl) = tpl.kind else {
                return None;
            };
            let (Some(v0), Some(v1)) = (edecl.variants.first(), edecl.variants.get(1)) else {
                return None;
            };
            let (StructKind::Tuple(f0), StructKind::Tuple(f1)) = (&v0.kind, &v1.kind) else {
                return None;
            };
            if f0.len() != 1 || f1.len() != 1 {
                return None;
            }
            let mut inf_t = BTreeMap::new();
            let mut inf_c = BTreeMap::new();
            this.sema.unify_type_expr(
                &f0[0].ty,
                t0,
                &tpl.generics,
                &mut inf_t,
                &mut inf_c,
                tpl.mod_id,
                None,
            );
            this.sema.unify_type_expr(
                &f1[0].ty,
                t1,
                &tpl.generics,
                &mut inf_t,
                &mut inf_c,
                tpl.mod_id,
                None,
            );
            let (_, margs) = this
                .finalize_generic_bindings(
                    &tpl.name,
                    &tpl.generics,
                    &inf_t,
                    &inf_c,
                    tpl.mod_id,
                    span,
                )
                .ok()?;
            this.sema
                .instantiate_generic_type_mono(egid, margs, span)
                .ok()
        };
        let live_refs: Vec<(&[BranchEnv<'_>], &Expr)> =
            live.iter().map(|(envs, t)| (envs.as_slice(), *t)).collect();
        if let Some(ety) = infer_enum2_across(self, &live_refs) {
            return Some(ety);
        }
        if let Some(Expr {
            kind: ExprKind::Tuple(first_es),
            ..
        }) = live.first().map(|(_, t)| *t)
            && first_es.len() >= 2
            && live
                .iter()
                .all(|(_, t)| matches!(&t.kind, ExprKind::Tuple(es) if es.len() == first_es.len()))
        {
            let arity = first_es.len();
            let mut tup_tys = Vec::with_capacity(arity);
            let mut any_enum2 = false;
            let mut all_ok = true;
            for slot in 0..arity {
                let slot_entries: Vec<(&[BranchEnv<'_>], &Expr)> = live
                    .iter()
                    .map(|(envs, t)| {
                        let ExprKind::Tuple(es) = &t.kind else {
                            unreachable!()
                        };
                        (envs.as_slice(), &es[slot])
                    })
                    .collect();
                if let Some(ety) = infer_enum2_across(self, &slot_entries) {
                    any_enum2 = true;
                    tup_tys.push(ety);
                } else {
                    let concrete = slot_entries.iter().find_map(|&(envs, se)| {
                        let mark = self.hint_env.len();
                        push_branch_lets(self, envs);
                        let t = self.quick_infer_expr_ty(se);
                        self.hint_env.truncate(mark);
                        t
                    });
                    if let Some(ct) = concrete {
                        tup_tys.push(ct);
                    } else {
                        all_ok = false;
                        break;
                    }
                }
            }
            if all_ok && any_enum2 {
                return Some(self.sema.types.intern_tuple(tup_tys));
            }
        }

        // Case 2: Sibling tuple branches `(a0, a1, ...)` with complementary slots
        // (including nested tuples like `(ty, (None, None, ...))` vs `(ty, (Some(a), Some(b), ...))`).
        fn infer_tuple_slots<'b>(
            this: &mut BodyChecker<'_>,
            branches: &[(Vec<BranchEnv<'b>>, &'b Expr)],
            seed_slots: &[Option<TypeId>],
            push_branch_lets: fn(&mut BodyChecker<'_>, &[BranchEnv<'_>]),
            depth: usize,
        ) -> Option<TypeId> {
            if depth > 4 {
                return None;
            }
            let arity = match &branches[0].1.kind {
                ExprKind::Tuple(es) if !es.is_empty() => es.len(),
                _ => return None,
            };
            if !branches
                .iter()
                .all(|(_, e)| matches!(&e.kind, ExprKind::Tuple(es) if es.len() == arity))
            {
                return None;
            }
            let mut slots: Vec<Option<TypeId>> = if seed_slots.len() == arity {
                seed_slots.to_vec()
            } else {
                vec![None; arity]
            };
            let mut any_needs_hint = false;
            for (stmts, tail) in branches {
                let ExprKind::Tuple(es) = &tail.kind else {
                    continue;
                };
                let mark = this.hint_env.len();
                push_branch_lets(this, stmts);
                for (j, e) in es.iter().enumerate() {
                    if is_bare_none_path(e) || expr_needs_inference_hint(e) {
                        any_needs_hint = true;
                    } else {
                        let is_generic_enum_ctor = match &e.kind {
                            ExprKind::Call { callee, .. } => matches!(
                                &callee.kind,
                                ExprKind::Path { segs, args: __pa }
                                    if __pa.parent_ty_args().is_empty()
                                        && __pa.ty_args().is_empty()
                                        && this.sema.resolve_generic_enum_variant_path(segs, this.mod_id).is_some()
                            ),
                            ExprKind::Path { segs, args: __pa } => {
                                let parent_ty_args = __pa.parent_ty_args();
                                let ty_args = __pa.ty_args();
                                parent_ty_args.is_empty()
                                    && ty_args.is_empty()
                                    && this
                                        .sema
                                        .resolve_generic_enum_variant_path(segs, this.mod_id)
                                        .is_some()
                            }
                            ExprKind::StructLit(__sl) => {
                                let StructLitExpr { path, ty_args, .. } = __sl.as_ref();
                                ty_args.is_empty()
                                    && this
                                        .sema
                                        .resolve_generic_enum_variant_path(path, this.mod_id)
                                        .is_some()
                            }
                            _ => false,
                        };
                        if is_generic_enum_ctor && this.quick_infer_expr_ty(e).is_none() {
                            any_needs_hint = true;
                        }
                    }
                    if is_bare_none_path(e) {
                        continue;
                    }
                    if is_untyped_int_expr(e) || is_untyped_float_expr(e) {
                        if slots[j].is_some() {
                            any_needs_hint = true;
                        }
                        continue;
                    }
                    if !expr_needs_inference_hint(e)
                        && let Some(t) = this.quick_infer_expr_ty(e)
                        && !this.sema.types.is_unsized(t)
                    {
                        let keep_int_seed = matches!(slots[j], Some(st) if st != TY_I32 && this.sema.types.is_int(st))
                            && t == TY_I32
                            && matches!(&e.kind, ExprKind::Path { segs, .. } if segs.len() == 1);
                        let keep_vec_int_seed = slots[j]
                            .and_then(|st| this.sema.vec_elem_ty(st))
                            .is_some_and(|se| se != TY_I32 && this.sema.types.is_int(se))
                            && this.sema.vec_elem_ty(t) == Some(TY_I32);
                        let can_refine = slots[j].is_none()
                            || (slots[j] == Some(TY_I32)
                                && this.sema.types.is_int(t)
                                && t != TY_I32)
                            || (slots[j].and_then(|st| this.sema.vec_elem_ty(st)) == Some(TY_I32)
                                && this
                                    .sema
                                    .vec_elem_ty(t)
                                    .is_some_and(|et| et != TY_I32 && this.sema.types.is_int(et)));
                        if keep_int_seed || keep_vec_int_seed {
                            any_needs_hint = true;
                        } else if can_refine {
                            slots[j] = Some(t);
                        }
                    } else if slots[j].is_some()
                        && matches!(&e.kind, ExprKind::Path { segs, .. } if segs.len() == 1)
                    {
                        any_needs_hint = true;
                    } else if slots[j].is_none()
                        && let ExprKind::Call { callee, args } = &e.kind
                        && args.len() == 1
                        && let ExprKind::Path { segs, args: __pa } = &callee.kind
                        && __pa.parent_ty_args().is_empty()
                        && __pa.ty_args().is_empty()
                        && segs.last().map(String::as_str) == Some("Some")
                        && let Some(inner_t) = this.quick_infer_expr_ty(&args[0])
                        && let Some(opt_gid) = this.sema.core_option_gid()
                        && let Ok(opt_t) = this.sema.instantiate_generic_type_mono(
                            opt_gid,
                            vec![MonoArg::Type(inner_t)],
                            e.span,
                        )
                    {
                        slots[j] = Some(opt_t);
                    }
                }
                this.hint_env.truncate(mark);
            }
            for (j, slot) in slots.iter_mut().enumerate() {
                if slot.is_some() {
                    continue;
                }
                let sub_branches: Vec<(Vec<BranchEnv<'b>>, &'b Expr)> = branches
                    .iter()
                    .filter_map(|(stmts, e)| match &e.kind {
                        ExprKind::Tuple(es) => Some((stmts.clone(), &es[j])),
                        _ => None,
                    })
                    .collect();
                if sub_branches.len() == branches.len()
                    && matches!(sub_branches[0].1.kind, ExprKind::Tuple(_))
                    && let Some(sub_ty) =
                        infer_tuple_slots(this, &sub_branches, &[], push_branch_lets, depth + 1)
                {
                    *slot = Some(sub_ty);
                    any_needs_hint = true;
                }
            }
            if any_needs_hint && slots.iter().any(Option::is_some) {
                for (j, slot) in slots.iter_mut().enumerate() {
                    if slot.is_some() {
                        continue;
                    }
                    let all_int = branches.iter().all(
                        |(_, e)| matches!(&e.kind, ExprKind::Tuple(es) if is_untyped_int_expr(&es[j])),
                    );
                    let all_flt = branches.iter().all(|(_, e)| {
                        matches!(&e.kind, ExprKind::Tuple(es) if is_untyped_float_expr(&es[j]))
                    });
                    if all_int {
                        *slot = Some(TY_I32);
                    } else if all_flt {
                        *slot = Some(TY_F64);
                    }
                }
            }
            if any_needs_hint && slots.iter().all(Option::is_some) {
                let concrete: Vec<TypeId> = slots.into_iter().flatten().collect();
                return Some(this.sema.types.intern_tuple(concrete));
            }
            None
        }
        if let Some(tup_ty) = infer_tuple_slots(self, &live, seed_slots, push_branch_lets, 0) {
            return Some(tup_ty);
        }
        // Case 3: `Some((...))` / `None` branches with complementary tuple slots.
        if let Some(opt_gid) = self.sema.core_option_gid() {
            let mut some_branches: Vec<(Vec<BranchEnv<'_>>, &Expr)> = Vec::new();
            let mut all_opt = true;
            for (envs, tail) in &live {
                if is_bare_none_path(tail) {
                    continue;
                }
                if let ExprKind::Call { callee, args } = &tail.kind
                    && args.len() == 1
                    && let ExprKind::Path { segs, args: __pa } = &callee.kind
                    && __pa.parent_ty_args().is_empty()
                    && __pa.ty_args().is_empty()
                    && segs.last().map(String::as_str) == Some("Some")
                    && matches!(args[0].kind, ExprKind::Tuple(_))
                {
                    some_branches.push((envs.clone(), &args[0]));
                } else {
                    all_opt = false;
                    break;
                }
            }
            if all_opt
                && some_branches.len() >= 2
                && let Some(inner_tup) =
                    infer_tuple_slots(self, &some_branches, &[], push_branch_lets, 0)
                && let Ok(opt_ty) = self.sema.instantiate_generic_type_mono(
                    opt_gid,
                    vec![MonoArg::Type(inner_tup)],
                    span,
                )
            {
                return Some(opt_ty);
            }
        }
        None
    }

    pub(in super::super) fn infer_common_array_elem_ty(
        &mut self,
        elems: &[&Expr],
        span: Span,
        default_nums: bool,
    ) -> Option<TypeId> {
        if elems.is_empty() {
            return None;
        }
        // Per-slot tuple inference across all array elements, e.g.
        // `[(0, 4, u32::MAX, true), (0, usize::MAX, 1, false)]` or
        // `[("off", Ok(Level::Off)), ("bad", Err(ParseErr))]`.
        if let ExprKind::Tuple(first_ts) = &elems[0].kind
            && !first_ts.is_empty()
            && elems
                .iter()
                .all(|e| matches!(&e.kind, ExprKind::Tuple(ts) if ts.len() == first_ts.len()))
        {
            let arity = first_ts.len();
            let mut slot_tys = Vec::with_capacity(arity);
            let mut any_inferred = false;
            for i in 0..arity {
                let col: Vec<&Expr> = elems
                    .iter()
                    .map(|e| match &e.kind {
                        ExprKind::Tuple(ts) => &ts[i],
                        _ => unreachable!(),
                    })
                    .collect();
                if let Some(t) = self.infer_common_array_elem_ty(&col, span, default_nums) {
                    slot_tys.push(t);
                    any_inferred = true;
                } else if default_nums && col.iter().all(|e| is_untyped_int_expr(e)) {
                    slot_tys.push(TY_I32);
                } else if default_nums && col.iter().all(|e| is_untyped_float_expr(e)) {
                    slot_tys.push(TY_F64);
                } else {
                    return None;
                }
            }
            if any_inferred {
                return Some(self.sema.types.intern_tuple(slot_tys));
            }
        }
        // Cross-element generic enum inference: `Ok(a)`/`Err(b)`, `Some(a)`/`None`,
        // `Left(a)`/`Right(b)`.
        let mut ok_ty: Option<TypeId> = None;
        let mut err_ty: Option<TypeId> = None;
        let mut some_ty: Option<TypeId> = None;
        let mut left_ty: Option<TypeId> = None;
        let mut right_ty: Option<TypeId> = None;
        let mut either_gid: Option<GenericTypeId> = None;
        for &e in elems {
            if let ExprKind::Call { callee, args } = &e.kind
                && args.len() == 1
                && let ExprKind::Path { segs, args: __pa } = &callee.kind
                && __pa.parent_ty_args().is_empty()
                && __pa.ty_args().is_empty()
            {
                match segs.last().map(String::as_str) {
                    Some("Ok") if ok_ty.is_none() => {
                        ok_ty = self.quick_infer_expr_ty(&args[0]);
                    }
                    Some("Err") if err_ty.is_none() => {
                        err_ty = self.quick_infer_expr_ty(&args[0]);
                    }
                    Some("Some") if some_ty.is_none() => {
                        some_ty = self.quick_infer_expr_ty(&args[0]);
                    }
                    Some("Left") if left_ty.is_none() => {
                        left_ty = self.quick_infer_expr_ty(&args[0]);
                        if either_gid.is_none() {
                            either_gid = self
                                .sema
                                .resolve_generic_enum_variant_path(segs, self.mod_id)
                                .map(|(g, _)| g);
                        }
                    }
                    Some("Right") if right_ty.is_none() => {
                        right_ty = self.quick_infer_expr_ty(&args[0]);
                        if either_gid.is_none() {
                            either_gid = self
                                .sema
                                .resolve_generic_enum_variant_path(segs, self.mod_id)
                                .map(|(g, _)| g);
                        }
                    }
                    _ => {}
                }
            }
        }
        if let (Some(ot), Some(et)) = (ok_ty, err_ty)
            && let Some(res_gid) = self.sema.core_result_gid()
            && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                res_gid,
                vec![MonoArg::Type(ot), MonoArg::Type(et)],
                span,
            )
        {
            return Some(rt);
        }
        if let Some(st) = some_ty
            && let Some(opt_gid) = self.sema.core_option_gid()
            && let Ok(ot) =
                self.sema
                    .instantiate_generic_type_mono(opt_gid, vec![MonoArg::Type(st)], span)
        {
            return Some(ot);
        }
        if let (Some(lt), Some(rt), Some(egid)) = (left_ty, right_ty, either_gid)
            && let Ok(et) = self.sema.instantiate_generic_type_mono(
                egid,
                vec![MonoArg::Type(lt), MonoArg::Type(rt)],
                span,
            )
        {
            return Some(et);
        }
        let is_range_slice_ref = |e: &Expr| -> bool {
            matches!(
                &e.kind,
                ExprKind::Unary {
                    op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                    expr: inner,
                } if matches!(
                    &inner.kind,
                    ExprKind::Index { index, .. } if matches!(index.kind, ExprKind::Range { .. })
                )
            )
        };
        let mut first_ty: Option<TypeId> = None;
        for &e in elems {
            if !is_untyped_num_lit(e)
                && let Some(t) = self.quick_infer_expr_ty(e)
            {
                if let Some(prev) = first_ty {
                    if prev != t
                        && let TypeKind::Ref {
                            mutable: m1,
                            inner: i1,
                        } = *self.sema.types.get(prev)
                        && let TypeKind::Ref {
                            mutable: m2,
                            inner: i2,
                        } = *self.sema.types.get(t)
                    {
                        let e1 = match self.sema.types.get(i1) {
                            TypeKind::Array { elem, .. } | TypeKind::Slice(elem) => Some(*elem),
                            _ => None,
                        };
                        let e2 = match self.sema.types.get(i2) {
                            TypeKind::Array { elem, .. } | TypeKind::Slice(elem) => Some(*elem),
                            _ => None,
                        };
                        if let (Some(a), Some(b)) = (e1, e2)
                            && a == b
                        {
                            let sl = self.sema.types.intern_slice(a);
                            first_ty = Some(self.sema.types.intern_ref(m1 && m2, sl));
                        }
                    }
                } else {
                    first_ty = Some(t);
                }
            }
        }
        if let Some(t) = first_ty {
            if let TypeKind::Ref { mutable, inner } = *self.sema.types.get(t)
                && let TypeKind::Array { elem, .. } = *self.sema.types.get(inner)
                && elems.iter().any(|e| is_range_slice_ref(e))
            {
                let sl = self.sema.types.intern_slice(elem);
                return Some(self.sema.types.intern_ref(mutable, sl));
            }
            return Some(t);
        }
        if default_nums {
            for &e in elems {
                if !is_untyped_num_lit(e)
                    && let Some(t) = self.quick_infer_expr_ty_ex(e, true)
                {
                    return Some(t);
                }
            }
        }
        None
    }
}
