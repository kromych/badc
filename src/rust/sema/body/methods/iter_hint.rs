//! Iterator element type inference and item-hinted iterator chain checking.

use super::*;

impl<'a> BodyChecker<'a> {
    pub(super) fn infer_map_fn_path_err(&mut self, receiver: &Expr) -> Option<TypeId> {
        let ExprKind::MethodCall(__mc) = &receiver.kind else {
            return None;
        };
        let MethodCallExpr {
            method: rm,
            args: rargs,
            ..
        } = __mc.as_ref();
        if rm != "map" || rargs.len() != 1 {
            return None;
        }
        let fsegs: &[String] = match &rargs[0].kind {
            ExprKind::Path { segs, .. } => segs.as_slice(),
            ExprKind::Closure { body, .. } => {
                let mut cur = body.as_ref();
                while let ExprKind::Block { block, .. } = &cur.kind {
                    if let Some(t) = block.tail.as_deref() {
                        cur = t;
                    } else {
                        break;
                    }
                }
                if let ExprKind::Call { callee, .. } = &cur.kind
                    && let ExprKind::Path { segs, .. } = &callee.kind
                {
                    segs.as_slice()
                } else {
                    return None;
                }
            }
            _ => return None,
        };
        let mut ret_info: Option<(usize, TypeExpr, Option<TypeId>)> = None;
        if fsegs.len() >= 2
            && let Some(parent_ty) =
                self.sema
                    .resolve_type_path(&fsegs[..fsegs.len() - 1], self.mod_id, self.self_ty)
        {
            let mname = fsegs.last().unwrap().as_str();
            if let Some((_, _, fdecl, _, fn_mod, _)) =
                self.sema.find_generic_impl_method(parent_ty, mname)
                && let Some(rte) = fdecl.ret.clone()
            {
                ret_info = Some((fn_mod, rte, Some(parent_ty)));
            }
        } else if let Some(gfid) = self.sema.resolve_generic_fn_path(fsegs, self.mod_id) {
            let gf = &self.sema.generic_fns[gfid.0 as usize];
            if let Some(rte) = gf.decl.ret.clone() {
                ret_info = Some((gf.mod_id, rte, None));
            }
        }
        if let Some((rmod, rte, rself)) = ret_info {
            let (umod, exp_te) = self.expand_type_alias_for_unify(rmod, rte);
            if let TypeExprKind::Path {
                segs: rsegs,
                args: rargs,
            } = &exp_te.kind
                && rsegs.last().map(String::as_str) == Some("Result")
                && let Some(GenericArg::Type(err_te)) = rargs.get(1)
                && !super::super::ast_util::type_expr_has_infer(err_te)
            {
                return self.sema.resolve_type(err_te, umod, rself).ok();
            }
            return None;
        }
        if fsegs.len() >= 2
            && let Some(parent_ty) =
                self.sema
                    .resolve_type_path(&fsegs[..fsegs.len() - 1], self.mod_id, self.self_ty)
            && let Some(fid) = self
                .sema
                .get_inherent_method(parent_ty, fsegs.last().unwrap().as_str())
            && let TypeKind::Enum(ret_et) =
                self.sema.types.get(self.sema.fn_sigs[fid.0 as usize].ret)
        {
            return ret_et
                .variants
                .iter()
                .find(|v| v.name == "Err" && v.fields.len() == 1)
                .map(|v| v.fields[0].ty);
        }
        if let Some(fid) = self.sema.resolve_fn_path(fsegs, self.mod_id, self.self_ty)
            && let TypeKind::Enum(ret_et) =
                self.sema.types.get(self.sema.fn_sigs[fid.0 as usize].ret)
        {
            return ret_et
                .variants
                .iter()
                .find(|v| v.name == "Err" && v.fields.len() == 1)
                .map(|v| v.fields[0].ty);
        }
        None
    }

