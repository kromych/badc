//! Generic-function call forward variable-hint scanning.

use super::*;

impl<'a> BodyChecker<'a> {
    pub(super) fn scan_generic_fn_call_var_hint(
        &mut self,
        name: &str,
        gfid: GenericFnId,
        ty_args: &[GenericArg],
        args: &[Expr],
    ) -> Option<TypeId> {
        let (tpl_mod, tpl_generics, tpl_where_assoc, tpl_where_traits, typed_params) = {
            let tpl = &self.sema.generic_fns[gfid.0 as usize];
            let ps: Vec<TypeExpr> = tpl
                .decl
                .params
                .iter()
                .filter_map(|p| match p {
                    FnParam::Typed { pat, ty, .. }
                        if !matches!(
                            &pat.kind,
                            PatKind::Ident { name: pn, .. } if pn == "self"
                        ) =>
                    {
                        Some(ty.clone())
                    }
                    _ => None,
                })
                .collect();
            (
                tpl.mod_id,
                tpl.decl.generics.clone(),
                tpl.decl.where_assoc_bounds.clone(),
                tpl.decl.where_trait_bounds.clone(),
                ps,
            )
        };
        let mut subst = SubstEnv::default();
        for (gp, arg) in tpl_generics.iter().zip(ty_args.iter()) {
            if let GenericParam::Type(__tp) = gp
                && let TypeGenericParam { name: gname, .. } = __tp.as_ref()
                && let GenericArg::Type(te) = arg
                && !type_expr_has_infer(te)
                && let Ok(tid) = self.sema.resolve_type(te, self.mod_id, self.self_ty)
            {
                subst.types.insert(gname.clone(), tid);
            }
        }
        let ii_tid = self.sema.core_trait_id("iter", "IntoIterator");
        let it_tid = self.sema.core_trait_id("iter", "Iterator");
        for default_nums_pass in [false, true] {
            for (a, pte) in args.iter().zip(typed_params.iter()) {
                if !matches!(a.kind, ExprKind::Closure { .. }) && !expr_mentions_ident(a, name) {
                    if let Some(aty) = self.quick_infer_expr_ty_ex(a, default_nums_pass) {
                        self.sema.unify_type_expr(
                            pte,
                            aty,
                            &tpl_generics,
                            &mut subst.types,
                            &mut subst.consts,
                            tpl_mod,
                            None,
                        );
                        if !default_nums_pass
                                    && let TypeExprKind::Path {
                                        segs: psegs,
                                        args: pargs,
                                    } = &pte.kind
                                    && psegs.len() == 1
                                    && pargs.is_empty()
                                    && let Some(GenericParam::Type(__tp)) =
                                        tpl_generics.iter().find(|gp| {
                                            matches!(gp, GenericParam::Type(__tp1) if { let TypeGenericParam { name: gn, .. } = __tp1.as_ref(); gn == &psegs[0] })
                                        }) && let TypeGenericParam { assoc_bounds, .. } = __tp.as_ref()
                                {
                                    let p_name = &psegs[0];
                                    let item_te_opt = assoc_bounds
                                        .iter()
                                        .map(|(tp, an, at)| (tp, an, at))
                                        .chain(tpl_where_assoc.iter().filter_map(
                                            |(lhs_te, tp, an, at)| {
                                                matches!(
                                                    &lhs_te.kind,
                                                    TypeExprKind::Path { segs, args }
                                                        if segs.len() == 1
                                                            && args.is_empty()
                                                            && &segs[0] == p_name
                                                )
                                                .then_some((tp, an, at))
                                            },
                                        ))
                                        .find_map(|(tp, an, at)| {
                                            (matches!(
                                                tp.last().map(String::as_str),
                                                Some("IntoIterator" | "Iterator")
                                            ) && an == "Item")
                                                .then_some(at)
                                        });
                                    if let Some(item_te) = item_te_opt {
                                        let elem_ty = self
                                            .sema
                                            .vec_elem_ty(aty)
                                            .or_else(|| match self.sema.types.get(aty) {
                                                TypeKind::Array { elem, .. }
                                                | TypeKind::Slice(elem) => Some(*elem),
                                                _ => None,
                                            })
                                            .or_else(|| {
                                                ii_tid.and_then(|tid| {
                                                    self.sema.resolve_assoc_type(
                                                        aty,
                                                        Some(tid),
                                                        "Item",
                                                    )
                                                })
                                            })
                                            .or_else(|| {
                                                it_tid.and_then(|tid| {
                                                    self.sema.resolve_assoc_type(
                                                        aty,
                                                        Some(tid),
                                                        "Item",
                                                    )
                                                })
                                            });
                                        if let Some(et) = elem_ty {
                                            self.sema.unify_type_expr(
                                                item_te,
                                                et,
                                                &tpl_generics,
                                                &mut subst.types,
                                                &mut subst.consts,
                                                tpl_mod,
                                                None,
                                            );
                                        }
                                    }
                                }
                    } else if !default_nums_pass
                        && let ExprKind::MethodCall(__mc) = &a.kind
                        && let MethodCallExpr {
                            receiver: mrecv,
                            method: mmeth,
                            ..
                        } = __mc.as_ref()
                        && let Some(rty) = self.quick_infer_expr_ty(mrecv)
                        && let base_rty = self.sema.types.deref_inner(rty).unwrap_or(rty)
                        && let Some((_, imp_subst, mfdecl, _, fn_mod, _)) =
                            self.sema.find_generic_impl_method(base_rty, mmeth)
                        && let Some(mret_te) = &mfdecl.ret
                        && !crate::rust::sema::type_expr_has_impl_trait(mret_te)
                    {
                        let (p_mod, exp_pte) =
                            self.expand_type_alias_for_unify(tpl_mod, pte.clone());
                        let (m_mod, exp_mret) =
                            self.expand_type_alias_for_unify(fn_mod, mret_te.clone());
                        self.sema.push_subst(imp_subst);
                        self.unify_partial_type_exprs(
                            &exp_pte,
                            p_mod,
                            &exp_mret,
                            m_mod,
                            &tpl_generics,
                            &mut subst.types,
                            &mut subst.consts,
                            None,
                        );
                        self.sema.pop_subst();
                    }
                }
            }
            if !default_nums_pass {
                for (a, pte) in args.iter().zip(typed_params.iter()) {
                    let peeled_a = {
                        let mut cur = a;
                        while let ExprKind::Block { block: b, .. } = &cur.kind {
                            if let Some(t) = b.tail.as_deref()
                                && super::super::ast_util::expr_is_closure_like(t)
                            {
                                cur = t;
                            } else {
                                break;
                            }
                        }
                        cur
                    };
                    if let ExprKind::Closure {
                        params: cparams,
                        body: cbody,
                        ..
                    } = &peeled_a.kind
                        && !expr_mentions_ident(peeled_a, name)
                        && !cparams.is_empty()
                    {
                        let unwrapped_pte = match &pte.kind {
                            TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                            _ => pte,
                        };
                        let fb_params_opt: Option<&[TypeExpr]> = match &unwrapped_pte.kind {
                            TypeExprKind::ImplFn(fb) => Some(fb.params.as_slice()),
                            TypeExprKind::FnPtr(__fp) => {
                                let FnPtrTypeExpr { params: fps, .. } = __fp.as_ref();
                                Some(fps.as_slice())
                            }
                            TypeExprKind::Path { segs, args: pa }
                                if segs.len() == 1 && pa.is_empty() =>
                            {
                                tpl_generics
                                    .iter()
                                    .find_map(|gp| match gp {
                                        GenericParam::Type(__tp)
                                            if let TypeGenericParam {
                                                name: gn,
                                                fn_bound: Some(fb),
                                                ..
                                            } = __tp.as_ref()
                                                && gn == &segs[0] =>
                                        {
                                            Some(fb.params.as_slice())
                                        }
                                        _ => None,
                                    })
                                    .or_else(|| {
                                        tpl_where_traits.iter().find_map(|(lhs, tp, ta)| {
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
                                                Some(fb.params.as_slice())
                                            } else {
                                                None
                                            }
                                        })
                                    })
                            }
                            _ => None,
                        };
                        if let Some(fb_params) = fb_params_opt
                            && fb_params.len() == cparams.len()
                        {
                            for (cp, fbp) in cparams.iter().zip(fb_params.iter()) {
                                if let PatKind::Ident {
                                    name: pname,
                                    subpat: None,
                                    ..
                                } = &cp.pat.kind
                                    && pname != name
                                    && let Some(pty) = self.scan_expr_for_var_hint(pname, cbody)
                                    && !self.sema.types.is_unsized(pty)
                                {
                                    self.sema.unify_type_expr(
                                        fbp,
                                        pty,
                                        &tpl_generics,
                                        &mut subst.types,
                                        &mut subst.consts,
                                        tpl_mod,
                                        None,
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
        let mut saved_subst = core::mem::take(&mut self.sema.subst_stack);
        self.sema.push_subst(subst);
        let mut hint_found = None;
        for (a, pte) in args.iter().zip(typed_params.iter()) {
            if !type_expr_has_infer(pte)
                && let Ok(pt) = self.sema.resolve_type(pte, tpl_mod, None)
            {
                core::mem::swap(&mut self.sema.subst_stack, &mut saved_subst);
                let u = self.unwrap_var_use(a, name, pt);
                core::mem::swap(&mut self.sema.subst_stack, &mut saved_subst);
                if let Some(t) = u {
                    hint_found = Some(t);
                    break;
                }
            }
            // Parameterized trait bound on a generic fn param (e.g.
            // `kevent_timespec<Fd, Buf: Buffer<Event>>(..., spare_capacity(&mut eventlist), ...)`).
            if expr_mentions_ident(a, name)
                && let TypeExprKind::Path {
                    segs: psegs,
                    args: pargs,
                } = &pte.kind
                && psegs.len() == 1
                && pargs.is_empty()
                && let Some(GenericParam::Type(__tp)) = tpl_generics
                    .iter()
                    .find(|g| matches!(g, GenericParam::Type(__tp2) if { let TypeGenericParam { name: gn, .. } = __tp2.as_ref(); gn == &psegs[0] })) && let TypeGenericParam {
                    trait_bound_args, ..
                } = __tp.as_ref()
            {
                let arg_target_gid: Option<GenericTypeId> = if let ExprKind::Call {
                    callee: a_callee,
                    ..
                } = &a.kind
                    && let ExprKind::Path { segs: asegs, .. } = &a_callee.kind
                    && let Some(agfid) = self.sema.resolve_generic_fn_path(asegs, self.mod_id)
                {
                    let atpl = &self.sema.generic_fns[agfid.0 as usize];
                    atpl.decl.ret.as_ref().and_then(|rt| match &rt.kind {
                        TypeExprKind::Path { segs: rsegs, .. } => self
                            .sema
                            .resolve_generic_type_path(rsegs, atpl.mod_id)
                            .map(|g| self.unwrap_generic_type_alias(g)),
                        _ => None,
                    })
                } else {
                    None
                };
                if let Some(eff_agid) = arg_target_gid {
                    let p_name = &psegs[0];
                    let mut all_bounds: Vec<(Vec<String>, Vec<GenericArg>)> =
                        trait_bound_args.clone();
                    for (lhs_te, tp, ta) in &tpl_where_traits {
                        if let TypeExprKind::Path {
                            segs: ls, args: la, ..
                        } = &lhs_te.kind
                            && ls.len() == 1
                            && la.is_empty()
                            && &ls[0] == p_name
                        {
                            all_bounds.push((tp.clone(), ta.clone()));
                        }
                    }
                    self.sema.sync_trait_impl_index();
                    for (tpath, bt_args) in all_bounds {
                        if bt_args.is_empty() {
                            continue;
                        }
                        let Some(btid) = self.sema.resolve_trait_path(&tpath, tpl_mod) else {
                            continue;
                        };
                        let mut resolved_bt_args: Vec<Option<TypeId>> =
                            Vec::with_capacity(bt_args.len());
                        for ga in &bt_args {
                            let rt = match ga {
                                GenericArg::Type(ate) if !type_expr_has_infer(ate) => {
                                    self.sema.resolve_type(ate, tpl_mod, None).ok()
                                }
                                _ => None,
                            };
                            resolved_bt_args.push(rt);
                        }
                        if resolved_bt_args.iter().all(Option::is_none) {
                            continue;
                        }
                        let idxs = self
                            .sema
                            .trait_impls_by_trait
                            .get(&btid)
                            .cloned()
                            .unwrap_or_default();
                        for ti_idx in idxs {
                            let (imp_mod, imp_gens, imp_target, imp_targs) = {
                                let imp = &self.sema.trait_impls[ti_idx];
                                let TypeExprKind::Path { segs: tsegs, .. } = &imp.block.target.kind
                                else {
                                    continue;
                                };
                                let Some(tg) =
                                    self.sema.resolve_generic_type_path(tsegs, imp.mod_id)
                                else {
                                    continue;
                                };
                                if self.unwrap_generic_type_alias(tg) != eff_agid {
                                    continue;
                                }
                                let Some((_, ref ta)) = imp.block.trait_path else {
                                    continue;
                                };
                                if ta.len() != resolved_bt_args.len() {
                                    continue;
                                }
                                (
                                    imp.mod_id,
                                    imp.block.generics.clone(),
                                    imp.block.target.clone(),
                                    ta.clone(),
                                )
                            };
                            let mut ti_inf_t = BTreeMap::new();
                            let mut ti_inf_c = BTreeMap::new();
                            for (ta_pat, rt_opt) in imp_targs.iter().zip(resolved_bt_args.iter()) {
                                if let (GenericArg::Type(pte_i), Some(rt_i)) = (ta_pat, *rt_opt) {
                                    self.sema.unify_type_expr(
                                        pte_i,
                                        rt_i,
                                        &imp_gens,
                                        &mut ti_inf_t,
                                        &mut ti_inf_c,
                                        imp_mod,
                                        None,
                                    );
                                }
                            }
                            if let Some(target_ty) = self.try_resolve_under(
                                &imp_target,
                                imp_mod,
                                None,
                                None,
                                &ti_inf_t,
                                &ti_inf_c,
                            ) && !self.sema.types.is_unsized(target_ty)
                            {
                                core::mem::swap(&mut self.sema.subst_stack, &mut saved_subst);
                                let u = self.unwrap_var_use(a, name, target_ty);
                                core::mem::swap(&mut self.sema.subst_stack, &mut saved_subst);
                                if let Some(t) = u {
                                    hint_found = Some(t);
                                    break;
                                }
                            }
                        }
                        if hint_found.is_some() {
                            break;
                        }
                    }
                    if hint_found.is_some() {
                        break;
                    }
                }
            }
            if let ExprKind::Tuple(tup_es) = &a.kind
                && expr_mentions_ident(a, name)
                && let TypeExprKind::Path {
                    segs: psegs,
                    args: pargs,
                } = &pte.kind
                && psegs.len() == 1
                && pargs.is_empty()
                && let Some(GenericParam::Type(__tp)) = tpl_generics
                    .iter()
                    .find(|g| matches!(g, GenericParam::Type(__tp3) if { let TypeGenericParam { name: gn, .. } = __tp3.as_ref(); gn == &psegs[0] })) && let TypeGenericParam {
                    trait_bound_args, ..
                } = __tp.as_ref()
            {
                self.sema.sync_trait_impl_index();
                for (tpath, bt_args) in trait_bound_args {
                    let Some(btid) = self.sema.resolve_trait_path(tpath, tpl_mod) else {
                        continue;
                    };
                    let mut resolved_bt_args = Vec::with_capacity(bt_args.len());
                    let mut all_bt_ok = true;
                    for ga in bt_args {
                        if let GenericArg::Type(ate) = ga
                            && let Ok(at) = self.sema.resolve_type(ate, tpl_mod, None)
                        {
                            resolved_bt_args.push(at);
                        } else {
                            all_bt_ok = false;
                            break;
                        }
                    }
                    if !all_bt_ok || resolved_bt_args.is_empty() {
                        continue;
                    }
                    let idxs = self
                        .sema
                        .trait_impls_by_trait
                        .get(&btid)
                        .cloned()
                        .unwrap_or_default();
                    for ti_idx in idxs {
                        let (imp_mod, imp_gens, imp_target, imp_targs) = {
                            let imp = &self.sema.trait_impls[ti_idx];
                            let targs = imp
                                .block
                                .trait_path
                                .as_ref()
                                .map(|(_, a)| a.clone())
                                .unwrap_or_default();
                            (
                                imp.mod_id,
                                imp.block.generics.clone(),
                                imp.block.target.clone(),
                                targs,
                            )
                        };
                        let TypeExprKind::Tuple(imp_tup) = &imp_target.kind else {
                            continue;
                        };
                        if imp_tup.len() != tup_es.len()
                            || imp_targs.len() != resolved_bt_args.len()
                        {
                            continue;
                        }
                        let mut t_inf = BTreeMap::new();
                        let mut c_inf = BTreeMap::new();
                        for (ita, &rty) in imp_targs.iter().zip(resolved_bt_args.iter()) {
                            if let GenericArg::Type(ite) = ita {
                                self.sema.unify_type_expr(
                                    ite, rty, &imp_gens, &mut t_inf, &mut c_inf, imp_mod, None,
                                );
                            }
                        }
                        for (ae, te_i) in tup_es.iter().zip(imp_tup.iter()) {
                            if expr_mentions_ident(ae, name)
                                && let Some(elem_ty) = self
                                    .try_resolve_under(te_i, imp_mod, None, None, &t_inf, &c_inf)
                            {
                                core::mem::swap(&mut self.sema.subst_stack, &mut saved_subst);
                                let u = self.unwrap_var_use(ae, name, elem_ty);
                                core::mem::swap(&mut self.sema.subst_stack, &mut saved_subst);
                                if let Some(t) = u {
                                    hint_found = Some(t);
                                    break;
                                }
                            }
                        }
                        if hint_found.is_some() {
                            break;
                        }
                    }
                    if hint_found.is_some() {
                        break;
                    }
                }
                if hint_found.is_some() {
                    break;
                }
            }
            if let Some(tgid) = self.hint_target_gid
                && let Some(a_inner) = match &a.kind {
                    ExprKind::Unary {
                        op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                        expr: inner,
                    } => Some(inner.as_ref()),
                    _ => Some(a),
                }
                && is_var_path(a_inner, name)
                && let TypeExprKind::Path {
                    segs: psegs,
                    args: pargs,
                } = &pte.kind
                && psegs.len() == 1
                && pargs.is_empty()
                && let Some(GenericParam::Type(__tp)) = tpl_generics
                    .iter()
                    .find(|g| matches!(g, GenericParam::Type(__tp4) if { let TypeGenericParam { name: gn, .. } = __tp4.as_ref(); gn == &psegs[0] })) && let TypeGenericParam {
                    trait_bounds,
                    trait_bound_args,
                    ..
                } = __tp.as_ref()
            {
                core::mem::swap(&mut self.sema.subst_stack, &mut saved_subst);
                for tpath in trait_bounds.iter().chain(
                    trait_bound_args
                        .iter()
                        .filter_map(|(tp, ta)| ta.is_empty().then_some(tp)),
                ) {
                    if let Some(btid) = self.sema.resolve_trait_path(tpath, tpl_mod)
                        && let Some(spec_ty) =
                            self.find_unique_concrete_trait_target_for_bound(tgid, btid, 0)
                    {
                        hint_found = Some(spec_ty);
                        break;
                    }
                }
                core::mem::swap(&mut self.sema.subst_stack, &mut saved_subst);
                if hint_found.is_some() {
                    break;
                }
            }
            if (self.hint_target_gid == self.sema.core_vec_gid()
                || (self.hint_target_gid.is_none() && self.hint_prefer_slice))
                && let Some(assoc_bounds) = match &pte.kind {
                    TypeExprKind::ImplTrait(__it) => {
                        let ImplTraitTypeExpr { assoc_bounds, .. } = __it.as_ref();
                        Some(assoc_bounds.as_slice())
                    }
                    TypeExprKind::Path {
                        segs: psegs,
                        args: pargs,
                    } if psegs.len() == 1 && pargs.is_empty() => {
                        tpl_generics.iter().find_map(|g| match g {
                            GenericParam::Type(__tp)
                                if let TypeGenericParam {
                                    name: gn,
                                    assoc_bounds,
                                    ..
                                } = __tp.as_ref()
                                    && gn == &psegs[0] =>
                            {
                                Some(assoc_bounds.as_slice())
                            }
                            _ => None,
                        })
                    }
                    _ => None,
                }
            {
                for (tpath, aname, ate) in assoc_bounds {
                    if matches!(
                        tpath.last().map(String::as_str),
                        Some("IntoIterator" | "Iterator")
                    ) && aname == "Item"
                        && !type_expr_has_infer(ate)
                        && let Ok(item_ty) = self.sema.resolve_type(ate, tpl_mod, None)
                        && !self.sema.types.is_unsized(item_ty)
                    {
                        let seq_ty = if self.hint_target_gid == self.sema.core_vec_gid() {
                            self.sema.core_vec_gid().and_then(|vgid| {
                                self.sema
                                    .instantiate_generic_type_mono(
                                        vgid,
                                        vec![MonoArg::Type(item_ty)],
                                        a.span,
                                    )
                                    .ok()
                            })
                        } else {
                            Some(self.sema.types.intern_slice(item_ty))
                        };
                        if let Some(sty) = seq_ty {
                            core::mem::swap(&mut self.sema.subst_stack, &mut saved_subst);
                            let u = self.unwrap_var_use(a, name, sty);
                            core::mem::swap(&mut self.sema.subst_stack, &mut saved_subst);
                            if let Some(t) = u {
                                hint_found = Some(t);
                                break;
                            }
                        }
                    }
                }
                if hint_found.is_some() {
                    break;
                }
            }
            let inner_a = match &a.kind {
                ExprKind::Unary {
                    op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                    expr,
                } => expr.as_ref(),
                _ => a,
            };
            let inner_pte = match &pte.kind {
                TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                _ => pte,
            };
            if self.hint_target_gid == self.sema.core_vec_gid()
                && let Some(vgid) = self.sema.core_vec_gid()
                && is_var_path(inner_a, name)
                && let TypeExprKind::Path {
                    segs: psegs,
                    args: pargs,
                } = &inner_pte.kind
                && psegs.len() == 1
                && pargs.is_empty()
                && let Some(GenericParam::Type(__tp)) = tpl_generics
                    .iter()
                    .find(|g| matches!(g, GenericParam::Type(__tp5) if { let TypeGenericParam { name: gn, .. } = __tp5.as_ref(); gn == &psegs[0] })) && let TypeGenericParam { trait_bounds, .. } = __tp.as_ref()
            {
                self.sema.sync_trait_impl_index();
                for tpath in trait_bounds {
                    let Some(btid) = self.sema.resolve_trait_path(tpath, tpl_mod) else {
                        continue;
                    };
                    let Some(idxs) = self.sema.trait_impls_by_trait.get(&btid).cloned() else {
                        continue;
                    };
                    let mut uniq_vec: Option<TypeId> = None;
                    let mut multi = false;
                    for ti_idx in idxs {
                        let (imp_mod, imp_gens, imp_target) = {
                            let imp = &self.sema.trait_impls[ti_idx];
                            (
                                imp.mod_id,
                                imp.block.generics.clone(),
                                imp.block.target.clone(),
                            )
                        };
                        if !imp_gens.is_empty() {
                            continue;
                        }
                        let Ok(rt) = self.sema.resolve_type(&imp_target, imp_mod, None) else {
                            continue;
                        };
                        if self
                            .sema
                            .mono_type_origin
                            .get(&rt)
                            .is_some_and(|(g, _)| *g == vgid)
                        {
                            if let Some(prev) = uniq_vec {
                                if prev != rt {
                                    multi = true;
                                    break;
                                }
                            } else {
                                uniq_vec = Some(rt);
                            }
                        }
                    }
                    if !multi && let Some(vty) = uniq_vec {
                        hint_found = Some(vty);
                        break;
                    }
                }
                if hint_found.is_some() {
                    break;
                }
            }
            if let ExprKind::Closure { params, body, .. } = &inner_a.kind
                && !params.iter().any(|cp| pat_binds_name(&cp.pat, name))
            {
                let fn_bound_opt = match &inner_pte.kind {
                    TypeExprKind::ImplFn(fb) => Some(fb.as_ref()),
                    TypeExprKind::Path {
                        segs: psegs,
                        args: pargs,
                    } if psegs.len() == 1 && pargs.is_empty() => {
                        tpl_generics.iter().find_map(|g| match g {
                            GenericParam::Type(__tp)
                                if let TypeGenericParam {
                                    name: gname,
                                    fn_bound: Some(fb),
                                    ..
                                } = __tp.as_ref()
                                    && gname == &psegs[0] =>
                            {
                                Some(fb)
                            }
                            _ => None,
                        })
                    }
                    _ => None,
                };
                if let Some(fb) = fn_bound_opt {
                    if let Some(ret_te) = fb.ret.as_ref()
                        && let Ok(rt) = self.sema.resolve_type(ret_te, tpl_mod, None)
                    {
                        core::mem::swap(&mut self.sema.subst_stack, &mut saved_subst);
                        let u = self.unwrap_var_use(body, name, rt);
                        core::mem::swap(&mut self.sema.subst_stack, &mut saved_subst);
                        if let Some(t) = u {
                            hint_found = Some(t);
                            break;
                        }
                    }
                    let mark = self.hint_env.len();
                    for (cp, p_te) in params.iter().zip(fb.params.iter()) {
                        if let Ok(pt) = self.sema.resolve_type(p_te, tpl_mod, None) {
                            self.push_pat_hint_bindings(&cp.pat, pt, name);
                        }
                    }
                    core::mem::swap(&mut self.sema.subst_stack, &mut saved_subst);
                    let saved_inf_ret = self.is_inferring_ret;
                    self.is_inferring_ret = true;
                    let found = self.scan_expr_for_var_hint(name, body);
                    self.is_inferring_ret = saved_inf_ret;
                    core::mem::swap(&mut self.sema.subst_stack, &mut saved_subst);
                    self.hint_env.truncate(mark);
                    if found.is_some() {
                        hint_found = found;
                        break;
                    }
                }
            }
        }
        self.sema.subst_stack = saved_subst;
        hint_found
    }
}
