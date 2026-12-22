//! Post-argument fallback inference, binding finalization, monomorphization, and call HIR lowering.

use super::*;

impl<'a> BodyChecker<'a> {
    pub(super) fn finalize_generic_call(
        &mut self,
        ctx: &GenericCallCtx<'_>,
        key: MonoFnKey,
        self_param_info: Option<(bool, bool)>,
        self_recv: Option<(HirExpr, Span)>,
        state: GenericCallState,
    ) -> Result<HirExpr, RustError> {
        let GenericCallCtx {
            tpl_mod,
            tpl_file,
            self_ty,
            impl_generics,
            impl_subst,
            eff_impl_subst,
            decl,
            attrs,
            explicit_ty_args,
            args,
            expected,
            span,
            param_tes,
        } = *ctx;
        let GenericCallState {
            mut inf_types,
            mut inf_consts,
            checked_args,
            outer_rfo,
            outer_try_ok,
            ..
        } = state;
        // If `expected` was `None` inside an unannotated closure or RPIT function with a
        // partial return type (e.g. `Result<(), F>` from `Result::or_else`), unify any
        // concrete generic arguments of `partial_rpit_ret` against `decl.ret`.
        if expected.is_none()
            && let Some((pr_mod, pr_te, pr_sub)) = self.partial_rpit_ret.clone()
            && let Some(ret_te) = &decl.ret
            && let TypeExprKind::Path {
                segs: pr_segs,
                args: pr_args,
            } = &pr_te.kind
            && let Some(pr_last) = pr_segs.last().map(String::as_str)
        {
            let resolve_pr_arg = |this: &mut Self, te: &TypeExpr| -> Option<TypeId> {
                if let Some(ref s) = pr_sub {
                    this.sema.push_subst(s.clone());
                    let r = this.sema.resolve_type(te, pr_mod, this.self_ty).ok();
                    this.sema.pop_subst();
                    r
                } else {
                    this.sema.resolve_type(te, pr_mod, this.self_ty).ok()
                }
            };
            // Resolve type aliases like `type Emit<T = ()> = Result<T, EmitError>` on `decl.ret`.
            let ret_expanded: Option<(Vec<String>, Vec<GenericArg>)> = match &ret_te.kind {
                TypeExprKind::Path { segs, args } => {
                    if segs.last().map(String::as_str) == Some(pr_last) {
                        Some((segs.clone(), args.to_vec()))
                    } else if let Some(gid) = self.sema.resolve_generic_type_path(segs, tpl_mod)
                        && let GenericTypeKind::Alias(aliased) =
                            self.sema.generic_types[gid.0 as usize].kind.clone()
                        && let TypeExprKind::Path {
                            segs: aseg,
                            args: aargs,
                        } = &aliased.kind
                        && aseg.last().map(String::as_str) == Some(pr_last)
                    {
                        let gparams = self.sema.generic_types[gid.0 as usize].generics.clone();
                        let mut mapped = Vec::with_capacity(aargs.len());
                        for aa in aargs {
                            if let GenericArg::Type(TypeExpr {
                                kind: TypeExprKind::Path { segs: ps, args: pa },
                                ..
                            }) = aa
                                && ps.len() == 1
                                && pa.is_empty()
                                && let Some(gidx) = gparams.iter().position(|gp| {
                                    matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == &ps[0] })
                                })
                                && let Some(sub_arg) = args.get(gidx)
                            {
                                mapped.push(sub_arg.clone());
                            } else {
                                mapped.push(aa.clone());
                            }
                        }
                        Some((aseg.clone(), mapped))
                    } else {
                        None
                    }
                }
                _ => None,
            };
            if let Some((_, rargs)) = ret_expanded
                && rargs.len() == pr_args.len()
            {
                for (ra, pa) in rargs.iter().zip(pr_args.iter()) {
                    if let (GenericArg::Type(rte), GenericArg::Type(pte)) = (ra, pa)
                        && !super::super::type_expr_has_infer(pte)
                        && let Some(concrete_ty) = resolve_pr_arg(self, pte)
                    {
                        self.sema.unify_type_expr(
                            rte,
                            concrete_ty,
                            &decl.generics,
                            &mut inf_types,
                            &mut inf_consts,
                            tpl_mod,
                            self_ty,
                        );
                    }
                }
            }
        }

        if expected.is_none()
            && decl.name == "layer"
            && args.is_empty()
            && decl.generics.len() == 1
            && let Some(sub_ty) = self.layer_subscriber_hint
            && let GenericParam::Type(__tp) = &decl.generics[0]
            && let TypeGenericParam { name, .. } = __tp.as_ref()
            && !inf_types.contains_key(name)
        {
            inf_types.insert(name.clone(), sub_ty);
        }

        if expected.is_none()
            && let Some(ref ret_te) = decl.ret
            && let TypeExprKind::ImplTrait(__it) = &ret_te.kind
            && let ImplTraitTypeExpr { assoc_bounds, .. } = __it.as_ref()
            && let Some((_, _, out_te)) =
                assoc_bounds.iter().find(|(_, aname, _)| aname == "Output")
        {
            let (unify_mod, exp_out) = self.expand_type_alias_for_unify(tpl_mod, out_te.clone());
            if let Some(fut_out) = outer_rfo {
                self.sema.unify_type_expr(
                    &exp_out,
                    fut_out,
                    &decl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    unify_mod,
                    self_ty,
                );
                if unify_mod != tpl_mod
                    && let TypeExprKind::Path { segs, args: rargs } = &exp_out.kind
                    && matches!(segs.last().map(String::as_str), Some("Result" | "Option"))
                    && let Some(GenericArg::Type(ok_te)) = rargs.first()
                    && let TypeKind::Enum(et) = self.sema.types.get(fut_out).clone()
                    && let Some(ok_v) = et
                        .variants
                        .iter()
                        .find(|v| matches!(v.name.as_str(), "Ok" | "Some") && v.fields.len() == 1)
                {
                    self.sema.unify_type_expr(
                        ok_te,
                        ok_v.fields[0].ty,
                        &decl.generics,
                        &mut inf_types,
                        &mut inf_consts,
                        tpl_mod,
                        self_ty,
                    );
                }
            }
            if let Some(ok_ty) = outer_try_ok
                && let TypeExprKind::Path { segs, args: rargs } = &exp_out.kind
                && matches!(segs.last().map(String::as_str), Some("Result" | "Option"))
                && let Some(GenericArg::Type(ok_te)) = rargs.first()
            {
                let before = inf_types.len() + inf_consts.len();
                self.sema.unify_type_expr(
                    ok_te,
                    ok_ty,
                    &decl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    tpl_mod,
                    self_ty,
                );
                if inf_types.len() + inf_consts.len() == before && unify_mod != tpl_mod {
                    self.sema.unify_type_expr(
                        ok_te,
                        ok_ty,
                        &decl.generics,
                        &mut inf_types,
                        &mut inf_consts,
                        unify_mod,
                        self_ty,
                    );
                }
            }
        }

        if expected.is_none()
            && let Some(fut_out) = self.arg_future_output
            && let Some(ref ret_te) = decl.ret
            && let TypeExprKind::Path { segs: rsegs, .. } = &ret_te.kind
            && let Some(ret_gid) = self.sema.resolve_generic_type_path(rsegs, tpl_mod)
            && let Some(fut_tid) = self.sema.core_trait_id("future", "Future")
        {
            let eff_ret_gid = self.unwrap_generic_type_alias(ret_gid);
            self.sema.sync_trait_impl_index();
            let cand_idxs = self
                .sema
                .trait_impls_by_trait
                .get(&fut_tid)
                .cloned()
                .unwrap_or_default();
            for ti_idx in cand_idxs {
                let imp = self.sema.trait_impls[ti_idx].clone();
                let TypeExprKind::Path { segs: tsegs, .. } = &imp.block.target.kind else {
                    continue;
                };
                if self
                    .sema
                    .resolve_generic_type_path(tsegs, imp.mod_id)
                    .map(|g| self.unwrap_generic_type_alias(g))
                    != Some(eff_ret_gid)
                {
                    continue;
                }
                let Some(out_te) = imp.block.items.iter().find_map(|it| match &it.kind {
                    ItemKind::TypeAlias(__ta)
                        if let TypeAliasDecl { name, ty, .. } = __ta.as_ref()
                            && name == "Output" =>
                    {
                        Some(ty.clone())
                    }
                    _ => None,
                }) else {
                    continue;
                };
                let mut f_inf_t = BTreeMap::new();
                let mut f_inf_c = BTreeMap::new();
                self.sema.unify_type_expr(
                    &out_te,
                    fut_out,
                    &imp.block.generics,
                    &mut f_inf_t,
                    &mut f_inf_c,
                    imp.mod_id,
                    None,
                );
                if let Some(concrete_fut) = self.try_resolve_under(
                    &imp.block.target,
                    imp.mod_id,
                    None,
                    None,
                    &f_inf_t,
                    &f_inf_c,
                ) {
                    self.sema.unify_type_expr(
                        ret_te,
                        concrete_fut,
                        &decl.generics,
                        &mut inf_types,
                        &mut inf_consts,
                        tpl_mod,
                        self_ty,
                    );
                    break;
                }
            }
        }

        if let Some(exp_ty) = expected
            && let Some(ref ret_te) = decl.ret
        {
            self.infer_ret_via_deref_target(
                ret_te,
                exp_ty,
                &decl.generics,
                tpl_mod,
                self_ty,
                &mut inf_types,
                &mut inf_consts,
            );
        }

        if expected.is_none()
            && !decl.generics.is_empty()
            && let Some((ep_mod, ep_te, ep_sub)) = self.expected_partial_ty.clone().or_else(|| {
                (self.scopes.len() <= 2)
                    .then(|| self.partial_rpit_ret.clone())
                    .flatten()
            })
            && let Some(ret_te) = &decl.ret
            && !crate::rust::sema::type_expr_has_impl_trait(ret_te)
        {
            let (u_mod, exp_rt) = self.expand_type_alias_for_unify(tpl_mod, ret_te.clone());
            let (c_mod, exp_ep) = self.expand_type_alias_for_unify(ep_mod, ep_te.clone());
            if let Some(ref es) = ep_sub {
                self.sema.push_subst(es.clone());
            }
            self.unify_partial_type_exprs(
                &exp_rt,
                u_mod,
                &exp_ep,
                c_mod,
                &decl.generics,
                &mut inf_types,
                &mut inf_consts,
                self_ty,
            );
            if ep_sub.is_some() {
                self.sema.pop_subst();
            }
            if let TypeExprKind::Path {
                segs: rsegs,
                args: rargs,
            } = &exp_rt.kind
                && rsegs.len() == 1
                && rargs.is_empty()
                && !inf_types.contains_key(&rsegs[0])
                && let TypeExprKind::Path { segs: ep_segs, .. } = &ep_te.kind
                && let Some(cgid) = self.sema.resolve_generic_type_path(ep_segs, ep_mod)
                && let Some(item_te) = decl.generics.iter().find_map(|gp| match gp {
                    GenericParam::Type(__tp)
                        if let TypeGenericParam {
                            name,
                            trait_bound_args,
                            ..
                        } = __tp.as_ref()
                            && name == &rsegs[0] =>
                    {
                        trait_bound_args.iter().find_map(|(tp, targs)| {
                            (tp.last().map(String::as_str) == Some("FromIterator"))
                                .then(|| match targs.first() {
                                    Some(GenericArg::Type(t)) => Some(t),
                                    _ => None,
                                })
                                .flatten()
                        })
                    }
                    _ => None,
                })
                && let Some(item_ty) = self.try_resolve_under(
                    item_te,
                    tpl_mod,
                    self_ty,
                    eff_impl_subst,
                    &inf_types,
                    &inf_consts,
                )
                && let Some(col_ty) = self.instantiate_collect_container(cgid, item_ty, span)
                && self
                    .sema
                    .core_trait_id("iter", "FromIterator")
                    .is_none_or(|fi| {
                        self.sema
                            .type_implements_trait_with_args(col_ty, fi, &[item_ty])
                    })
            {
                inf_types.insert(rsegs[0].clone(), col_ty);
            }
        }

        if decl.generics.iter().any(|gp| match gp {
            GenericParam::Type(__tp) => {
                let TypeGenericParam { name, .. } = __tp.as_ref();
                !inf_types.contains_key(name)
            }
            GenericParam::Const(__cp) => {
                let ConstGenericParam { name, .. } = __cp.as_ref();
                !inf_consts.contains_key(name)
            }
        }) {
            let mut all_where_traits = decl.where_trait_bounds.clone();
            for gp in &decl.generics {
                if let GenericParam::Type(__tp) = gp
                    && let TypeGenericParam {
                        name,
                        trait_bound_args,
                        ..
                    } = __tp.as_ref()
                {
                    for (bp, ba) in trait_bound_args {
                        all_where_traits.push((
                            TypeExpr {
                                kind: TypeExprKind::Path {
                                    segs: vec![name.clone()],
                                    args: ThinVec::new(),
                                },
                                span: Span::DUMMY,
                            },
                            bp.clone(),
                            ba.clone(),
                        ));
                    }
                }
            }
            if !all_where_traits.is_empty() && !explicit_ty_args.is_empty() {
                let mut type_gp_idx = 0usize;
                for gp in &decl.generics {
                    let GenericParam::Type(__tp) = gp else {
                        continue;
                    };
                    let TypeGenericParam { name: gp_name, .. } = __tp.as_ref();
                    let cur_idx = type_gp_idx;
                    type_gp_idx += 1;
                    if inf_types.contains_key(gp_name) {
                        continue;
                    }
                    let Some(GenericArg::Type(exp_te)) = explicit_ty_args.get(cur_idx) else {
                        continue;
                    };
                    if let TypeExprKind::Tuple(telems) = &exp_te.kind
                        && telems.len() == 2
                        && type_expr_has_infer(exp_te)
                    {
                        fn resolve_extend_container_te(
                            this: &mut BodyChecker<'_>,
                            te: &TypeExpr,
                            elem_ty: TypeId,
                            span: Span,
                        ) -> Option<TypeId> {
                            if !type_expr_has_infer(te) {
                                return this.sema.resolve_type(te, this.mod_id, this.self_ty).ok();
                            }
                            match &te.kind {
                                TypeExprKind::Tuple(es) if es.len() == 2 => {
                                    let TypeKind::Tuple(tt) = this.sema.types.get(elem_ty).clone()
                                    else {
                                        return None;
                                    };
                                    if tt.elems.len() != 2 {
                                        return None;
                                    }
                                    let t0 = resolve_extend_container_te(
                                        this,
                                        &es[0],
                                        tt.elems[0],
                                        span,
                                    )?;
                                    let t1 = resolve_extend_container_te(
                                        this,
                                        &es[1],
                                        tt.elems[1],
                                        span,
                                    )?;
                                    Some(this.sema.types.intern_tuple(vec![t0, t1]))
                                }
                                TypeExprKind::Path { segs, args } if args.len() == 1 => {
                                    let gid = this
                                        .sema
                                        .resolve_generic_type_path(segs, this.mod_id)
                                        .map(|g| this.unwrap_generic_type_alias(g))?;
                                    this.instantiate_collect_container(gid, elem_ty, span)
                                }
                                _ => None,
                            }
                        }
                        for (lhs_te, tpath, bargs) in &all_where_traits {
                            let matches_gp = matches!(
                                &lhs_te.kind,
                                TypeExprKind::Path { segs: ls, args: la }
                                    if ls.len() == 1 && la.is_empty() && ls[0] == *gp_name
                            );
                            if matches_gp
                                && tpath.last().map(String::as_str) == Some("Extend")
                                && let Some(GenericArg::Type(elem_te)) = bargs.first()
                                && let Some(elem_ty) = self.try_resolve_under(
                                    elem_te,
                                    tpl_mod,
                                    self_ty,
                                    eff_impl_subst,
                                    &inf_types,
                                    &inf_consts,
                                )
                                && let Some(resolved_tup) =
                                    resolve_extend_container_te(self, exp_te, elem_ty, span)
                            {
                                inf_types.insert(gp_name.clone(), resolved_tup);
                                break;
                            }
                        }
                        continue;
                    }
                    let TypeExprKind::Path {
                        segs: psegs,
                        args: pargs,
                    } = &exp_te.kind
                    else {
                        continue;
                    };
                    if pargs.is_empty() || !type_expr_has_infer(exp_te) {
                        continue;
                    }
                    let Some(pgid) = self
                        .sema
                        .resolve_generic_type_path(psegs, self.mod_id)
                        .map(|g| self.unwrap_generic_type_alias(g))
                    else {
                        continue;
                    };
                    self.sema.sync_trait_impl_index();
                    for (lhs_te, tpath, bargs) in &all_where_traits {
                        let matches_gp = matches!(
                            &lhs_te.kind,
                            TypeExprKind::Path { segs: ls, args: la }
                                if ls.len() == 1 && la.is_empty() && ls[0] == *gp_name
                        );
                        if !matches_gp {
                            continue;
                        }
                        let Some(btid) = self.sema.resolve_trait_path(tpath, tpl_mod) else {
                            continue;
                        };
                        let Some(ti_idxs) = self.sema.trait_impls_by_trait.get(&btid).cloned()
                        else {
                            continue;
                        };
                        let mut matched_res: Option<(TypeId, Vec<(TypeExpr, TypeId)>)> = None;
                        let mut ambiguous = false;
                        for ti_idx in ti_idxs {
                            let imp_mod = self.sema.trait_impls[ti_idx].mod_id;
                            let imp_block =
                                alloc::rc::Rc::clone(&self.sema.trait_impls[ti_idx].block);
                            let TypeExprKind::Path {
                                segs: tsegs,
                                args: targs,
                            } = &imp_block.target.kind
                            else {
                                continue;
                            };
                            let Some(tgid) = self
                                .sema
                                .resolve_generic_type_path(tsegs, imp_mod)
                                .map(|g| self.unwrap_generic_type_alias(g))
                            else {
                                continue;
                            };
                            if tgid != pgid {
                                continue;
                            }
                            let mut ti_t = BTreeMap::new();
                            let mut ti_c = BTreeMap::new();
                            if let Some((_, ref ti_targs)) = imp_block.trait_path {
                                for (ba, ta) in bargs.iter().zip(ti_targs.iter()) {
                                    if let (GenericArg::Type(bte), GenericArg::Type(tte)) = (ba, ta)
                                        && let Some(bty) = self.try_resolve_under(
                                            bte,
                                            tpl_mod,
                                            self_ty,
                                            eff_impl_subst,
                                            &inf_types,
                                            &inf_consts,
                                        )
                                    {
                                        self.sema.unify_type_expr(
                                            tte,
                                            bty,
                                            &imp_block.generics,
                                            &mut ti_t,
                                            &mut ti_c,
                                            imp_mod,
                                            None,
                                        );
                                    }
                                }
                            }
                            for (pa, ta) in pargs.iter().zip(targs.iter()) {
                                if let (GenericArg::Type(pte), GenericArg::Type(tte)) = (pa, ta)
                                    && !type_expr_has_infer(pte)
                                    && let Ok(pty) =
                                        self.sema.resolve_type(pte, self.mod_id, self.self_ty)
                                {
                                    self.sema.unify_type_expr(
                                        tte,
                                        pty,
                                        &imp_block.generics,
                                        &mut ti_t,
                                        &mut ti_c,
                                        imp_mod,
                                        None,
                                    );
                                }
                            }
                            let Some(resolved_target) = self.try_resolve_under(
                                &imp_block.target,
                                imp_mod,
                                None,
                                None,
                                &ti_t,
                                &ti_c,
                            ) else {
                                continue;
                            };
                            let mut resolved_bargs = Vec::new();
                            if let Some((_, ref ti_targs)) = imp_block.trait_path {
                                for (ba, ta) in bargs.iter().zip(ti_targs.iter()) {
                                    if let (GenericArg::Type(bte), GenericArg::Type(tte)) = (ba, ta)
                                        && let Some(rty) = self.try_resolve_under(
                                            tte, imp_mod, None, None, &ti_t, &ti_c,
                                        )
                                    {
                                        resolved_bargs.push((bte.clone(), rty));
                                    }
                                }
                            }
                            if let Some((prev_t, _)) = &matched_res {
                                if *prev_t != resolved_target {
                                    ambiguous = true;
                                    break;
                                }
                            } else {
                                matched_res = Some((resolved_target, resolved_bargs));
                            }
                        }
                        if !ambiguous && let Some((target_ty, resolved_bargs)) = matched_res {
                            inf_types.insert(gp_name.clone(), target_ty);
                            for (bte, rty) in resolved_bargs {
                                self.sema.unify_type_expr(
                                    &bte,
                                    rty,
                                    &decl.generics,
                                    &mut inf_types,
                                    &mut inf_consts,
                                    tpl_mod,
                                    self_ty,
                                );
                            }
                            break;
                        }
                    }
                }
            }
            if self.nom_parser_ie.is_some() && !decl.generics.is_empty() {
                for gp in &decl.generics {
                    if let GenericParam::Type(__tp) = gp
                        && let TypeGenericParam {
                            name,
                            trait_bound_args,
                            ..
                        } = __tp.as_ref()
                        && !inf_types.contains_key(name)
                    {
                        let acc_elem_te = trait_bound_args
                            .iter()
                            .find_map(|(bp, ba)| {
                                (bp.last().map(String::as_str) == Some("Accumulate"))
                                    .then(|| match ba.first() {
                                        Some(GenericArg::Type(te)) => Some(te.clone()),
                                        _ => None,
                                    })
                                    .flatten()
                            })
                            .or_else(|| {
                                decl.where_trait_bounds.iter().find_map(|(lhs, bp, ba)| {
                                    (bp.last().map(String::as_str) == Some("Accumulate")
                                        && matches!(
                                            &lhs.kind,
                                            TypeExprKind::Path { segs, args }
                                                if segs.len() == 1 && args.is_empty() && &segs[0] == name
                                        ))
                                    .then(|| match ba.first() {
                                        Some(GenericArg::Type(te)) => Some(te.clone()),
                                        _ => None,
                                    })
                                    .flatten()
                                })
                            });
                        if let Some(elem_te) = acc_elem_te {
                            if let Some(ok_ty) = self.try_ok_hint {
                                inf_types.insert(name.clone(), ok_ty);
                            } else if let Some(elem_ty) = self.try_resolve_under(
                                &elem_te,
                                tpl_mod,
                                self_ty,
                                eff_impl_subst,
                                &inf_types,
                                &inf_consts,
                            ) {
                                let partial_acc = self.expected_partial_ty.clone().and_then(
                                    |(ep_mod, ep_te, _)| {
                                        if let TypeExprKind::Path { segs, args } = &ep_te.kind
                                            && args.len() == 1
                                            && type_expr_has_infer(&ep_te)
                                            && let Some(gid) = self
                                                .sema
                                                .resolve_generic_type_path(segs, ep_mod)
                                                .map(|g| self.unwrap_generic_type_alias(g))
                                        {
                                            self.sema
                                                .instantiate_generic_type_mono(
                                                    gid,
                                                    vec![MonoArg::Type(elem_ty)],
                                                    span,
                                                )
                                                .ok()
                                        } else {
                                            None
                                        }
                                    },
                                );
                                if let Some(pa) = partial_acc {
                                    inf_types.insert(name.clone(), pa);
                                } else if decl.name == "separated"
                                    && let Some(vgid) = self.sema.core_vec_gid()
                                    && let Ok(vty) = self.sema.instantiate_generic_type_mono(
                                        vgid,
                                        vec![MonoArg::Type(elem_ty)],
                                        span,
                                    )
                                {
                                    inf_types.insert(name.clone(), vty);
                                }
                            }
                        }
                    }
                }
            }
            if !decl.where_assoc_bounds.is_empty() || !all_where_traits.is_empty() {
                self.propagate_where_bounds(
                    &decl.where_assoc_bounds,
                    &all_where_traits,
                    &decl.generics,
                    tpl_mod,
                    self_ty,
                    eff_impl_subst,
                    &mut inf_types,
                    &mut inf_consts,
                    true,
                );
            }
        }
        if let Some(item_ty) = self.rpit_iter_item
            && decl.generics.iter().any(|gp| match gp {
                GenericParam::Type(__tp) => {
                    let TypeGenericParam { name, .. } = __tp.as_ref();
                    !inf_types.contains_key(name)
                }
                GenericParam::Const(_) => false,
            })
            && let Some(ret_te) = &decl.ret
        {
            match &ret_te.kind {
                TypeExprKind::ImplTrait(__it) => {
                    let ImplTraitTypeExpr { assoc_bounds, .. } = __it.as_ref();
                    for (rtp, ran, rrhs) in assoc_bounds {
                        if ran == "Item" && rtp.last().map(String::as_str) == Some("Iterator") {
                            self.sema.unify_type_expr(
                                rrhs,
                                item_ty,
                                &decl.generics,
                                &mut inf_types,
                                &mut inf_consts,
                                tpl_mod,
                                self_ty,
                            );
                        }
                    }
                }
                TypeExprKind::Path { segs, args: rargs }
                    if !rargs.is_empty()
                        && let Some(raw_rgid) =
                            self.sema.resolve_generic_type_path(segs, tpl_mod)
                        && let rgid = self.unwrap_generic_type_alias(raw_rgid)
                        && let Some(iter_tid) = self.sema.core_trait_id("iter", "Iterator") =>
                {
                    self.sema.sync_trait_impl_index();
                    let cand_idxs = self
                        .sema
                        .trait_impls_by_trait
                        .get(&iter_tid)
                        .cloned()
                        .unwrap_or_default();
                    for ti_idx in cand_idxs {
                        let (imp_mod, imp_target_args, item_param_name) = {
                            let imp = &self.sema.trait_impls[ti_idx];
                            let TypeExprKind::Path {
                                segs: tsegs,
                                args: targs,
                            } = &imp.block.target.kind
                            else {
                                continue;
                            };
                            if self
                                .sema
                                .resolve_generic_type_path(tsegs, imp.mod_id)
                                .map(|g| self.unwrap_generic_type_alias(g))
                                != Some(rgid)
                            {
                                continue;
                            }
                            let item_name = imp.block.items.iter().find_map(|it| match &it.kind {
                                ItemKind::TypeAlias(__ta)
                                    if let TypeAliasDecl { name, ty, .. } = __ta.as_ref()
                                        && name == "Item" =>
                                {
                                    match &ty.kind {
                                        TypeExprKind::Path { segs: is, args: ia }
                                            if is.len() == 1 && ia.is_empty() =>
                                        {
                                            Some(is[0].clone())
                                        }
                                        _ => None,
                                    }
                                }
                                _ => None,
                            });
                            let Some(iname) = item_name else {
                                continue;
                            };
                            (imp.mod_id, targs.clone(), iname)
                        };
                        let _ = imp_mod;
                        if let Some(pos) = imp_target_args.iter().position(|ta| {
                            matches!(
                                ta,
                                GenericArg::Type(TypeExpr {
                                    kind: TypeExprKind::Path { segs: ps, args: pa },
                                    ..
                                }) if ps.len() == 1 && pa.is_empty() && ps[0] == item_param_name
                            )
                        }) && let Some(GenericArg::Type(ret_arg_te)) = rargs.get(pos)
                        {
                            self.sema.unify_type_expr(
                                ret_arg_te,
                                item_ty,
                                &decl.generics,
                                &mut inf_types,
                                &mut inf_consts,
                                tpl_mod,
                                self_ty,
                            );
                            break;
                        }
                    }
                }
                _ => {}
            }
        }

        for gp in &decl.generics {
            if let GenericParam::Type(__tp) = gp
                && let TypeGenericParam {
                    name,
                    default: None,
                    ..
                } = __tp.as_ref()
                && !inf_types.contains_key(name)
            {
                let in_params = decl.params.iter().any(|p| match p {
                    FnParam::Typed { ty, .. } => {
                        super::super::ast_util::type_expr_mentions_ident(ty, name)
                    }
                    FnParam::SelfParam { .. } => false,
                });
                let in_ret = decl
                    .ret
                    .as_ref()
                    .is_some_and(|r| super::super::ast_util::type_expr_mentions_ident(r, name));
                let in_body = decl.body.as_ref().is_some_and(|b| {
                    b.stmts
                        .iter()
                        .any(|s| super::super::ast_util::stmt_mentions_ident(s, name))
                        || b.tail
                            .as_deref()
                            .is_some_and(|t| super::super::ast_util::expr_mentions_ident(t, name))
                });
                if !in_params && !in_ret && !in_body {
                    inf_types.insert(name.clone(), TY_UNIT);
                }
            }
        }

        if !decl.generics.is_empty()
            && decl.generics.iter().any(|gp| match gp {
                GenericParam::Type(__tp) => {
                    let TypeGenericParam { name, .. } = __tp.as_ref();
                    !inf_types.contains_key(name)
                }
                GenericParam::Const(__cp) => {
                    let ConstGenericParam { name, .. } = __cp.as_ref();
                    !inf_consts.contains_key(name)
                }
            })
        {
            fn collect_assoc_constraints(
                this: &BodyChecker<'_>,
                pte: &TypeExpr,
                aty: TypeId,
                gp_name: &str,
                tpl_mod: usize,
                out: &mut Vec<(String, TypeId)>,
            ) {
                match &pte.kind {
                    TypeExprKind::Path { segs, args }
                        if segs.len() == 2 && args.is_empty() && segs[0] == gp_name =>
                    {
                        out.push((segs[1].clone(), aty));
                    }
                    TypeExprKind::Qualified(__qt)
                        if let QualifiedTypeExpr {
                            self_ty: qself,
                            assoc,
                            ..
                        } = __qt.as_ref()
                            && matches!(
                                &qself.kind,
                                TypeExprKind::Path { segs, args }
                                    if segs.len() == 1 && args.is_empty() && segs[0] == gp_name
                            ) =>
                    {
                        out.push((assoc.clone(), aty));
                    }
                    TypeExprKind::Ref { inner, .. } => {
                        if let Some(ai) = this.sema.types.deref_inner(aty) {
                            collect_assoc_constraints(this, inner, ai, gp_name, tpl_mod, out);
                        }
                    }
                    TypeExprKind::Tuple(elems) => {
                        if let TypeKind::Tuple(tt) = this.sema.types.get(aty).clone()
                            && elems.len() == tt.elems.len()
                        {
                            for (pe, &ae) in elems.iter().zip(tt.elems.iter()) {
                                collect_assoc_constraints(this, pe, ae, gp_name, tpl_mod, out);
                            }
                        }
                    }
                    TypeExprKind::Slice(elem) => {
                        if let TypeKind::Slice(ae) = *this.sema.types.get(aty) {
                            collect_assoc_constraints(this, elem, ae, gp_name, tpl_mod, out);
                        }
                    }
                    TypeExprKind::Array(elem, _) => {
                        if let TypeKind::Array { elem: ae, .. } = *this.sema.types.get(aty) {
                            collect_assoc_constraints(this, elem, ae, gp_name, tpl_mod, out);
                        }
                    }
                    TypeExprKind::Path { segs, args } if !args.is_empty() => {
                        if let Some(pgid) = this
                            .sema
                            .resolve_generic_type_path(segs, tpl_mod)
                            .map(|g| this.unwrap_generic_type_alias(g))
                            && let Some((agid, amargs)) =
                                this.sema.mono_type_origin.get(&aty).cloned()
                            && this.unwrap_generic_type_alias(agid) == pgid
                        {
                            let mut am_idx = 0usize;
                            for ga in args {
                                if let GenericArg::Type(ate) = ga {
                                    while let Some(MonoArg::Const(_)) = amargs.get(am_idx) {
                                        am_idx += 1;
                                    }
                                    if let Some(&MonoArg::Type(at_ty)) = amargs.get(am_idx) {
                                        collect_assoc_constraints(
                                            this, ate, at_ty, gp_name, tpl_mod, out,
                                        );
                                    }
                                    am_idx += 1;
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            for gp in &decl.generics {
                let GenericParam::Type(__tp) = gp else {
                    continue;
                };
                let TypeGenericParam {
                    name: gp_name,
                    trait_bounds,
                    trait_bound_args,
                    ..
                } = __tp.as_ref();
                if inf_types.contains_key(gp_name) {
                    continue;
                }
                let mut assoc_reqs: Vec<(String, TypeId)> = Vec::new();
                for (pte, ha_opt) in param_tes.iter().zip(checked_args.iter()) {
                    if let Some(ha) = ha_opt {
                        collect_assoc_constraints(
                            self,
                            pte,
                            ha.ty,
                            gp_name,
                            tpl_mod,
                            &mut assoc_reqs,
                        );
                    }
                }
                if assoc_reqs.is_empty() {
                    continue;
                }
                let mut bound_tids: Vec<TraitId> = Vec::new();
                for bp in trait_bounds {
                    if let Some(tid) = self.sema.resolve_trait_path(bp, tpl_mod)
                        && !bound_tids.contains(&tid)
                    {
                        bound_tids.push(tid);
                    }
                }
                for (bp, _) in trait_bound_args {
                    if let Some(tid) = self.sema.resolve_trait_path(bp, tpl_mod)
                        && !bound_tids.contains(&tid)
                    {
                        bound_tids.push(tid);
                    }
                }
                for (lhs, bp, _) in &decl.where_trait_bounds {
                    if matches!(
                        &lhs.kind,
                        TypeExprKind::Path { segs, args }
                            if segs.len() == 1 && args.is_empty() && &segs[0] == gp_name
                    ) && let Some(tid) = self.sema.resolve_trait_path(bp, tpl_mod)
                        && !bound_tids.contains(&tid)
                    {
                        bound_tids.push(tid);
                    }
                }
                let matches_all = |sema: &mut crate::rust::sema::Sema, cand: TypeId| -> bool {
                    assoc_reqs.iter().all(|(aname, aty)| {
                        bound_tids.iter().any(|&btid| {
                            sema.resolve_assoc_type(cand, Some(btid), aname) == Some(*aty)
                        }) || (bound_tids.is_empty()
                            && sema.resolve_assoc_type(cand, None, aname) == Some(*aty))
                    })
                };
                let mut scope_cands: Vec<TypeId> = Vec::new();
                for env in self.sema.subst_stack.iter().rev() {
                    for &ty in env.types.values() {
                        if !scope_cands.contains(&ty) {
                            scope_cands.push(ty);
                        }
                    }
                }
                if let Some(st) = self.self_ty
                    && !scope_cands.contains(&st)
                {
                    scope_cands.push(st);
                }
                let mut matched_scope: Option<TypeId> = None;
                let mut ambig_scope = false;
                for cand in scope_cands {
                    if matches_all(self.sema, cand) {
                        if matched_scope.is_some_and(|prev| prev != cand) {
                            ambig_scope = true;
                            break;
                        }
                        matched_scope = Some(cand);
                    }
                }
                if !ambig_scope && let Some(ty) = matched_scope {
                    inf_types.insert(gp_name.clone(), ty);
                    continue;
                }
                if !bound_tids.is_empty() {
                    self.sema.sync_trait_impl_index();
                    let first_btid = bound_tids[0];
                    let imp_idxs = self
                        .sema
                        .trait_impls_by_trait
                        .get(&first_btid)
                        .cloned()
                        .unwrap_or_default();
                    let mut matched_imp: Option<TypeId> = None;
                    let mut ambig_imp = false;
                    let partial_outer_gid = decl
                        .generics
                        .iter()
                        .position(
                            |g| matches!(g, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == gp_name }),
                        )
                        .and_then(|idx| explicit_ty_args.get(idx))
                        .and_then(|ga| match ga {
                            GenericArg::Type(TypeExpr {
                                kind: TypeExprKind::Path { segs, .. },
                                ..
                            }) => self
                                .sema
                                .resolve_generic_type_path(segs, self.mod_id)
                                .map(|g| self.unwrap_generic_type_alias(g)),
                            _ => None,
                        });
                    for idx in imp_idxs {
                        let (imp_mod, imp_gens, imp_target) = {
                            let ti = &self.sema.trait_impls[idx];
                            (
                                ti.mod_id,
                                ti.block.generics.clone(),
                                ti.block.target.clone(),
                            )
                        };
                        if imp_gens.is_empty() {
                            let Ok(cand) = self.sema.resolve_type(&imp_target, imp_mod, None)
                            else {
                                continue;
                            };
                            if matches_all(self.sema, cand) {
                                if matched_imp.is_some_and(|prev| prev != cand) {
                                    ambig_imp = true;
                                    break;
                                }
                                matched_imp = Some(cand);
                            }
                        } else if let Some(want_gid) = partial_outer_gid
                            && let TypeExprKind::Path { segs: tsegs, .. } = &imp_target.kind
                            && self
                                .sema
                                .resolve_generic_type_path(tsegs, imp_mod)
                                .map(|g| self.unwrap_generic_type_alias(g))
                                == Some(want_gid)
                        {
                            let mut ti_inf_t = BTreeMap::new();
                            let mut ti_inf_c = BTreeMap::new();
                            for (aname, aty) in &assoc_reqs {
                                let assoc_opt = {
                                    let ti = &self.sema.trait_impls[idx];
                                    self.sema.lookup_trait_impl_or_default_type(ti, aname)
                                };
                                if let Some((ate, _, amod)) = assoc_opt {
                                    self.sema.unify_type_expr(
                                        &ate,
                                        *aty,
                                        &imp_gens,
                                        &mut ti_inf_t,
                                        &mut ti_inf_c,
                                        amod,
                                        None,
                                    );
                                }
                            }
                            if let Some(cand) = self.try_resolve_under(
                                &imp_target,
                                imp_mod,
                                None,
                                None,
                                &ti_inf_t,
                                &ti_inf_c,
                            ) && matches_all(self.sema, cand)
                            {
                                if matched_imp.is_some_and(|prev| prev != cand) {
                                    ambig_imp = true;
                                    break;
                                }
                                matched_imp = Some(cand);
                            }
                        }
                    }
                    if !ambig_imp && let Some(ty) = matched_imp {
                        inf_types.insert(gp_name.clone(), ty);
                    }
                }
            }
        }

        if !decl.generics.is_empty()
            && decl.generics.iter().any(|gp| match gp {
                GenericParam::Type(__tp) => {
                    let TypeGenericParam { name, .. } = __tp.as_ref();
                    !inf_types.contains_key(name)
                }
                GenericParam::Const(__cp) => {
                    let ConstGenericParam { name, .. } = __cp.as_ref();
                    !inf_consts.contains_key(name)
                }
            })
        {
            if let Some(isub) = eff_impl_subst {
                self.sema.push_subst(isub.clone());
            }
            self.propagate_trait_bound_args(
                &decl.generics,
                &mut inf_types,
                &mut inf_consts,
                tpl_mod,
            );
            if eff_impl_subst.is_some() {
                self.sema.pop_subst();
            }
        }

        if self.nom_parser_ie.is_some()
            && let Some(ok_ty) = self.try_ok_hint
            && !decl.generics.is_empty()
        {
            for gp in &decl.generics {
                if let GenericParam::Type(__tp) = gp
                    && let TypeGenericParam {
                        name,
                        trait_bound_args,
                        ..
                    } = __tp.as_ref()
                    && !inf_types.contains_key(name)
                {
                    let is_acc = trait_bound_args
                        .iter()
                        .any(|(bp, _)| bp.last().map(String::as_str) == Some("Accumulate"))
                        || decl.where_trait_bounds.iter().any(|(lhs, bp, _)| {
                            bp.last().map(String::as_str) == Some("Accumulate")
                                && matches!(
                                    &lhs.kind,
                                    TypeExprKind::Path { segs, args }
                                        if segs.len() == 1 && args.is_empty() && &segs[0] == name
                                )
                        });
                    if is_acc {
                        inf_types.insert(name.clone(), ok_ty);
                    }
                }
            }
        }

        if self.seed_nom_parser_generics(decl, tpl_mod, &mut inf_types) && !decl.generics.is_empty()
        {
            if let Some(isub) = eff_impl_subst {
                self.sema.push_subst(isub.clone());
            }
            self.propagate_trait_bound_args(
                &decl.generics,
                &mut inf_types,
                &mut inf_consts,
                tpl_mod,
            );
            if eff_impl_subst.is_some() {
                self.sema.pop_subst();
            }
        }

        // For `fn get_render_function<F>(...) -> impl Fn(..., F) where F: Fn(A, B) -> R + Copy`
        // where `F` is only constrained by a later call to the returned callable, instantiate `F`
        // as `&dyn Fn(A, B) -> R` (which is `Copy` and accepts both closures and fn items).
        if let Some(TypeExpr {
            kind: TypeExprKind::ImplFn(outer_fb),
            ..
        }) = &decl.ret
        {
            for gp in &decl.generics {
                let GenericParam::Type(__tp) = gp else {
                    continue;
                };
                let TypeGenericParam { name, fn_bound, .. } = __tp.as_ref();
                if inf_types.contains_key(name) {
                    continue;
                }
                let in_outer_params = outer_fb.params.iter().any(|op| {
                    matches!(
                        &op.kind,
                        TypeExprKind::Path { segs, args }
                            if segs.len() == 1 && args.is_empty() && &segs[0] == name
                    )
                });
                if !in_outer_params {
                    continue;
                }
                let inner_fb_opt = fn_bound.as_ref().or_else(|| {
                    decl.where_trait_bounds.iter().find_map(|(lhs, tp, ta)| {
                        if tp.len() == 1
                            && tp[0] == "__fn_bound"
                            && matches!(
                                &lhs.kind,
                                TypeExprKind::Path { segs, args }
                                    if segs.len() == 1 && args.is_empty() && &segs[0] == name
                            )
                            && let Some(GenericArg::Type(TypeExpr {
                                kind: TypeExprKind::ImplFn(fb),
                                ..
                            })) = ta.first()
                        {
                            Some(fb.as_ref())
                        } else {
                            None
                        }
                    })
                });
                if let Some(inner_fb) = inner_fb_opt {
                    let mut ptys = Vec::with_capacity(inner_fb.params.len());
                    let mut ok = true;
                    for pte in &inner_fb.params {
                        if let Some(pt) = self.try_resolve_under(
                            pte,
                            tpl_mod,
                            self_ty,
                            eff_impl_subst,
                            &inf_types,
                            &inf_consts,
                        ) {
                            ptys.push(pt);
                        } else {
                            ok = false;
                            break;
                        }
                    }
                    let rty_opt = if ok {
                        match &inner_fb.ret {
                            Some(rte) => self.try_resolve_under(
                                rte,
                                tpl_mod,
                                self_ty,
                                eff_impl_subst,
                                &inf_types,
                                &inf_consts,
                            ),
                            None => Some(TY_UNIT),
                        }
                    } else {
                        None
                    };
                    if let Some(rty) = rty_opt {
                        let dyn_ty =
                            self.sema
                                .types
                                .intern_dyn_trait(crate::rust::types::DynTraitType {
                                    trait_id: usize::MAX,
                                    name: String::from("Fn"),
                                    type_args: Vec::new(),
                                    assoc_bindings: Vec::new(),
                                    fn_sig: Some((ptys, rty)),
                                });
                        let ref_dyn = self.sema.types.intern_ref(false, dyn_ty);
                        inf_types.insert(name.clone(), ref_dyn);
                    }
                }
            }
        }

        // Fallback for `Iterator::sum<S: Sum<Self::Item>>` / `product<P: Product<Self::Item>>`:
        // if an unbound type param has a `Sum<A>` or `Product<A>` bound whose arg `A` resolves
        // (e.g. `&f32`) and there is a unique concrete target type implementing `Sum<A>` / `Product<A>`,
        // infer that target type (`f32`).
        {
            let sum_tid = self.sema.core_trait_id("iter", "Sum");
            let prod_tid = self.sema.core_trait_id("iter", "Product");
            for gp in &decl.generics {
                let GenericParam::Type(__tp) = gp else {
                    continue;
                };
                let TypeGenericParam {
                    name,
                    trait_bound_args,
                    ..
                } = __tp.as_ref();
                if inf_types.contains_key(name) {
                    continue;
                }
                for (bpath, bargs) in trait_bound_args {
                    if bargs.len() != 1 {
                        continue;
                    }
                    let Some(btid) = self.sema.resolve_trait_path(bpath, tpl_mod) else {
                        continue;
                    };
                    if Some(btid) != sum_tid && Some(btid) != prod_tid {
                        continue;
                    }
                    let GenericArg::Type(arg_te) = &bargs[0] else {
                        continue;
                    };
                    let Some(item_ty) = self.try_resolve_under(
                        arg_te,
                        tpl_mod,
                        self_ty,
                        eff_impl_subst,
                        &inf_types,
                        &inf_consts,
                    ) else {
                        continue;
                    };
                    self.sema.sync_trait_impl_index();
                    let Some(idxs) = self.sema.trait_impls_by_trait.get(&btid).cloned() else {
                        continue;
                    };
                    let mut uniq: Option<TypeId> = None;
                    let mut multi = false;
                    for ti_idx in idxs {
                        let (imp_mod, imp_target, imp_targs) = {
                            let imp = &self.sema.trait_impls[ti_idx];
                            if !imp.block.generics.is_empty() {
                                continue;
                            }
                            let Some((_, ref ta)) = imp.block.trait_path else {
                                continue;
                            };
                            (imp.mod_id, imp.block.target.clone(), ta.clone())
                        };
                        let ite = if imp_targs.is_empty() {
                            &imp_target
                        } else if imp_targs.len() == 1 {
                            let GenericArg::Type(ite) = &imp_targs[0] else {
                                continue;
                            };
                            ite
                        } else {
                            continue;
                        };
                        let Ok(impl_arg_ty) = self.sema.resolve_type(ite, imp_mod, None) else {
                            continue;
                        };
                        if impl_arg_ty != item_ty {
                            continue;
                        }
                        let Ok(target_ty) = self.sema.resolve_type(&imp_target, imp_mod, None)
                        else {
                            continue;
                        };
                        if uniq.is_some_and(|u| u != target_ty) {
                            multi = true;
                            break;
                        }
                        uniq = Some(target_ty);
                    }
                    if !multi && let Some(t) = uniq {
                        inf_types.insert(name.clone(), t);
                        break;
                    }
                }
            }
        }

        let (fn_subst, fn_mono_args) = self.finalize_generic_bindings(
            &decl.name,
            &decl.generics,
            &inf_types,
            &inf_consts,
            tpl_mod,
            span,
        )?;

        let mut mono_args = Vec::with_capacity(impl_generics.len() + fn_mono_args.len());
        let mut full_subst = SubstEnv::default();
        if let Some(isub) = impl_subst {
            let mut eff_isub = isub.clone();
            let has_missing_impl_gp = impl_generics.iter().any(|gp| match gp {
                GenericParam::Type(__tp) => {
                    let TypeGenericParam { name, .. } = __tp.as_ref();
                    !eff_isub.types.contains_key(name) && !fn_subst.types.contains_key(name)
                }
                GenericParam::Const(__cp) => {
                    let ConstGenericParam { name, .. } = __cp.as_ref();
                    !eff_isub.consts.contains_key(name) && !fn_subst.consts.contains_key(name)
                }
            });
            if has_missing_impl_gp {
                let mut imp_inf_t = eff_isub.types.clone();
                let mut imp_inf_c = eff_isub.consts.clone();
                for (pte, ha_opt) in param_tes.iter().zip(checked_args.iter()) {
                    if let Some(ha) = ha_opt {
                        self.sema.unify_type_expr(
                            pte,
                            ha.ty,
                            impl_generics,
                            &mut imp_inf_t,
                            &mut imp_inf_c,
                            tpl_mod,
                            self_ty,
                        );
                        if let TypeExprKind::Ref { inner: pte_in, .. } = &pte.kind
                            && let Some(ha_in) = self.sema.types.deref_inner(ha.ty)
                            && let Some(dt) = self.peek_deref_target_ty(ha_in)
                        {
                            self.sema.unify_type_expr(
                                pte_in,
                                dt,
                                impl_generics,
                                &mut imp_inf_t,
                                &mut imp_inf_c,
                                tpl_mod,
                                self_ty,
                            );
                        }
                        // Also unify desugared `f: impl Fn(...) -> O` synthetic fn-bound param
                        // in `decl.generics` against `ha.ty` to infer missing impl params like `O`.
                        if let TypeExprKind::Path { segs, args: pargs } = &pte.kind
                            && segs.len() == 1
                            && pargs.is_empty()
                            && let Some(fb) = decl.generics.iter().find_map(|g| match g {
                                GenericParam::Type(__tp)
                                    if let TypeGenericParam {
                                        name,
                                        fn_bound: Some(fb),
                                        ..
                                    } = __tp.as_ref()
                                        && name == &segs[0] =>
                                {
                                    Some(fb.clone())
                                }
                                _ => None,
                            })
                        {
                            let synth_te = TypeExpr {
                                kind: TypeExprKind::ImplFn(Box::new(fb)),
                                span: pte.span,
                            };
                            self.sema.unify_type_expr(
                                &synth_te,
                                ha.ty,
                                impl_generics,
                                &mut imp_inf_t,
                                &mut imp_inf_c,
                                tpl_mod,
                                self_ty,
                            );
                        }
                    }
                }
                // Defer unifying `Result<_, E>`'s `Err` param against `expected` when `try_err_hint`
                // is active so trait assoc bounds on `decl.generics` (e.g.
                // `N: TryFromCtx<Ctx, Self, Error = E>`) bind `E` before `?`'s outer error type.
                let mut deferred_expected_unify = false;
                if let Some(ret_te) = &decl.ret {
                    let (unify_mod, exp_rt) =
                        self.expand_type_alias_for_unify(tpl_mod, ret_te.clone());
                    if let Some(exp_ty) = expected {
                        let is_try_result = !decl.generics.is_empty()
                            && matches!(
                                &exp_rt.kind,
                                TypeExprKind::Path { segs, args: rargs }
                                    if rargs.len() == 2
                                        && self
                                            .sema
                                            .resolve_generic_type_path(segs, unify_mod)
                                            .map(|g| self.unwrap_generic_type_alias(g))
                                            == self.sema.core_result_gid()
                            );
                        if is_try_result {
                            deferred_expected_unify = true;
                            if let TypeExprKind::Path { args: rargs, .. } = &exp_rt.kind
                                && let Some(GenericArg::Type(ok_te)) = rargs.first()
                                && let TypeKind::Enum(et) = self.sema.types.get(exp_ty).clone()
                                && let Some(ok_v) = et
                                    .variants
                                    .iter()
                                    .find(|v| v.name == "Ok" && v.fields.len() == 1)
                            {
                                self.sema.unify_type_expr(
                                    ok_te,
                                    ok_v.fields[0].ty,
                                    impl_generics,
                                    &mut imp_inf_t,
                                    &mut imp_inf_c,
                                    unify_mod,
                                    self_ty,
                                );
                            }
                        } else {
                            self.sema.unify_type_expr(
                                &exp_rt,
                                exp_ty,
                                impl_generics,
                                &mut imp_inf_t,
                                &mut imp_inf_c,
                                unify_mod,
                                self_ty,
                            );
                        }
                    }
                }
                let still_missing = impl_generics.iter().any(|gp| match gp {
                    GenericParam::Type(__tp) => {
                        let TypeGenericParam { name, .. } = __tp.as_ref();
                        !imp_inf_t.contains_key(name) && !fn_subst.types.contains_key(name)
                    }
                    GenericParam::Const(__cp) => {
                        let ConstGenericParam { name, .. } = __cp.as_ref();
                        !imp_inf_c.contains_key(name) && !fn_subst.consts.contains_key(name)
                    }
                });
                if still_missing && !decl.generics.is_empty() {
                    let mut all_gens = impl_generics.to_vec();
                    all_gens.extend(decl.generics.iter().cloned());
                    let mut comb_t = imp_inf_t.clone();
                    for (k, &v) in &fn_subst.types {
                        comb_t.entry(k.clone()).or_insert(v);
                    }
                    let mut comb_c = imp_inf_c.clone();
                    for (k, &v) in &fn_subst.consts {
                        comb_c.entry(k.clone()).or_insert(v);
                    }
                    for (pte, arg_expr) in param_tes.iter().zip(args.iter()) {
                        let mut cur_e = arg_expr;
                        while let ExprKind::Unary {
                            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut | UnaryOp::Deref,
                            expr: inner,
                        } = &cur_e.kind
                        {
                            cur_e = inner;
                        }
                        let ExprKind::Path {
                            segs: asegs,
                            args: __pa,
                        } = &cur_e.kind
                        else {
                            continue;
                        };
                        let parent_ty_args = __pa.parent_ty_args();
                        let ty_args = __pa.ty_args();
                        if asegs.len() != 1 || !parent_ty_args.is_empty() || !ty_args.is_empty() {
                            continue;
                        }
                        let Some(phints) = self.param_trait_bound_hints.get(&asegs[0]).cloned()
                        else {
                            continue;
                        };
                        for gp in &decl.generics {
                            let GenericParam::Type(__tp) = gp else {
                                continue;
                            };
                            let TypeGenericParam {
                                name: fn_gp,
                                trait_bound_args,
                                ..
                            } = __tp.as_ref();
                            if trait_bound_args.is_empty()
                                || !super::super::ast_util::type_expr_mentions_ident(pte, fn_gp)
                            {
                                continue;
                            }
                            for (bpath, bargs) in trait_bound_args {
                                let Some(btid) = self.sema.resolve_trait_path(bpath, tpl_mod)
                                else {
                                    continue;
                                };
                                for (htid, hargs) in &phints {
                                    if *htid != btid || hargs.len() != bargs.len() {
                                        continue;
                                    }
                                    for (ga, &ht) in bargs.iter().zip(hargs.iter()) {
                                        if let GenericArg::Type(te) = ga {
                                            self.sema.unify_type_expr(
                                                te,
                                                ht,
                                                impl_generics,
                                                &mut comb_t,
                                                &mut comb_c,
                                                tpl_mod,
                                                self_ty,
                                            );
                                        }
                                    }
                                }
                            }
                        }
                    }
                    self.propagate_trait_bound_args(&all_gens, &mut comb_t, &mut comb_c, tpl_mod);
                    for gp in impl_generics {
                        match gp {
                            GenericParam::Type(__tp) => {
                                let TypeGenericParam { name, .. } = __tp.as_ref();
                                if let Some(&v) = comb_t.get(name) {
                                    imp_inf_t.entry(name.clone()).or_insert(v);
                                }
                            }
                            GenericParam::Const(__cp) => {
                                let ConstGenericParam { name, .. } = __cp.as_ref();
                                if let Some(&v) = comb_c.get(name) {
                                    imp_inf_c.entry(name.clone()).or_insert(v);
                                }
                            }
                        }
                    }
                }
                if deferred_expected_unify
                    && let (Some(ret_te), Some(exp_ty)) = (&decl.ret, expected)
                {
                    let (unify_mod, exp_rt) =
                        self.expand_type_alias_for_unify(tpl_mod, ret_te.clone());
                    self.sema.unify_type_expr(
                        &exp_rt,
                        exp_ty,
                        impl_generics,
                        &mut imp_inf_t,
                        &mut imp_inf_c,
                        unify_mod,
                        self_ty,
                    );
                }
                if let Some(ret_te) = &decl.ret
                    && let Some(try_err_ty) = self.try_err_hint
                {
                    let (unify_mod, exp_rt) =
                        self.expand_type_alias_for_unify(tpl_mod, ret_te.clone());
                    if let TypeExprKind::Path { segs, args: rargs } = &exp_rt.kind
                        && rargs.len() == 2
                        && let GenericArg::Type(err_te) = &rargs[1]
                        && self
                            .sema
                            .resolve_generic_type_path(segs, unify_mod)
                            .map(|g| self.unwrap_generic_type_alias(g))
                            == self.sema.core_result_gid()
                    {
                        self.sema.unify_type_expr(
                            err_te,
                            try_err_ty,
                            impl_generics,
                            &mut imp_inf_t,
                            &mut imp_inf_c,
                            unify_mod,
                            self_ty,
                        );
                    }
                }
                for (k, v) in imp_inf_t {
                    eff_isub.types.entry(k).or_insert(v);
                }
                for (k, v) in imp_inf_c {
                    eff_isub.consts.entry(k).or_insert(v);
                }
            }
            full_subst = eff_isub.clone();
            for gp in impl_generics {
                match gp {
                    GenericParam::Type(__tp) => {
                        let TypeGenericParam { name, .. } = __tp.as_ref();
                        if let Some(&tid) = eff_isub.types.get(name) {
                            mono_args.push(MonoArg::Type(tid));
                        }
                    }
                    GenericParam::Const(__cp) => {
                        let ConstGenericParam { name, .. } = __cp.as_ref();
                        if let Some(&(val, _)) = eff_isub.consts.get(name) {
                            mono_args.push(MonoArg::Const(val));
                        }
                    }
                }
            }
        }
        for (k, v) in fn_subst.types {
            full_subst.types.insert(k, v);
        }
        for (k, v) in fn_subst.consts {
            full_subst.consts.insert(k, v);
        }
        mono_args.extend(fn_mono_args);

        let fid = self.sema.instantiate_mono_fn(
            key,
            mono_args.clone(),
            tpl_mod,
            tpl_file,
            self_ty,
            decl,
            attrs,
            full_subst,
            span,
        )?;
        self.sema.ensure_rpit_fn_checked(fid)?;
        let sig = self.sema.fn_sigs[fid.0 as usize].clone();
        #[cfg(feature = "std")]
        if std::env::var_os("BADC_TRACE_ERRORS").is_some()
            && sig.is_rpit
            && sig.ret == TY_UNIT
            && (self.sema.modules[self.mod_id]
                .path_prefix
                .contains("wax::token::parse")
                || self.sema.modules[tpl_mod].path_prefix.starts_with("nom::"))
        {
            eprintln!(
                "[BADC_TRACE_RPIT_UNIT] caller_mod={} callee={} fid={} tpl_mod={} needs={}",
                self.sema.modules[self.mod_id].path_prefix,
                decl.name,
                fid.0,
                self.sema.modules[tpl_mod].path_prefix,
                sig.needs_rpit_body
            );
        }

        let mut hargs = Vec::with_capacity(sig.params.len());
        let arg_param_offset = if let Some((hrecv, recv_span)) = self_recv {
            let (want_ref, want_mut) = self_param_info.unwrap();
            let base_ty = self_ty.unwrap_or(hrecv.ty);
            let Some(&self_pt) = sig.params.first() else {
                return Err(RustError::new(
                    Phase::Sema,
                    span,
                    format!(
                        "method `{}` signature is missing `self` parameter",
                        decl.name
                    ),
                ));
            };
            let self_arg =
                self.coerce_self_receiver(hrecv, recv_span, base_ty, want_ref, want_mut, self_pt)?;
            hargs.push(self_arg);
            1
        } else {
            0
        };
        for (ha_opt, &pt) in checked_args
            .into_iter()
            .zip(sig.params[arg_param_offset..].iter())
        {
            hargs.push(self.coerce_expr(ha_opt.unwrap(), pt)?);
        }

        Ok(HirExpr {
            kind: HirExprKind::CallDirect {
                callee: fid,
                args: hargs,
            },
            ty: sig.ret,
            span,
        })
    }
}
