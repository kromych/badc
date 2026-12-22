//! Tail arms for unwrapping variable uses under expected types (combinators and container methods).

use super::*;

impl<'a> BodyChecker<'a> {
    pub(super) fn unwrap_var_use_tail(
        &mut self,
        expr: &Expr,
        name: &str,
        expected: TypeId,
    ) -> Option<TypeId> {
        match &expr.kind {
            ExprKind::MethodCall(__mc) if let MethodCallExpr {
                receiver, method, ..
            } = __mc.as_ref() && matches!(method.as_str(), "or_else" | "or")
                && expr_mentions_ident(receiver, name) =>
            {
                self.unwrap_var_use(receiver, name, expected)
            }
            ExprKind::MethodCall(__mc) if let MethodCallExpr {
                receiver,
                method,
                args,
                ..
            } = __mc.as_ref() && method == "map_err" && args.len() == 1 && expr_mentions_ident(receiver, name) => {
                let err_in = match &args[0].kind {
                    ExprKind::Closure {
                        params,
                        body: cbody,
                        ..
                    } if params.len() == 1 => {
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
                                PatKind::Ident {
                                    name: pname,
                                    subpat: None,
                                    ..
                                } => self.scan_expr_for_var_hint(pname, cbody),
                                _ => None,
                            })
                    }
                    ExprKind::Path { segs, .. } => self
                        .sema
                        .resolve_fn_path(segs, self.mod_id, self.self_ty)
                        .and_then(|fid| {
                            let ps = &self.sema.fn_sigs[fid.0 as usize].params;
                            (ps.len() == 1).then(|| ps[0])
                        }),
                    _ => None,
                };
                let et_in = err_in?;
                if let Some(res_gid) = self.sema.core_result_gid()
                    && let TypeKind::Enum(exp_et) = self.sema.types.get(expected).clone()
                    && let Some(ok_v) = exp_et
                        .variants
                        .iter()
                        .find(|v| v.name == "Ok" && v.fields.len() == 1)
                    && let Ok(in_res) = self.sema.instantiate_generic_type_mono(
                        res_gid,
                        vec![MonoArg::Type(ok_v.fields[0].ty), MonoArg::Type(et_in)],
                        expr.span,
                    )
                {
                    self.unwrap_var_use(receiver, name, in_res)
                } else {
                    None
                }
            }
            ExprKind::MethodCall(__mc) if let MethodCallExpr {
                receiver,
                method,
                args,
                ..
            } = __mc.as_ref() && method == "try_into"
                && args.is_empty()
                && expr_mentions_ident(receiver, name)
                && let Some((rgid, rargs)) = self.sema.mono_type_origin.get(&expected).cloned()
                && self.sema.generic_types[rgid.0 as usize].name == "Result"
                && let Some(&MonoArg::Type(ok_ty)) = rargs.first()
                && let TypeKind::Array { elem, .. } = *self.sema.types.get(ok_ty)
                && let Some(vgid) = self.sema.core_vec_gid()
                && let Ok(vec_ty) = self.sema.instantiate_generic_type_mono(
                    vgid,
                    vec![MonoArg::Type(elem)],
                    expr.span,
                ) =>
            {
                self.unwrap_var_use(receiver, name, vec_ty)
            }
            ExprKind::MethodCall(__mc) if let MethodCallExpr {
                receiver,
                method,
                ..
            } = __mc.as_ref() && matches!(
                method.as_str(),
                "unwrap" | "expect" | "unwrap_or" | "unwrap_or_else" | "unwrap_or_default"
            ) && is_var_path(receiver, name)
                && let Some(rgid) = self.sema.core_result_gid()
                && self.hint_target_gid == Some(rgid)
                && let Some(err_ty) = self.try_err_hint
                && !self.sema.types.is_unsized(expected)
                && let Ok(res_ty) = self.sema.instantiate_generic_type_mono(
                    rgid,
                    vec![MonoArg::Type(expected), MonoArg::Type(err_ty)],
                    expr.span,
                ) =>
            {
                Some(res_ty)
            }
            ExprKind::MethodCall(__mc) if let MethodCallExpr {
                receiver,
                method,
                args,
                ..
            } = __mc.as_ref() && matches!(
                method.as_str(),
                "unwrap" | "expect" | "unwrap_or" | "unwrap_or_else" | "unwrap_or_default"
            ) && !(method == "unwrap_or_else"
                && args.first().is_some_and(
                    |a| matches!(&a.kind, ExprKind::Closure { params, .. } if !params.is_empty()),
                ))
                && expr_mentions_ident(receiver, name)
                && let Some(ogid) = self.sema.core_option_gid()
                && (!is_var_path(receiver, name)
                    || self.hint_target_gid.is_none_or(|g| g == ogid))
                && let Ok(opt_ty) = self.sema.instantiate_generic_type_mono(
                    ogid,
                    vec![MonoArg::Type(expected)],
                    expr.span,
                ) =>
            {
                self.unwrap_var_use(receiver, name, opt_ty)
            }
            ExprKind::MethodCall(__mc) if let MethodCallExpr {
                receiver,
                method,
                args,
                ..
            } = __mc.as_ref() && method == "collect" && args.is_empty() => {
                let elem_ty = self
                    .sema
                    .vec_elem_ty(expected)
                    .or_else(|| {
                        let (gid, margs) = self.sema.mono_type_origin.get(&expected).cloned()?;
                        match self.sema.generic_types[gid.0 as usize].name.as_str() {
                            "HashMap" | "BTreeMap" | "IndexMap" => {
                                if let (Some(MonoArg::Type(k)), Some(MonoArg::Type(v))) =
                                    (margs.first(), margs.get(1))
                                {
                                    Some(self.sema.types.intern_tuple(vec![*k, *v]))
                                } else {
                                    None
                                }
                            }
                            "HashSet" | "BTreeSet" | "VecDeque" | "BinaryHeap" | "IndexSet"
                            | "UnordSet" => match margs.first() {
                                Some(MonoArg::Type(e)) => Some(*e),
                                _ => None,
                            },
                            _ => None,
                        }
                    })
                    .or_else(|| {
                        let inner = self
                            .sema
                            .box_inner_ty(expected)
                            .or_else(|| self.sema.types.deref_inner(expected))
                            .unwrap_or(expected);
                        match self.sema.types.get(inner) {
                            TypeKind::Slice(e) => Some(*e),
                            _ => None,
                        }
                    })?;
                self.unwrap_var_use(receiver, name, elem_ty)
            }
            ExprKind::MethodCall(__mc) if let MethodCallExpr {
                receiver,
                method,
                args,
                ..
            } = __mc.as_ref() && method == "chain" && args.len() == 1 => {
                let target_wrap = |this: &mut Self, elem: TypeId, sp: Span| -> Option<TypeId> {
                    if this.sema.types.is_unsized(elem) {
                        return None;
                    }
                    let tgid = this.hint_target_gid?;
                    let base_gid = this.unwrap_generic_type_alias(tgid);
                    if matches!(
                        this.sema.generic_types[base_gid.0 as usize].name.as_str(),
                        "Option"
                            | "Vec"
                            | "HashSet"
                            | "BTreeSet"
                            | "VecDeque"
                            | "IndexSet"
                            | "UnordSet"
                    ) {
                        this.sema
                            .instantiate_generic_type_mono(tgid, vec![MonoArg::Type(elem)], sp)
                            .ok()
                    } else {
                        None
                    }
                };
                if is_var_path(&args[0], name)
                    && let Some(ct) = target_wrap(self, expected, expr.span)
                {
                    return Some(ct);
                }
                if let ExprKind::Unary {
                    op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                    expr: inner,
                } = &args[0].kind
                    && is_var_path(inner, name)
                    && let Some(inner_elem) = self.sema.types.deref_inner(expected)
                    && let Some(ct) = target_wrap(self, inner_elem, expr.span)
                {
                    return Some(ct);
                }
                if is_var_path(receiver, name)
                    && let Some(ct) = target_wrap(self, expected, expr.span)
                {
                    return Some(ct);
                }
                self.unwrap_var_use(&args[0], name, expected)
                    .or_else(|| self.unwrap_var_use(receiver, name, expected))
            }
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr { method, args, .. } = __mc.as_ref() && method == "try_fold" && args.len() == 2 =>
            {
                let inner_exp = match self.sema.types.get(expected) {
                    TypeKind::Enum(en) => en
                        .variants
                        .iter()
                        .find(|v| matches!(v.name.as_str(), "Ok" | "Some") && v.fields.len() == 1)
                        .map(|v| v.fields[0].ty),
                    _ => None,
                };
                if let Some(ie) = inner_exp
                    && let Some(t) = self.unwrap_var_use(&args[0], name, ie)
                {
                    return Some(t);
                }
                None
            }
            ExprKind::MethodCall(__mc) if let MethodCallExpr {
                receiver,
                method,
                args,
                ..
            } = __mc.as_ref() && method == "fold" && args.len() == 2 => {
                if let Some(t) = self.unwrap_var_use(&args[0], name, expected) {
                    return Some(t);
                }
                // `ms.iter().filter(|(g, _)| ...).fold(0, |a, (_, v)| a | v)` with expected `i64`:
                // combine tuple-element slot hints from `fold` (with `a: expected`) and upstream `filter`!
                if let ExprKind::Closure {
                    params: fparams,
                    body: fbody,
                    ..
                } = &args[1].kind
                    && fparams.len() == 2
                {
                    let mut root = receiver.as_ref();
                    let mut filter_closures: Vec<(&[ClosureParam], &Expr)> = Vec::new();
                    let mut saw_iter = false;
                    loop {
                        match &root.kind {
                            ExprKind::MethodCall(__mc) if let MethodCallExpr {
                                receiver: r2,
                                method: m2,
                                args: a2,
                                ..
                            } = __mc.as_ref() && m2 == "filter" && a2.len() == 1 => {
                                if let ExprKind::Closure {
                                    params: fp,
                                    body: fb,
                                    ..
                                } = &a2[0].kind
                                {
                                    filter_closures.push((fp.as_slice(), fb.as_ref()));
                                }
                                root = r2;
                            }
                            ExprKind::MethodCall(__mc) if let MethodCallExpr {
                                receiver: r2,
                                method: m2,
                                args: a2,
                                ..
                            } = __mc.as_ref() && matches!(m2.as_str(), "iter" | "into_iter" | "iter_mut")
                                && a2.is_empty() =>
                            {
                                saw_iter = true;
                                root = r2;
                                break;
                            }
                            _ => break,
                        }
                    }
                    if saw_iter && is_var_path(root, name) {
                        fn peel_ref_pat(p: &Pat) -> &Pat {
                            match &p.kind {
                                PatKind::Ref { inner, .. } => inner.as_ref(),
                                _ => p,
                            }
                        }
                        let item_pat = peel_ref_pat(&fparams[1].pat);
                        if let PatKind::Tuple {
                            elems: telems,
                            rest_pos: None,
                        } = &item_pat.kind
                            && !telems.is_empty()
                        {
                            let mut slots: Vec<Option<TypeId>> = vec![None; telems.len()];
                            let mark = self.hint_env.len();
                            self.push_pat_hint_bindings(&fparams[0].pat, expected, "");
                            for (j, tp) in telems.iter().enumerate() {
                                if let PatKind::Ident {
                                    name: pn,
                                    subpat: None,
                                    ..
                                } = &peel_ref_pat(tp).kind
                                    && let Some(raw) = self.scan_expr_for_var_hint(pn, fbody)
                                {
                                    slots[j] =
                                        Some(self.sema.types.deref_inner(raw).unwrap_or(raw));
                                }
                            }
                            self.hint_env.truncate(mark);
                            for (fcp, fcb) in filter_closures {
                                if fcp.len() == 1
                                    && let PatKind::Tuple {
                                        elems: felems,
                                        rest_pos: None,
                                    } = &peel_ref_pat(&fcp[0].pat).kind
                                    && felems.len() == slots.len()
                                {
                                    for (j, fp) in felems.iter().enumerate() {
                                        if slots[j].is_none()
                                            && let PatKind::Ident {
                                                name: pn,
                                                subpat: None,
                                                ..
                                            } = &peel_ref_pat(fp).kind
                                            && let Some(raw) = self.scan_expr_for_var_hint(pn, fcb)
                                        {
                                            slots[j] = Some(
                                                self.sema.types.deref_inner(raw).unwrap_or(raw),
                                            );
                                        }
                                    }
                                }
                            }
                            if slots.iter().all(Option::is_some) {
                                let tup = self
                                    .sema
                                    .types
                                    .intern_tuple(slots.into_iter().flatten().collect());
                                return Some(self.sema.types.intern_slice(tup));
                            }
                        }
                    }
                }
                None
            }
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr { method, args, .. } = __mc.as_ref() && method == "map"
                    && args.len() == 1
                    && let ExprKind::Closure {
                        params: cparams,
                        body: cbody,
                        ..
                    } = &args[0].kind
                    && !cparams.iter().any(|cp| pat_binds_name(&cp.pat, name))
                    && expr_mentions_ident(cbody, name)
                    && let Some((gid, margs)) =
                        self.sema.mono_type_origin.get(&expected).cloned()
                    && (Some(gid) == self.sema.core_option_gid()
                        || Some(gid) == self.sema.core_result_gid())
                    && let Some(&MonoArg::Type(mapped_ty)) = margs.first() =>
            {
                self.unwrap_var_use(cbody, name, mapped_ty)
            }
            ExprKind::MethodCall(__mc) if let MethodCallExpr {
                receiver,
                method,
                args,
                ..
            } = __mc.as_ref() && method == "map"
                && args.len() == 1
                && is_var_path(&args[0], name)
                && let Some((gid, margs)) = self.sema.mono_type_origin.get(&expected).cloned()
                && (Some(gid) == self.sema.core_option_gid()
                    || Some(gid) == self.sema.core_result_gid())
                && let Some(&MonoArg::Type(mapped_ty)) = margs.first() =>
            {
                let in_ty = self
                    .quick_infer_expr_ty(receiver)
                    .and_then(|rty| {
                        let inner_r = self.sema.types.deref_inner(rty).unwrap_or(rty);
                        let (rgid, rmargs) = self.sema.mono_type_origin.get(&inner_r)?;
                        if Some(*rgid) == self.sema.core_option_gid()
                            || Some(*rgid) == self.sema.core_result_gid()
                        {
                            match rmargs.first() {
                                Some(MonoArg::Type(t)) => Some(*t),
                                _ => None,
                            }
                        } else {
                            None
                        }
                    })
                    .or_else(|| self.closure_known_param_hints.first().copied().flatten())?;
                Some(self.sema.types.intern_fn_ptr(FnPtrType {
                    params: vec![in_ty],
                    ret: mapped_ty,
                    is_c_abi: false,
                    is_variadic: false,
                }))
            }
            ExprKind::MethodCall(__mc) if let MethodCallExpr {
                receiver,
                method,
                args,
                ..
            } = __mc.as_ref() && method == "map"
                && args.len() == 1
                && let Some((ogid, omargs)) =
                    self.sema.mono_type_origin.get(&expected).cloned()
                && Some(ogid) == self.sema.core_option_gid()
                && let Some(&MonoArg::Type(out_ty)) = omargs.first()
                && let TypeKind::Tuple(out_tup) = self.sema.types.get(out_ty).clone()
                && let ExprKind::Closure { params, body, .. } = &args[0].kind
                && params.len() == 1
                && let PatKind::Tuple {
                    elems: pat_elems, ..
                } = &params[0].pat.kind
                && let ExprKind::Tuple(body_elems) = &body.kind
                && pat_elems.len() == out_tup.elems.len()
                && body_elems.len() == out_tup.elems.len() =>
            {
                let mut in_elems = Vec::with_capacity(pat_elems.len());
                let mut all_ok = true;
                let mut any_by_ref = false;
                for ((pe, be), &et) in pat_elems
                    .iter()
                    .zip(body_elems.iter())
                    .zip(out_tup.elems.iter())
                {
                    if let PatKind::Ident {
                        name: pname,
                        subpat: None,
                        ..
                    } = &pe.kind
                        && let Some(pt) = self.unwrap_var_use(be, pname, et).or_else(|| {
                            let saved_tgid = self.hint_target_gid.take();
                            let r = self.scan_expr_for_var_hint(pname, be);
                            self.hint_target_gid = saved_tgid;
                            r
                        })
                    {
                        if let Some(derefed) = self.sema.types.deref_inner(pt)
                            && !self.sema.types.is_unsized(derefed)
                        {
                            any_by_ref = true;
                            in_elems.push(derefed);
                        } else {
                            in_elems.push(pt);
                        }
                    } else {
                        all_ok = false;
                        break;
                    }
                }
                if all_ok {
                    let in_tup = self.sema.types.intern_tuple(in_elems);
                    let wrapped = if any_by_ref {
                        self.sema.types.intern_ref(false, in_tup)
                    } else {
                        in_tup
                    };
                    if let Ok(opt_in) = self.sema.instantiate_generic_type_mono(
                        ogid,
                        vec![MonoArg::Type(wrapped)],
                        expr.span,
                    ) {
                        self.unwrap_var_use(receiver, name, opt_in)
                    } else {
                        None
                    }
                } else {
                    None
                }
            }
            ExprKind::MethodCall(__mc) if let MethodCallExpr {
                receiver,
                method,
                args,
                ..
            } = __mc.as_ref() && method == "map"
                && args.len() == 1
                && expr_mentions_ident(receiver, name)
                && let ExprKind::Closure {
                    params: cparams,
                    body: cbody,
                    ..
                } = &args[0].kind
                && cparams.len() == 1 =>
            {
                let monad_wrap: Option<(GenericTypeId, TypeId, Option<TypeId>)> =
                    if is_var_path(receiver, name)
                        && let Some((gid, margs)) =
                            self.sema.mono_type_origin.get(&expected).cloned()
                        && (Some(gid) == self.sema.core_option_gid()
                            || Some(gid) == self.sema.core_result_gid())
                        && let Some(&MonoArg::Type(out_ty)) = margs.first()
                        && self.hint_target_gid.is_none_or(|tg| tg == gid)
                    {
                        let body_is_monad = {
                            let mut t = cbody.as_ref();
                            while let ExprKind::Block { block, .. } = &t.kind {
                                if let Some(bt) = block.tail.as_deref() {
                                    t = bt;
                                } else {
                                    break;
                                }
                            }
                            matches!(
                                &t.kind,
                                ExprKind::Path { segs, .. }
                                    if segs.last().map(String::as_str) == Some("None")
                            ) || matches!(
                                &t.kind,
                                ExprKind::Call { callee, args: ca }
                                    if ca.len() == 1
                                        && matches!(
                                            &callee.kind,
                                            ExprKind::Path { segs, .. }
                                                if matches!(
                                                    segs.last().map(String::as_str),
                                                    Some("Some" | "Ok" | "Err")
                                                )
                                        )
                            )
                        };
                        if body_is_monad {
                            None
                        } else {
                            let err_ty = if Some(gid) == self.sema.core_result_gid() {
                                match margs.get(1) {
                                    Some(&MonoArg::Type(et)) => Some(et),
                                    _ => None,
                                }
                            } else {
                                None
                            };
                            Some((gid, out_ty, err_ty))
                        }
                    } else {
                        None
                    };
                let body_expected = monad_wrap.map_or(expected, |(_, out_ty, _)| out_ty);
                let in_item_opt = {
                    let saved_tgid = self.hint_target_gid.take();
                    let res = match &cparams[0].pat.kind {
                        PatKind::Ident {
                            name: pname,
                            subpat: None,
                            ..
                        } => self.unwrap_var_use(cbody, pname, body_expected),
                        PatKind::Tuple {
                            elems: pats,
                            rest_pos: None,
                        } if !pats.is_empty() => {
                            let mut slot_tys = Vec::with_capacity(pats.len());
                            let mut all_ok = true;
                            for p in pats {
                                if let PatKind::Ident {
                                    name: pname,
                                    subpat: None,
                                    ..
                                } = &p.kind
                                    && let Some(st) =
                                        self.unwrap_var_use(cbody, pname, body_expected)
                                {
                                    slot_tys.push(st);
                                } else {
                                    all_ok = false;
                                    break;
                                }
                            }
                            all_ok.then(|| self.sema.types.intern_tuple(slot_tys))
                        }
                        _ => None,
                    };
                    self.hint_target_gid = saved_tgid;
                    res
                };
                in_item_opt.and_then(|in_item| {
                    let recv_exp = if let Some((gid, _, err_ty)) = monad_wrap {
                        if self.sema.types.is_unsized(in_item) {
                            return None;
                        }
                        let margs = if let Some(et) = err_ty {
                            vec![MonoArg::Type(in_item), MonoArg::Type(et)]
                        } else {
                            vec![MonoArg::Type(in_item)]
                        };
                        self.sema
                            .instantiate_generic_type_mono(gid, margs, expr.span)
                            .ok()?
                    } else {
                        in_item
                    };
                    self.unwrap_var_use(receiver, name, recv_exp)
                })
            }
            ExprKind::Index { base, index } => {
                if matches!(index.kind, ExprKind::Range { .. }) {
                    if let TypeKind::Slice(elem) = self.sema.types.get(expected).clone() {
                        if let Some(t) = self.unwrap_var_use(base, name, expected) {
                            return Some(t);
                        }
                        if let Some(vgid) = self.sema.core_vec_gid()
                            && let Ok(vty) = self.sema.instantiate_generic_type_mono(
                                vgid,
                                vec![MonoArg::Type(elem)],
                                expr.span,
                            )
                        {
                            if let Some(t) = self.unwrap_var_use(base, name, vty) {
                                return Some(t);
                            }
                            let ref_vty = self.sema.types.intern_ref(false, vty);
                            if let Some(t) = self.unwrap_var_use(base, name, ref_vty) {
                                return Some(t);
                            }
                        }
                    }
                } else if !self.sema.types.is_unsized(expected) {
                    let sl = self.sema.types.intern_slice(expected);
                    if let Some(t) = self.unwrap_var_use(base, name, sl) {
                        return Some(t);
                    }
                }
                None
            }
            ExprKind::Field {
                base,
                field: FieldName::Named(fnm),
            } if fnm == "await"
                && is_var_path(base, name)
                && let Some(raw_tgid) = self.hint_target_gid
                && let Some(fut_tid) = self.sema.core_future_trait_id() =>
            {
                let tgid = self.unwrap_generic_type_alias(raw_tgid);
                let unwrapped_opt = self
                    .sema
                    .mono_type_origin
                    .get(&expected)
                    .and_then(|(g, ma)| {
                        (Some(*g) == self.sema.core_option_gid()).then(|| match ma.first() {
                            Some(MonoArg::Type(t)) => Some(*t),
                            _ => None,
                        })
                    })
                    .flatten();
                self.sema.sync_trait_impl_index();
                let mut cand_idxs = Vec::new();
                for head in [
                    crate::rust::sema::ImplTargetHead::Generic(tgid),
                    crate::rust::sema::ImplTargetHead::Unresolved,
                ] {
                    if let Some(v) = self.sema.trait_impls_by_trait_head.get(&(fut_tid, head)) {
                        cand_idxs.extend_from_slice(v);
                    }
                }
                for idx in cand_idxs {
                    let imp_mod = self.sema.trait_impls[idx].mod_id;
                    let imp_target = self.sema.trait_impls[idx].block.target.clone();
                    let imp_gens = self.sema.trait_impls[idx].block.generics.clone();
                    let TypeExprKind::Path { segs: tsegs, .. } = &imp_target.kind else {
                        continue;
                    };
                    if self
                        .sema
                        .resolve_generic_type_path(tsegs, imp_mod)
                        .map(|g| self.unwrap_generic_type_alias(g))
                        != Some(tgid)
                    {
                        continue;
                    }
                    let Some(out_te) =
                        self.sema.trait_impls[idx]
                            .block
                            .items
                            .iter()
                            .find_map(|it| match &it.kind {
                                ItemKind::TypeAlias(__ta) if let TypeAliasDecl { name: an, ty, .. } = __ta.as_ref() && an == "Output" => {
                                    Some(ty.clone())
                                }
                                _ => None,
                            })
                    else {
                        continue;
                    };
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    self.sema.unify_type_expr(
                        &out_te, expected, &imp_gens, &mut inf_t, &mut inf_c, imp_mod, None,
                    );
                    if inf_t.is_empty()
                        && inf_c.is_empty()
                        && let Some(inner_ok) = unwrapped_opt
                    {
                        let (umod, exp_out) =
                            self.expand_type_alias_for_unify(imp_mod, out_te.clone());
                        if let TypeExprKind::Path {
                            segs: osegs,
                            args: oargs,
                        } = &exp_out.kind
                            && matches!(osegs.last().map(String::as_str), Some("Result" | "Option"))
                            && let Some(GenericArg::Type(ok_te)) = oargs.first()
                        {
                            self.sema.unify_type_expr(
                                ok_te, inner_ok, &imp_gens, &mut inf_t, &mut inf_c, umod, None,
                            );
                        }
                    }
                    if (!inf_t.is_empty() || !inf_c.is_empty())
                        && let Some(recv_ty) =
                            self.try_resolve_under(&imp_target, imp_mod, None, None, &inf_t, &inf_c)
                    {
                        return Some(recv_ty);
                    }
                }
                None
            }
            ExprKind::Range { start, end, .. } => {
                let elem_ty = self
                    .sema
                    .mono_type_origin
                    .get(&expected)
                    .and_then(|(gid, margs)| {
                        matches!(
                            self.sema.generic_types[gid.0 as usize].name.as_str(),
                            "Range"
                                | "RangeInclusive"
                                | "RangeFrom"
                                | "RangeTo"
                                | "RangeToInclusive"
                        )
                        .then(|| match margs.first() {
                            Some(MonoArg::Type(t)) => Some(*t),
                            _ => None,
                        })
                        .flatten()
                    })
                    .unwrap_or(expected);
                start
                    .as_deref()
                    .and_then(|s| self.unwrap_var_use(s, name, elem_ty))
                    .or_else(|| {
                        end.as_deref()
                            .and_then(|e| self.unwrap_var_use(e, name, elem_ty))
                    })
            }
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr { method, args, .. } = __mc.as_ref() && matches!(method.as_str(), "random_range" | "gen_range")
                    && args.len() == 1
                    && (self.sema.types.is_int(expected) || self.sema.types.is_float(expected)) =>
            {
                self.unwrap_var_use(&args[0], name, expected)
            }
            ExprKind::MethodCall(__mc) if let MethodCallExpr {
                receiver,
                method,
                args,
                ..
            } = __mc.as_ref() && method == "map"
                && args.len() == 1
                && let ExprKind::Path { segs, .. } = &args[0].kind
                && segs.len() >= 2
                && segs[segs.len() - 2] == "Option"
                && segs.last().map(String::as_str) == Some("unwrap")
                && let TypeKind::Array { elem, len } = self.sema.types.get(expected).clone()
                && let Some(opt_gid) = self.sema.core_option_gid()
                && let Ok(opt_elem) = self.sema.instantiate_generic_type_mono(
                    opt_gid,
                    vec![MonoArg::Type(elem)],
                    expr.span,
                ) =>
            {
                let arr_opt = self.sema.types.intern_array(opt_elem, len);
                self.unwrap_var_use(receiver, name, arr_opt)
            }
            ExprKind::MethodCall(__mc) if let MethodCallExpr {
                receiver,
                method,
                args,
                ..
            } = __mc.as_ref() && method == "take"
                && args.is_empty()
                && self.hint_target_gid == self.sema.core_option_gid()
                && self
                    .sema
                    .mono_type_origin
                    .get(&expected)
                    .is_some_and(|(og, _)| Some(*og) == self.sema.core_option_gid()) =>
            {
                self.unwrap_var_use(receiver, name, expected)
            }
            ExprKind::MethodCall(__mc) if let MethodCallExpr {
                receiver,
                method,
                args,
                ..
            } = __mc.as_ref() && args.is_empty()
                && !matches!(
                    method.as_str(),
                    "as_deref" | "as_deref_mut" | "as_ref" | "as_mut" | "take"
                )
                && (method == "clone"
                    || (self.sema.is_string_ty(expected)
                        && matches!(
                            method.as_str(),
                            "to_lowercase"
                                | "to_uppercase"
                                | "to_ascii_lowercase"
                                | "to_ascii_uppercase"
                        ))
                    || self
                        .sema
                        .get_inherent_method(expected, method)
                        .is_some_and(|fid| {
                            let sig = &self.sema.fn_sigs[fid.0 as usize];
                            sig.self_param.is_some() && sig.params.len() == 1 && sig.ret == expected
                        })
                    || self
                        .sema
                        .find_generic_impl_method(expected, method)
                        .is_some_and(|(_, imp_subst, fdecl, _, imp_mod, _)| {
                            fdecl.generics.is_empty()
                                && fdecl.params.len() == 1
                                && matches!(fdecl.params.first(), Some(FnParam::SelfParam { .. }))
                                && fdecl.ret.as_ref().is_some_and(|rt| {
                                    self.try_resolve_under(
                                        rt,
                                        imp_mod,
                                        Some(expected),
                                        Some(&imp_subst),
                                        &BTreeMap::new(),
                                        &BTreeMap::new(),
                                    ) == Some(expected)
                                })
                        })) =>
            {
                self.unwrap_var_use(receiver, name, expected)
            }
            ExprKind::MethodCall(__mc) if let MethodCallExpr {
                receiver,
                method,
                args,
                ..
            } = __mc.as_ref() && matches!(method.as_str(), "copied" | "cloned") && args.is_empty() => {
                if let Some((gid, margs)) = self.sema.mono_type_origin.get(&expected).cloned()
                    && Some(self.unwrap_generic_type_alias(gid)) == self.sema.core_option_gid()
                    && let Some(&MonoArg::Type(val_ty)) = margs.first()
                    && !matches!(self.sema.types.get(val_ty), TypeKind::Ref { .. })
                    && let ref_val_ty = self.sema.types.intern_ref(false, val_ty)
                    && let Ok(opt_ref_ty) = self.sema.instantiate_generic_type_mono(
                        gid,
                        vec![MonoArg::Type(ref_val_ty)],
                        expr.span,
                    )
                    && let Some(t) = self.unwrap_var_use(receiver, name, opt_ref_ty)
                {
                    return Some(t);
                }
                let inner_exp = if let Some((gid, margs)) =
                    self.sema.mono_type_origin.get(&expected).cloned()
                    && matches!(
                        self.sema.generic_types[gid.0 as usize].name.as_str(),
                        "Copied" | "Cloned"
                    )
                    && let Some(&MonoArg::Type(it)) = margs.first()
                {
                    it
                } else {
                    expected
                };
                self.unwrap_var_use(receiver, name, inner_exp)
            }
            ExprKind::MethodCall(__mc) if let MethodCallExpr {
                receiver,
                method,
                args,
                ..
            } = __mc.as_ref() && method == "clone" && args.is_empty() && !self.sema.types.is_unsized(expected) => {
                self.unwrap_var_use(receiver, name, expected)
            }
            ExprKind::MethodCall(__mc) if let MethodCallExpr {
                receiver,
                method,
                args,
                ..
            } = __mc.as_ref() && matches!(method.as_str(), "as_slice" | "as_mut_slice") && args.is_empty() => {
                let inner = self.sema.types.deref_inner(expected).unwrap_or(expected);
                if let TypeKind::Slice(elem) = self.sema.types.get(inner).clone()
                    && !self.sema.types.is_unsized(elem)
                    && let Some(vgid) = self.sema.core_vec_gid()
                    && let Ok(vty) = self.sema.instantiate_generic_type_mono(
                        vgid,
                        vec![MonoArg::Type(elem)],
                        expr.span,
                    )
                    && let Some(t) = self.unwrap_var_use(receiver, name, vty)
                {
                    return Some(t);
                }
                self.unwrap_var_use(receiver, name, inner)
            }
            ExprKind::MethodCall(__mc) if let MethodCallExpr {
                receiver,
                method,
                args,
                ..
            } = __mc.as_ref() && matches!(method.as_str(), "as_deref" | "as_deref_mut")
                && args.is_empty()
                && let Some((ogid, omargs)) =
                    self.sema.mono_type_origin.get(&expected).cloned()
                && Some(ogid) == self.sema.core_option_gid()
                && let Some(&MonoArg::Type(ref_ty)) = omargs.first()
                && let Some(deref_target) = self.sema.types.deref_inner(ref_ty)
                && let TypeKind::Slice(elem) = self.sema.types.get(deref_target).clone()
                && !self.sema.types.is_unsized(elem)
                && let Some(vgid) = self.sema.core_vec_gid()
                && let Ok(vty) = self.sema.instantiate_generic_type_mono(
                    vgid,
                    vec![MonoArg::Type(elem)],
                    expr.span,
                )
                && let Ok(opt_vty) = self.sema.instantiate_generic_type_mono(
                    ogid,
                    vec![MonoArg::Type(vty)],
                    expr.span,
                ) =>
            {
                self.unwrap_var_use(receiver, name, opt_vty)
            }
            ExprKind::MethodCall(__mc) if let MethodCallExpr {
                receiver,
                method,
                args,
                ..
            } = __mc.as_ref() && matches!(method.as_str(), "iter" | "iter_mut") && args.is_empty() => {
                if let Some((gid, margs)) = self.sema.mono_type_origin.get(&expected).cloned()
                    && matches!(
                        self.sema.generic_types[self.unwrap_generic_type_alias(gid).0 as usize]
                            .name
                            .as_str(),
                        "SliceIter" | "SliceIterMut"
                    )
                    && let Some(&MonoArg::Type(elem)) = margs.first()
                {
                    let sl = self.sema.types.intern_slice(elem);
                    let sl_ref = self.sema.types.intern_ref(method == "iter_mut", sl);
                    return self.unwrap_var_use(receiver, name, sl_ref);
                }
                let exp_is_iter = self
                    .sema
                    .core_trait_id("iter", "Iterator")
                    .is_some_and(|it| self.sema.type_implements_trait(expected, it));
                if !exp_is_iter && !self.sema.types.is_unsized(expected) {
                    let elem = self.sema.types.deref_inner(expected).unwrap_or(expected);
                    if !self.sema.types.is_unsized(elem) {
                        if self.hint_prefer_slice {
                            let sl = self.sema.types.intern_slice(elem);
                            let sl_ref = self.sema.types.intern_ref(method == "iter_mut", sl);
                            if let Some(t) = self.unwrap_var_use(receiver, name, sl_ref) {
                                return Some(t);
                            }
                        } else if let Some(vgid) = self.sema.core_vec_gid()
                            && let Ok(vty) = self.sema.instantiate_generic_type_mono(
                                vgid,
                                vec![MonoArg::Type(elem)],
                                expr.span,
                            )
                            && let Some(t) = self.unwrap_var_use(receiver, name, vty)
                        {
                            return Some(t);
                        }
                    }
                }
                None
            }
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr { method, args, .. } = __mc.as_ref() && method == "unwrap_or_else"
                    && args.len() == 1
                    && let ExprKind::Closure { body, .. } = &args[0].kind =>
            {
                self.unwrap_var_use(body, name, expected)
            }
            ExprKind::MethodCall(__mc) if let MethodCallExpr {
                receiver,
                method,
                args,
                ..
            } = __mc.as_ref() && matches!(
                method.as_str(),
                "filter"
                    | "take"
                    | "skip"
                    | "rev"
                    | "cycle"
                    | "peekable"
                    | "fuse"
                    | "step_by"
                    | "inspect"
                    | "take_while"
                    | "skip_while"
            ) && !(method == "take" && args.is_empty()) =>
            {
                self.unwrap_var_use(receiver, name, expected)
            }
            ExprKind::MethodCall(__mc) if let MethodCallExpr {
                receiver,
                method,
                args,
                ..
            } = __mc.as_ref() && method == "into_iter" && args.is_empty() => {
                if let Some((gid, margs)) = self.sema.mono_type_origin.get(&expected).cloned()
                    && self.sema.generic_types[gid.0 as usize].name == "VecIntoIter"
                    && let Some(&MonoArg::Type(elem)) = margs.first()
                    && let Some(vgid) = self.sema.core_vec_gid()
                    && let Ok(vty) = self.sema.instantiate_generic_type_mono(
                        vgid,
                        vec![MonoArg::Type(elem)],
                        expr.span,
                    )
                {
                    return self.unwrap_var_use(receiver, name, vty);
                }
                if let Some(tgid) = self.hint_target_gid
                    && {
                        let base_gid = self.unwrap_generic_type_alias(tgid);
                        matches!(
                            self.sema.generic_types[base_gid.0 as usize].name.as_str(),
                            "Option"
                                | "HashMap"
                                | "BTreeMap"
                                | "IndexMap"
                                | "HashSet"
                                | "BTreeSet"
                                | "VecDeque"
                                | "BinaryHeap"
                                | "IndexSet"
                                | "UnordSet"
                        )
                    }
                    && let Some(cty) = self.instantiate_collect_container(tgid, expected, expr.span)
                    && let Some(t) = self.unwrap_var_use(receiver, name, cty)
                {
                    return Some(t);
                }
                let exp_is_iter = self
                    .sema
                    .core_trait_id("iter", "Iterator")
                    .is_some_and(|it| self.sema.type_implements_trait(expected, it));
                if exp_is_iter && self.hint_target_gid != self.sema.core_vec_gid() {
                    return None;
                }
                if let Some(vgid) = self.sema.core_vec_gid()
                    && !self.sema.types.is_unsized(expected)
                    && let Ok(vty) = self.sema.instantiate_generic_type_mono(
                        vgid,
                        vec![MonoArg::Type(expected)],
                        expr.span,
                    )
                    && let Some(t) = self.unwrap_var_use(receiver, name, vty)
                {
                    return Some(t);
                }
                self.unwrap_var_use(receiver, name, expected)
            }
            ExprKind::MethodCall(__mc) if let MethodCallExpr {
                receiver,
                method,
                args,
                ..
            } = __mc.as_ref() && method == "map"
                && args.len() == 1
                && expr_mentions_ident(receiver, name)
                && matches!(
                    &args[0].kind,
                    ExprKind::Path { segs, .. }
                        if matches!(
                            segs.last().map(String::as_str),
                            Some("into_value" | "value")
                        )
                ) =>
            {
                self.unwrap_var_use(receiver, name, expected)
            }
            ExprKind::MethodCall(__mc) if let MethodCallExpr {
                receiver,
                method,
                args,
                ..
            } = __mc.as_ref() && matches!(method.as_str(), "into_value" | "value") && args.is_empty() => {
                let inner_exp = if method == "value" {
                    self.sema.types.deref_inner(expected).unwrap_or(expected)
                } else {
                    expected
                };
                self.unwrap_var_use(receiver, name, inner_exp)
            }
            ExprKind::MethodCall(__mc) if let MethodCallExpr {
                receiver,
                method,
                args,
                ..
            } = __mc.as_ref() && matches!(method.as_str(), "into_pairs" | "pairs") && args.is_empty() => {
                let elem_ty = if method == "pairs" {
                    self.sema.types.deref_inner(expected).unwrap_or(expected)
                } else {
                    expected
                };
                if is_var_path(receiver, name)
                    && let Some(tgid) = self.hint_target_gid
                    && !self.sema.types.is_unsized(elem_ty)
                {
                    let gparams = self.sema.generic_types[tgid.0 as usize].generics.len();
                    if gparams >= 1 {
                        let mut margs = vec![MonoArg::Type(elem_ty)];
                        for _ in 1..gparams {
                            margs.push(MonoArg::Type(TY_UNIT));
                        }
                        if let Ok(cty) = self
                            .sema
                            .instantiate_generic_type_mono(tgid, margs, expr.span)
                        {
                            return Some(cty);
                        }
                    }
                }
                self.unwrap_var_use(receiver, name, elem_ty)
            }
            ExprKind::MethodCall(__mc) if let MethodCallExpr {
                receiver,
                method,
                args,
                ..
            } = __mc.as_ref() && matches!(method.as_str(), "get" | "get_mut" | "remove")
                && args.len() == 1
                && is_var_path(receiver, name)
                && let Some(tgid) = self.hint_target_gid
                && let Some((exp_gid, exp_margs)) =
                    self.sema.mono_type_origin.get(&expected).cloned()
                && Some(self.unwrap_generic_type_alias(exp_gid)) == self.sema.core_option_gid()
                && let Some(MonoArg::Type(val_ref_ty)) = exp_margs.first()
                && let Some(val_ty) = if method == "remove" {
                    Some(*val_ref_ty)
                } else {
                    self.sema.types.deref_inner(*val_ref_ty)
                }
                && !self.sema.types.is_unsized(val_ty)
                && let Some(raw_key_ty) = self.quick_infer_expr_ty(&args[0]) =>
            {
                let key_ty = self
                    .sema
                    .types
                    .deref_inner(raw_key_ty)
                    .unwrap_or(raw_key_ty);
                let eff_gid = self.unwrap_generic_type_alias(tgid);
                let map_name = self.sema.generic_types[eff_gid.0 as usize].name.as_str();
                if matches!(map_name, "HashMap" | "BTreeMap" | "IndexMap" | "UnordMap")
                    && !self.sema.types.is_unsized(key_ty)
                {
                    let (tmod, tgens) = {
                        let tpl = &self.sema.generic_types[tgid.0 as usize];
                        (tpl.mod_id, tpl.generics.clone())
                    };
                    let mut margs = vec![MonoArg::Type(key_ty), MonoArg::Type(val_ty)];
                    let mut ok = tgens.len() >= 2;
                    for gp in tgens.iter().skip(2) {
                        if let GenericParam::Type(__tp) = gp && let TypeGenericParam {
                            default: Some(def_te),
                            ..
                        } = __tp.as_ref()
                            && let Ok(dt) = self.sema.resolve_type(def_te, tmod, None)
                        {
                            margs.push(MonoArg::Type(dt));
                        } else {
                            ok = false;
                            break;
                        }
                    }
                    if ok
                        && let Ok(mt) = self
                            .sema
                            .instantiate_generic_type_mono(tgid, margs, expr.span)
                    {
                        return Some(mt);
                    }
                }
                None
            }
            _ => self.unwrap_var_use_from(expr, name, expected),
        }
    }
}
