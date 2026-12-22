//! Initializer expression checking for partially-annotated and standard `let` statements.

use super::*;

impl<'a> BodyChecker<'a> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn check_partial_let_init(
        &mut self,
        pt: &TypeExpr,
        ie: &Expr,
        seed: Option<TypeId>,
        iter_item_hint: Option<TypeId>,
        ann_ty: &mut Option<TypeId>,
    ) -> Result<HirExpr, RustError> {
        let (peeled_ref, pt_eff, ie_eff) = match (&pt.kind, &ie.kind) {
            (
                TypeExprKind::Ref {
                    mutable: pm,
                    inner: pi,
                },
                ExprKind::Unary {
                    op: op @ (UnaryOp::AddrOf | UnaryOp::AddrOfMut),
                    expr: ei,
                },
            ) => (Some((*pm, *op)), pi.as_ref(), ei.as_ref()),
            _ => (None, pt, ie),
        };
        let seed_eff = if peeled_ref.is_some() {
            seed.and_then(|t| self.sema.types.deref_inner(t))
        } else {
            seed
        };
        let e = if let ExprKind::MethodCall(__mc) = &ie_eff.kind
            && let MethodCallExpr {
                receiver,
                method,
                ty_args,
                args,
            } = __mc.as_ref()
            && method == "try_into"
            && ty_args.is_empty()
            && args.is_empty()
            && let TypeExprKind::Path {
                segs: pt_segs,
                args: pt_args,
            } = &pt_eff.kind
            && pt_segs.last().map(String::as_str) == Some("Result")
            && pt_args.len() == 2
            && let GenericArg::Type(ok_te) = &pt_args[0]
            && let Some(ok_ty) = if !type_expr_has_infer(ok_te) {
                self.sema
                    .resolve_type(ok_te, self.mod_id, self.self_ty)
                    .ok()
            } else if let TypeExprKind::Array(elem_te, len_expr) = &ok_te.kind
                && matches!(elem_te.kind, TypeExprKind::Infer)
                && let Some(rty) = self.quick_infer_expr_ty(receiver)
                && let Some(elem_ty) = {
                    let base = self.sema.types.deref_inner(rty).unwrap_or(rty);
                    self.sema
                        .vec_elem_ty(base)
                        .or_else(|| match self.sema.types.get(base) {
                            TypeKind::Slice(se) => Some(*se),
                            TypeKind::Array { elem, .. } => Some(*elem),
                            _ => None,
                        })
                }
                && let Ok((cv, _)) =
                    self.sema
                        .eval_const_expr(len_expr, Some(TY_USIZE), self.mod_id, self.self_ty)
                && let Some(n) = cv.as_i128().and_then(|v| u64::try_from(v).ok())
            {
                Some(self.sema.types.intern_array(elem_ty, n))
            } else {
                None
            }
            && let Some(res_gid) = self.sema.core_result_gid()
            && let Ok(res_hint) = self.sema.instantiate_generic_type_mono(
                res_gid,
                vec![MonoArg::Type(ok_ty), MonoArg::Type(TY_UNIT)],
                ie_eff.span,
            ) {
            self.check_method_call(receiver, method, ty_args, args, Some(res_hint), ie_eff.span)?
        } else if let ExprKind::MethodCall(__mc) = &ie_eff.kind
            && let MethodCallExpr {
                receiver,
                method,
                ty_args,
                args,
            } = __mc.as_ref()
            && method == "collect"
            && ty_args.is_empty()
            && args.is_empty()
        {
            let hrecv = if let ExprKind::MethodCall(__mc) = &receiver.kind
                && let MethodCallExpr {
                    receiver: map_recv,
                    method: map_m,
                    ty_args: map_ty_args,
                    args: map_args,
                } = __mc.as_ref()
                && map_m == "map"
                && map_ty_args.is_empty()
                && map_args.len() == 1
                && matches!(map_args[0].kind, ExprKind::Closure { .. })
            {
                let map_recv_hint = self
                    .infer_partial_collect_empty_array_hint(pt_eff, map_recv, &map_args[0])
                    .or_else(|| {
                        let ExprKind::Range {
                            start: Some(lo),
                            end: Some(hi),
                            inclusive,
                        } = &map_recv.kind
                        else {
                            return None;
                        };
                        if !is_untyped_int_expr(lo) || !is_untyped_int_expr(hi) {
                            return None;
                        }
                        let ExprKind::Closure {
                            params: cparams,
                            body: cbody,
                            ..
                        } = &map_args[0].kind
                        else {
                            return None;
                        };
                        if cparams.len() != 1 || cparams[0].ty.is_some() {
                            return None;
                        }
                        let PatKind::Ident {
                            name: pname,
                            subpat: None,
                            ..
                        } = &cparams[0].pat.kind
                        else {
                            return None;
                        };
                        let raw_et = self.scan_expr_for_var_hint(pname, cbody)?;
                        let et = self.sema.types.deref_inner(raw_et).unwrap_or(raw_et);
                        if !self.sema.types.is_int(et) {
                            return None;
                        }
                        let core_mod = self.sema.core_mod_id?;
                        let &ops_mod = self.sema.modules[core_mod].submodules.get("ops")?;
                        let &rgid =
                            self.sema.modules[ops_mod]
                                .generic_types
                                .get(if *inclusive {
                                    "RangeInclusive"
                                } else {
                                    "Range"
                                })?;
                        self.sema
                            .instantiate_generic_type_mono(
                                rgid,
                                vec![MonoArg::Type(et)],
                                map_recv.span,
                            )
                            .ok()
                    });
                let h_inner = self.check_expr(map_recv, map_recv_hint)?;
                let inner_item = self
                    .sema
                    .core_trait_id("iter", "Iterator")
                    .and_then(|tid| self.sema.resolve_assoc_type(h_inner.ty, Some(tid), "Item"));
                let prev_cs = self.expected_closure_sig.clone();
                let prev_cpr = self.expected_closure_partial_ret.clone();
                if let Some(ii) = inner_item
                    && let Some(ret_h) = self
                        .infer_partial_collect_map_ret_hint(pt_eff, ii, &map_args[0])
                        .or_else(|| {
                            let is_res_partial = matches!(
                                &pt_eff.kind,
                                TypeExprKind::Path { segs, .. }
                                    if segs.last().map(String::as_str) == Some("Result")
                            );
                            (!is_res_partial)
                                .then_some(seed_eff)
                                .flatten()
                                .and_then(|se| {
                                    self.infer_collect_elem_ty(receiver, &[], Some(se))
                                        .or_else(|| self.extract_collect_item_ty(se, receiver.span))
                                })
                                .filter(|&se_elem| {
                                    let se_inner = self
                                        .sema
                                        .box_inner_ty(se_elem)
                                        .or_else(|| self.sema.rc_inner_ty(se_elem))
                                        .or_else(|| self.sema.types.deref_inner(se_elem))
                                        .unwrap_or(se_elem);
                                    if matches!(
                                        self.sema.types.get(se_inner),
                                        TypeKind::DynTrait(_)
                                    ) {
                                        return true;
                                    }
                                    if let ExprKind::Closure {
                                        params: cp,
                                        body: cb,
                                        ..
                                    } = &map_args[0].kind
                                        && cp.len() == 1
                                    {
                                        let mark = self.hint_env.len();
                                        self.push_pat_hint_bindings(&cp[0].pat, ii, "");
                                        let bty = self.quick_infer_expr_ty(cb);
                                        self.hint_env.truncate(mark);
                                        if let Some(bt) = bty {
                                            let bt_inner = self
                                                .sema
                                                .box_inner_ty(bt)
                                                .or_else(|| self.sema.rc_inner_ty(bt))
                                                .or_else(|| self.sema.types.deref_inner(bt))
                                                .unwrap_or(bt);
                                            if matches!(
                                                self.sema.types.get(bt_inner),
                                                TypeKind::DynTrait(_)
                                            ) {
                                                return false;
                                            }
                                        }
                                    }
                                    true
                                })
                        })
                {
                    self.expected_closure_sig = Some((vec![ii], Some(ret_h)));
                } else if let TypeExprKind::Path {
                    segs: pt_segs,
                    args: pt_args,
                } = &pt_eff.kind
                    && pt_args.len() == 2
                    && let (GenericArg::Type(k_te), GenericArg::Type(v_te)) =
                        (&pt_args[0], &pt_args[1])
                    && (!matches!(k_te.kind, TypeExprKind::Infer)
                        || !matches!(v_te.kind, TypeExprKind::Infer))
                    && self
                        .sema
                        .resolve_generic_type_path(pt_segs, self.mod_id)
                        .map(|g| self.unwrap_generic_type_alias(g))
                        .is_some_and(|ug| {
                            Some(ug) != self.sema.core_result_gid()
                                && Some(ug) != self.sema.core_option_gid()
                        })
                {
                    let pair_te = TypeExpr {
                        kind: TypeExprKind::Tuple(vec![k_te.clone(), v_te.clone()]),
                        span: pt_eff.span,
                    };
                    self.expected_closure_partial_ret = Some((self.mod_id, pair_te, None));
                }
                let wl_snap_map = self.sema.mono_worklist.len();
                let mapped = self.check_method_call_on_hir(
                    h_inner.clone(),
                    map_recv.span,
                    map_m,
                    map_ty_args,
                    map_args,
                    None,
                    receiver.span,
                    0,
                );
                self.expected_closure_sig = prev_cs;
                self.expected_closure_partial_ret = prev_cpr;
                match mapped {
                    Ok(v) => v,
                    Err(err)
                        if seed_eff.is_some() && err.message.starts_with("mismatched types") =>
                    {
                        self.sema.discard_mono_worklist_from(wl_snap_map);
                        match self.check_method_call_on_hir(
                            h_inner,
                            map_recv.span,
                            map_m,
                            map_ty_args,
                            map_args,
                            None,
                            receiver.span,
                            0,
                        ) {
                            Ok(v) => v,
                            Err(_) => {
                                self.sema.discard_mono_worklist_from(wl_snap_map);
                                return Err(err);
                            }
                        }
                    }
                    Err(err) => return Err(err),
                }
            } else if !matches!(
                &pt_eff.kind,
                TypeExprKind::Path { segs, .. }
                    if matches!(
                        segs.last().map(String::as_str),
                        Some("Result" | "Option")
                    )
            ) && let Some(ih) = seed_eff
                .and_then(|se| self.extract_collect_item_ty(se, receiver.span))
                .or(iter_item_hint)
            {
                let wl_snap = self.sema.mono_worklist.len();
                match self.check_iter_expr_with_item_hint(receiver, ih) {
                    Ok(v) => v,
                    Err(err) if err.message.starts_with("mismatched types") => {
                        self.sema.discard_mono_worklist_from(wl_snap);
                        match self.check_expr(receiver, None) {
                            Ok(v) => v,
                            Err(_) => {
                                self.sema.discard_mono_worklist_from(wl_snap);
                                return Err(err);
                            }
                        }
                    }
                    Err(err) => return Err(err),
                }
            } else {
                self.check_expr(receiver, None)?
            };
            let collect_seed = if seed_eff.is_some()
                && let Some(se) = seed_eff
                && let Some(se_elem) = self.sema.vec_elem_ty(se)
                && let Some(it_tid) = self.sema.core_trait_id("iter", "Iterator")
                && let Some(item_ty) = self.sema.resolve_assoc_type(hrecv.ty, Some(it_tid), "Item")
                && item_ty != se_elem
                && !self.sema.types.is_unsized(item_ty)
            {
                None
            } else if seed_eff.is_some()
                && let TypeExprKind::Path {
                    segs: pt_segs,
                    args: pt_args,
                } = &pt_eff.kind
                && pt_segs.last().map(String::as_str) == Some("Result")
                && pt_args.len() == 2
                && matches!(
                    &pt_args[1],
                    GenericArg::Type(err_te) if type_expr_has_infer(err_te)
                )
                && let Some(it_tid) = self.sema.core_trait_id("iter", "Iterator")
                && let Some(item_ty) = self.sema.resolve_assoc_type(hrecv.ty, Some(it_tid), "Item")
                && let TypeKind::Enum(item_et) = self.sema.types.get(item_ty)
                && item_et
                    .variants
                    .iter()
                    .any(|v| v.name == "Err" && v.fields.len() == 1)
            {
                None
            } else {
                seed_eff
            };
            let mut sv_collect_seed = collect_seed;
            let mut use_synthetic_targs = true;
            if sv_collect_seed.is_none()
                && let TypeExprKind::Path {
                    segs: sv_segs,
                    args: sv_args,
                } = &pt_eff.kind
                && sv_args.len() == 1
                && let GenericArg::Type(TypeExpr {
                    kind: TypeExprKind::Array(elem_te, len_expr),
                    ..
                }) = &sv_args[0]
                && matches!(elem_te.kind, TypeExprKind::Infer)
                && let Some(sv_gid) = self.sema.resolve_generic_type_path(sv_segs, self.mod_id)
                && let Some(it_tid) = self.sema.core_trait_id("iter", "Iterator")
                && let Some(item_ty) = self.sema.resolve_assoc_type(hrecv.ty, Some(it_tid), "Item")
                && !self.sema.types.is_unsized(item_ty)
                && let Ok((cv, _)) =
                    self.sema
                        .eval_const_expr(len_expr, Some(TY_USIZE), self.mod_id, self.self_ty)
                && let Some(n) = cv.as_i128().filter(|&v| v >= 0)
                && let arr_ty = self.sema.types.intern_array(item_ty, n as u64)
                && let Ok(sv_ty) = self.sema.instantiate_generic_type_mono(
                    sv_gid,
                    vec![MonoArg::Type(arr_ty)],
                    ie_eff.span,
                )
            {
                sv_collect_seed = Some(sv_ty);
                use_synthetic_targs = false;
            }
            let synthetic_targs = if use_synthetic_targs {
                vec![GenericArg::Type(pt_eff.clone())]
            } else {
                Vec::new()
            };
            let col = self.check_method_call_on_hir(
                hrecv,
                receiver.span,
                method,
                &synthetic_targs,
                args,
                sv_collect_seed,
                ie_eff.span,
                0,
            )?;
            if let Some((pm, op)) = peeled_ref {
                let rty = self.sema.types.intern_ref(pm, col.ty);
                HirExpr {
                    kind: HirExprKind::Unary {
                        op,
                        expr: Box::new(col),
                    },
                    ty: rty,
                    span: ie.span,
                }
            } else {
                col
            }
        } else if let ExprKind::Call { callee, args } = &ie_eff.kind
            && args.len() == 1
            && let ExprKind::Path { segs, .. } = &callee.kind
            && segs.len() >= 2
            && segs.last().map(String::as_str) == Some("from_iter")
            && let TypeExprKind::Path {
                segs: pt_segs,
                args: pt_args,
            } = &pt_eff.kind
            && pt_args.len() == 1
            && let Some(raw_gid) = self.sema.resolve_generic_type_path(pt_segs, self.mod_id)
            && self
                .sema
                .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                .map(|g| self.unwrap_generic_type_alias(g))
                == Some(self.unwrap_generic_type_alias(raw_gid))
        {
            let hiter = self.check_expr(&args[0], None)?;
            let item_ty = self
                .sema
                .core_trait_id("iter", "Iterator")
                .and_then(|tid| self.sema.resolve_assoc_type(hiter.ty, Some(tid), "Item"))
                .or_else(|| {
                    self.sema
                        .core_trait_id("iter", "IntoIterator")
                        .and_then(|tid| self.sema.resolve_assoc_type(hiter.ty, Some(tid), "Item"))
                });
            let target_ty = item_ty.and_then(|it| {
                if self.sema.types.is_unsized(it) {
                    return None;
                }
                match &pt_args[0] {
                    GenericArg::Type(TypeExpr {
                        kind: TypeExprKind::Array(elem_te, len_expr),
                        ..
                    }) if matches!(elem_te.kind, TypeExprKind::Infer) => {
                        let (cv, _) = self
                            .sema
                            .eval_const_expr(len_expr, Some(TY_USIZE), self.mod_id, self.self_ty)
                            .ok()?;
                        let n = cv.as_i128().filter(|&v| v >= 0)?;
                        let arr_ty = self.sema.types.intern_array(it, n as u64);
                        self.sema
                            .instantiate_generic_type_mono(
                                raw_gid,
                                vec![MonoArg::Type(arr_ty)],
                                ie_eff.span,
                            )
                            .ok()
                    }
                    GenericArg::Type(te) if matches!(te.kind, TypeExprKind::Infer) => {
                        self.instantiate_collect_container(raw_gid, it, ie_eff.span)
                    }
                    _ => None,
                }
            });
            let col = if let Some(tgt) = target_ty {
                let iter_hir = if self
                    .sema
                    .core_trait_id("iter", "Iterator")
                    .is_some_and(|tid| {
                        self.sema
                            .resolve_assoc_type(hiter.ty, Some(tid), "Item")
                            .is_some()
                    }) {
                    hiter
                } else {
                    self.check_method_call_on_hir(
                        hiter,
                        args[0].span,
                        "into_iter",
                        &[],
                        &[],
                        None,
                        args[0].span,
                        0,
                    )?
                };
                self.check_method_call_on_hir(
                    iter_hir,
                    args[0].span,
                    "collect",
                    &[],
                    &[],
                    Some(tgt),
                    ie_eff.span,
                    0,
                )?
            } else {
                self.check_expr(ie_eff, seed_eff)?
            };
            if let Some((pm, op)) = peeled_ref {
                let rty = self.sema.types.intern_ref(pm, col.ty);
                HirExpr {
                    kind: HirExprKind::Unary {
                        op,
                        expr: Box::new(col),
                    },
                    ty: rty,
                    span: ie.span,
                }
            } else {
                col
            }
        } else if let ExprKind::MethodCall(__mc) = &ie_eff.kind
            && let MethodCallExpr {
                receiver,
                method,
                ty_args,
                args,
            } = __mc.as_ref()
            && method == "into"
            && ty_args.is_empty()
            && args.is_empty()
        {
            let hrecv = self.check_expr(receiver, None)?;
            let into_exp = seed_eff.or_else(|| self.infer_partial_into_target_ty(pt_eff, hrecv.ty));
            let converted = self.check_method_call_on_hir(
                hrecv,
                receiver.span,
                method,
                ty_args,
                args,
                into_exp,
                ie_eff.span,
                0,
            )?;
            if let Some((pm, op)) = peeled_ref {
                let rty = self.sema.types.intern_ref(pm, converted.ty);
                HirExpr {
                    kind: HirExprKind::Unary {
                        op,
                        expr: Box::new(converted),
                    },
                    ty: rty,
                    span: ie.span,
                }
            } else {
                converted
            }
        } else if let ExprKind::MethodCall(__mc) = &ie_eff.kind
            && let MethodCallExpr {
                receiver,
                method,
                ty_args,
                args,
            } = __mc.as_ref()
            && matches!(method.as_str(), "partition" | "unzip")
            && ty_args.is_empty()
            && let TypeExprKind::Tuple(pts) = &pt_eff.kind
            && pts.len() == 2
        {
            let hrecv = if method == "unzip"
                && let Some(se) = seed_eff
                && let TypeKind::Tuple(ts) = self.sema.types.get(se).clone()
                && ts.elems.len() == 2
                && let (Some(a), Some(b)) = (
                    self.infer_collect_elem_ty(receiver, &[], Some(ts.elems[0])),
                    self.infer_collect_elem_ty(receiver, &[], Some(ts.elems[1])),
                ) {
                let pair_ty = self.sema.types.intern_tuple(vec![a, b]);
                self.check_iter_expr_with_item_hint(receiver, pair_ty)?
            } else {
                self.check_expr(receiver, None)?
            };
            let item_ty = self
                .sema
                .core_trait_id("iter", "Iterator")
                .and_then(|tid| self.sema.resolve_assoc_type(hrecv.ty, Some(tid), "Item"));
            let resolve_part_container = |this: &mut Self,
                                          te: &TypeExpr,
                                          elem: TypeId|
             -> Option<TypeId> {
                if !type_expr_has_infer(te) {
                    return this.sema.resolve_type(te, this.mod_id, this.self_ty).ok();
                }
                let TypeExprKind::Path { segs, args: pargs } = &te.kind else {
                    return None;
                };
                if pargs.len() == 1
                    && matches!(
                        pargs[0],
                        GenericArg::Type(TypeExpr {
                            kind: TypeExprKind::Infer,
                            ..
                        })
                    )
                    && let Some(gid) = this.sema.resolve_generic_type_path(segs, this.mod_id)
                {
                    this.sema
                        .instantiate_generic_type_mono(gid, vec![MonoArg::Type(elem)], ie_eff.span)
                        .ok()
                } else if pargs.len() == 2
                    && let TypeKind::Tuple(tt) = this.sema.types.get(elem).clone()
                    && tt.elems.len() == 2
                    && let Some(gid) = this.sema.resolve_generic_type_path(segs, this.mod_id)
                {
                    let mut margs = Vec::with_capacity(2);
                    for (i, ga) in pargs.iter().enumerate() {
                        match ga {
                            GenericArg::Type(TypeExpr {
                                kind: TypeExprKind::Infer,
                                ..
                            }) => margs.push(MonoArg::Type(tt.elems[i])),
                            GenericArg::Type(arg_te) if !type_expr_has_infer(arg_te) => {
                                let resolved = this
                                    .sema
                                    .resolve_type(arg_te, this.mod_id, this.self_ty)
                                    .ok()?;
                                margs.push(MonoArg::Type(resolved));
                            }
                            _ => return None,
                        }
                    }
                    let tpl_gens = this.sema.generic_types[gid.0 as usize].generics.clone();
                    let tpl_mod = this.sema.generic_types[gid.0 as usize].mod_id;
                    for gp in tpl_gens.iter().skip(margs.len()) {
                        if let GenericParam::Type(__tp) = gp
                            && let TypeGenericParam {
                                default: Some(def_te),
                                ..
                            } = __tp.as_ref()
                            && let Ok(dt) = this.sema.resolve_type(def_te, tpl_mod, None)
                        {
                            margs.push(MonoArg::Type(dt));
                        }
                    }
                    this.sema
                        .instantiate_generic_type_mono(gid, margs, ie_eff.span)
                        .ok()
                } else {
                    None
                }
            };
            let part_exp = if method == "partition"
                && let Some(it) = item_ty
                && let Some(c0) = resolve_part_container(self, &pts[0], it)
            {
                Some(self.sema.types.intern_tuple(vec![c0, c0]))
            } else if method == "unzip"
                && let Some(it) = item_ty
                && let TypeKind::Tuple(tt) = self.sema.types.get(it).clone()
                && tt.elems.len() == 2
                && let Some(c0) = resolve_part_container(self, &pts[0], tt.elems[0])
                && let Some(c1) = resolve_part_container(self, &pts[1], tt.elems[1])
            {
                Some(self.sema.types.intern_tuple(vec![c0, c1]))
            } else {
                seed_eff
            };
            self.check_method_call_on_hir(
                hrecv,
                receiver.span,
                method,
                ty_args,
                args,
                part_exp,
                ie_eff.span,
                0,
            )?
        } else if seed.is_none()
            && !matches!(ie.kind, ExprKind::Block { .. } | ExprKind::Try(_))
            && let Some(ih) = iter_item_hint
        {
            let wl_snap = self.sema.mono_worklist.len();
            match self.check_iter_expr_with_item_hint(ie, ih) {
                Ok(v) => v,
                Err(err) if err.message.starts_with("mismatched types") => {
                    self.sema.discard_mono_worklist_from(wl_snap);
                    match self.check_expr(ie, None) {
                        Ok(v) => v,
                        Err(_) => {
                            self.sema.discard_mono_worklist_from(wl_snap);
                            return Err(err);
                        }
                    }
                }
                Err(err) => return Err(err),
            }
        } else {
            let prev_ep = self.expected_partial_ty.take();
            let prev_te = self.try_err_hint;
            let mut merged_seed = seed.and_then(|s| self.resolve_partial_type_expr(pt, s).ok());
            let mut exact_sv_collect: Option<(GenericTypeId, u64)> = None;
            if merged_seed.is_none()
                && let TypeExprKind::Path {
                    segs: psegs,
                    args: pargs,
                } = &pt.kind
                && pargs.len() == 1
                && let GenericArg::Type(TypeExpr {
                    kind: TypeExprKind::Array(elem_te, len_expr),
                    ..
                }) = &pargs[0]
                && matches!(elem_te.kind, TypeExprKind::Infer)
                && let Some(gid) = self.sema.resolve_generic_type_path(psegs, self.mod_id)
            {
                fn find_push_arg(e: &Expr) -> Option<&Expr> {
                    match &e.kind {
                        ExprKind::Block { block, .. } => {
                            for st in &block.stmts {
                                if let StmtKind::Expr { expr, .. } = &st.kind
                                    && let Some(a) = find_push_arg(expr)
                                {
                                    return Some(a);
                                }
                            }
                            block.tail.as_deref().and_then(find_push_arg)
                        }
                        ExprKind::If {
                            then_blk,
                            else_expr,
                            ..
                        } => then_blk
                            .stmts
                            .iter()
                            .find_map(|st| match &st.kind {
                                StmtKind::Expr { expr, .. } => find_push_arg(expr),
                                _ => None,
                            })
                            .or_else(|| then_blk.tail.as_deref().and_then(find_push_arg))
                            .or_else(|| else_expr.as_deref().and_then(find_push_arg)),
                        ExprKind::MethodCall(__mc1)
                            if let MethodCallExpr { method, args, .. } = __mc1.as_ref()
                                && method == "push"
                                && args.len() == 1 =>
                        {
                            Some(&args[0])
                        }
                        _ => None,
                    }
                }
                let sv_elem_ty = find_push_arg(ie)
                    .and_then(|pa| self.quick_infer_expr_ty(pa))
                    .or_else(|| {
                        if let ExprKind::MethodCall(__mc) = &ie.kind
                            && let MethodCallExpr {
                                receiver,
                                method,
                                args,
                                ..
                            } = __mc.as_ref()
                            && method == "collect"
                            && args.is_empty()
                        {
                            self.infer_for_iter_elem_ty(receiver, false)
                        } else {
                            None
                        }
                    });
                if let Ok((cv, _)) =
                    self.sema
                        .eval_const_expr(len_expr, Some(TY_USIZE), self.mod_id, self.self_ty)
                    && let Some(n) = cv.as_i128().filter(|&v| v >= 0)
                {
                    if let Some(elem_ty) = sv_elem_ty {
                        let arr_ty = self.sema.types.intern_array(elem_ty, n as u64);
                        merged_seed = self
                            .sema
                            .instantiate_generic_type_mono(
                                gid,
                                vec![MonoArg::Type(arr_ty)],
                                ie.span,
                            )
                            .ok();
                    } else if let ExprKind::MethodCall(__mc) = &ie.kind
                        && let MethodCallExpr {
                            method,
                            ty_args,
                            args,
                            ..
                        } = __mc.as_ref()
                        && matches!(method.as_str(), "collect" | "to_smallvec")
                        && ty_args.is_empty()
                        && args.is_empty()
                    {
                        exact_sv_collect = Some((gid, n as u64));
                    }
                }
            }
            if let Some((sv_gid, sv_n)) = exact_sv_collect
                && let ExprKind::MethodCall(__mc) = &ie.kind
                && let MethodCallExpr {
                    receiver,
                    method,
                    ty_args,
                    args,
                } = __mc.as_ref()
            {
                let r = (|| -> Result<HirExpr, RustError> {
                    let hrecv = self.check_expr(receiver, None)?;
                    let elem_opt = if method == "to_smallvec" {
                        let deref_tid = self.sema.core_trait_id("ops", "Deref");
                        let mut cur = hrecv.ty;
                        let mut found = None;
                        for _ in 0..4 {
                            if let Some(vt) = self.sema.vec_elem_ty(cur) {
                                found = Some(vt);
                                break;
                            }
                            match *self.sema.types.get(cur) {
                                TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => {
                                    found = Some(e);
                                    break;
                                }
                                TypeKind::Ref { inner, .. } => {
                                    cur = inner;
                                    continue;
                                }
                                _ => {}
                            }
                            if let Some(dtid) = deref_tid
                                && let Some(dt) =
                                    self.sema.resolve_assoc_type(cur, Some(dtid), "Target")
                                && dt != cur
                            {
                                cur = dt;
                                continue;
                            }
                            break;
                        }
                        found
                    } else {
                        self.sema.core_trait_id("iter", "Iterator").and_then(|tid| {
                            self.sema.resolve_assoc_type(hrecv.ty, Some(tid), "Item")
                        })
                    };
                    let col_exp = elem_opt
                        .filter(|&it| !self.sema.types.is_unsized(it))
                        .and_then(|it| {
                            let arr_ty = self.sema.types.intern_array(it, sv_n);
                            self.sema
                                .instantiate_generic_type_mono(
                                    sv_gid,
                                    vec![MonoArg::Type(arr_ty)],
                                    ie.span,
                                )
                                .ok()
                        });
                    self.check_method_call_on_hir(
                        hrecv,
                        receiver.span,
                        method,
                        ty_args,
                        args,
                        col_exp,
                        ie.span,
                        0,
                    )
                })();
                self.try_err_hint = prev_te;
                self.expected_partial_ty = prev_ep;
                r?
            } else {
                let prev_tok = self.try_ok_hint;
                if merged_seed.is_none() {
                    self.expected_partial_ty = Some((self.mod_id, pt.clone(), None));
                    let (pt_mod, exp_pt) =
                        self.expand_type_alias_for_unify(self.mod_id, pt.clone());
                    if let TypeExprKind::Path {
                        segs: psegs,
                        args: pargs,
                    } = &exp_pt.kind
                        && pargs.len() == 2
                        && self
                            .sema
                            .resolve_generic_type_path(psegs, pt_mod)
                            .map(|g| self.unwrap_generic_type_alias(g))
                            == self.sema.core_result_gid()
                    {
                        if let GenericArg::Type(err_te) = &pargs[1]
                            && !type_expr_has_infer(err_te)
                            && let Ok(err_ty) = self.sema.resolve_type(err_te, pt_mod, self.self_ty)
                        {
                            self.try_err_hint = Some(err_ty);
                        }
                        if let GenericArg::Type(ok_te) = &pargs[0]
                            && !type_expr_has_infer(ok_te)
                            && let Ok(ok_ty) = self.sema.resolve_type(ok_te, pt_mod, self.self_ty)
                        {
                            self.try_ok_hint = Some(ok_ty);
                        }
                    }
                }
                let r = self.check_expr(ie, merged_seed);
                self.try_ok_hint = prev_tok;
                self.try_err_hint = prev_te;
                self.expected_partial_ty = prev_ep;
                r?
            }
        };
        let resolved = self.resolve_partial_type_expr(pt, e.ty)?;
        *ann_ty = Some(resolved);
        self.coerce_expr(e, resolved)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn check_non_partial_let_init(
        &mut self,
        pat: &Pat,
        ie: &Expr,
        block: &Block,
        stmt_idx: usize,
        expected: Option<TypeId>,
        ann_ty: Option<TypeId>,
        hint_ty: Option<TypeId>,
        iter_item_hint: Option<TypeId>,
    ) -> Result<HirExpr, RustError> {
        let catch_unwind_ret_hint = if ann_ty.is_none()
            && hint_ty.is_none()
            && let PatKind::Ident {
                name, subpat: None, ..
            } = &pat.kind
            && let ExprKind::Call { callee, args } = &ie.kind
            && args.len() == 1
            && matches!(args[0].kind, ExprKind::Closure { .. })
            && matches!(
                &callee.kind,
                ExprKind::Path { segs, .. }
                    if segs.last().map(String::as_str)
                        == Some("catch_unwind")
            )
            && let Some(Expr {
                kind: ExprKind::MethodCall(__mc),
                ..
            }) = block.tail.as_deref()
            && let MethodCallExpr {
                receiver: tr,
                method: tm,
                ..
            } = __mc.as_ref()
            && is_var_path(tr, name)
            && matches!(
                tm.as_str(),
                "unwrap_or_else" | "unwrap_or" | "unwrap" | "expect"
            ) {
            expected
                .or_else(|| (!self.is_inferring_ret).then_some(self.ret_ty))
                .filter(|&t| t != TY_UNIT)
        } else {
            None
        };
        let e = if let Some(cu_ret) = catch_unwind_ret_hint {
            let prev_cs = self
                .expected_closure_sig
                .replace((Vec::new(), Some(cu_ret)));
            let r = self.check_expr(ie, None);
            self.expected_closure_sig = prev_cs;
            r?
        } else if ann_ty.is_none()
            && hint_ty.is_none()
            && let Some(ih) = iter_item_hint
        {
            let wl_snap = self.sema.mono_worklist.len();
            match self.check_iter_expr_with_item_hint(ie, ih) {
                Ok(v) => v,
                Err(err) if err.message.starts_with("mismatched types") => {
                    self.sema.discard_mono_worklist_from(wl_snap);
                    match self.check_expr(ie, None) {
                        Ok(v) => v,
                        Err(_) => {
                            self.sema.discard_mono_worklist_from(wl_snap);
                            return Err(err);
                        }
                    }
                }
                Err(err) => return Err(err),
            }
        } else if ann_ty.is_none()
            && hint_ty.is_none()
            && let PatKind::Ident {
                name, subpat: None, ..
            } = &pat.kind
            && let ExprKind::MethodCall(__mc) = &ie.kind
            && let MethodCallExpr {
                method,
                ty_args,
                args,
                ..
            } = __mc.as_ref()
            && method == "collect"
            && ty_args.is_empty()
            && args.is_empty()
            && let Some((ep_mod, ep_te, ep_sub)) = self.expected_partial_ty.clone()
            && let TypeExprKind::Tuple(pts) = &ep_te.kind
            && let Some(Expr {
                kind: ExprKind::Tuple(tes),
                ..
            }) = block.tail.as_deref()
            && pts.len() == tes.len()
            && let Some(slot_idx) = tes.iter().position(|te| is_var_path(te, name))
            && !matches!(pts[slot_idx].kind, TypeExprKind::Infer)
        {
            let prev_ep = self
                .expected_partial_ty
                .replace((ep_mod, pts[slot_idx].clone(), ep_sub));
            let r = self.check_expr(ie, None);
            self.expected_partial_ty = prev_ep;
            r?
        } else if ann_ty.is_none()
            && hint_ty.is_none()
            && let PatKind::Ident {
                name, subpat: None, ..
            } = &pat.kind
            && block.tail.as_deref().is_some_and(|t| is_var_path(t, name))
            && let Some(ep) = self.expected_partial_ty.clone().or_else(|| {
                (self.scopes.len() <= 2)
                    .then(|| self.partial_rpit_ret.clone())
                    .flatten()
            })
        {
            let prev_ep = self.expected_partial_ty.replace(ep);
            let r = self.check_expr(ie, None);
            self.expected_partial_ty = prev_ep;
            r?
        } else if ann_ty.is_none()
            && hint_ty.is_none()
            && let PatKind::Ident {
                name, subpat: None, ..
            } = &pat.kind
            && let ExprKind::MethodCall(__mc) = &ie.kind
            && let MethodCallExpr {
                receiver,
                method,
                ty_args,
                args,
            } = __mc.as_ref()
            && method == "collect"
            && ty_args.is_empty()
            && args.is_empty()
            && let Some(cgid) = self.infer_collect_container_gid_from_uses(
                name,
                &block.stmts[stmt_idx + 1..],
                block.tail.as_deref(),
            )
        {
            let hrecv = self.check_expr(receiver, None)?;
            let item_ty = self
                .sema
                .core_trait_id("iter", "Iterator")
                .and_then(|tid| self.sema.resolve_assoc_type(hrecv.ty, Some(tid), "Item"));
            let col_exp =
                item_ty.and_then(|it| self.instantiate_collect_container(cgid, it, ie.span));
            self.check_method_call_on_hir(
                hrecv,
                receiver.span,
                method,
                ty_args,
                args,
                col_exp,
                ie.span,
                0,
            )?
        } else if ann_ty.is_none() && hint_ty.is_some() {
            let wl_snap = self.sema.mono_worklist.len();
            match self.check_expr(ie, hint_ty) {
                Ok(v) => v,
                Err(err)
                    if err.message.starts_with("mismatched types")
                        || err.message.starts_with("the `?` operator") =>
                {
                    self.sema.discard_mono_worklist_from(wl_snap);
                    match self.check_expr(ie, None) {
                        Ok(v) => v,
                        Err(_) => {
                            self.sema.discard_mono_worklist_from(wl_snap);
                            return Err(err);
                        }
                    }
                }
                Err(err) => return Err(err),
            }
        } else if ann_ty.is_none()
            && hint_ty.is_none()
            && let PatKind::Ident {
                name: arr_map_name,
                subpat: None,
                ..
            } = &pat.kind
            && let ExprKind::MethodCall(__mc) = &ie.kind
            && let MethodCallExpr {
                receiver: mr,
                method: mm,
                args: ma,
                ..
            } = __mc.as_ref()
            && mm == "map"
            && ma.len() == 1
            && let Some(mr_ty) = self.quick_infer_expr_ty(mr)
            && let mr_inner = self.sema.types.deref_inner(mr_ty).unwrap_or(mr_ty)
            && let TypeKind::Array { len: arr_len, .. } = *self.sema.types.get(mr_inner)
            && let Some(sl_ty) = self.infer_local_hint(
                arr_map_name,
                &block.stmts[stmt_idx + 1..],
                block.tail.as_deref(),
                expected,
            )
            && let sl_inner = self.sema.types.deref_inner(sl_ty).unwrap_or(sl_ty)
            && let TypeKind::Slice(el_ty) = *self.sema.types.get(sl_inner)
        {
            let arr_exp = self.sema.types.intern_array(el_ty, arr_len);
            let wl_snap = self.sema.mono_worklist.len();
            match self.check_expr(ie, Some(arr_exp)) {
                Ok(v) => v,
                Err(err) if err.message.starts_with("mismatched types") => {
                    self.sema.discard_mono_worklist_from(wl_snap);
                    match self.check_expr(ie, None) {
                        Ok(v) => v,
                        Err(_) => {
                            self.sema.discard_mono_worklist_from(wl_snap);
                            return Err(err);
                        }
                    }
                }
                Err(err) => return Err(err),
            }
        } else if ann_ty.is_none()
            && hint_ty.is_none()
            && self.expected_rpit_assoc.is_none()
            && let PatKind::Ident {
                name: rpit_iter_name,
                subpat: None,
                ..
            } = &pat.kind
            && let Some(item_ty) = self.infer_rpit_iter_item_from_uses(
                rpit_iter_name,
                ie,
                &block.stmts[stmt_idx + 1..],
                block.tail.as_deref(),
            )
        {
            let prev_ra = self.expected_rpit_assoc.replace((
                String::from("Iterator"),
                String::from("Item"),
                item_ty,
            ));
            let r = self.check_expr(ie, None);
            self.expected_rpit_assoc = prev_ra;
            r?
        } else if ann_ty.is_none()
            && hint_ty.is_none()
            && self.expected_partial_ty.is_none()
            && matches!(
                &ie.kind,
                ExprKind::MethodCall(__mc) if { let MethodCallExpr { ty_args, .. } = __mc.as_ref(); ty_args.is_empty() })
            && let PatKind::Ident {
                name: part_name,
                subpat: None,
                ..
            } = &pat.kind
            && let Some((ep_mod, ep_te)) = self.infer_partial_ty_from_struct_field_uses(
                part_name,
                &block.stmts[stmt_idx + 1..],
                block.tail.as_deref(),
            )
        {
            let prev_ep = self.expected_partial_ty.replace((ep_mod, ep_te, None));
            let r = self.check_expr(ie, None);
            self.expected_partial_ty = prev_ep;
            r?
        } else if ann_ty.is_none()
            && hint_ty.is_none()
            && self.nom_parser_ie.is_some()
            && let PatKind::TupleStruct(__ts) = &pat.kind
            && let TupleStructPat { path, elems, .. } = __ts.as_ref()
            && path.last().map(String::as_str) == Some("Ok")
            && elems.len() == 1
            && let PatKind::Ident {
                name: ok_name,
                subpat: None,
                ..
            } = &elems[0].kind
            && let Some(ok_hint) = self.scan_stmts_for_var_hint(
                ok_name,
                &block.stmts[stmt_idx + 1..],
                block.tail.as_deref(),
                expected,
            )
        {
            let prev_tok_le = self.try_ok_hint.replace(ok_hint);
            let r = self.check_expr(ie, None);
            self.try_ok_hint = prev_tok_le;
            r?
        } else if ann_ty.is_none()
            && hint_ty.is_none()
            && let Some((nom_i, nom_e)) = self.nom_parser_ie
            && let Some((nom_tok, nom_ep, nom_csig)) = self.infer_winnow_let_hints(
                pat,
                ie,
                &block.stmts[stmt_idx + 1..],
                block.tail.as_deref(),
                expected,
                nom_i,
                nom_e,
            )
        {
            let prev_tok_w = self.try_ok_hint;
            let prev_ep_w = self.expected_partial_ty.clone();
            let prev_cs_w = self.expected_closure_sig.clone();
            if let Some(t) = nom_tok {
                self.try_ok_hint = Some(t);
            }
            if let Some(ep) = nom_ep {
                self.expected_partial_ty = Some(ep);
            }
            if let Some(cs) = nom_csig {
                self.expected_closure_sig = Some(cs);
            }
            let r = self.check_expr(ie, None);
            self.try_ok_hint = prev_tok_w;
            self.expected_partial_ty = prev_ep_w;
            self.expected_closure_sig = prev_cs_w;
            r?
        } else {
            self.check_expr(ie, ann_ty.or(hint_ty))?
        };
        if let Some(at) = ann_ty {
            self.coerce_expr(e, at)
        } else {
            Ok(e)
        }
    }
}
