//! Closure signature hint inference, `Fn`-bound return unification, and ZST `FnDef` wrapping.

use super::*;

impl<'a> BodyChecker<'a> {
    #[allow(clippy::too_many_arguments)]
    pub(in super::super) fn closure_hint_for_param(
        &mut self,
        param_te: &TypeExpr,
        generics: &[GenericParam],
        tpl_mod: usize,
        tpl_self: Option<TypeId>,
        base_subst: Option<&SubstEnv>,
        inf_types: &BTreeMap<String, TypeId>,
        inf_consts: &BTreeMap<String, (i128, TypeId)>,
        ret_expected: Option<(&TypeExpr, TypeId)>,
    ) -> Option<(Vec<TypeId>, Option<TypeId>)> {
        let unwrapped = match &param_te.kind {
            TypeExprKind::Ref { inner, .. } => inner.as_ref(),
            _ => param_te,
        };
        if let TypeExprKind::Path { segs, args } = &unwrapped.kind
            && let Some(agid) = self.sema.resolve_generic_type_path(segs, tpl_mod)
            && let crate::rust::sema::generics::GenericTypeKind::Alias(aliased) =
                self.sema.generic_types[agid.0 as usize].kind.clone()
            && let TypeExprKind::FnPtr(__fp) = &aliased.kind
            && let FnPtrTypeExpr { params, ret, .. } = __fp.as_ref()
        {
            let alias_mod = self.sema.generic_types[agid.0 as usize].mod_id;
            let alias_gens = self.sema.generic_types[agid.0 as usize].generics.clone();
            let mut alias_inf_t = BTreeMap::new();
            let mut alias_inf_c = BTreeMap::new();
            for (gp, ga) in alias_gens.iter().zip(args.iter()) {
                match (gp, ga) {
                    (GenericParam::Type(__tp), GenericArg::Type(te)) => {
                        let TypeGenericParam { name, .. } = __tp.as_ref();
                        if let Some(t) = self.try_resolve_under_with_generics(
                            te, generics, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                        ) {
                            alias_inf_t.insert(name.clone(), t);
                        }
                    }
                    (GenericParam::Const(__cp), GenericArg::Const(ce)) => {
                        let ConstGenericParam { name, ty, .. } = __cp.as_ref();
                        let cty = self
                            .sema
                            .resolve_type(ty, alias_mod, None)
                            .unwrap_or(TY_USIZE);
                        if let Ok((cv, _)) =
                            self.sema.eval_const_expr(ce, Some(cty), tpl_mod, tpl_self)
                            && let Some(v) = cv.as_i128()
                        {
                            alias_inf_c.insert(name.clone(), (v, cty));
                        }
                    }
                    _ => {}
                }
            }
            let mut ps = Vec::with_capacity(params.len());
            let mut all_p = true;
            for p in params {
                if let Some(pt) =
                    self.try_resolve_under(p, alias_mod, None, None, &alias_inf_t, &alias_inf_c)
                {
                    ps.push(pt);
                } else {
                    all_p = false;
                    break;
                }
            }
            let r = match ret {
                None => Some(TY_UNIT),
                Some(r_te) => {
                    self.try_resolve_under(r_te, alias_mod, None, None, &alias_inf_t, &alias_inf_c)
                }
            };
            if all_p || r.is_some() {
                return Some((if all_p { ps } else { Vec::new() }, r));
            }
        }
        match &unwrapped.kind {
            TypeExprKind::Path { segs, args } if segs.len() == 1 && args.is_empty() => {
                let pname = &segs[0];
                if let Some(fb) = generics.iter().find_map(|g| match g {
                    GenericParam::Type(__tp)
                        if let TypeGenericParam {
                            name,
                            fn_bound: Some(fb),
                            ..
                        } = __tp.as_ref()
                            && name == pname =>
                    {
                        Some(fb)
                    }
                    _ => None,
                }) {
                    let mut params = Vec::with_capacity(fb.params.len());
                    let mut all_params = true;
                    for p in &fb.params {
                        if let Some(pt) = self.try_resolve_under_with_generics(
                            p, generics, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                        ) {
                            params.push(pt);
                        } else {
                            all_params = false;
                            break;
                        }
                    }
                    let mut ret = match &fb.ret {
                        None => Some(TY_UNIT),
                        Some(r_te) => self.try_resolve_under_with_generics(
                            r_te, generics, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                        ),
                    };
                    if !fb.is_async
                        && ret.is_none()
                        && let Some(TypeExpr {
                            kind:
                                TypeExprKind::Path {
                                    segs: rsegs,
                                    args: rargs,
                                },
                            ..
                        }) = fb.ret.as_deref()
                        && rsegs.len() == 1
                        && rargs.is_empty()
                        && let Some(out_te) = generics.iter().find_map(|g| match g {
                            GenericParam::Type(__tp)
                                if let TypeGenericParam {
                                    name, assoc_bounds, ..
                                } = __tp.as_ref()
                                    && name == &rsegs[0] =>
                            {
                                assoc_bounds.iter().find_map(|(tp, an, ate)| {
                                    (tp.last().map(String::as_str) == Some("Future")
                                        && an == "Output")
                                        .then_some(ate)
                                })
                            }
                            _ => None,
                        })
                        && let Some(out_ty) = self.try_resolve_under(
                            out_te, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                        )
                        && let Some(fut_tid) = self.sema.core_future_trait_id()
                    {
                        ret = Some(self.sema.types.intern_dyn_trait(DynTraitType {
                            trait_id: fut_tid.0 as usize,
                            name: String::from("Future"),
                            type_args: Vec::new(),
                            assoc_bindings: vec![(String::from("Output"), out_ty)],
                            fn_sig: None,
                        }));
                    }
                    if !all_params {
                        if let Some(r) = ret {
                            return Some((Vec::new(), Some(r)));
                        }
                        return None;
                    }
                    if fb.is_async {
                        ret = ret.and_then(|out_ty| {
                            let fut_tid = self.sema.core_future_trait_id()?;
                            Some(self.sema.types.intern_dyn_trait(DynTraitType {
                                trait_id: fut_tid.0 as usize,
                                name: String::from("Future"),
                                type_args: Vec::new(),
                                assoc_bindings: vec![(String::from("Output"), out_ty)],
                                fn_sig: None,
                            }))
                        });
                    }
                    if ret.is_none()
                        && let Some((decl_ret, exp_ty)) = ret_expected
                        && let TypeKind::DynTrait(dt) = self
                            .sema
                            .types
                            .get(self.sema.types.peel_single_field_wrappers(exp_ty))
                            .clone()
                        && let TypeExprKind::Path { segs: rsegs, .. } = &decl_ret.kind
                    {
                        if let Some(&(_, item_ty)) =
                            dt.assoc_bindings.iter().find(|(n, _)| n == "Item")
                        {
                            match rsegs.last().map(String::as_str) {
                                Some("Map") => ret = Some(item_ty),
                                Some("FilterMap") => {
                                    if let Some(ogid) = self.sema.core_option_gid()
                                        && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                                            ogid,
                                            vec![MonoArg::Type(item_ty)],
                                            param_te.span,
                                        )
                                    {
                                        ret = Some(ot);
                                    }
                                }
                                _ => {}
                            }
                        } else if rsegs.last().map(String::as_str) == Some("PollFn")
                            && let Some(&(_, out_ty)) =
                                dt.assoc_bindings.iter().find(|(n, _)| n == "Output")
                            && let Some(pgid) = self.sema.core_poll_gid()
                            && let Ok(pt) = self.sema.instantiate_generic_type_mono(
                                pgid,
                                vec![MonoArg::Type(out_ty)],
                                param_te.span,
                            )
                        {
                            ret = Some(pt);
                        }
                    }
                    if ret.is_none()
                        && let Some(out_ty) = self.arg_future_output
                        && let Some(fb_ret) = fb.ret.as_deref()
                        && let TypeExprKind::Path {
                            segs: frs,
                            args: fra,
                        } = &fb_ret.kind
                        && frs.last().map(String::as_str) == Some("Poll")
                        && fra.len() == 1
                        && let Some(pgid) = self.sema.core_poll_gid()
                        && let Ok(pt) = self.sema.instantiate_generic_type_mono(
                            pgid,
                            vec![MonoArg::Type(out_ty)],
                            param_te.span,
                        )
                    {
                        ret = Some(pt);
                    }
                    return Some((params, ret));
                }
                // Check blanket trait impls with a `Fn*` bound (e.g. `impl<F: FnOnce(TokenMarker) -> T> Peek for F`).
                let tbounds: Vec<Vec<String>> = generics
                    .iter()
                    .find_map(|g| match g {
                        GenericParam::Type(__tp)
                            if let TypeGenericParam {
                                name, trait_bounds, ..
                            } = __tp.as_ref()
                                && name == pname =>
                        {
                            Some(trait_bounds.clone())
                        }
                        _ => None,
                    })
                    .unwrap_or_default();
                self.sema.sync_trait_impl_index();
                for tb in &tbounds {
                    let Some(req_tid) = self.sema.resolve_trait_path(tb, tpl_mod) else {
                        continue;
                    };
                    let Some(idxs) = self
                        .sema
                        .trait_fn_bound_blanket_impls
                        .get(&req_tid)
                        .cloned()
                    else {
                        continue;
                    };
                    for idx in idxs {
                        let imp_mod = self.sema.trait_impls[idx].mod_id;
                        let imp_generics = self.sema.trait_impls[idx].block.generics.clone();
                        let imp_target = self.sema.trait_impls[idx].block.target.clone();
                        let TypeExprKind::Path {
                            segs: tsegs,
                            args: targs,
                        } = &imp_target.kind
                        else {
                            continue;
                        };
                        if tsegs.len() != 1 || !targs.is_empty() {
                            continue;
                        }
                        let bname = &tsegs[0];
                        if let Some(fb) = imp_generics.iter().find_map(|g| match g {
                            GenericParam::Type(__tp)
                                if let TypeGenericParam {
                                    name,
                                    fn_bound: Some(fb),
                                    ..
                                } = __tp.as_ref()
                                    && name == bname =>
                            {
                                Some(fb.clone())
                            }
                            _ => None,
                        }) {
                            let saved_subst = core::mem::take(&mut self.sema.subst_stack);
                            let mut params = Vec::with_capacity(fb.params.len());
                            let mut ok = true;
                            for p in &fb.params {
                                if let Ok(pt) = self.sema.resolve_type(p, imp_mod, None) {
                                    params.push(pt);
                                } else {
                                    ok = false;
                                    break;
                                }
                            }
                            let mut ret = if ok {
                                fb.ret
                                    .as_deref()
                                    .and_then(|r| self.sema.resolve_type(r, imp_mod, None).ok())
                            } else {
                                None
                            };
                            self.sema.subst_stack = saved_subst;
                            if ok && !params.is_empty() {
                                if ret.is_none()
                                    && let Some(r_te) = fb.ret.as_deref()
                                    && let Some((decl_ret, exp_ty)) = ret_expected
                                {
                                    let mut assoc_map = BTreeMap::new();
                                    for item in &self.sema.trait_impls[idx].block.items {
                                        if let ItemKind::TypeAlias(__ta) = &item.kind
                                            && let TypeAliasDecl { name, ty, .. } = __ta.as_ref()
                                        {
                                            assoc_map.insert(name.clone(), ty.clone());
                                        }
                                    }
                                    if !assoc_map.is_empty() {
                                        let (unify_mod, exp_ret_te) = self
                                            .expand_type_alias_for_unify(tpl_mod, decl_ret.clone());
                                        let rewritten = subst_param_assoc_in_type_expr(
                                            &exp_ret_te,
                                            pname,
                                            &assoc_map,
                                        );
                                        let mut imp_inf_types = BTreeMap::new();
                                        let mut imp_inf_consts = BTreeMap::new();
                                        self.sema.unify_type_expr(
                                            &rewritten,
                                            exp_ty,
                                            &imp_generics,
                                            &mut imp_inf_types,
                                            &mut imp_inf_consts,
                                            unify_mod,
                                            None,
                                        );
                                        if !imp_inf_types.is_empty() || !imp_inf_consts.is_empty() {
                                            ret = self.try_resolve_under(
                                                r_te,
                                                imp_mod,
                                                None,
                                                None,
                                                &imp_inf_types,
                                                &imp_inf_consts,
                                            );
                                        }
                                    }
                                }
                                return Some((params, ret));
                            }
                        }
                    }
                }
                let tbound_args: Vec<(Vec<String>, Vec<GenericArg>)> = generics
                    .iter()
                    .find_map(|g| match g {
                        GenericParam::Type(__tp)
                            if let TypeGenericParam {
                                name,
                                trait_bound_args,
                                ..
                            } = __tp.as_ref()
                                && name == pname =>
                        {
                            Some(trait_bound_args.clone())
                        }
                        _ => None,
                    })
                    .unwrap_or_default();
                for (tb, ta) in &tbound_args {
                    let Some(req_tid) = self.sema.resolve_trait_path(tb, tpl_mod) else {
                        continue;
                    };
                    let Some(idxs) = self
                        .sema
                        .trait_fn_bound_blanket_impls
                        .get(&req_tid)
                        .cloned()
                    else {
                        continue;
                    };
                    let resolved_ta: Vec<Option<TypeId>> = ta
                        .iter()
                        .map(|ga| match ga {
                            GenericArg::Type(te) => self.try_resolve_under_with_generics(
                                te, generics, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                            ),
                            _ => None,
                        })
                        .collect();
                    for idx in idxs {
                        let (imp_mod, imp_generics, imp_target, imp_targs, imp_wtb) = {
                            let imp = &self.sema.trait_impls[idx];
                            let Some((_, ref ita)) = imp.block.trait_path else {
                                continue;
                            };
                            (
                                imp.mod_id,
                                imp.block.generics.clone(),
                                imp.block.target.clone(),
                                ita.clone(),
                                imp.block.where_trait_bounds.clone(),
                            )
                        };
                        let TypeExprKind::Path {
                            segs: tsegs,
                            args: targs,
                        } = &imp_target.kind
                        else {
                            continue;
                        };
                        if tsegs.len() != 1 || !targs.is_empty() {
                            continue;
                        }
                        let bname = &tsegs[0];
                        let fb_opt = imp_generics
                            .iter()
                            .find_map(|g| match g {
                                GenericParam::Type(__tp)
                                    if let TypeGenericParam {
                                        name,
                                        fn_bound: Some(fb),
                                        ..
                                    } = __tp.as_ref()
                                        && name == bname =>
                                {
                                    Some(fb.clone())
                                }
                                _ => None,
                            })
                            .or_else(|| {
                                imp_wtb.iter().find_map(|(lhs, tp, wta)| {
                                    if tp.len() == 1
                                        && tp[0] == "__fn_bound"
                                        && matches!(
                                            &lhs.kind,
                                            TypeExprKind::Path { segs: ls, args: la }
                                                if ls.len() == 1 && la.is_empty() && &ls[0] == bname
                                        )
                                        && let Some(GenericArg::Type(TypeExpr {
                                            kind: TypeExprKind::ImplFn(fb),
                                            ..
                                        })) = wta.first()
                                    {
                                        Some(fb.as_ref().clone())
                                    } else {
                                        None
                                    }
                                })
                            });
                        let Some(fb) = fb_opt else {
                            continue;
                        };
                        let mut imp_inf_t = BTreeMap::new();
                        let mut imp_inf_c = BTreeMap::new();
                        for (r_opt, imp_ga) in resolved_ta.iter().zip(imp_targs.iter()) {
                            if let (Some(rty), GenericArg::Type(ite)) = (r_opt, imp_ga) {
                                self.sema.unify_type_expr(
                                    ite,
                                    *rty,
                                    &imp_generics,
                                    &mut imp_inf_t,
                                    &mut imp_inf_c,
                                    imp_mod,
                                    None,
                                );
                            }
                        }
                        let mut params = Vec::with_capacity(fb.params.len());
                        let mut all_p = true;
                        for p in &fb.params {
                            if let Some(pt) = self
                                .try_resolve_under(p, imp_mod, None, None, &imp_inf_t, &imp_inf_c)
                            {
                                params.push(pt);
                            } else {
                                all_p = false;
                                break;
                            }
                        }
                        let ret = fb.ret.as_deref().and_then(|r| {
                            self.try_resolve_under(r, imp_mod, None, None, &imp_inf_t, &imp_inf_c)
                        });
                        if all_p && !params.is_empty() {
                            return Some((params, ret));
                        }
                    }
                }
                None
            }
            TypeExprKind::FnPtr(__fp) => {
                let FnPtrTypeExpr { params, ret, .. } = __fp.as_ref();
                let mut ps = Vec::with_capacity(params.len());
                let mut all_p = true;
                for p in params {
                    if let Some(pt) = self.try_resolve_under_with_generics(
                        p, generics, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                    ) {
                        ps.push(pt);
                    } else {
                        all_p = false;
                        break;
                    }
                }
                let r = match ret {
                    None => Some(TY_UNIT),
                    Some(r_te) => self.try_resolve_under_with_generics(
                        r_te, generics, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                    ),
                };
                if all_p || r.is_some() {
                    Some((if all_p { ps } else { Vec::new() }, r))
                } else {
                    None
                }
            }
            TypeExprKind::ImplFn(fb) => {
                let mut ps = Vec::with_capacity(fb.params.len());
                let mut all_p = true;
                for p in &fb.params {
                    if let Some(pt) = self.try_resolve_under_with_generics(
                        p, generics, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                    ) {
                        ps.push(pt);
                    } else {
                        all_p = false;
                        break;
                    }
                }
                let r = match &fb.ret {
                    None => Some(TY_UNIT),
                    Some(r_te) => self.try_resolve_under_with_generics(
                        r_te, generics, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                    ),
                };
                if all_p || r.is_some() {
                    Some((if all_p { ps } else { Vec::new() }, r))
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    #[allow(clippy::too_many_arguments, clippy::type_complexity)]
    pub(in super::super) fn inner_closure_hint_for_param(
        &mut self,
        param_te: &TypeExpr,
        generics: &[GenericParam],
        where_trait_bounds: &[(TypeExpr, Vec<String>, Vec<GenericArg>)],
        tpl_mod: usize,
        tpl_self: Option<TypeId>,
        base_subst: Option<&SubstEnv>,
        inf_types: &BTreeMap<String, TypeId>,
        inf_consts: &BTreeMap<String, (i128, TypeId)>,
    ) -> (Option<(Vec<TypeId>, Option<TypeId>)>, Option<TypeId>) {
        let unwrapped = match &param_te.kind {
            TypeExprKind::Ref { inner, .. } => inner.as_ref(),
            _ => param_te,
        };
        let find_fn_bound = |pname: &str| -> Option<&FnBound> {
            generics
                .iter()
                .find_map(|g| match g {
                    GenericParam::Type(__tp)
                        if let TypeGenericParam {
                            name,
                            fn_bound: Some(fb),
                            ..
                        } = __tp.as_ref()
                            && name == pname =>
                    {
                        Some(fb)
                    }
                    _ => None,
                })
                .or_else(|| {
                    where_trait_bounds.iter().find_map(|(lhs, tp, ta)| {
                        if tp.len() == 1
                            && tp[0] == "__fn_bound"
                            && matches!(
                                &lhs.kind,
                                TypeExprKind::Path { segs: lsegs, args: largs }
                                    if lsegs.len() == 1
                                        && largs.is_empty()
                                        && lsegs[0] == pname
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
                })
        };
        let extract_result_err = |this: &mut Self, ir_te: &TypeExpr| -> Option<TypeId> {
            let TypeExprKind::Path {
                segs: rsegs,
                args: rargs,
            } = &ir_te.kind
            else {
                return None;
            };
            if rsegs.last().map(String::as_str) == Some("Result")
                && rargs.len() == 2
                && let GenericArg::Type(err_te) = &rargs[1]
            {
                return this.try_resolve_under(
                    err_te, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                );
            }
            if rargs.len() == 1
                && let Some(agid) = this.sema.resolve_generic_type_path(rsegs, tpl_mod)
                && let crate::rust::sema::generics::GenericTypeKind::Alias(aliased) =
                    this.sema.generic_types[agid.0 as usize].kind.clone()
                && let alias_mod = this.sema.generic_types[agid.0 as usize].mod_id
                && let alias_gens = this.sema.generic_types[agid.0 as usize].generics.clone()
                && let TypeExprKind::Path {
                    segs: asegs,
                    args: aargs,
                } = &aliased.kind
                && asegs.last().map(String::as_str) == Some("Result")
                && aargs.len() == 2
                && let GenericArg::Type(err_te) = &aargs[1]
            {
                return this
                    .sema
                    .resolve_type(err_te, alias_mod, None)
                    .ok()
                    .or_else(|| {
                        if let TypeExprKind::Path { segs: es, args: ea } = &err_te.kind
                            && es.len() == 1
                            && ea.is_empty()
                            && let Some(GenericParam::Type(__tp)) = alias_gens.iter().find(|gp| {
                                matches!(gp, GenericParam::Type(__tp1) if { let TypeGenericParam { name, .. } = __tp1.as_ref(); name == &es[0] })
                            }) && let TypeGenericParam {
                                default: Some(def_te),
                                ..
                            } = __tp.as_ref()
                        {
                            this.sema.resolve_type(def_te, alias_mod, None).ok()
                        } else {
                            None
                        }
                    });
            }
            None
        };
        if let TypeExprKind::FnPtr(__fp) = &unwrapped.kind
            && let FnPtrTypeExpr {
                ret: Some(ret_te), ..
            } = __fp.as_ref()
        {
            return (None, extract_result_err(self, ret_te));
        }
        let outer_fb: Option<&FnBound> = match &unwrapped.kind {
            TypeExprKind::ImplFn(fb) => Some(fb.as_ref()),
            TypeExprKind::Path { segs, args } if segs.len() == 1 && args.is_empty() => {
                find_fn_bound(&segs[0])
            }
            _ => None,
        };
        let Some(ret_te) = outer_fb.and_then(|fb| fb.ret.as_deref()) else {
            return (None, None);
        };
        let inner_fb_opt: Option<&FnBound> = match &ret_te.kind {
            TypeExprKind::ImplFn(fb) => Some(fb.as_ref()),
            TypeExprKind::Path { segs, args } if segs.len() == 1 && args.is_empty() => {
                find_fn_bound(&segs[0])
            }
            _ => None,
        };
        let Some(inner_fb) = inner_fb_opt else {
            return (None, extract_result_err(self, ret_te));
        };
        let inner_csig = self.closure_hint_for_param(
            &TypeExpr {
                kind: TypeExprKind::ImplFn(Box::new(inner_fb.clone())),
                span: ret_te.span,
            },
            generics,
            tpl_mod,
            tpl_self,
            base_subst,
            inf_types,
            inf_consts,
            None,
        );
        let inner_err = inner_fb
            .ret
            .as_deref()
            .and_then(|ir_te| extract_result_err(self, ir_te));
        (inner_csig, inner_err)
    }

    pub(super) fn wrap_fn_ref_as_zst_fndef(&mut self, fid: FnId, span: Span) -> TypeId {
        if let Some(&existing) = self.sema.fn_def_zst_types.get(&fid) {
            return existing;
        }
        let sig = self.sema.fn_sigs[fid.0 as usize].clone();
        let env_name = format!("__fndef_{}", fid.0);
        let env_ty = self
            .sema
            .types
            .push(TypeKind::Struct(alloc::rc::Rc::new(StructType {
                name: env_name.clone(),
                is_tuple: false,
                repr: Repr::default(),
                fields: Vec::new(),
                size: 0,
                align: 1,
            })));
        let env_ptr_ty = self.sema.types.intern_ref(true, env_ty);
        let cfid = FnId(self.sema.fn_sigs.len() as u32);
        let clink = format!("__rs_fndef_call_{}", cfid.0);
        let mut call_param_tys = Vec::with_capacity(sig.params.len() + 1);
        call_param_tys.push(env_ptr_ty);
        call_param_tys.extend_from_slice(&sig.params);
        self.sema.fn_sigs.push(super::super::super::FnSig {
            name: env_name.clone(),
            link_name: clink.clone(),
            is_exported: false,
            is_c_abi: false,
            is_inline: true,
            is_always_inline: false,
            is_noinline: false,
            is_cold: false,
            self_param: None,
            params: call_param_tys,
            ret: sig.ret,
            rpit_sig: None,
            is_rpit: false,
            needs_rpit_body: false,
        });
        let mut w_locals = Vec::with_capacity(sig.params.len() + 1);
        let mut w_params = Vec::with_capacity(sig.params.len() + 1);
        let env_lid = LocalId(0);
        w_locals.push(HirLocal {
            id: env_lid,
            name: String::from("__env"),
            ty: env_ptr_ty,
            is_mut: false,
            is_param: true,
            is_super: false,
            span,
        });
        w_params.push((env_lid, env_ptr_ty));
        let mut fwd_args = Vec::with_capacity(sig.params.len());
        for (i, &pty) in sig.params.iter().enumerate() {
            let lid = LocalId((i + 1) as u32);
            w_locals.push(HirLocal {
                id: lid,
                name: format!("__p{i}"),
                ty: pty,
                is_mut: false,
                is_param: true,
                is_super: false,
                span,
            });
            w_params.push((lid, pty));
            fwd_args.push(HirExpr {
                kind: HirExprKind::Local(lid),
                ty: pty,
                span,
            });
        }
        let fwd_call = HirExpr {
            kind: HirExprKind::CallDirect {
                callee: fid,
                args: fwd_args,
            },
            ty: sig.ret,
            span,
        };
        self.sema.completed_hir_fns.push(HirFn {
            id: cfid,
            name: env_name,
            link_name: clink,
            is_exported: false,
            is_c_abi: false,
            is_inline: true,
            is_always_inline: false,
            is_noinline: false,
            is_cold: false,
            params: w_params,
            ret: sig.ret,
            locals: w_locals,
            body: HirBlock {
                stmts: Vec::new(),
                tail: Some(Box::new(fwd_call)),
                ty: sig.ret,
                span,
            },
            async_meta: None,
            file: self.file,
            span,
        });
        self.sema.closures.insert(
            env_ty,
            super::super::super::ClosureInfo {
                env_ty,
                call_fn: cfid,
                plain_fn: Some(fid),
                params: sig.params,
                ret: sig.ret,
                consumes_env: false,
                wildcard_ref_param_mask: 0,
            },
        );
        self.sema.fn_def_zst_types.insert(fid, env_ty);
        env_ty
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn unify_fn_bound_ret(
        &mut self,
        pte: &TypeExpr,
        arg_ty: TypeId,
        generics: &[GenericParam],
        inf_types: &mut BTreeMap<String, TypeId>,
        inf_consts: &mut BTreeMap<String, (i128, TypeId)>,
        tpl_mod: usize,
        self_ty: Option<TypeId>,
        explicit_keys: &[String],
    ) {
        let mut unwrapped_arg_ty = arg_ty;
        for _ in 0..4 {
            if self.sema.closures.contains_key(&unwrapped_arg_ty)
                || matches!(self.sema.types.get(unwrapped_arg_ty), TypeKind::FnPtr(_))
                || matches!(
                    self.sema.types.get(unwrapped_arg_ty),
                    TypeKind::DynTrait(dt) if dt.fn_sig.is_some()
                )
            {
                break;
            }
            let next_ty = self
                .sema
                .types
                .deref_inner(unwrapped_arg_ty)
                .or_else(|| self.sema.box_inner_ty(unwrapped_arg_ty))
                .or_else(|| self.sema.rc_inner_ty(unwrapped_arg_ty))
                .or_else(|| {
                    self.sema
                        .mono_type_origin
                        .get(&unwrapped_arg_ty)
                        .and_then(|(g, ma)| {
                            (self.sema.generic_types[g.0 as usize].name == "Arc")
                                .then(|| match ma.first() {
                                    Some(MonoArg::Type(t)) => Some(*t),
                                    _ => None,
                                })
                                .flatten()
                        })
                })
                .or_else(|| match self.sema.types.get(unwrapped_arg_ty) {
                    TypeKind::Struct(st) if st.is_tuple && st.fields.len() == 1 => {
                        Some(st.fields[0].ty)
                    }
                    _ => None,
                });
            if let Some(nt) = next_ty {
                unwrapped_arg_ty = nt;
            } else {
                break;
            }
        }
        let (actual_params, actual_ret) = self
            .sema
            .closures
            .get(&unwrapped_arg_ty)
            .map(|cl| (cl.params.clone(), cl.ret))
            .or_else(|| match self.sema.types.get(unwrapped_arg_ty) {
                TypeKind::FnPtr(fp) => Some((fp.params.clone(), fp.ret)),
                TypeKind::DynTrait(dt) => dt.fn_sig.clone(),
                _ => None,
            })
            .unzip();
        let Some(cl_ret) = actual_ret else {
            return;
        };
        let unwrapped = match &pte.kind {
            TypeExprKind::Ref { inner, .. } => inner.as_ref(),
            _ => pte,
        };
        let fb_opt = match &unwrapped.kind {
            TypeExprKind::ImplFn(fb) => Some(fb.as_ref().clone()),
            TypeExprKind::Path { segs, args: pargs } if segs.len() == 1 && pargs.is_empty() => {
                generics.iter().find_map(|g| match g {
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
            }
            _ => None,
        };
        if let Some(fb) = fb_opt {
            if let Some(ap) = actual_params {
                for (fbp, &apt) in fb.params.iter().zip(ap.iter()) {
                    let (umod, ute) = self.expand_type_alias_for_unify(tpl_mod, fbp.clone());
                    self.sema
                        .unify_type_expr(&ute, apt, generics, inf_types, inf_consts, umod, self_ty);
                }
            }
            if let Some(ret_te) = fb.ret.as_deref().cloned() {
                let eff_cl_ret = if fb.is_async {
                    let fut_tid = self.sema.core_future_trait_id();
                    self.sema
                        .resolve_assoc_type(cl_ret, fut_tid, "Output")
                        .unwrap_or(cl_ret)
                } else {
                    cl_ret
                };
                let (unify_mod, unify_te) = self.expand_type_alias_for_unify(tpl_mod, ret_te);
                if eff_cl_ret == TY_NEVER
                    && let TypeExprKind::Path {
                        segs: rsegs,
                        args: rargs,
                    } = &unify_te.kind
                    && rsegs.len() == 1
                    && rargs.is_empty()
                    && generics
                        .iter()
                        .any(|g| matches!(g, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == &rsegs[0] }))
                {
                    inf_types.entry(rsegs[0].clone()).or_insert(TY_NEVER);
                } else if (matches!(self.sema.types.get(unwrapped_arg_ty), TypeKind::FnPtr(_))
                    || matches!(
                        self.sema.types.get(unwrapped_arg_ty),
                        TypeKind::DynTrait(dt) if dt.fn_sig.is_some()
                    )
                    || self
                        .sema
                        .closures
                        .get(&unwrapped_arg_ty)
                        .is_some_and(|cl| cl.plain_fn.is_some()))
                    && eff_cl_ret != TY_NEVER
                {
                    let mut tmp_t = BTreeMap::new();
                    let mut tmp_c = BTreeMap::new();
                    self.sema.unify_type_expr(
                        &unify_te, eff_cl_ret, generics, &mut tmp_t, &mut tmp_c, unify_mod, self_ty,
                    );
                    for (k, v) in tmp_t {
                        if !explicit_keys.contains(&k) {
                            inf_types.insert(k, v);
                        } else {
                            inf_types.entry(k).or_insert(v);
                        }
                    }
                    for (k, v) in tmp_c {
                        inf_consts.entry(k).or_insert(v);
                    }
                } else {
                    self.sema.unify_type_expr(
                        &unify_te, eff_cl_ret, generics, inf_types, inf_consts, unify_mod, self_ty,
                    );
                }
            }
        }
    }

    /// Infer unbound generic parameters on a call from a closure argument's body using
    /// the callee parameter's `Fn(...)` bound (e.g. `StaticHostFn::<_, false>::new(move |store, params| ...)`
    /// and `vmctx_sync(move |Caller { store, caller }, args| ...)` where `T`/`P` are only
    /// constrained inside the closure body via calls to captured callables or nested callbacks).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn infer_generics_from_closure_fn_bound(
        &mut self,
        closure_expr: &Expr,
        param_te: &TypeExpr,
        generics: &[GenericParam],
        where_trait_bounds: &[(TypeExpr, Vec<String>, Vec<GenericArg>)],
        tpl_mod: usize,
        tpl_self: Option<TypeId>,
        inf_types: &mut BTreeMap<String, TypeId>,
        inf_consts: &mut BTreeMap<String, (i128, TypeId)>,
    ) {
        let ExprKind::Closure {
            params: cparams,
            body: cbody,
            ..
        } = &closure_expr.kind
        else {
            return;
        };
        let unwrapped = match &param_te.kind {
            TypeExprKind::Ref { inner, .. } => inner.as_ref(),
            _ => param_te,
        };
        let fb: Option<FnBound> = match &unwrapped.kind {
            TypeExprKind::ImplFn(fb) => Some(fb.as_ref().clone()),
            TypeExprKind::Path { segs, args } if segs.len() == 1 && args.is_empty() => {
                let pname = &segs[0];
                generics
                    .iter()
                    .find_map(|g| match g {
                        GenericParam::Type(__tp) if let TypeGenericParam {
                            name,
                            fn_bound: Some(fb),
                            ..
                        } = __tp.as_ref() && name == pname => Some(fb.clone()),
                        _ => None,
                    })
                    .or_else(|| {
                        where_trait_bounds.iter().find_map(|(lhs, tp, ta)| {
                            if tp.len() == 1
                                && tp[0] == "__fn_bound"
                                && matches!(
                                    &lhs.kind,
                                    TypeExprKind::Path { segs: lsegs, args: largs }
                                        if lsegs.len() == 1 && largs.is_empty() && &lsegs[0] == pname
                                )
                                && let Some(GenericArg::Type(TypeExpr {
                                    kind: TypeExprKind::ImplFn(fb),
                                    ..
                                })) = ta.first()
                            {
                                Some(fb.as_ref().clone())
                            } else {
                                None
                            }
                        })
                    })
            }
            _ => None,
        };
        let Some(fb) = fb else {
            return;
        };
        if fb.params.len() != cparams.len() {
            return;
        }

        fn subst_te_params(te: &TypeExpr, map: &BTreeMap<String, TypeExpr>) -> TypeExpr {
            if map.is_empty() {
                return te.clone();
            }
            match &te.kind {
                TypeExprKind::Path { segs, args } => {
                    if segs.len() == 1
                        && args.is_empty()
                        && let Some(rep) = map.get(&segs[0])
                    {
                        return rep.clone();
                    }
                    TypeExpr {
                        kind: TypeExprKind::Path {
                            segs: segs.clone(),
                            args: args
                                .iter()
                                .map(|ga| match ga {
                                    GenericArg::Type(t) => {
                                        GenericArg::Type(subst_te_params(t, map))
                                    }
                                    other => other.clone(),
                                })
                                .collect(),
                        },
                        span: te.span,
                    }
                }
                TypeExprKind::Ref { mutable, inner } => TypeExpr {
                    kind: TypeExprKind::Ref {
                        mutable: *mutable,
                        inner: Box::new(subst_te_params(inner, map)),
                    },
                    span: te.span,
                },
                TypeExprKind::Ptr { mutable, inner } => TypeExpr {
                    kind: TypeExprKind::Ptr {
                        mutable: *mutable,
                        inner: Box::new(subst_te_params(inner, map)),
                    },
                    span: te.span,
                },
                TypeExprKind::Slice(inner) => TypeExpr {
                    kind: TypeExprKind::Slice(Box::new(subst_te_params(inner, map))),
                    span: te.span,
                },
                TypeExprKind::Array(inner, len) => TypeExpr {
                    kind: TypeExprKind::Array(Box::new(subst_te_params(inner, map)), len.clone()),
                    span: te.span,
                },
                TypeExprKind::Tuple(es) => TypeExpr {
                    kind: TypeExprKind::Tuple(es.iter().map(|e| subst_te_params(e, map)).collect()),
                    span: te.span,
                },
                _ => te.clone(),
            }
        }

        fn bind_pat_template(
            this: &BodyChecker<'_>,
            pat: &Pat,
            te: &TypeExpr,
            te_mod: usize,
            out: &mut Vec<(String, TypeExpr, usize)>,
        ) {
            match &pat.kind {
                PatKind::Ident { name, subpat, .. } => {
                    if name != "_" {
                        out.push((name.clone(), te.clone(), te_mod));
                    }
                    if let Some(sp) = subpat {
                        bind_pat_template(this, sp, te, te_mod, out);
                    }
                }
                PatKind::Struct(__sp) => {
                    let StructPat { fields, .. } = __sp.as_ref();
                    let inner_te = match &te.kind {
                        TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                        _ => te,
                    };
                    if let TypeExprKind::Path { segs, args } = &inner_te.kind
                        && let Some(raw_gid) = this.sema.resolve_generic_type_path(segs, te_mod)
                    {
                        let gid = this.unwrap_generic_type_alias(raw_gid);
                        let tpl = &this.sema.generic_types[gid.0 as usize];
                        if let crate::rust::sema::generics::GenericTypeKind::Struct(sd) = &tpl.kind
                            && let StructKind::Named(sfields) = &sd.kind
                        {
                            let mut fmap = BTreeMap::new();
                            let mut ai = 0usize;
                            for gp in &tpl.generics {
                                if let GenericParam::Type(__tp) = gp
                                    && let TypeGenericParam { name, .. } = __tp.as_ref()
                                {
                                    while ai < args.len()
                                        && !matches!(args[ai], GenericArg::Type(_))
                                    {
                                        ai += 1;
                                    }
                                    if let Some(GenericArg::Type(ate)) = args.get(ai) {
                                        fmap.insert(name.clone(), ate.clone());
                                        ai += 1;
                                    }
                                }
                            }
                            for fp in fields {
                                if let Some(sf) = sfields.iter().find(|sf| sf.name == fp.name) {
                                    let subst_ft = subst_te_params(&sf.ty, &fmap);
                                    bind_pat_template(this, &fp.pat, &subst_ft, tpl.mod_id, out);
                                }
                            }
                        }
                    }
                }
                PatKind::Tuple {
                    elems,
                    rest_pos: None,
                } => {
                    let inner_te = match &te.kind {
                        TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                        _ => te,
                    };
                    if let TypeExprKind::Tuple(tes) = &inner_te.kind
                        && tes.len() == elems.len()
                    {
                        for (ep, ete) in elems.iter().zip(tes.iter()) {
                            bind_pat_template(this, ep, ete, te_mod, out);
                        }
                    }
                }
                _ => {}
            }
        }

        fn remove_pat_names(pat: &Pat, tracked: &mut Vec<(String, TypeExpr, usize)>) {
            match &pat.kind {
                PatKind::Ident { name, subpat, .. } => {
                    tracked.retain(|(n, _, _)| n != name);
                    if let Some(sp) = subpat {
                        remove_pat_names(sp, tracked);
                    }
                }
                PatKind::Tuple { elems, .. } => {
                    for e in elems {
                        remove_pat_names(e, tracked);
                    }
                }
                PatKind::TupleStruct(__ts) => {
                    let TupleStructPat { elems, .. } = __ts.as_ref();
                    for e in elems {
                        remove_pat_names(e, tracked);
                    }
                }
                PatKind::Slice(__sl) => {
                    let SlicePat {
                        prefix,
                        rest,
                        suffix,
                        ..
                    } = __sl.as_ref();
                    for e in prefix {
                        remove_pat_names(e, tracked);
                    }
                    if let Some(Some(rname)) = rest {
                        tracked.retain(|(n, _, _)| n != rname);
                    }
                    for e in suffix {
                        remove_pat_names(e, tracked);
                    }
                }
                PatKind::Struct(__sp) => {
                    let StructPat { fields, .. } = __sp.as_ref();
                    for fp in fields {
                        remove_pat_names(&fp.pat, tracked);
                    }
                }
                PatKind::Ref { inner, .. } => remove_pat_names(inner, tracked),
                PatKind::Or(ps) => {
                    for p in ps {
                        remove_pat_names(p, tracked);
                    }
                }
                _ => {}
            }
        }

        fn lookup_callable_params(
            this: &mut BodyChecker<'_>,
            callee: &Expr,
        ) -> Option<Vec<TypeId>> {
            let ExprKind::Path { segs, args: __pa } = &callee.kind else {
                return None;
            };
            let parent_ty_args = __pa.parent_ty_args();
            let ty_args = __pa.ty_args();
            if segs.len() == 1
                && parent_ty_args.is_empty()
                && ty_args.is_empty()
                && let Some(cty) = this.quick_infer_expr_ty(callee)
            {
                let inner = this.sema.peel_fn_wrappers(cty);
                match this.sema.types.get(inner).clone() {
                    TypeKind::FnPtr(fp) => return Some(fp.params),
                    TypeKind::DynTrait(dt) => {
                        if let Some((ps, _)) = dt.fn_sig {
                            return Some(ps);
                        }
                    }
                    _ => {
                        if let Some(ci) = this.sema.closures.get(&inner) {
                            return Some(ci.params.clone());
                        }
                    }
                }
            }
            if parent_ty_args.is_empty()
                && ty_args.is_empty()
                && let Some(fid) = this.sema.resolve_fn_path(segs, this.mod_id, this.self_ty)
            {
                return Some(this.sema.fn_sigs[fid.0 as usize].params.clone());
            }
            // Generic function or associated function with explicit turbofish args
            // (e.g. `Self::handle_routed_lsp_command::<PerformRename>(lsp_store, envelope, cx, ...)`).
            if parent_ty_args.is_empty() && !ty_args.is_empty() {
                let tpl_info: Option<(usize, Option<TypeId>, Option<SubstEnv>, FnDecl)> = if segs
                    .len()
                    >= 2
                    && let Some(ty) = this.sema.resolve_type_path(
                        &segs[..segs.len() - 1],
                        this.mod_id,
                        this.self_ty,
                    ) {
                    let fname = segs.last().unwrap();
                    this.sema
                        .find_generic_impl_method(ty, fname)
                        .or_else(|| this.sema.find_trait_impl_method(ty, fname, None))
                        .map(|(_, sub, fdecl, _, fmod, _)| (fmod, Some(ty), Some(sub), fdecl))
                } else {
                    this.sema
                        .resolve_generic_fn_path(segs, this.mod_id)
                        .map(|gfid| {
                            let gfn = &this.sema.generic_fns[gfid.0 as usize];
                            (gfn.mod_id, None, None, gfn.decl.clone())
                        })
                };
                if let Some((fmod, fself, fimp_sub, fdecl)) = tpl_info {
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    let _ = this.bind_explicit_generic_args(
                        &fdecl.generics,
                        ty_args,
                        &mut inf_t,
                        &mut inf_c,
                        fmod,
                        callee.span,
                    );
                    if !inf_t.is_empty() || !inf_c.is_empty() {
                        let mut ps = Vec::new();
                        let mut ok = true;
                        for p in fdecl.params.iter() {
                            let FnParam::Typed { ty: pte, .. } = p else {
                                continue;
                            };
                            if let Some(pt) = this.try_resolve_under(
                                pte,
                                fmod,
                                fself,
                                fimp_sub.as_ref(),
                                &inf_t,
                                &inf_c,
                            ) {
                                ps.push(pt);
                            } else {
                                ps.push(TY_UNIT);
                                ok = false;
                            }
                        }
                        if ok || ps.iter().any(|&t| t != TY_UNIT) {
                            return Some(ps);
                        }
                    }
                }
            }
            None
        }

        #[allow(clippy::too_many_arguments)]
        fn unify_tracked_arg(
            this: &mut BodyChecker<'_>,
            arg: &Expr,
            expected_ty: TypeId,
            tracked: &[(String, TypeExpr, usize)],
            generics: &[GenericParam],
            tpl_self: Option<TypeId>,
            inf_types: &mut BTreeMap<String, TypeId>,
            inf_consts: &mut BTreeMap<String, (i128, TypeId)>,
        ) {
            match &arg.kind {
                ExprKind::Path { segs, args: __pa }
                    if segs.len() == 1
                        && __pa.parent_ty_args().is_empty()
                        && __pa.ty_args().is_empty() =>
                {
                    if let Some((_, vte, vmod)) =
                        tracked.iter().rev().find(|(n, _, _)| n == &segs[0])
                    {
                        this.sema.unify_type_expr(
                            vte,
                            expected_ty,
                            generics,
                            inf_types,
                            inf_consts,
                            *vmod,
                            tpl_self,
                        );
                    }
                }
                ExprKind::Unary {
                    op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                    expr: inner,
                } => {
                    if let TypeKind::Ref { inner: einner, .. } =
                        this.sema.types.get(expected_ty).clone()
                    {
                        unify_tracked_arg(
                            this, inner, einner, tracked, generics, tpl_self, inf_types, inf_consts,
                        );
                    }
                }
                ExprKind::StructLit(__sl) => {
                    let StructLitExpr { fields, .. } = __sl.as_ref();
                    if let TypeKind::Struct(st) = this.sema.types.get(expected_ty).clone() {
                        for (fname, fexpr) in fields {
                            if let Some(sf) = st.fields.iter().find(|sf| &sf.name == fname) {
                                unify_tracked_arg(
                                    this, fexpr, sf.ty, tracked, generics, tpl_self, inf_types,
                                    inf_consts,
                                );
                            }
                        }
                    }
                }
                ExprKind::Tuple(es) => {
                    if let TypeKind::Tuple(tt) = this.sema.types.get(expected_ty).clone()
                        && tt.elems.len() == es.len()
                    {
                        for (e, &et) in es.iter().zip(tt.elems.iter()) {
                            unify_tracked_arg(
                                this, e, et, tracked, generics, tpl_self, inf_types, inf_consts,
                            );
                        }
                    }
                }
                _ => {}
            }
        }

        fn infer_expr_ty_with_tracked(
            this: &mut BodyChecker<'_>,
            e: &Expr,
            tracked: &[(String, TypeExpr, usize)],
        ) -> Option<TypeId> {
            if let Some(t) = this.quick_infer_expr_ty(e) {
                return Some(t);
            }
            match &e.kind {
                ExprKind::Field {
                    base,
                    field: FieldName::Named(fname),
                } => {
                    let bty = infer_expr_ty_with_tracked(this, base, tracked)?;
                    let mut cur = bty;
                    for _ in 0..4 {
                        while let Some(d) = this.sema.types.deref_inner(cur) {
                            cur = d;
                        }
                        if let TypeKind::Struct(st) = this.sema.types.get(cur)
                            && let Some(sf) = st.fields.iter().find(|f| &f.name == fname)
                        {
                            return Some(sf.ty);
                        }
                        let deref_tid = this.sema.core_trait_id("ops", "Deref")?;
                        let next = this
                            .sema
                            .resolve_assoc_type(cur, Some(deref_tid), "Target")?;
                        if next == cur {
                            break;
                        }
                        cur = next;
                    }
                    None
                }
                ExprKind::MethodCall(__mc) => {
                    let MethodCallExpr {
                        receiver,
                        method,
                        ty_args,
                        args,
                        ..
                    } = __mc.as_ref();
                    if let ExprKind::Path { segs, args: __pa } = &receiver.kind
                        && segs.len() == 1
                        && __pa.parent_ty_args().is_empty()
                        && __pa.ty_args().is_empty()
                        && let Some((_, r_te, r_mod)) =
                            tracked.iter().rev().find(|(n, _, _)| n == &segs[0])
                    {
                        let r_inner = match &r_te.kind {
                            TypeExprKind::Ref { inner, .. } | TypeExprKind::Ptr { inner, .. } => {
                                inner.as_ref()
                            }
                            _ => r_te,
                        };
                        if let TypeExprKind::Path { segs: rsegs, .. } = &r_inner.kind
                            && let Some(raw_gid) =
                                this.sema.resolve_generic_type_path(rsegs, *r_mod)
                        {
                            let eff_gid = this.unwrap_generic_type_alias(raw_gid);
                            if let Some((_, imp, fdecl, _)) = this
                                .sema
                                .find_generic_impl_for_type_template(eff_gid, method)
                                && matches!(fdecl.params.first(), Some(FnParam::SelfParam { .. }))
                                && fdecl.params.len() == args.len() + 1
                                && let Some(ret_te) = &fdecl.ret
                            {
                                let mut inf_t = BTreeMap::new();
                                let mut inf_c = BTreeMap::new();
                                if !ty_args.is_empty() {
                                    let _ = this.bind_explicit_generic_args(
                                        &fdecl.generics,
                                        ty_args,
                                        &mut inf_t,
                                        &mut inf_c,
                                        imp.mod_id,
                                        e.span,
                                    );
                                }
                                if let Some(rt) = this.try_resolve_under(
                                    ret_te, imp.mod_id, None, None, &inf_t, &inf_c,
                                ) {
                                    return Some(rt);
                                }
                            }
                        }
                    }
                    None
                }
                _ => None,
            }
        }

        fn lookup_method_params_for_ty(
            this: &mut BodyChecker<'_>,
            recv_ty: TypeId,
            method: &str,
            arity: usize,
        ) -> Option<Vec<TypeId>> {
            let mut cur = recv_ty;
            while let Some(d) = this.sema.types.deref_inner(cur) {
                cur = d;
            }
            if let Some(fid) = this.sema.get_inherent_method(cur, method) {
                let sig = &this.sema.fn_sigs[fid.0 as usize];
                if sig.self_param.is_some() && sig.params.len() == arity + 1 {
                    return Some(sig.params[1..].to_vec());
                }
            }
            if let Some((_, imp_subst, fdecl, _, imp_mod, _)) =
                this.sema.find_generic_impl_method(cur, method)
            {
                let typed_ps: Vec<&TypeExpr> = fdecl
                    .params
                    .iter()
                    .filter_map(|p| match p {
                        FnParam::Typed { ty, .. } => Some(ty),
                        _ => None,
                    })
                    .collect();
                if typed_ps.len() == arity {
                    let mut out = Vec::with_capacity(arity);
                    let empty_t = BTreeMap::new();
                    let empty_c = BTreeMap::new();
                    for pte in typed_ps {
                        let pt = this.try_resolve_under(
                            pte,
                            imp_mod,
                            Some(cur),
                            Some(&imp_subst),
                            &empty_t,
                            &empty_c,
                        )?;
                        out.push(pt);
                    }
                    return Some(out);
                }
            }
            None
        }

        #[allow(clippy::too_many_arguments)]
        fn walk_expr(
            this: &mut BodyChecker<'_>,
            e: &Expr,
            tracked: &[(String, TypeExpr, usize)],
            generics: &[GenericParam],
            tpl_self: Option<TypeId>,
            inf_types: &mut BTreeMap<String, TypeId>,
            inf_consts: &mut BTreeMap<String, (i128, TypeId)>,
            depth: u32,
        ) {
            if depth > 12 || tracked.is_empty() {
                return;
            }
            match &e.kind {
                ExprKind::Call { callee, args } => {
                    if let Some(ptys) = lookup_callable_params(this, callee)
                        && ptys.len() == args.len()
                    {
                        for (a, &pt) in args.iter().zip(ptys.iter()) {
                            unify_tracked_arg(
                                this, a, pt, tracked, generics, tpl_self, inf_types, inf_consts,
                            );
                        }
                    }
                    walk_expr(
                        this,
                        callee,
                        tracked,
                        generics,
                        tpl_self,
                        inf_types,
                        inf_consts,
                        depth + 1,
                    );
                    for a in args {
                        walk_expr(
                            this,
                            a,
                            tracked,
                            generics,
                            tpl_self,
                            inf_types,
                            inf_consts,
                            depth + 1,
                        );
                    }
                }
                ExprKind::MethodCall(__mc) => {
                    let MethodCallExpr {
                        receiver,
                        method,
                        args,
                        ..
                    } = __mc.as_ref();
                    let mut handled_closure_args = vec![false; args.len()];
                    if let ExprKind::Path { segs, args: __pa } = &receiver.kind
                        && segs.len() == 1
                        && __pa.parent_ty_args().is_empty()
                        && __pa.ty_args().is_empty()
                        && let Some((_, r_te, r_mod)) =
                            tracked.iter().rev().find(|(n, _, _)| n == &segs[0])
                    {
                        let r_inner = match &r_te.kind {
                            TypeExprKind::Ref { inner, .. } | TypeExprKind::Ptr { inner, .. } => {
                                inner.as_ref()
                            }
                            _ => r_te,
                        };
                        if let TypeExprKind::Path {
                            segs: rsegs,
                            args: rargs,
                        } = &r_inner.kind
                            && let Some(raw_gid) =
                                this.sema.resolve_generic_type_path(rsegs, *r_mod)
                        {
                            let eff_gid = this.unwrap_generic_type_alias(raw_gid);
                            if let Some((_, imp, fdecl, _)) = this
                                .sema
                                .find_generic_impl_for_type_template(eff_gid, method)
                                && matches!(fdecl.params.first(), Some(FnParam::SelfParam { .. }))
                                && fdecl.params.len() == args.len() + 1
                            {
                                let mut imp_map = BTreeMap::new();
                                if let TypeExprKind::Path { args: targs, .. } =
                                    &imp.block.target.kind
                                {
                                    let t_types: Vec<&TypeExpr> = targs
                                        .iter()
                                        .filter_map(|ga| match ga {
                                            GenericArg::Type(t) => Some(t),
                                            _ => None,
                                        })
                                        .collect();
                                    let r_types: Vec<&TypeExpr> = rargs
                                        .iter()
                                        .filter_map(|ga| match ga {
                                            GenericArg::Type(t) => Some(t),
                                            _ => None,
                                        })
                                        .collect();
                                    for (tt, rt) in t_types.iter().zip(r_types.iter()) {
                                        if let TypeExprKind::Path { segs: ts, args: ta } = &tt.kind
                                            && ts.len() == 1
                                            && ta.is_empty()
                                        {
                                            imp_map.insert(ts[0].clone(), (*rt).clone());
                                        }
                                    }
                                }
                                for (ai, (arg_e, fp)) in
                                    args.iter().zip(fdecl.params.iter().skip(1)).enumerate()
                                {
                                    let (
                                        ExprKind::Closure {
                                            params: icp,
                                            body: icb,
                                            ..
                                        },
                                        FnParam::Typed { ty: mpte, .. },
                                    ) = (&arg_e.kind, fp)
                                    else {
                                        continue;
                                    };
                                    let m_unw = match &mpte.kind {
                                        TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                                        _ => mpte,
                                    };
                                    let mfb: Option<FnBound> = match &m_unw.kind {
                                        TypeExprKind::ImplFn(fb) => Some(fb.as_ref().clone()),
                                        TypeExprKind::Path { segs: ms, args: ma }
                                            if ms.len() == 1 && ma.is_empty() =>
                                        {
                                            fdecl
                                                .generics
                                                .iter()
                                                .chain(imp.block.generics.iter())
                                                .find_map(|g| match g {
                                                    GenericParam::Type(__tp)
                                                        if let TypeGenericParam {
                                                            name,
                                                            fn_bound: Some(fb),
                                                            ..
                                                        } = __tp.as_ref()
                                                            && name == &ms[0] =>
                                                    {
                                                        Some(fb.clone())
                                                    }
                                                    _ => None,
                                                })
                                        }
                                        _ => None,
                                    };
                                    if let Some(mfb) = mfb
                                        && mfb.params.len() == icp.len()
                                    {
                                        let mut inner_tracked = tracked.to_vec();
                                        for cp in icp {
                                            remove_pat_names(&cp.pat, &mut inner_tracked);
                                        }
                                        for (cp, mfp) in icp.iter().zip(mfb.params.iter()) {
                                            let sub_mfp = subst_te_params(mfp, &imp_map);
                                            bind_pat_template(
                                                this,
                                                &cp.pat,
                                                &sub_mfp,
                                                imp.mod_id,
                                                &mut inner_tracked,
                                            );
                                        }
                                        handled_closure_args[ai] = true;
                                        walk_expr(
                                            this,
                                            icb,
                                            &inner_tracked,
                                            generics,
                                            tpl_self,
                                            inf_types,
                                            inf_consts,
                                            depth + 1,
                                        );
                                    }
                                }
                            }
                        }
                    }
                    if !handled_closure_args.iter().all(|&h| h)
                        && !args.is_empty()
                        && let Some(recv_ty) = infer_expr_ty_with_tracked(this, receiver, tracked)
                        && let Some(ptys) =
                            lookup_method_params_for_ty(this, recv_ty, method, args.len())
                    {
                        for (ai, (a, &pt)) in args.iter().zip(ptys.iter()).enumerate() {
                            if !handled_closure_args[ai] {
                                unify_tracked_arg(
                                    this, a, pt, tracked, generics, tpl_self, inf_types, inf_consts,
                                );
                            }
                        }
                    }
                    walk_expr(
                        this,
                        receiver,
                        tracked,
                        generics,
                        tpl_self,
                        inf_types,
                        inf_consts,
                        depth + 1,
                    );
                    for (ai, a) in args.iter().enumerate() {
                        if !handled_closure_args[ai] {
                            walk_expr(
                                this,
                                a,
                                tracked,
                                generics,
                                tpl_self,
                                inf_types,
                                inf_consts,
                                depth + 1,
                            );
                        }
                    }
                }
                ExprKind::Block { block, .. } => {
                    let mut cur = tracked.to_vec();
                    for st in &block.stmts {
                        match &st.kind {
                            StmtKind::Let(__ls) => {
                                let LetStmt { pat, init, .. } = __ls.as_ref();
                                if let Some(ie) = init {
                                    walk_expr(
                                        this,
                                        ie,
                                        &cur,
                                        generics,
                                        tpl_self,
                                        inf_types,
                                        inf_consts,
                                        depth + 1,
                                    );
                                }
                                remove_pat_names(pat, &mut cur);
                                if let Some(Expr {
                                    kind: ExprKind::MethodCall(__mc),
                                    ..
                                }) = init
                                    && let MethodCallExpr {
                                        receiver,
                                        method,
                                        args,
                                        ..
                                    } = __mc.as_ref()
                                    && let ExprKind::Path { segs, args: __pa } = &receiver.kind
                                    && segs.len() == 1
                                    && __pa.parent_ty_args().is_empty()
                                    && __pa.ty_args().is_empty()
                                    && let Some((_, r_te, r_mod)) =
                                        cur.iter().rev().find(|(n, _, _)| n == &segs[0]).cloned()
                                {
                                    let r_inner = match &r_te.kind {
                                        TypeExprKind::Ref { inner, .. }
                                        | TypeExprKind::Ptr { inner, .. } => inner.as_ref(),
                                        _ => &r_te,
                                    };
                                    if let TypeExprKind::Path {
                                        segs: rsegs,
                                        args: rargs,
                                    } = &r_inner.kind
                                        && let Some(raw_gid) =
                                            this.sema.resolve_generic_type_path(rsegs, r_mod)
                                    {
                                        let eff_gid = this.unwrap_generic_type_alias(raw_gid);
                                        if let Some((_, imp, fdecl, _)) = this
                                            .sema
                                            .find_generic_impl_for_type_template(eff_gid, method)
                                            && matches!(
                                                fdecl.params.first(),
                                                Some(FnParam::SelfParam { .. })
                                            )
                                            && fdecl.params.len() == args.len() + 1
                                            && let Some(ret_te) = &fdecl.ret
                                        {
                                            let mut imp_map = BTreeMap::new();
                                            imp_map.insert(String::from("Self"), r_inner.clone());
                                            if let TypeExprKind::Path { args: targs, .. } =
                                                &imp.block.target.kind
                                            {
                                                let t_types: Vec<&TypeExpr> = targs
                                                    .iter()
                                                    .filter_map(|ga| match ga {
                                                        GenericArg::Type(t) => Some(t),
                                                        _ => None,
                                                    })
                                                    .collect();
                                                let r_types: Vec<&TypeExpr> = rargs
                                                    .iter()
                                                    .filter_map(|ga| match ga {
                                                        GenericArg::Type(t) => Some(t),
                                                        _ => None,
                                                    })
                                                    .collect();
                                                for (tt, rt) in t_types.iter().zip(r_types.iter()) {
                                                    if let TypeExprKind::Path { segs: ts, args: ta } =
                                                        &tt.kind
                                                        && ts.len() == 1
                                                        && ta.is_empty()
                                                    {
                                                        imp_map
                                                            .insert(ts[0].clone(), (*rt).clone());
                                                    }
                                                }
                                            }
                                            let sub_ret = subst_te_params(ret_te, &imp_map);
                                            bind_pat_template(
                                                this, pat, &sub_ret, imp.mod_id, &mut cur,
                                            );
                                        }
                                    }
                                }
                            }
                            StmtKind::Expr { expr, .. } => {
                                walk_expr(
                                    this,
                                    expr,
                                    &cur,
                                    generics,
                                    tpl_self,
                                    inf_types,
                                    inf_consts,
                                    depth + 1,
                                );
                            }
                        }
                    }
                    if let Some(t) = block.tail.as_deref() {
                        walk_expr(
                            this,
                            t,
                            &cur,
                            generics,
                            tpl_self,
                            inf_types,
                            inf_consts,
                            depth + 1,
                        );
                    }
                }
                ExprKind::Closure { params, body, .. } => {
                    let mut inner_tracked = tracked.to_vec();
                    for cp in params {
                        remove_pat_names(&cp.pat, &mut inner_tracked);
                    }
                    walk_expr(
                        this,
                        body,
                        &inner_tracked,
                        generics,
                        tpl_self,
                        inf_types,
                        inf_consts,
                        depth + 1,
                    );
                }
                ExprKind::Try(inner)
                | ExprKind::Unary { expr: inner, .. }
                | ExprKind::Cast { expr: inner, .. }
                | ExprKind::Field { base: inner, .. }
                | ExprKind::Return { value: Some(inner) } => {
                    walk_expr(
                        this,
                        inner,
                        tracked,
                        generics,
                        tpl_self,
                        inf_types,
                        inf_consts,
                        depth + 1,
                    );
                }
                ExprKind::Binary { lhs, rhs, .. } | ExprKind::Assign { lhs, rhs } => {
                    walk_expr(
                        this,
                        lhs,
                        tracked,
                        generics,
                        tpl_self,
                        inf_types,
                        inf_consts,
                        depth + 1,
                    );
                    walk_expr(
                        this,
                        rhs,
                        tracked,
                        generics,
                        tpl_self,
                        inf_types,
                        inf_consts,
                        depth + 1,
                    );
                }
                ExprKind::Tuple(es) | ExprKind::Array(es) => {
                    for el in es {
                        walk_expr(
                            this,
                            el,
                            tracked,
                            generics,
                            tpl_self,
                            inf_types,
                            inf_consts,
                            depth + 1,
                        );
                    }
                }
                ExprKind::StructLit(__sl) => {
                    let StructLitExpr { fields, base, .. } = __sl.as_ref();
                    for (_, fe) in fields {
                        walk_expr(
                            this,
                            fe,
                            tracked,
                            generics,
                            tpl_self,
                            inf_types,
                            inf_consts,
                            depth + 1,
                        );
                    }
                    if let Some(re) = base.as_deref() {
                        walk_expr(
                            this,
                            re,
                            tracked,
                            generics,
                            tpl_self,
                            inf_types,
                            inf_consts,
                            depth + 1,
                        );
                    }
                }
                ExprKind::If {
                    cond,
                    then_blk,
                    else_expr,
                } => {
                    walk_expr(
                        this,
                        cond,
                        tracked,
                        generics,
                        tpl_self,
                        inf_types,
                        inf_consts,
                        depth + 1,
                    );
                    for st in &then_blk.stmts {
                        if let StmtKind::Expr { expr, .. } = &st.kind {
                            walk_expr(
                                this,
                                expr,
                                tracked,
                                generics,
                                tpl_self,
                                inf_types,
                                inf_consts,
                                depth + 1,
                            );
                        }
                    }
                    if let Some(t) = then_blk.tail.as_deref() {
                        walk_expr(
                            this,
                            t,
                            tracked,
                            generics,
                            tpl_self,
                            inf_types,
                            inf_consts,
                            depth + 1,
                        );
                    }
                    if let Some(ee) = else_expr.as_deref() {
                        walk_expr(
                            this,
                            ee,
                            tracked,
                            generics,
                            tpl_self,
                            inf_types,
                            inf_consts,
                            depth + 1,
                        );
                    }
                }
                ExprKind::Match { scrutinee, arms } => {
                    walk_expr(
                        this,
                        scrutinee,
                        tracked,
                        generics,
                        tpl_self,
                        inf_types,
                        inf_consts,
                        depth + 1,
                    );
                    for arm in arms {
                        let mut arm_tracked = tracked.to_vec();
                        remove_pat_names(&arm.pat, &mut arm_tracked);
                        walk_expr(
                            this,
                            &arm.body,
                            &arm_tracked,
                            generics,
                            tpl_self,
                            inf_types,
                            inf_consts,
                            depth + 1,
                        );
                    }
                }
                _ => {}
            }
        }

        let mut tracked: Vec<(String, TypeExpr, usize)> = Vec::new();
        for (cp, fbp) in cparams.iter().zip(fb.params.iter()) {
            bind_pat_template(self, &cp.pat, fbp, tpl_mod, &mut tracked);
        }
        walk_expr(
            self, cbody, &tracked, generics, tpl_self, inf_types, inf_consts, 0,
        );
    }
}
