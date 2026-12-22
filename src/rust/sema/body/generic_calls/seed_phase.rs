//! Seeding phase for generic function and method calls (explicit args, expected/RPIT/try hints).

use super::*;

impl<'a> BodyChecker<'a> {
    pub(super) fn seed_generic_call_bindings(
        &mut self,
        ctx: &GenericCallCtx<'_>,
        key: &MonoFnKey,
    ) -> Result<GenericCallState, RustError> {
        let GenericCallCtx {
            tpl_mod,
            self_ty,
            impl_subst,
            eff_impl_subst,
            decl,
            explicit_ty_args,
            args,
            expected,
            span,
            param_tes,
            ..
        } = *ctx;
        fn extract_ret_fn_bound(te: &TypeExpr) -> Option<&FnBound> {
            match &te.kind {
                TypeExprKind::ImplFn(fb) => Some(fb.as_ref()),
                TypeExprKind::DynTrait(__dt)
                    if let DynTraitTypeExpr {
                        fn_bound: Some(fb), ..
                    } = __dt.as_ref() =>
                {
                    Some(fb)
                }
                TypeExprKind::Ref { inner, .. } => extract_ret_fn_bound(inner),
                TypeExprKind::Path { segs, args }
                    if matches!(
                        segs.last().map(String::as_str),
                        Some("Box" | "Rc" | "Arc" | "Pin" | "Result" | "Option")
                    ) && let Some(GenericArg::Type(inner)) = args.first() =>
                {
                    extract_ret_fn_bound(inner)
                }
                _ => None,
            }
        }
        let ret_fn_bound = decl.ret.as_ref().and_then(extract_ret_fn_bound);
        let incoming_closure_sig = if ret_fn_bound.is_some() {
            self.expected_closure_sig.take()
        } else {
            None
        };
        let incoming_rpit_assoc = if matches!(
            decl.ret.as_ref().map(|r| &r.kind),
            Some(TypeExprKind::ImplTrait(__it)) if { let ImplTraitTypeExpr { assoc_bounds, .. } = __it.as_ref(); !assoc_bounds.is_empty() })
        {
            self.expected_rpit_assoc.take()
        } else {
            None
        };
        let mut inf_types = BTreeMap::new();
        let mut inf_consts = BTreeMap::new();
        self.bind_explicit_generic_args(
            &decl.generics,
            explicit_ty_args,
            &mut inf_types,
            &mut inf_consts,
            tpl_mod,
            span,
        )?;
        if let Some((ref itrait, ref iassoc, ity)) = incoming_rpit_assoc
            && let Some(TypeExpr {
                kind: TypeExprKind::ImplTrait(__it),
                ..
            }) = &decl.ret
            && let ImplTraitTypeExpr { assoc_bounds, .. } = __it.as_ref()
        {
            if let Some(isub) = impl_subst {
                self.sema.push_subst(isub.clone());
            }
            for (abp, aname, ate) in assoc_bounds {
                if abp.last().map(String::as_str) == Some(itrait.as_str()) && aname == iassoc {
                    self.sema.unify_type_expr(
                        ate,
                        ity,
                        &decl.generics,
                        &mut inf_types,
                        &mut inf_consts,
                        tpl_mod,
                        self_ty,
                    );
                }
            }
            if impl_subst.is_some() {
                self.sema.pop_subst();
            }
        }
        if let Some((ref ics_params, ics_ret)) = incoming_closure_sig
            && let Some(fb) = ret_fn_bound
        {
            if let Some(isub) = impl_subst {
                self.sema.push_subst(isub.clone());
            }
            for (pte, &pt) in fb.params.iter().zip(ics_params.iter()) {
                self.sema.unify_type_expr(
                    pte,
                    pt,
                    &decl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    tpl_mod,
                    self_ty,
                );
            }
            if let (Some(rte), Some(rt)) = (fb.ret.as_deref(), ics_ret) {
                let (umod, exp_rt) = self.expand_type_alias_for_unify(tpl_mod, rte.clone());
                self.sema.unify_type_expr(
                    &exp_rt,
                    rt,
                    &decl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    tpl_mod,
                    self_ty,
                );
                if umod != tpl_mod {
                    self.sema.unify_type_expr(
                        &exp_rt,
                        rt,
                        &decl.generics,
                        &mut inf_types,
                        &mut inf_consts,
                        umod,
                        self_ty,
                    );
                }
            }
            if impl_subst.is_some() {
                self.sema.pop_subst();
            }
        }
        // Infer `B` in `iter.collect::<Vec<_>>()` / `iter.try_collect::<IndexVec<_, _>>()` /
        // `iter.partition::<Vec<_>, _>(...)` and `T` in `iter.cloned()` / `iter.copied()`
        // from `<Self as Iterator>::Item`.
        if let Some(st) = self_ty
            && ((args.is_empty()
                && matches!(
                    decl.name.as_str(),
                    "collect" | "try_collect" | "cloned" | "copied"
                ))
                || (args.len() == 1 && decl.name == "partition"))
            && let Some(item_ty) = self
                .sema
                .core_trait_id("iter", "Iterator")
                .and_then(|iter_tid| self.sema.resolve_assoc_type(st, Some(iter_tid), "Item"))
                .or_else(|| {
                    if decl.name == "collect"
                        && let Some((gid, margs)) = self.sema.mono_type_origin.get(&st)
                        && self.sema.generic_types[gid.0 as usize].name == "UnordItems"
                        && let Some(MonoArg::Type(t)) = margs.first()
                    {
                        Some(*t)
                    } else {
                        None
                    }
                })
        {
            if decl.name == "try_collect"
                && let Some(GenericParam::Type(__tp)) = decl.generics.first()
                && let TypeGenericParam {
                    name: collect_gp, ..
                } = __tp.as_ref()
                && !inf_types.contains_key(collect_gp)
            {
                let try_out_ty = self
                    .sema
                    .core_trait_id("ops", "Try")
                    .and_then(|try_tid| {
                        self.sema
                            .resolve_assoc_type(item_ty, Some(try_tid), "Output")
                    })
                    .unwrap_or(item_ty);
                let exp_ok = expected
                    .and_then(|e| {
                        self.sema.core_trait_id("ops", "Try").and_then(|try_tid| {
                            self.sema.resolve_assoc_type(e, Some(try_tid), "Output")
                        })
                    })
                    .or(self.try_ok_hint);
                if let Some(GenericArg::Type(TypeExpr {
                    kind: TypeExprKind::Path { segs, args: pargs },
                    ..
                })) = explicit_ty_args.first()
                    && (pargs.len() == 1 || pargs.len() == 2)
                    && pargs
                        .iter()
                        .any(|a| matches!(a, GenericArg::Type(te) if type_expr_has_infer(te)))
                    && let Some(gid) = self.sema.resolve_generic_type_path(segs, self.mod_id)
                {
                    let unwrapped_gid = self.unwrap_generic_type_alias(gid);
                    if let Some(eo) = exp_ok
                        && self.sema.mono_type_origin.get(&eo).is_some_and(|&(eg, _)| {
                            self.unwrap_generic_type_alias(eg) == unwrapped_gid
                        })
                    {
                        inf_types.insert(collect_gp.clone(), eo);
                    } else if pargs.len() == 1 {
                        let inner_arg = if let Some(GenericArg::Type(TypeExpr {
                            kind: TypeExprKind::Slice(inner),
                            ..
                        })) = pargs.first()
                            && matches!(inner.kind, TypeExprKind::Infer)
                        {
                            self.sema.types.intern_slice(try_out_ty)
                        } else if let Some(GenericArg::Type(TypeExpr {
                            kind: TypeExprKind::Array(elem, len),
                            ..
                        })) = pargs.first()
                            && matches!(elem.kind, TypeExprKind::Infer)
                            && let Ok((cv, _)) = self.sema.eval_const_expr(
                                len,
                                Some(TY_USIZE),
                                self.mod_id,
                                self.self_ty,
                            )
                            && let Some(n) = cv.as_i128()
                            && n >= 0
                        {
                            self.sema.types.intern_array(try_out_ty, n as u64)
                        } else if matches!(
                            self.sema.generic_types[unwrapped_gid.0 as usize]
                                .name
                                .as_str(),
                            "Box" | "Rc" | "Arc"
                        ) && matches!(
                            pargs.first(),
                            Some(GenericArg::Type(TypeExpr {
                                kind: TypeExprKind::Infer,
                                ..
                            }))
                        ) {
                            self.sema.types.intern_slice(try_out_ty)
                        } else {
                            try_out_ty
                        };
                        let mut margs = vec![MonoArg::Type(inner_arg)];
                        let g_params = self.sema.generic_types[gid.0 as usize].generics.clone();
                        let g_mod = self.sema.generic_types[gid.0 as usize].mod_id;
                        for gp in g_params.iter().skip(1) {
                            if let GenericParam::Type(__tp) = gp
                                && let TypeGenericParam {
                                    default: Some(d), ..
                                } = __tp.as_ref()
                                && let Ok(dt) = self.sema.resolve_type(d, g_mod, None)
                            {
                                margs.push(MonoArg::Type(dt));
                            }
                        }
                        if let Ok(cty) = self.sema.instantiate_generic_type_mono(gid, margs, span) {
                            inf_types.insert(collect_gp.clone(), cty);
                        }
                    } else if pargs.len() == 2
                        && let TypeKind::Tuple(tt) = self.sema.types.get(try_out_ty).clone()
                        && tt.elems.len() == 2
                    {
                        let mut pair = Vec::with_capacity(2);
                        let mut ok = true;
                        for (pa, &et) in pargs.iter().zip(tt.elems.iter()) {
                            match pa {
                                GenericArg::Type(te) if type_expr_has_infer(te) => {
                                    pair.push(MonoArg::Type(et));
                                }
                                GenericArg::Type(te) => {
                                    if let Ok(rt) =
                                        self.sema.resolve_type(te, self.mod_id, self.self_ty)
                                    {
                                        pair.push(MonoArg::Type(rt));
                                    } else {
                                        ok = false;
                                        break;
                                    }
                                }
                                _ => {
                                    ok = false;
                                    break;
                                }
                            }
                        }
                        if ok {
                            let g_params = self.sema.generic_types[gid.0 as usize].generics.clone();
                            let g_mod = self.sema.generic_types[gid.0 as usize].mod_id;
                            for gp in g_params.iter().skip(2) {
                                if let GenericParam::Type(__tp) = gp
                                    && let TypeGenericParam {
                                        default: Some(d), ..
                                    } = __tp.as_ref()
                                    && let Ok(dt) = self.sema.resolve_type(d, g_mod, None)
                                {
                                    pair.push(MonoArg::Type(dt));
                                }
                            }
                            if let Ok(cty) =
                                self.sema.instantiate_generic_type_mono(gid, pair, span)
                            {
                                inf_types.insert(collect_gp.clone(), cty);
                            }
                        }
                    } else if pargs.len() == 2
                        && let (GenericArg::Type(t0), GenericArg::Type(t1)) = (&pargs[0], &pargs[1])
                        && !type_expr_has_infer(t0)
                        && matches!(t1.kind, TypeExprKind::Infer)
                        && let Ok(rt0) = self.sema.resolve_type(t0, self.mod_id, self.self_ty)
                    {
                        let mut margs = vec![MonoArg::Type(rt0), MonoArg::Type(try_out_ty)];
                        let g_params = self.sema.generic_types[gid.0 as usize].generics.clone();
                        let g_mod = self.sema.generic_types[gid.0 as usize].mod_id;
                        for gp in g_params.iter().skip(2) {
                            if let GenericParam::Type(__tp) = gp
                                && let TypeGenericParam {
                                    default: Some(d), ..
                                } = __tp.as_ref()
                                && let Ok(dt) = self.sema.resolve_type(d, g_mod, None)
                            {
                                margs.push(MonoArg::Type(dt));
                            }
                        }
                        if let Ok(cty) = self.sema.instantiate_generic_type_mono(gid, margs, span) {
                            inf_types.insert(collect_gp.clone(), cty);
                        }
                    }
                } else if explicit_ty_args.is_empty()
                    && let Some(eo) = exp_ok
                {
                    inf_types.insert(collect_gp.clone(), eo);
                } else if explicit_ty_args.is_empty()
                    && let Some((ep_mod, ep_te, _)) = self.expected_partial_ty.clone()
                    && let TypeExprKind::Path { segs, args: pargs } = &ep_te.kind
                    && pargs.len() == 1
                    && matches!(pargs[0], GenericArg::Type(ref t) if type_expr_has_infer(t))
                    && let Some(gid) = self.sema.resolve_generic_type_path(segs, ep_mod)
                {
                    let inner_arg = if let GenericArg::Type(TypeExpr {
                        kind: TypeExprKind::Slice(inner),
                        ..
                    }) = &pargs[0]
                        && matches!(inner.kind, TypeExprKind::Infer)
                    {
                        self.sema.types.intern_slice(try_out_ty)
                    } else {
                        try_out_ty
                    };
                    let mut margs = vec![MonoArg::Type(inner_arg)];
                    let g_params = self.sema.generic_types[gid.0 as usize].generics.clone();
                    let g_mod = self.sema.generic_types[gid.0 as usize].mod_id;
                    for gp in g_params.iter().skip(1) {
                        if let GenericParam::Type(__tp) = gp
                            && let TypeGenericParam {
                                default: Some(d), ..
                            } = __tp.as_ref()
                            && let Ok(dt) = self.sema.resolve_type(d, g_mod, None)
                        {
                            margs.push(MonoArg::Type(dt));
                        }
                    }
                    if let Ok(cty) = self.sema.instantiate_generic_type_mono(gid, margs, span) {
                        inf_types.insert(collect_gp.clone(), cty);
                    }
                }
                if inf_types.contains_key(collect_gp) {
                    let mut all_wt = decl.where_trait_bounds.clone();
                    for gp in &decl.generics {
                        if let GenericParam::Type(__tp) = gp
                            && let TypeGenericParam {
                                name,
                                trait_bound_args,
                                ..
                            } = __tp.as_ref()
                        {
                            for (bp, ba) in trait_bound_args {
                                all_wt.push((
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
                    if !decl.where_assoc_bounds.is_empty() || !all_wt.is_empty() {
                        self.propagate_where_bounds(
                            &decl.where_assoc_bounds,
                            &all_wt,
                            &decl.generics,
                            tpl_mod,
                            self_ty,
                            impl_subst,
                            &mut inf_types,
                            &mut inf_consts,
                            true,
                        );
                    }
                }
            } else if matches!(decl.name.as_str(), "collect" | "partition")
                && let Some(GenericParam::Type(__tp)) = decl.generics.first()
                && let TypeGenericParam {
                    name: collect_gp, ..
                } = __tp.as_ref()
                && !inf_types.contains_key(collect_gp)
            {
                if let Some(GenericArg::Type(TypeExpr {
                    kind: TypeExprKind::Path { segs, args: pargs },
                    ..
                })) = explicit_ty_args.first()
                    && (pargs.len() == 1 || pargs.len() == 2)
                    && pargs
                        .iter()
                        .any(|a| matches!(a, GenericArg::Type(te) if type_expr_has_infer(te)))
                    && let Some(gid) = self.sema.resolve_generic_type_path(segs, self.mod_id)
                {
                    let unwrapped_gid = self.unwrap_generic_type_alias(gid);
                    let skip_exp_for_alias_pair = gid != unwrapped_gid
                        && pargs.len() == 2
                        && matches!(self.sema.types.get(item_ty), TypeKind::Tuple(tt) if tt.elems.len() == 2);
                    if !skip_exp_for_alias_pair
                        && let Some(exp_ty) = expected
                        && self
                            .sema
                            .mono_type_origin
                            .get(&exp_ty)
                            .is_some_and(|&(eg, _)| {
                                self.unwrap_generic_type_alias(eg) == unwrapped_gid
                            })
                    {
                        inf_types.insert(collect_gp.clone(), exp_ty);
                    } else {
                        let is_res_or_opt = Some(unwrapped_gid) == self.sema.core_result_gid()
                            || Some(unwrapped_gid) == self.sema.core_option_gid();
                        let is_try_wrapper = is_res_or_opt
                            || self
                                .sema
                                .core_trait_id("ops", "Try")
                                .is_some_and(|try_tid| {
                                    self.sema
                                        .resolve_assoc_type(item_ty, Some(try_tid), "Output")
                                        .is_some()
                                });
                        let exp_matches_item_err = expected.is_some_and(|exp_ty| {
                            if let Some((igid, imargs)) = self.sema.mono_type_origin.get(&item_ty)
                                && Some(self.unwrap_generic_type_alias(*igid))
                                    == self.sema.core_result_gid()
                                && let Some(MonoArg::Type(item_err)) = imargs.get(1)
                                && let Some((egid, emargs)) =
                                    self.sema.mono_type_origin.get(&exp_ty)
                                && Some(self.unwrap_generic_type_alias(*egid))
                                    == self.sema.core_result_gid()
                                && let Some(MonoArg::Type(exp_err)) = emargs.get(1)
                            {
                                item_err == exp_err
                            } else {
                                true
                            }
                        });
                        if !(is_res_or_opt && exp_matches_item_err) {
                            let mut margs: Option<Vec<MonoArg>> = None;
                            if pargs.len() == 1 {
                                let inner_arg = if let Some(GenericArg::Type(TypeExpr {
                                    kind: TypeExprKind::Slice(inner),
                                    ..
                                })) = pargs.first()
                                    && matches!(inner.kind, TypeExprKind::Infer)
                                {
                                    self.sema.types.intern_slice(item_ty)
                                } else if let Some(GenericArg::Type(TypeExpr {
                                    kind: TypeExprKind::Array(elem, len),
                                    ..
                                })) = pargs.first()
                                    && matches!(elem.kind, TypeExprKind::Infer)
                                    && let Ok((cv, _)) = self.sema.eval_const_expr(
                                        len,
                                        Some(TY_USIZE),
                                        self.mod_id,
                                        self.self_ty,
                                    )
                                    && let Some(n) = cv.as_i128()
                                    && n >= 0
                                {
                                    self.sema.types.intern_array(item_ty, n as u64)
                                } else if matches!(
                                    self.sema.generic_types[unwrapped_gid.0 as usize]
                                        .name
                                        .as_str(),
                                    "Box" | "Rc" | "Arc"
                                ) && matches!(
                                    pargs.first(),
                                    Some(GenericArg::Type(TypeExpr {
                                        kind: TypeExprKind::Infer,
                                        ..
                                    }))
                                ) {
                                    self.sema.types.intern_slice(item_ty)
                                } else if is_try_wrapper
                                    && let Some((igid, imargs)) =
                                        self.sema.mono_type_origin.get(&item_ty).cloned()
                                    && igid == unwrapped_gid
                                    && let Some(MonoArg::Type(ok_t)) = imargs.first()
                                {
                                    let nested = match pargs.first() {
                                    Some(GenericArg::Type(TypeExpr {
                                        kind: TypeExprKind::Infer,
                                        ..
                                    })) => self.try_ok_hint.or_else(|| {
                                        let (ep_mod, ep_te, _) =
                                            self.expected_partial_ty.clone()?;
                                        let TypeExprKind::Path {
                                            segs: esegs,
                                            args: eargs,
                                        } = &ep_te.kind
                                        else {
                                            return None;
                                        };
                                        let egid = self
                                            .sema
                                            .resolve_generic_type_path(esegs, ep_mod)?;
                                        if eargs.len() == 1 {
                                            let elem_arg = if let GenericArg::Type(TypeExpr {
                                                kind: TypeExprKind::Slice(si),
                                                ..
                                            }) = &eargs[0]
                                                && matches!(si.kind, TypeExprKind::Infer)
                                            {
                                                self.sema.types.intern_slice(*ok_t)
                                            } else {
                                                *ok_t
                                            };
                                            self.sema
                                                .instantiate_generic_type_mono(
                                                    egid,
                                                    vec![MonoArg::Type(elem_arg)],
                                                    span,
                                                )
                                                .ok()
                                        } else if eargs.len() == 2
                                            && let TypeKind::Tuple(tt) =
                                                self.sema.types.get(*ok_t).clone()
                                            && tt.elems.len() == 2
                                        {
                                            let mut margs = Vec::with_capacity(3);
                                            for (ei, ga) in eargs.iter().enumerate() {
                                                match ga {
                                                    GenericArg::Type(TypeExpr {
                                                        kind: TypeExprKind::Infer,
                                                        ..
                                                    }) => margs.push(MonoArg::Type(tt.elems[ei])),
                                                    GenericArg::Type(ate)
                                                        if !type_expr_has_infer(ate) =>
                                                    {
                                                        let rt = self
                                                            .sema
                                                            .resolve_type(ate, ep_mod, self.self_ty)
                                                            .ok()?;
                                                        margs.push(MonoArg::Type(rt));
                                                    }
                                                    _ => return None,
                                                }
                                            }
                                            let tpl_gens = self.sema.generic_types[egid.0 as usize]
                                                .generics
                                                .clone();
                                            let tpl_m = self.sema.generic_types[egid.0 as usize].mod_id;
                                            for gp in tpl_gens.iter().skip(margs.len()) {
                                                if let GenericParam::Type(__tp) = gp && let TypeGenericParam {
                                                    default: Some(def_te),
                                                    ..
                                                } = __tp.as_ref()
                                                    && let Ok(dt) =
                                                        self.sema.resolve_type(def_te, tpl_m, None)
                                                {
                                                    margs.push(MonoArg::Type(dt));
                                                }
                                            }
                                            self.sema
                                                .instantiate_generic_type_mono(egid, margs, span)
                                                .ok()
                                        } else {
                                            None
                                        }
                                    }),
                                    Some(GenericArg::Type(TypeExpr {
                                        kind:
                                            TypeExprKind::Path {
                                                segs: csegs,
                                                args: cargs,
                                            },
                                        ..
                                    })) if (cargs.len() == 1 || cargs.len() == 2)
                                        && cargs.iter().any(|a| {
                                            matches!(a, GenericArg::Type(te) if type_expr_has_infer(te))
                                        })
                                        && let Some(cgid) = self
                                            .sema
                                            .resolve_generic_type_path(csegs, self.mod_id) =>
                                    {
                                        if cargs.len() == 1 {
                                            let elem_arg = if let GenericArg::Type(TypeExpr {
                                                kind: TypeExprKind::Slice(si),
                                                ..
                                            }) = &cargs[0]
                                                && matches!(si.kind, TypeExprKind::Infer)
                                            {
                                                self.sema.types.intern_slice(*ok_t)
                                            } else {
                                                *ok_t
                                            };
                                            self.sema
                                                .instantiate_generic_type_mono(
                                                    cgid,
                                                    vec![MonoArg::Type(elem_arg)],
                                                    span,
                                                )
                                                .ok()
                                        } else if let TypeKind::Tuple(tt) =
                                            self.sema.types.get(*ok_t).clone()
                                            && tt.elems.len() == 2
                                        {
                                            let mut pair = Vec::with_capacity(2);
                                            let mut pair_ok = true;
                                            for (ca, &et) in cargs.iter().zip(tt.elems.iter()) {
                                                match ca {
                                                    GenericArg::Type(TypeExpr {
                                                        kind: TypeExprKind::Infer,
                                                        ..
                                                    }) => pair.push(MonoArg::Type(et)),
                                                    GenericArg::Type(te)
                                                        if !type_expr_has_infer(te) =>
                                                    {
                                                        if let Ok(t) = self.sema.resolve_type(
                                                            te,
                                                            self.mod_id,
                                                            self.self_ty,
                                                        ) {
                                                            pair.push(MonoArg::Type(t));
                                                        } else {
                                                            pair_ok = false;
                                                            break;
                                                        }
                                                    }
                                                    _ => {
                                                        pair_ok = false;
                                                        break;
                                                    }
                                                }
                                            }
                                            if pair_ok {
                                                self.sema
                                                    .instantiate_generic_type_mono(cgid, pair, span)
                                                    .ok()
                                            } else {
                                                None
                                            }
                                        } else if cargs.len() == 2
                                            && let (
                                                GenericArg::Type(c0),
                                                GenericArg::Type(TypeExpr {
                                                    kind: TypeExprKind::Infer,
                                                    ..
                                                }),
                                            ) = (&cargs[0], &cargs[1])
                                            && !type_expr_has_infer(c0)
                                            && let Ok(rt0) = self.sema.resolve_type(
                                                c0,
                                                self.mod_id,
                                                self.self_ty,
                                            )
                                        {
                                            self.sema
                                                .instantiate_generic_type_mono(
                                                    cgid,
                                                    vec![MonoArg::Type(rt0), MonoArg::Type(*ok_t)],
                                                    span,
                                                )
                                                .ok()
                                        } else {
                                            None
                                        }
                                    }
                                    _ => None,
                                };
                                    if let Some(nt) = nested {
                                        nt
                                    } else if let Some(vgid) = self.sema.core_vec_gid()
                                        && let Ok(vt) = self.sema.instantiate_generic_type_mono(
                                            vgid,
                                            vec![MonoArg::Type(*ok_t)],
                                            span,
                                        )
                                    {
                                        vt
                                    } else {
                                        item_ty
                                    }
                                } else if let TypeKind::Tuple(tt) =
                                    self.sema.types.get(item_ty).clone()
                                    && tt.elems.len() == 2
                                    && let Some(map_slot_ty) = {
                                        let mut cur_gid = gid;
                                        let mut cur_gp = self.sema.generic_types[gid.0 as usize]
                                            .generics
                                            .first()
                                            .and_then(|gp| match gp {
                                                GenericParam::Type(__tp) => {
                                                    let TypeGenericParam { name, .. } =
                                                        __tp.as_ref();
                                                    Some(name.clone())
                                                }
                                                _ => None,
                                            });
                                        let mut resolved_slot = None;
                                        for _ in 0..4 {
                                            let Some(ref gp_name) = cur_gp else {
                                                break;
                                            };
                                            let tpl =
                                                self.sema.generic_types[cur_gid.0 as usize].clone();
                                            let GenericTypeKind::Alias(alias_te) = &tpl.kind else {
                                                break;
                                            };
                                            let TypeExprKind::Path {
                                                segs: asegs,
                                                args: aargs,
                                            } = &alias_te.kind
                                            else {
                                                break;
                                            };
                                            if matches!(
                                                asegs.last().map(String::as_str),
                                                Some(
                                                    "HashMap"
                                                        | "BTreeMap"
                                                        | "IndexMap"
                                                        | "UnordMap"
                                                        | "FxHashMap"
                                                        | "FxIndexMap"
                                                )
                                            ) && aargs.len() >= 2
                                            {
                                                let in_a0 = matches!(
                                                    &aargs[0],
                                                    GenericArg::Type(t) if type_expr_mentions_ident(t, gp_name)
                                                );
                                                let in_a1 = matches!(
                                                    &aargs[1],
                                                    GenericArg::Type(t) if type_expr_mentions_ident(t, gp_name)
                                                );
                                                if in_a1 && !in_a0 {
                                                    resolved_slot = Some(tt.elems[1]);
                                                } else if in_a0 && !in_a1 {
                                                    resolved_slot = Some(tt.elems[0]);
                                                }
                                                break;
                                            }
                                            let Some(next_gid) = self
                                                .sema
                                                .resolve_generic_type_path(asegs, tpl.mod_id)
                                            else {
                                                break;
                                            };
                                            let next_gens = &self.sema.generic_types
                                                [next_gid.0 as usize]
                                                .generics;
                                            let next_gp =
                                                aargs.iter().enumerate().find_map(|(ai, ga)| {
                                                    if let GenericArg::Type(t) = ga
                                                        && type_expr_mentions_ident(t, gp_name)
                                                        && let Some(GenericParam::Type(__tp)) =
                                                            next_gens.get(ai)
                                                        && let TypeGenericParam {
                                                            name: ngn, ..
                                                        } = __tp.as_ref()
                                                    {
                                                        Some(ngn.clone())
                                                    } else {
                                                        None
                                                    }
                                                });
                                            cur_gid = next_gid;
                                            cur_gp = next_gp;
                                        }
                                        resolved_slot
                                    }
                                {
                                    map_slot_ty
                                } else {
                                    item_ty
                                };
                                margs = Some(vec![MonoArg::Type(inner_arg)]);
                            } else if pargs.len() == 2
                                && is_res_or_opt
                                && let Some((igid, imargs)) =
                                    self.sema.mono_type_origin.get(&item_ty).cloned()
                                && igid == unwrapped_gid
                                && imargs.len() == 2
                                && let (MonoArg::Type(ok_t), MonoArg::Type(err_t)) =
                                    (&imargs[0], &imargs[1])
                            {
                                let ok_arg = match &pargs[0] {
                                GenericArg::Type(TypeExpr {
                                    kind: TypeExprKind::Infer,
                                    ..
                                }) => expected
                                    .and_then(|exp_ty| {
                                        let (_, emargs) =
                                            self.sema.mono_type_origin.get(&exp_ty)?;
                                        match emargs.first() {
                                            Some(MonoArg::Type(eo)) => Some(*eo),
                                            _ => None,
                                        }
                                    })
                                    .or(self.try_ok_hint)
                                    .or_else(|| {
                                        let (ep_mod, ep_te, _) =
                                            self.expected_partial_ty.clone()?;
                                        let TypeExprKind::Path {
                                            segs: esegs,
                                            args: eargs,
                                        } = &ep_te.kind
                                        else {
                                            return None;
                                        };
                                        let egid = self
                                            .sema
                                            .resolve_generic_type_path(esegs, ep_mod)?;
                                        if eargs.len() == 1 {
                                            let elem_arg = if let GenericArg::Type(TypeExpr {
                                                kind: TypeExprKind::Slice(si),
                                                ..
                                            }) = &eargs[0]
                                                && matches!(si.kind, TypeExprKind::Infer)
                                            {
                                                self.sema.types.intern_slice(*ok_t)
                                            } else {
                                                *ok_t
                                            };
                                            self.sema
                                                .instantiate_generic_type_mono(
                                                    egid,
                                                    vec![MonoArg::Type(elem_arg)],
                                                    span,
                                                )
                                                .ok()
                                        } else if eargs.len() == 2
                                            && let TypeKind::Tuple(tt) =
                                                self.sema.types.get(*ok_t).clone()
                                            && tt.elems.len() == 2
                                        {
                                            let mut margs = Vec::with_capacity(3);
                                            for (ei, ga) in eargs.iter().enumerate() {
                                                match ga {
                                                    GenericArg::Type(TypeExpr {
                                                        kind: TypeExprKind::Infer,
                                                        ..
                                                    }) => margs.push(MonoArg::Type(tt.elems[ei])),
                                                    GenericArg::Type(ate)
                                                        if !type_expr_has_infer(ate) =>
                                                    {
                                                        let rt = self
                                                            .sema
                                                            .resolve_type(ate, ep_mod, self.self_ty)
                                                            .ok()?;
                                                        margs.push(MonoArg::Type(rt));
                                                    }
                                                    _ => return None,
                                                }
                                            }
                                            let tpl_gens = self.sema.generic_types[egid.0 as usize]
                                                .generics
                                                .clone();
                                            let tpl_m = self.sema.generic_types[egid.0 as usize].mod_id;
                                            for gp in tpl_gens.iter().skip(margs.len()) {
                                                if let GenericParam::Type(__tp) = gp && let TypeGenericParam {
                                                    default: Some(def_te),
                                                    ..
                                                } = __tp.as_ref()
                                                    && let Ok(dt) =
                                                        self.sema.resolve_type(def_te, tpl_m, None)
                                                {
                                                    margs.push(MonoArg::Type(dt));
                                                }
                                            }
                                            self.sema
                                                .instantiate_generic_type_mono(egid, margs, span)
                                                .ok()
                                        } else {
                                            None
                                        }
                                    })
                                    .or(Some(*ok_t)),
                                GenericArg::Type(TypeExpr {
                                    kind:
                                        TypeExprKind::Path {
                                            segs: csegs,
                                            args: cargs,
                                        },
                                    ..
                                }) if (cargs.len() == 1 || cargs.len() == 2)
                                    && cargs.iter().any(|a| {
                                        matches!(a, GenericArg::Type(te) if type_expr_has_infer(te))
                                    })
                                    && let Some(cgid) =
                                        self.sema.resolve_generic_type_path(csegs, self.mod_id) =>
                                {
                                    if cargs.len() == 1 {
                                        let elem_arg = if let GenericArg::Type(TypeExpr {
                                            kind: TypeExprKind::Slice(si),
                                            ..
                                        }) = &cargs[0]
                                            && matches!(si.kind, TypeExprKind::Infer)
                                        {
                                            self.sema.types.intern_slice(*ok_t)
                                        } else if let GenericArg::Type(TypeExpr {
                                            kind: TypeExprKind::Array(ai, len_e),
                                            ..
                                        }) = &cargs[0]
                                            && matches!(ai.kind, TypeExprKind::Infer)
                                            && let Ok((cv, _)) = self.sema.eval_const_expr(
                                                len_e,
                                                Some(TY_USIZE),
                                                self.mod_id,
                                                self.self_ty,
                                            )
                                            && let Some(n) = cv.as_i128()
                                            && n >= 0
                                        {
                                            self.sema.types.intern_array(*ok_t, n as u64)
                                        } else if let TypeKind::Tuple(tt) =
                                            self.sema.types.get(*ok_t).clone()
                                            && tt.elems.len() == 2
                                            && let GenericTypeKind::Alias(alias_te) =
                                                &self.sema.generic_types[cgid.0 as usize].kind
                                            && let TypeExprKind::Path {
                                                segs: asegs,
                                                args: aargs,
                                            } = &alias_te.kind
                                            && matches!(
                                                asegs.last().map(String::as_str),
                                                Some("HashMap" | "BTreeMap" | "IndexMap")
                                            )
                                            && aargs.len() >= 2
                                            && let Some(GenericParam::Type(__tp)) =
                                                self.sema.generic_types[cgid.0 as usize]
                                                    .generics
                                                    .first() && let TypeGenericParam { name: gp0, .. } = __tp.as_ref()
                                        {
                                            let in_a0 = matches!(
                                                &aargs[0],
                                                GenericArg::Type(t) if type_expr_mentions_ident(t, gp0)
                                            );
                                            let in_a1 = matches!(
                                                &aargs[1],
                                                GenericArg::Type(t) if type_expr_mentions_ident(t, gp0)
                                            );
                                            if in_a1 && !in_a0 {
                                                tt.elems[1]
                                            } else if in_a0 && !in_a1 {
                                                tt.elems[0]
                                            } else {
                                                *ok_t
                                            }
                                        } else {
                                            *ok_t
                                        };
                                        self.sema
                                            .instantiate_generic_type_mono(
                                                cgid,
                                                vec![MonoArg::Type(elem_arg)],
                                                span,
                                            )
                                            .ok()
                                    } else if let TypeKind::Tuple(tt) =
                                        self.sema.types.get(*ok_t).clone()
                                        && tt.elems.len() == 2
                                    {
                                        let mut pair = Vec::with_capacity(2);
                                        let mut pair_ok = true;
                                        for (ca, &et) in cargs.iter().zip(tt.elems.iter()) {
                                            match ca {
                                                GenericArg::Type(TypeExpr {
                                                    kind: TypeExprKind::Infer,
                                                    ..
                                                }) => pair.push(MonoArg::Type(et)),
                                                GenericArg::Type(te)
                                                    if !type_expr_has_infer(te) =>
                                                {
                                                    if let Ok(t) = self.sema.resolve_type(
                                                        te,
                                                        self.mod_id,
                                                        self.self_ty,
                                                    ) {
                                                        pair.push(MonoArg::Type(t));
                                                    } else {
                                                        pair_ok = false;
                                                        break;
                                                    }
                                                }
                                                _ => {
                                                    pair_ok = false;
                                                    break;
                                                }
                                            }
                                        }
                                        if pair_ok {
                                            self.sema
                                                .instantiate_generic_type_mono(cgid, pair, span)
                                                .ok()
                                        } else {
                                            None
                                        }
                                    } else if cargs.len() == 2
                                        && let (
                                            GenericArg::Type(c0),
                                            GenericArg::Type(TypeExpr {
                                                kind: TypeExprKind::Infer,
                                                ..
                                            }),
                                        ) = (&cargs[0], &cargs[1])
                                        && !type_expr_has_infer(c0)
                                        && let Ok(rt0) = self.sema.resolve_type(
                                            c0,
                                            self.mod_id,
                                            self.self_ty,
                                        )
                                    {
                                        self.sema
                                            .instantiate_generic_type_mono(
                                                cgid,
                                                vec![MonoArg::Type(rt0), MonoArg::Type(*ok_t)],
                                                span,
                                            )
                                            .ok()
                                    } else {
                                        None
                                    }
                                }
                                GenericArg::Type(te) if !type_expr_has_infer(te) => {
                                    self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                                }
                                _ => None,
                            };
                                let err_arg = match &pargs[1] {
                                    GenericArg::Type(TypeExpr {
                                        kind: TypeExprKind::Infer,
                                        ..
                                    }) => Some(*err_t),
                                    GenericArg::Type(te) if !type_expr_has_infer(te) => {
                                        self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                                    }
                                    _ => None,
                                };
                                if let (Some(oa), Some(ea)) = (ok_arg, err_arg) {
                                    margs = Some(vec![MonoArg::Type(oa), MonoArg::Type(ea)]);
                                }
                            } else if pargs.len() == 2
                                && let TypeKind::Tuple(tt) = self.sema.types.get(item_ty).clone()
                                && tt.elems.len() == 2
                            {
                                let mut pair = Vec::with_capacity(2);
                                let mut ok = true;
                                for (pa, &et) in pargs.iter().zip(tt.elems.iter()) {
                                    match pa {
                                        GenericArg::Type(te) if type_expr_has_infer(te) => {
                                            pair.push(MonoArg::Type(et));
                                        }
                                        GenericArg::Type(te) => {
                                            if let Ok(rt) = self.sema.resolve_type(
                                                te,
                                                self.mod_id,
                                                self.self_ty,
                                            ) {
                                                pair.push(MonoArg::Type(rt));
                                            } else {
                                                ok = false;
                                                break;
                                            }
                                        }
                                        _ => {
                                            ok = false;
                                            break;
                                        }
                                    }
                                }
                                if ok {
                                    margs = Some(pair);
                                }
                            } else if pargs.len() == 2
                                && let (
                                    GenericArg::Type(p0),
                                    GenericArg::Type(TypeExpr {
                                        kind: TypeExprKind::Infer,
                                        ..
                                    }),
                                ) = (&pargs[0], &pargs[1])
                                && !type_expr_has_infer(p0)
                                && let Ok(rt0) =
                                    self.sema.resolve_type(p0, self.mod_id, self.self_ty)
                            {
                                margs = Some(vec![MonoArg::Type(rt0), MonoArg::Type(item_ty)]);
                            } else if pargs.len() == 2
                                && matches!(
                                    &pargs[0],
                                    GenericArg::Type(TypeExpr {
                                        kind: TypeExprKind::Infer,
                                        ..
                                    })
                                )
                                && matches!(
                                    &pargs[1],
                                    GenericArg::Type(TypeExpr {
                                        kind: TypeExprKind::Infer,
                                        ..
                                    })
                                )
                                && let Some(exp_ty) = expected
                                && let Some((egid, emargs)) =
                                    self.sema.mono_type_origin.get(&exp_ty)
                                && self.sema.generic_types[unwrapped_gid.0 as usize].name
                                    == "IndexVec"
                                && matches!(
                                    self.sema.generic_types[egid.0 as usize].name.as_str(),
                                    "IndexVec" | "IndexSlice"
                                )
                                && let Some(MonoArg::Type(idx_t)) = emargs.first()
                            {
                                margs = Some(vec![MonoArg::Type(*idx_t), MonoArg::Type(item_ty)]);
                            }
                            if let Some(mut margs) = margs {
                                let g_params =
                                    self.sema.generic_types[gid.0 as usize].generics.clone();
                                let g_mod = self.sema.generic_types[gid.0 as usize].mod_id;
                                for gp in g_params.iter().skip(margs.len()) {
                                    if let GenericParam::Type(__tp) = gp
                                        && let TypeGenericParam {
                                            default: Some(d), ..
                                        } = __tp.as_ref()
                                        && let Ok(dt) = self.sema.resolve_type(d, g_mod, None)
                                    {
                                        margs.push(MonoArg::Type(dt));
                                    }
                                }
                                if let Ok(cty) =
                                    self.sema.instantiate_generic_type_mono(gid, margs, span)
                                {
                                    inf_types.insert(collect_gp.clone(), cty);
                                }
                            }
                        }
                    }
                } else if decl.name == "collect"
                    && explicit_ty_args.is_empty()
                    && expected.is_none()
                    && let Some(ok_col) = self.provisional_result_ok
                    && let Some((igid, imargs)) = self.sema.mono_type_origin.get(&item_ty).cloned()
                {
                    let eff_igid = self.unwrap_generic_type_alias(igid);
                    if Some(eff_igid) == self.sema.core_result_gid()
                        && imargs.len() == 2
                        && let MonoArg::Type(err_t) = imargs[1]
                        && let Ok(res_ty) = self.sema.instantiate_generic_type_mono(
                            eff_igid,
                            vec![MonoArg::Type(ok_col), MonoArg::Type(err_t)],
                            span,
                        )
                    {
                        inf_types.insert(collect_gp.clone(), res_ty);
                    } else if Some(eff_igid) == self.sema.core_option_gid()
                        && let Ok(opt_ty) = self.sema.instantiate_generic_type_mono(
                            eff_igid,
                            vec![MonoArg::Type(ok_col)],
                            span,
                        )
                    {
                        inf_types.insert(collect_gp.clone(), opt_ty);
                    }
                } else if decl.name == "collect"
                    && explicit_ty_args.is_empty()
                    && expected.is_none()
                    && !self.sema.types.is_unsized(item_ty)
                    && let Some(cgid) = self.hint_collect_container.take()
                {
                    let mut margs = vec![MonoArg::Type(item_ty)];
                    let g_params = self.sema.generic_types[cgid.0 as usize].generics.clone();
                    let g_mod = self.sema.generic_types[cgid.0 as usize].mod_id;
                    for gp in g_params.iter().skip(1) {
                        if let GenericParam::Type(__tp) = gp
                            && let TypeGenericParam {
                                default: Some(d), ..
                            } = __tp.as_ref()
                            && let Ok(dt) = self.sema.resolve_type(d, g_mod, None)
                        {
                            margs.push(MonoArg::Type(dt));
                        }
                    }
                    if let Ok(cty) = self.sema.instantiate_generic_type_mono(cgid, margs, span) {
                        inf_types.insert(collect_gp.clone(), cty);
                    }
                }
            } else if matches!(decl.name.as_str(), "cloned" | "copied")
                && !inf_types.contains_key("T")
                && let Some(inner) = self.sema.types.deref_inner(item_ty)
            {
                inf_types.insert(String::from("T"), inner);
            }
        }
        // Resolve partial tuple turbofish arguments on Iterator methods such as
        // `tuple_windows::<(_, _)>()` by filling `_` slots with `<Self as Iterator>::Item`.
        if let Some(st) = self_ty
            && !explicit_ty_args.is_empty()
            && let Some(iter_tid) = self.sema.core_trait_id("iter", "Iterator")
            && let Some(item_ty) = self.sema.resolve_assoc_type(st, Some(iter_tid), "Item")
        {
            for (gp, arg) in decl.generics.iter().zip(explicit_ty_args.iter()) {
                let GenericParam::Type(__tp) = gp else {
                    continue;
                };
                let TypeGenericParam { name, .. } = __tp.as_ref();
                if inf_types.contains_key(name) {
                    continue;
                }
                if let GenericArg::Type(TypeExpr {
                    kind: TypeExprKind::Tuple(elems),
                    ..
                }) = arg
                    && !elems.is_empty()
                    && elems.iter().any(|e| matches!(e.kind, TypeExprKind::Infer))
                {
                    let mut resolved_elems = Vec::with_capacity(elems.len());
                    let mut ok = true;
                    for e in elems {
                        if matches!(e.kind, TypeExprKind::Infer) {
                            resolved_elems.push(item_ty);
                        } else if let Ok(et) = self.sema.resolve_type(e, self.mod_id, self.self_ty)
                        {
                            resolved_elems.push(et);
                        } else {
                            ok = false;
                            break;
                        }
                    }
                    if ok {
                        let tup_ty = self.sema.types.intern_tuple(resolved_elems);
                        inf_types.insert(name.clone(), tup_ty);
                    }
                }
            }
        }
        let pre_exp_inf_keys: Vec<String> = inf_types.keys().cloned().collect();
        let skip_expected_ret_unify = expected.is_some_and(|exp_ty| {
            let Some(ret_te) = &decl.ret else {
                return false;
            };
            let TypeExprKind::Ref {
                inner: ret_inner, ..
            } = &ret_te.kind
            else {
                return false;
            };
            let TypeExprKind::Path { segs, args: rargs } = &ret_inner.kind else {
                return false;
            };
            if segs.len() != 1 || !rargs.is_empty() {
                return false;
            }
            let rname = &segs[0];
            if !decl
                .generics
                .iter()
                .any(|gp| matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == rname }))
            {
                return false;
            }
            let TypeKind::Ref {
                inner: exp_inner, ..
            } = *self.sema.types.get(exp_ty)
            else {
                return false;
            };
            if self.sema.types.is_unsized(exp_inner) {
                return true;
            }
            if args.len() == 1
                && param_tes.len() == 1
                && matches!(
                    &param_tes[0].kind,
                    TypeExprKind::Path { segs: ps, args: pa }
                        if ps.len() == 1 && pa.is_empty() && &ps[0] == rname
                )
                && let Some(arg0_ty) = self.quick_infer_expr_ty(&args[0])
                && self.sema.types.deref_inner(arg0_ty) == Some(exp_inner)
            {
                return true;
            }
            false
        });
        if !skip_expected_ret_unify
            && let Some(exp_ty) = expected
            && let Some(ret_te) = &decl.ret
            && !crate::rust::sema::type_expr_has_impl_trait(ret_te)
        {
            let prev_t0 = inf_types.len();
            let prev_c0 = inf_consts.len();
            self.sema.unify_type_expr(
                ret_te,
                exp_ty,
                &decl.generics,
                &mut inf_types,
                &mut inf_consts,
                tpl_mod,
                self_ty,
            );
            if inf_types.len() == prev_t0
                && inf_consts.len() == prev_c0
                && let TypeExprKind::Ref { inner, .. } = &ret_te.kind
                && !matches!(self.sema.types.get(exp_ty), TypeKind::Ref { .. })
            {
                self.sema.unify_type_expr(
                    inner,
                    exp_ty,
                    &decl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    tpl_mod,
                    self_ty,
                );
            }
            if exp_ty == TY_NEVER
                && let TypeExprKind::Path { segs, args: rargs } = &ret_te.kind
                && segs.len() == 1
                && rargs.is_empty()
                && !inf_types.contains_key(&segs[0])
                && decl
                    .generics
                    .iter()
                    .any(|gp| matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == &segs[0] }))
            {
                inf_types.insert(segs[0].clone(), TY_NEVER);
            }
            let (unify_mod, exp_rt) = self.expand_type_alias_for_unify(tpl_mod, ret_te.clone());
            let prev_t = inf_types.len();
            let prev_c = inf_consts.len();
            if prev_t == prev_t0 && prev_c == prev_c0 {
                self.sema.unify_type_expr(
                    &exp_rt,
                    exp_ty,
                    &decl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    tpl_mod,
                    self_ty,
                );
            }
            if inf_types.len() == prev_t && inf_consts.len() == prev_c && unify_mod != tpl_mod {
                self.sema.unify_type_expr(
                    &exp_rt,
                    exp_ty,
                    &decl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    unify_mod,
                    self_ty,
                );
            }
            if inf_types.len() == prev_t0
                && inf_consts.len() == prev_c0
                && let TypeExprKind::Path { segs, args: rargs } = &exp_rt.kind
                && !rargs.is_empty()
                && let GenericArg::Type(ok_te) = &rargs[0]
                && let TypeExprKind::Ref { inner, .. } = &ok_te.kind
                && let Some((exp_gid, exp_targs)) = self.sema.mono_type_origin.get(&exp_ty).cloned()
                && let Some(&MonoArg::Type(exp_ok)) = exp_targs.first()
                && !matches!(self.sema.types.get(exp_ok), TypeKind::Ref { .. })
                && let Some(rgid) = self
                    .sema
                    .resolve_generic_type_path(segs, unify_mod)
                    .or_else(|| self.sema.resolve_generic_type_path(segs, tpl_mod))
                    .map(|g| self.unwrap_generic_type_alias(g))
                && rgid == exp_gid
            {
                let prev_r = inf_types.len();
                self.sema.unify_type_expr(
                    inner,
                    exp_ok,
                    &decl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    tpl_mod,
                    self_ty,
                );
                if inf_types.len() == prev_r && unify_mod != tpl_mod {
                    self.sema.unify_type_expr(
                        inner,
                        exp_ok,
                        &decl.generics,
                        &mut inf_types,
                        &mut inf_consts,
                        unify_mod,
                        self_ty,
                    );
                }
            }
            if decl.generics.iter().any(
                |gp| matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); !inf_types.contains_key(name) }),
            ) {
                #[allow(clippy::too_many_arguments)]
                fn unify_deref_box_hint(
                    sema: &mut crate::rust::sema::Sema,
                    pat: &TypeExpr,
                    concrete: TypeId,
                    generics: &[GenericParam],
                    inf_types: &mut BTreeMap<String, TypeId>,
                    inf_consts: &mut BTreeMap<String, (i128, TypeId)>,
                    u_mod: usize,
                    self_ty: Option<TypeId>,
                ) {
                    if let TypeExprKind::Ref {
                        inner: pat_inner, ..
                    } = &pat.kind
                        && let TypeKind::Ref {
                            inner: exp_inner, ..
                        } = sema.types.get(concrete).clone()
                        && let TypeKind::Slice(exp_elem) = sema.types.get(exp_inner).clone()
                        && let TypeExprKind::Path {
                            segs: psegs,
                            args: pargs,
                        } = &pat_inner.kind
                        && let Some(pgid) = sema
                            .resolve_generic_type_path(psegs, u_mod)
                            .map(|g| sema.unwrap_generic_type_alias(g))
                    {
                        let deref_tid = sema.core_trait_id("ops", "Deref");
                        let pgid_name = sema.generic_types[pgid.0 as usize].name.clone();
                        let deref_target_te: Option<(Vec<GenericParam>, TypeExpr, usize)> =
                            deref_tid.and_then(|dtid| {
                                sema.trait_impls.iter().find_map(|ti| {
                                    if ti.trait_id != Some(dtid) {
                                        return None;
                                    }
                                    let TypeExprKind::Path {
                                        segs: tsegs,
                                        args: targs,
                                    } = &ti.block.target.kind
                                    else {
                                        return None;
                                    };
                                    if tsegs.last().map(String::as_str) != Some(pgid_name.as_str())
                                        || targs.len() != pargs.len()
                                    {
                                        return None;
                                    }
                                    let target_te =
                                        ti.block.items.iter().find_map(|it| match &it.kind {
                                            ItemKind::TypeAlias(__ta)
                                                if let TypeAliasDecl { name, ty, .. } = __ta.as_ref() && name == "Target" =>
                                            {
                                                Some(ty.clone())
                                            }
                                            _ => None,
                                        })?;
                                    Some((ti.block.generics.clone(), target_te, ti.mod_id))
                                })
                            });
                        if let Some((ti_gens, target_te, ti_mod)) = deref_target_te
                            && let TypeExprKind::Slice(slice_elem_te) = &target_te.kind
                            && let TypeExprKind::Path {
                                segs: esegs,
                                args: eargs,
                            } = &slice_elem_te.kind
                            && esegs.len() == 1
                            && eargs.is_empty()
                            && let Some(ti_idx) = ti_gens.iter().position(|gp| {
                                matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == &esegs[0] })
                            })
                            && let Some(GenericArg::Type(pat_arg_te)) = pargs.get(ti_idx)
                        {
                            let _ = ti_mod;
                            sema.unify_type_expr(
                                pat_arg_te, exp_elem, generics, inf_types, inf_consts, u_mod,
                                self_ty,
                            );
                            return;
                        }
                    }
                    let TypeExprKind::Path { segs, args } = &pat.kind else {
                        return;
                    };
                    let Some(gid) = sema.resolve_generic_type_path(segs, u_mod) else {
                        return;
                    };
                    if sema.generic_types[gid.0 as usize].name == "Box"
                        && let Some(GenericArg::Type(inner_te)) = args.first()
                        && let TypeKind::Ref {
                            inner: ref_inner, ..
                        } = sema.types.get(concrete).clone()
                    {
                        sema.unify_type_expr(
                            inner_te, ref_inner, generics, inf_types, inf_consts, u_mod, self_ty,
                        );
                        return;
                    }
                    if let Some((cgid, cargs)) = sema.mono_type_origin.get(&concrete).cloned()
                        && cgid == gid
                    {
                        for (ga, ma) in args.iter().zip(cargs.iter()) {
                            if let (GenericArg::Type(sub_te), &MonoArg::Type(sub_tid)) = (ga, ma) {
                                unify_deref_box_hint(
                                    sema, sub_te, sub_tid, generics, inf_types, inf_consts, u_mod,
                                    self_ty,
                                );
                            }
                        }
                    }
                }
                unify_deref_box_hint(
                    self.sema,
                    &exp_rt,
                    exp_ty,
                    &decl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    unify_mod,
                    self_ty,
                );
            }
            // Reverse-unify associated-type return `T::Assoc` against `exp_ty` via `T`'s trait
            // bounds (e.g. `mk_args_from_iter<I, T>(...) -> T::Output where T: CollectAndApply<A, R>`),
            // only when `T` is not determined by any argument parameter type and matches uniquely.
            if let TypeExprKind::Path { segs, args } = &exp_rt.kind
                && segs.len() == 2
                && args.is_empty()
                && !inf_types.contains_key(&segs[0])
                && !param_tes
                    .iter()
                    .any(|p| super::super::ast_util::type_expr_mentions_ident(p, &segs[0]))
                && let Some(GenericParam::Type(__tp)) = decl
                    .generics
                    .iter()
                    .find(|gp| matches!(gp, GenericParam::Type(__tp1) if { let TypeGenericParam { name, .. } = __tp1.as_ref(); name == &segs[0] })) && let TypeGenericParam {
                    trait_bound_args, ..
                } = __tp.as_ref()
            {
                let assoc_name = &segs[1];
                let mut resolved_cand: Option<TypeId> = None;
                let mut ambiguous = false;
                for (tpath, bargs) in trait_bound_args {
                    if ambiguous {
                        break;
                    }
                    let Some(btid) = self.sema.resolve_trait_path(tpath, tpl_mod) else {
                        continue;
                    };
                    let mut r_bargs = Vec::with_capacity(bargs.len());
                    let mut bargs_ok = true;
                    for ga in bargs {
                        if let GenericArg::Type(bte) = ga
                            && let Some(bt) = self.try_resolve_under(
                                bte,
                                tpl_mod,
                                self_ty,
                                impl_subst,
                                &inf_types,
                                &inf_consts,
                            )
                        {
                            r_bargs.push(bt);
                        } else {
                            bargs_ok = false;
                            break;
                        }
                    }
                    if !bargs_ok {
                        continue;
                    }
                    self.sema.sync_trait_impl_index();
                    let ti_idxs = self
                        .sema
                        .trait_impls_by_trait
                        .get(&btid)
                        .cloned()
                        .unwrap_or_default();
                    for ti_idx in ti_idxs {
                        let (imp_mod, imp_gens, imp_target, imp_targs, assoc_opt) = {
                            let imp = &self.sema.trait_impls[ti_idx];
                            (
                                imp.mod_id,
                                imp.block.generics.clone(),
                                imp.block.target.clone(),
                                imp.block
                                    .trait_path
                                    .as_ref()
                                    .map_or_else(Vec::new, |(_, a)| a.clone()),
                                self.sema.lookup_trait_impl_or_default_type(imp, assoc_name),
                            )
                        };
                        let Some((assoc_te, _, assoc_mod)) = assoc_opt else {
                            continue;
                        };
                        if imp_targs.len() != r_bargs.len() {
                            continue;
                        }
                        let mut ti_t = BTreeMap::new();
                        let mut ti_c = BTreeMap::new();
                        for (iga, &rba) in imp_targs.iter().zip(r_bargs.iter()) {
                            if let GenericArg::Type(ite) = iga {
                                self.sema.unify_type_expr(
                                    ite, rba, &imp_gens, &mut ti_t, &mut ti_c, imp_mod, None,
                                );
                            }
                        }
                        let (umod, exp_assoc) =
                            self.expand_type_alias_for_unify(assoc_mod, assoc_te);
                        self.sema.unify_type_expr(
                            &exp_assoc, exp_ty, &imp_gens, &mut ti_t, &mut ti_c, umod, None,
                        );
                        if let Some(resolved_out) =
                            self.try_resolve_under(&exp_assoc, umod, None, None, &ti_t, &ti_c)
                            && resolved_out == exp_ty
                            && let Some(resolved_t) = self.try_resolve_under(
                                &imp_target,
                                imp_mod,
                                None,
                                None,
                                &ti_t,
                                &ti_c,
                            )
                        {
                            if let Some(prev) = resolved_cand {
                                if prev != resolved_t {
                                    ambiguous = true;
                                    break;
                                }
                            } else {
                                resolved_cand = Some(resolved_t);
                            }
                        }
                    }
                }
                if !ambiguous && let Some(rt) = resolved_cand {
                    inf_types.insert(segs[0].clone(), rt);
                }
            }
        }
        // Reverse-infer unbound generics of an RPIT function (e.g. `maybe_iter(None)` where
        // `fn maybe_iter<I: Iterator>(i: Option<I>) -> impl Iterator<Item = I::Item>`) from an
        // existing monomorphization with the same `key` whose concrete return type matches `exp_ty`.
        if let Some(exp_ty) = expected
            && let Some(ret_te) = &decl.ret
            && crate::rust::sema::type_expr_has_impl_trait(ret_te)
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
            let mut matched_margs: Option<Vec<MonoArg>> = None;
            let mut ambig = false;
            for ((mk, margs), &fid) in &self.sema.mono_fns {
                if mk == key
                    && self.sema.fn_sigs[fid.0 as usize].ret == exp_ty
                    && margs.len() >= decl.generics.len()
                {
                    if matched_margs.is_some() {
                        ambig = true;
                        break;
                    }
                    matched_margs = Some(margs.clone());
                }
            }
            if !ambig && let Some(margs) = matched_margs {
                let offset = margs.len() - decl.generics.len();
                for (gp, ma) in decl.generics.iter().zip(margs[offset..].iter()) {
                    match (gp, ma) {
                        (GenericParam::Type(__tp), MonoArg::Type(ty)) => {
                            let TypeGenericParam { name, .. } = __tp.as_ref();
                            inf_types.entry(name.clone()).or_insert(*ty);
                        }
                        (GenericParam::Const(__cp), MonoArg::Const(v)) => {
                            let ConstGenericParam { name, ty, .. } = __cp.as_ref();
                            let cty = self
                                .sema
                                .resolve_type(ty, tpl_mod, self_ty)
                                .unwrap_or(TY_USIZE);
                            inf_consts.entry(name.clone()).or_insert((*v, cty));
                        }
                        _ => {}
                    }
                }
            }
        }
        let gp_constrained_by_params = |gp_name: &str| -> bool {
            if param_tes
                .iter()
                .any(|pte| super::super::ast_util::type_expr_mentions_ident(pte, gp_name))
            {
                return true;
            }
            if decl.generics.iter().any(|gp| match gp {
                GenericParam::Type(__tp) => {
                    let TypeGenericParam {
                        assoc_bounds,
                        trait_bound_args,
                        fn_bound,
                        ..
                    } = __tp.as_ref();
                    assoc_bounds.iter().any(|(_, _, te)| {
                        super::super::ast_util::type_expr_mentions_ident(te, gp_name)
                    }) || trait_bound_args.iter().any(|(_, targs)| {
                        targs.iter().any(|ga| {
                            matches!(ga, GenericArg::Type(te)
                                if super::super::ast_util::type_expr_mentions_ident(te, gp_name))
                        })
                    }) || fn_bound.as_ref().is_some_and(|fb| {
                        fb.params
                            .iter()
                            .any(|te| super::super::ast_util::type_expr_mentions_ident(te, gp_name))
                            || fb.ret.as_deref().is_some_and(|te| {
                                super::super::ast_util::type_expr_mentions_ident(te, gp_name)
                            })
                    })
                }
                _ => false,
            }) {
                return true;
            }
            decl.where_assoc_bounds
                .iter()
                .any(|(_, _, _, te)| super::super::ast_util::type_expr_mentions_ident(te, gp_name))
        };
        if expected.is_none()
            && self.scopes.len() <= 2
            && let Some(item_ty) = self.rpit_iter_item
            && let Some(TypeExpr {
                kind: TypeExprKind::ImplTrait(__it),
                ..
            }) = &decl.ret
            && let ImplTraitTypeExpr { assoc_bounds, .. } = __it.as_ref()
        {
            for (rtp, ran, rrhs) in assoc_bounds {
                if ran == "Item" && rtp.last().map(String::as_str) == Some("Iterator") {
                    let mut tmp_t = inf_types.clone();
                    let mut tmp_c = inf_consts.clone();
                    self.sema.unify_type_expr(
                        rrhs,
                        item_ty,
                        &decl.generics,
                        &mut tmp_t,
                        &mut tmp_c,
                        tpl_mod,
                        self_ty,
                    );
                    for (k, v) in tmp_t {
                        if !inf_types.contains_key(&k) && !gp_constrained_by_params(&k) {
                            inf_types.insert(k, v);
                        }
                    }
                    for (k, v) in tmp_c {
                        inf_consts.entry(k).or_insert(v);
                    }
                }
            }
        }
        if expected.is_none()
            && let Some((ep_mod, ep_te, ep_sub)) = self.expected_partial_ty.clone().or_else(|| {
                (self.scopes.len() <= 2)
                    .then(|| self.partial_rpit_ret.clone())
                    .flatten()
            })
            && let Some(ret_te) = &decl.ret
            && let (TypeExprKind::ImplTrait(__it), TypeExprKind::ImplTrait(__it2)) =
                (&ep_te.kind, &ret_te.kind)
            && let ImplTraitTypeExpr {
                assoc_bounds: rt_ab,
                ..
            } = __it2.as_ref()
            && let ImplTraitTypeExpr {
                assoc_bounds: ep_ab,
                ..
            } = __it.as_ref()
        {
            let from_outer_rpit = self.expected_partial_ty.is_none();
            for (etp, ean, erhs) in ep_ab {
                let et_last = etp.last().map(String::as_str);
                for (rtp, ran, rrhs) in rt_ab {
                    if ran == ean && rtp.last().map(String::as_str) == et_last {
                        if let Some(conc_rhs) = {
                            if let Some(ref es) = ep_sub {
                                self.sema.push_subst(es.clone());
                            }
                            let r = self.sema.resolve_type(erhs, ep_mod, self.self_ty).ok();
                            if ep_sub.is_some() {
                                self.sema.pop_subst();
                            }
                            r
                        } {
                            let mut tmp_t = inf_types.clone();
                            let mut tmp_c = inf_consts.clone();
                            self.sema.unify_type_expr(
                                rrhs,
                                conc_rhs,
                                &decl.generics,
                                &mut tmp_t,
                                &mut tmp_c,
                                tpl_mod,
                                self_ty,
                            );
                            for (k, v) in tmp_t {
                                if !inf_types.contains_key(&k)
                                    && (!from_outer_rpit || !gp_constrained_by_params(&k))
                                {
                                    inf_types.insert(k, v);
                                }
                            }
                            for (k, v) in tmp_c {
                                inf_consts.entry(k).or_insert(v);
                            }
                        } else {
                            let mut tmp_t = inf_types.clone();
                            let mut tmp_c = inf_consts.clone();
                            self.unify_partial_type_exprs(
                                rrhs,
                                tpl_mod,
                                erhs,
                                ep_mod,
                                &decl.generics,
                                &mut tmp_t,
                                &mut tmp_c,
                                self_ty,
                            );
                            for (k, v) in tmp_t {
                                if !inf_types.contains_key(&k)
                                    && (!from_outer_rpit || !gp_constrained_by_params(&k))
                                {
                                    inf_types.insert(k, v);
                                }
                            }
                            for (k, v) in tmp_c {
                                inf_consts.entry(k).or_insert(v);
                            }
                        }
                    }
                }
            }
        }
        if expected.is_none()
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
            // If `ret_te` is `Result<OkTe, _>` / `Option<OkTe>` and `exp_ep` is the unwrapped
            // partial payload (e.g. `let symtab: SymbolTable<'_, Mach, &_> = cmd.symbols(...).ok()?;`),
            // unify `OkTe` against `exp_ep` as well.
            if let TypeExprKind::Path {
                segs: rsegs,
                args: rargs,
            } = &exp_rt.kind
                && matches!(rsegs.last().map(String::as_str), Some("Result" | "Option"))
                && let Some(GenericArg::Type(ok_te)) = rargs.first()
                && !matches!(
                    &exp_ep.kind,
                    TypeExprKind::Path { segs: esegs, .. }
                        if matches!(esegs.last().map(String::as_str), Some("Result" | "Option"))
                )
            {
                let (ok_mod, exp_ok) = self.expand_type_alias_for_unify(tpl_mod, ok_te.clone());
                self.unify_partial_type_exprs(
                    &exp_ok,
                    ok_mod,
                    &exp_ep,
                    c_mod,
                    &decl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    self_ty,
                );
                if u_mod != tpl_mod {
                    let (ok_mod2, exp_ok2) = self.expand_type_alias_for_unify(u_mod, ok_te.clone());
                    self.unify_partial_type_exprs(
                        &exp_ok2,
                        ok_mod2,
                        &exp_ep,
                        c_mod,
                        &decl.generics,
                        &mut inf_types,
                        &mut inf_consts,
                        self_ty,
                    );
                }
            }
            // If return type is a bare unbound generic param `C: FromIterator<Item>` and the
            // partial expected type is a generic container like `Vec<_>`, instantiate `C`.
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
                    impl_subst,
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
        let try_ok_is_nested_result_closure = self.try_ok_hint.is_some_and(|ok_ty| {
            !self
                .sema
                .mono_type_origin
                .get(&ok_ty)
                .is_some_and(|(og, _)| Some(*og) == self.sema.core_result_gid())
        }) && decl.ret.as_ref().is_some_and(|ret_te| {
            let (_, exp_rt) = self.expand_type_alias_for_unify(tpl_mod, ret_te.clone());
            let TypeExprKind::Path { segs, args: rargs } = &exp_rt.kind else {
                return false;
            };
            if !matches!(
                segs.last().map(String::as_str),
                Some("Result" | "CoreResult")
            ) {
                return false;
            }
            let Some(GenericArg::Type(TypeExpr {
                kind:
                    TypeExprKind::Path {
                        segs: osegs,
                        args: oargs,
                    },
                ..
            })) = rargs.first()
            else {
                return false;
            };
            if osegs.len() != 1 || !oargs.is_empty() {
                return false;
            }
            let ok_param = osegs[0].as_str();
            args.iter().zip(param_tes.iter()).any(|(a, pte)| {
                let ExprKind::Closure { ret, body, .. } = &a.kind else {
                    return false;
                };
                let unwrapped_pte = match &pte.kind {
                    TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                    _ => pte,
                };
                let fb_ret_is_ok_param = |fb: &FnBound| -> bool {
                    fb.ret.as_deref().is_some_and(|fr| {
                        matches!(
                            &fr.kind,
                            TypeExprKind::Path { segs: frs, args: fra }
                                if frs.len() == 1 && fra.is_empty() && frs[0].as_str() == ok_param
                        )
                    })
                };
                let pte_returns_ok_param = match &unwrapped_pte.kind {
                    TypeExprKind::ImplFn(fb) => fb_ret_is_ok_param(fb),
                    TypeExprKind::Path { segs: ps, args: pa } if ps.len() == 1 && pa.is_empty() => {
                        decl.generics.iter().any(|g| {
                            matches!(
                                g,
                                GenericParam::Type(__tp)
                                    if matches!(__tp.as_ref(), TypeGenericParam { name, fn_bound: Some(fb), .. } if name == &ps[0] && fb_ret_is_ok_param(fb)))
                        }) || decl.where_trait_bounds.iter().any(|(lhs, tp, ta)| {
                            tp.len() == 1
                                && tp[0] == "__fn_bound"
                                && matches!(
                                    &lhs.kind,
                                    TypeExprKind::Path { segs: ls, args: la }
                                        if ls.len() == 1 && la.is_empty() && ls[0] == ps[0]
                                )
                                && matches!(
                                    ta.first(),
                                    Some(GenericArg::Type(TypeExpr {
                                        kind: TypeExprKind::ImplFn(fb),
                                        ..
                                    })) if fb_ret_is_ok_param(fb)
                                )
                        })
                    }
                    _ => false,
                };
                if !pte_returns_ok_param {
                    return false;
                }
                if ret.as_deref().is_some_and(|r| {
                    matches!(
                        &r.kind,
                        TypeExprKind::Path { segs, .. }
                            if segs.last().map(String::as_str) == Some("Result")
                    )
                }) {
                    return true;
                }
                let mut tail = body.as_ref();
                while let ExprKind::Block { block, .. } = &tail.kind {
                    if let Some(t) = block.tail.as_deref() {
                        tail = t;
                    } else {
                        break;
                    }
                }
                matches!(
                    &tail.kind,
                    ExprKind::Call { callee, args: cargs }
                        if cargs.len() == 1
                            && matches!(
                                &callee.kind,
                                ExprKind::Path { segs, .. }
                                    if matches!(segs.last().map(String::as_str), Some("Ok" | "Err"))
                            )
                )
            })
        });
        if expected.is_none()
            && !try_ok_is_nested_result_closure
            && let Some(try_ok_ty) = self.try_ok_hint.or(self.provisional_result_ok)
            && let Some(ret_te) = &decl.ret
            && !crate::rust::sema::type_expr_has_impl_trait(ret_te)
        {
            let (unify_mod, exp_rt) = self.expand_type_alias_for_unify(tpl_mod, ret_te.clone());
            if let TypeExprKind::Path { segs, args: rargs } = &exp_rt.kind
                && !rargs.is_empty()
                && let GenericArg::Type(ok_te) = &rargs[0]
                && let Some(rgid) = self
                    .sema
                    .resolve_generic_type_path(segs, unify_mod)
                    .map(|g| self.unwrap_generic_type_alias(g))
                && (Some(rgid) == self.sema.core_result_gid()
                    || (self.try_ok_hint.is_some()
                        && self
                            .sema
                            .mono_type_origin
                            .get(&self.ret_ty)
                            .is_some_and(|(og, _)| self.unwrap_generic_type_alias(*og) == rgid)))
            {
                let allow_unify = self.try_ok_hint.is_some()
                    || (matches!(
                        &ok_te.kind,
                        TypeExprKind::Path { segs: os, args: oa }
                            if os.len() == 1
                                && oa.is_empty()
                                && decl.generics.iter().any(|gp| {
                                    matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == &os[0] })
                                })
                                && !decl.params.iter().any(|p| match p {
                                    FnParam::Typed { ty, .. } => {
                                        type_expr_mentions_ident(ty, &os[0])
                                    }
                                    _ => false,
                                })
                                && !decl.generics.iter().any(|gp| match gp {
                                    GenericParam::Type(__tp) if let TypeGenericParam {
                                        fn_bound: Some(fb),
                                        ..
                                    } = __tp.as_ref() => {
                                        fb.params
                                            .iter()
                                            .any(|fp| type_expr_mentions_ident(fp, &os[0]))
                                            || fb
                                                .ret
                                                .as_deref()
                                                .is_some_and(|fr| type_expr_mentions_ident(fr, &os[0]))
                                    }
                                    _ => false,
                                })
                    ));
                if allow_unify {
                    let prev_t = inf_types.len();
                    self.sema.unify_type_expr(
                        ok_te,
                        try_ok_ty,
                        &decl.generics,
                        &mut inf_types,
                        &mut inf_consts,
                        tpl_mod,
                        self_ty,
                    );
                    if inf_types.len() == prev_t && unify_mod != tpl_mod {
                        self.sema.unify_type_expr(
                            ok_te,
                            try_ok_ty,
                            &decl.generics,
                            &mut inf_types,
                            &mut inf_consts,
                            unify_mod,
                            self_ty,
                        );
                    }
                    if inf_types.len() == prev_t
                        && let TypeExprKind::Ref { inner, .. } = &ok_te.kind
                        && !matches!(self.sema.types.get(try_ok_ty), TypeKind::Ref { .. })
                    {
                        self.sema.unify_type_expr(
                            inner,
                            try_ok_ty,
                            &decl.generics,
                            &mut inf_types,
                            &mut inf_consts,
                            tpl_mod,
                            self_ty,
                        );
                        if inf_types.len() == prev_t && unify_mod != tpl_mod {
                            self.sema.unify_type_expr(
                                inner,
                                try_ok_ty,
                                &decl.generics,
                                &mut inf_types,
                                &mut inf_consts,
                                unify_mod,
                                self_ty,
                            );
                        }
                    }
                }
            } else if self.try_ok_hint.is_some()
                && let TypeExprKind::Path { segs, args: rargs } = &exp_rt.kind
                && segs.len() == 1
                && rargs.is_empty()
                && !inf_types.contains_key(&segs[0])
                && decl
                    .generics
                    .iter()
                    .any(|gp| matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == &segs[0] }))
                && let Some(a0) = args.first()
                && matches!(
                    &a0.kind,
                    ExprKind::Call { callee, args: ca }
                        if ca.len() == 1
                            && matches!(
                                &callee.kind,
                                ExprKind::Path { segs: cs, args: __pa }
                                    if __pa.parent_ty_args().is_empty()
                                        && __pa.ty_args().is_empty()
                                        && matches!(cs.last().map(String::as_str), Some("Ok" | "Err"))
                            )
                )
                && let Some(res_gid) = self.sema.core_result_gid()
            {
                let err_ty = args
                    .get(1)
                    .and_then(|a1| match &a1.kind {
                        ExprKind::Closure { params, .. } => params.first().and_then(|cp| {
                            let te = cp.ty.as_ref()?;
                            let TypeExprKind::Path {
                                segs: ts,
                                args: targs,
                            } = &te.kind
                            else {
                                return None;
                            };
                            if ts.last().map(String::as_str) != Some("Result") || targs.len() < 2 {
                                return None;
                            }
                            let GenericArg::Type(err_te) = &targs[1] else {
                                return None;
                            };
                            if type_expr_has_infer(err_te) {
                                return None;
                            }
                            self.sema
                                .resolve_type(err_te, self.mod_id, self.self_ty)
                                .ok()
                        }),
                        _ => None,
                    })
                    .or(self.try_err_hint)
                    .or_else(|| {
                        if matches!(args.get(1).map(|a| &a.kind), Some(ExprKind::Closure { .. })) {
                            return None;
                        }
                        if let TypeKind::Enum(en) = self.sema.types.get(self.ret_ty) {
                            en.variants
                                .iter()
                                .find(|v| v.name == "Err" && v.fields.len() == 1)
                                .map(|v| v.fields[0].ty)
                        } else {
                            None
                        }
                    });
                if let Some(et) = err_ty
                    && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                        res_gid,
                        vec![MonoArg::Type(try_ok_ty), MonoArg::Type(et)],
                        span,
                    )
                {
                    inf_types.insert(segs[0].clone(), rt);
                }
            }
        }
        // Unify `<Ret as Future>::Output` against expected future output (e.g.
        // `stream.fold(Ok(()), |acc, x| ...).await` where `Fold<Self, Fut, T, F>` has
        // `type Output = T`, binding `T = Result<(), DiskError>` before checking `Ok(())`).
        if let Some(fut_out_ty) = expected
            .and_then(|exp| {
                let inner = self.sema.types.peel_single_field_wrappers(exp);
                if let TypeKind::DynTrait(dt) = self.sema.types.get(inner) {
                    dt.assoc_bindings
                        .iter()
                        .find(|(n, _)| n == "Output")
                        .map(|(_, t)| *t)
                } else {
                    None
                }
            })
            .or(self.arg_future_output)
            && let Some(ret_te) = &decl.ret
            && let Some(fut_tid) = self.sema.core_future_trait_id()
        {
            self.sema.sync_trait_impl_index();
            let (mut cur_mod, mut cur_te) =
                self.expand_type_alias_for_unify(tpl_mod, ret_te.clone());
            let mut mapped_ret_arg: Option<(TypeExpr, TypeId)> = None;
            for _hop in 0..4 {
                let TypeExprKind::Path { segs, args: rargs } = &cur_te.kind else {
                    break;
                };
                if rargs.is_empty() {
                    break;
                }
                let Some(ret_gid) = self
                    .sema
                    .resolve_generic_type_path(segs, cur_mod)
                    .map(|g| self.unwrap_generic_type_alias(g))
                else {
                    break;
                };
                let mut cand_idxs = Vec::new();
                for head in [
                    crate::rust::sema::ImplTargetHead::Generic(ret_gid),
                    crate::rust::sema::ImplTargetHead::Unresolved,
                ] {
                    if let Some(v) = self.sema.trait_impls_by_trait_head.get(&(fut_tid, head)) {
                        cand_idxs.extend_from_slice(v);
                    }
                }
                let mut next_hop: Option<(usize, TypeExpr)> = None;
                for idx in cand_idxs {
                    let imp_mod = self.sema.trait_impls[idx].mod_id;
                    let imp_target = self.sema.trait_impls[idx].block.target.clone();
                    let imp_gens = self.sema.trait_impls[idx].block.generics.clone();
                    let imp_where_assoc =
                        self.sema.trait_impls[idx].block.where_assoc_bounds.clone();
                    let TypeExprKind::Path {
                        segs: tsegs,
                        args: targs,
                    } = &imp_target.kind
                    else {
                        continue;
                    };
                    if targs.len() != rargs.len()
                        || self
                            .sema
                            .resolve_generic_type_path(tsegs, imp_mod)
                            .map(|g| self.unwrap_generic_type_alias(g))
                            != Some(ret_gid)
                    {
                        continue;
                    }
                    let Some(out_te) =
                        self.sema.trait_impls[idx]
                            .block
                            .items
                            .iter()
                            .find_map(|it| match &it.kind {
                                ItemKind::TypeAlias(__ta)
                                    if let TypeAliasDecl { name, ty, .. } = __ta.as_ref()
                                        && name == "Output" =>
                                {
                                    Some(ty.clone())
                                }
                                _ => None,
                            })
                    else {
                        continue;
                    };
                    if let TypeExprKind::Qualified(__qt) = &out_te.kind
                        && let QualifiedTypeExpr {
                            self_ty: qself,
                            assoc,
                            ..
                        } = __qt.as_ref()
                        && assoc == "Output"
                        && let TypeExprKind::Path {
                            segs: qsegs,
                            args: qargs,
                        } = &qself.kind
                    {
                        let mut param_map: BTreeMap<String, GenericArg> = BTreeMap::new();
                        for (ta, ra) in targs.iter().zip(rargs.iter()) {
                            if let GenericArg::Type(TypeExpr {
                                kind:
                                    TypeExprKind::Path {
                                        segs: ts,
                                        args: ta_a,
                                    },
                                ..
                            }) = ta
                                && ts.len() == 1
                                && ta_a.is_empty()
                            {
                                param_map.insert(ts[0].clone(), ra.clone());
                            }
                        }
                        let new_args: Vec<GenericArg> = qargs
                            .iter()
                            .map(|qa| match qa {
                                GenericArg::Type(TypeExpr {
                                    kind: TypeExprKind::Path { segs: ps, args: pa },
                                    ..
                                }) if ps.len() == 1 && pa.is_empty() => {
                                    param_map.get(&ps[0]).cloned().unwrap_or_else(|| qa.clone())
                                }
                                _ => qa.clone(),
                            })
                            .collect();
                        let next_te = TypeExpr {
                            kind: TypeExprKind::Path {
                                segs: qsegs.clone(),
                                args: new_args.into(),
                            },
                            span: qself.span,
                        };
                        next_hop = Some(self.expand_type_alias_for_unify(imp_mod, next_te));
                        break;
                    }
                    let mut result_proj_pair: Option<(&str, TypeId)> = None;
                    if let TypeExprKind::Path {
                        segs: osegs,
                        args: oargs,
                    } = &out_te.kind
                        && osegs.last().map(String::as_str) == Some("Result")
                        && oargs.len() == 2
                        && let TypeKind::Enum(res_et) = self.sema.types.get(fut_out_ty).clone()
                    {
                        for (arg_idx, vname) in [(1usize, "Err"), (0usize, "Ok")] {
                            if let Some(GenericArg::Type(TypeExpr {
                                kind: TypeExprKind::Path { segs: ps, args: pa },
                                ..
                            })) = oargs.get(arg_idx)
                                && ps.len() == 1
                                && pa.is_empty()
                                && let Some(v) = res_et
                                    .variants
                                    .iter()
                                    .find(|v| v.name == vname && v.fields.len() == 1)
                            {
                                result_proj_pair = Some((ps[0].as_str(), v.fields[0].ty));
                                break;
                            }
                        }
                    }
                    let direct_out_pair: Option<(&str, TypeId)> = if let TypeExprKind::Path {
                        segs: osegs,
                        args: oargs,
                    } = &out_te.kind
                        && osegs.len() == 1
                        && oargs.is_empty()
                    {
                        Some((osegs[0].as_str(), fut_out_ty))
                    } else {
                        result_proj_pair
                    };
                    if let Some((out_param_name, out_target_ty)) = direct_out_pair {
                        for (ta, ra) in targs.iter().zip(rargs.iter()) {
                            if let (
                                GenericArg::Type(TypeExpr {
                                    kind:
                                        TypeExprKind::Path {
                                            segs: ts,
                                            args: ta_a,
                                        },
                                    ..
                                }),
                                GenericArg::Type(r_arg_te),
                            ) = (ta, ra)
                                && ts.len() == 1
                                && ta_a.is_empty()
                                && ts[0] == out_param_name
                            {
                                mapped_ret_arg = Some((r_arg_te.clone(), out_target_ty));
                                break;
                            }
                        }
                        if mapped_ret_arg.is_none() {
                            let imp_fn_param = imp_gens
                                .iter()
                                .find_map(|gp| match gp {
                                    GenericParam::Type(__tp) => {
                                        let TypeGenericParam {
                                            name,
                                            fn_bound,
                                            assoc_bounds,
                                            ..
                                        } = __tp.as_ref();
                                        let matches_fn = fn_bound.as_ref().is_some_and(|fb| {
                                            fb.ret.as_deref().is_some_and(|rt| {
                                                matches!(
                                                    &rt.kind,
                                                    TypeExprKind::Path { segs, args }
                                                        if segs.len() == 1
                                                            && args.is_empty()
                                                            && segs[0] == out_param_name
                                                )
                                            })
                                        });
                                        let matches_assoc =
                                            assoc_bounds.iter().any(|(_, an, ate)| {
                                                an == "Output"
                                                    && matches!(
                                                        &ate.kind,
                                                        TypeExprKind::Path { segs, args }
                                                            if segs.len() == 1
                                                                && args.is_empty()
                                                                && segs[0] == out_param_name
                                                    )
                                            });
                                        (matches_fn || matches_assoc).then_some(name.as_str())
                                    }
                                    _ => None,
                                })
                                .or_else(|| {
                                    imp_where_assoc.iter().find_map(|(lhs, _, an, rhs)| {
                                        if an == "Output"
                                            && matches!(
                                                &rhs.kind,
                                                TypeExprKind::Path { segs, args }
                                                    if segs.len() == 1
                                                        && args.is_empty()
                                                        && segs[0] == out_param_name
                                            )
                                            && let TypeExprKind::Path { segs: ls, args: la } =
                                                &lhs.kind
                                            && ls.len() == 1
                                            && la.is_empty()
                                        {
                                            Some(ls[0].as_str())
                                        } else {
                                            None
                                        }
                                    })
                                });
                            if let Some(imp_fn_name) = imp_fn_param {
                                for (ta, ra) in targs.iter().zip(rargs.iter()) {
                                    if let (
                                        GenericArg::Type(TypeExpr {
                                            kind:
                                                TypeExprKind::Path {
                                                    segs: ts,
                                                    args: ta_a,
                                                },
                                            ..
                                        }),
                                        GenericArg::Type(TypeExpr {
                                            kind:
                                                TypeExprKind::Path {
                                                    segs: rs,
                                                    args: ra_a,
                                                },
                                            ..
                                        }),
                                    ) = (ta, ra)
                                        && ts.len() == 1
                                        && ta_a.is_empty()
                                        && ts[0] == imp_fn_name
                                        && rs.len() == 1
                                        && ra_a.is_empty()
                                        && let Some(fb_ret) =
                                            decl.generics.iter().find_map(|g| match g {
                                                GenericParam::Type(__tp)
                                                    if let TypeGenericParam {
                                                        name,
                                                        fn_bound: Some(fb),
                                                        ..
                                                    } = __tp.as_ref()
                                                        && name == &rs[0] =>
                                                {
                                                    fb.ret.as_deref().cloned()
                                                }
                                                _ => None,
                                            })
                                    {
                                        mapped_ret_arg = Some((fb_ret, out_target_ty));
                                        break;
                                    }
                                }
                            }
                        }
                        if mapped_ret_arg.is_some() {
                            break;
                        }
                    }
                }
                if mapped_ret_arg.is_some() {
                    break;
                }
                if let Some((nm, nt)) = next_hop {
                    cur_mod = nm;
                    cur_te = nt;
                } else {
                    break;
                }
            }
            if let Some((ref r_arg_te, target_ty)) = mapped_ret_arg {
                self.sema.unify_type_expr(
                    r_arg_te,
                    target_ty,
                    &decl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    tpl_mod,
                    self_ty,
                );
            }
        }
        if expected.is_none()
            && !args
                .iter()
                .any(|a| matches!(a.kind, ExprKind::Closure { .. }))
            && let Some(ok_ty) = self.try_ok_hint
            && let Some(ref ret_te) = decl.ret
        {
            let (umod, exp_rt) = self.expand_type_alias_for_unify(tpl_mod, ret_te.clone());
            if let TypeExprKind::Path { segs, args: rargs } = &exp_rt.kind
                && matches!(
                    segs.last().map(String::as_str),
                    Some("Result" | "CoreResult")
                )
                && let Some(GenericArg::Type(ok_te)) = rargs.first()
            {
                let before_t = inf_types.len();
                let before_c = inf_consts.len();
                self.sema.unify_type_expr(
                    ok_te,
                    ok_ty,
                    &decl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    umod,
                    self_ty,
                );
                if umod != tpl_mod && inf_types.len() == before_t && inf_consts.len() == before_c {
                    self.sema.unify_type_expr(
                        ok_te,
                        ok_ty,
                        &decl.generics,
                        &mut inf_types,
                        &mut inf_consts,
                        tpl_mod,
                        self_ty,
                    );
                }
            }
        }
        if expected.is_none()
            && self.arg_future_output.is_none()
            && let Some(ok_ty) = self.try_ok_hint
            && let Some(ref ret_te) = decl.ret
            && let TypeExprKind::ImplTrait(__it) = &ret_te.kind
            && let ImplTraitTypeExpr { assoc_bounds, .. } = __it.as_ref()
            && let Some((_, _, out_te)) =
                assoc_bounds.iter().find(|(_, aname, _)| aname == "Output")
        {
            let (umod, exp_out) = self.expand_type_alias_for_unify(tpl_mod, out_te.clone());
            if let TypeExprKind::Path { segs, args: rargs } = &exp_out.kind
                && matches!(
                    segs.last().map(String::as_str),
                    Some("Result" | "CoreResult" | "Option")
                )
                && let Some(GenericArg::Type(ok_te)) = rargs.first()
            {
                let before_t = inf_types.len();
                let before_c = inf_consts.len();
                self.sema.unify_type_expr(
                    ok_te,
                    ok_ty,
                    &decl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    umod,
                    self_ty,
                );
                if umod != tpl_mod && inf_types.len() == before_t && inf_consts.len() == before_c {
                    self.sema.unify_type_expr(
                        ok_te,
                        ok_ty,
                        &decl.generics,
                        &mut inf_types,
                        &mut inf_consts,
                        tpl_mod,
                        self_ty,
                    );
                }
            }
        }
        // Also unify `impl Future<Output = ...>` (e.g. `async fn wait_for_matching_child<T, F, Fut>(...) -> io::Result<T>`)
        // against `self.arg_future_output` BEFORE checking closure/async arguments in Pass A/B.
        if expected.is_none()
            && let Some(fut_out) = self.arg_future_output
            && let Some(ref ret_te) = decl.ret
            && let TypeExprKind::ImplTrait(__it) = &ret_te.kind
            && let ImplTraitTypeExpr { assoc_bounds, .. } = __it.as_ref()
            && let Some((_, _, out_te)) =
                assoc_bounds.iter().find(|(_, aname, _)| aname == "Output")
        {
            let (unify_mod, exp_out) = self.expand_type_alias_for_unify(tpl_mod, out_te.clone());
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
        // Unify future combinator output type params (`TryFutureExt::map_err`, `map_ok`, `FutureExt::map`)
        // against `self.arg_future_output` so closure arguments like `.map_err(|e| e.into())`
        // receive the target `Error`/`Ok` type hint.
        if expected.is_none()
            && let Some(fut_out) = self.arg_future_output
            && matches!(decl.name.as_str(), "map_err" | "map_ok" | "map")
            && let Some(ref ret_te) = decl.ret
            && let TypeExprKind::Path { segs: rsegs, .. } = &ret_te.kind
            && matches!(
                (decl.name.as_str(), rsegs.last().map(String::as_str)),
                ("map_err", Some("MapErr")) | ("map_ok", Some("MapOk")) | ("map", Some("Map"))
            )
            && let Some(closure_ret_name) = decl.generics.iter().find_map(|gp| {
                let GenericParam::Type(__tp) = gp else {
                    return None;
                };
                let TypeGenericParam {
                    fn_bound: Some(fb), ..
                } = __tp.as_ref()
                else {
                    return None;
                };
                let TypeExprKind::Path { segs, args } = &fb.ret.as_deref()?.kind else {
                    return None;
                };
                (segs.len() == 1 && args.is_empty()).then(|| segs[0].clone())
            })
            && !inf_types.contains_key(&closure_ret_name)
        {
            let target_ty = match decl.name.as_str() {
                "map" => Some(fut_out),
                "map_err" => match self.sema.types.get(fut_out) {
                    TypeKind::Enum(et) => et
                        .variants
                        .iter()
                        .find(|v| v.name == "Err" && v.fields.len() == 1)
                        .map(|v| v.fields[0].ty),
                    _ => None,
                },
                "map_ok" => match self.sema.types.get(fut_out) {
                    TypeKind::Enum(et) => et
                        .variants
                        .iter()
                        .find(|v| v.name == "Ok" && v.fields.len() == 1)
                        .map(|v| v.fields[0].ty),
                    _ => None,
                },
                _ => None,
            };
            if let Some(tt) = target_ty
                && !self.sema.types.is_unsized(tt)
            {
                inf_types.insert(closure_ret_name, tt);
            }
        }
        // Do not bind implicitly-`Sized` generic parameters to unsized `dyn Trait`
        // types from speculative return-type `expected` / `arg_future_output` hints
        // (e.g. `add_dyn_device<T: VmmChipsetDevice>` coerced to `Arc<CloseableMutex<dyn ChipsetDevice>>`),
        // nor bind a partial turbofish param (`try_new::<Box<_>>(val)` / `try_new::<Arc<_>>(val)`)
        // to `Box<dyn ...>` / `Arc<dyn ...>` when `param_tes` projects an associated type on `T`.
        inf_types.retain(|k, &mut v| {
            if pre_exp_inf_keys.contains(k) {
                return true;
            }
            // Do not keep a speculative `<I as Trait>::Assoc == concrete` -> `I = concrete`
            // binding from `expected` when `I` only appears inside a qualified assoc projection
            // in `decl.ret` and is directly constrained by a function parameter (e.g.
            // `winnow::token::literal_::<_, _, _, true>(i: &mut I, t: T) -> Result<<I as Stream>::Slice, E>`).
            if let Some(ret_te) = &decl.ret {
                fn mentions_outside_qualified(te: &TypeExpr, ident: &str) -> bool {
                    match &te.kind {
                        TypeExprKind::Qualified(_) => false,
                        TypeExprKind::Path { segs, args } => {
                            (segs.len() == 1 && args.is_empty() && segs[0] == ident)
                                || args.iter().any(|ga| match ga {
                                    GenericArg::Type(t) => mentions_outside_qualified(t, ident),
                                    _ => false,
                                })
                        }
                        TypeExprKind::Ref { inner, .. }
                        | TypeExprKind::Ptr { inner, .. }
                        | TypeExprKind::Slice(inner)
                        | TypeExprKind::Array(inner, _) => mentions_outside_qualified(inner, ident),
                        TypeExprKind::Tuple(es) => {
                            es.iter().any(|e| mentions_outside_qualified(e, ident))
                        }
                        TypeExprKind::FnPtr(__fp) => { let FnPtrTypeExpr { params, ret, .. } = __fp.as_ref();
                            params.iter().any(|p| mentions_outside_qualified(p, ident))
                                || ret
                                    .as_deref()
                                    .is_some_and(|r| mentions_outside_qualified(r, ident))
                        }
                        _ => false,
                    }
                }
                if !mentions_outside_qualified(ret_te, k)
                    && super::super::ast_util::type_expr_mentions_ident(ret_te, k)
                    && param_tes
                        .iter()
                        .any(|pte| super::super::ast_util::type_expr_mentions_ident(pte, k))
                {
                    return false;
                }
            }
            let partial_outer_mismatch = decl
                .generics
                .iter()
                .position(|gp| matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == k }))
                .and_then(|idx| explicit_ty_args.get(idx))
                .and_then(|ga| match ga {
                    GenericArg::Type(te) if type_expr_has_infer(te) => match &te.kind {
                        TypeExprKind::Path { segs, .. } => self
                            .sema
                            .resolve_generic_type_path(segs, self.mod_id)
                            .map(|g| self.unwrap_generic_type_alias(g)),
                        _ => None,
                    },
                    _ => None,
                })
                .is_some_and(|want_gid| {
                    self.sema
                        .mono_type_origin
                        .get(&v)
                        .is_none_or(|&(vg, _)| self.unwrap_generic_type_alias(vg) != want_gid)
                });
            if partial_outer_mismatch {
                return false;
            }
            let inner_is_dyn = self
                .sema
                .box_inner_ty(v)
                .or_else(|| self.sema.rc_inner_ty(v))
                .is_some_and(|in_t| matches!(self.sema.types.get(in_t), TypeKind::DynTrait(_)));
            if inner_is_dyn {
                let has_partial_turbofish = decl
                    .generics
                    .iter()
                    .position(|gp| matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == k }))
                    .and_then(|idx| explicit_ty_args.get(idx))
                    .is_some_and(
                        |ga| matches!(ga, GenericArg::Type(te) if type_expr_has_infer(te)),
                    );
                if has_partial_turbofish {
                    return false;
                }
            }
            if !matches!(self.sema.types.get(v), TypeKind::DynTrait(_)) {
                return true;
            }
            decl.generics.iter().any(|gp| {
                matches!(
                    gp,
                    GenericParam::Type(__tp)
                        if { let TypeGenericParam { name, trait_bounds, .. } = __tp.as_ref(); name == k
                            && trait_bounds
                                .iter()
                                .any(|tb| tb.last().map(String::as_str) == Some("?Sized")) })
            })
        });
        if let Some(fb) = ret_fn_bound {
            let expected_fn_sig: Option<(Vec<TypeId>, Option<TypeId>)> = expected
                .and_then(|et| {
                    let inner = self.sema.types.deref_inner(et).unwrap_or(et);
                    match self.sema.types.get(inner) {
                        TypeKind::DynTrait(dt) => {
                            dt.fn_sig.as_ref().map(|(ps, r)| (ps.clone(), Some(*r)))
                        }
                        TypeKind::FnPtr(fp) => Some((fp.params.clone(), Some(fp.ret))),
                        _ => self
                            .sema
                            .closures
                            .get(&inner)
                            .map(|ci| (ci.params.clone(), Some(ci.ret))),
                    }
                })
                .or_else(|| incoming_closure_sig.clone())
                .or_else(|| self.expected_closure_sig.clone());
            if let Some((ref exp_params, exp_ret)) = expected_fn_sig {
                for (fbp, &ep) in fb.params.iter().zip(exp_params.iter()) {
                    let (umod, ufbp) = self.expand_type_alias_for_unify(tpl_mod, fbp.clone());
                    self.sema.unify_type_expr(
                        &ufbp,
                        ep,
                        &decl.generics,
                        &mut inf_types,
                        &mut inf_consts,
                        umod,
                        self_ty,
                    );
                }
                if let (Some(fbr), Some(er)) = (fb.ret.as_deref(), exp_ret) {
                    let (umod, ufbr) = self.expand_type_alias_for_unify(tpl_mod, fbr.clone());
                    self.sema.unify_type_expr(
                        &ufbr,
                        er,
                        &decl.generics,
                        &mut inf_types,
                        &mut inf_consts,
                        umod,
                        self_ty,
                    );
                }
            }
        }

        if !decl.where_assoc_bounds.is_empty() || !decl.where_trait_bounds.is_empty() {
            self.propagate_where_bounds(
                &decl.where_assoc_bounds,
                &decl.where_trait_bounds,
                &decl.generics,
                tpl_mod,
                self_ty,
                eff_impl_subst,
                &mut inf_types,
                &mut inf_consts,
                false,
            );
        }
        Ok(GenericCallState {
            inf_types,
            inf_consts,
            incoming_closure_ret: incoming_closure_sig.as_ref().and_then(|(_, r)| *r),
            pre_exp_inf_keys,
            try_ok_is_nested_result_closure,
            checked_args: Vec::new(),
            defer_to_b: Vec::new(),
            defer_phase2: Vec::new(),
            outer_rfo: None,
            outer_try_ok: None,
            pending_arg0: None,
        })
    }
}
