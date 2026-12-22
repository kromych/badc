//! Method-call forward variable-hint scanning (built-in containers, iterators, and generic impls).

use super::*;

impl<'a> BodyChecker<'a> {
    #[inline(never)]
    pub(super) fn scan_method_call_var_hint(
        &mut self,
        name: &str,
        expr: &Expr,
        receiver: &Expr,
        method: &str,
        method_ty_args: &[GenericArg],
        args: &[Expr],
    ) -> Option<TypeId> {
        // When the receiver has no quick-inferred type (e.g. untyped `(0..128).choose_multiple(&mut rng, n)`),
        // infer an argument's concrete type if no inherent/generic-impl method of that name/arity exists
        // and all in-scope traits defining `method` with matching arity agree on a concrete non-generic
        // parameter type at that argument slot.
        if !args.is_empty()
            && args.iter().any(|a| expr_mentions_ident(a, name))
            && self.quick_infer_expr_ty(receiver).is_none()
            && {
                self.sema.sync_generic_impl_index();
                let has_inherent =
                    self.sema
                        .inherent_methods_by_name
                        .get(method)
                        .is_some_and(|list| {
                            list.iter().any(|&(_, fid)| {
                                let sig = &self.sema.fn_sigs[fid.0 as usize];
                                sig.self_param.is_some() && sig.params.len() == args.len() + 1
                            })
                        })
                        || self
                            .sema
                            .generic_impl_method_index
                            .get(method)
                            .is_some_and(|cands| {
                                cands.iter().any(|&(gi, ii)| {
                                    matches!(
                                        &self.sema.generic_impls[gi].block.items[ii].kind,
                                        ItemKind::Fn(m)
                                            if matches!(
                                                m.params.first(),
                                                Some(FnParam::SelfParam { .. })
                                            ) && m.params.len() == args.len() + 1
                                    )
                                })
                            });
                !has_inherent
            }
        {
            let in_scope_tids: Vec<TraitId> = self.sema.modules[self.mod_id]
                .traits
                .values()
                .copied()
                .collect();
            for (ai, a) in args.iter().enumerate() {
                if !expr_mentions_ident(a, name) {
                    continue;
                }
                let mut agreed_ty: Option<TypeId> = None;
                let mut conflict = false;
                for &tid in &in_scope_tids {
                    let tr_mod = self.sema.traits[tid.0 as usize].mod_id;
                    let tr_decl = self.sema.traits[tid.0 as usize].decl.clone();
                    for item in &tr_decl.items {
                        let TraitItem::Fn(fd) = item else {
                            continue;
                        };
                        if fd.name != method
                            || fd.params.len() != args.len() + 1
                            || !matches!(fd.params.first(), Some(FnParam::SelfParam { .. }))
                        {
                            continue;
                        }
                        let Some(FnParam::Typed { ty: pte, .. }) = fd.params.get(ai + 1) else {
                            conflict = true;
                            break;
                        };
                        let is_gen =
                            tr_decl
                                .generics
                                .iter()
                                .chain(fd.generics.iter())
                                .any(|gp| match gp {
                                    GenericParam::Const(__cp) => {
                                        let ConstGenericParam { name: gn, .. } = __cp.as_ref();
                                        type_expr_mentions_ident(pte, gn)
                                    }
                                    GenericParam::Type(__tp) => {
                                        let TypeGenericParam { name: gn, .. } = __tp.as_ref();
                                        type_expr_mentions_ident(pte, gn)
                                    }
                                })
                                || type_expr_mentions_ident(pte, "Self");
                        if is_gen {
                            conflict = true;
                            break;
                        }
                        let saved = core::mem::take(&mut self.sema.subst_stack);
                        let pty_opt = self.sema.resolve_type(pte, tr_mod, None).ok();
                        self.sema.subst_stack = saved;
                        let Some(pty) = pty_opt else {
                            conflict = true;
                            break;
                        };
                        if let Some(prev) = agreed_ty {
                            if prev != pty {
                                conflict = true;
                                break;
                            }
                        } else {
                            agreed_ty = Some(pty);
                        }
                    }
                    if conflict {
                        break;
                    }
                }
                if !conflict
                    && let Some(pty) = agreed_ty
                    && let Some(t) = self.unwrap_var_use(a, name, pty)
                {
                    return Some(t);
                }
            }
        }
        // Generic inherent method taking `impl Iterator<Item = T>` / `impl IntoIterator<Item = T>`
        // called with `[elem_with_var, ...].into_iter()` (e.g. `cs.update_positions([(&mut pos, Assoc::Before)].into_iter())`).
        if !args.is_empty()
            && let Some(rty_raw) = self.quick_infer_expr_ty(receiver)
        {
            let rty = self.sema.types.deref_inner(rty_raw).unwrap_or(rty_raw);
            let mut found_arr_iter_hint = None;
            for (ai, arg) in args.iter().enumerate() {
                let ExprKind::MethodCall(__mc) = &arg.kind else {
                    continue;
                };
                let MethodCallExpr {
                    receiver: it_recv,
                    method: it_m,
                    args: it_args,
                    ..
                } = __mc.as_ref();
                if !it_args.is_empty()
                    || !matches!(it_m.as_str(), "into_iter" | "iter" | "iter_mut")
                {
                    continue;
                }
                let ExprKind::Array(elems) = &it_recv.kind else {
                    continue;
                };
                if !elems.iter().any(|e| expr_mentions_ident(e, name)) {
                    continue;
                }
                if let Some((_, _, fdecl, _, imp_mod, _)) =
                    self.sema.find_generic_impl_method(rty, method)
                    && let Some(FnParam::Typed { ty: p_te, .. }) = fdecl
                        .params
                        .iter()
                        .filter(|p| matches!(p, FnParam::Typed { .. }))
                        .nth(ai)
                {
                    let item_te_opt = if let TypeExprKind::Path { segs, args: pa } = &p_te.kind
                        && segs.len() == 1
                        && pa.is_empty()
                    {
                        fdecl.generics.iter().find_map(|gp| match gp {
                            GenericParam::Type(__tp)
                                if let TypeGenericParam {
                                    name: gn,
                                    assoc_bounds,
                                    ..
                                } = __tp.as_ref()
                                    && gn == &segs[0] =>
                            {
                                assoc_bounds.iter().find_map(|(tp, an, ate)| {
                                    (matches!(
                                        tp.last().map(String::as_str),
                                        Some("Iterator" | "IntoIterator")
                                    ) && an == "Item")
                                        .then_some(ate)
                                })
                            }
                            _ => None,
                        })
                    } else if let TypeExprKind::ImplTrait(__it) = &p_te.kind
                        && let ImplTraitTypeExpr { assoc_bounds, .. } = __it.as_ref()
                    {
                        assoc_bounds.iter().find_map(|(tp, an, ate)| {
                            (matches!(
                                tp.last().map(String::as_str),
                                Some("Iterator" | "IntoIterator")
                            ) && an == "Item")
                                .then_some(ate)
                        })
                    } else {
                        None
                    };
                    if let Some(item_te) = item_te_opt
                        && let Ok(raw_item_ty) = self.sema.resolve_type(item_te, imp_mod, Some(rty))
                    {
                        let elem_ty = if it_m == "into_iter" {
                            raw_item_ty
                        } else {
                            self.sema
                                .types
                                .deref_inner(raw_item_ty)
                                .unwrap_or(raw_item_ty)
                        };
                        for el in elems {
                            if expr_mentions_ident(el, name)
                                && let Some(t) = self.unwrap_var_use(el, name, elem_ty)
                            {
                                found_arr_iter_hint = Some(t);
                                break;
                            }
                        }
                    }
                }
                if found_arr_iter_hint.is_some() {
                    break;
                }
            }
            if let Some(t) = found_arr_iter_hint {
                return Some(t);
            }
        }
        if method == "write"
            && args.len() == 1
            && expr_mentions_ident(&args[0], name)
            && let Some(rty) = self.quick_infer_expr_ty(receiver)
            && let TypeKind::Ptr { inner, .. } = *self.sema.types.get(rty)
            && let Some(t) = self.unwrap_var_use(&args[0], name, inner)
        {
            return Some(t);
        }
        if method == "write"
            && args.len() == 1
            && is_var_path(receiver, name)
            && let Some(tgid) = self.hint_target_gid
            && self.sema.generic_types[self.unwrap_generic_type_alias(tgid).0 as usize].name
                == "NonNull"
            && let Some(val_ty) = self.quick_infer_expr_ty(&args[0])
            && !self.sema.types.is_unsized(val_ty)
            && let Ok(nn_ty) = self.sema.instantiate_generic_type_mono(
                self.unwrap_generic_type_alias(tgid),
                vec![MonoArg::Type(val_ty)],
                expr.span,
            )
        {
            return Some(nn_ty);
        }
        if matches!(method, "replace" | "insert" | "get_or_insert")
            && args.len() == 1
            && expr_mentions_ident(&args[0], name)
            && let Some(rty_raw) = self.quick_infer_expr_ty(receiver)
            && let rty = self.sema.types.deref_inner(rty_raw).unwrap_or(rty_raw)
            && let Some((ogid, omargs)) = self.sema.mono_type_origin.get(&rty).cloned()
            && Some(self.unwrap_generic_type_alias(ogid)) == self.sema.core_option_gid()
            && let Some(&MonoArg::Type(inner_t)) = omargs.first()
            && let Some(t) = self.unwrap_var_use(&args[0], name, inner_t)
        {
            return Some(t);
        }
        if matches!(
            method,
            "add_assign"
                | "sub_assign"
                | "mul_assign"
                | "div_assign"
                | "rem_assign"
                | "bitand_assign"
                | "bitor_assign"
                | "bitxor_assign"
        ) && args.len() == 1
            && is_var_path(receiver, name)
            && !is_untyped_num_lit(&args[0])
            && !is_untyped_int_expr(&args[0])
            && let Some(aty) = self.quick_infer_expr_ty(&args[0])
            && self.sema.types.is_numeric(aty)
        {
            return Some(aty);
        }
        if matches!(method, "map" | "flat_map" | "filter_map")
            && args.len() == 1
            && let ExprKind::Path {
                segs: fsegs,
                args: __pa,
            } = &args[0].kind
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
        {
            let mut cur_r = receiver;
            while let ExprKind::MethodCall(__mc) = &cur_r.kind
                && let MethodCallExpr {
                    receiver: cr,
                    method: cm,
                    args: ca,
                    ..
                } = __mc.as_ref()
                && ca.is_empty()
                && matches!(cm.as_str(), "copied" | "cloned")
            {
                cur_r = cr;
            }
            if let ExprKind::MethodCall(__mc) = &cur_r.kind
                && let MethodCallExpr {
                    receiver: ir,
                    method: im,
                    args: ia,
                    ..
                } = __mc.as_ref()
                && ia.is_empty()
                && matches!(im.as_str(), "into_iter" | "iter" | "iter_mut")
                && is_var_path(ir, name)
            {
                let param0 = self
                    .sema
                    .resolve_fn_path(fsegs, self.mod_id, self.self_ty)
                    .and_then(|fid| {
                        let ps = &self.sema.fn_sigs[fid.0 as usize].params;
                        (ps.len() == 1).then(|| ps[0])
                    })
                    .or_else(|| {
                        (fsegs.len() >= 2)
                            .then(|| {
                                let ty = self.sema.resolve_type_path(
                                    &fsegs[..fsegs.len() - 1],
                                    self.mod_id,
                                    self.self_ty,
                                )?;
                                let fid =
                                    self.sema.get_inherent_method(ty, fsegs.last().unwrap())?;
                                let ps = &self.sema.fn_sigs[fid.0 as usize].params;
                                (ps.len() == 1).then(|| ps[0])
                            })
                            .flatten()
                    });
                if let Some(p0_raw) = param0 {
                    let elem = if im == "into_iter" {
                        p0_raw
                    } else {
                        self.sema.types.deref_inner(p0_raw).unwrap_or(p0_raw)
                    };
                    if !self.sema.types.is_unsized(elem) {
                        if self.hint_target_gid.is_none()
                            && matches!(im.as_str(), "iter" | "iter_mut")
                        {
                            let sl = self.sema.types.intern_slice(elem);
                            return Some(self.sema.types.intern_ref(im == "iter_mut", sl));
                        }
                        if self
                            .hint_target_gid
                            .is_none_or(|g| Some(g) == self.sema.core_vec_gid())
                            && let Some(vgid) = self.sema.core_vec_gid()
                            && let Ok(vt) = self.sema.instantiate_generic_type_mono(
                                vgid,
                                vec![MonoArg::Type(elem)],
                                expr.span,
                            )
                        {
                            return Some(vt);
                        }
                    }
                }
            }
            if method == "map"
                && let Some((enum_ty, vidx)) =
                    self.sema
                        .resolve_enum_variant_path(fsegs, self.mod_id, self.self_ty)
                && let TypeKind::Enum(et) = self.sema.types.get(enum_ty).clone()
                && let Some(var) = et.variants.get(vidx)
                && var.fields.len() == 1
                && let v_ty = var.fields[0].ty
                && let ExprKind::Call {
                    callee: rcal,
                    args: rargs,
                } = &receiver.kind
                && rargs.iter().any(|a| expr_mentions_ident(a, name))
                && let ExprKind::Path { segs: rsegs, .. } = &rcal.kind
                && rsegs.len() >= 2
                && let Some(raw_gid) = self
                    .sema
                    .resolve_generic_type_path(&rsegs[..rsegs.len() - 1], self.mod_id)
                && let ugid = self.unwrap_generic_type_alias(raw_gid)
                && let Some((_, imp, fdecl, _)) = {
                    self.sema.sync_generic_impl_index();
                    let fn_name = rsegs.last().unwrap();
                    self.sema
                        .find_generic_impl_for_type_template(raw_gid, fn_name)
                        .or_else(|| {
                            (ugid != raw_gid).then(|| {
                                self.sema.find_generic_impl_for_type_template(ugid, fn_name)
                            })?
                        })
                }
                && let Some(ref ret_te) = fdecl.ret
            {
                let (umod, exp_rt) = self.expand_type_alias_for_unify(imp.mod_id, ret_te.clone());
                let inner_ret_opt = match &exp_rt.kind {
                    TypeExprKind::Path {
                        segs: rt_segs,
                        args: rt_args,
                    } if matches!(
                        rt_segs.last().map(String::as_str),
                        Some("Option" | "Result" | "CoreResult")
                    ) =>
                    {
                        rt_args.first().and_then(|ga| match ga {
                            GenericArg::Type(t) => Some(t.clone()),
                            _ => None,
                        })
                    }
                    _ => None,
                };
                if let Some(mut inner_ret) = inner_ret_opt {
                    if matches!(
                        &inner_ret.kind,
                        TypeExprKind::Path { segs, args }
                            if segs.len() == 1 && segs[0] == "Self" && args.is_empty()
                    ) {
                        inner_ret = imp.block.target.clone();
                    }
                    let mut all_gens = imp.block.generics.clone();
                    all_gens.extend(fdecl.generics.iter().cloned());
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    self.sema.unify_type_expr(
                        &inner_ret, v_ty, &all_gens, &mut inf_t, &mut inf_c, umod, None,
                    );
                    let typed_ps: Vec<&TypeExpr> = fdecl
                        .params
                        .iter()
                        .filter_map(|p| match p {
                            FnParam::Typed { ty, .. } => Some(ty),
                            _ => None,
                        })
                        .collect();
                    for (ra, pte) in rargs.iter().zip(typed_ps.iter()) {
                        if expr_mentions_ident(ra, name)
                            && let Some(pty) =
                                self.try_resolve_under(pte, imp.mod_id, None, None, &inf_t, &inf_c)
                            && let Some(res) = self.unwrap_var_use(ra, name, pty)
                        {
                            return Some(res);
                        }
                    }
                }
            }
        }
        if matches!(
            method,
            "map" | "flat_map" | "filter_map" | "for_each" | "all" | "any"
        ) && args.len() == 1
            && let ExprKind::Closure {
                params: cparams,
                body: cbody,
                ..
            } = &args[0].kind
            && cparams.len() == 1
            && cparams[0].ty.is_none()
            && !pat_binds_name(&cparams[0].pat, name)
        {
            let mut cur_r = receiver;
            let mut peeled_copy = false;
            while let ExprKind::MethodCall(__mc) = &cur_r.kind
                && let MethodCallExpr {
                    receiver: cr,
                    method: cm,
                    args: ca,
                    ..
                } = __mc.as_ref()
                && ca.is_empty()
                && matches!(cm.as_str(), "copied" | "cloned")
            {
                peeled_copy = true;
                cur_r = cr;
            }
            if let ExprKind::MethodCall(__mc) = &cur_r.kind
                && let MethodCallExpr {
                    receiver: ir,
                    method: im,
                    args: ia,
                    ..
                } = __mc.as_ref()
                && ia.is_empty()
                && matches!(im.as_str(), "into_iter" | "iter" | "iter_mut")
                && is_var_path(ir, name)
            {
                fn infer_pat_elem_ty(
                    this: &mut BodyChecker<'_>,
                    pat: &Pat,
                    cbody: &Expr,
                    outer: &str,
                ) -> Option<TypeId> {
                    match &pat.kind {
                        PatKind::Ident {
                            name: pn,
                            subpat: None,
                            ..
                        } if pn != outer => this.scan_expr_for_var_hint(pn, cbody),
                        PatKind::Ref { inner, .. } => infer_pat_elem_ty(this, inner, cbody, outer),
                        PatKind::Tuple { elems, .. } if !elems.is_empty() => {
                            let mut ts = Vec::with_capacity(elems.len());
                            for el in elems {
                                let et = infer_pat_elem_ty(this, el, cbody, outer)?;
                                if this.sema.types.is_unsized(et) {
                                    return None;
                                }
                                ts.push(et);
                            }
                            Some(this.sema.types.intern_tuple(ts))
                        }
                        _ => None,
                    }
                }
                if let Some(p0_raw) = infer_pat_elem_ty(self, &cparams[0].pat, cbody, name) {
                    let pat_peeled_ref = matches!(cparams[0].pat.kind, PatKind::Ref { .. });
                    let elem = if im == "into_iter" || peeled_copy || pat_peeled_ref {
                        p0_raw
                    } else {
                        self.sema.types.deref_inner(p0_raw).unwrap_or(p0_raw)
                    };
                    if !self.sema.types.is_unsized(elem) {
                        if self.hint_target_gid.is_none()
                            && matches!(im.as_str(), "iter" | "iter_mut")
                        {
                            let sl = self.sema.types.intern_slice(elem);
                            return Some(self.sema.types.intern_ref(im == "iter_mut", sl));
                        }
                        if self
                            .hint_target_gid
                            .is_none_or(|g| Some(g) == self.sema.core_vec_gid())
                            && let Some(vgid) = self.sema.core_vec_gid()
                            && let Ok(vt) = self.sema.instantiate_generic_type_mono(
                                vgid,
                                vec![MonoArg::Type(elem)],
                                expr.span,
                            )
                        {
                            return Some(vt);
                        }
                    }
                }
            }
        }
        // Iterator adapter/consumer closure body scanning (e.g. `chars.filter(...).take_while(...).all(|c| c.to_digit(base).is_some())`):
        // bind the unannotated closure parameter from `infer_for_iter_elem_ty(receiver)` so method calls on it resolve.
        if matches!(
            method,
            "all"
                | "any"
                | "find"
                | "find_map"
                | "position"
                | "rposition"
                | "for_each"
                | "map"
                | "flat_map"
                | "filter_map"
                | "filter"
                | "take_while"
                | "skip_while"
                | "binary_search_by"
                | "binary_search_by_key"
                | "partition_point"
                | "sort_by_key"
                | "retain"
        ) && args.len() == 1
            && let ExprKind::Closure {
                params: cparams,
                body: cbody,
                ..
            } = &args[0].kind
            && cparams.len() == 1
            && cparams[0].ty.is_none()
            && !pat_binds_name(&cparams[0].pat, name)
            && expr_mentions_ident(cbody, name)
            && let Some(elem_ty) = self
                .infer_for_iter_elem_ty(receiver, false)
                .or_else(|| {
                    matches!(method, "map" | "flat_map" | "filter_map")
                        .then(|| self.quick_infer_expr_ty(receiver))
                        .flatten()
                        .and_then(|rty| {
                            let inner_r = self.sema.types.deref_inner(rty).unwrap_or(rty);
                            match self.sema.types.get(inner_r) {
                                TypeKind::Enum(et) => et
                                    .variants
                                    .iter()
                                    .find(|v| {
                                        matches!(v.name.as_str(), "Ok" | "Some")
                                            && v.fields.len() == 1
                                    })
                                    .map(|v| v.fields[0].ty),
                                _ => None,
                            }
                        })
                })
                .or_else(|| {
                    matches!(method, "filter" | "take_while" | "skip_while" | "inspect")
                        .then_some(self.rpit_iter_item)
                        .flatten()
                })
        {
            let pty = if matches!(
                method,
                "filter"
                    | "find"
                    | "take_while"
                    | "skip_while"
                    | "binary_search_by"
                    | "binary_search_by_key"
                    | "partition_point"
                    | "sort_by_key"
                    | "retain"
            ) {
                self.sema.types.intern_ref(false, elem_ty)
            } else {
                elem_ty
            };
            let mark = self.hint_env.len();
            self.push_pat_hint_bindings(&cparams[0].pat, pty, name);
            let saved_inf_ret = self.is_inferring_ret;
            self.is_inferring_ret = true;
            let found = self.scan_expr_for_var_hint(name, cbody);
            self.is_inferring_ret = saved_inf_ret;
            self.hint_env.truncate(mark);
            if found.is_some() {
                return found;
            }
        }
        if method == "into_iter"
            && args.is_empty()
            && is_var_path(receiver, name)
            && let Some(ih) = self.rpit_iter_item
        {
            if !self.sema.types.is_unsized(ih)
                && self
                    .hint_target_gid
                    .is_some_and(|g| Some(g) == self.sema.core_vec_gid())
                && let Some(vgid) = self.sema.core_vec_gid()
                && let Ok(vt) = self.sema.instantiate_generic_type_mono(
                    vgid,
                    vec![MonoArg::Type(ih)],
                    expr.span,
                )
            {
                return Some(vt);
            }
            return Some(self.sema.types.intern_slice(ih));
        }
        if let ExprKind::Unary {
            op: op @ (UnaryOp::AddrOf | UnaryOp::AddrOfMut),
            expr: inner,
        } = &receiver.kind
            && let ExprKind::Index { base, index } = &inner.kind
            && is_var_path(base, name)
            && matches!(index.kind, ExprKind::Range { .. })
        {
            let is_mut = *op == UnaryOp::AddrOfMut;
            let cands = [
                TY_U8, TY_I8, TY_U16, TY_I16, TY_U32, TY_I32, TY_U64, TY_I64, TY_USIZE, TY_ISIZE,
            ];
            let mut found_elem: Option<TypeId> = None;
            for &et in &cands {
                let sl = self.sema.types.intern_slice(et);
                let ref_sl = self.sema.types.intern_ref(is_mut, sl);
                if self
                    .sema
                    .find_trait_impl_method(ref_sl, method, None)
                    .is_some()
                {
                    if found_elem.is_some() {
                        found_elem = None;
                        break;
                    }
                    found_elem = Some(et);
                }
            }
            if let Some(et) = found_elem {
                return Some(self.sema.types.intern_slice(et));
            }
        }
        if method == "unwrap_or"
            && args.len() == 1
            && let Some(rty) = self.quick_infer_expr_ty(receiver)
            && let TypeKind::Enum(et) = self.sema.types.get(rty).clone()
            && let Some(sv) = et
                .variants
                .iter()
                .find(|v| (v.name == "Some" || v.name == "Ok") && v.fields.len() == 1)
            && let Some(t) = self.unwrap_var_use(&args[0], name, sv.fields[0].ty)
        {
            return Some(t);
        }
        if matches!(
            method,
            "to_digit" | "from_str_radix" | "rotate_left" | "rotate_right" | "pow"
        ) && args.len() == 1
            && (!matches!(method, "rotate_left" | "rotate_right")
                || self.quick_infer_expr_ty(receiver).is_none_or(|rty| {
                    let inner = self.sema.types.deref_inner(rty).unwrap_or(rty);
                    self.sema.types.is_int(inner)
                }))
            && let Some(t) = self.unwrap_var_use(&args[0], name, TY_U32)
        {
            return Some(t);
        }
        if method == "take"
            && args.len() == 1
            && let Some(rty) = self.quick_infer_expr_ty(receiver)
            && let Some(read_tid) = self.sema.resolve_trait_path(
                &[
                    String::from("std"),
                    String::from("io"),
                    String::from("Read"),
                ],
                self.mod_id,
            )
            && {
                let inner = self.sema.types.deref_inner(rty).unwrap_or(rty);
                let is_iter = self
                    .sema
                    .core_trait_id("iter", "Iterator")
                    .is_some_and(|it| {
                        self.sema.type_implements_trait(rty, it)
                            || self.sema.type_implements_trait(inner, it)
                    });
                !is_iter
                    && (self.sema.type_implements_trait(rty, read_tid)
                        || self.sema.type_implements_trait(inner, read_tid))
            }
            && let Some(t) = self.unwrap_var_use(&args[0], name, TY_U64)
        {
            return Some(t);
        }
        if matches!(
            method,
            "split_at"
                | "split_at_mut"
                | "split_at_checked"
                | "split_at_unchecked"
                | "split_at_mut_checked"
                | "split_at_mut_unchecked"
                | "rotate_left"
                | "rotate_right"
                | "skip"
                | "take"
                | "nth"
                | "repeat"
        ) && args.len() == 1
            && (!matches!(method, "rotate_left" | "rotate_right")
                || self.quick_infer_expr_ty(receiver).is_some_and(|rty| {
                    let inner = self.sema.types.deref_inner(rty).unwrap_or(rty);
                    !self.sema.types.is_int(inner)
                }))
            && (!method.starts_with("split_at")
                || match self.quick_infer_expr_ty(receiver) {
                    None => true,
                    Some(rty) => {
                        let mut cur = rty;
                        while let Some(inner) = self.sema.types.deref_inner(cur) {
                            cur = inner;
                        }
                        matches!(
                            self.sema.types.get(cur),
                            TypeKind::Slice(_) | TypeKind::Array { .. } | TypeKind::Str
                        ) || self.sema.vec_elem_ty(cur).is_some()
                            || self.sema.is_string_ty(cur)
                    }
                })
            && let Some(t) = self.unwrap_var_use(&args[0], name, TY_USIZE)
        {
            return Some(t);
        }
        if method == "insert"
            && args.len() == 1
            && is_var_path(receiver, name)
            && let Some(ogid) = self.sema.core_option_gid()
            && self.hint_target_gid == Some(ogid)
            && let Some(et) = self.quick_infer_expr_ty(&args[0])
            && let Ok(ot) =
                self.sema
                    .instantiate_generic_type_mono(ogid, vec![MonoArg::Type(et)], expr.span)
        {
            return Some(ot);
        }
        if method == "insert"
            && args.len() == 2
            && is_var_path(receiver, name)
            && let Some(vgid) = self.sema.core_vec_gid()
            && self.hint_target_gid == Some(vgid)
            && let Some(et) = self.quick_infer_expr_ty(&args[1])
            && let Ok(vt) =
                self.sema
                    .instantiate_generic_type_mono(vgid, vec![MonoArg::Type(et)], expr.span)
        {
            return Some(vt);
        }
        // General trait/inherent method-call argument unifier for `self.hint_target_gid`
        // (e.g. `let mut opt = None; opt.set_once(val, span)` or `let mut m = LiteMap::new(); m.try_append(k, v)`).
        if !args.is_empty()
            && is_var_path(receiver, name)
            && let Some(tgid) = self.hint_target_gid
        {
            let eff_gid = self.unwrap_generic_type_alias(tgid);
            let mut arg_tys: Vec<Option<TypeId>> = Vec::with_capacity(args.len());
            let mut any_arg_ty = false;
            for a in args {
                let t = if is_untyped_int_expr(a) || is_untyped_float_expr(a) {
                    None
                } else {
                    self.quick_infer_expr_ty(a)
                };
                if t.is_some() {
                    any_arg_ty = true;
                }
                arg_tys.push(t);
            }
            if any_arg_ty {
                self.sema.sync_trait_impl_index();
                let ti_cands = self
                    .sema
                    .trait_impl_by_generic_target
                    .get(&(eff_gid, String::from(method)))
                    .cloned()
                    .unwrap_or_default();
                for ti_idx in ti_cands {
                    let (imp_mod, imp_gens, imp_target) = {
                        let imp = &self.sema.trait_impls[ti_idx];
                        (
                            imp.mod_id,
                            imp.block.generics.clone(),
                            imp.block.target.clone(),
                        )
                    };
                    let Some((fdecl, _, fn_mod, _)) =
                        self.sema.lookup_trait_impl_or_default_method(
                            &self.sema.trait_impls[ti_idx],
                            method,
                        )
                    else {
                        continue;
                    };
                    let param_tes: Vec<&TypeExpr> = fdecl
                        .params
                        .iter()
                        .skip(1)
                        .filter_map(|p| match p {
                            FnParam::Typed { ty, .. } => Some(ty),
                            _ => None,
                        })
                        .collect();
                    if param_tes.len() != args.len() {
                        continue;
                    }
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    for (pte, &aty_opt) in param_tes.iter().zip(arg_tys.iter()) {
                        if let Some(aty) = aty_opt {
                            self.sema.unify_type_expr(
                                pte, aty, &imp_gens, &mut inf_t, &mut inf_c, fn_mod, None,
                            );
                        }
                    }
                    if (!inf_t.is_empty() || !inf_c.is_empty())
                        && let Some(resolved) =
                            self.try_resolve_under(&imp_target, imp_mod, None, None, &inf_t, &inf_c)
                    {
                        return Some(resolved);
                    }
                }
                self.sema.sync_generic_impl_index();
                let gi_cands = self
                    .sema
                    .generic_impl_by_gid_method
                    .get(&(eff_gid, String::from(method)))
                    .cloned()
                    .unwrap_or_default();
                for (gi_idx, item_idx) in gi_cands {
                    let (imp_mod, imp_gens, imp_target, fdecl) = {
                        let imp = &self.sema.generic_impls[gi_idx];
                        let ItemKind::Fn(f) = &imp.block.items[item_idx].kind else {
                            continue;
                        };
                        (
                            imp.mod_id,
                            imp.block.generics.clone(),
                            imp.block.target.clone(),
                            f.clone(),
                        )
                    };
                    let param_tes: Vec<&TypeExpr> = fdecl
                        .params
                        .iter()
                        .skip(1)
                        .filter_map(|p| match p {
                            FnParam::Typed { ty, .. } => Some(ty),
                            _ => None,
                        })
                        .collect();
                    if param_tes.len() != args.len() {
                        continue;
                    }
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    for (pte, &aty_opt) in param_tes.iter().zip(arg_tys.iter()) {
                        if let Some(aty) = aty_opt {
                            self.sema.unify_type_expr(
                                pte, aty, &imp_gens, &mut inf_t, &mut inf_c, imp_mod, None,
                            );
                        }
                    }
                    // When `tgid` is a generic type alias (e.g. `type FxIndexSet<V> = IndexSet<V, FxBuildHasher>`),
                    // resolve through the alias FIRST by mapping `imp_target` positional args onto the alias target,
                    // BEFORE filling `eff_gid`'s own defaults (like `RandomState`) which would shadow the alias's fixed args.
                    if (!inf_t.is_empty() || !inf_c.is_empty())
                        && tgid != eff_gid
                        && let (alias_mod, alias_gens, GenericTypeKind::Alias(aliased_te)) = {
                            let atpl = &self.sema.generic_types[tgid.0 as usize];
                            (atpl.mod_id, atpl.generics.clone(), atpl.kind.clone())
                        }
                    {
                        let mut alias_inf_t = inf_t.clone();
                        let mut alias_inf_c = inf_c.clone();
                        if let (
                            TypeExprKind::Path {
                                args: imp_targs, ..
                            },
                            TypeExprKind::Path {
                                args: alias_targs, ..
                            },
                        ) = (&imp_target.kind, &aliased_te.kind)
                        {
                            for (ita, ata) in imp_targs.iter().zip(alias_targs.iter()) {
                                if let (GenericArg::Type(ite), GenericArg::Type(ate)) = (ita, ata)
                                    && let Some(resolved_t) = self
                                        .try_resolve_under(ite, imp_mod, None, None, &inf_t, &inf_c)
                                {
                                    self.sema.unify_type_expr(
                                        ate,
                                        resolved_t,
                                        &alias_gens,
                                        &mut alias_inf_t,
                                        &mut alias_inf_c,
                                        alias_mod,
                                        None,
                                    );
                                }
                            }
                        }
                        let mut alias_args = Vec::with_capacity(alias_gens.len());
                        for gp in &alias_gens {
                            match gp {
                                GenericParam::Type(__tp) => {
                                    let TypeGenericParam { name: gpn, .. } = __tp.as_ref();
                                    if let Some(&ty) = alias_inf_t.get(gpn) {
                                        alias_args.push(MonoArg::Type(ty));
                                    }
                                }
                                GenericParam::Const(__cp) => {
                                    let ConstGenericParam { name: gpn, .. } = __cp.as_ref();
                                    if let Some(&(v, _)) = alias_inf_c.get(gpn) {
                                        alias_args.push(MonoArg::Const(v));
                                    }
                                }
                            }
                        }
                        if alias_args.len() == alias_gens.len()
                            && let Ok(resolved) = self
                                .sema
                                .instantiate_generic_type_mono(tgid, alias_args, expr.span)
                        {
                            return Some(resolved);
                        }
                    }
                    // Fill default type parameters from the generic type template by position
                    // (e.g. `struct LiteMap<K, V, R = Vec<(K, V)>>` vs `impl<K, V, S> LiteMap<K, V, S>`).
                    if !inf_t.is_empty() || !inf_c.is_empty() {
                        let (t_mod, t_gens) = {
                            let tpl = &self.sema.generic_types[eff_gid.0 as usize];
                            (tpl.mod_id, tpl.generics.clone())
                        };
                        let target_args: &[GenericArg] = match &imp_target.kind {
                            TypeExprKind::Path { args, .. } => args.as_slice(),
                            _ => &[],
                        };
                        let mut sub = SubstEnv {
                            types: inf_t.clone(),
                            consts: inf_c.clone(),
                            ..SubstEnv::default()
                        };
                        for (j, gp) in t_gens.iter().enumerate() {
                            if let GenericParam::Type(__tp) = gp
                                && let TypeGenericParam {
                                    name: gp_name,
                                    default,
                                    ..
                                } = __tp.as_ref()
                            {
                                let pos_param_name = target_args.get(j).and_then(|ga| match ga {
                                    GenericArg::Type(TypeExpr {
                                        kind: TypeExprKind::Path { segs, args },
                                        ..
                                    }) if segs.len() == 1 && args.is_empty() => Some(&segs[0]),
                                    _ => None,
                                });
                                if let Some(ap) = pos_param_name
                                    && let Some(&resolved_t) = inf_t.get(ap)
                                {
                                    sub.types.insert(gp_name.clone(), resolved_t);
                                } else if let Some(GenericArg::Type(ate)) = target_args.get(j)
                                    && let Some(rt) = self
                                        .try_resolve_under(ate, imp_mod, None, None, &inf_t, &inf_c)
                                {
                                    sub.types.insert(gp_name.clone(), rt);
                                } else if let Some(def_te) = default
                                    && !sub.types.contains_key(gp_name)
                                {
                                    self.sema.push_subst(sub.clone());
                                    let dt = self.sema.resolve_type(def_te, t_mod, None).ok();
                                    self.sema.pop_subst();
                                    if let Some(dt) = dt {
                                        sub.types.insert(gp_name.clone(), dt);
                                        inf_t.insert(gp_name.clone(), dt);
                                        if let Some(ap) = pos_param_name
                                            && imp_gens.iter().any(|ig| {
                                                matches!(ig, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == ap })
                                            })
                                        {
                                            inf_t.entry(ap.clone()).or_insert(dt);
                                        }
                                    }
                                }
                            }
                        }
                        if let Some(resolved) =
                            self.try_resolve_under(&imp_target, imp_mod, None, None, &inf_t, &inf_c)
                        {
                            return Some(resolved);
                        }
                        if tgid != eff_gid
                            && let (alias_mod, alias_gens, GenericTypeKind::Alias(aliased_te)) = {
                                let atpl = &self.sema.generic_types[tgid.0 as usize];
                                (atpl.mod_id, atpl.generics.clone(), atpl.kind.clone())
                            }
                        {
                            let mut alias_args = Vec::with_capacity(alias_gens.len());
                            for gp in &alias_gens {
                                match gp {
                                    GenericParam::Type(__tp) => {
                                        let TypeGenericParam { name: gpn, .. } = __tp.as_ref();
                                        if let Some(&ty) = inf_t.get(gpn) {
                                            alias_args.push(MonoArg::Type(ty));
                                        }
                                    }
                                    GenericParam::Const(__cp) => {
                                        let ConstGenericParam { name: gpn, .. } = __cp.as_ref();
                                        if let Some(&(v, _)) = inf_c.get(gpn) {
                                            alias_args.push(MonoArg::Const(v));
                                        }
                                    }
                                }
                            }
                            if alias_args.len() == alias_gens.len()
                                && let Ok(resolved) = self
                                    .sema
                                    .instantiate_generic_type_mono(tgid, alias_args, expr.span)
                            {
                                return Some(resolved);
                            }
                            if let Some(resolved) = self.try_resolve_under(
                                &aliased_te,
                                alias_mod,
                                None,
                                None,
                                &inf_t,
                                &inf_c,
                            ) {
                                return Some(resolved);
                            }
                        }
                    }
                }
            }
        }
        if method == "map"
            && args.len() == 1
            && let ExprKind::Array(es) = &receiver.kind
            && es.iter().any(|e| expr_mentions_ident(e, name))
            && let ExprKind::Path {
                segs: fsegs,
                args: __pa,
            } = &args[0].kind
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
            && fsegs.len() == 2
            && matches!(
                fsegs[1].as_str(),
                "from_le_bytes" | "from_be_bytes" | "from_ne_bytes"
            )
            && let Some(int_ty) = self.sema.resolve_type_path(&fsegs[..1], self.mod_id, None)
            && self.sema.types.is_int(int_ty)
        {
            let nb = self.sema.types.size_of(int_ty);
            let arr_ty = self.sema.types.intern_array(TY_U8, nb);
            for e in es {
                if expr_mentions_ident(e, name)
                    && let Some(t) = self.unwrap_var_use(e, name, arr_ty)
                {
                    return Some(t);
                }
            }
        }
        if method == "push"
            && args.len() == 1
            && let ExprKind::Index { base, index } = &receiver.kind
            && is_var_path(base, name)
            && let Some(tgid) = self.hint_target_gid
            && self.sema.generic_types[tgid.0 as usize].generics.len() == 2
            && let Some(idx_ty) = self.quick_infer_expr_ty(index)
            && let Some(et) = self.quick_infer_expr_ty(&args[0])
            && !self.sema.types.is_unsized(idx_ty)
            && !self.sema.types.is_unsized(et)
            && let Some(vgid) = self.sema.core_vec_gid()
            && let Ok(inner_vt) =
                self.sema
                    .instantiate_generic_type_mono(vgid, vec![MonoArg::Type(et)], expr.span)
            && let Ok(iv_ty) = self.sema.instantiate_generic_type_mono(
                tgid,
                vec![MonoArg::Type(idx_ty), MonoArg::Type(inner_vt)],
                expr.span,
            )
        {
            return Some(iv_ty);
        }
        if method == "push_str"
            && args.len() == 1
            && is_var_path(receiver, name)
            && let Some(str_ty) = self.sema.core_string_ty()
        {
            return Some(str_ty);
        }
        if method == "push"
            && args.len() == 1
            && is_var_path(receiver, name)
            && let Some(tgid) = self.hint_target_gid.or_else(|| {
                (!self.in_pat_hint_scan)
                    .then(|| self.sema.core_vec_gid())
                    .flatten()
            })
            && self.sema.generic_types[tgid.0 as usize].generics.len() == 1
            && !matches!(
                self.sema.generic_types[tgid.0 as usize].name.as_str(),
                "ManuallyDrop"
                    | "MaybeUninit"
                    | "UnsafeCell"
                    | "Cell"
                    | "RefCell"
                    | "Box"
                    | "Rc"
                    | "Arc"
                    | "Pin"
                    | "Option"
                    | "Result"
                    | "SmallVec"
            )
            && !is_untyped_int_expr(&args[0])
            && !is_untyped_float_expr(&args[0])
            && !matches!(
                &args[0].kind,
                ExprKind::Tuple(es) if es.iter().any(|e| is_untyped_int_expr(e) || is_untyped_float_expr(e))
            )
            && let Some(et) = self.quick_infer_expr_ty(&args[0])
            && (et != TY_CHAR || self.hint_target_gid.is_some())
            && !self.sema.types.is_unsized(et)
            && let Ok(vt) =
                self.sema
                    .instantiate_generic_type_mono(tgid, vec![MonoArg::Type(et)], expr.span)
        {
            return Some(vt);
        }
        if method == "copy_from_slice"
            && args.len() == 1
            && is_var_path(receiver, name)
            && let Some(aty) = self.quick_infer_expr_ty(&args[0])
        {
            let inner = self.sema.types.deref_inner(aty).unwrap_or(aty);
            let elem_opt = match *self.sema.types.get(inner) {
                TypeKind::Slice(e) => Some(e),
                TypeKind::Array { elem, .. } => Some(elem),
                _ => self.sema.vec_elem_ty(inner),
            };
            if let Some(elem) = elem_opt
                && !self.sema.types.is_unsized(elem)
            {
                let sl = self.sema.types.intern_slice(elem);
                return Some(self.sema.types.intern_ref(false, sl));
            }
        }
        if method == "extend"
            && args.len() == 1
            && is_var_path(receiver, name)
            && let Some(raw_et) = self.infer_for_iter_elem_ty(&args[0], false)
        {
            let et = if (matches!(&args[0].kind, ExprKind::ByteStrLit(_))
                || matches!(
                    &args[0].kind,
                    ExprKind::Unary {
                        op: UnaryOp::AddrOf,
                        expr: inner,
                    } if matches!(inner.kind, ExprKind::Array(_) | ExprKind::ArrayRepeat { .. })
                ))
                && let Some(inner_t) = self.sema.types.deref_inner(raw_et)
                && !self.sema.types.is_unsized(inner_t)
                && !self.sema.type_is_non_copy_for_capture(inner_t)
            {
                inner_t
            } else {
                raw_et
            };
            let target_gid = self.hint_target_gid.or_else(|| self.sema.core_vec_gid());
            if let Some(tgid) = target_gid
                && {
                    let base_gid = self.unwrap_generic_type_alias(tgid);
                    matches!(
                        self.sema.generic_types[base_gid.0 as usize].name.as_str(),
                        "Vec"
                            | "HashSet"
                            | "BTreeSet"
                            | "VecDeque"
                            | "BinaryHeap"
                            | "IndexSet"
                            | "UnordSet"
                    )
                }
            {
                let (tmod, tgens) = {
                    let tpl = &self.sema.generic_types[tgid.0 as usize];
                    (tpl.mod_id, tpl.generics.clone())
                };
                let mut margs = vec![MonoArg::Type(et)];
                let mut ok = true;
                for gp in tgens.iter().skip(1) {
                    if let GenericParam::Type(__tp) = gp
                        && let TypeGenericParam {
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
                    && let Ok(ct) = self
                        .sema
                        .instantiate_generic_type_mono(tgid, margs, expr.span)
                {
                    return Some(ct);
                }
            }
        }
        if method == "chain"
            && args.len() == 1
            && let Some(tgid) = self.hint_target_gid
            && let Some(raw_iter_elem) = self.infer_for_iter_elem_ty(receiver, false)
        {
            let is_iter_call = matches!(
                &args[0].kind,
                ExprKind::MethodCall(__mc) if { let MethodCallExpr {
                    receiver: ir,
                    method: im,
                    args: ia,
                    ..
                } = __mc.as_ref(); matches!(im.as_str(), "iter" | "iter_mut") && ia.is_empty() && is_var_path(ir, name) })
                || matches!(
                    &args[0].kind,
                    ExprKind::Unary {
                        op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                        expr: ir,
                    } if is_var_path(ir, name)
                );
            let is_into_iter = is_var_path(&args[0], name)
                || matches!(
                    &args[0].kind,
                    ExprKind::MethodCall(__mc) if { let MethodCallExpr {
                        receiver: ir,
                        method: im,
                        args: ia,
                        ..
                    } = __mc.as_ref(); im == "into_iter" && ia.is_empty() && is_var_path(ir, name) });
            if is_iter_call || is_into_iter {
                let elem_ty = if is_iter_call {
                    self.sema
                        .types
                        .deref_inner(raw_iter_elem)
                        .unwrap_or(raw_iter_elem)
                } else {
                    raw_iter_elem
                };
                let base_gid = self.unwrap_generic_type_alias(tgid);
                if matches!(
                    self.sema.generic_types[base_gid.0 as usize].name.as_str(),
                    "Option"
                        | "Vec"
                        | "HashSet"
                        | "BTreeSet"
                        | "VecDeque"
                        | "IndexSet"
                        | "UnordSet"
                ) && let Ok(ct) = self.sema.instantiate_generic_type_mono(
                    tgid,
                    vec![MonoArg::Type(elem_ty)],
                    expr.span,
                ) {
                    return Some(ct);
                }
            }
        }
        if method == "append"
            && args.len() == 1
            && is_var_path(receiver, name)
            && let Some(vgid) = self.sema.core_vec_gid()
            && self.hint_target_gid.is_none_or(|g| g == vgid)
            && let Some(at) = self.quick_infer_expr_ty(&args[0])
            && let Some(inner) = self.sema.types.deref_inner(at)
            && let Some(et) = self.sema.vec_elem_ty(inner)
            && let Ok(vt) =
                self.sema
                    .instantiate_generic_type_mono(vgid, vec![MonoArg::Type(et)], expr.span)
        {
            return Some(vt);
        }
        if method == "extend_from_slice"
            && args.len() == 1
            && is_var_path(receiver, name)
            && let Some(vgid) = self.sema.core_vec_gid()
            && self.hint_target_gid.is_none_or(|g| {
                g == vgid || self.sema.generic_types[g.0 as usize].name == "ManuallyDrop"
            })
            && let Some(at) = self.quick_infer_expr_ty(&args[0])
            && let Some(inner) = self.sema.types.deref_inner(at)
            && let Some(et) = self
                .sema
                .vec_elem_ty(inner)
                .or_else(|| match self.sema.types.get(inner) {
                    TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                    _ => None,
                })
                .or_else(|| {
                    let dtid = self.sema.core_trait_id("ops", "Deref")?;
                    let tgt = self.sema.resolve_assoc_type(inner, Some(dtid), "Target")?;
                    match self.sema.types.get(tgt) {
                        TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                        _ => None,
                    }
                })
            && let Ok(vt) =
                self.sema
                    .instantiate_generic_type_mono(vgid, vec![MonoArg::Type(et)], expr.span)
        {
            return Some(vt);
        }
        if method == "clone_from"
            && args.len() == 1
            && is_var_path(receiver, name)
            && let Some(at) = self.quick_infer_expr_ty(&args[0])
            && let Some(inner) = self.sema.types.deref_inner(at)
        {
            return Some(inner);
        }
        if method == "unwrap_or"
            && args.len() == 1
            && !is_untyped_int_expr(&args[0])
            && !is_untyped_float_expr(&args[0])
            && let Some(ogid) = self.sema.core_option_gid()
            && let Some(et) = self.quick_infer_expr_ty(&args[0])
            && let Ok(ot) =
                self.sema
                    .instantiate_generic_type_mono(ogid, vec![MonoArg::Type(et)], expr.span)
        {
            if is_var_path(receiver, name)
                || matches!(
                    &receiver.kind,
                    ExprKind::MethodCall(__mc) if { let MethodCallExpr {
                        receiver: inner_r,
                        method: inner_m,
                        args: inner_a,
                        ..
                    } = __mc.as_ref(); matches!(inner_m.as_str(), "take" | "cloned" | "copied")
                        && inner_a.is_empty()
                        && is_var_path(inner_r, name) })
            {
                return Some(ot);
            }
            if expr_mentions_ident(receiver, name)
                && let Some(t) = self.unwrap_var_use(receiver, name, ot)
            {
                return Some(t);
            }
        }
        if method == "insert"
            && args.len() == 1
            && is_var_path(receiver, name)
            && let Some(tgid) = self.hint_target_gid
            && Some(self.unwrap_generic_type_alias(tgid)) != self.sema.core_option_gid()
            && self
                .sema
                .find_generic_impl_for_type_template(self.unwrap_generic_type_alias(tgid), method)
                .is_none()
            && let Some(et) = self.quick_infer_expr_ty(&args[0])
            && !self.sema.types.is_unsized(et)
        {
            let (tmod, tgens) = {
                let tpl = &self.sema.generic_types[tgid.0 as usize];
                (tpl.mod_id, tpl.generics.clone())
            };
            let mut margs = vec![MonoArg::Type(et)];
            let mut ok = !tgens.is_empty();
            for gp in tgens.iter().skip(1) {
                if let GenericParam::Type(__tp) = gp
                    && let TypeGenericParam {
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
                && let Ok(ct) = self
                    .sema
                    .instantiate_generic_type_mono(tgid, margs, expr.span)
            {
                return Some(ct);
            }
        }
        if is_var_path(receiver, name)
            && !args.is_empty()
            && let Some(tgid) = self.hint_target_gid
        {
            let eff_tgid = self.unwrap_generic_type_alias(tgid);
            if let Some((_, imp, fdecl, _)) = self
                .sema
                .find_generic_impl_for_type_template(eff_tgid, method)
            {
                let typed_params: Vec<TypeExpr> = fdecl
                    .params
                    .iter()
                    .skip(1)
                    .filter_map(|p| match p {
                        FnParam::Typed { ty, .. } => Some(ty.clone()),
                        _ => None,
                    })
                    .collect();
                if typed_params.len() == args.len() {
                    let mut all_gens = imp.block.generics.clone();
                    all_gens.extend(fdecl.generics.iter().cloned());
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    if !self.hint_target_seed_types.is_empty()
                        && let TypeExprKind::Path { args: targs, .. } = &imp.block.target.kind
                    {
                        let tpl_gens = &self.sema.generic_types[eff_tgid.0 as usize].generics;
                        for (gp, ta) in tpl_gens.iter().zip(targs.iter()) {
                            if let (
                                GenericParam::Type(__tp),
                                GenericArg::Type(TypeExpr {
                                    kind:
                                        TypeExprKind::Path {
                                            segs: ts,
                                            args: tas,
                                        },
                                    ..
                                }),
                            ) = (gp, ta)
                                && let TypeGenericParam { name: tname, .. } = __tp.as_ref()
                                && ts.len() == 1
                                && tas.is_empty()
                                && let Some(&sty) = self.hint_target_seed_types.get(tname)
                            {
                                inf_t.insert(ts[0].clone(), sty);
                            }
                        }
                    }
                    for (a, pte) in args.iter().zip(typed_params.iter()) {
                        if !matches!(a.kind, ExprKind::Closure { .. })
                            && let Some(at) = self.quick_infer_expr_ty(a)
                        {
                            self.sema.unify_type_expr(
                                pte, at, &all_gens, &mut inf_t, &mut inf_c, imp.mod_id, None,
                            );
                            if let TypeExprKind::ImplTrait(__it) = &pte.kind
                                && let ImplTraitTypeExpr {
                                    bounds,
                                    bound_args,
                                    assoc_bounds,
                                } = __it.as_ref()
                                && (!bound_args.is_empty() || !assoc_bounds.is_empty())
                            {
                                let synth = format!("__hint_it_{}", inf_t.len());
                                all_gens.push(GenericParam::Type(Box::new(TypeGenericParam {
                                    name: synth.clone(),
                                    trait_bounds: bounds.clone(),
                                    trait_bound_args: bound_args.clone(),
                                    assoc_bounds: assoc_bounds.clone(),
                                    fn_bound: None,
                                    default: None,
                                    span: pte.span,
                                })));
                                inf_t.insert(synth, at);
                            }
                        }
                    }
                    self.propagate_trait_bound_args(&all_gens, &mut inf_t, &mut inf_c, imp.mod_id);
                    if !inf_t.is_empty() {
                        self.sema
                            .deduce_assoc_bounds(&all_gens, imp.mod_id, &mut inf_t, &mut inf_c);
                    }
                    for (a, pte) in args.iter().zip(typed_params.iter()) {
                        let ExprKind::Closure {
                            params: cparams,
                            body: cbody,
                            ..
                        } = &a.kind
                        else {
                            continue;
                        };
                        let fb_opt: Option<FnBound> = match &pte.kind {
                            TypeExprKind::ImplFn(fb) => Some(fb.as_ref().clone()),
                            TypeExprKind::Path { segs, args: pa }
                                if segs.len() == 1 && pa.is_empty() =>
                            {
                                all_gens.iter().find_map(|gp| match gp {
                                    GenericParam::Type(__tp)
                                        if let TypeGenericParam {
                                            name: gn,
                                            fn_bound: Some(fb),
                                            ..
                                        } = __tp.as_ref()
                                            && gn == &segs[0] =>
                                    {
                                        Some(fb.clone())
                                    }
                                    _ => None,
                                })
                            }
                            _ => None,
                        };
                        let Some(fb) = fb_opt else {
                            continue;
                        };
                        if fb.params.len() != cparams.len() {
                            continue;
                        }
                        let cmark = self.hint_env.len();
                        for (cp, fbp) in cparams.iter().zip(fb.params.iter()) {
                            if let Some(pt) =
                                self.try_resolve_under(fbp, imp.mod_id, None, None, &inf_t, &inf_c)
                            {
                                self.push_pat_hint_bindings(&cp.pat, pt, name);
                            }
                        }
                        let cret = self.quick_infer_expr_ty(cbody);
                        self.hint_env.truncate(cmark);
                        if let (Some(ret_ty), Some(fb_ret)) = (cret, fb.ret.as_deref()) {
                            self.sema.unify_type_expr(
                                fb_ret, ret_ty, &all_gens, &mut inf_t, &mut inf_c, imp.mod_id, None,
                            );
                        }
                    }
                    if let Some(inst) = self.try_resolve_under(
                        &imp.block.target,
                        imp.mod_id,
                        None,
                        None,
                        &inf_t,
                        &inf_c,
                    ) {
                        return Some(inst);
                    }
                }
            }
        }
        if matches!(method, "get_or_insert" | "insert" | "replace")
            && args.len() == 1
            && let Some(ogid) = self.sema.core_option_gid()
            && self
                .hint_target_gid
                .is_none_or(|g| self.unwrap_generic_type_alias(g) == ogid)
            && let Some(et) = self.quick_infer_expr_ty(&args[0])
            && let Ok(ot) =
                self.sema
                    .instantiate_generic_type_mono(ogid, vec![MonoArg::Type(et)], expr.span)
        {
            if is_var_path(receiver, name) {
                return Some(ot);
            }
            let mut cur = receiver;
            let mut slice_depth = 0usize;
            loop {
                match &cur.kind {
                    ExprKind::Try(inner) => cur = inner,
                    ExprKind::MethodCall(__mc)
                        if let MethodCallExpr {
                            receiver: r2,
                            method: m2,
                            ..
                        } = __mc.as_ref()
                            && matches!(
                                m2.as_str(),
                                "context"
                                    | "with_context"
                                    | "unwrap"
                                    | "expect"
                                    | "ok_or"
                                    | "ok_or_else"
                            ) =>
                    {
                        cur = r2;
                    }
                    ExprKind::MethodCall(__mc)
                        if let MethodCallExpr {
                            receiver: r2,
                            method: m2,
                            args: a2,
                            ..
                        } = __mc.as_ref()
                            && matches!(m2.as_str(), "get" | "get_mut")
                            && a2.len() == 1 =>
                    {
                        slice_depth += 1;
                        cur = r2;
                    }
                    ExprKind::Index { base, index }
                        if !matches!(index.kind, ExprKind::Range { .. }) =>
                    {
                        slice_depth += 1;
                        cur = base;
                    }
                    _ => break,
                }
            }
            if slice_depth > 0 && is_var_path(cur, name) {
                let mut wrapped = ot;
                for _ in 0..slice_depth {
                    wrapped = self.sema.types.intern_slice(wrapped);
                }
                return Some(wrapped);
            }
        }
        if matches!(method, "map_or" | "map_or_else")
            && args.len() == 2
            && is_var_path(receiver, name)
            && let ExprKind::Closure {
                params: cparams,
                body: cbody,
                ..
            } = &args[1].kind
            && cparams.len() == 1
            && let PatKind::Ident {
                name: pname,
                subpat: None,
                ..
            } = &cparams[0].pat.kind
            && let Some(ogid) = self.sema.core_option_gid()
            && self.hint_target_gid.is_none_or(|g| g == ogid)
            && let Some(inner_t) = {
                let saved_tg = self.hint_target_gid.take();
                let r = self.scan_expr_for_var_hint(pname, cbody);
                self.hint_target_gid = saved_tg;
                r
            }
            && !self.sema.types.is_unsized(inner_t)
            && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                ogid,
                vec![MonoArg::Type(inner_t)],
                expr.span,
            )
        {
            return Some(ot);
        }
        if matches!(method, "or_insert" | "or_insert_with")
            && args.len() == 1
            && let ExprKind::MethodCall(__mc) = &receiver.kind
            && let MethodCallExpr {
                receiver: erecv,
                method: em,
                args: eargs,
                ..
            } = __mc.as_ref()
            && em == "entry"
            && eargs.len() == 1
            && let ExprKind::MethodCall(__mc) = &erecv.kind
            && let MethodCallExpr {
                receiver: grecv,
                method: gm,
                args: gargs,
                ..
            } = __mc.as_ref()
            && gm == "get_or_insert_with"
            && gargs.len() == 1
            && is_var_path(grecv, name)
            && let Some(ogid) = self.sema.core_option_gid()
            && let Some(map_gid) = match &gargs[0].kind {
                ExprKind::Path { segs, .. } if segs.len() >= 2 => self
                    .sema
                    .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id),
                ExprKind::Closure { body, .. } => self.extract_unannotated_ctor_gid(body),
                _ => None,
            }
            && let Some(key_ty) = self.quick_infer_expr_ty(&eargs[0])
            && let Some(val_ty) = if method == "or_insert" {
                self.quick_infer_expr_ty(&args[0])
            } else if let ExprKind::Closure { body, .. } = &args[0].kind {
                self.quick_infer_expr_ty(body)
            } else {
                None
            }
            && !self.sema.types.is_unsized(key_ty)
            && !self.sema.types.is_unsized(val_ty)
        {
            let (tmod, tgens) = {
                let tpl = &self.sema.generic_types[map_gid.0 as usize];
                (tpl.mod_id, tpl.generics.clone())
            };
            let mut margs = vec![MonoArg::Type(key_ty), MonoArg::Type(val_ty)];
            let mut ok = tgens.len() >= 2;
            for gp in tgens.iter().skip(2) {
                if let GenericParam::Type(__tp) = gp
                    && let TypeGenericParam {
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
                && let Ok(mty) = self
                    .sema
                    .instantiate_generic_type_mono(map_gid, margs, expr.span)
                && let Ok(oty) = self.sema.instantiate_generic_type_mono(
                    ogid,
                    vec![MonoArg::Type(mty)],
                    expr.span,
                )
            {
                return Some(oty);
            }
        }
        if matches!(method, "insert" | "push")
            && !args.is_empty()
            && let ExprKind::Field {
                base: fbase,
                field: FieldName::Index(fi),
            } = &receiver.kind
            && let ExprKind::MethodCall(__mc) = &fbase.kind
            && let MethodCallExpr {
                receiver: grecv,
                method: gm,
                args: gargs,
                ..
            } = __mc.as_ref()
            && gm == "get_or_insert_with"
            && gargs.len() == 1
            && is_var_path(grecv, name)
            && let ExprKind::Closure { body: gbody, .. } = &gargs[0].kind
            && let ExprKind::Tuple(tup_es) = &gbody.kind
            && let Some(slot_e) = tup_es.get(*fi as usize)
            && let Some(slot_gid) = self.extract_unannotated_ctor_gid(slot_e)
            && let Some(ogid) = self.sema.core_option_gid()
        {
            let mut slot_tys = Vec::with_capacity(tup_es.len());
            let mut all_ok = true;
            for (si, se) in tup_es.iter().enumerate() {
                if si == *fi as usize {
                    let arg_tys: Option<Vec<TypeId>> =
                        args.iter().map(|a| self.quick_infer_expr_ty(a)).collect();
                    let req_n = self.sema.generic_types[slot_gid.0 as usize]
                        .generics
                        .iter()
                        .filter(|g| matches!(g, GenericParam::Type(__tp) if matches!(__tp.as_ref(), TypeGenericParam { default: None, .. })))
                        .count();
                    if let Some(ats) = arg_tys
                        && ats.len() == req_n
                        && ats.iter().all(|&t| !self.sema.types.is_unsized(t))
                        && let Ok(cty) = self.sema.instantiate_generic_type_mono(
                            slot_gid,
                            ats.into_iter().map(MonoArg::Type).collect(),
                            slot_e.span,
                        )
                    {
                        slot_tys.push(cty);
                    } else {
                        all_ok = false;
                        break;
                    }
                } else if let Some(st) = self.quick_infer_expr_ty(se)
                    && !self.sema.types.is_unsized(st)
                {
                    slot_tys.push(st);
                } else {
                    all_ok = false;
                    break;
                }
            }
            if all_ok {
                let tup_ty = self.sema.types.intern_tuple(slot_tys);
                if let Ok(ot) = self.sema.instantiate_generic_type_mono(
                    ogid,
                    vec![MonoArg::Type(tup_ty)],
                    expr.span,
                ) {
                    return Some(ot);
                }
            }
        }
        if method == "get_or_insert_with"
            && args.len() == 1
            && let Some(ogid) = self.sema.core_option_gid()
        {
            let mut cur = receiver;
            let mut slice_depth = 0usize;
            while let ExprKind::Index { base, index } = &cur.kind
                && !matches!(index.kind, ExprKind::Range { .. })
            {
                slice_depth += 1;
                cur = base;
            }
            if is_var_path(cur, name) {
                let ret_ty = match &args[0].kind {
                    ExprKind::Closure { body, .. } => self.quick_infer_expr_ty(body),
                    _ => self.quick_infer_expr_ty(&args[0]).and_then(|ft| {
                        match self.sema.types.get(ft) {
                            TypeKind::FnPtr(fp) => Some(fp.ret),
                            _ => None,
                        }
                    }),
                };
                if let Some(et) = ret_ty
                    && let Ok(mut ot) = self.sema.instantiate_generic_type_mono(
                        ogid,
                        vec![MonoArg::Type(et)],
                        expr.span,
                    )
                {
                    for _ in 0..slice_depth {
                        ot = self.sema.types.intern_slice(ot);
                    }
                    return Some(ot);
                }
            }
        }
        // Infer receiver type from same-type integer methods like `min_cap.max(cap)`.
        if is_var_path(receiver, name)
            && args.len() == 1
            && matches!(
                method,
                "min"
                    | "max"
                    | "checked_add"
                    | "checked_sub"
                    | "checked_mul"
                    | "checked_div"
                    | "checked_rem"
                    | "wrapping_add"
                    | "wrapping_sub"
                    | "wrapping_mul"
                    | "saturating_add"
                    | "saturating_sub"
                    | "saturating_mul"
                    | "overflowing_add"
                    | "overflowing_sub"
                    | "overflowing_mul"
            )
            && let Some(aty) = self.quick_infer_expr_ty(&args[0])
            && self.sema.types.is_int(aty)
        {
            return Some(aty);
        }
        // Infer `input` argument type in `rpc.call(Enum::Variant, input)` /
        // `rpc.call_failable(Enum::Variant, input)` from the variant's `Rpc<I, R>` payload.
        if matches!(method, "call" | "call_failable")
            && args.len() == 2
            && expr_mentions_ident(&args[1], name)
        {
            let rpc_ty_opt = match &args[0].kind {
                ExprKind::Path { segs, args: __pa }
                    if __pa.parent_ty_args().is_empty() && __pa.ty_args().is_empty() =>
                {
                    self.sema
                        .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                        .and_then(|(ety, vidx)| match self.sema.types.get(ety) {
                            TypeKind::Enum(et) => et
                                .variants
                                .get(vidx)
                                .and_then(|v| (v.fields.len() == 1).then(|| v.fields[0].ty)),
                            _ => None,
                        })
                }
                ExprKind::Closure {
                    params: cparams,
                    body: cbody,
                    ..
                } if cparams.len() == 1 => {
                    if let ExprKind::Call {
                        callee,
                        args: cargs,
                    } = &cbody.kind
                        && cargs.len() == 1
                        && let ExprKind::Path { segs, args: __pa } = &callee.kind
                        && __pa.parent_ty_args().is_empty()
                        && __pa.ty_args().is_empty()
                    {
                        self.sema
                            .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                            .and_then(|(ety, vidx)| match self.sema.types.get(ety) {
                                TypeKind::Enum(et) => et
                                    .variants
                                    .get(vidx)
                                    .and_then(|v| (v.fields.len() == 1).then(|| v.fields[0].ty)),
                                _ => None,
                            })
                    } else {
                        None
                    }
                }
                _ => None,
            };
            if let Some(rpc_ty) = rpc_ty_opt
                && let Some((rgid, rmargs)) = self.sema.mono_type_origin.get(&rpc_ty).cloned()
                && self.sema.generic_types[rgid.0 as usize].name == "Rpc"
                && let Some(&MonoArg::Type(input_ty)) = rmargs.first()
                && let Some(t) = self.unwrap_var_use(&args[1], name, input_ty)
            {
                return Some(t);
            }
        }
        self.scan_method_call_traits_var_hint(name, expr, receiver, method, method_ty_args, args)
    }
}