    pub(in super::super) fn infer_collect_elem_ty(
        &mut self,
        receiver: &Expr,
        ty_args: &[GenericArg],
        expected: Option<TypeId>,
    ) -> Option<TypeId> {
        let exp_compat = expected.filter(|&exp| {
            let Some(GenericArg::Type(TypeExpr {
                kind: TypeExprKind::Path { segs, .. },
                ..
            })) = ty_args.first()
            else {
                return true;
            };
            let Some(raw_gid) = self.sema.resolve_generic_type_path(segs, self.mod_id) else {
                return true;
            };
            let want_gid = self.unwrap_generic_type_alias(raw_gid);
            let same_gid = self
                .sema
                .mono_type_origin
                .get(&exp)
                .map(|(g, _)| self.unwrap_generic_type_alias(*g))
                == Some(want_gid);
            if same_gid {
                return true;
            }
            if Some(want_gid) == self.sema.core_vec_gid() {
                let inner = self
                    .sema
                    .box_inner_ty(exp)
                    .or_else(|| self.sema.rc_inner_ty(exp))
                    .unwrap_or(exp);
                if matches!(self.sema.types.get(inner), TypeKind::Slice(_)) {
                    return true;
                }
            }
            false
        });
        let target_b = exp_compat.or_else(|| {
            if let Some(GenericArg::Type(te)) = ty_args.first() {
                if !super::super::ast_util::type_expr_has_infer(te) {
                    return self.sema.resolve_type(te, self.mod_id, self.self_ty).ok();
                }
                if let Some(ok_ty) = self.try_ok_hint
                    && let TypeExprKind::Path { segs, .. } = &te.kind
                    && let Some(raw_gid) = self.sema.resolve_generic_type_path(segs, self.mod_id)
                {
                    let gid = self.unwrap_generic_type_alias(raw_gid);
                    if Some(gid) == self.sema.core_option_gid() {
                        return self
                            .sema
                            .instantiate_generic_type_mono(
                                gid,
                                vec![MonoArg::Type(ok_ty)],
                                receiver.span,
                            )
                            .ok();
                    }
                    if Some(gid) == self.sema.core_result_gid() {
                        let mut eff_ok_ty = ok_ty;
                        if let TypeExprKind::Path { args: targs, .. } = &te.kind
                            && let Some(GenericArg::Type(TypeExpr {
                                kind: TypeExprKind::Path { segs: ok_segs, .. },
                                ..
                            })) = targs.first()
                            && let Some(ok_gid) = self
                                .sema
                                .resolve_generic_type_path(ok_segs, self.mod_id)
                                .map(|g| self.unwrap_generic_type_alias(g))
                            && self.sema.mono_type_origin.get(&eff_ok_ty).map(|(g, _)| *g)
                                != Some(ok_gid)
                        {
                            if Some(ok_gid) == self.sema.core_vec_gid() {
                                let inner_sl =
                                    self.sema.types.deref_inner(eff_ok_ty).unwrap_or(eff_ok_ty);
                                if let TypeKind::Slice(el) = *self.sema.types.get(inner_sl)
                                    && !self.sema.types.is_unsized(el)
                                    && let Ok(vty) = self.sema.instantiate_generic_type_mono(
                                        ok_gid,
                                        vec![MonoArg::Type(el)],
                                        receiver.span,
                                    )
                                {
                                    eff_ok_ty = vty;
                                } else {
                                    return None;
                                }
                            } else {
                                return None;
                            }
                        }
                        let alias_err = if raw_gid != gid
                            && let crate::rust::sema::generics::GenericTypeKind::Alias(aliased) =
                                self.sema.generic_types[raw_gid.0 as usize].kind.clone()
                            && let alias_mod = self.sema.generic_types[raw_gid.0 as usize].mod_id
                            && let TypeExprKind::Path { args: aargs, .. } = &aliased.kind
                            && let Some(GenericArg::Type(err_te)) = aargs.get(1)
                            && !super::super::ast_util::type_expr_has_infer(err_te)
                        {
                            self.sema.resolve_type(err_te, alias_mod, None).ok()
                        } else {
                            None
                        };
                        let skip_ret_err_hint = alias_err.is_none()
                            && matches!(
                                &receiver.kind,
                                ExprKind::MethodCall(__mc)
                                    if { let MethodCallExpr { method: rm, args: rargs, .. } = __mc.as_ref(); rm == "map"
                                        && rargs.len() == 1
                                        && matches!(
                                            &rargs[0].kind,
                                            ExprKind::Closure { body, .. }
                                                if !super::super::expr_needs_inference_hint(body)
                                                    && !self.expr_has_unbound_generic_ret(body)
                                        ) });
                        let map_and_then_err: Option<TypeId> = if alias_err.is_none()
                            && let ExprKind::MethodCall(__mc) = &receiver.kind && let MethodCallExpr {
                                receiver: map_recv,
                                method: rm,
                                args: rargs,
                                ..
                            } = __mc.as_ref()
                            && rm == "map"
                            && rargs.len() == 1
                            && let ExprKind::Closure {
                                params: cparams,
                                body: cbody,
                                ..
                            } = &rargs[0].kind
                            && cparams.len() == 1
                            && let PatKind::Ident {
                                name: pname,
                                subpat: None,
                                ..
                            } = &cparams[0].pat.kind
                            && let ExprKind::MethodCall(__mc) = &cbody.kind && let MethodCallExpr {
                                receiver: at_recv,
                                method: at_m,
                                ..
                            } = __mc.as_ref()
                            && matches!(at_m.as_str(), "and_then" | "map")
                            && super::super::is_var_path(at_recv, pname)
                            && let Some(item_ty) = self
                                .quick_infer_expr_ty(map_recv)
                                .and_then(|mr_ty| {
                                    let it_tid = self.sema.core_trait_id("iter", "Iterator")?;
                                    self.sema.resolve_assoc_type(mr_ty, Some(it_tid), "Item")
                                })
                                .or_else(|| self.infer_for_iter_elem_ty(map_recv, false))
                            && let TypeKind::Enum(iet) = self.sema.types.get(item_ty)
                        {
                            iet.variants
                                .iter()
                                .find(|v| v.name == "Err" && v.fields.len() == 1)
                                .map(|v| v.fields[0].ty)
                        } else {
                            None
                        };
                        let map_fn_path_err: Option<TypeId> =
                            if alias_err.is_none() && map_and_then_err.is_none() {
                                self.infer_map_fn_path_err(receiver)
                            } else {
                                None
                            };
                        let err_ty = if skip_ret_err_hint {
                            None
                        } else {
                            alias_err
                                .or(map_and_then_err)
                                .or(map_fn_path_err)
                                .or(self.try_err_hint)
                                .or_else(|| {
                                    if !self.is_inferring_ret
                                        && let TypeKind::Enum(et) = self.sema.types.get(self.ret_ty)
                                    {
                                        et.variants
                                            .iter()
                                            .find(|v| v.name == "Err" && v.fields.len() == 1)
                                            .map(|v| v.fields[0].ty)
                                    } else {
                                        None
                                    }
                                })
                        }?;
                        return self
                            .sema
                            .instantiate_generic_type_mono(
                                gid,
                                vec![MonoArg::Type(eff_ok_ty), MonoArg::Type(err_ty)],
                                receiver.span,
                            )
                            .ok();
                    }
                }
            }
            None
        })?;
        if let Some(elem) = self.sema.vec_elem_ty(target_b) {
            return Some(elem);
        }
        if let Some(bi) = self.sema.box_inner_ty(target_b)
            && let TypeKind::Slice(elem) = *self.sema.types.get(bi)
        {
            return Some(elem);
        }
        if let Some((ogid, margs)) = self.sema.mono_type_origin.get(&target_b).cloned() {
            if Some(ogid) == self.sema.core_option_gid() {
                if let Some(&MonoArg::Type(v_ty)) = margs.first()
                    && let Some(a_ty) = self.infer_collect_elem_ty(receiver, &[], Some(v_ty))
                {
                    return self
                        .sema
                        .instantiate_generic_type_mono(
                            ogid,
                            vec![MonoArg::Type(a_ty)],
                            receiver.span,
                        )
                        .ok();
                }
                return None;
            }
            if Some(ogid) == self.sema.core_result_gid() {
                if margs.len() == 2
                    && let (MonoArg::Type(v_ty), MonoArg::Type(e_ty)) = (&margs[0], &margs[1])
                    && let Some(a_ty) = self.infer_collect_elem_ty(receiver, &[], Some(*v_ty))
                {
                    return self
                        .sema
                        .instantiate_generic_type_mono(
                            ogid,
                            vec![MonoArg::Type(a_ty), MonoArg::Type(*e_ty)],
                            receiver.span,
                        )
                        .ok();
                }
                return None;
            }
        }
        if let Some(fi_tid) = self.sema.core_trait_id("iter", "FromIterator") {
            let mut cands: Vec<TypeId> = Vec::new();
            let mut has_generic_fi = false;
            self.sema.sync_trait_impl_index();
            let fi_idxs = self.sema.collect_trait_impl_candidates(fi_tid, target_b);
            for idx in fi_idxs {
                let imp_mod = self.sema.trait_impls[idx].mod_id;
                let imp_block = self.sema.trait_impls[idx].block.clone();
                if let Some(subst) = self.sema.match_impl_target(
                    &imp_block.generics,
                    &imp_block.target,
                    target_b,
                    imp_mod,
                ) && let Some((_, ref targs)) = imp_block.trait_path
                    && let Some(GenericArg::Type(elem_te)) = targs.first()
                {
                    self.sema.push_subst(subst);
                    let et = self
                        .sema
                        .resolve_type(elem_te, imp_mod, Some(target_b))
                        .ok();
                    self.sema.pop_subst();
                    if let Some(t) = et
                        && !cands.contains(&t)
                    {
                        cands.push(t);
                    }
                } else if !imp_block.generics.is_empty()
                    && !matches!(
                        &imp_block.target.kind,
                        TypeExprKind::Path { segs, .. }
                            if segs.len() == 1
                                && imp_block.generics.iter().any(|g| {
                                    matches!(g, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == &segs[0] })
                                })
                    )
                {
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    self.sema.unify_type_expr(
                        &imp_block.target,
                        target_b,
                        &imp_block.generics,
                        &mut inf_t,
                        &mut inf_c,
                        imp_mod,
                        None,
                    );
                    if self.try_resolve_under(
                        &imp_block.target,
                        imp_mod,
                        None,
                        None,
                        &inf_t,
                        &inf_c,
                    ) == Some(target_b)
                    {
                        has_generic_fi = true;
                    }
                }
            }
            if cands.len() == 1 {
                return Some(cands[0]);
            }
            if cands.is_empty() && has_generic_fi {
                return None;
            }
            if cands.len() > 1 {
                // Disambiguate when a collection implements `FromIterator` for multiple item
                // types (e.g. `Punctuated<T, P>` for both `T` and `Pair<T, P>`).
                let inner_item_expr = match &receiver.kind {
                    ExprKind::MethodCall(__mc)
                        if let MethodCallExpr {
                            receiver: r,
                            method,
                            args,
                            ..
                        } = __mc.as_ref()
                            && method == "into_iter"
                            && args.is_empty() =>
                    {
                        match &r.kind {
                            ExprKind::Call { callee, args: ca }
                                if ca.len() == 1
                                    && matches!(
                                        &callee.kind,
                                        ExprKind::Path { segs, .. }
                                            if segs.last().map(String::as_str) == Some("Some")
                                    ) =>
                            {
                                Some(&ca[0])
                            }
                            _ => Some(r.as_ref()),
                        }
                    }
                    _ => None,
                };
                if let Some(ie) = inner_item_expr {
                    let item_gid = match &ie.kind {
                        ExprKind::Call { callee, .. } => match &callee.kind {
                            ExprKind::Path { segs, .. } => self
                                .sema
                                .resolve_generic_enum_variant_path(segs, self.mod_id)
                                .map(|(g, _)| g)
                                .or_else(|| self.sema.resolve_generic_type_path(segs, self.mod_id)),
                            _ => None,
                        },
                        ExprKind::Path { segs, .. } => self
                            .sema
                            .resolve_generic_enum_variant_path(segs, self.mod_id)
                            .map(|(g, _)| g),
                        _ => None,
                    };
                    if let Some(igid) = item_gid
                        && let Some(&matched) = cands.iter().find(|&&ct| {
                            self.sema
                                .mono_type_origin
                                .get(&ct)
                                .is_some_and(|(og, _)| *og == igid)
                        })
                    {
                        return Some(matched);
                    }
                    if let Some(qt) = self.quick_infer_expr_ty(ie)
                        && cands.contains(&qt)
                    {
                        return Some(qt);
                    }
                }
                return None;
            }
        }
        self.sema
            .core_trait_id("iter", "IntoIterator")
            .and_then(|iitid| self.sema.resolve_assoc_type(target_b, Some(iitid), "Item"))
    }

    pub(super) fn infer_closure_param_ty_from_ret(
        &mut self,
        pat: &Pat,
        body: &Expr,
        ret_ty: TypeId,
    ) -> Option<TypeId> {
        fn collect_expr_bindings(
            sema: &Sema,
            expr: &Expr,
            ty: TypeId,
            out: &mut BTreeMap<String, TypeId>,
        ) {
            match &expr.kind {
                ExprKind::Path { segs, args: __pa }
                    if segs.len() == 1
                        && __pa.parent_ty_args().is_empty()
                        && __pa.ty_args().is_empty() =>
                {
                    out.entry(segs[0].clone()).or_insert(ty);
                }
                ExprKind::Tuple(es) => {
                    if let TypeKind::Tuple(ts) = sema.types.get(ty)
                        && ts.elems.len() == es.len()
                    {
                        for (e, &t) in es.iter().zip(ts.elems.iter()) {
                            collect_expr_bindings(sema, e, t, out);
                        }
                    }
                }
                ExprKind::Unary {
                    op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                    expr: inner,
                } => {
                    if let TypeKind::Ref { inner: it, .. } = *sema.types.get(ty) {
                        collect_expr_bindings(sema, inner, it, out);
                    }
                }
                _ => {}
            }
        }
        fn build_pat_ty(
            sema: &mut Sema,
            pat: &Pat,
            map: &BTreeMap<String, TypeId>,
        ) -> Option<TypeId> {
            match &pat.kind {
                PatKind::Ident {
                    name, subpat: None, ..
                } => map.get(name).copied(),
                PatKind::Tuple { elems, .. } => {
                    let mut tys = Vec::with_capacity(elems.len());
                    for p in elems {
                        tys.push(build_pat_ty(sema, p, map)?);
                    }
                    Some(sema.types.intern_tuple(tys))
                }
                _ => None,
            }
        }
        let mut map = BTreeMap::new();
        collect_expr_bindings(self.sema, body, ret_ty, &mut map);
        if map.is_empty() {
            return None;
        }
        build_pat_ty(self.sema, pat, &map)
    }

    pub(in crate::rust::sema) fn check_iter_expr_with_item_hint(
        &mut self,
        expr: &Expr,
        item_ty: TypeId,
    ) -> Result<HirExpr, RustError> {
        let skip_iter_hint = matches!(
            &expr.kind,
            ExprKind::MethodCall(__mc) if { let MethodCallExpr {
                receiver,
                method,
                ty_args,
                args,
            } = __mc.as_ref(); ty_args.is_empty()
                && ((method == "map"
                    && args.len() == 1
                    && matches!(&args[0].kind, ExprKind::Closure { .. }))
                    || (method == "into_iter"
                        && args.is_empty()
                        && matches!(&receiver.kind, ExprKind::Array(es) if !es.is_empty()))) });
        if !skip_iter_hint && let Some(hint) = self.infer_iter_expr_hint(expr, item_ty) {
            return self.check_expr(expr, Some(hint));
        }
        if let ExprKind::MethodCall(__mc) = &expr.kind
            && let MethodCallExpr {
                receiver,
                method: sm,
                ty_args: sta,
                args: sargs,
            } = __mc.as_ref()
            && sm == "enumerate"
            && sta.is_empty()
            && sargs.is_empty()
            && let TypeKind::Tuple(tt) = self.sema.types.get(item_ty).clone()
            && tt.elems.len() == 2
            && tt.elems[0] == TY_USIZE
        {
            let hrecv = self.check_iter_expr_with_item_hint(receiver, tt.elems[1])?;
            return self.check_method_call_on_hir(
                hrecv,
                receiver.span,
                sm,
                sta,
                sargs,
                None,
                expr.span,
                0,
            );
        }
        if let ExprKind::MethodCall(__mc) = &expr.kind
            && let MethodCallExpr {
                method: sm,
                ty_args: sta,
                args: sargs,
                ..
            } = __mc.as_ref()
            && sm == "array_windows"
            && sta.is_empty()
            && sargs.is_empty()
            && let inner_item = self.sema.types.deref_inner(item_ty).unwrap_or(item_ty)
            && let TypeKind::Array { elem, len } = *self.sema.types.get(inner_item)
            && let Some(aw_gid) = self.sema.resolve_generic_type_path(
                &[
                    String::new(),
                    String::from("core"),
                    String::from("slice"),
                    String::from("ArrayWindows"),
                ],
                self.mod_id,
            )
            && let Ok(aw_ty) = self.sema.instantiate_generic_type_mono(
                aw_gid,
                vec![MonoArg::Type(elem), MonoArg::Const(len as i128)],
                expr.span,
            )
        {
            return self.check_expr(expr, Some(aw_ty));
        }
        if let ExprKind::Try(try_inner) = &expr.kind {
            let mut inner_cur = try_inner.as_ref();
            while let ExprKind::MethodCall(__mc) = &inner_cur.kind
                && let MethodCallExpr {
                    receiver: mr,
                    method: mm,
                    args: margs,
                    ..
                } = __mc.as_ref()
                && matches!(mm.as_str(), "map_err" | "inspect_err" | "context")
                && margs.len() == 1
            {
                inner_cur = mr;
            }
            if let ExprKind::MethodCall(__mc) = &inner_cur.kind
                && let MethodCallExpr {
                    method: qm,
                    args: qargs,
                    ..
                } = __mc.as_ref()
                && qm == "query_map"
                && qargs.len() == 2
                && matches!(qargs[1].kind, ExprKind::Closure { .. })
            {
                let prev_ci = self.expected_closure_iter_item.replace(item_ty);
                let res = self.check_expr(expr, None);
                self.expected_closure_iter_item = prev_ci;
                return res;
            }
        }
        if let ExprKind::MethodCall(__mc) = &expr.kind
            && let MethodCallExpr {
                receiver,
                method: sm,
                ty_args: sta,
                args: sargs,
            } = __mc.as_ref()
            && sm == "into_iter"
            && sta.is_empty()
            && sargs.is_empty()
            && let ExprKind::Try(inner) = &receiver.kind
            && let ExprKind::MethodCall(__mc) = &inner.kind
            && let MethodCallExpr {
                receiver: col_recv,
                method: cm,
                ty_args: cta,
                args: cargs,
            } = __mc.as_ref()
            && cm == "collect"
            && cargs.is_empty()
            && cta.len() == 1
            && let GenericArg::Type(TypeExpr {
                kind:
                    TypeExprKind::Path {
                        segs: rsegs,
                        args: rargs,
                    },
                ..
            }) = &cta[0]
            && let Some(res_gid) = self.sema.core_result_gid()
            && self
                .sema
                .resolve_generic_type_path(rsegs, self.mod_id)
                .map(|g| self.unwrap_generic_type_alias(g))
                == Some(res_gid)
            && let Some(GenericArg::Type(TypeExpr {
                kind:
                    TypeExprKind::Path {
                        segs: vsegs,
                        args: vargs,
                    },
                ..
            })) = rargs.first()
            && let Some(vec_gid) = self.sema.core_vec_gid()
            && self
                .sema
                .resolve_generic_type_path(vsegs, self.mod_id)
                .map(|g| self.unwrap_generic_type_alias(g))
                == Some(vec_gid)
            && vargs.len() == 1
            && matches!(&vargs[0], GenericArg::Type(t) if super::super::ast_util::type_expr_has_infer(t))
            && !self.sema.types.is_unsized(item_ty)
        {
            let err_ty_opt = if let TypeKind::Enum(et) = self.sema.types.get(self.ret_ty) {
                et.variants
                    .iter()
                    .find(|v| v.name == "Err" && v.fields.len() == 1)
                    .map(|v| v.fields[0].ty)
            } else {
                None
            };
            if let Some(err_ty) = err_ty_opt
                && let Ok(res_item_ty) = self.sema.instantiate_generic_type_mono(
                    res_gid,
                    vec![MonoArg::Type(item_ty), MonoArg::Type(err_ty)],
                    inner.span,
                )
                && let Ok(vec_ty) = self.sema.instantiate_generic_type_mono(
                    vec_gid,
                    vec![MonoArg::Type(item_ty)],
                    inner.span,
                )
                && let Ok(res_vec_ty) = self.sema.instantiate_generic_type_mono(
                    res_gid,
                    vec![MonoArg::Type(vec_ty), MonoArg::Type(err_ty)],
                    inner.span,
                )
            {
                let h_col_recv = self.check_iter_expr_with_item_hint(col_recv, res_item_ty)?;
                let h_col = self.check_method_call_on_hir(
                    h_col_recv,
                    col_recv.span,
                    cm,
                    &[],
                    cargs,
                    Some(res_vec_ty),
                    inner.span,
                    0,
                )?;
                let h_try = self.check_try_on_hir(h_col, receiver.span)?;
                return self.check_method_call_on_hir(
                    h_try,
                    receiver.span,
                    sm,
                    sta,
                    sargs,
                    None,
                    expr.span,
                    0,
                );
            }
            let prev_tok = self.try_ok_hint.replace(item_ty);
            let res = self.check_expr(expr, None);
            self.try_ok_hint = prev_tok;
            return res;
        }
        if let ExprKind::MethodCall(__mc) = &expr.kind
            && let MethodCallExpr {
                receiver,
                method: sm,
                ty_args: sta,
                args: sargs,
            } = __mc.as_ref()
            && sm == "into_iter"
            && sta.is_empty()
            && sargs.is_empty()
            && matches!(
                &receiver.kind,
                ExprKind::Try(inner)
                    if matches!(
                        &inner.kind,
                        ExprKind::MethodCall(__mc)
                            if { let MethodCallExpr { method: pm, ty_args: pta, .. } = __mc.as_ref(); pm == "parse_terminated" && pta.is_empty() })
            )
        {
            let prev_tok = self.try_ok_hint.replace(item_ty);
            let res = self.check_expr(expr, None);
            self.try_ok_hint = prev_tok;
            return res;
        }
        if let ExprKind::MethodCall(__mc) = &expr.kind
            && let MethodCallExpr {
                receiver,
                method: sm,
                ty_args: sta,
                args: sargs,
            } = __mc.as_ref()
            && sm == "into_iter"
            && sta.is_empty()
            && sargs.is_empty()
            && matches!(
                &receiver.kind,
                ExprKind::Block { block, .. }
                    if block.tail.as_deref().is_some_and(|t| {
                        super::super::ast_util::is_var_path(t, "__v")
                            || super::super::ast_util::is_var_path(t, "__vec_lit")
                            || super::super::ast_util::is_var_path(t, "__vec_buf")
                    })
            )
            && !self.sema.types.is_unsized(item_ty)
            && let Some(vgid) = self.sema.core_vec_gid()
            && let Ok(vec_ty) = self.sema.instantiate_generic_type_mono(
                vgid,
                vec![MonoArg::Type(item_ty)],
                receiver.span,
            )
        {
            let hvec = self.check_expr(receiver, Some(vec_ty))?;
            return self.check_method_call_on_hir(
                hvec,
                receiver.span,
                sm,
                sta,
                sargs,
                None,
                expr.span,
                0,
            );
        }
        if let ExprKind::MethodCall(__mc) = &expr.kind
            && let MethodCallExpr {
                receiver,
                method: sm,
                ty_args: sta,
                args: sargs,
            } = __mc.as_ref()
            && sm == "sample_iter"
            && sta.is_empty()
            && sargs.len() == 1
        {
            let hrecv = self.check_expr(receiver, None)?;
            let rty = self.sema.types.deref_inner(hrecv.ty).unwrap_or(hrecv.ty);
            if let Some((_, imp_subst, fdecl, _, fn_mod, _)) =
                self.sema.find_trait_impl_method(rty, "sample_iter", None)
                && fdecl.generics.len() >= 2
                && let Some(ref ret_te) = fdecl.ret
                && let Some(d_ty) = self.quick_infer_expr_ty(&sargs[0])
            {
                let mut inf_t = imp_subst.types.clone();
                if let GenericParam::Type(__tp) = &fdecl.generics[0]
                    && let TypeGenericParam { name: t0, .. } = __tp.as_ref()
                {
                    inf_t.insert(t0.clone(), item_ty);
                }
                if let GenericParam::Type(__tp) = &fdecl.generics[1]
                    && let TypeGenericParam { name: t1, .. } = __tp.as_ref()
                {
                    inf_t.insert(t1.clone(), d_ty);
                }
                if let Some(dist_iter_ty) = self.try_resolve_under(
                    ret_te,
                    fn_mod,
                    Some(rty),
                    Some(&imp_subst),
                    &inf_t,
                    &BTreeMap::new(),
                ) {
                    return self.check_method_call_on_hir(
                        hrecv,
                        receiver.span,
                        sm,
                        sta,
                        sargs,
                        Some(dist_iter_ty),
                        expr.span,
                        0,
                    );
                }
            }
        }
        if let ExprKind::Call { callee, args } = &expr.kind
            && args.len() == 1
            && let ExprKind::Path { segs, .. } = &callee.kind
            && let Some(cname) = segs.last().map(String::as_str)
            && matches!(cname, "from_fn" | "once_with")
        {
            let ret_ty = if cname == "once_with" {
                Some(item_ty)
            } else {
                self.sema.core_option_gid().and_then(|opt_gid| {
                    self.sema
                        .instantiate_generic_type_mono(
                            opt_gid,
                            vec![MonoArg::Type(item_ty)],
                            expr.span,
                        )
                        .ok()
                })
            };
            if let Some(rt) = ret_ty {
                let saved = self.expected_closure_sig.replace((Vec::new(), Some(rt)));
                let res = self.check_expr(expr, None);
                self.expected_closure_sig = saved;
                return res;
            }
        }
        if let ExprKind::MethodCall(__mc) = &expr.kind
            && let MethodCallExpr {
                receiver,
                method: fm,
                ty_args: fta,
                args: fargs,
            } = __mc.as_ref()
            && fm == "flatten"
            && fta.is_empty()
            && fargs.is_empty()
            && let ExprKind::Call { callee, args } = &receiver.kind
            && args.len() == 1
            && matches!(
                &callee.kind,
                ExprKind::Path { segs, .. }
                    if matches!(segs.last().map(String::as_str), Some("once_with" | "once" | "from_fn"))
            )
            && {
                let inner_e = match &args[0].kind {
                    ExprKind::Closure { body, .. } => body.as_ref(),
                    _ => &args[0],
                };
                self.receiver_is_option_like(inner_e)
            }
            && !self.sema.types.is_unsized(item_ty)
            && let Some(opt_gid) = self.sema.core_option_gid()
            && let Ok(opt_ty) = self.sema.instantiate_generic_type_mono(
                opt_gid,
                vec![MonoArg::Type(item_ty)],
                expr.span,
            )
        {
            let hrecv = self.check_iter_expr_with_item_hint(receiver, opt_ty)?;
            return self.check_method_call_on_hir(
                hrecv,
                receiver.span,
                fm,
                fta,
                fargs,
                None,
                expr.span,
                0,
            );
        }
        if let ExprKind::IfLet(__il) = &expr.kind
            && let IfLetExpr {
                pat,
                scrutinee,
                then_blk,
                else_expr: Some(ee),
            } = __il.as_ref()
            && then_blk.stmts.is_empty()
            && let Some(then_tail) = then_blk.tail.as_deref()
            && let Some(else_tail) = match &ee.kind {
                ExprKind::Block { block, .. } if block.stmts.is_empty() => block.tail.as_deref(),
                _ => Some(ee.as_ref()),
            }
            && let (
                ExprKind::Call {
                    callee: lc,
                    args: la,
                },
                ExprKind::Call {
                    callee: rc,
                    args: ra,
                },
            ) = (&then_tail.kind, &else_tail.kind)
            && la.len() == 1
            && ra.len() == 1
            && let (
                ExprKind::Path {
                    segs: lsegs,
                    args: __pa,
                },
                ExprKind::Path {
                    segs: rsegs,
                    args: __pa1,
                },
            ) = (&lc.kind, &rc.kind)
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
            && __pa1.parent_ty_args().is_empty()
            && __pa1.ty_args().is_empty()
            && let Some((egid, lv)) = self
                .sema
                .resolve_generic_enum_variant_path(lsegs, self.mod_id)
            && let Some((egid2, rv)) = self
                .sema
                .resolve_generic_enum_variant_path(rsegs, self.mod_id)
            && egid == egid2
            && lv != rv
            && lv < 2
            && rv < 2
            && self.sema.generic_types[egid.0 as usize].generics.len() == 2
        {
            let hs = self.check_expr(scrutinee, None)?;
            let sty = hs.ty;
            self.push_scope();
            let hpat = self.check_pat(pat, sty)?;
            let hl = self.check_iter_expr_with_item_hint(&la[0], item_ty);
            self.pop_scope();
            let hl = hl?;
            let hr = self.check_iter_expr_with_item_hint(&ra[0], item_ty)?;
            let margs = if lv == 0 {
                vec![MonoArg::Type(hl.ty), MonoArg::Type(hr.ty)]
            } else {
                vec![MonoArg::Type(hr.ty), MonoArg::Type(hl.ty)]
            };
            let either_ty = self
                .sema
                .instantiate_generic_type_mono(egid, margs, expr.span)?;
            let (ldisc, rdisc) = match self.sema.types.get(either_ty) {
                TypeKind::Enum(et) => (
                    et.variants.get(lv).map_or(lv as i128, |v| v.discriminant),
                    et.variants.get(rv).map_or(rv as i128, |v| v.discriminant),
                ),
                _ => (lv as i128, rv as i128),
            };
            let then_expr = HirExpr {
                kind: HirExprKind::EnumInit(Box::new(HirEnumInit {
                    variant_idx: lv,
                    discriminant: ldisc,
                    fields: vec![(0, hl)],
                })),
                ty: either_ty,
                span: then_tail.span,
            };
            let else_body = HirExpr {
                kind: HirExprKind::EnumInit(Box::new(HirEnumInit {
                    variant_idx: rv,
                    discriminant: rdisc,
                    fields: vec![(0, hr)],
                })),
                ty: either_ty,
                span: else_tail.span,
            };
            return Ok(HirExpr {
                kind: HirExprKind::Match(Box::new(HirMatch {
                    scrutinee: Box::new(hs),
                    arms: vec![
                        HirMatchArm {
                            pat: hpat,
                            guard: None,
                            body: then_expr,
                            span: then_blk.span,
                        },
                        HirMatchArm {
                            pat: HirPat {
                                kind: HirPatKind::Wildcard,
                                ty: sty,
                                span: expr.span,
                            },
                            guard: None,
                            body: else_body,
                            span: ee.span,
                        },
                    ],
                    drop_before_else: true,
                })),
                ty: either_ty,
                span: expr.span,
            });
        }
        if let Some(then_blk) = match &expr.kind {
            ExprKind::If { then_blk, .. } => Some(then_blk.as_ref()),
            ExprKind::IfLet(il) => Some(&il.then_blk),
            _ => None,
        } && let Some(Expr {
            kind: ExprKind::Array(es),
            ..
        }) = then_blk.tail.as_deref()
            && !es.is_empty()
            && es.iter().any(is_untyped_int_expr)
            && self.sema.types.is_int(item_ty)
        {
            let arr_ty = self.sema.types.intern_array(item_ty, es.len() as u64);
            return self.check_expr(expr, Some(arr_ty));
        }
        if let ExprKind::Match { arms, .. } = &expr.kind
            && let Some(inner_elem) = self.sema.types.deref_inner(item_ty)
            && self.sema.types.is_numeric(inner_elem)
            && arms.iter().any(|a| {
                matches!(
                    &a.body.kind,
                    ExprKind::Unary {
                        op: UnaryOp::AddrOf,
                        expr: sub,
                    } if matches!(
                        &sub.kind,
                        ExprKind::Array(_) | ExprKind::ArrayRepeat { .. } | ExprKind::Index { .. }
                    )
                )
            })
        {
            let sl = self.sema.types.intern_slice(inner_elem);
            let sl_ref = self.sema.types.intern_ref(false, sl);
            return self.check_expr(expr, Some(sl_ref));
        }
        if let ExprKind::Block {
            block, label: None, ..
        } = &expr.kind
            && block.stmts.is_empty()
            && let Some(tail_e) = block.tail.as_deref()
        {
            return self.check_iter_expr_with_item_hint(tail_e, item_ty);
        }
        if let ExprKind::Block {
            block, label: None, ..
        } = &expr.kind
            && let Some(tail_e) = block.tail.as_deref()
            && let ExprKind::Path { segs, args: __pa } = &tail_e.kind
            && segs.len() == 1
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
            && !block.stmts.is_empty()
            && block.stmts.iter().all(|st| {
                matches!(
                    &st.kind,
                    StmtKind::Let(__ls) if matches!(__ls.as_ref(), LetStmt {
                        pat: Pat { kind: PatKind::Ident { name, subpat: None, .. }, .. },
                        ty: None,
                        init: Some(_),
                        else_blk: None,
                    } if name == &segs[0]))
            })
        {
            self.push_scope();
            let res = (|| -> Result<HirExpr, RustError> {
                let mut hstmts = Vec::with_capacity(block.stmts.len());
                for st in &block.stmts {
                    if let StmtKind::Let(__ls) = &st.kind
                        && let LetStmt {
                            pat,
                            init: Some(ie),
                            ..
                        } = __ls.as_ref()
                    {
                        let hinit = self.check_iter_expr_with_item_hint(ie, item_ty)?;
                        let hpat = self.check_pat(pat, hinit.ty)?;
                        hstmts.push(HirStmt::Let {
                            pat: Box::new(hpat),
                            init: Some(Box::new(hinit)),
                            span: st.span,
                        });
                    }
                }
                let htail = self.check_expr(tail_e, None)?;
                let ty = htail.ty;
                Ok(HirExpr {
                    kind: HirExprKind::Block {
                        label_id: None,
                        block: Box::new(HirBlock {
                            stmts: hstmts,
                            tail: Some(Box::new(htail)),
                            ty,
                            span: block.span,
                        }),
                    },
                    ty,
                    span: expr.span,
                })
            })();
            self.pop_scope();
            return res;
        }
        if let ExprKind::MethodCall(__mc) = &expr.kind
            && let MethodCallExpr {
                receiver,
                method,
                ty_args,
                args,
            } = __mc.as_ref()
            && ty_args.is_empty()
        {
            if method == "map" && args.len() == 1 {
                let in_item_hint = if let ExprKind::Closure { params, body, .. } = &args[0].kind
                    && params.len() == 1
                {
                    params[0]
                        .ty
                        .as_ref()
                        .filter(|te| !super::super::type_expr_has_infer(te))
                        .and_then(|te| self.sema.resolve_type(te, self.mod_id, self.self_ty).ok())
                        .or_else(|| {
                            self.infer_closure_param_ty_from_ret(&params[0].pat, body, item_ty)
                        })
                        .or_else(|| {
                            if matches!(receiver.kind, ExprKind::Range { .. })
                                && let PatKind::Ident {
                                    name: pname,
                                    subpat: None,
                                    ..
                                } = &params[0].pat.kind
                            {
                                self.scan_expr_for_var_hint(pname, body)
                                    .filter(|&t| !self.sema.types.is_unsized(t))
                            } else {
                                None
                            }
                        })
                        .or_else(|| {
                            let slot_idx = match (&params[0].pat.kind, &body.kind) {
                                (
                                    PatKind::Ident {
                                        name: pname,
                                        subpat: None,
                                        ..
                                    },
                                    ExprKind::Field {
                                        base,
                                        field: FieldName::Index(idx),
                                    },
                                ) if matches!(
                                    &base.kind,
                                    ExprKind::Path { segs, args: __pa } if segs.len() == 1
                                        && segs[0] == *pname
                                        && __pa.parent_ty_args().is_empty()
                                        && __pa.ty_args().is_empty()
                                ) =>
                                {
                                    Some(*idx as usize)
                                }
                                (
                                    PatKind::Tuple { elems, .. },
                                    ExprKind::Path { segs, args: __pa },
                                ) if segs.len() == 1
                                    && __pa.parent_ty_args().is_empty()
                                    && __pa.ty_args().is_empty() =>
                                {
                                    elems.iter().position(|ep| {
                                        matches!(
                                            &ep.kind,
                                            PatKind::Ident {
                                                name,
                                                subpat: None,
                                                ..
                                            } if name == &segs[0]
                                        )
                                    })
                                }
                                _ => None,
                            }?;
                            let ExprKind::MethodCall(__mc) = &receiver.kind else {
                                return None;
                            };
                            let MethodCallExpr {
                                receiver: inner_recv,
                                method: inner_m,
                                ty_args: inner_ta,
                                ..
                            } = __mc.as_ref();
                            if !inner_ta.is_empty() {
                                return None;
                            }
                            let raw_rty = self.quick_infer_expr_ty(inner_recv)?;
                            let rty = self.sema.types.deref_inner(raw_rty).unwrap_or(raw_rty);
                            let (_, imp_subst, fdecl, _, fn_mod, _) =
                                self.sema.find_generic_impl_method(rty, inner_m)?;
                            let Some(TypeExpr {
                                kind: TypeExprKind::ImplTrait(__it),
                                ..
                            }) = &fdecl.ret
                            else {
                                return None;
                            };
                            let ImplTraitTypeExpr { assoc_bounds, .. } = __it.as_ref();
                            let TypeExprKind::Tuple(elem_tes) = &assoc_bounds
                                .iter()
                                .find_map(|(tp, an, rhs)| {
                                    (tp.last().map(String::as_str) == Some("Iterator")
                                        && an == "Item")
                                        .then_some(rhs)
                                })?
                                .kind
                            else {
                                return None;
                            };
                            let slot_te = elem_tes.get(slot_idx)?;
                            let mut inf_t = BTreeMap::new();
                            let mut inf_c = BTreeMap::new();
                            self.sema.push_subst(imp_subst.clone());
                            self.sema.unify_type_expr(
                                slot_te,
                                item_ty,
                                &fdecl.generics,
                                &mut inf_t,
                                &mut inf_c,
                                fn_mod,
                                Some(rty),
                            );
                            self.sema.pop_subst();
                            let mut resolved = Vec::with_capacity(elem_tes.len());
                            for et in elem_tes {
                                resolved.push(self.try_resolve_under(
                                    et,
                                    fn_mod,
                                    Some(rty),
                                    Some(&imp_subst),
                                    &inf_t,
                                    &inf_c,
                                )?);
                            }
                            Some(self.sema.types.intern_tuple(resolved))
                        })
                } else {
                    None
                };
                let in_item_hint = in_item_hint.or_else(|| {
                    let ExprKind::Closure {
                        params: cparams, ..
                    } = &args[0].kind
                    else {
                        return None;
                    };
                    if cparams.len() != 1 || cparams[0].ty.is_some() {
                        return None;
                    }
                    let mut pat = &cparams[0].pat;
                    while let PatKind::Ref { inner, .. } = &pat.kind {
                        pat = inner.as_ref();
                    }
                    let aw_from_slice =
                        |this: &mut Self, slice_expr: &Expr, len: usize| -> Option<TypeId> {
                            let sty = this.quick_infer_expr_ty(slice_expr)?;
                            let inner_s = this.sema.types.deref_inner(sty).unwrap_or(sty);
                            let elem = match this.sema.types.get(inner_s) {
                                TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => *e,
                                _ => this.sema.vec_elem_ty(inner_s)?,
                            };
                            let arr_ty = this.sema.types.intern_array(elem, len as u64);
                            Some(this.sema.types.intern_ref(false, arr_ty))
                        };
                    if let PatKind::Tuple {
                        elems,
                        rest_pos: None,
                    } = &pat.kind
                        && elems.len() == 2
                        && let ExprKind::MethodCall(__mc) = &receiver.kind
                        && let MethodCallExpr {
                            receiver: enum_recv,
                            method: em,
                            args: eargs,
                            ..
                        } = __mc.as_ref()
                        && em == "enumerate"
                        && eargs.is_empty()
                        && let ExprKind::MethodCall(__mc) = &enum_recv.kind
                        && let MethodCallExpr {
                            receiver: aw_recv,
                            method: awm,
                            ty_args: awta,
                            args: awargs,
                        } = __mc.as_ref()
                        && awm == "array_windows"
                        && awta.is_empty()
                        && awargs.is_empty()
                    {
                        let mut p1 = &elems[1];
                        while let PatKind::Ref { inner, .. } = &p1.kind {
                            p1 = inner.as_ref();
                        }
                        if let PatKind::Slice(__sl) = &p1.kind
                            && let SlicePat {
                                prefix,
                                rest: None,
                                suffix,
                            } = __sl.as_ref()
                            && !(prefix.is_empty() && suffix.is_empty())
                            && let Some(ref_arr) =
                                aw_from_slice(self, aw_recv, prefix.len() + suffix.len())
                        {
                            return Some(self.sema.types.intern_tuple(vec![TY_USIZE, ref_arr]));
                        }
                    } else if let PatKind::Slice(__sl) = &pat.kind
                        && let SlicePat {
                            prefix,
                            rest: None,
                            suffix,
                        } = __sl.as_ref()
                        && !(prefix.is_empty() && suffix.is_empty())
                        && let ExprKind::MethodCall(__mc) = &receiver.kind
                        && let MethodCallExpr {
                            receiver: aw_recv,
                            method: awm,
                            ty_args: awta,
                            args: awargs,
                        } = __mc.as_ref()
                        && awm == "array_windows"
                        && awta.is_empty()
                        && awargs.is_empty()
                    {
                        return aw_from_slice(self, aw_recv, prefix.len() + suffix.len());
                    }
                    None
                });
                let hrecv = if let Some(in_ty) = in_item_hint {
                    self.check_iter_expr_with_item_hint(receiver, in_ty)?
                } else {
                    self.check_expr(receiver, None)?
                };
                let prev_csig = self.expected_closure_sig.take();
                self.expected_closure_sig = Some((Vec::new(), Some(item_ty)));
                let map_exp = if self
                    .sema
                    .mono_type_origin
                    .get(&hrecv.ty)
                    .is_some_and(|(og, _)| Some(*og) == self.sema.core_option_gid())
                    && let Some(ogid) = self.sema.core_option_gid()
                {
                    self.sema
                        .instantiate_generic_type_mono(
                            ogid,
                            vec![MonoArg::Type(item_ty)],
                            expr.span,
                        )
                        .ok()
                } else if let TypeKind::Array { len, .. } = *self.sema.types.get(hrecv.ty) {
                    Some(self.sema.types.intern_array(item_ty, len))
                } else {
                    None
                };
                let res = self.check_method_call_on_hir(
                    hrecv,
                    receiver.span,
                    method,
                    ty_args,
                    args,
                    map_exp,
                    expr.span,
                    0,
                );
                self.expected_closure_sig = prev_csig;
                return res;
            }
            if method == "filter_map"
                && args.len() == 1
                && !self.sema.types.is_unsized(item_ty)
                && let Some(ogid) = self.sema.core_option_gid()
                && let Ok(opt_item_ty) = self.sema.instantiate_generic_type_mono(
                    ogid,
                    vec![MonoArg::Type(item_ty)],
                    expr.span,
                )
            {
                #[cfg(feature = "std")]
                if std::env::var_os("BADC_TRACE_ERRORS").is_some()
                    && item_ty == TY_UNIT
                    && self.sema.modules[self.mod_id]
                        .path_prefix
                        .contains("git_store")
                {
                    eprintln!(
                        "[BADC_TRACE_FMAP] git_store filter_map item_ty=() mod={}",
                        self.sema.modules[self.mod_id].path_prefix
                    );
                }
                let hrecv = self.check_expr(receiver, None)?;
                let prev_csig = self.expected_closure_sig.take();
                self.expected_closure_sig = Some((Vec::new(), Some(opt_item_ty)));
                let res = self.check_method_call_on_hir(
                    hrecv,
                    receiver.span,
                    method,
                    ty_args,
                    args,
                    None,
                    expr.span,
                    0,
                );
                self.expected_closure_sig = prev_csig;
                return res;
            }
            if method == "scan"
                && args.len() == 2
                && !self.sema.types.is_unsized(item_ty)
                && let Some(ogid) = self.sema.core_option_gid()
                && let Ok(opt_item_ty) = self.sema.instantiate_generic_type_mono(
                    ogid,
                    vec![MonoArg::Type(item_ty)],
                    expr.span,
                )
            {
                let hrecv = self.check_expr(receiver, None)?;
                let prev_csig = self.expected_closure_sig.take();
                self.expected_closure_sig = Some((Vec::new(), Some(opt_item_ty)));
                let res = self.check_method_call_on_hir(
                    hrecv,
                    receiver.span,
                    method,
                    ty_args,
                    args,
                    None,
                    expr.span,
                    0,
                );
                self.expected_closure_sig = prev_csig;
                return res;
            }
            if method == "flat_map"
                && args.len() == 1
                && let ExprKind::Closure { params, body, .. } = &args[0].kind
                && params.len() == 1
            {
                let in_item_hint = if let TypeKind::Tuple(ts) = self.sema.types.get(item_ty).clone()
                    && ts.elems.len() == 2
                    && let PatKind::Ident {
                        name: pname,
                        subpat: None,
                        ..
                    } = &params[0].pat.kind
                    && let ExprKind::MethodCall(__mc) = &body.kind
                    && let MethodCallExpr {
                        receiver: z_recv,
                        method: zm,
                        args: zargs,
                        ..
                    } = __mc.as_ref()
                    && zm == "zip"
                    && zargs.len() == 1
                    && let ExprKind::Call {
                        callee: rc,
                        args: rargs,
                    } = &z_recv.kind
                    && rargs.len() == 1
                    && super::super::ast_util::is_var_path(&rargs[0], pname)
                    && let ExprKind::Path { segs: rsegs, .. } = &rc.kind
                    && matches!(rsegs.last().map(String::as_str), Some("repeat" | "once"))
                {
                    Some(ts.elems[0])
                } else if let PatKind::Ident {
                    name: pname,
                    subpat: None,
                    ..
                } = &params[0].pat.kind
                    && (matches!(
                        &body.kind,
                        ExprKind::Array(es)
                            if !es.is_empty()
                                && es.iter().any(|e| super::super::ast_util::is_var_path(e, pname))
                    ) || matches!(
                        &body.kind,
                        ExprKind::Call { callee, args: cargs }
                            if !cargs.is_empty()
                                && super::super::ast_util::is_var_path(&cargs[0], pname)
                                && matches!(
                                    &callee.kind,
                                    ExprKind::Path { segs, .. }
                                        if matches!(
                                            segs.last().map(String::as_str),
                                            Some("repeat_n" | "repeat" | "once")
                                        )
                                )
                    ))
                {
                    Some(item_ty)
                } else if let PatKind::Tuple {
                    elems: pat_elems,
                    rest_pos: None,
                } = &params[0].pat.kind
                    && pat_elems.len() >= 2
                    && let ExprKind::Call {
                        callee: rc,
                        args: rargs,
                    } = &body.kind
                    && !rargs.is_empty()
                    && let ExprKind::Path { segs: rsegs, .. } = &rc.kind
                    && matches!(
                        rsegs.last().map(String::as_str),
                        Some("repeat_n" | "repeat" | "once")
                    )
                    && let Some(item_slot) = pat_elems.iter().position(|pe| {
                        matches!(
                            &pe.kind,
                            PatKind::Ident { name: pn, subpat: None, .. }
                                if super::super::ast_util::is_var_path(&rargs[0], pn)
                        )
                    })
                    && let ExprKind::MethodCall(__mc) = &receiver.kind
                    && let MethodCallExpr {
                        receiver: arr_recv,
                        method: im,
                        args: iargs,
                        ..
                    } = __mc.as_ref()
                    && im == "into_iter"
                    && iargs.is_empty()
                    && let ExprKind::Array(arr_es) = &arr_recv.kind
                    && let Some(Expr {
                        kind: ExprKind::Tuple(first_tup),
                        ..
                    }) = arr_es.first()
                    && first_tup.len() == pat_elems.len()
                {
                    let mut tup_tys = Vec::with_capacity(pat_elems.len());
                    let mut ok = true;
                    for (slot_idx, slot_e) in first_tup.iter().enumerate() {
                        if slot_idx == item_slot {
                            tup_tys.push(item_ty);
                        } else if let Some(st) = self.quick_infer_expr_ty(slot_e) {
                            tup_tys.push(st);
                        } else {
                            ok = false;
                            break;
                        }
                    }
                    ok.then(|| self.sema.types.intern_tuple(tup_tys))
                } else if let PatKind::Ident {
                    name: pname,
                    subpat: None,
                    ..
                } = &params[0].pat.kind
                    && let ExprKind::Range { start, end, .. } = &receiver.kind
                    && (start.as_deref().is_some_and(is_untyped_int_expr)
                        || end.as_deref().is_some_and(is_untyped_int_expr))
                    && let Some(rt) = self
                        .scan_expr_for_var_hint(pname, body)
                        .filter(|&t| self.sema.types.is_int(t))
                {
                    Some(rt)
                } else {
                    None
                };
                let in_item_hint = in_item_hint.or_else(|| {
                    let ExprKind::Closure {
                        params: cparams, ..
                    } = &args[0].kind
                    else {
                        return None;
                    };
                    if cparams.len() != 1 || cparams[0].ty.is_some() {
                        return None;
                    }
                    let mut pat = &cparams[0].pat;
                    while let PatKind::Ref { inner, .. } = &pat.kind {
                        pat = inner.as_ref();
                    }
                    let aw_from_slice =
                        |this: &mut Self, slice_expr: &Expr, len: usize| -> Option<TypeId> {
                            let sty = this.quick_infer_expr_ty(slice_expr)?;
                            let inner_s = this.sema.types.deref_inner(sty).unwrap_or(sty);
                            let elem = match this.sema.types.get(inner_s) {
                                TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => *e,
                                _ => this.sema.vec_elem_ty(inner_s)?,
                            };
                            let arr_ty = this.sema.types.intern_array(elem, len as u64);
                            Some(this.sema.types.intern_ref(false, arr_ty))
                        };
                    if let PatKind::Tuple {
                        elems,
                        rest_pos: None,
                    } = &pat.kind
                        && elems.len() == 2
                        && let ExprKind::MethodCall(__mc) = &receiver.kind
                        && let MethodCallExpr {
                            receiver: enum_recv,
                            method: em,
                            args: eargs,
                            ..
                        } = __mc.as_ref()
                        && em == "enumerate"
                        && eargs.is_empty()
                        && let ExprKind::MethodCall(__mc) = &enum_recv.kind
                        && let MethodCallExpr {
                            receiver: aw_recv,
                            method: awm,
                            ty_args: awta,
                            args: awargs,
                        } = __mc.as_ref()
                        && awm == "array_windows"
                        && awta.is_empty()
                        && awargs.is_empty()
                    {
                        let mut p1 = &elems[1];
                        while let PatKind::Ref { inner, .. } = &p1.kind {
                            p1 = inner.as_ref();
                        }
                        if let PatKind::Slice(__sl) = &p1.kind
                            && let SlicePat {
                                prefix,
                                rest: None,
                                suffix,
                            } = __sl.as_ref()
                            && !(prefix.is_empty() && suffix.is_empty())
                            && let Some(ref_arr) =
                                aw_from_slice(self, aw_recv, prefix.len() + suffix.len())
                        {
                            return Some(self.sema.types.intern_tuple(vec![TY_USIZE, ref_arr]));
                        }
                    } else if let PatKind::Slice(__sl) = &pat.kind
                        && let SlicePat {
                            prefix,
                            rest: None,
                            suffix,
                        } = __sl.as_ref()
                        && !(prefix.is_empty() && suffix.is_empty())
                        && let ExprKind::MethodCall(__mc) = &receiver.kind
                        && let MethodCallExpr {
                            receiver: aw_recv,
                            method: awm,
                            ty_args: awta,
                            args: awargs,
                        } = __mc.as_ref()
                        && awm == "array_windows"
                        && awta.is_empty()
                        && awargs.is_empty()
                    {
                        return aw_from_slice(self, aw_recv, prefix.len() + suffix.len());
                    }
                    None
                });
                let hrecv = if let Some(in_ty) = in_item_hint {
                    self.check_iter_expr_with_item_hint(receiver, in_ty)?
                } else {
                    self.check_expr(receiver, None)?
                };
                let prev_ci = self.expected_closure_iter_item.replace(item_ty);
                let flat_map_vec_sig = if !self.sema.types.is_unsized(item_ty)
                    && let Some(vgid) = self.sema.core_vec_gid()
                    && let ExprKind::Block { block: cb, .. } = &body.kind
                    && cb.tail.as_deref().is_some_and(|t| {
                        matches!(
                            &t.kind,
                            ExprKind::MethodCall(__mc)
                                if { let MethodCallExpr { method: tm, ty_args: tta, args: ta, .. } = __mc.as_ref(); tm == "collect" && tta.is_empty() && ta.is_empty() })
                    })
                    && cb.stmts.iter().any(|st| {
                        fn has_vec_return(e: &Expr) -> bool {
                            match &e.kind {
                                ExprKind::Return { value: Some(rv) } => {
                                    matches!(
                                        &rv.kind,
                                        ExprKind::Block { block: vb, .. }
                                            if vb.tail.as_deref().is_some_and(|vt| {
                                                super::super::ast_util::is_var_path(vt, "__v")
                                                    || super::super::ast_util::is_var_path(vt, "__vec_lit")
                                                    || super::super::ast_util::is_var_path(vt, "__vec_buf")
                                            })
                                    ) || matches!(
                                        &rv.kind,
                                        ExprKind::Call { callee, .. }
                                            if matches!(
                                                &callee.kind,
                                                ExprKind::Path { segs, .. }
                                                    if segs.len() >= 2 && segs[segs.len() - 2] == "Vec"
                                            )
                                    )
                                }
                                ExprKind::If { then_blk, else_expr, .. } => {
                                    then_blk.stmts.iter().any(|s| {
                                        matches!(&s.kind, StmtKind::Expr { expr, .. } if has_vec_return(expr))
                                    }) || then_blk.tail.as_deref().is_some_and(has_vec_return)
                                        || else_expr.as_deref().is_some_and(has_vec_return)
                                }
                                ExprKind::IfLet(__il) => { let IfLetExpr { then_blk, else_expr, .. } = __il.as_ref(); then_blk.stmts.iter().any(|s| {
                                        matches!(&s.kind, StmtKind::Expr { expr, .. } if has_vec_return(expr))
                                    }) || then_blk.tail.as_deref().is_some_and(has_vec_return)
                                        || else_expr.as_deref().is_some_and(has_vec_return) }
                                ExprKind::Block { block, .. } => {
                                    block.stmts.iter().any(|s| {
                                        matches!(&s.kind, StmtKind::Expr { expr, .. } if has_vec_return(expr))
                                    }) || block.tail.as_deref().is_some_and(has_vec_return)
                                }
                                _ => false,
                            }
                        }
                        matches!(&st.kind, StmtKind::Expr { expr, .. } if has_vec_return(expr))
                    })
                    && let Some(recv_item) = self
                        .sema
                        .core_trait_id("iter", "Iterator")
                        .and_then(|it_tid| self.sema.resolve_assoc_type(hrecv.ty, Some(it_tid), "Item"))
                    && let Ok(vec_ty) = self.sema.instantiate_generic_type_mono(
                        vgid,
                        vec![MonoArg::Type(item_ty)],
                        expr.span,
                    )
                {
                    Some((vec![recv_item], Some(vec_ty)))
                } else {
                    None
                };
                let prev_csig_fm =
                    flat_map_vec_sig.map(|sig| self.expected_closure_sig.replace(sig));
                let res = self.check_method_call_on_hir(
                    hrecv,
                    receiver.span,
                    method,
                    ty_args,
                    args,
                    None,
                    expr.span,
                    0,
                );
                if let Some(prev) = prev_csig_fm {
                    self.expected_closure_sig = prev;
                }
                self.expected_closure_iter_item = prev_ci;
                return res;
            }
            if method == "iter"
                && args.is_empty()
                && ty_args.is_empty()
                && let ExprKind::Field {
                    base: chunks_call,
                    field: FieldName::Index(0),
                } = &receiver.kind
                && let ExprKind::MethodCall(__mc) = &chunks_call.kind
                && let MethodCallExpr {
                    receiver: slice_expr,
                    method: cm,
                    ty_args: cta,
                    args: cargs,
                } = __mc.as_ref()
                && cm == "as_chunks"
                && cta.is_empty()
                && cargs.is_empty()
                && let Some(arr_ty) = self.sema.types.deref_inner(item_ty).or(Some(item_ty))
                && let TypeKind::Array { elem: arr_elem, .. } = self.sema.types.get(arr_ty).clone()
            {
                let arr_slice = self.sema.types.intern_slice(arr_ty);
                let arr_slice_ref = self.sema.types.intern_ref(false, arr_slice);
                let elem_slice = self.sema.types.intern_slice(arr_elem);
                let elem_slice_ref = self.sema.types.intern_ref(false, elem_slice);
                let chunks_exp = self
                    .sema
                    .types
                    .intern_tuple(vec![arr_slice_ref, elem_slice_ref]);
                let h_chunks = self.check_expr(chunks_call, Some(chunks_exp))?;
                let _ = slice_expr;
                let h_field = HirExpr {
                    kind: HirExprKind::Field {
                        base: Box::new(h_chunks),
                        field_idx: 0,
                        offset: 0,
                        is_packed: false,
                    },
                    ty: arr_slice_ref,
                    span: receiver.span,
                };
                return self.check_method_call_on_hir(
                    h_field,
                    receiver.span,
                    method,
                    ty_args,
                    args,
                    None,
                    expr.span,
                    0,
                );
            }
            if method == "enumerate"
                && args.is_empty()
                && ty_args.is_empty()
                && let TypeKind::Tuple(ts) = self.sema.types.get(item_ty).clone()
                && ts.elems.len() == 2
            {
                let hrecv = self.check_iter_expr_with_item_hint(receiver, ts.elems[1])?;
                return self.check_method_call_on_hir(
                    hrecv,
                    receiver.span,
                    method,
                    ty_args,
                    args,
                    None,
                    expr.span,
                    0,
                );
            }
            if method == "zip"
                && args.len() == 1
                && let TypeKind::Tuple(ts) = self.sema.types.get(item_ty).clone()
                && ts.elems.len() == 2
            {
                let hrecv = self.check_iter_expr_with_item_hint(receiver, ts.elems[0])?;
                let prev_arg0 = self.pending_arg0_hint.take();
                self.pending_arg0_hint = Some(super::super::PendingArgHint::IterItem(ts.elems[1]));
                let res = self.check_method_call_on_hir(
                    hrecv,
                    receiver.span,
                    method,
                    ty_args,
                    args,
                    None,
                    expr.span,
                    0,
                );
                self.pending_arg0_hint = prev_arg0;
                return res;
            }
            if method == "chain" && args.len() == 1 {
                let hrecv = self.check_iter_expr_with_item_hint(receiver, item_ty)?;
                let prev_arg0 = self.pending_arg0_hint.take();
                self.pending_arg0_hint = Some(super::super::PendingArgHint::IterItem(item_ty));
                let res = self.check_method_call_on_hir(
                    hrecv,
                    receiver.span,
                    method,
                    ty_args,
                    args,
                    None,
                    expr.span,
                    0,
                );
                self.pending_arg0_hint = prev_arg0;
                return res;
            }
            if method == "into_iter"
                && args.is_empty()
                && self.receiver_is_option_like(receiver)
                && let Some(ogid) = self.sema.core_option_gid()
                && let Ok(opt_ty) = self.sema.instantiate_generic_type_mono(
                    ogid,
                    vec![MonoArg::Type(item_ty)],
                    receiver.span,
                )
            {
                let hrecv = self.check_expr(receiver, Some(opt_ty))?;
                return self.check_method_call_on_hir(
                    hrecv,
                    receiver.span,
                    method,
                    ty_args,
                    args,
                    None,
                    expr.span,
                    0,
                );
            }
            if matches!(method.as_str(), "cloned" | "copied") && args.is_empty() {
                let ref_item = self.sema.types.intern_ref(false, item_ty);
                let hrecv = self.check_iter_expr_with_item_hint(receiver, ref_item)?;
                return self.check_method_call_on_hir(
                    hrecv,
                    receiver.span,
                    method,
                    ty_args,
                    args,
                    None,
                    expr.span,
                    0,
                );
            }
            if method == "iter"
                && args.is_empty()
                && let ExprKind::Array(es) = &receiver.kind
                && (es.is_empty()
                    || es.iter().any(|e| {
                        expr_needs_inference_hint(e) || self.expr_has_unbound_generic_ret(e)
                    }))
                && let Some(elem_ty) = self.sema.types.deref_inner(item_ty).or_else(|| {
                    let mut mcur = Some(self.mod_id);
                    while let Some(mid) = mcur {
                        for &tid in self.sema.modules[mid].traits.values() {
                            let has_by_val_iter = self.sema.traits[tid.0 as usize]
                                .decl
                                .items
                                .iter()
                                .any(|it| {
                                    matches!(
                                        it,
                                        TraitItem::Fn(f)
                                            if f.name == "iter"
                                                && f.params.len() == 1
                                                && matches!(
                                                    f.params.first(),
                                                    Some(FnParam::SelfParam { is_ref: false, .. })
                                                )
                                    )
                                });
                            if has_by_val_iter {
                                return Some(item_ty);
                            }
                        }
                        if !self.sema.modules[mid].is_transparent_scope {
                            break;
                        }
                        mcur = self.sema.modules[mid].parent;
                    }
                    None
                })
                && !self.sema.types.is_unsized(elem_ty)
            {
                let arr_ty = self.sema.types.intern_array(elem_ty, es.len() as u64);
                let hrecv = self.check_expr(receiver, Some(arr_ty))?;
                return self.check_method_call_on_hir(
                    hrecv,
                    receiver.span,
                    method,
                    ty_args,
                    args,
                    None,
                    expr.span,
                    0,
                );
            }
            if matches!(method.as_str(), "iter" | "iter_mut")
                && args.is_empty()
                && !self.sema.types.is_unsized(item_ty)
            {
                let (ref_mut_opt, arr_elems) = match &receiver.kind {
                    ExprKind::Array(es) if !es.is_empty() => (None, Some(es.as_slice())),
                    ExprKind::Unary {
                        op: UnaryOp::AddrOf,
                        expr: inner,
                    } => match &inner.kind {
                        ExprKind::Array(es) if !es.is_empty() => (Some(false), Some(es.as_slice())),
                        _ => (None, None),
                    },
                    ExprKind::Unary {
                        op: UnaryOp::AddrOfMut,
                        expr: inner,
                    } => match &inner.kind {
                        ExprKind::Array(es) if !es.is_empty() => (Some(true), Some(es.as_slice())),
                        _ => (None, None),
                    },
                    _ => (None, None),
                };
                if let Some(es) = arr_elems
                    && es.iter().any(|e| {
                        is_untyped_int_expr(e)
                            || matches!(&e.kind, ExprKind::Tuple(ts) if ts.iter().any(is_untyped_int_expr))
                            || expr_needs_inference_hint(e)
                    })
                {
                    let elem_ty = self.sema.types.deref_inner(item_ty).unwrap_or(item_ty);
                    if !self.sema.types.is_unsized(elem_ty) {
                        let arr_ty = self.sema.types.intern_array(elem_ty, es.len() as u64);
                        let recv_hint = match ref_mut_opt {
                            Some(m) => self.sema.types.intern_ref(m, arr_ty),
                            None => arr_ty,
                        };
                        let hrecv = self.check_expr(receiver, Some(recv_hint))?;
                        return self.check_method_call_on_hir(
                            hrecv,
                            receiver.span,
                            method,
                            ty_args,
                            args,
                            None,
                            expr.span,
                            0,
                        );
                    }
                }
            }
            if method == "into_iter"
                && args.is_empty()
                && let ExprKind::Array(es) = &receiver.kind
                && !es.is_empty()
                && es.iter().any(|e| {
                    expr_needs_inference_hint(e)
                        || self.expr_has_unbound_generic_ret(e)
                        || self.quick_infer_expr_ty(e).is_none()
                })
                && !self.sema.types.is_unsized(item_ty)
            {
                let arr_ty = self.sema.types.intern_array(item_ty, es.len() as u64);
                let hrecv = self.check_expr(receiver, Some(arr_ty))?;
                return self.check_method_call_on_hir(
                    hrecv,
                    receiver.span,
                    method,
                    ty_args,
                    args,
                    None,
                    expr.span,
                    0,
                );
            }
            if matches!(
                method.as_str(),
                "filter"
                    | "inspect"
                    | "take"
                    | "skip"
                    | "rev"
                    | "cycle"
                    | "peekable"
                    | "fuse"
                    | "step_by"
            ) || (method == "into_iter"
                && args.is_empty()
                && (matches!(receiver.kind, ExprKind::Range { .. })
                    || self.infer_iter_expr_hint(receiver, item_ty).is_some()))
            {
                let hrecv = self.check_iter_expr_with_item_hint(receiver, item_ty)?;
                return self.check_method_call_on_hir(
                    hrecv,
                    receiver.span,
                    method,
                    ty_args,
                    args,
                    None,
                    expr.span,
                    0,
                );
            }
        }
        if let ExprKind::Call { callee, args } = &expr.kind
            && let ExprKind::Path { segs, args: __pa } = &callee.kind
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
            && !self.sema.types.is_unsized(item_ty)
            && let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id)
            && let Some(iter_tid) = self.sema.core_trait_id("iter", "Iterator")
        {
            let (gf_mod, gf_decl) = {
                let gf = &self.sema.generic_fns[gfid.0 as usize];
                (gf.mod_id, gf.decl.clone())
            };
            if let Some(ref ret_te) = gf_decl.ret {
                let typed_params: Vec<&TypeExpr> = gf_decl
                    .params
                    .iter()
                    .filter_map(|p| match p {
                        FnParam::Typed { ty, .. } => Some(ty),
                        _ => None,
                    })
                    .collect();
                if typed_params.len() == args.len() {
                    let mut gf_inf_t = BTreeMap::new();
                    let mut gf_inf_c = BTreeMap::new();
                    let mut any_iter_bound = false;
                    for (a, pte) in args.iter().zip(typed_params.iter()) {
                        let item_te_opt = match &pte.kind {
                            TypeExprKind::ImplTrait(__it) => {
                                let ImplTraitTypeExpr { assoc_bounds, .. } = __it.as_ref();
                                assoc_bounds.iter().find_map(|(bp, an, ate)| {
                                    (an == "Item"
                                        && matches!(
                                            bp.last().map(String::as_str),
                                            Some("IntoIterator" | "Iterator")
                                        ))
                                    .then_some(ate)
                                })
                            }
                            TypeExprKind::Path {
                                segs: ps, args: pa, ..
                            } if ps.len() == 1 && pa.is_empty() => {
                                gf_decl.generics.iter().find_map(|gp| match gp {
                                    GenericParam::Type(__tp)
                                        if let TypeGenericParam {
                                            name: gn,
                                            assoc_bounds,
                                            ..
                                        } = __tp.as_ref()
                                            && gn == &ps[0] =>
                                    {
                                        assoc_bounds.iter().find_map(|(bp, an, ate)| {
                                            (an == "Item"
                                                && matches!(
                                                    bp.last().map(String::as_str),
                                                    Some("IntoIterator" | "Iterator")
                                                ))
                                            .then_some(ate)
                                        })
                                    }
                                    _ => None,
                                })
                            }
                            _ => None,
                        };
                        if let Some(ate) = item_te_opt {
                            any_iter_bound = true;
                            self.sema.unify_type_expr(
                                ate,
                                item_ty,
                                &gf_decl.generics,
                                &mut gf_inf_t,
                                &mut gf_inf_c,
                                gf_mod,
                                None,
                            );
                        } else if let Some(at) = self.quick_infer_expr_ty(a) {
                            self.sema.unify_type_expr(
                                pte,
                                at,
                                &gf_decl.generics,
                                &mut gf_inf_t,
                                &mut gf_inf_c,
                                gf_mod,
                                None,
                            );
                        }
                    }
                    if any_iter_bound
                        && let Some(ret_ty) =
                            self.try_resolve_under(ret_te, gf_mod, None, None, &gf_inf_t, &gf_inf_c)
                        && self.sema.resolve_assoc_type(ret_ty, Some(iter_tid), "Item")
                            == Some(item_ty)
                    {
                        return self.check_expr(expr, Some(ret_ty));
                    }
                }
            }
        }
        if let ExprKind::Call { callee, args } = &expr.kind {
            if args.len() == 2
                && let ExprKind::Path { segs, args: __pa } = &callee.kind
                && __pa.parent_ty_args().is_empty()
                && __pa.ty_args().is_empty()
                && let Some(last) = segs.last().map(String::as_str)
            {
                if last == "map" {
                    let in_item_hint = if let ExprKind::Closure { params, body, .. } = &args[1].kind
                        && params.len() == 1
                    {
                        params[0]
                            .ty
                            .as_ref()
                            .filter(|te| !super::super::type_expr_has_infer(te))
                            .and_then(|te| {
                                self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                            })
                            .or_else(|| {
                                self.infer_closure_param_ty_from_ret(&params[0].pat, body, item_ty)
                            })
                    } else {
                        None
                    };
                    let hrecv = if let Some(in_ty) = in_item_hint {
                        self.check_iter_expr_with_item_hint(&args[0], in_ty)?
                    } else {
                        self.check_expr(&args[0], None)?
                    };
                    let prev_csig = self.expected_closure_sig.take();
                    self.expected_closure_sig = Some((Vec::new(), Some(item_ty)));
                    let res = self.check_method_call_on_hir(
                        hrecv,
                        args[0].span,
                        "map",
                        &[],
                        &args[1..],
                        None,
                        expr.span,
                        0,
                    );
                    self.expected_closure_sig = prev_csig;
                    return res;
                }
                if last == "zip"
                    && let TypeKind::Tuple(ts) = self.sema.types.get(item_ty).clone()
                    && ts.elems.len() == 2
                {
                    let mut hrecv = self.check_iter_expr_with_item_hint(&args[0], ts.elems[0])?;
                    if self
                        .sema
                        .core_trait_id("iter", "Iterator")
                        .is_some_and(|itid| !self.sema.type_implements_trait(hrecv.ty, itid))
                    {
                        hrecv = self.check_method_call_on_hir(
                            hrecv,
                            args[0].span,
                            "into_iter",
                            &[],
                            &[],
                            None,
                            args[0].span,
                            0,
                        )?;
                    }
                    let prev_arg0 = self.pending_arg0_hint.take();
                    self.pending_arg0_hint =
                        Some(super::super::PendingArgHint::IterItem(ts.elems[1]));
                    let res = self.check_method_call_on_hir(
                        hrecv,
                        args[0].span,
                        "zip",
                        &[],
                        &args[1..],
                        None,
                        expr.span,
                        0,
                    );
                    self.pending_arg0_hint = prev_arg0;
                    return res;
                }
                if last == "chain" {
                    let mut hrecv = self.check_iter_expr_with_item_hint(&args[0], item_ty)?;
                    if self
                        .sema
                        .core_trait_id("iter", "Iterator")
                        .is_some_and(|itid| !self.sema.type_implements_trait(hrecv.ty, itid))
                    {
                        hrecv = self.check_method_call_on_hir(
                            hrecv,
                            args[0].span,
                            "into_iter",
                            &[],
                            &[],
                            None,
                            args[0].span,
                            0,
                        )?;
                    }
                    let prev_arg0 = self.pending_arg0_hint.take();
                    self.pending_arg0_hint = Some(super::super::PendingArgHint::IterItem(item_ty));
                    let res = self.check_method_call_on_hir(
                        hrecv,
                        args[0].span,
                        "chain",
                        &[],
                        &args[1..],
                        None,
                        expr.span,
                        0,
                    );
                    self.pending_arg0_hint = prev_arg0;
                    return res;
                }
                if last == "repeat_n" {
                    let prev_arg0 = self.pending_arg0_hint.take();
                    self.pending_arg0_hint = Some(super::super::PendingArgHint::Type(item_ty));
                    let res = self.check_expr(expr, None);
                    self.pending_arg0_hint = prev_arg0;
                    return res;
                }
            }
            if args.is_empty()
                && let ExprKind::Path { segs, args: __pa } = &callee.kind
                && __pa.parent_ty_args().is_empty()
                && __pa.ty_args().is_empty()
                && segs.last().map(String::as_str) == Some("empty")
                && !self.sema.types.is_unsized(item_ty)
                && let Some(core_mod) = self.sema.core_mod_id
                && let Some(&iter_mod) = self.sema.modules[core_mod].submodules.get("iter")
                && let Some(&egid) = self.sema.modules[iter_mod].generic_types.get("Empty")
                && let Ok(empty_ty) = self.sema.instantiate_generic_type_mono(
                    egid,
                    vec![MonoArg::Type(item_ty)],
                    expr.span,
                )
            {
                return self.check_expr(expr, Some(empty_ty));
            }
            if args.len() == 1 {
                if let ExprKind::Path { segs, args: __pa } = &callee.kind
                    && __pa.parent_ty_args().is_empty()
                    && __pa.ty_args().is_empty()
                    && matches!(segs.last().map(String::as_str), Some("repeat" | "once"))
                {
                    let prev_arg0 = self.pending_arg0_hint.take();
                    self.pending_arg0_hint = Some(super::super::PendingArgHint::Type(item_ty));
                    let res = self.check_expr(expr, None);
                    self.pending_arg0_hint = prev_arg0;
                    return res;
                }
                if let ExprKind::Path { segs, args: __pa } = &callee.kind
                    && __pa.parent_ty_args().is_empty()
                    && __pa.ty_args().is_empty()
                    && segs.last().map(String::as_str) == Some("repeat_with")
                    && matches!(
                        args[0].kind,
                        ExprKind::Closure { .. } | ExprKind::Path { .. }
                    )
                {
                    let prev_csig = self.expected_closure_sig.take();
                    self.expected_closure_sig = Some((Vec::new(), Some(item_ty)));
                    let res = self.check_expr(expr, None);
                    self.expected_closure_sig = prev_csig;
                    return res;
                }
                if let ExprKind::Path { segs, args: __pa } = &callee.kind
                    && __pa.parent_ty_args().is_empty()
                    && __pa.ty_args().is_empty()
                    && segs.last().map(String::as_str) == Some("into_iter")
                    && let Some(arg_hint) = self.infer_iter_expr_hint(&args[0], item_ty)
                {
                    let prev_arg0 = self.pending_arg0_hint.take();
                    self.pending_arg0_hint = Some(super::super::PendingArgHint::Type(arg_hint));
                    let res = self.check_expr(expr, Some(arg_hint));
                    self.pending_arg0_hint = prev_arg0;
                    return res;
                }
                if let ExprKind::Tuple(es) = &args[0].kind
                    && let TypeKind::Tuple(ts) = self.sema.types.get(item_ty).clone()
                    && es.len() == ts.elems.len()
                {
                    let mut u_elems = Vec::with_capacity(es.len());
                    let mut any_inferred = false;
                    let mut all_ok = true;
                    for (e, &t) in es.iter().zip(ts.elems.iter()) {
                        if let Some(ih) = self.infer_iter_expr_hint(e, t) {
                            u_elems.push(ih);
                            any_inferred = true;
                        } else if let Some(qt) = self.quick_infer_expr_ty_ex(e, true) {
                            u_elems.push(qt);
                        } else {
                            all_ok = false;
                            break;
                        }
                    }
                    if all_ok && any_inferred {
                        let prev_arg0 = self.pending_arg0_hint.take();
                        self.pending_arg0_hint = Some(super::super::PendingArgHint::Type(
                            self.sema.types.intern_tuple(u_elems),
                        ));
                        let res = self.check_expr(expr, None);
                        self.pending_arg0_hint = prev_arg0;
                        return res;
                    }
                }
            }
        }
        if let ExprKind::MethodCall(__mc) = &expr.kind
            && let MethodCallExpr {
                receiver,
                method,
                ty_args,
                args,
            } = __mc.as_ref()
            && ty_args.is_empty()
            && (super::super::ast_util::expr_needs_inference_hint(receiver)
                || self.expr_has_unbound_generic_ret(receiver))
        {
            let mut recv_cand: Option<TypeId> = None;
            let mut multi = false;
            let n_ti = self.sema.trait_impls.len();
            for ti in 0..n_ti {
                let imp = &self.sema.trait_impls[ti];
                let Some(f_ret) = imp.block.items.iter().find_map(|it| match &it.kind {
                    ItemKind::Fn(f) if f.name == *method => f.ret.clone(),
                    _ => None,
                }) else {
                    continue;
                };
                let TypeExprKind::Path {
                    segs: rsegs,
                    args: rargs,
                } = &f_ret.kind
                else {
                    continue;
                };
                if !matches!(
                    rsegs.last().map(String::as_str),
                    Some("Option" | "Result" | "Vec")
                ) || rargs.is_empty()
                {
                    continue;
                }
                let GenericArg::Type(elem_te) = &rargs[0] else {
                    continue;
                };
                let imp_mod = imp.mod_id;
                let imp_gens = imp.block.generics.clone();
                let imp_target = imp.block.target.clone();
                let mut inf_t = BTreeMap::new();
                let mut inf_c = BTreeMap::new();
                self.sema.unify_type_expr(
                    elem_te, item_ty, &imp_gens, &mut inf_t, &mut inf_c, imp_mod, None,
                );
                if inf_t.is_empty() && inf_c.is_empty() {
                    continue;
                }
                if let Some(rty) =
                    self.try_resolve_under(&imp_target, imp_mod, None, None, &inf_t, &inf_c)
                {
                    if recv_cand.is_some_and(|prev| prev != rty) {
                        multi = true;
                        break;
                    }
                    recv_cand = Some(rty);
                }
            }
            if !multi
                && let Some(recv_hint) = recv_cand
                && let Ok(hrecv) = self.check_expr(receiver, Some(recv_hint))
            {
                return self.check_method_call_on_hir(
                    hrecv,
                    receiver.span,
                    method,
                    ty_args,
                    args,
                    None,
                    expr.span,
                    0,
                );
            }
        }
        if self.expected_rpit_assoc.is_none()
            && matches!(expr.kind, ExprKind::Call { .. } | ExprKind::MethodCall(_))
        {
            let prev_rpit_iter = self.rpit_iter_item;
            if self.rpit_iter_item.is_none() {
                self.rpit_iter_item = Some(item_ty);
            }
            self.expected_rpit_assoc =
                Some((String::from("Iterator"), String::from("Item"), item_ty));
            let res = self.check_expr(expr, None);
            self.expected_rpit_assoc = None;
            self.rpit_iter_item = prev_rpit_iter;
            return res;
        }
        self.check_expr(expr, None)
    }
}
