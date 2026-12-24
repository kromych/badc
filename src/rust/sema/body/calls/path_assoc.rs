//! Unannotated and partial-turbofish associated-function calls on generic type templates.

use super::*;

impl<'a> BodyChecker<'a> {
    pub(super) fn try_check_generic_assoc_path_call(
        &mut self,
        segs: &[String],
        parent_ty_args: &[GenericArg],
        ty_args: &[GenericArg],
        args: &[Expr],
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<Option<HirExpr>, RustError> {
        // Unannotated (or partial-turbofish `T::<_, _>::f(...)`) associated function
        // on a generic type template.
        let parent_has_infer = parent_ty_args
            .iter()
            .any(|ga| matches!(ga, GenericArg::Type(t) if type_expr_has_infer(t)));
        if segs.len() >= 2
            && (parent_ty_args.is_empty() || parent_has_infer)
            && let Some(gid) = self
                .sema
                .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
        {
            let (eff_gid, prefilled) =
                self.unwrap_generic_type_alias_with_args(gid, parent_ty_args, span)?;
            let fn_name = segs.last().unwrap();
            let mut box_dyn_iter_item: Option<TypeId> = None;
            let eff_expected = if expected.is_none()
                && self.sema.generic_types[eff_gid.0 as usize].name == "Box"
                && fn_name == "into_raw"
                && args.len() == 1
                && let ExprKind::MethodCall(__mc) = &args[0].kind
                && let MethodCallExpr {
                    receiver: coll_recv,
                    method: coll_m,
                    ty_args: coll_ta,
                    args: coll_a,
                    ..
                } = __mc.as_ref()
                && coll_m == "collect"
                && coll_ta.is_empty()
                && coll_a.is_empty()
                && let Some(elem_ty) = self.infer_for_iter_elem_ty(coll_recv, false)
            {
                let sl = self.sema.types.intern_slice(elem_ty);
                Some(self.sema.types.intern_ptr(true, sl))
            } else if self.sema.generic_types[eff_gid.0 as usize].name == "Box"
                && fn_name == "new"
                && args.len() == 1
                && let Some(exp) = expected
                && let Some(box_in) = self.sema.box_inner_ty(exp)
                && let TypeKind::DynTrait(dt) = self.sema.types.get(box_in).clone()
                && Some(TraitId(dt.trait_id as u32)) == self.sema.core_trait_id("iter", "Iterator")
                && let Some(&(_, it_ty)) = dt.assoc_bindings.iter().find(|(n, _)| n == "Item")
            {
                box_dyn_iter_item = Some(it_ty);
                None
            } else if self.sema.generic_types[eff_gid.0 as usize].name == "Box"
                && fn_name == "new"
                && args.len() == 1
                && let Some(exp) = expected
                && let Some(box_in) = self.sema.box_inner_ty(exp)
                && let TypeKind::Slice(elem_ty) = self.sema.types.get(box_in).clone()
                && !self.sema.types.is_unsized(elem_ty)
            {
                let arr_len_opt = match &args[0].kind {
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
                if let Some(n) = arr_len_opt {
                    let arr_ty = self.sema.types.intern_array(elem_ty, n);
                    self.sema
                        .instantiate_generic_type_mono(eff_gid, vec![MonoArg::Type(arr_ty)], span)
                        .ok()
                        .or(expected)
                } else {
                    expected
                }
            } else {
                expected
            };
            if eff_gid != gid
                && parent_ty_args.is_empty()
                && let Some((imp_idx, imp, fdecl, fattrs)) =
                    self.sema.find_generic_impl_for_type_template(gid, fn_name)
            {
                let raw_prefilled =
                    vec![None; self.sema.generic_types[gid.0 as usize].generics.len()];
                return self
                    .call_uninstantiated_assoc_fn(
                        imp_idx,
                        &imp,
                        &fdecl,
                        &fattrs,
                        &raw_prefilled,
                        ty_args,
                        args,
                        eff_expected,
                        span,
                    )
                    .map(Some);
            }
            if let Some(exp_ty) = eff_expected
                && self
                    .sema
                    .mono_type_origin
                    .get(&exp_ty)
                    .is_some_and(|&(og, _)| self.unwrap_generic_type_alias(og) == eff_gid)
                && {
                    self.sema.sync_generic_impl_index();
                    self.sema
                        .generic_impl_by_gid_method
                        .get(&crate::rust::sema::GidNameRef(eff_gid, fn_name))
                        .is_some_and(|cands| cands.len() > 1)
                }
                && let Some((impl_idx, impl_subst, fdecl, fattrs, imp_mod, imp_file)) =
                    self.sema.find_generic_impl_method(exp_ty, fn_name)
                && fdecl.generics.is_empty()
                && !matches!(fdecl.params.first(), Some(FnParam::SelfParam { .. }))
                && fdecl.ret.as_ref().is_some_and(|rt| {
                    matches!(
                        &rt.kind,
                        TypeExprKind::Path { segs: rsegs, args: rargs }
                            if (rsegs.len() == 1 && rsegs[0] == "Self")
                                || (self
                                    .sema
                                    .resolve_generic_type_path(rsegs, imp_mod)
                                    .map(|g| self.unwrap_generic_type_alias(g))
                                    == Some(eff_gid)
                                    && matches!(
                                        &self.sema.generic_impls[impl_idx].block.target.kind,
                                        TypeExprKind::Path { args: targs, .. }
                                            if rargs.len() == targs.len()
                                                && rargs.iter().zip(targs.iter()).all(|(ra, ta)| {
                                                    matches!(
                                                        (ra, ta),
                                                        (
                                                            GenericArg::Type(TypeExpr {
                                                                kind: TypeExprKind::Path { segs: rs, args: rpa },
                                                                ..
                                                            }),
                                                            GenericArg::Type(TypeExpr {
                                                                kind: TypeExprKind::Path { segs: ts, args: tpa },
                                                                ..
                                                            })
                                                        ) if rs == ts && rpa.is_empty() && tpa.is_empty()
                                                    )
                                                })
                                    ))
                    )
                })
            {
                let impl_generics = self.sema.generic_impls[impl_idx].block.generics.clone();
                return self
                    .call_generic_fn_or_method(
                        MonoFnKey::ImplMethod {
                            impl_idx,
                            method_name: fn_name.clone(),
                        },
                        imp_mod,
                        imp_file,
                        Some(exp_ty),
                        &impl_generics,
                        Some(&impl_subst),
                        &fdecl,
                        &fattrs,
                        ty_args,
                        None,
                        args,
                        eff_expected,
                        span,
                    )
                    .map(Some);
            }
            let mut alias_target_rhs: Option<(usize, TypeExpr, SubstEnv)> = None;
            let mut alias_final_subst = SubstEnv::default();
            let alias_arg_heads: Vec<Option<GenericTypeId>> = if eff_gid != gid {
                let mut cur_g = gid;
                let mut last_heads = Vec::new();
                let mut cur_subst = SubstEnv::default();
                for _ in 0..8 {
                    let tpl = self.sema.generic_types[cur_g.0 as usize].clone();
                    let GenericTypeKind::Alias(rhs_te) = &tpl.kind else {
                        break;
                    };
                    let TypeExprKind::Path {
                        segs: asegs,
                        args: aargs,
                    } = &rhs_te.kind
                    else {
                        break;
                    };
                    let Some(next_g) = self.sema.resolve_generic_type_path(asegs, tpl.mod_id)
                    else {
                        break;
                    };
                    if next_g == cur_g {
                        break;
                    }
                    last_heads = aargs
                        .iter()
                        .map(|ga| match ga {
                            GenericArg::Type(TypeExpr {
                                kind: TypeExprKind::Path { segs: s, .. },
                                ..
                            }) => self
                                .sema
                                .resolve_generic_type_path(s, tpl.mod_id)
                                .map(|g| self.unwrap_generic_type_alias(g)),
                            _ => None,
                        })
                        .collect();
                    alias_target_rhs = Some((tpl.mod_id, rhs_te.clone(), cur_subst.clone()));
                    let next_gens = self.sema.generic_types[next_g.0 as usize].generics.clone();
                    let mut next_subst = SubstEnv::default();
                    let saved_s = core::mem::take(&mut self.sema.subst_stack);
                    self.sema.subst_stack.push(cur_subst.clone());
                    for (ngp, aga) in next_gens.iter().zip(aargs.iter()) {
                        if let (GenericParam::Type(__tp), GenericArg::Type(ate)) = (ngp, aga)
                            && let TypeGenericParam { name: ngn, .. } = __tp.as_ref()
                            && let Ok(rt) = self.sema.resolve_type(ate, tpl.mod_id, None)
                        {
                            next_subst.types.insert(ngn.clone(), rt);
                        }
                    }
                    self.sema.subst_stack = saved_s;
                    cur_subst = next_subst;
                    cur_g = next_g;
                }
                alias_final_subst = cur_subst;
                last_heads
            } else {
                Vec::new()
            };
            let mut prefilled = prefilled;
            if eff_gid != gid && !alias_final_subst.types.is_empty() {
                let eff_gens = &self.sema.generic_types[eff_gid.0 as usize].generics;
                for (slot, gp) in prefilled.iter_mut().zip(eff_gens.iter()) {
                    if slot.is_none()
                        && let GenericParam::Type(__tp) = gp
                        && let TypeGenericParam { name, .. } = __tp.as_ref()
                        && let Some(&rt) = alias_final_subst.types.get(name)
                    {
                        *slot = Some(MonoArg::Type(rt));
                    }
                }
            }
            if let Some((imp_idx, imp, fdecl, fattrs)) =
                self.sema.find_generic_impl_for_type_template_prefilled_ex(
                    eff_gid,
                    fn_name,
                    &prefilled,
                    &alias_arg_heads,
                )
            {
                let mut eff_prefilled = prefilled;
                if eff_gid != gid
                    && eff_prefilled.iter().any(Option::is_none)
                    && let Some(exp_ty) = eff_expected
                    && let Some((og, margs)) = self.sema.mono_type_origin.get(&exp_ty).cloned()
                    && self.unwrap_generic_type_alias(og) == eff_gid
                    && margs.len() == eff_prefilled.len()
                    && fdecl.ret.as_ref().is_some_and(|rt| {
                        matches!(
                            &rt.kind,
                            TypeExprKind::Path { segs: rsegs, args: rargs }
                                if (rsegs.len() == 1 && rsegs[0] == "Self")
                                    || self.sema.resolve_generic_type_path(rsegs, imp.mod_id)
                                        == Some(gid)
                                    || (self
                                        .sema
                                        .resolve_generic_type_path(rsegs, imp.mod_id)
                                        .map(|g| self.unwrap_generic_type_alias(g))
                                        == Some(eff_gid)
                                        && matches!(
                                            &imp.block.target.kind,
                                            TypeExprKind::Path { args: targs, .. }
                                                if rargs.len() == targs.len()
                                                    && rargs.iter().zip(targs.iter()).all(|(ra, ta)| {
                                                        matches!(
                                                            (ra, ta),
                                                            (
                                                                GenericArg::Type(TypeExpr {
                                                                    kind: TypeExprKind::Path { segs: rs, args: rpa },
                                                                    ..
                                                                }),
                                                                GenericArg::Type(TypeExpr {
                                                                    kind: TypeExprKind::Path { segs: ts, args: tpa },
                                                                    ..
                                                                })
                                                            ) if rs == ts && rpa.is_empty() && tpa.is_empty()
                                                        )
                                                    })
                                        ))
                        )
                    })
                {
                    for (slot, ma) in eff_prefilled.iter_mut().zip(margs) {
                        if slot.is_none() {
                            *slot = Some(ma);
                        }
                    }
                }
                if eff_expected.is_none()
                    && self.try_ok_hint.is_none()
                    && eff_prefilled.iter().all(Option::is_none)
                    && args.iter().any(super::super::expr_needs_inference_hint)
                {
                    let tpl_gens = self.sema.generic_types[eff_gid.0 as usize].generics.clone();
                    let tpl_mod = self.sema.generic_types[eff_gid.0 as usize].mod_id;
                    if !tpl_gens.is_empty()
                        && tpl_gens.len() == eff_prefilled.len()
                        && tpl_gens.iter().all(|gp| {
                            matches!(
                            gp,
                            GenericParam::Type(__tp) if matches!(__tp.as_ref(), TypeGenericParam {
                                default: Some(_),
                                ..
                            }))
                        })
                    {
                        let mut sub = SubstEnv::default();
                        let mut defaults = Vec::with_capacity(tpl_gens.len());
                        let mut all_def_ok = true;
                        for gp in &tpl_gens {
                            if let GenericParam::Type(__tp) = gp
                                && let TypeGenericParam {
                                    name,
                                    default: Some(def_te),
                                    ..
                                } = __tp.as_ref()
                            {
                                self.sema.push_subst(sub.clone());
                                let rt = self.sema.resolve_type(def_te, tpl_mod, None).ok();
                                self.sema.pop_subst();
                                if let Some(t) = rt {
                                    sub.types.insert(name.clone(), t);
                                    defaults.push(Some(MonoArg::Type(t)));
                                } else {
                                    all_def_ok = false;
                                    break;
                                }
                            } else {
                                all_def_ok = false;
                                break;
                            }
                        }
                        if all_def_ok {
                            eff_prefilled = defaults;
                        }
                    }
                }
                let prev_p0 = box_dyn_iter_item.map(|it| {
                    self.pending_arg0_hint
                        .replace(super::super::PendingArgHint::IterItem(it))
                });
                let prev_al_rhs = self.pending_alias_target_rhs.take();
                self.pending_alias_target_rhs = alias_target_rhs;
                let res = self.call_uninstantiated_assoc_fn(
                    imp_idx,
                    &imp,
                    &fdecl,
                    &fattrs,
                    &eff_prefilled,
                    ty_args,
                    args,
                    eff_expected,
                    span,
                );
                self.pending_alias_target_rhs = prev_al_rhs;
                if let Some(prev) = prev_p0 {
                    self.pending_arg0_hint = prev;
                }
                return res.map(Some);
            }
            // Concrete inherent impl on a specific instantiation of a generic type
            // (e.g. `impl Map<String, Value> { pub fn new() -> Self }`).
            if ty_args.is_empty() {
                let arg0_ty = if fn_name == "from" {
                    args.first().and_then(|a0| self.quick_infer_expr_ty(a0))
                } else {
                    None
                };
                let matching_fids: Vec<FnId> = self
                    .sema
                    .inherent_methods_by_name
                    .get(fn_name)
                    .map(|list| {
                        list.iter()
                            .filter_map(|&(ty_id, fid)| {
                                if self
                                    .sema
                                    .mono_type_origin
                                    .get(&ty_id)
                                    .is_some_and(|(og, _)| *og == eff_gid)
                                    && self.sema.fn_sigs[fid.0 as usize].params.len() == args.len()
                                    && (fn_name != "from"
                                        || arg0_ty.is_some_and(|at| {
                                            at == self.sema.fn_sigs[fid.0 as usize].params[0]
                                        }))
                                {
                                    Some(fid)
                                } else {
                                    None
                                }
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                if matching_fids.len() == 1 {
                    return self
                        .call_concrete_fn(matching_fids[0], args, span)
                        .map(Some);
                }
            }
            // Unique concrete trait impl on a specific instantiation of a generic type
            // (e.g. `Vec::from_os_string(...)` via `impl ByteVec for Vec<u8>`).
            // Only fire when there is literally one trait impl for `(eff_gid, fn_name)`
            // total (no competing generic impls like `From<[T; N]>`).
            {
                self.sema.sync_trait_impl_index();
                let cand_idxs = self
                    .sema
                    .trait_impl_by_generic_target
                    .get(&(eff_gid, fn_name.clone()))
                    .cloned()
                    .unwrap_or_default();
                if cand_idxs.len() == 1 {
                    let ti_idx = cand_idxs[0];
                    let (rt_opt, is_concrete) = {
                        let imp = &self.sema.trait_impls[ti_idx];
                        (imp.resolved_target, imp.block.generics.is_empty())
                    };
                    if is_concrete
                        && let Some(target_ty) = rt_opt
                        && let Some((fdecl, fattrs, fn_mod, fn_file)) =
                            self.sema.lookup_trait_impl_or_default_method(
                                &self.sema.trait_impls[ti_idx],
                                fn_name,
                            )
                        && !matches!(fdecl.params.first(), Some(FnParam::SelfParam { .. }))
                        && fdecl.params.len() == args.len()
                    {
                        let impl_generics = self.sema.trait_impls[ti_idx].block.generics.clone();
                        let empty_subst = SubstEnv::default();
                        return self
                            .call_generic_fn_or_method(
                                MonoFnKey::TraitMethod {
                                    impl_idx: ti_idx,
                                    method_name: fn_name.clone(),
                                },
                                fn_mod,
                                fn_file,
                                Some(target_ty),
                                &impl_generics,
                                Some(&empty_subst),
                                &fdecl,
                                &fattrs,
                                ty_args,
                                None,
                                args,
                                expected,
                                span,
                            )
                            .map(Some);
                    }
                }
                // Generic trait impl on an uninstantiated generic type
                // (e.g. `u8x32::from_slice(simd, slice)` via
                // `impl<S: Simd> SimdBase<u8, S> for u8x32<S>`).
                let mut matched_gen_ti = None;
                let mut gen_ti_ambig = false;
                for &ti_idx in if matches!(
                    fn_name.as_str(),
                    "from" | "try_from" | "default" | "from_iter"
                ) {
                    &[][..]
                } else {
                    cand_idxs.as_slice()
                } {
                    let (imp_mod, imp_gens, imp_target) = {
                        let imp = &self.sema.trait_impls[ti_idx];
                        if imp.block.generics.is_empty() {
                            continue;
                        }
                        (
                            imp.mod_id,
                            imp.block.generics.clone(),
                            imp.block.target.clone(),
                        )
                    };
                    let Some((fdecl, fattrs, fn_mod, fn_file)) =
                        self.sema.lookup_trait_impl_or_default_method(
                            &self.sema.trait_impls[ti_idx],
                            fn_name,
                        )
                    else {
                        continue;
                    };
                    if matches!(fdecl.params.first(), Some(FnParam::SelfParam { .. }))
                        || fdecl.params.len() != args.len()
                    {
                        continue;
                    }
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    if let TypeExprKind::Path { args: targs, .. } = &imp_target.kind {
                        for (ta, pf_opt) in targs.iter().zip(prefilled.iter()) {
                            if let (GenericArg::Type(te), Some(MonoArg::Type(ty))) = (ta, pf_opt) {
                                self.sema.unify_type_expr(
                                    te, *ty, &imp_gens, &mut inf_t, &mut inf_c, imp_mod, None,
                                );
                            }
                        }
                    }
                    for (a, fp) in args.iter().zip(fdecl.params.iter()) {
                        if let FnParam::Typed { ty: pte, .. } = fp
                            && let Some(aty) = self.quick_infer_expr_ty(a)
                        {
                            let rep =
                                super::super::ast_util::replace_self_type_expr(pte, &imp_target);
                            self.sema.unify_type_expr(
                                &rep, aty, &imp_gens, &mut inf_t, &mut inf_c, fn_mod, None,
                            );
                        }
                    }
                    if let Some(exp_ty) = expected
                        && let Some(ref ret_te) = fdecl.ret
                    {
                        let rep =
                            super::super::ast_util::replace_self_type_expr(ret_te, &imp_target);
                        self.sema.unify_type_expr(
                            &rep, exp_ty, &imp_gens, &mut inf_t, &mut inf_c, fn_mod, None,
                        );
                    }
                    if (!inf_t.is_empty() || !inf_c.is_empty())
                        && let Some(target_ty) =
                            self.try_resolve_under(&imp_target, imp_mod, None, None, &inf_t, &inf_c)
                        && let Some(imp_subst) =
                            self.sema
                                .match_impl_target(&imp_gens, &imp_target, target_ty, imp_mod)
                    {
                        let bounds_ok = self.sema.satisfies_subst_bounds_for_self(
                            &imp_subst,
                            &imp_gens,
                            imp_mod,
                            Some(target_ty),
                            0,
                        );
                        if !bounds_ok {
                            continue;
                        }
                        let mut params_ok = true;
                        for (a, fp) in args.iter().zip(fdecl.params.iter()) {
                            if let FnParam::Typed { ty: pte, .. } = fp
                                && let Some(rpty) = self.try_resolve_under(
                                    pte,
                                    fn_mod,
                                    Some(target_ty),
                                    Some(&imp_subst),
                                    &inf_t,
                                    &inf_c,
                                )
                            {
                                if let Some(aty) = self.quick_infer_expr_ty(a) {
                                    let compat = rpty == aty
                                        || match (
                                            self.sema.types.get(rpty),
                                            self.sema.types.get(aty),
                                        ) {
                                            (
                                                TypeKind::Ref {
                                                    mutable: rm,
                                                    inner: ri,
                                                },
                                                TypeKind::Ref {
                                                    mutable: am,
                                                    inner: ai,
                                                },
                                            ) if (!rm || *am) => {
                                                ri == ai
                                                    || matches!(
                                                        (
                                                            self.sema.types.get(*ri),
                                                            self.sema.types.get(*ai)
                                                        ),
                                                        (
                                                            TypeKind::Slice(re),
                                                            TypeKind::Array { elem: ae, .. }
                                                        ) if re == ae
                                                    )
                                                    || matches!(
                                                        self.sema.types.get(*ri),
                                                        TypeKind::Slice(re) if self.sema.vec_elem_ty(*ai) == Some(*re)
                                                    )
                                                    || (*ri == TY_STR
                                                        && self.sema.is_string_ty(*ai))
                                            }
                                            _ => false,
                                        };
                                    if !compat {
                                        params_ok = false;
                                        break;
                                    }
                                } else if let ExprKind::Call { callee, .. } = &a.kind
                                    && let ExprKind::Path { segs, .. } = &callee.kind
                                    && segs.last().map(String::as_str) == Some("from_fn")
                                    && !matches!(self.sema.types.get(rpty), TypeKind::Array { .. })
                                {
                                    params_ok = false;
                                    break;
                                }
                            }
                        }
                        if !params_ok {
                            continue;
                        }
                        if matched_gen_ti.is_some() {
                            gen_ti_ambig = true;
                            break;
                        }
                        matched_gen_ti = Some((
                            ti_idx, target_ty, imp_gens, imp_subst, fdecl, fattrs, fn_mod, fn_file,
                        ));
                    }
                }
                if !gen_ti_ambig
                    && let Some((
                        ti_idx,
                        target_ty,
                        imp_gens,
                        imp_subst,
                        fdecl,
                        fattrs,
                        fn_mod,
                        fn_file,
                    )) = matched_gen_ti
                {
                    return self
                        .call_generic_fn_or_method(
                            MonoFnKey::TraitMethod {
                                impl_idx: ti_idx,
                                method_name: fn_name.clone(),
                            },
                            fn_mod,
                            fn_file,
                            Some(target_ty),
                            &imp_gens,
                            Some(&imp_subst),
                            &fdecl,
                            &fattrs,
                            ty_args,
                            None,
                            args,
                            expected,
                            span,
                        )
                        .map(Some);
                }
            }
            let exp_is_dyn_smart_from = fn_name == "from"
                && args.len() == 1
                && expected.is_some_and(|exp| {
                    self.sema
                        .rc_inner_ty(exp)
                        .or_else(|| self.sema.box_inner_ty(exp))
                        .is_some_and(|ri| matches!(self.sema.types.get(ri), TypeKind::DynTrait(_)))
                });
            let cand_exp = expected.or(self.try_ok_hint).and_then(|exp| {
                let matches_gid = |t: TypeId| {
                    self.sema
                        .mono_type_origin
                        .get(&t)
                        .is_some_and(|(og, _)| self.unwrap_generic_type_alias(*og) == eff_gid)
                };
                if matches_gid(exp) {
                    return Some(exp);
                }
                if let Some(d) = self.sema.types.deref_inner(exp)
                    && matches_gid(d)
                {
                    return Some(d);
                }
                if let TypeKind::Enum(et) = self.sema.types.get(exp).clone()
                    && let Some(v) = et
                        .variants
                        .iter()
                        .find(|v| matches!(v.name.as_str(), "Some" | "Ok") && v.fields.len() == 1)
                {
                    let inner_t = v.fields[0].ty;
                    if matches_gid(inner_t) {
                        return Some(inner_t);
                    }
                    if let Some(d) = self.sema.types.deref_inner(inner_t)
                        && matches_gid(d)
                    {
                        return Some(d);
                    }
                }
                None
            });
            let default_target_gid = {
                let has_all_defs = |g: GenericTypeId| {
                    let gens = &self.sema.generic_types[g.0 as usize].generics;
                    !gens.is_empty()
                        && gens.iter().all(|gp| {
                            matches!(
                            gp,
                            GenericParam::Type(__tp) if matches!(__tp.as_ref(), TypeGenericParam {
                                default: Some(_),
                                ..
                            }))
                        })
                };
                if has_all_defs(gid) {
                    Some(gid)
                } else if eff_gid != gid && has_all_defs(eff_gid) {
                    Some(eff_gid)
                } else {
                    None
                }
            };
            let all_params_have_defaults = default_target_gid.is_some();
            if let Some(exp) = cand_exp {
                let mut found_trait_m = None;
                let has_untyped_closure_arg = args.iter().any(|a| {
                    matches!(
                        &a.kind,
                        ExprKind::Closure { params, .. }
                            if params
                                .iter()
                                .any(|p| p.ty.as_ref().is_none_or(type_expr_has_infer))
                    )
                });
                let mut skip_untyped_from_fallback = false;
                let mut checked_hargs_exp: Option<Vec<HirExpr>> = None;
                if !args.is_empty() && !has_untyped_closure_arg {
                    let mut checked_hargs = Vec::with_capacity(args.len());
                    let mut arg_tys = Vec::with_capacity(args.len());
                    let mut all_ok = true;
                    for a in args {
                        if fn_name == "from"
                            && args.len() == 1
                            && matches!(&a.kind, ExprKind::Array(es) if es.is_empty())
                        {
                            all_ok = false;
                            break;
                        }
                        let arg_exp = if fn_name == "from"
                            && args.len() == 1
                            && let ExprKind::Array(es) = &a.kind
                            && !es.is_empty()
                            && let Some(ve) = self.sema.vec_elem_ty(exp)
                        {
                            Some(self.sema.types.intern_array(ve, es.len() as u64))
                        } else {
                            None
                        };
                        if let Ok(ha) = self.check_expr(a, arg_exp) {
                            arg_tys.push(ha.ty);
                            checked_hargs.push(ha);
                        } else {
                            all_ok = false;
                            break;
                        }
                    }
                    if !all_ok
                        && fn_name == "from"
                        && args.len() == 1
                        && let Some(from_tid) = self.sema.core_trait_id("convert", "From")
                    {
                        self.sema.sync_trait_impl_index();
                        let cands = self.sema.collect_trait_impl_candidates(from_tid, exp);
                        for imp_idx in cands {
                            let (rt, imp_mod, blk) = {
                                let imp = &self.sema.trait_impls[imp_idx];
                                (
                                    imp.resolved_target,
                                    imp.mod_id,
                                    alloc::rc::Rc::clone(&imp.block),
                                )
                            };
                            if rt.is_some() && rt != Some(exp) {
                                continue;
                            }
                            if matches!(
                                &blk.target.kind,
                                TypeExprKind::Path { segs, args }
                                    if segs.len() == 1 && args.is_empty()
                            ) {
                                continue;
                            }
                            let Some((_, ref targs)) = blk.trait_path else {
                                continue;
                            };
                            let Some(GenericArg::Type(src_te)) = targs.first() else {
                                continue;
                            };
                            let Some(sub) = self.sema.match_impl_target_with_trait_args_where(
                                &blk.generics,
                                &blk.target,
                                exp,
                                Some(from_tid),
                                targs,
                                &[],
                                &blk.where_assoc_bounds,
                                &blk.where_trait_bounds,
                                imp_mod,
                                true,
                            ) else {
                                continue;
                            };
                            self.sema.push_subst(sub);
                            let src_opt = self
                                .sema
                                .resolve_type(src_te, imp_mod, Some(exp))
                                .ok()
                                .or_else(|| {
                                    let TypeExprKind::Array(elem, _) = &src_te.kind else {
                                        return None;
                                    };
                                    let arr_len = match &args[0].kind {
                                        ExprKind::Array(es) => Some(es.len() as u64),
                                        ExprKind::ArrayRepeat { count, .. } => self
                                            .sema
                                            .eval_const_expr(
                                                count,
                                                Some(TY_USIZE),
                                                self.mod_id,
                                                self.self_ty,
                                            )
                                            .ok()
                                            .and_then(|(cv, _)| cv.as_i128())
                                            .filter(|&n| n >= 0)
                                            .map(|n| n as u64),
                                        _ => None,
                                    }?;
                                    let elem_ty =
                                        self.sema.resolve_type(elem, imp_mod, Some(exp)).ok()?;
                                    Some(self.sema.types.intern_array(elem_ty, arr_len))
                                });
                            self.sema.pop_subst();
                            if let Some(src_ty) = src_opt
                                && src_ty != exp
                                && let Ok(ha) = self.check_expr(&args[0], Some(src_ty))
                            {
                                arg_tys.clear();
                                checked_hargs.clear();
                                arg_tys.push(ha.ty);
                                checked_hargs.push(ha);
                                all_ok = true;
                                break;
                            }
                        }
                    }
                    if all_ok {
                        found_trait_m = self
                            .sema
                            .find_trait_impl_method_with_trait_args(exp, fn_name, None, &arg_tys);
                        if let Some((imp_i, _, ref fd, ..)) = found_trait_m
                            && arg_tys.len() == fd.params.len()
                        {
                            let imp_targs = self.sema.trait_impls[imp_i]
                                .block
                                .trait_path
                                .as_ref()
                                .map(|(_, ta)| ta.clone())
                                .unwrap_or_default();
                            let mut peeled_tys = arg_tys.clone();
                            let mut any_peeled = false;
                            for (ai, p) in fd.params.iter().enumerate() {
                                if let FnParam::Typed { ty: pte, .. } = p
                                    && let TypeExprKind::Ref { inner: pin, .. } = &pte.kind
                                    && let TypeExprKind::Path {
                                        segs: psegs,
                                        args: pargs,
                                    } = &pin.kind
                                    && psegs.len() == 1
                                    && pargs.is_empty()
                                    && let Some(GenericArg::Type(TypeExpr {
                                        kind:
                                            TypeExprKind::Path {
                                                segs: tsegs,
                                                args: tga,
                                            },
                                        ..
                                    })) = imp_targs.get(ai)
                                    && tsegs.len() == 1
                                    && tga.is_empty()
                                    && tsegs[0] == psegs[0]
                                    && let TypeKind::Ref { inner: c_in, .. } =
                                        *self.sema.types.get(arg_tys[ai])
                                {
                                    peeled_tys[ai] = c_in;
                                    any_peeled = true;
                                }
                            }
                            if any_peeled
                                && let Some(better) =
                                    self.sema.find_trait_impl_method_with_trait_args(
                                        exp,
                                        fn_name,
                                        None,
                                        &peeled_tys,
                                    )
                            {
                                found_trait_m = Some(better);
                            }
                        }
                        if found_trait_m.is_some() {
                            checked_hargs_exp = Some(checked_hargs);
                        }
                        if found_trait_m.is_none()
                            && fn_name == "from"
                            && all_params_have_defaults
                            && parent_ty_args.is_empty()
                        {
                            skip_untyped_from_fallback = true;
                        }
                    }
                }
                if found_trait_m.is_none() && !skip_untyped_from_fallback && !exp_is_dyn_smart_from
                {
                    found_trait_m = self.sema.find_trait_impl_method(exp, fn_name, None);
                }
                if let Some((impl_idx, mut impl_subst, fdecl, fattrs, fn_mod, fn_file)) =
                    found_trait_m
                {
                    let impl_generics = self.sema.trait_impls[impl_idx].block.generics.clone();
                    if fdecl.generics.is_empty()
                        && ty_args.is_empty()
                        && let Some(checked_hargs) = checked_hargs_exp
                        && checked_hargs.len() == fdecl.params.len()
                    {
                        let imp_clone = self.sema.trait_impls[impl_idx].clone();
                        self.sema
                            .bind_trait_impl_type_args(&imp_clone, exp, &mut impl_subst);
                        let mut mono_args = Vec::with_capacity(impl_generics.len());
                        let mut bound_all = true;
                        for gp in &impl_generics {
                            match gp {
                                GenericParam::Type(__tp) => {
                                    let TypeGenericParam { name, .. } = __tp.as_ref();
                                    if let Some(&tid) = impl_subst.types.get(name) {
                                        mono_args.push(MonoArg::Type(tid));
                                    } else {
                                        bound_all = false;
                                        break;
                                    }
                                }
                                GenericParam::Const(__cp) => {
                                    let ConstGenericParam { name, .. } = __cp.as_ref();
                                    if let Some(&(val, _)) = impl_subst.consts.get(name) {
                                        mono_args.push(MonoArg::Const(val));
                                    } else {
                                        bound_all = false;
                                        break;
                                    }
                                }
                            }
                        }
                        if bound_all {
                            let fid = self.sema.instantiate_mono_fn(
                                MonoFnKey::TraitMethod {
                                    impl_idx,
                                    method_name: fn_name.clone(),
                                },
                                mono_args,
                                fn_mod,
                                fn_file,
                                Some(exp),
                                &fdecl,
                                &fattrs,
                                impl_subst,
                                span,
                            )?;
                            self.sema.ensure_rpit_fn_checked(fid)?;
                            let ret_ty = self.sema.fn_sigs[fid.0 as usize].ret;
                            let sig_params = self.sema.fn_sigs[fid.0 as usize].params.clone();
                            let mut coerced_hargs = Vec::with_capacity(checked_hargs.len());
                            for (ha, &pty) in checked_hargs.into_iter().zip(sig_params.iter()) {
                                coerced_hargs.push(self.coerce_expr(ha, pty)?);
                            }
                            return Ok(Some(HirExpr {
                                kind: HirExprKind::CallDirect {
                                    callee: fid,
                                    args: coerced_hargs,
                                },
                                ty: ret_ty,
                                span,
                            }));
                        }
                    }
                    return self
                        .call_generic_fn_or_method(
                            MonoFnKey::TraitMethod {
                                impl_idx,
                                method_name: fn_name.clone(),
                            },
                            fn_mod,
                            fn_file,
                            Some(exp),
                            &impl_generics,
                            Some(&impl_subst),
                            &fdecl,
                            &fattrs,
                            ty_args,
                            None,
                            args,
                            expected,
                            span,
                        )
                        .map(Some);
                }
            }
            // Unannotated trait associated function on a generic type template,
            // e.g. `VecDeque::from([1, 2, 3])`, `BinaryHeap::from(v)`,
            // `Format::default()` (all params have defaults), or
            // `Arc::new_cyclic_builder()` with expected return type.
            if !args.is_empty() || expected.is_some() || all_params_have_defaults {
                let exp_matches_gid_ty = expected.filter(|&exp_ty| {
                    self.sema
                        .mono_type_origin
                        .get(&exp_ty)
                        .is_some_and(|(og, _)| self.unwrap_generic_type_alias(*og) == eff_gid)
                });
                if let Some(target_ty) = exp_matches_gid_ty
                    && fn_name == "from"
                    && args.len() == 1
                    && let ExprKind::Call {
                        callee: inner_callee,
                        ..
                    } = &args[0].kind
                    && let ExprKind::Path {
                        segs: isegs,
                        args: __pa,
                    } = &inner_callee.kind
                    && isegs.len() >= 2
                    && __pa.parent_ty_args().is_empty()
                    && __pa.ty_args().is_empty()
                    && isegs.last().map(String::as_str) == Some("from")
                    && let Some(inner_gid) = self
                        .sema
                        .resolve_generic_type_path(&isegs[..isegs.len() - 1], self.mod_id)
                        .map(|g| self.unwrap_generic_type_alias(g))
                    && let Some(from_tid) = self.sema.core_trait_id("convert", "From")
                {
                    let mut uniq_src: Option<TypeId> = None;
                    let mut multi_src = false;
                    self.sema.sync_trait_impl_index();
                    for imp_idx in self.sema.collect_trait_impl_candidates(from_tid, target_ty) {
                        let (rt, imp_mod, blk) = {
                            let imp = &self.sema.trait_impls[imp_idx];
                            (
                                imp.resolved_target,
                                imp.mod_id,
                                alloc::rc::Rc::clone(&imp.block),
                            )
                        };
                        let Some((_, targs)) = &blk.trait_path else {
                            continue;
                        };
                        let Some(GenericArg::Type(src_te)) = targs.first() else {
                            continue;
                        };
                        let sub_opt = if rt == Some(target_ty) {
                            Some(SubstEnv::default())
                        } else if rt.is_none() {
                            self.sema.match_impl_target(
                                &blk.generics,
                                &blk.target,
                                target_ty,
                                imp_mod,
                            )
                        } else {
                            None
                        };
                        let Some(sub) = sub_opt else {
                            continue;
                        };
                        self.sema.push_subst(sub);
                        let src_ty_opt = self
                            .sema
                            .resolve_type(src_te, imp_mod, Some(target_ty))
                            .ok();
                        self.sema.pop_subst();
                        if let Some(src_ty) = src_ty_opt
                            && self
                                .sema
                                .mono_type_origin
                                .get(&src_ty)
                                .is_some_and(|(og, _)| {
                                    self.unwrap_generic_type_alias(*og) == inner_gid
                                })
                        {
                            if uniq_src.is_some_and(|prev| prev != src_ty) {
                                multi_src = true;
                                break;
                            }
                            uniq_src = Some(src_ty);
                        }
                    }
                    if !multi_src
                        && let Some(src_ty) = uniq_src
                        && let Some((impl_idx, impl_subst, fdecl, fattrs, fn_mod, fn_file)) =
                            self.sema.find_trait_impl_method_with_trait_args(
                                target_ty,
                                "from",
                                Some(from_tid),
                                &[src_ty],
                            )
                        && fdecl.params.len() == 1
                    {
                        let ha = self.check_expr(&args[0], Some(src_ty))?;
                        let fid = self.instantiate_trait_method_direct(
                            impl_idx, impl_subst, &fdecl, &fattrs, fn_mod, fn_file, target_ty,
                            "from", span,
                        )?;
                        let sig = self.sema.fn_sigs[fid.0 as usize].clone();
                        let harg = self.coerce_expr(ha, sig.params[0])?;
                        return Ok(Some(HirExpr {
                            kind: HirExprKind::CallDirect {
                                callee: fid,
                                args: vec![harg],
                            },
                            ty: sig.ret,
                            span,
                        }));
                    }
                }
                let mut checked_hargs = Vec::with_capacity(args.len());
                let mut arg_tys = Vec::with_capacity(args.len());
                let mut all_ok = true;
                for a in args {
                    if let Ok(ha) = self.check_expr(a, None) {
                        arg_tys.push(ha.ty);
                        checked_hargs.push(ha);
                    } else {
                        all_ok = false;
                        break;
                    }
                }
                if !all_ok {
                    let inferred_target_ty = exp_matches_gid_ty.or_else(|| {
                        if !parent_ty_args.is_empty() || args.len() != 1 {
                            return None;
                        }
                        let ExprKind::MethodCall(__mc) = &args[0].kind else {
                            return None;
                        };
                        let MethodCallExpr {
                            receiver: mrecv,
                            method: mmeth,
                            args: margs,
                            ..
                        } = __mc.as_ref();
                        if mmeth != "bitcast" || !margs.is_empty() {
                            return None;
                        }
                        let rty = self.quick_infer_expr_ty(mrecv)?;
                        let (_, rmargs) = self.sema.mono_type_origin.get(&rty).cloned()?;
                        if rmargs.len()
                            != self.sema.generic_types[eff_gid.0 as usize].generics.len()
                        {
                            return None;
                        }
                        self.sema
                            .instantiate_generic_type_mono(eff_gid, rmargs, span)
                            .ok()
                    });
                    if let Some(target_ty) = inferred_target_ty
                        && let Some((impl_idx, impl_subst, fdecl, fattrs, fn_mod, fn_file)) =
                            self.sema.find_trait_impl_method(target_ty, fn_name, None)
                        && !matches!(fdecl.params.first(), Some(FnParam::SelfParam { .. }))
                        && fdecl.params.len() == args.len()
                    {
                        let impl_generics = self.sema.trait_impls[impl_idx].block.generics.clone();
                        return self
                            .call_generic_fn_or_method(
                                MonoFnKey::TraitMethod {
                                    impl_idx,
                                    method_name: fn_name.clone(),
                                },
                                fn_mod,
                                fn_file,
                                Some(target_ty),
                                &impl_generics,
                                Some(&impl_subst),
                                &fdecl,
                                &fattrs,
                                ty_args,
                                None,
                                args,
                                expected,
                                span,
                            )
                            .map(Some);
                    }
                }
                if all_ok {
                    if let Some(def_gid) = default_target_gid
                        && parent_ty_args.is_empty()
                        && !arg_tys.is_empty()
                    {
                        let tpl_gens = self.sema.generic_types[def_gid.0 as usize].generics.clone();
                        let tpl_mod = self.sema.generic_types[def_gid.0 as usize].mod_id;
                        let mut sub = SubstEnv::default();
                        let mut def_args = Vec::with_capacity(tpl_gens.len());
                        let mut def_ok = true;
                        for gp in &tpl_gens {
                            if let GenericParam::Type(__tp) = gp
                                && let TypeGenericParam {
                                    name,
                                    default: Some(def_te),
                                    ..
                                } = __tp.as_ref()
                            {
                                self.sema.push_subst(sub.clone());
                                let rt = self.sema.resolve_type(def_te, tpl_mod, None).ok();
                                self.sema.pop_subst();
                                if let Some(t) = rt {
                                    sub.types.insert(name.clone(), t);
                                    def_args.push(MonoArg::Type(t));
                                } else {
                                    def_ok = false;
                                    break;
                                }
                            } else {
                                def_ok = false;
                                break;
                            }
                        }
                        if def_ok {
                            let def_ty_res = self
                                .sema
                                .instantiate_generic_type_mono(def_gid, def_args, span);
                            if let Ok(def_ty) = def_ty_res
                                && let Some((
                                    impl_idx,
                                    mut impl_subst,
                                    fdecl,
                                    fattrs,
                                    fn_mod,
                                    fn_file,
                                )) = self.sema.find_trait_impl_method_with_trait_args(
                                    def_ty, fn_name, None, &arg_tys,
                                )
                            {
                                let impl_generics =
                                    self.sema.trait_impls[impl_idx].block.generics.clone();
                                if fdecl.generics.is_empty()
                                    && ty_args.is_empty()
                                    && checked_hargs.len() == fdecl.params.len()
                                {
                                    let imp_clone = self.sema.trait_impls[impl_idx].clone();
                                    self.sema.bind_trait_impl_type_args(
                                        &imp_clone,
                                        def_ty,
                                        &mut impl_subst,
                                    );
                                    let mut mono_args = Vec::with_capacity(impl_generics.len());
                                    let mut bound_all = true;
                                    for gp in &impl_generics {
                                        match gp {
                                            GenericParam::Type(__tp) => {
                                                let TypeGenericParam { name, .. } = __tp.as_ref();
                                                if let Some(&tid) = impl_subst.types.get(name) {
                                                    mono_args.push(MonoArg::Type(tid));
                                                } else {
                                                    bound_all = false;
                                                    break;
                                                }
                                            }
                                            GenericParam::Const(__cp) => {
                                                let ConstGenericParam { name, .. } = __cp.as_ref();
                                                if let Some(&(val, _)) = impl_subst.consts.get(name)
                                                {
                                                    mono_args.push(MonoArg::Const(val));
                                                } else {
                                                    bound_all = false;
                                                    break;
                                                }
                                            }
                                        }
                                    }
                                    if bound_all {
                                        let fid = self.sema.instantiate_mono_fn(
                                            MonoFnKey::TraitMethod {
                                                impl_idx,
                                                method_name: fn_name.clone(),
                                            },
                                            mono_args,
                                            fn_mod,
                                            fn_file,
                                            Some(def_ty),
                                            &fdecl,
                                            &fattrs,
                                            impl_subst,
                                            span,
                                        )?;
                                        self.sema.ensure_rpit_fn_checked(fid)?;
                                        let ret_ty = self.sema.fn_sigs[fid.0 as usize].ret;
                                        let sig_params =
                                            self.sema.fn_sigs[fid.0 as usize].params.clone();
                                        let mut coerced_hargs =
                                            Vec::with_capacity(checked_hargs.len());
                                        for (ha, &pty) in
                                            checked_hargs.into_iter().zip(sig_params.iter())
                                        {
                                            coerced_hargs.push(self.coerce_expr(ha, pty)?);
                                        }
                                        return Ok(Some(HirExpr {
                                            kind: HirExprKind::CallDirect {
                                                callee: fid,
                                                args: coerced_hargs,
                                            },
                                            ty: ret_ty,
                                            span,
                                        }));
                                    }
                                }
                                return self
                                    .call_generic_fn_or_method(
                                        MonoFnKey::TraitMethod {
                                            impl_idx,
                                            method_name: fn_name.clone(),
                                        },
                                        fn_mod,
                                        fn_file,
                                        Some(def_ty),
                                        &impl_generics,
                                        Some(&impl_subst),
                                        &fdecl,
                                        &fattrs,
                                        ty_args,
                                        None,
                                        args,
                                        expected,
                                        span,
                                    )
                                    .map(Some);
                            }
                        }
                    }
                    self.sema.sync_trait_impl_index();
                    let mut cand_idxs: Vec<usize> = self
                        .sema
                        .trait_impl_by_generic_target
                        .get(&(eff_gid, String::from(fn_name)))
                        .cloned()
                        .unwrap_or_default();
                    // Try concrete trait impls (e.g. `impl From<&Path> for Arc<Path>`,
                    // `impl From<&str> for Arc<str>`) before generic blanket-like impls
                    // (e.g. `impl<T> From<T> for Arc<T>`).
                    cand_idxs.sort_by_key(|&idx| {
                        usize::from(!self.sema.trait_impls[idx].block.generics.is_empty())
                    });
                    for impl_idx in cand_idxs {
                        let imp = self.sema.trait_impls[impl_idx].clone();
                        let Some((fdecl, fattrs, fn_mod, fn_file)) =
                            self.sema.lookup_trait_impl_or_default_method(&imp, fn_name)
                        else {
                            continue;
                        };
                        let has_self =
                            matches!(fdecl.params.first(), Some(FnParam::SelfParam { .. }));
                        if fdecl.params.len() != arg_tys.len()
                            || fdecl
                                .params
                                .iter()
                                .skip(1)
                                .any(|p| matches!(p, FnParam::SelfParam { .. }))
                        {
                            continue;
                        }
                        let mut inf_types = BTreeMap::new();
                        let mut inf_consts = BTreeMap::new();
                        let mut combined_gens = imp.block.generics.clone();
                        combined_gens.extend(fdecl.generics.iter().cloned());
                        if !parent_ty_args.is_empty()
                            && let TypeExprKind::Path {
                                args: imp_targs, ..
                            } = &imp.block.target.kind
                        {
                            for (ita, pta) in imp_targs.iter().zip(parent_ty_args.iter()) {
                                if let (GenericArg::Type(ite), GenericArg::Type(pte)) = (ita, pta)
                                    && !type_expr_has_infer(pte)
                                    && let Ok(cty) =
                                        self.sema.resolve_type(pte, self.mod_id, self.self_ty)
                                {
                                    self.sema.unify_type_expr(
                                        ite,
                                        cty,
                                        &combined_gens,
                                        &mut inf_types,
                                        &mut inf_consts,
                                        imp.mod_id,
                                        None,
                                    );
                                }
                            }
                        }
                        if !prefilled.is_empty()
                            && let TypeExprKind::Path {
                                args: imp_targs, ..
                            } = &imp.block.target.kind
                        {
                            for (ita, pre_opt) in imp_targs.iter().zip(prefilled.iter()) {
                                match pre_opt {
                                    Some(MonoArg::Type(cty)) => {
                                        if let GenericArg::Type(ite) = ita {
                                            self.sema.unify_type_expr(
                                                ite,
                                                *cty,
                                                &combined_gens,
                                                &mut inf_types,
                                                &mut inf_consts,
                                                imp.mod_id,
                                                None,
                                            );
                                        }
                                    }
                                    Some(MonoArg::Const(cv)) => {
                                        if let GenericArg::Type(TypeExpr {
                                            kind: TypeExprKind::Path { segs, args },
                                            ..
                                        }) = ita
                                            && segs.len() == 1
                                            && args.is_empty()
                                        {
                                            inf_consts
                                                .entry(segs[0].clone())
                                                .or_insert((*cv, TY_USIZE));
                                        }
                                    }
                                    None => {}
                                }
                            }
                        }
                        if !exp_is_dyn_smart_from
                            && let (Some(exp_ty), Some(ret_te)) = (expected, &fdecl.ret)
                            && !crate::rust::sema::type_expr_has_impl_trait(ret_te)
                        {
                            let ret_replaced = super::super::ast_util::replace_self_type_expr(
                                ret_te,
                                &imp.block.target,
                            );
                            self.sema.unify_type_expr(
                                &ret_replaced,
                                exp_ty,
                                &combined_gens,
                                &mut inf_types,
                                &mut inf_consts,
                                fn_mod,
                                None,
                            );
                        }
                        for (p, &aty) in fdecl.params.iter().zip(arg_tys.iter()) {
                            if let FnParam::SelfParam { is_ref, .. } = p {
                                let self_cand = if *is_ref {
                                    self.sema.types.deref_inner(aty).unwrap_or(aty)
                                } else {
                                    aty
                                };
                                self.sema.unify_type_expr(
                                    &imp.block.target,
                                    self_cand,
                                    &combined_gens,
                                    &mut inf_types,
                                    &mut inf_consts,
                                    imp.mod_id,
                                    None,
                                );
                            } else if let FnParam::Typed { ty: pte, .. } = p {
                                let before = inf_types.len();
                                self.sema.unify_type_expr(
                                    pte,
                                    aty,
                                    &combined_gens,
                                    &mut inf_types,
                                    &mut inf_consts,
                                    imp.mod_id,
                                    None,
                                );
                                if inf_types.len() == before
                                    && let TypeExprKind::Ref { inner: p_in, .. } = &pte.kind
                                    && let TypeKind::Ref { inner: a_in, .. } =
                                        self.sema.types.get(aty).clone()
                                    && let Some(dtid) = self.sema.core_trait_id("ops", "Deref")
                                {
                                    let mut cur = a_in;
                                    let mut steps = 0;
                                    while steps < 4 {
                                        if let Some(dt) =
                                            self.sema.resolve_assoc_type(cur, Some(dtid), "Target")
                                            && dt != cur
                                        {
                                            self.sema.unify_type_expr(
                                                p_in,
                                                dt,
                                                &combined_gens,
                                                &mut inf_types,
                                                &mut inf_consts,
                                                imp.mod_id,
                                                None,
                                            );
                                            if inf_types.len() > before {
                                                break;
                                            }
                                            cur = dt;
                                            steps += 1;
                                        } else {
                                            break;
                                        }
                                    }
                                }
                            }
                        }
                        for _ in 0..3 {
                            let before = inf_types.len();
                            for gp in &combined_gens {
                                if let GenericParam::Type(__tp) = gp
                                    && let TypeGenericParam {
                                        name, assoc_bounds, ..
                                    } = __tp.as_ref()
                                    && !assoc_bounds.is_empty()
                                    && let Some(&concrete_ty) = inf_types.get(name)
                                {
                                    for (tpath, assoc_name, rhs_ty) in assoc_bounds {
                                        let req_tid =
                                            self.sema.resolve_trait_path(tpath, imp.mod_id);
                                        if let Some(proj_ty) = self
                                            .sema
                                            .resolve_assoc_type(concrete_ty, req_tid, assoc_name)
                                            .or_else(|| {
                                                self.sema.resolve_assoc_type(
                                                    concrete_ty,
                                                    None,
                                                    assoc_name,
                                                )
                                            })
                                        {
                                            self.sema.unify_type_expr(
                                                rhs_ty,
                                                proj_ty,
                                                &combined_gens,
                                                &mut inf_types,
                                                &mut inf_consts,
                                                imp.mod_id,
                                                None,
                                            );
                                        }
                                    }
                                }
                            }
                            if inf_types.len() == before {
                                break;
                            }
                        }
                        if !fdecl.where_assoc_bounds.is_empty()
                            || !fdecl.where_trait_bounds.is_empty()
                        {
                            self.propagate_where_bounds(
                                &fdecl.where_assoc_bounds,
                                &fdecl.where_trait_bounds,
                                &combined_gens,
                                imp.mod_id,
                                None,
                                None,
                                &mut inf_types,
                                &mut inf_consts,
                                true,
                            );
                        }
                        // Fill any remaining unbound impl type params from defaults on `eff_gid`
                        // (e.g. `S = RandomState` in `impl<K, V, S> FromIterator<(K, V)> for IndexMap<K, V, S>`).
                        if let TypeExprKind::Path {
                            args: imp_targs, ..
                        } = &imp.block.target.kind
                        {
                            let tpl_gens =
                                self.sema.generic_types[eff_gid.0 as usize].generics.clone();
                            let tpl_mod = self.sema.generic_types[eff_gid.0 as usize].mod_id;
                            for (ita, tgp) in imp_targs.iter().zip(tpl_gens.iter()) {
                                if let (
                                    GenericArg::Type(TypeExpr {
                                        kind:
                                            TypeExprKind::Path {
                                                segs: isegs,
                                                args: iargs,
                                            },
                                        ..
                                    }),
                                    GenericParam::Type(__tp),
                                ) = (ita, tgp)
                                    && let TypeGenericParam {
                                        default: Some(def_te),
                                        ..
                                    } = __tp.as_ref()
                                    && isegs.len() == 1
                                    && iargs.is_empty()
                                    && !inf_types.contains_key(&isegs[0])
                                    && let Ok(def_ty) =
                                        self.sema.resolve_type(def_te, tpl_mod, None)
                                {
                                    inf_types.insert(isegs[0].clone(), def_ty);
                                } else if let GenericParam::Const(__cp) = tgp
                                    && let ConstGenericParam {
                                        ty: def_cty_te,
                                        default: Some(def_ce),
                                        ..
                                    } = __cp.as_ref()
                                {
                                    let cname = match ita {
                                        GenericArg::Type(TypeExpr {
                                            kind:
                                                TypeExprKind::Path {
                                                    segs: isegs,
                                                    args: iargs,
                                                },
                                            ..
                                        }) if isegs.len() == 1 && iargs.is_empty() => {
                                            Some(isegs[0].as_str())
                                        }
                                        GenericArg::Const(Expr {
                                            kind:
                                                ExprKind::Path {
                                                    segs: isegs,
                                                    args: __pa,
                                                },
                                            ..
                                        }) if isegs.len() == 1
                                            && __pa.parent_ty_args().is_empty()
                                            && __pa.ty_args().is_empty() =>
                                        {
                                            Some(isegs[0].as_str())
                                        }
                                        _ => None,
                                    };
                                    if let Some(cn) = cname
                                        && !inf_consts.contains_key(cn)
                                        && let Ok(cty) =
                                            self.sema.resolve_type(def_cty_te, tpl_mod, None)
                                        && let Ok((cv, _)) = self.sema.eval_const_expr(
                                            def_ce,
                                            None,
                                            tpl_mod,
                                            Some(cty),
                                        )
                                        && let Some(val) = cv.as_i128()
                                    {
                                        inf_consts.insert(String::from(cn), (val, cty));
                                    }
                                }
                            }
                        }
                        let mut subst = SubstEnv::default();
                        let mut bound_all = true;
                        for gp in &imp.block.generics {
                            match gp {
                                GenericParam::Type(__tp) => {
                                    let TypeGenericParam { name, .. } = __tp.as_ref();
                                    if let Some(&tid) = inf_types.get(name) {
                                        subst.types.insert(name.clone(), tid);
                                    } else {
                                        bound_all = false;
                                        break;
                                    }
                                }
                                GenericParam::Const(__cp) => {
                                    let ConstGenericParam { name, ty, .. } = __cp.as_ref();
                                    if let Some(&(val, _)) = inf_consts.get(name) {
                                        self.sema.push_subst(subst.clone());
                                        let cty = self.sema.resolve_type(ty, imp.mod_id, None).ok();
                                        self.sema.pop_subst();
                                        if let Some(ct) = cty {
                                            subst.consts.insert(name.clone(), (val, ct));
                                        } else {
                                            bound_all = false;
                                            break;
                                        }
                                    } else {
                                        bound_all = false;
                                        break;
                                    }
                                }
                            }
                        }
                        if !bound_all {
                            continue;
                        }
                        let mut check_subst = subst.clone();
                        for (k, &v) in &inf_types {
                            check_subst.types.entry(k.clone()).or_insert(v);
                        }
                        self.sema.push_subst(check_subst);
                        let target_res = self
                            .sema
                            .resolve_type(&imp.block.target, imp.mod_id, None)
                            .ok();
                        let mut params_match = target_res.is_some();
                        if let Some(self_t) = target_res {
                            for (p, &aty) in fdecl.params.iter().zip(arg_tys.iter()) {
                                if let FnParam::SelfParam { is_ref, is_mut, .. } = p {
                                    let ok_self = if *is_ref {
                                        match self.sema.types.get(aty) {
                                            TypeKind::Ref {
                                                mutable: a_mut,
                                                inner,
                                            } => *inner == self_t && (!*is_mut || *a_mut),
                                            _ => false,
                                        }
                                    } else {
                                        aty == self_t
                                    };
                                    if !ok_self {
                                        params_match = false;
                                        break;
                                    }
                                } else if let FnParam::Typed { ty: pte, .. } = p
                                    && self.sema.resolve_type(pte, imp.mod_id, Some(self_t)).ok()
                                        != Some(aty)
                                {
                                    params_match = false;
                                    break;
                                }
                            }
                        }
                        self.sema.pop_subst();
                        if let Some(self_t) = target_res
                            && params_match
                        {
                            self.sema
                                .bind_trait_impl_type_args(&imp, self_t, &mut subst);
                            if fdecl.generics.is_empty() && ty_args.is_empty() {
                                let mut mono_args = Vec::with_capacity(imp.block.generics.len());
                                for gp in &imp.block.generics {
                                    match gp {
                                        GenericParam::Type(__tp) => {
                                            let TypeGenericParam { name, .. } = __tp.as_ref();
                                            if let Some(&tid) = subst.types.get(name) {
                                                mono_args.push(MonoArg::Type(tid));
                                            }
                                        }
                                        GenericParam::Const(__cp) => {
                                            let ConstGenericParam { name, .. } = __cp.as_ref();
                                            if let Some(&(val, _)) = subst.consts.get(name) {
                                                mono_args.push(MonoArg::Const(val));
                                            }
                                        }
                                    }
                                }
                                let fid = self.sema.instantiate_mono_fn(
                                    MonoFnKey::TraitMethod {
                                        impl_idx,
                                        method_name: fn_name.clone(),
                                    },
                                    mono_args,
                                    fn_mod,
                                    fn_file,
                                    Some(self_t),
                                    &fdecl,
                                    &fattrs,
                                    subst,
                                    span,
                                )?;
                                self.sema.ensure_rpit_fn_checked(fid)?;
                                let ret_ty = self.sema.fn_sigs[fid.0 as usize].ret;
                                let sig_params = self.sema.fn_sigs[fid.0 as usize].params.clone();
                                let mut coerced_hargs = Vec::with_capacity(checked_hargs.len());
                                for (ha, &pty) in checked_hargs.into_iter().zip(sig_params.iter()) {
                                    coerced_hargs.push(self.coerce_expr(ha, pty)?);
                                }
                                return Ok(Some(HirExpr {
                                    kind: HirExprKind::CallDirect {
                                        callee: fid,
                                        args: coerced_hargs,
                                    },
                                    ty: ret_ty,
                                    span,
                                }));
                            }
                            let (pass_recv, pass_args) = if has_self {
                                (Some((checked_hargs.remove(0), args[0].span)), &args[1..])
                            } else {
                                (None, args)
                            };
                            return self
                                .call_generic_fn_or_method(
                                    MonoFnKey::TraitMethod {
                                        impl_idx,
                                        method_name: fn_name.clone(),
                                    },
                                    fn_mod,
                                    fn_file,
                                    Some(self_t),
                                    &imp.block.generics,
                                    Some(&subst),
                                    &fdecl,
                                    &fattrs,
                                    ty_args,
                                    pass_recv,
                                    pass_args,
                                    if exp_is_dyn_smart_from {
                                        None
                                    } else {
                                        expected
                                    },
                                    span,
                                )
                                .map(Some);
                        }
                    }
                }
            }
        }
        Ok(None)
    }
}
