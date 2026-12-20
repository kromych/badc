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
            && let TypeExprKind::FnPtr { params, ret, .. } = &aliased.kind
        {
            let alias_mod = self.sema.generic_types[agid.0 as usize].mod_id;
            let alias_gens = self.sema.generic_types[agid.0 as usize].generics.clone();
            let mut alias_inf_t = BTreeMap::new();
            let mut alias_inf_c = BTreeMap::new();
            for (gp, ga) in alias_gens.iter().zip(args.iter()) {
                match (gp, ga) {
                    (GenericParam::Type { name, .. }, GenericArg::Type(te)) => {
                        if let Some(t) = self.try_resolve_under_with_generics(
                            te, generics, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                        ) {
                            alias_inf_t.insert(name.clone(), t);
                        }
                    }
                    (GenericParam::Const { name, ty, .. }, GenericArg::Const(ce)) => {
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
                    GenericParam::Type {
                        name,
                        fn_bound: Some(fb),
                        ..
                    } if name == pname => Some(fb),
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
                            GenericParam::Type {
                                name, assoc_bounds, ..
                            } if name == &rsegs[0] => {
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
                        GenericParam::Type {
                            name, trait_bounds, ..
                        } if name == pname => Some(trait_bounds.clone()),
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
                            GenericParam::Type {
                                name,
                                fn_bound: Some(fb),
                                ..
                            } if name == bname => Some(fb.clone()),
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
                                        if let ItemKind::TypeAlias { name, ty, .. } = &item.kind {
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
                None
            }
            TypeExprKind::FnPtr { params, ret, .. } => {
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
                    GenericParam::Type {
                        name,
                        fn_bound: Some(fb),
                        ..
                    } if name == pname => Some(fb),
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
                            Some(fb)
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
                            && let Some(GenericParam::Type {
                                default: Some(def_te),
                                ..
                            }) = alias_gens.iter().find(|gp| {
                                matches!(gp, GenericParam::Type { name, .. } if name == &es[0])
                            })
                        {
                            this.sema.resolve_type(def_te, alias_mod, None).ok()
                        } else {
                            None
                        }
                    });
            }
            None
        };
        if let TypeExprKind::FnPtr {
            ret: Some(ret_te), ..
        } = &unwrapped.kind
        {
            return (None, extract_result_err(self, ret_te));
        }
        let outer_fb: Option<&FnBound> = match &unwrapped.kind {
            TypeExprKind::ImplFn(fb) => Some(fb),
            TypeExprKind::Path { segs, args } if segs.len() == 1 && args.is_empty() => {
                find_fn_bound(&segs[0])
            }
            _ => None,
        };
        let Some(ret_te) = outer_fb.and_then(|fb| fb.ret.as_deref()) else {
            return (None, None);
        };
        let inner_fb_opt: Option<&FnBound> = match &ret_te.kind {
            TypeExprKind::ImplFn(fb) => Some(fb),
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
                kind: TypeExprKind::ImplFn(inner_fb.clone()),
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
            TypeExprKind::ImplFn(fb) => Some(fb.clone()),
            TypeExprKind::Path { segs, args: pargs } if segs.len() == 1 && pargs.is_empty() => {
                generics.iter().find_map(|g| match g {
                    GenericParam::Type {
                        name,
                        fn_bound: Some(fb),
                        ..
                    } if name == &segs[0] => Some(fb.clone()),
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
                        .any(|g| matches!(g, GenericParam::Type { name, .. } if name == &rsegs[0]))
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
}
