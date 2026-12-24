//! Post-pass tuple destructuring, match-arm tuple inference, and slice-pattern `let` hints.

use super::*;

impl<'a> BodyChecker<'a> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn infer_let_tuple_post_pass(
        &mut self,
        ie: &Expr,
        elems: &[Pat],
        tuple_exprs: Option<&[Expr]>,
        mut inferred_elems: Vec<Option<TypeId>>,
        tri_match_scrutinee: Option<&Expr>,
        rem: &[Stmt],
        block: &Block,
        mut hint_ty: Option<TypeId>,
    ) -> Option<TypeId> {
        // For `let (a, b, c) = unsafe { slice.align_to() };` where `b` has
        // inferred type `&[U]` / `&mut [U]`, fill `a` and `c` from `slice`.
        if inferred_elems.len() == 3
            && inferred_elems[1].is_some()
            && (inferred_elems[0].is_none() || inferred_elems[2].is_none())
        {
            let mut inner_ie = ie;
            while let ExprKind::Block { block: ib, .. } = &inner_ie.kind {
                if ib.stmts.is_empty()
                    && let Some(t) = ib.tail.as_deref()
                {
                    inner_ie = t;
                } else {
                    break;
                }
            }
            if let ExprKind::MethodCall(__mc) = &inner_ie.kind
                && let MethodCallExpr {
                    receiver: a_recv,
                    method: a_m,
                    ty_args: a_ta,
                    args: a_args,
                    ..
                } = __mc.as_ref()
                && matches!(a_m.as_str(), "align_to" | "align_to_mut")
                && a_ta.is_empty()
                && a_args.is_empty()
                && let Some(rty) = self.quick_infer_expr_ty(a_recv)
            {
                let is_mut_align = a_m == "align_to_mut";
                let elem_ty = self.sema.vec_elem_ty(rty).or_else(|| {
                    let inner = self.sema.types.deref_inner(rty).unwrap_or(rty);
                    match self.sema.types.get(inner) {
                        TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                        _ => None,
                    }
                });
                if let Some(et) = elem_ty {
                    let sl = self.sema.types.intern_slice(et);
                    let sl_ref = self.sema.types.intern_ref(is_mut_align, sl);
                    if inferred_elems[0].is_none() {
                        inferred_elems[0] = Some(sl_ref);
                    }
                    if inferred_elems[2].is_none() {
                        inferred_elems[2] = Some(sl_ref);
                    }
                }
            }
        }
        if inferred_elems.iter().any(Option::is_some) && inferred_elems.iter().any(Option::is_none)
        {
            let mut peeled_ie = ie;
            while let ExprKind::Block { block: ib, .. } = &peeled_ie.kind {
                if ib.stmts.is_empty()
                    && let Some(t) = ib.tail.as_deref()
                {
                    peeled_ie = t;
                } else {
                    break;
                }
            }
            let (mut call_expr, is_try) = match &peeled_ie.kind {
                ExprKind::Try(inner) => (inner.as_ref(), true),
                ExprKind::MethodCall(__mc1)
                    if let MethodCallExpr {
                        receiver, method, ..
                    } = __mc1.as_ref()
                        && matches!(method.as_str(), "unwrap" | "expect") =>
                {
                    (receiver.as_ref(), true)
                }
                _ => {
                    if let Some(scrut) = tri_match_scrutinee {
                        (scrut, true)
                    } else {
                        (peeled_ie, false)
                    }
                }
            };
            if is_try {
                while let ExprKind::MethodCall(__mc) = &call_expr.kind
                    && let MethodCallExpr {
                        receiver, method, ..
                    } = __mc.as_ref()
                    && method == "map_err"
                {
                    call_expr = receiver.as_ref();
                }
            }
            let is_await = if let ExprKind::Field {
                base,
                field: FieldName::Named(fnm),
            } = &call_expr.kind
                && fnm == "await"
            {
                call_expr = base.as_ref();
                true
            } else {
                false
            };
            if let ExprKind::MethodCall(__mc) = &call_expr.kind
                && let MethodCallExpr {
                    receiver: m_recv,
                    method: m_name,
                    ty_args: m_ta,
                    args: m_args,
                    ..
                } = __mc.as_ref()
                && let Some(raw_rty) = self.quick_infer_expr_ty(m_recv)
            {
                let rty = self.sema.types.deref_inner(raw_rty).unwrap_or(raw_rty);
                if let Some((_, imp_subst, fdecl, _, fn_mod, _)) = self
                    .sema
                    .find_generic_impl_method(rty, m_name)
                    .or_else(|| self.sema.find_trait_impl_method(rty, m_name, None))
                    && let Some((unify_mod, tup_tes)) = fdecl.ret.as_ref().and_then(|ret_te| {
                        let eff_ret = if is_await {
                            match &ret_te.kind {
                                TypeExprKind::ImplTrait(__it) => {
                                    let ImplTraitTypeExpr { assoc_bounds, .. } = __it.as_ref();
                                    assoc_bounds.iter().find_map(|(_, aname, ate)| {
                                        (aname == "Output").then_some(ate.clone())
                                    })?
                                }
                                _ => ret_te.clone(),
                            }
                        } else {
                            ret_te.clone()
                        };
                        let (umod, exp_ret) = self.expand_type_alias_for_unify(fn_mod, eff_ret);
                        if is_try {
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
                                Some((umod, tes.clone()))
                            } else {
                                None
                            }
                        } else if let TypeExprKind::Tuple(tes) = &exp_ret.kind {
                            Some((umod, tes.clone()))
                        } else {
                            None
                        }
                    })
                    && tup_tes.len() == inferred_elems.len()
                {
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    for (gp, ga) in fdecl.generics.iter().zip(m_ta.iter()) {
                        match (gp, ga) {
                            (GenericParam::Type(__tp), GenericArg::Type(te))
                                if let TypeGenericParam { name, .. } = __tp.as_ref()
                                    && !type_expr_has_infer(te) =>
                            {
                                if let Ok(t) = self.sema.resolve_type(te, self.mod_id, self.self_ty)
                                {
                                    inf_t.insert(name.clone(), t);
                                }
                            }
                            (GenericParam::Const(__cp), GenericArg::Const(ce)) => {
                                let ConstGenericParam {
                                    name, ty: cty_te, ..
                                } = __cp.as_ref();
                                if let Ok(cty) = self.sema.resolve_type(cty_te, fn_mod, Some(rty))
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
                    for (slot, rte) in inferred_elems.iter().zip(tup_tes.iter()) {
                        if let Some(st) = *slot {
                            let before = inf_t.len() + inf_c.len();
                            self.sema.unify_type_expr(
                                rte,
                                st,
                                &fdecl.generics,
                                &mut inf_t,
                                &mut inf_c,
                                fn_mod,
                                Some(rty),
                            );
                            if inf_t.len() + inf_c.len() == before && unify_mod != fn_mod {
                                self.sema.unify_type_expr(
                                    rte,
                                    st,
                                    &fdecl.generics,
                                    &mut inf_t,
                                    &mut inf_c,
                                    unify_mod,
                                    Some(rty),
                                );
                            }
                        }
                    }
                    for (slot, rte) in inferred_elems.iter_mut().zip(tup_tes.iter()) {
                        if slot.is_none()
                            && let Some(rt) = self
                                .try_resolve_under(
                                    rte,
                                    fn_mod,
                                    Some(rty),
                                    Some(&imp_subst),
                                    &inf_t,
                                    &inf_c,
                                )
                                .or_else(|| {
                                    (unify_mod != fn_mod)
                                        .then(|| {
                                            self.try_resolve_under(
                                                rte,
                                                unify_mod,
                                                Some(rty),
                                                Some(&imp_subst),
                                                &inf_t,
                                                &inf_c,
                                            )
                                        })
                                        .flatten()
                                })
                        {
                            *slot = Some(rt);
                        }
                    }
                }
            }
            if let ExprKind::Call {
                callee,
                args: cargs,
            } = &call_expr.kind
                && let ExprKind::Path { segs, args: __pa } = &callee.kind
                && __pa.parent_ty_args().is_empty()
                && __pa.ty_args().is_empty()
            {
                if let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id) {
                    let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
                    let tup_tes_opt = tpl.decl.ret.as_ref().and_then(|ret_te| {
                        if is_try {
                            if let TypeExprKind::Path {
                                segs: rsegs,
                                args: rargs,
                            } = &ret_te.kind
                                && matches!(
                                    rsegs.last().map(String::as_str),
                                    Some("Result" | "Option")
                                )
                                && (rargs.len() == 1 || rargs.len() == 2)
                                && let GenericArg::Type(ok_te) = &rargs[0]
                                && let TypeExprKind::Tuple(tes) = &ok_te.kind
                            {
                                Some(tes.as_slice())
                            } else {
                                None
                            }
                        } else if let TypeExprKind::Tuple(tes) = &ret_te.kind {
                            Some(tes.as_slice())
                        } else {
                            None
                        }
                    });
                    if let Some(tup_tes) = tup_tes_opt
                        && tup_tes.len() == inferred_elems.len()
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
                        for (slot, rte) in inferred_elems.iter().zip(tup_tes.iter()) {
                            if let Some(st) = *slot {
                                self.sema.unify_type_expr(
                                    rte,
                                    st,
                                    &tpl.decl.generics,
                                    &mut inf_t,
                                    &mut inf_c,
                                    tpl.mod_id,
                                    None,
                                );
                            }
                        }
                        for (slot, rte) in inferred_elems.iter_mut().zip(tup_tes.iter()) {
                            if slot.is_none()
                                && let Some(rt) = self
                                    .try_resolve_under(rte, tpl.mod_id, None, None, &inf_t, &inf_c)
                            {
                                *slot = Some(rt);
                            }
                        }
                    }
                } else if segs.len() >= 2
                    && let Some(raw_gid) = self
                        .sema
                        .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                    && let gid = self.unwrap_generic_type_alias(raw_gid)
                    && let Some((_, imp, fdecl, _)) = self
                        .sema
                        .find_generic_impl_for_type_template(gid, segs.last().unwrap())
                {
                    let imp_mod = imp.mod_id;
                    let mut all_gens = imp.block.generics.clone();
                    all_gens.extend(fdecl.generics.iter().cloned());
                    let imp_target = imp.block.target.clone();
                    let replace_self = |te: &TypeExpr| -> TypeExpr {
                        if matches!(
                            &te.kind,
                            TypeExprKind::Path { segs, args }
                                if segs.len() == 1
                                    && args.is_empty()
                                    && segs[0] == "Self"
                        ) {
                            imp_target.clone()
                        } else {
                            te.clone()
                        }
                    };
                    let tup_tes_opt = fdecl.ret.as_ref().and_then(|ret_te| {
                        let (umod, exp_ret) =
                            self.expand_type_alias_for_unify(imp_mod, ret_te.clone());
                        if is_try {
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
                                Some((umod, tes.clone()))
                            } else {
                                None
                            }
                        } else if let TypeExprKind::Tuple(tes) = &exp_ret.kind {
                            Some((umod, tes.clone()))
                        } else {
                            None
                        }
                    });
                    if let Some((umod, tup_tes)) = tup_tes_opt
                        && tup_tes.len() == inferred_elems.len()
                    {
                        let mut inf_t = BTreeMap::new();
                        let mut inf_c = BTreeMap::new();
                        let typed_params: Vec<&TypeExpr> = fdecl
                            .params
                            .iter()
                            .filter_map(|p| match p {
                                FnParam::Typed { ty, .. } => Some(ty),
                                _ => None,
                            })
                            .collect();
                        for (ca, pte) in cargs.iter().zip(typed_params.iter()) {
                            if let Some(at) = self.quick_infer_expr_ty(ca) {
                                let eff_p = replace_self(pte);
                                self.sema.unify_type_expr(
                                    &eff_p, at, &all_gens, &mut inf_t, &mut inf_c, imp_mod, None,
                                );
                            }
                        }
                        for (slot, rte) in inferred_elems.iter().zip(tup_tes.iter()) {
                            if let Some(st) = *slot {
                                let eff_r = replace_self(rte);
                                self.sema.unify_type_expr(
                                    &eff_r, st, &all_gens, &mut inf_t, &mut inf_c, umod, None,
                                );
                            }
                        }
                        let self_resolved = self.try_resolve_under(
                            &imp_target,
                            imp_mod,
                            None,
                            None,
                            &inf_t,
                            &inf_c,
                        );
                        for (slot, rte) in inferred_elems.iter_mut().zip(tup_tes.iter()) {
                            if slot.is_none() {
                                let eff_r = replace_self(rte);
                                if let Some(rt) = self.try_resolve_under(
                                    &eff_r,
                                    umod,
                                    self_resolved,
                                    None,
                                    &inf_t,
                                    &inf_c,
                                ) {
                                    *slot = Some(rt);
                                }
                            }
                        }
                    }
                } else if segs.len() >= 2
                    && let Some(pty) = self.sema.resolve_type_path(
                        &segs[..segs.len() - 1],
                        self.mod_id,
                        self.self_ty,
                    )
                    && let Some((_, imp_subst, fdecl, _, fn_mod, _)) = self
                        .sema
                        .find_generic_impl_method(pty, segs.last().unwrap())
                        .or_else(|| {
                            self.sema
                                .find_trait_impl_method(pty, segs.last().unwrap(), None)
                        })
                {
                    let tup_tes_opt = fdecl.ret.as_ref().and_then(|ret_te| {
                        let (umod, exp_ret) =
                            self.expand_type_alias_for_unify(fn_mod, ret_te.clone());
                        if is_try {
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
                                Some((umod, tes.clone()))
                            } else {
                                None
                            }
                        } else if let TypeExprKind::Tuple(tes) = &exp_ret.kind {
                            Some((umod, tes.clone()))
                        } else {
                            None
                        }
                    });
                    if let Some((umod, tup_tes)) = tup_tes_opt
                        && tup_tes.len() == inferred_elems.len()
                    {
                        let mut inf_t = BTreeMap::new();
                        let mut inf_c = BTreeMap::new();
                        for (slot, rte) in inferred_elems.iter().zip(tup_tes.iter()) {
                            if let Some(st) = *slot {
                                self.sema.unify_type_expr(
                                    rte,
                                    st,
                                    &fdecl.generics,
                                    &mut inf_t,
                                    &mut inf_c,
                                    umod,
                                    Some(pty),
                                );
                            }
                        }
                        for (slot, rte) in inferred_elems.iter_mut().zip(tup_tes.iter()) {
                            if slot.is_none()
                                && let Some(rt) = self.try_resolve_under(
                                    rte,
                                    umod,
                                    Some(pty),
                                    Some(&imp_subst),
                                    &inf_t,
                                    &inf_c,
                                )
                            {
                                *slot = Some(rt);
                            }
                        }
                    }
                }
            } else if let ExprKind::MethodCall(__mc) = &call_expr.kind
                && let MethodCallExpr {
                    receiver,
                    method,
                    args,
                    ..
                } = __mc.as_ref()
            {
                let (eff_recv, eff_method, is_then_unzip) = if method == "unzip"
                    && args.is_empty()
                    && let ExprKind::MethodCall(__mc) = &receiver.kind
                    && let MethodCallExpr {
                        method: tm,
                        args: ta,
                        ..
                    } = __mc.as_ref()
                    && tm == "then"
                    && ta.len() == 1
                    && let ExprKind::Closure {
                        params: cparams,
                        body: cbody,
                        ..
                    } = &ta[0].kind
                    && cparams.is_empty()
                {
                    let mut cb = cbody.as_ref();
                    while let ExprKind::Block { block: b, .. } = &cb.kind {
                        if b.stmts.is_empty()
                            && let Some(t) = b.tail.as_deref()
                        {
                            cb = t;
                        } else {
                            break;
                        }
                    }
                    if let ExprKind::MethodCall(__mc) = &cb.kind
                        && let MethodCallExpr {
                            receiver: ir,
                            method: im,
                            ..
                        } = __mc.as_ref()
                    {
                        (ir.as_ref(), im.as_str(), true)
                    } else {
                        (receiver.as_ref(), method.as_str(), false)
                    }
                } else {
                    (receiver.as_ref(), method.as_str(), false)
                };
                if let Some(raw_rty) = self.quick_infer_expr_ty(eff_recv) {
                    let mut recv_cands = Vec::with_capacity(4);
                    let mut cur = raw_rty;
                    for _ in 0..3 {
                        recv_cands.push(cur);
                        if let TypeKind::Array { elem, .. } = *self.sema.types.get(cur) {
                            recv_cands.push(self.sema.types.intern_slice(elem));
                        }
                        if let Some(inner) = self.sema.types.deref_inner(cur) {
                            cur = inner;
                        } else {
                            break;
                        }
                    }
                    let found_m = recv_cands.into_iter().find_map(|cand| {
                        self.sema
                            .find_generic_impl_method(cand, eff_method)
                            .or_else(|| self.sema.find_trait_impl_method(cand, eff_method, None))
                            .map(|m| (cand, m))
                    });
                    let ogid_opt = is_then_unzip.then(|| self.sema.core_option_gid()).flatten();
                    if let Some((pty, (_, imp_subst, fdecl, _, fn_mod, _))) = found_m
                        && let Some((umod, tup_tes)) = fdecl.ret.as_ref().and_then(|ret_te| {
                            let (umod, exp_ret) =
                                self.expand_type_alias_for_unify(fn_mod, ret_te.clone());
                            if is_try {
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
                                    Some((umod, tes.clone()))
                                } else {
                                    None
                                }
                            } else if let TypeExprKind::Tuple(tes) = &exp_ret.kind {
                                Some((umod, tes.clone()))
                            } else {
                                None
                            }
                        })
                        && tup_tes.len() == inferred_elems.len()
                    {
                        let mut inf_t = BTreeMap::new();
                        let mut inf_c = BTreeMap::new();
                        for (slot, rte) in inferred_elems.iter().zip(tup_tes.iter()) {
                            if let Some(st) = *slot {
                                let eff_st = if let Some(ogid) = ogid_opt {
                                    self.sema
                                        .mono_type_origin
                                        .get(&st)
                                        .and_then(|(g, ma)| {
                                            (*g == ogid).then(|| match ma.first() {
                                                Some(MonoArg::Type(t)) => Some(*t),
                                                _ => None,
                                            })
                                        })
                                        .flatten()
                                        .unwrap_or(st)
                                } else {
                                    st
                                };
                                self.sema.unify_type_expr(
                                    rte,
                                    eff_st,
                                    &fdecl.generics,
                                    &mut inf_t,
                                    &mut inf_c,
                                    umod,
                                    Some(pty),
                                );
                            }
                        }
                        for (slot, rte) in inferred_elems.iter_mut().zip(tup_tes.iter()) {
                            if slot.is_none()
                                && let Some(rt) = self.try_resolve_under(
                                    rte,
                                    umod,
                                    Some(pty),
                                    Some(&imp_subst),
                                    &inf_t,
                                    &inf_c,
                                )
                            {
                                let wrapped = if let Some(ogid) = ogid_opt {
                                    self.sema
                                        .instantiate_generic_type_mono(
                                            ogid,
                                            vec![MonoArg::Type(rt)],
                                            ie.span,
                                        )
                                        .ok()
                                } else {
                                    Some(rt)
                                };
                                if let Some(w) = wrapped {
                                    *slot = Some(w);
                                }
                            }
                        }
                    }
                }
            }
        }
        if let ExprKind::Match { scrutinee, arms } = &ie.kind
                                    && (inferred_elems.iter().any(Option::is_some)
                                        || arms.iter().any(|arm| {
                                            matches!(
                                                &arm.body.kind,
                                                ExprKind::Block { block: b, .. }
                                                    if b.tail.as_deref().is_some_and(|t| {
                                                        matches!(&t.kind, ExprKind::Tuple(es) if es.len() == elems.len())
                                                    })
                                                    && b.stmts.iter().any(|st| {
                                                        matches!(
                                                            &st.kind,
                                                            StmtKind::Let(__ls)
                                                                if matches!(__ls.as_ref(), LetStmt { init: Some(linit), .. } if expr_needs_inference_hint(linit)
                                                                    || self.expr_has_unbound_generic_ret(linit)))
                                                    })
                                            )
                                        }))
                                {
                                    fn collect_match_tuples<'b>(
                                        e: &'b Expr,
                                        out: &mut Vec<(Option<&'b Block>, &'b [Expr])>,
                                        depth: usize,
                                    ) {
                                        if depth >= 6 {
                                            return;
                                        }
                                        match &e.kind {
                                            ExprKind::Tuple(es) => out.push((None, es.as_slice())),
                                            ExprKind::Block { block, .. } => {
                                                if let Some(t) = block.tail.as_deref() {
                                                    if let ExprKind::Tuple(es) = &t.kind {
                                                        out.push((Some(block), es.as_slice()));
                                                    } else {
                                                        collect_match_tuples(t, out, depth + 1);
                                                    }
                                                }
                                            }
                                            ExprKind::Match { .. } => {}
                                            ExprKind::If {
                                                then_blk,
                                                else_expr,
                                                ..
                                            } => {
                                                if let Some(t) = then_blk.tail.as_deref() {
                                                    if let ExprKind::Tuple(es) = &t.kind {
                                                        out.push((Some(then_blk), es.as_slice()));
                                                    } else {
                                                        collect_match_tuples(t, out, depth + 1);
                                                    }
                                                }
                                                if let Some(ee) = else_expr {
                                                    collect_match_tuples(ee, out, depth + 1);
                                                }
                                            }
                                            _ => {}
                                        }
                                    }
                                    let scrut_ty = self.quick_infer_expr_ty(scrutinee);
                                    let mut filled = inferred_elems.clone();
                                    let mut slot_ok: Vec<Option<TypeId>> = vec![None; filled.len()];
                                    let mut slot_err: Vec<Option<TypeId>> =
                                        vec![None; filled.len()];
                                    let mut slot_some: Vec<Option<TypeId>> =
                                        vec![None; filled.len()];
                                    let mut slot_untyped_int: Vec<bool> =
                                        vec![false; filled.len()];
                                    let mut slot_untyped_float: Vec<bool> =
                                        vec![false; filled.len()];
                                    for arm in arms {
                                        let mut tups = Vec::new();
                                        collect_match_tuples(&arm.body, &mut tups, 0);
                                        if tups.is_empty() {
                                            continue;
                                        }
                                        let mark = self.hint_env.len();
                                        if let Some(sty) = scrut_ty {
                                            self.push_pat_hint_bindings(&arm.pat, sty, "");
                                        }
                                        for (blk_opt, es) in tups {
                                            if es.len() != filled.len() {
                                                continue;
                                            }
                                            let bmark = self.hint_env.len();
                                            if let Some(blk) = blk_opt {
                                                for st in &blk.stmts {
                                                    if let StmtKind::Let(__ls) =
                                                        &st.kind && let LetStmt { pat, ty, init, .. } = __ls.as_ref()
                                                    {
                                                        let bt = ty
                                                            .as_ref()
                                                            .filter(|te| !type_expr_has_infer(te))
                                                            .and_then(|te| {
                                                                self.sema
                                                                    .resolve_type(
                                                                        te,
                                                                        self.mod_id,
                                                                        self.self_ty,
                                                                    )
                                                                    .ok()
                                                            })
                                                            .or_else(|| {
                                                                init.as_ref().and_then(|ie| {
                                                                    self.quick_infer_expr_ty(ie)
                                                                })
                                                            });
                                                        if let Some(bt) = bt {
                                                            self.push_pat_hint_bindings(
                                                                pat, bt, "",
                                                            );
                                                        }
                                                    }
                                                }
                                            }
                                            for (j, ej) in es.iter().enumerate() {
                                                let is_typed_vec_block = matches!(
                                                    &ej.kind,
                                                    ExprKind::Block { block: vb, .. }
                                                        if vb.tail.as_deref().is_some_and(|t| {
                                                            is_var_path(t, "__v")
                                                                || is_var_path(t, "__vec_lit")
                                                                || is_var_path(t, "__vec_buf")
                                                        })
                                                ) && !ast_util::expr_has_untyped_num_lit(ej);
                                                if !is_untyped_int_expr(ej)
                                                    && !is_untyped_float_expr(ej)
                                                    && (!expr_needs_inference_hint(ej)
                                                        || is_typed_vec_block)
                                                    && let Some(et) = self.quick_infer_expr_ty(ej)
                                                    && !self.sema.types.is_unsized(et)
                                                {
                                                    let keep_existing = match filled[j] {
                                                        Some(cur) if cur != et => {
                                                            (self.sema.types.is_int(cur)
                                                                && cur != TY_I32
                                                                && et == TY_I32)
                                                                || (self
                                                                    .sema
                                                                    .vec_elem_ty(cur)
                                                                    .is_some_and(|e| {
                                                                        e != TY_I32
                                                                            && self
                                                                                .sema
                                                                                .types
                                                                                .is_int(e)
                                                                    })
                                                                    && self.sema.vec_elem_ty(et)
                                                                        == Some(TY_I32))
                                                        }
                                                        _ => false,
                                                    };
                                                    if !keep_existing {
                                                        filled[j] = Some(et);
                                                    }
                                                } else if filled[j].is_none()
                                                    && is_untyped_int_expr(ej)
                                                {
                                                    slot_untyped_int[j] = true;
                                                } else if filled[j].is_none()
                                                    && is_untyped_float_expr(ej)
                                                {
                                                    slot_untyped_float[j] = true;
                                                } else if filled[j].is_none()
                                                    && let Some(blk) = blk_opt
                                                    && let PatKind::Ident {
                                                        name: out_nm,
                                                        subpat: None,
                                                        ..
                                                    } = &elems[j].kind
                                                    && let Some(local_init) =
                                                        blk.stmts.iter().rev().find_map(|st| {
                                                            if let StmtKind::Let(__ls) = &st.kind && let LetStmt {
                                                                pat:
                                                                    Pat {
                                                                        kind:
                                                                            PatKind::Ident {
                                                                                name: lnm,
                                                                                subpat: None,
                                                                                ..
                                                                            },
                                                                        ..
                                                                    },
                                                                init: Some(linit),
                                                                ..
                                                            } = __ls.as_ref()
                                                                && is_var_path(ej, lnm)
                                                            {
                                                                Some(linit)
                                                            } else {
                                                                None
                                                            }
                                                        })
                                                    && let Some(cty) = self
                                                        .infer_collection_ctor_hint(
                                                            out_nm,
                                                            local_init,
                                                            rem,
                                                            block.tail.as_deref(),
                                                            None,
                                                            false,
                                                        )
                                                    && !self.sema.types.is_unsized(cty)
                                                {
                                                    filled[j] = Some(cty);
                                                } else if filled[j].is_none()
                                                    && let ExprKind::Call { callee, args } =
                                                        &ej.kind
                                                    && args.len() == 1
                                                    && let ExprKind::Path { segs, args: __pa } = &callee.kind
                                                    && __pa.parent_ty_args().is_empty()
                                                    && __pa.ty_args().is_empty()
                                                    && let Some(it) =
                                                        self.quick_infer_expr_ty(&args[0])
                                                    && !self.sema.types.is_unsized(it)
                                                {
                                                    match segs.last().map(String::as_str) {
                                                        Some("Ok") if slot_ok[j].is_none() => {
                                                            slot_ok[j] = Some(it);
                                                        }
                                                        Some("Err") if slot_err[j].is_none() => {
                                                            slot_err[j] = Some(it);
                                                        }
                                                        Some("Some") if slot_some[j].is_none() => {
                                                            slot_some[j] = Some(it);
                                                        }
                                                        _ => {}
                                                    }
                                                }
                                            }
                                            self.hint_env.truncate(bmark);
                                        }
                                        self.hint_env.truncate(mark);
                                    }
                                    for j in 0..filled.len() {
                                        if let (Some(ot), Some(et)) = (slot_ok[j], slot_err[j])
                                            && let Some(rgid) = self.sema.core_result_gid()
                                            && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                                                rgid,
                                                vec![MonoArg::Type(ot), MonoArg::Type(et)],
                                                ie.span,
                                            )
                                        {
                                            filled[j] = Some(rt);
                                        } else if let Some(st) = slot_some[j]
                                            && let Some(ogid) = self.sema.core_option_gid()
                                            && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                                                ogid,
                                                vec![MonoArg::Type(st)],
                                                ie.span,
                                            )
                                        {
                                            filled[j] = Some(ot);
                                        }
                                    }
                                    if filled.iter().any(Option::is_some) {
                                        for j in 0..filled.len() {
                                            if filled[j].is_none() {
                                                if slot_untyped_int[j] {
                                                    filled[j] = Some(TY_I32);
                                                } else if slot_untyped_float[j] {
                                                    filled[j] = Some(TY_F64);
                                                }
                                            }
                                        }
                                    }
                                    if filled.iter().all(Option::is_some) {
                                        let concrete: Vec<TypeId> =
                                            filled.into_iter().flatten().collect();
                                        hint_ty = Some(self.sema.types.intern_tuple(concrete));
                                    }
                                } else if inferred_elems
                                    .iter()
                                    .all(|s| s.is_some_and(|t| t != TY_I32))
                                {
                                    let concrete: Vec<TypeId> =
                                        inferred_elems.into_iter().flatten().collect();
                                    hint_ty = Some(self.sema.types.intern_tuple(concrete));
                                } else if let Some((then_blk, ee)) = match &ie.kind {
                                    ExprKind::If {
                                        then_blk,
                                        else_expr: Some(ee),
                                        ..
                                    } => Some((then_blk.as_ref(), ee)),
                                    ExprKind::IfLet(il) => {
                                        il.else_expr.as_ref().map(|ee| (&il.then_blk, ee))
                                    }
                                    _ => None,
                                }
                                    && inferred_elems.iter().any(Option::is_some)
                                    && let Some(if_ty) = self
                                        .infer_if_branches_expected_with_seed(
                                            then_blk,
                                            ee,
                                            &inferred_elems,
                                            ie.span,
                                        )
                                        .or_else(|| {
                                            // `if c { let (a, b) = ctx.new_var(); (Some(a), Some(b)) } else { (None, None) }`
                                            // where one slot of `inferred_elems` is already known as `Option<WriteVar<T>>`.
                                            let tail_es = match then_blk.tail.as_deref().map(|e| &e.kind) {
                                                Some(ExprKind::Tuple(es)) if es.len() == inferred_elems.len() => es,
                                                _ => return None,
                                            };
                                            let ogid = self.sema.core_option_gid()?;
                                            let mut inner_names: Vec<(bool, String)> = Vec::with_capacity(tail_es.len());
                                            for te in tail_es {
                                                if let ExprKind::Call { callee, args } = &te.kind
                                                    && args.len() == 1
                                                    && let ExprKind::Path { segs, args: __pa } = &callee.kind
                                                    && __pa.parent_ty_args().is_empty()
                                                    && __pa.ty_args().is_empty()
                                                    && segs.last().map(String::as_str) == Some("Some")
                                                    && let ExprKind::Path { segs: aseg, args: __pa2 } = &args[0].kind
                                                    && aseg.len() == 1 && __pa2.parent_ty_args().is_empty() && __pa2.ty_args().is_empty()
                                                {
                                                    inner_names.push((true, aseg[0].clone()));
                                                } else if let ExprKind::Path { segs, args: __pa } = &te.kind
                                                    && segs.len() == 1 && __pa.parent_ty_args().is_empty() && __pa.ty_args().is_empty()
                                                {
                                                    inner_names.push((false, segs[0].clone()));
                                                } else {
                                                    return None;
                                                }
                                            }
                                            let mut found_call = None;
                                            for st in then_blk.stmts.iter().rev() {
                                                if let StmtKind::Let(__ls) = &st.kind && let LetStmt {
                                                    pat: Pat { kind: PatKind::Tuple { elems: pelems, rest_pos: None }, .. },
                                                    init: Some(linit),
                                                    ..
                                                } = __ls.as_ref()
                                                    && pelems.len() == inner_names.len()
                                                    && pelems.iter().zip(inner_names.iter()).all(|(p, (_, nm))| {
                                                        matches!(&p.kind, PatKind::Ident { name, subpat: None, .. } if name == nm)
                                                    })
                                                {
                                                    found_call = Some(linit);
                                                    break;
                                                }
                                            }
                                            let linit = found_call?;
                                            let (tpl_mod, tpl_self, imp_subst, fgens, ret_te) = match &linit.kind {
                                                ExprKind::MethodCall(__mc) if let MethodCallExpr { receiver, method, ty_args, args, .. } = __mc.as_ref() && ty_args.is_empty() => {
                                                    let rty_raw = self.quick_infer_expr_ty(receiver)?;
                                                    let rty = self.sema.types.deref_inner(rty_raw).unwrap_or(rty_raw);
                                                    let (_, imp_subst, fdecl, _, fn_mod, _) =
                                                        self.sema.find_generic_impl_method(rty, method)?;
                                                    if fdecl.generics.is_empty() || fdecl.params.len() != args.len() + 1 {
                                                        return None;
                                                    }
                                                    (fn_mod, Some(rty), Some(imp_subst), fdecl.generics.clone(), fdecl.ret.clone()?)
                                                }
                                                _ => return None,
                                            };
                                            let TypeExprKind::Tuple(ref ret_elems) = ret_te.kind else {
                                                return None;
                                            };
                                            if ret_elems.len() != inferred_elems.len() {
                                                return None;
                                            }
                                            let mut inf_t = BTreeMap::new();
                                            let mut inf_c = BTreeMap::new();
                                            for ((is_some, _), (ret_el, seed)) in inner_names.iter().zip(ret_elems.iter().zip(inferred_elems.iter())) {
                                                let Some(st) = *seed else { continue };
                                                let unwrapped = if *is_some {
                                                    let (g, ma) = self.sema.mono_type_origin.get(&st)?;
                                                    if *g != ogid { return None; }
                                                    match ma.first()? {
                                                        MonoArg::Type(t) => *t,
                                                        _ => return None,
                                                    }
                                                } else {
                                                    st
                                                };
                                                self.sema.unify_type_expr(
                                                    ret_el,
                                                    unwrapped,
                                                    &fgens,
                                                    &mut inf_t,
                                                    &mut inf_c,
                                                    tpl_mod,
                                                    tpl_self,
                                                );
                                            }
                                            if inf_t.is_empty() && inf_c.is_empty() {
                                                return None;
                                            }
                                            let mut out_elems = Vec::with_capacity(ret_elems.len());
                                            for ((is_some, _), ret_el) in inner_names.iter().zip(ret_elems.iter()) {
                                                let rt = self.try_resolve_under(
                                                    ret_el,
                                                    tpl_mod,
                                                    tpl_self,
                                                    imp_subst.as_ref(),
                                                    &inf_t,
                                                    &inf_c,
                                                )?;
                                                let final_t = if *is_some {
                                                    self.sema.instantiate_generic_type_mono(
                                                        ogid,
                                                        vec![MonoArg::Type(rt)],
                                                        ie.span,
                                                    ).ok()?
                                                } else {
                                                    rt
                                                };
                                                out_elems.push(final_t);
                                            }
                                            Some(self.sema.types.intern_tuple(out_elems))
                                        })
                                {
                                    hint_ty = Some(if_ty);
                                } else if inferred_elems.iter().all(Option::is_some) {
                                    let concrete: Vec<TypeId> =
                                        inferred_elems.into_iter().flatten().collect();
                                    hint_ty = Some(self.sema.types.intern_tuple(concrete));
                                } else if elems.len() == 2
                                    && matches!(
                                        &ie.kind,
                                        ExprKind::MethodCall(__mc)
                                            if { let MethodCallExpr { method, ty_args, .. } = __mc.as_ref(); method == "partition" && ty_args.is_empty() })
                                    && let Some(b_ty) = inferred_elems[0].or(inferred_elems[1])
                                {
                                    hint_ty = Some(self.sema.types.intern_tuple(vec![b_ty, b_ty]));
                                } else if elems.len() == 2
                                    && let Some(r0) = inferred_elems[0]
                                    && inferred_elems[1].is_none()
                                    && let Some((rgid, rmargs)) =
                                        self.sema.mono_type_origin.get(&r0).cloned()
                                    && self.sema.generic_types[rgid.0 as usize].name == "Ref"
                                    && let Some(&MonoArg::Type(b_ty)) = rmargs.first()
                                {
                                    hint_ty = Some(self.sema.types.intern_tuple(vec![r0, b_ty]));
                                } else if inferred_elems.iter().any(Option::is_some)
                                    && let ExprKind::Call { callee, .. } = &ie.kind
                                    && let ExprKind::Path { segs, args: __pa } = &callee.kind
                                    && __pa.parent_ty_args().is_empty()
                                    && __pa.ty_args().is_empty()
                                    && let Some(gfid) =
                                        self.sema.resolve_generic_fn_path(segs, self.mod_id)
                                {
                                    let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
                                    if let Some(TypeExpr {
                                        kind: TypeExprKind::Tuple(ret_tes),
                                        ..
                                    }) = &tpl.decl.ret
                                        && ret_tes.len() == inferred_elems.len()
                                    {
                                        let mut inf_types = BTreeMap::new();
                                        let mut inf_consts = BTreeMap::new();
                                        for (rte, opt_t) in
                                            ret_tes.iter().zip(inferred_elems.iter())
                                        {
                                            if let Some(t) = *opt_t {
                                                self.sema.unify_type_expr(
                                                    rte,
                                                    t,
                                                    &tpl.decl.generics,
                                                    &mut inf_types,
                                                    &mut inf_consts,
                                                    tpl.mod_id,
                                                    None,
                                                );
                                            }
                                        }
                                        let mut concrete = Vec::with_capacity(ret_tes.len());
                                        let mut ok = true;
                                        for (rte, opt_t) in
                                            ret_tes.iter().zip(inferred_elems.iter())
                                        {
                                            if let Some(t) = *opt_t {
                                                concrete.push(t);
                                            } else if let Some(rt) = self.try_resolve_under(
                                                rte,
                                                tpl.mod_id,
                                                None,
                                                None,
                                                &inf_types,
                                                &inf_consts,
                                            ) {
                                                concrete.push(rt);
                                            } else {
                                                ok = false;
                                                break;
                                            }
                                        }
                                        if ok {
                                            hint_ty = Some(self.sema.types.intern_tuple(concrete));
                                        }
                                    }
                                } else if let Some(es) = tuple_exprs
                                    && inferred_elems.iter().any(Option::is_some)
                                {
                                    let mut checked_es = Vec::with_capacity(es.len());
                                    let mut tys = Vec::with_capacity(es.len());
                                    let mut ok = true;
                                    for (e, eh) in es.iter().zip(inferred_elems.iter()) {
                                        if let Ok(he) = self.check_expr(e, *eh) {
                                            tys.push(he.ty);
                                            checked_es.push(he);
                                        } else {
                                            ok = false;
                                            break;
                                        }
                                    }
                                    if ok {
                                        let _ = checked_es;
                                        hint_ty = Some(self.sema.types.intern_tuple(tys));
                                    }
                                } else if inferred_elems.iter().any(Option::is_some)
                                    && let (
                                        ExprKind::MethodCall(__mc),
                                        is_try_fold,
                                    ) = match &ie.kind {
                                        ExprKind::Try(inner) => (&inner.kind, true),
                                        other => (other, false),
                                    }
                                    && let MethodCallExpr {
                                        method,
                                        ty_args,
                                        args: margs,
                                        ..
                                    } = __mc.as_ref()
                                    && ((method == "fold" && !is_try_fold)
                                        || (method == "try_fold" && is_try_fold))
                                    && ty_args.is_empty()
                                    && margs.len() == 2
                                    && let ExprKind::Tuple(es) = &margs[0].kind
                                    && es.len() == inferred_elems.len()
                                {
                                    let mut tys = Vec::with_capacity(es.len());
                                    let mut ok = true;
                                    for (e, eh) in es.iter().zip(inferred_elems.iter()) {
                                        if let Some(t) = *eh {
                                            tys.push(t);
                                        } else if !is_untyped_int_expr(e)
                                            && !is_untyped_float_expr(e)
                                            && let Some(t) = self.quick_infer_expr_ty(e)
                                            && !self.sema.types.is_unsized(t)
                                        {
                                            tys.push(t);
                                        } else if let Ok(he) = self.check_expr(e, None) {
                                            tys.push(he.ty);
                                        } else {
                                            ok = false;
                                            break;
                                        }
                                    }
                                    if ok {
                                        let tup = self.sema.types.intern_tuple(tys);
                                        hint_ty = Some(tup);
                                    }
                                } else if elems.iter().any(|p| {
                                    matches!(
                                        &p.kind,
                                        PatKind::Slice(__sl) if matches!(__sl.as_ref(), SlicePat {
                                            rest: None,
                                            ..
                                        }))
                                }) && let ExprKind::MethodCall(__mc) = &ie.kind && let MethodCallExpr {
                                    receiver,
                                    method,
                                    ty_args,
                                    args: margs,
                                    ..
                                } = __mc.as_ref()
                                    && ty_args.is_empty()
                                    && margs.is_empty()
                                    && let Some(rty_raw) = self.quick_infer_expr_ty(receiver)
                                {
                                    let rty = self.sema.types.deref_inner(rty_raw).unwrap_or(rty_raw);
                                    if let Some((_, imp_subst, fdecl, _, imp_mod, _)) =
                                        self.sema.find_generic_impl_method(rty, method)
                                        && !fdecl.generics.is_empty()
                                        && let Some(TypeExpr {
                                            kind: TypeExprKind::Tuple(ret_tes),
                                            ..
                                        }) = &fdecl.ret
                                        && ret_tes.len() == elems.len()
                                    {
                                        let mut inf_t = BTreeMap::new();
                                        let mut inf_c = BTreeMap::new();
                                        for (j, (ep, rte)) in
                                            elems.iter().zip(ret_tes.iter()).enumerate()
                                        {
                                            if let PatKind::Slice(__sl) = &ep.kind && let SlicePat {
                                                prefix,
                                                rest: None,
                                                suffix,
                                                ..
                                            } = __sl.as_ref()
                                                && let TypeExprKind::Array(_, len_e) = &rte.kind
                                                && let ExprKind::Path { segs: lsegs, args: __pa } = &len_e.kind
                                                && lsegs.len() == 1
                                                && __pa.parent_ty_args().is_empty()
                                                && __pa.ty_args().is_empty()
                                                && let Some(GenericParam::Const(__cp)) = fdecl.generics.iter().find(|gp| {
                                                    matches!(gp, GenericParam::Const(__cp1) if { let ConstGenericParam { name, .. } = __cp1.as_ref(); name == &lsegs[0] })
                                                }) && let ConstGenericParam {
                                                    name: cname,
                                                    ty: cty_te,
                                                    ..
                                                } = __cp.as_ref()
                                                && let Some(cty) = self.try_resolve_under(
                                                    cty_te,
                                                    imp_mod,
                                                    Some(rty),
                                                    Some(&imp_subst),
                                                    &inf_t,
                                                    &inf_c,
                                                )
                                            {
                                                let n = (prefix.len() + suffix.len()) as i128;
                                                inf_c.insert(cname.clone(), (n, cty));
                                            }
                                            if let Some(t) = inferred_elems[j] {
                                                self.sema.unify_type_expr(
                                                    rte,
                                                    t,
                                                    &fdecl.generics,
                                                    &mut inf_t,
                                                    &mut inf_c,
                                                    imp_mod,
                                                    Some(rty),
                                                );
                                            }
                                        }
                                        if !inf_c.is_empty() || !inf_t.is_empty() {
                                            let mut concrete = Vec::with_capacity(ret_tes.len());
                                            let mut ok = true;
                                            for rte in ret_tes {
                                                if let Some(rt) = self.try_resolve_under(
                                                    rte,
                                                    imp_mod,
                                                    Some(rty),
                                                    Some(&imp_subst),
                                                    &inf_t,
                                                    &inf_c,
                                                ) {
                                                    concrete.push(rt);
                                                } else {
                                                    ok = false;
                                                    break;
                                                }
                                            }
                                            if ok {
                                                hint_ty =
                                                    Some(self.sema.types.intern_tuple(concrete));
                                            }
                                        }
                                    }
                                }

        hint_ty
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn infer_let_slice_pat_hint(
        &mut self,
        pat: &Pat,
        init: &Option<Expr>,
        block: &Block,
        stmt_idx: usize,
        expected: Option<TypeId>,
        ann_ty: Option<TypeId>,
        mut hint_ty: Option<TypeId>,
    ) -> Option<TypeId> {
        if ann_ty.is_none()
            && let PatKind::Slice(__sl) = &pat.kind
            && let SlicePat {
                prefix,
                rest: None,
                suffix,
                ..
            } = __sl.as_ref()
            && let Some(ie) = init
            && (self.expr_has_unbound_generic_ret(ie) || expr_needs_inference_hint(ie))
        {
            let n = (prefix.len() + suffix.len()) as u64;
            let rem = &block.stmts[stmt_idx + 1..];
            let elem_ty = prefix
                .iter()
                .chain(suffix.iter())
                .find_map(|p| {
                    if let PatKind::Ident {
                        name, subpat: None, ..
                    } = &p.kind
                    {
                        self.infer_local_hint(name, rem, block.tail.as_deref(), expected)
                            .filter(|&t| !self.sema.types.is_unsized(t))
                            .or_else(|| {
                                for (j, rst) in rem.iter().enumerate() {
                                    if let StmtKind::Let(__ls) = &rst.kind
                                        && let LetStmt {
                                            pat:
                                                Pat {
                                                    kind:
                                                        PatKind::Ident {
                                                            name: arr_name,
                                                            subpat: None,
                                                            ..
                                                        },
                                                    ..
                                                },
                                            ty: None,
                                            init:
                                                Some(Expr {
                                                    kind: ExprKind::Array(es),
                                                    ..
                                                }),
                                            ..
                                        } = __ls.as_ref()
                                        && es.iter().any(|e| is_var_path(e, name))
                                        && let Some(arr_ty) = self.infer_local_hint(
                                            arr_name,
                                            &rem[j + 1..],
                                            block.tail.as_deref(),
                                            expected,
                                        )
                                        && let TypeKind::Array { elem, .. } =
                                            *self.sema.types.get(arr_ty)
                                    {
                                        return Some(elem);
                                    }
                                }
                                None
                            })
                    } else {
                        None
                    }
                })
                .or_else(|| {
                    // Unwrap `foo(args).ok_or(...)?` -> `Option<[T; N]>` -> `T`.
                    let mut cur = ie;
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
                                cur = receiver
                            }
                            _ => break,
                        }
                    }
                    if let ExprKind::Call { callee, .. } = &cur.kind
                        && let ExprKind::Path { segs, .. } = &callee.kind
                        && let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id)
                    {
                        let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
                        if let Some(ret_te) = &tpl.decl.ret {
                            let arr_te = match &ret_te.kind {
                                TypeExprKind::Array(elem, _) => Some(elem.as_ref()),
                                TypeExprKind::Path { args, .. } => {
                                    args.first().and_then(|ga| match ga {
                                        GenericArg::Type(TypeExpr {
                                            kind: TypeExprKind::Array(elem, _),
                                            ..
                                        }) => Some(elem.as_ref()),
                                        _ => None,
                                    })
                                }
                                _ => None,
                            };
                            if let Some(ete) = arr_te {
                                return self.sema.resolve_type(ete, tpl.mod_id, None).ok();
                            }
                        }
                    } else if let ExprKind::MethodCall(__mc) = &cur.kind
                        && let MethodCallExpr {
                            receiver,
                            method,
                            ty_args,
                            ..
                        } = __mc.as_ref()
                        && ty_args.is_empty()
                        && let Some(rty_raw) = self.quick_infer_expr_ty(receiver)
                    {
                        let rty = self.sema.types.deref_inner(rty_raw).unwrap_or(rty_raw);
                        if let Some((_, imp_subst, fdecl, _, fn_mod, _)) = self
                            .sema
                            .find_generic_impl_method(rty, method)
                            .or_else(|| self.sema.find_trait_impl_method(rty, method, None))
                            && let Some(ret_te) = &fdecl.ret
                        {
                            let arr_te = match &ret_te.kind {
                                TypeExprKind::Array(elem, _) => Some(elem.as_ref()),
                                TypeExprKind::Path { args, .. } => {
                                    args.first().and_then(|ga| match ga {
                                        GenericArg::Type(TypeExpr {
                                            kind: TypeExprKind::Array(elem, _),
                                            ..
                                        }) => Some(elem.as_ref()),
                                        _ => None,
                                    })
                                }
                                _ => None,
                            };
                            if let Some(ete) = arr_te {
                                self.sema.push_subst(imp_subst);
                                let resolved = self.sema.resolve_type(ete, fn_mod, Some(rty)).ok();
                                self.sema.pop_subst();
                                return resolved;
                            }
                        }
                    }
                    None
                });
            if let Some(et) = elem_ty {
                hint_ty = Some(self.sema.types.intern_array(et, n));
            } else {
                // Handle `let [a, ...] = slice.try_into().unwrap();` on `&[T]`/`&mut [T]`.
                let mut cur = ie;
                loop {
                    match &cur.kind {
                        ExprKind::Try(inner) => cur = inner,
                        ExprKind::MethodCall(__mc3)
                            if let MethodCallExpr {
                                receiver, method, ..
                            } = __mc3.as_ref()
                                && matches!(
                                    method.as_str(),
                                    "ok_or" | "ok_or_else" | "unwrap" | "expect"
                                ) =>
                        {
                            cur = receiver
                        }
                        _ => break,
                    }
                }
                if let ExprKind::MethodCall(__mc) = &cur.kind
                    && let MethodCallExpr {
                        receiver,
                        method,
                        ty_args,
                        args,
                        ..
                    } = __mc.as_ref()
                    && method == "try_into"
                    && ty_args.is_empty()
                    && args.is_empty()
                    && let Some(rty) = self.quick_infer_expr_ty(receiver)
                    && let TypeKind::Ref { mutable, inner } = *self.sema.types.get(rty)
                    && let TypeKind::Slice(elem) = *self.sema.types.get(inner)
                {
                    let arr_ty = self.sema.types.intern_array(elem, n);
                    let is_copy = self
                        .sema
                        .core_trait_id("marker", "Copy")
                        .is_some_and(|ctid| self.sema.type_implements_trait(elem, ctid));
                    hint_ty = Some(if !is_copy {
                        self.sema.types.intern_ref(mutable, arr_ty)
                    } else {
                        arr_ty
                    });
                }
            }
        }

        hint_ty
    }
}
