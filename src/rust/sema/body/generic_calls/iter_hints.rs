//! Iterator and `IntoIterator`-bound argument hint inference.

use super::*;

impl<'a> BodyChecker<'a> {
    pub(in super::super) fn infer_iter_expr_hint(
        &mut self,
        arg: &Expr,
        item_ty: TypeId,
    ) -> Option<TypeId> {
        fn elem_needs_item_hint(e: &Expr) -> bool {
            super::super::ast_util::expr_needs_inference_hint(e)
                || matches!(
                    &e.kind,
                    ExprKind::MethodCall(__mc)
                        if { let MethodCallExpr { method, ty_args, .. } = __mc.as_ref(); matches!(method.as_str(), "upcast" | "into") && ty_args.is_empty() })
                || matches!(
                    &e.kind,
                    ExprKind::Tuple(es) if es.iter().any(elem_needs_item_hint)
                )
        }
        match &arg.kind {
            ExprKind::Array(es)
                if es.is_empty()
                    || es.iter().any(elem_needs_item_hint)
                    || self.quick_infer_expr_ty(arg).is_none() =>
            {
                Some(self.sema.types.intern_array(item_ty, es.len() as u64))
            }
            ExprKind::Block { block, .. }
                if !self.sema.types.is_unsized(item_ty)
                    && block.tail.as_deref().is_some_and(|t| {
                        super::super::is_var_path(t, "$vec_lit")
                            || super::super::is_var_path(t, "$vec_buf")
                            || super::super::is_var_path(t, "$v")
                    })
                    && {
                        let pushes: Vec<&Expr> = block
                            .stmts
                            .iter()
                            .filter_map(|st| match &st.kind {
                                StmtKind::Expr {
                                    expr:
                                        Expr {
                                            kind:
                                                ExprKind::MethodCall(__mc),
                                            ..
                                        },
                                    ..
                                } if let MethodCallExpr {
                                                    method,
                                                    args: pargs,
                                                    ..
                                                } = __mc.as_ref() && method == "push" && pargs.len() == 1 => Some(&pargs[0]),
                                _ => None,
                            })
                            .collect();
                        pushes.is_empty() || pushes.iter().any(|e| elem_needs_item_hint(e))
                    }
                    && let Some(vgid) = self.sema.core_vec_gid() =>
            {
                self.sema
                    .instantiate_generic_type_mono(vgid, vec![MonoArg::Type(item_ty)], arg.span)
                    .ok()
            }
            ExprKind::Unary {
                op: UnaryOp::AddrOf,
                expr: inner,
            } if matches!(
                &inner.kind,
                ExprKind::Array(es) if es.is_empty() || es.iter().any(elem_needs_item_hint)
            ) =>
            {
                if let ExprKind::Array(es) = &inner.kind {
                    let eff_elem = if let TypeKind::Ref { inner: elem_ty, .. } =
                        *self.sema.types.get(item_ty)
                        && !es.is_empty()
                        && !es.iter().all(|e| {
                            matches!(
                                e.kind,
                                ExprKind::Unary {
                                    op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                    ..
                                }
                            )
                        }) {
                        elem_ty
                    } else {
                        item_ty
                    };
                    let arr = self.sema.types.intern_array(eff_elem, es.len() as u64);
                    Some(self.sema.types.intern_ref(false, arr))
                } else {
                    None
                }
            }
            ExprKind::ArrayRepeat { value, count }
                if super::super::ast_util::expr_needs_inference_hint(value) =>
            {
                let (cv, _) = self
                    .sema
                    .eval_const_expr(count, Some(TY_USIZE), self.mod_id, self.self_ty)
                    .ok()?;
                let n = cv.as_i128().filter(|&n| n >= 0)? as u64;
                Some(self.sema.types.intern_array(item_ty, n))
            }
            ExprKind::Unary {
                op: op @ (UnaryOp::AddrOf | UnaryOp::AddrOfMut),
                expr: inner,
            } => {
                if let ExprKind::Array(es) = &inner.kind
                    && let TypeKind::Ref { inner: elem_ty, .. } = *self.sema.types.get(item_ty)
                    && (es.is_empty()
                        || es
                            .iter()
                            .any(super::super::ast_util::expr_needs_inference_hint))
                {
                    let arr = self.sema.types.intern_array(elem_ty, es.len() as u64);
                    return Some(self.sema.types.intern_ref(*op == UnaryOp::AddrOfMut, arr));
                }
                None
            }
            ExprKind::Call { callee, args }
                if args.len() <= 1
                    && let ExprKind::Path { segs, args: __pa } = &callee.kind
                    && __pa.parent_ty_args().is_empty()
                    && __pa.ty_args().is_empty()
                    && let Some(iter_fn) = segs.last().map(String::as_str)
                    && matches!(iter_fn, "once" | "repeat" | "empty")
                    && (segs.len() == 1 || segs[segs.len() - 2] == "iter")
                    && !self.sema.types.is_unsized(item_ty)
                    && let Some(core_mod) = self.sema.core_mod_id
                    && let Some(&iter_mod) = self.sema.modules[core_mod].submodules.get("iter")
                    && let Some(ty_name) = match iter_fn {
                        "once" => Some("Once"),
                        "repeat" => Some("Repeat"),
                        "empty" => Some("Empty"),
                        _ => None,
                    }
                    && let Some(&igid) = self.sema.modules[iter_mod].generic_types.get(ty_name) =>
            {
                self.sema
                    .instantiate_generic_type_mono(igid, vec![MonoArg::Type(item_ty)], arg.span)
                    .ok()
            }
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr { method, args, .. } = __mc.as_ref() && method == "then_some" && args.len() == 1 =>
            {
                let ogid = self.sema.core_option_gid()?;
                self.sema
                    .instantiate_generic_type_mono(ogid, vec![MonoArg::Type(item_ty)], arg.span)
                    .ok()
            }
            ExprKind::MethodCall(__mc) if let MethodCallExpr {
                receiver,
                method,
                args,
                ..
            } = __mc.as_ref() && matches!(method.as_str(), "and_then" | "or_else" | "filter" | "map")
                && args.len() == 1
                && let Some(ogid) = self.sema.core_option_gid()
                && self.quick_infer_expr_ty(receiver).is_some_and(|rty| {
                    let inner = self.sema.types.deref_inner(rty).unwrap_or(rty);
                    self.sema
                        .mono_type_origin
                        .get(&inner)
                        .is_some_and(|(g, _)| *g == ogid)
                }) =>
            {
                self.sema
                    .instantiate_generic_type_mono(ogid, vec![MonoArg::Type(item_ty)], arg.span)
                    .ok()
            }
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr { method, .. } = __mc.as_ref() && matches!(method.as_str(), "map" | "filter_map") =>
            {
                let it_tid = self.sema.core_trait_id("iter", "Iterator")?;
                Some(self.sema.types.intern_dyn_trait(DynTraitType {
                    autos: Vec::new(),
                    trait_id: it_tid.0 as usize,
                    name: String::from("Iterator"),
                    type_args: Vec::new(),
                    assoc_bindings: vec![(String::from("Item"), item_ty)],
                    fn_sig: None,
                }))
            }
            ExprKind::Call { callee, args }
                if args.is_empty()
                    && let ExprKind::Path {
                        segs,
                        args: path_args,
                    } = &callee.kind
                    && segs.len() >= 2
                    && path_args.is_empty()
                    && let Some(mname) = segs.last().map(String::as_str)
                    && matches!(mname, "empty" | "new" | "default")
                    && !self.sema.types.is_unsized(item_ty)
                    && let Some(raw_gid) = self
                        .sema
                        .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                    && self.sema.generic_types[raw_gid.0 as usize]
                        .generics
                        .iter()
                        .filter(|g| matches!(g, GenericParam::Type(__tp) if matches!(__tp.as_ref(), TypeGenericParam { default: None, .. })))
                        .count()
                        == 1
                    && let Ok(inst_ty) = self.sema.instantiate_generic_type_mono(
                        raw_gid,
                        vec![MonoArg::Type(item_ty)],
                        arg.span,
                    ) =>
            {
                let ret_ty = if let Some((_, isub, fdecl, _, fmod)) =
                    self.sema.find_generic_impl_method(inst_ty, mname)
                    && let Some(ret_te) = &fdecl.ret
                {
                    self.try_resolve_under(
                        ret_te,
                        fmod,
                        Some(inst_ty),
                        Some(&isub),
                        &BTreeMap::new(),
                        &BTreeMap::new(),
                    )
                } else {
                    Some(inst_ty)
                };
                if let Some(rt) = ret_ty
                    && self
                        .sema
                        .core_trait_id("iter", "IntoIterator")
                        .and_then(|ii_tid| self.sema.resolve_assoc_type(rt, Some(ii_tid), "Item"))
                        == Some(item_ty)
                {
                    Some(rt)
                } else {
                    None
                }
            }
            ExprKind::Call { callee, args }
                if !args.is_empty()
                    && !self.sema.types.is_unsized(item_ty)
                    && let ExprKind::Path {
                        segs,
                        args: path_args,
                    } = &callee.kind
                    && path_args.is_empty()
                    && let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id) =>
            {
                let decl = self.sema.generic_fns[gfid.0 as usize].decl.clone();
                let fn_mod = self.sema.generic_fns[gfid.0 as usize].mod_id;
                let ret_te = decl.ret.as_ref()?;
                if decl.generics.is_empty() || decl.params.len() != args.len() {
                    return None;
                }
                let TypeExprKind::Path {
                    segs: rsegs,
                    args: rargs,
                } = &ret_te.kind
                else {
                    return None;
                };
                let raw_rgid = self.sema.resolve_generic_type_path(rsegs, fn_mod)?;
                let rgid = self.unwrap_generic_type_alias(raw_rgid);
                let iter_tid = self.sema.core_trait_id("iter", "Iterator")?;
                let mut inf_t = BTreeMap::new();
                let mut inf_c = BTreeMap::new();
                for (a, p) in args.iter().zip(decl.params.iter()) {
                    if let FnParam::Typed { ty: pte, .. } = p
                        && !super::super::ast_util::expr_needs_inference_hint(a)
                        && let Some(at) = self.quick_infer_expr_ty(a)
                    {
                        self.sema.unify_type_expr(
                            pte,
                            at,
                            &decl.generics,
                            &mut inf_t,
                            &mut inf_c,
                            fn_mod,
                            None,
                        );
                    }
                }
                self.sema.sync_trait_impl_index();
                let impl_idxs = self
                    .sema
                    .trait_impls_by_trait
                    .get(&iter_tid)
                    .cloned()
                    .unwrap_or_default();
                let mut bound_item = false;
                for ti_idx in impl_idxs {
                    let imp_mod = self.sema.trait_impls[ti_idx].mod_id;
                    let imp_block = alloc::rc::Rc::clone(&self.sema.trait_impls[ti_idx].block);
                    let TypeExprKind::Path {
                        segs: tsegs,
                        args: targs,
                    } = &imp_block.target.kind
                    else {
                        continue;
                    };
                    if targs.len() != rargs.len() {
                        continue;
                    }
                    let Some(igid) = self
                        .sema
                        .resolve_generic_type_path(tsegs, imp_mod)
                        .map(|g| self.unwrap_generic_type_alias(g))
                    else {
                        continue;
                    };
                    if igid != rgid {
                        continue;
                    }
                    let item_te = imp_block.items.iter().find_map(|it| match &it.kind {
                        ItemKind::TypeAlias(__ta) if let TypeAliasDecl { name, ty, .. } = __ta.as_ref() && name == "Item" => Some(ty.clone()),
                        _ => None,
                    });
                    if let Some(TypeExpr {
                        kind:
                            TypeExprKind::Path {
                                segs: isegs,
                                args: iargs,
                            },
                        ..
                    }) = item_te
                        && isegs.len() == 1
                        && iargs.is_empty()
                    {
                        for (ta, ra) in targs.iter().zip(rargs.iter()) {
                            if let (
                                GenericArg::Type(TypeExpr {
                                    kind:
                                        TypeExprKind::Path {
                                            segs: ts,
                                            args: tpa,
                                        },
                                    ..
                                }),
                                GenericArg::Type(ra_te),
                            ) = (ta, ra)
                                && ts == &isegs
                                && tpa.is_empty()
                            {
                                self.sema.unify_type_expr(
                                    ra_te,
                                    item_ty,
                                    &decl.generics,
                                    &mut inf_t,
                                    &mut inf_c,
                                    fn_mod,
                                    None,
                                );
                                bound_item = true;
                            }
                        }
                    }
                    if bound_item {
                        break;
                    }
                }
                if !bound_item {
                    return None;
                }
                self.try_resolve_under(ret_te, fn_mod, None, None, &inf_t, &inf_c)
            }
            ExprKind::MethodCall(__mc) if let MethodCallExpr {
                receiver,
                method,
                ty_args,
                args,
                ..
            } = __mc.as_ref() && ty_args.is_empty()
                && !self.sema.types.is_unsized(item_ty)
                && !matches!(&receiver.kind, ExprKind::Array(_))
                && let Some(rty_raw) = self.quick_infer_expr_ty(receiver)
                && let rty = self.sema.types.deref_inner(rty_raw).unwrap_or(rty_raw)
                && let Some((_, imp_subst, fdecl, _, fn_mod)) =
                    self.sema.find_generic_impl_method(rty, method)
                && !fdecl.generics.is_empty()
                && fdecl.params.len() == args.len() + 1
                && let Some(ret_te) = fdecl.ret.clone()
                && let TypeExprKind::Path {
                    segs: rsegs,
                    args: rargs,
                } = &ret_te.kind
                && let Some(raw_rgid) = self.sema.resolve_generic_type_path(rsegs, fn_mod) =>
            {
                let rgid = self.unwrap_generic_type_alias(raw_rgid);
                let iter_tid = self.sema.core_trait_id("iter", "Iterator")?;
                let mut inf_t = BTreeMap::new();
                let mut inf_c = BTreeMap::new();
                for (a, p) in args.iter().zip(fdecl.params.iter().skip(1)) {
                    if let FnParam::Typed { ty: pte, .. } = p
                        && !super::super::ast_util::expr_needs_inference_hint(a)
                        && let Some(at) = self.quick_infer_expr_ty(a)
                    {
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
                self.sema.sync_trait_impl_index();
                let impl_idxs = self
                    .sema
                    .trait_impls_by_trait
                    .get(&iter_tid)
                    .cloned()
                    .unwrap_or_default();
                let mut bound_item = false;
                for ti_idx in impl_idxs {
                    let imp_mod = self.sema.trait_impls[ti_idx].mod_id;
                    let imp_block = alloc::rc::Rc::clone(&self.sema.trait_impls[ti_idx].block);
                    let TypeExprKind::Path {
                        segs: tsegs,
                        args: targs,
                    } = &imp_block.target.kind
                    else {
                        continue;
                    };
                    if targs.len() != rargs.len() {
                        continue;
                    }
                    let Some(igid) = self
                        .sema
                        .resolve_generic_type_path(tsegs, imp_mod)
                        .map(|g| self.unwrap_generic_type_alias(g))
                    else {
                        continue;
                    };
                    if igid != rgid {
                        continue;
                    }
                    let Some(raw_item_te) = imp_block.items.iter().find_map(|it| match &it.kind {
                        ItemKind::TypeAlias(__ta) if let TypeAliasDecl { name, ty, .. } = __ta.as_ref() && name == "Item" => Some(ty.clone()),
                        _ => None,
                    }) else {
                        continue;
                    };
                    let (exp_mod, exp_item_te) =
                        self.expand_type_alias_for_unify(imp_mod, raw_item_te);
                    let mut imp_inf_t = BTreeMap::new();
                    let mut imp_inf_c = BTreeMap::new();
                    self.sema.unify_type_expr(
                        &exp_item_te,
                        item_ty,
                        &imp_block.generics,
                        &mut imp_inf_t,
                        &mut imp_inf_c,
                        exp_mod,
                        None,
                    );
                    if imp_inf_t.is_empty()
                        && let TypeExprKind::Path {
                            segs: isegs,
                            args: iargs,
                        } = &exp_item_te.kind
                        && isegs.last().map(String::as_str) == Some("Result")
                        && let Some(GenericArg::Type(ok_te)) = iargs.first()
                        && let TypeKind::Enum(iet) = self.sema.types.get(item_ty).clone()
                        && let Some(ok_v) = iet
                            .variants
                            .iter()
                            .find(|v| v.name == "Ok" && v.fields.len() == 1)
                    {
                        self.sema.unify_type_expr(
                            ok_te,
                            ok_v.fields[0].ty,
                            &imp_block.generics,
                            &mut imp_inf_t,
                            &mut imp_inf_c,
                            exp_mod,
                            None,
                        );
                    }
                    if imp_inf_t.is_empty() && imp_inf_c.is_empty() {
                        continue;
                    }
                    for (ta, ra) in targs.iter().zip(rargs.iter()) {
                        if let (
                            GenericArg::Type(TypeExpr {
                                kind:
                                    TypeExprKind::Path {
                                        segs: ts,
                                        args: tpa,
                                    },
                                ..
                            }),
                            GenericArg::Type(ra_te),
                        ) = (ta, ra)
                            && ts.len() == 1
                            && tpa.is_empty()
                            && let Some(&resolved_t) = imp_inf_t.get(&ts[0])
                        {
                            self.sema.unify_type_expr(
                                ra_te,
                                resolved_t,
                                &fdecl.generics,
                                &mut inf_t,
                                &mut inf_c,
                                fn_mod,
                                Some(rty),
                            );
                            bound_item = true;
                        }
                    }
                    if bound_item {
                        break;
                    }
                }
                if !bound_item {
                    return None;
                }
                self.try_resolve_under(&ret_te, fn_mod, Some(rty), Some(&imp_subst), &inf_t, &inf_c)
            }
            ExprKind::MethodCall(__mc) if let MethodCallExpr {
                receiver,
                method,
                ty_args,
                args,
                ..
            } = __mc.as_ref() && method == "into_iter"
                && ty_args.is_empty()
                && args.is_empty()
                && let ExprKind::Array(es) = &receiver.kind
                && (es.is_empty()
                    || es.iter().any(|e| {
                        super::super::ast_util::expr_needs_inference_hint(e)
                            || self.expr_has_unbound_generic_ret(e)
                    })) =>
            {
                let gid = self.sema.resolve_generic_type_path(
                    &[
                        String::new(),
                        String::from("core"),
                        String::from("array"),
                        String::from("IntoIter"),
                    ],
                    self.mod_id,
                )?;
                self.sema
                    .instantiate_generic_type_mono(
                        gid,
                        vec![MonoArg::Type(item_ty), MonoArg::Const(es.len() as i128)],
                        arg.span,
                    )
                    .ok()
            }
            ExprKind::Range {
                start,
                end,
                inclusive,
            } if self.sema.types.is_int(item_ty)
                && start.as_deref().is_none_or(is_untyped_int_expr)
                && end.as_deref().is_none_or(is_untyped_int_expr) =>
            {
                let rname = match (start.is_some(), end.is_some(), *inclusive) {
                    (true, true, false) => "Range",
                    (true, true, true) => "RangeInclusive",
                    (true, false, false) => "RangeFrom",
                    (false, true, false) => "RangeTo",
                    (false, true, true) => "RangeToInclusive",
                    _ => return None,
                };
                let gid = self.sema.resolve_generic_type_path(
                    &[
                        String::new(),
                        String::from("core"),
                        String::from("ops"),
                        String::from(rname),
                    ],
                    self.mod_id,
                )?;
                self.sema
                    .instantiate_generic_type_mono(gid, vec![MonoArg::Type(item_ty)], arg.span)
                    .ok()
            }
            ExprKind::Call { callee, args } => {
                if let ExprKind::Path { segs, args: __pa } = &callee.kind
                    && __pa.ty_args().is_empty()
                {
                    let last = segs.last().map(String::as_str);
                    if args.len() == 1
                        && last == Some("Some")
                        && let Some(ogid) = self.sema.core_option_gid()
                    {
                        return self
                            .sema
                            .instantiate_generic_type_mono(
                                ogid,
                                vec![MonoArg::Type(item_ty)],
                                arg.span,
                            )
                            .ok();
                    }
                    if args.len() <= 1
                        && segs.len() >= 2
                        && segs[segs.len() - 2] == "Vec"
                        && ((args.is_empty() && last == Some("new"))
                            || (args.len() == 1 && last == Some("with_capacity")))
                        && let Some(vgid) = self.sema.core_vec_gid()
                    {
                        return self
                            .sema
                            .instantiate_generic_type_mono(
                                vgid,
                                vec![MonoArg::Type(item_ty)],
                                arg.span,
                            )
                            .ok();
                    }
                    let is_iter_module_fn = segs.len() == 1
                        || segs.get(segs.len() - 2).map(String::as_str) == Some("iter");
                    let iter_struct = if is_iter_module_fn {
                        match (last, args.len()) {
                            (Some("repeat"), 1) => Some("Repeat"),
                            (Some("repeat_n"), 2) => Some("RepeatN"),
                            (Some("once"), 1) => Some("Once"),
                            (Some("empty"), 0) => Some("Empty"),
                            _ => None,
                        }
                    } else {
                        None
                    };
                    if iter_struct.is_none()
                        && segs.len() >= 2
                        && let Some(fn_name) = last
                        && let Some(raw_gid) = self
                            .sema
                            .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                    {
                        let ugid = self.unwrap_generic_type_alias(raw_gid);
                        let raw_tpl = self.sema.generic_types[raw_gid.0 as usize].clone();
                        let type_gps: Vec<&str> = raw_tpl
                            .generics
                            .iter()
                            .filter_map(|gp| match gp {
                                GenericParam::Type(__tp) => { let TypeGenericParam { name, .. } = __tp.as_ref(); Some(name.as_str()) },
                                _ => None,
                            })
                            .collect();
                        if type_gps.len() == 1 {
                            let is_iter_like = {
                                self.sema.sync_trait_impl_index();
                                let it_tid = self.sema.core_trait_id("iter", "Iterator");
                                let ii_tid = self.sema.core_trait_id("iter", "IntoIterator");
                                let utpl_name =
                                    self.sema.generic_types[ugid.0 as usize].name.clone();
                                self.sema.trait_impls.iter().any(|ti| {
                                    let is_it = ti.trait_id.is_some_and(|tid| {
                                        Some(tid) == it_tid || Some(tid) == ii_tid
                                    });
                                    if !is_it {
                                        return false;
                                    }
                                    let target = match &ti.block.target.kind {
                                        TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                                        _ => &ti.block.target,
                                    };
                                    let TypeExprKind::Path {
                                        segs: ts,
                                        args: targs,
                                    } = &target.kind
                                    else {
                                        return false;
                                    };
                                    if ts.last().map(String::as_str) != Some(utpl_name.as_str()) {
                                        return false;
                                    }
                                    // Require `type Item = T` where `T` is a bare generic parameter
                                    // appearing directly in `target`'s type args (e.g. `RawList<(), T>`
                                    // or `UnalignedBuffer<'a, T>`), NOT `NeedsDropTypes<F>` whose
                                    // `Item` is an unrelated concrete/wrapper type.
                                    let Some(item_te) = ti.block.items.iter().find_map(|it| {
                                        match &it.kind {
                                            ItemKind::TypeAlias(__ta)
                                                if let TypeAliasDecl { name, ty, .. } = __ta.as_ref() && name == "Item" =>
                                            {
                                                Some(ty)
                                            }
                                            _ => None,
                                        }
                                    }) else {
                                        return false;
                                    };
                                    let TypeExprKind::Path {
                                        segs: isegs,
                                        args: iargs,
                                    } = &item_te.kind
                                    else {
                                        return false;
                                    };
                                    isegs.len() == 1
                                        && iargs.is_empty()
                                        && ti.block.generics.iter().any(|gp| {
                                            matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == &isegs[0] })
                                        })
                                        && targs.iter().any(|ga| {
                                            matches!(
                                                ga,
                                                GenericArg::Type(TypeExpr {
                                                    kind: TypeExprKind::Path { segs: asg, args: aa },
                                                    ..
                                                }) if asg.len() == 1 && aa.is_empty() && asg[0] == isegs[0]
                                            )
                                        })
                                })
                            };
                            if is_iter_like
                                && let Ok(inst_ty) = self.sema.instantiate_generic_type_mono(
                                    raw_gid,
                                    vec![MonoArg::Type(item_ty)],
                                    arg.span,
                                )
                            {
                                self.sema.sync_generic_impl_index();
                                let returns_ref = self
                                    .sema
                                    .find_generic_impl_for_type_template(ugid, fn_name)
                                    .and_then(|(_, _, fd, _)| fd.ret)
                                    .is_some_and(|rt| matches!(rt.kind, TypeExprKind::Ref { .. }));
                                if returns_ref {
                                    return Some(self.sema.types.intern_ref(false, inst_ty));
                                }
                                return Some(inst_ty);
                            }
                        }
                    }
                    if let Some(sname) = iter_struct
                        && let Some(gid) = self.sema.resolve_generic_type_path(
                            &[
                                String::new(),
                                String::from("core"),
                                String::from("iter"),
                                String::from(sname),
                            ],
                            self.mod_id,
                        )
                    {
                        return self
                            .sema
                            .instantiate_generic_type_mono(
                                gid,
                                vec![MonoArg::Type(item_ty)],
                                arg.span,
                            )
                            .ok();
                    }
                    if segs.len() >= 2
                        && let Some(gid) = self
                            .sema
                            .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                        && let eff_gid = self.unwrap_generic_type_alias(gid)
                        && let Some(it_tid) = self.sema.core_trait_id("iter", "Iterator")
                    {
                        self.sema.sync_trait_impl_index();
                        let cand_idxs = self
                            .sema
                            .trait_impl_assoc_by_head
                            .get(&(
                                String::from("Item"),
                                crate::rust::sema::ImplTargetHead::Generic(eff_gid),
                            ))
                            .cloned()
                            .unwrap_or_default();
                        for idx in cand_idxs {
                            let imp = self.sema.trait_impls[idx].clone();
                            if imp.trait_id != Some(it_tid) {
                                continue;
                            }
                            let Some((item_te, _, eval_mod)) =
                                self.sema.lookup_trait_impl_or_default_type(&imp, "Item")
                            else {
                                continue;
                            };
                            let mut inf_t = BTreeMap::new();
                            let mut inf_c = BTreeMap::new();
                            self.sema.unify_type_expr(
                                &item_te,
                                item_ty,
                                &imp.block.generics,
                                &mut inf_t,
                                &mut inf_c,
                                eval_mod,
                                None,
                            );
                            if let Some((_, cimp, fdecl, _)) = self
                                .sema
                                .find_generic_impl_for_type_template(eff_gid, segs.last().unwrap())
                            {
                                let mut c_inf_t = BTreeMap::new();
                                let mut c_inf_c = BTreeMap::new();
                                for (a, fp) in args.iter().zip(fdecl.params.iter()) {
                                    if let FnParam::Typed { ty: pte, .. } = fp
                                        && let Some(aty) = self.quick_infer_expr_ty(a)
                                    {
                                        self.sema.unify_type_expr(
                                            pte,
                                            aty,
                                            &cimp.block.generics,
                                            &mut c_inf_t,
                                            &mut c_inf_c,
                                            cimp.mod_id,
                                            None,
                                        );
                                    }
                                }
                                if let (
                                    TypeExprKind::Path { args: cargs, .. },
                                    TypeExprKind::Path { args: iargs, .. },
                                ) = (&cimp.block.target.kind, &imp.block.target.kind)
                                {
                                    for (ca, ia) in cargs.iter().zip(iargs.iter()) {
                                        if let (GenericArg::Type(cte), GenericArg::Type(ite)) =
                                            (ca, ia)
                                            && let Some(cty) = self.try_resolve_under(
                                                cte,
                                                cimp.mod_id,
                                                None,
                                                None,
                                                &c_inf_t,
                                                &c_inf_c,
                                            )
                                        {
                                            self.sema.unify_type_expr(
                                                ite,
                                                cty,
                                                &imp.block.generics,
                                                &mut inf_t,
                                                &mut inf_c,
                                                imp.mod_id,
                                                None,
                                            );
                                        }
                                    }
                                }
                            }
                            if let Some(target_ty) = self.try_resolve_under(
                                &imp.block.target,
                                imp.mod_id,
                                None,
                                None,
                                &inf_t,
                                &inf_c,
                            ) {
                                return Some(target_ty);
                            }
                        }
                    }
                    if let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id) {
                        let (tpl_mod, tpl_gens, ret_opt) = {
                            let tpl = &self.sema.generic_fns[gfid.0 as usize];
                            (tpl.mod_id, tpl.decl.generics.clone(), tpl.decl.ret.clone())
                        };
                        if let Some(rt) = ret_opt {
                            let (unify_mod, exp_rt) = self.expand_type_alias_for_unify(tpl_mod, rt);
                            if let TypeExprKind::Path { args: cargs, .. } = &exp_rt.kind
                                && let Some(GenericArg::Type(elem_te)) = cargs.first()
                            {
                                let is_fn_bound_param = match &elem_te.kind {
                                    TypeExprKind::Path { segs: es, args: ea }
                                        if es.len() == 1 && ea.is_empty() =>
                                    {
                                        tpl_gens.iter().any(|gp| {
                                            matches!(
                                                gp,
                                                GenericParam::Type(__tp) if matches!(__tp.as_ref(), TypeGenericParam {
                                                    name,
                                                    fn_bound: Some(_),
                                                    ..
                                                } if name == &es[0]))
                                        })
                                    }
                                    _ => false,
                                };
                                if is_fn_bound_param {
                                    return None;
                                }
                                let mut inf_t = BTreeMap::new();
                                let mut inf_c = BTreeMap::new();
                                self.sema.unify_type_expr(
                                    elem_te, item_ty, &tpl_gens, &mut inf_t, &mut inf_c, tpl_mod,
                                    None,
                                );
                                if inf_t.is_empty() && inf_c.is_empty() && unify_mod != tpl_mod {
                                    self.sema.unify_type_expr(
                                        elem_te, item_ty, &tpl_gens, &mut inf_t, &mut inf_c,
                                        unify_mod, None,
                                    );
                                }
                                if !inf_t.is_empty() || !inf_c.is_empty() {
                                    let saved_subst = core::mem::take(&mut self.sema.subst_stack);
                                    self.sema.subst_stack.push(SubstEnv {
                                        types: inf_t,
                                        consts: inf_c,
                                        ..SubstEnv::default()
                                    });
                                    let resolved = self
                                        .sema
                                        .resolve_type(&exp_rt, tpl_mod, None)
                                        .or_else(|_| {
                                            self.sema.resolve_type(&exp_rt, unify_mod, None)
                                        })
                                        .ok();
                                    self.sema.subst_stack = saved_subst;
                                    if resolved.is_some() {
                                        return resolved;
                                    }
                                }
                            }
                        }
                    }
                }
                None
            }
            ExprKind::Match { arms, .. } if !arms.is_empty() => {
                // Handle `match ... { ... => Either::Left(iter::empty()), ... => Either::Right(iter::once(...)) }`
                // by inferring inner iterators from `item_ty` and instantiating `Either<L, R>`.
                let mut enum_gid: Option<GenericTypeId> = None;
                let mut variant_args: BTreeMap<usize, TypeId> = BTreeMap::new();
                for arm in arms {
                    let ExprKind::Call { callee, args } = &arm.body.kind else {
                        continue;
                    };
                    if args.len() != 1 {
                        continue;
                    }
                    let ExprKind::Path { segs, args: __pa } = &callee.kind
                    else {
                        continue;
                    }; let parent_ty_args = __pa.parent_ty_args(); let ty_args = __pa.ty_args();
                    if segs.len() < 2 || !parent_ty_args.is_empty() || !ty_args.is_empty() {
                        continue;
                    }
                    let Some((gid, vidx)) = self
                        .sema
                        .resolve_generic_enum_variant_path(segs, self.mod_id)
                    else {
                        continue;
                    };
                    let gid = self.unwrap_generic_type_alias(gid);
                    if enum_gid.is_some_and(|g| g != gid) {
                        return None;
                    }
                    enum_gid = Some(gid);
                    if !variant_args.contains_key(&vidx)
                        && let Some(ity) = self
                            .infer_iter_expr_hint(&args[0], item_ty)
                            .filter(|&t| !self.sema.types.is_unsized(t))
                            .or_else(|| self.quick_infer_expr_ty(&args[0]))
                    {
                        variant_args.insert(vidx, ity);
                    }
                }
                if let Some(gid) = enum_gid {
                    let tpl = self.sema.generic_types[gid.0 as usize].clone();
                    if let crate::rust::sema::generics::GenericTypeKind::Enum(ed) = &tpl.kind
                        && tpl.generics.len() == ed.variants.len()
                        && variant_args.len() == tpl.generics.len()
                    {
                        let mut inf_t = BTreeMap::new();
                        let mut inf_c = BTreeMap::new();
                        for (vidx, &ity) in &variant_args {
                            if let Some(v) = ed.variants.get(*vidx)
                                && let StructKind::Tuple(tfs) = &v.kind
                                && tfs.len() == 1
                            {
                                self.sema.unify_type_expr(
                                    &tfs[0].ty,
                                    ity,
                                    &tpl.generics,
                                    &mut inf_t,
                                    &mut inf_c,
                                    tpl.mod_id,
                                    None,
                                );
                            }
                        }
                        if let Ok((_, margs)) = self.finalize_generic_bindings(
                            &tpl.name,
                            &tpl.generics,
                            &inf_t,
                            &inf_c,
                            tpl.mod_id,
                            arg.span,
                        ) {
                            return self
                                .sema
                                .instantiate_generic_type_mono(gid, margs, arg.span)
                                .ok();
                        }
                    }
                }
                None
            }
            ExprKind::Try(inner) => {
                if let ExprKind::MethodCall(__mc) = &inner.kind && let MethodCallExpr {
                    receiver,
                    method,
                    ty_args,
                    ..
                } = __mc.as_ref()
                    && ty_args.is_empty()
                    && let Some(rty_raw) = self.quick_infer_expr_ty(receiver)
                    && let Some(it_tid) = self.sema.core_trait_id("iter", "Iterator")
                {
                    let rty = self.sema.types.deref_inner(rty_raw).unwrap_or(rty_raw);
                    if let Some((_, imp_subst, fdecl, _, fn_mod)) = self
                        .sema
                        .find_generic_impl_method(rty, method)
                        .or_else(|| self.sema.find_trait_impl_method(rty, method, None))
                        && !fdecl.generics.is_empty()
                        && let Some(ret_te) = &fdecl.ret
                    {
                        let (exp_mod, exp_ret) =
                            self.expand_type_alias_for_unify(fn_mod, ret_te.clone());
                        if let TypeExprKind::Path {
                            segs: rsegs,
                            args: rargs,
                        } = &exp_ret.kind
                            && matches!(rsegs.last().map(String::as_str), Some("Result" | "Option"))
                            && let Some(GenericArg::Type(ok_te)) = rargs.first()
                            && let TypeExprKind::Path { segs: isegs, .. } = &ok_te.kind
                            && let Some(iter_gid) = self
                                .sema
                                .resolve_generic_type_path(isegs, exp_mod)
                                .or_else(|| self.sema.resolve_generic_type_path(isegs, fn_mod))
                                .map(|g| self.unwrap_generic_type_alias(g))
                        {
                            self.sema.sync_trait_impl_index();
                            let cands = self
                                .sema
                                .trait_impls_by_trait
                                .get(&it_tid)
                                .cloned()
                                .unwrap_or_default();
                            for idx in cands {
                                let imp = &self.sema.trait_impls[idx];
                                let imp_mod = imp.mod_id;
                                let imp_target = imp.block.target.clone();
                                let TypeExprKind::Path { segs: tsegs, .. } = &imp_target.kind
                                else {
                                    continue;
                                };
                                if !self
                                    .sema
                                    .resolve_generic_type_path(tsegs, imp_mod)
                                    .is_some_and(|g| self.unwrap_generic_type_alias(g) == iter_gid)
                                {
                                    continue;
                                }
                                let Some((item_te, _, item_mod)) =
                                    self.sema.lookup_trait_impl_or_default_type(imp, "Item")
                                else {
                                    continue;
                                };
                                let imp_gens = imp.block.generics.clone();
                                let mut inf_t = BTreeMap::new();
                                let mut inf_c = BTreeMap::new();
                                let (umod, exp_item_te) =
                                    self.expand_type_alias_for_unify(item_mod, item_te);
                                self.sema.unify_type_expr(
                                    &exp_item_te,
                                    item_ty,
                                    &imp_gens,
                                    &mut inf_t,
                                    &mut inf_c,
                                    umod,
                                    None,
                                );
                                if let Some(resolved_iter) = self.try_resolve_under(
                                    &imp_target,
                                    imp_mod,
                                    None,
                                    Some(&imp_subst),
                                    &inf_t,
                                    &inf_c,
                                ) {
                                    return Some(resolved_iter);
                                }
                            }
                        }
                    }
                }
                if let ExprKind::Call { callee, .. } = &inner.kind
                    && let ExprKind::Path { segs, args: __pa } = &callee.kind
                    && __pa.parent_ty_args().is_empty()
                    && __pa.ty_args().is_empty()
                    && let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id)
                {
                    let (tpl_mod, tpl_gens, ret_opt) = {
                        let tpl = &self.sema.generic_fns[gfid.0 as usize];
                        (tpl.mod_id, tpl.decl.generics.clone(), tpl.decl.ret.clone())
                    };
                    if let Some(rt) = ret_opt {
                        let (unify_mod, exp_rt) = self.expand_type_alias_for_unify(tpl_mod, rt);
                        if let TypeExprKind::Path {
                            segs: rsegs,
                            args: rargs,
                            ..
                        } = &exp_rt.kind
                            && matches!(rsegs.last().map(String::as_str), Some("Result" | "Option"))
                            && let Some(GenericArg::Type(ok_te)) = rargs.first()
                            && let TypeExprKind::Path { args: cargs, .. } = &ok_te.kind
                            && let Some(GenericArg::Type(elem_te)) = cargs.first()
                        {
                            let mut inf_t = BTreeMap::new();
                            let mut inf_c = BTreeMap::new();
                            self.sema.unify_type_expr(
                                elem_te, item_ty, &tpl_gens, &mut inf_t, &mut inf_c, tpl_mod, None,
                            );
                            if inf_t.is_empty() && inf_c.is_empty() && unify_mod != tpl_mod {
                                self.sema.unify_type_expr(
                                    elem_te, item_ty, &tpl_gens, &mut inf_t, &mut inf_c, unify_mod,
                                    None,
                                );
                            }
                            if !inf_t.is_empty() || !inf_c.is_empty() {
                                let saved_subst = core::mem::take(&mut self.sema.subst_stack);
                                self.sema.subst_stack.push(SubstEnv {
                                    types: inf_t,
                                    consts: inf_c,
                                    ..SubstEnv::default()
                                });
                                let resolved = self
                                    .sema
                                    .resolve_type(ok_te, tpl_mod, None)
                                    .or_else(|_| self.sema.resolve_type(ok_te, unify_mod, None))
                                    .ok();
                                self.sema.subst_stack = saved_subst;
                                return resolved;
                            }
                        }
                    }
                }
                None
            }
            ExprKind::MethodCall(__mc) if let MethodCallExpr {
                receiver,
                method,
                ty_args,
                ..
            } = __mc.as_ref() && ty_args.is_empty() => {
                let wrap = match method.as_str() {
                    "take" => Some("Take"),
                    "skip" => Some("Skip"),
                    "rev" => Some("Rev"),
                    "cycle" => Some("Cycle"),
                    "peekable" => Some("Peekable"),
                    "fuse" => Some("Fuse"),
                    _ => None,
                }?;
                let inner_ty = self.infer_iter_expr_hint(receiver, item_ty)?;
                let gid = self.sema.resolve_generic_type_path(
                    &[
                        String::new(),
                        String::from("core"),
                        String::from("iter"),
                        String::from(wrap),
                    ],
                    self.mod_id,
                )?;
                self.sema
                    .instantiate_generic_type_mono(gid, vec![MonoArg::Type(inner_ty)], arg.span)
                    .ok()
            }
            _ => None,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(in super::super) fn infer_empty_vec_from_into_iter_bound(
        &mut self,
        arg: &Expr,
        pte: &TypeExpr,
        generics: &[GenericParam],
        where_assoc_bounds: &[(TypeExpr, Vec<String>, String, TypeExpr)],
        tpl_mod: usize,
        tpl_self: Option<TypeId>,
        base_subst: Option<&SubstEnv>,
        inf_types: &BTreeMap<String, TypeId>,
        inf_consts: &BTreeMap<String, (i128, TypeId)>,
    ) -> Option<TypeId> {
        let (pte_ref_mut, inner_pte) = match &pte.kind {
            TypeExprKind::Ref { mutable, inner } => (Some(*mutable), inner.as_ref()),
            _ => (None, pte),
        };
        let TypeExprKind::Path { segs, args } = &inner_pte.kind else {
            return None;
        };
        if segs.len() != 1 || !args.is_empty() {
            return None;
        }
        let pname = &segs[0];
        let vgid = self.sema.core_vec_gid()?;
        let untyped_int_arr_len: Option<u64> = {
            let inner_arg = match &arg.kind {
                ExprKind::Unary {
                    op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                    expr,
                } if pte_ref_mut.is_some() => Some(expr.as_ref()),
                _ if pte_ref_mut.is_none() => Some(arg),
                _ => None,
            };
            match inner_arg.map(|e| &e.kind) {
                Some(ExprKind::Array(es))
                    if !es.is_empty() && es.iter().all(is_untyped_int_expr) =>
                {
                    Some(es.len() as u64)
                }
                Some(ExprKind::ArrayRepeat { value, count }) if is_untyped_int_expr(value) => self
                    .sema
                    .eval_const_expr(count, Some(TY_USIZE), self.mod_id, self.self_ty)
                    .ok()
                    .and_then(|(cv, _)| cv.as_i128())
                    .filter(|&n| n >= 0)
                    .map(|n| n as u64),
                _ => None,
            }
        };
        let empty_slice_ref_mut: Option<bool> = match &arg.kind {
            ExprKind::Unary {
                op: op @ (UnaryOp::AddrOf | UnaryOp::AddrOfMut),
                expr,
            } if pte_ref_mut.is_none() => match &expr.kind {
                ExprKind::Index { base, index }
                    if matches!(index.kind, ExprKind::Range { .. })
                        && matches!(&base.kind, ExprKind::Array(es) if es.is_empty()) =>
                {
                    Some(*op == UnaryOp::AddrOfMut)
                }
                _ => None,
            },
            _ => None,
        };
        let empty_arr_ref_mut: Option<bool> = match &arg.kind {
            ExprKind::Unary {
                op: op @ (UnaryOp::AddrOf | UnaryOp::AddrOfMut),
                expr,
            } if pte_ref_mut.is_none()
                && matches!(&expr.kind, ExprKind::Array(es) if es.is_empty()) =>
            {
                Some(*op == UnaryOp::AddrOfMut)
            }
            _ => None,
        };
        let is_empty_arr = match &arg.kind {
            ExprKind::Array(es) => es.is_empty() && pte_ref_mut.is_none(),
            ExprKind::Unary {
                op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                expr,
            } if pte_ref_mut.is_some() => {
                matches!(&expr.kind, ExprKind::Array(es) if es.is_empty())
            }
            _ => false,
        } || empty_slice_ref_mut.is_some()
            || empty_arr_ref_mut.is_some();
        let is_vec_new_expr = |e: &Expr| -> bool {
            match &e.kind {
                ExprKind::Call { callee, args } if args.len() <= 1 => match &callee.kind {
                    ExprKind::Path { segs, args: __pa } => {
                        let ty_args = __pa.ty_args();
                        ty_args.is_empty()
                            && segs.len() >= 2
                            && segs[segs.len() - 2] == "Vec"
                            && ((args.is_empty() && segs.last().map(String::as_str) == Some("new"))
                                || (args.len() == 1
                                    && segs.last().map(String::as_str) == Some("with_capacity")))
                    }
                    _ => false,
                },
                ExprKind::Block { block, .. }
                    if block
                        .tail
                        .as_deref()
                        .is_some_and(|t| super::super::ast_util::is_var_path(t, "$vec_buf")) =>
                {
                    let stmt_has_untyped_vec_val = |st: &Stmt| {
                        matches!(
                            &st.kind,
                            StmtKind::Let(__ls) if matches!(__ls.as_ref(), LetStmt {
                                pat: Pat { kind: PatKind::Ident { name, .. }, .. },
                                init: Some(iv),
                                ..
                            } if name == "$vec_val"
                                && (super::super::ast_util::is_untyped_int_expr(iv)
                                    || super::super::ast_util::is_untyped_float_expr(iv))))
                    };
                    block.stmts.iter().any(|st| {
                        stmt_has_untyped_vec_val(st)
                            || matches!(
                                &st.kind,
                                StmtKind::Expr {
                                    expr: Expr {
                                        kind: ExprKind::If { then_blk, .. },
                                        ..
                                    },
                                    ..
                                } if then_blk.stmts.iter().any(stmt_has_untyped_vec_val)
                            )
                    })
                }
                _ => false,
            }
        };
        let is_vec_new = pte_ref_mut.is_none() && is_vec_new_expr(arg);
        let cursor_gid_if_vec_new = if pte_ref_mut.is_none()
            && let ExprKind::Call { callee, args } = &arg.kind
            && args.len() == 1
            && is_vec_new_expr(&args[0])
            && let ExprKind::Path { segs, args: __pa } = &callee.kind
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
            && segs.len() >= 2
            && segs[segs.len() - 2] == "Cursor"
            && segs.last().map(String::as_str) == Some("new")
        {
            self.sema
                .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
        } else {
            None
        };
        for gp in generics {
            if let GenericParam::Type(__tp) = gp
                && let TypeGenericParam {
                    name,
                    trait_bounds,
                    trait_bound_args,
                    assoc_bounds,
                    ..
                } = __tp.as_ref()
                && name == pname
            {
                if (is_vec_new || cursor_gid_if_vec_new.is_some())
                    && trait_bounds.iter().any(|bp| {
                        matches!(
                            bp.last().map(String::as_str),
                            Some("Read" | "BufRead" | "Write" | "Seek")
                        )
                    })
                    && let Ok(vec_u8) = self.sema.instantiate_generic_type_mono(
                        vgid,
                        vec![MonoArg::Type(TY_U8)],
                        arg.span,
                    )
                {
                    if let Some(cgid) = cursor_gid_if_vec_new {
                        if let Ok(cur_ty) = self.sema.instantiate_generic_type_mono(
                            cgid,
                            vec![MonoArg::Type(vec_u8)],
                            arg.span,
                        ) {
                            return Some(cur_ty);
                        }
                    } else {
                        return Some(vec_u8);
                    }
                }
                if pte_ref_mut.is_none() {
                    let mut all_assoc: Vec<(&[String], &str, &TypeExpr)> = assoc_bounds
                        .iter()
                        .map(|(tp, an, rhs)| (tp.as_slice(), an.as_str(), rhs))
                        .collect();
                    for (lhs_te, tp, an, rhs) in where_assoc_bounds {
                        if let TypeExprKind::Path { segs: ls, args: la } = &lhs_te.kind
                            && ls.len() == 1
                            && la.is_empty()
                            && ls[0] == *pname
                        {
                            all_assoc.push((tp.as_slice(), an.as_str(), rhs));
                        }
                    }
                    for (tpath, aname, rhs_ty) in all_assoc {
                        if aname == "Item"
                            && (tpath.last().is_some_and(|s| {
                                matches!(
                                    s.as_str(),
                                    "IntoIterator"
                                        | "Iterator"
                                        | "DoubleEndedIterator"
                                        | "ExactSizeIterator"
                                        | "FusedIterator"
                                )
                            }) || self.sema.resolve_trait_path(tpath, tpl_mod).is_some_and(
                                |tid| {
                                    let ii = self.sema.core_trait_id("iter", "IntoIterator");
                                    let it = self.sema.core_trait_id("iter", "Iterator");
                                    self.sema.traits[tid.0 as usize]
                                        .decl
                                        .supertraits
                                        .iter()
                                        .any(|sp| {
                                            let st = self.sema.resolve_trait_path(
                                                sp,
                                                self.sema.traits[tid.0 as usize].mod_id,
                                            );
                                            st.is_some() && (st == ii || st == it)
                                        })
                                },
                            ))
                        {
                            let item_ty = self
                                .try_resolve_under(
                                    rhs_ty, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                                )
                                .or_else(|| {
                                    if self.infer_for_iter_elem_ty(arg, false).is_some() {
                                        return None;
                                    }
                                    let TypeExprKind::Path {
                                        segs: rsegs,
                                        args: rargs,
                                    } = &rhs_ty.kind
                                    else {
                                        return None;
                                    };
                                    if rsegs.len() != 1 || !rargs.is_empty() {
                                        return None;
                                    }
                                    let item_gp = &rsegs[0];
                                    for ogp in generics {
                                        if let GenericParam::Type(__tp) = ogp
                                            && let TypeGenericParam {
                                                name: oname,
                                                trait_bound_args: otba,
                                                ..
                                            } = __tp.as_ref()
                                            && oname == item_gp
                                        {
                                            for (btpath, btargs) in otba {
                                                if matches!(
                                                    btpath.last().map(String::as_str),
                                                    Some("Borrow" | "AsRef" | "Into")
                                                ) && let Some(GenericArg::Type(bte)) =
                                                    btargs.first()
                                                    && let Some(bt) = self.try_resolve_under(
                                                        bte, tpl_mod, tpl_self, base_subst,
                                                        inf_types, inf_consts,
                                                    )
                                                {
                                                    return Some(bt);
                                                }
                                            }
                                        }
                                    }
                                    None
                                });
                            if let Some(item_ty) = item_ty
                                && let Some(hint) = self.infer_iter_expr_hint(arg, item_ty)
                            {
                                return Some(hint);
                            }
                        } else if aname == "IntoIter"
                            && tpath.last().is_some_and(|s| s == "IntoIterator")
                            && let TypeExprKind::Path {
                                segs: rsegs,
                                args: rargs,
                            } = &rhs_ty.kind
                            && rsegs.len() == 1
                            && rargs.is_empty()
                        {
                            let iter_gp = &rsegs[0];
                            for ogp in generics {
                                if let GenericParam::Type(__tp) = ogp
                                    && let TypeGenericParam {
                                        name: oname,
                                        assoc_bounds: oab,
                                        ..
                                    } = __tp.as_ref()
                                    && oname == iter_gp
                                {
                                    for (otpath, oaname, oate) in oab {
                                        if oaname == "Item"
                                            && otpath.last().is_some_and(|s| {
                                                matches!(
                                                    s.as_str(),
                                                    "Iterator"
                                                        | "IntoIterator"
                                                        | "ExactSizeIterator"
                                                        | "DoubleEndedIterator"
                                                        | "FusedIterator"
                                                )
                                            })
                                        {
                                            let item_ty_opt = self
                                                .try_resolve_under(
                                                    oate, tpl_mod, tpl_self, base_subst, inf_types,
                                                    inf_consts,
                                                )
                                                .or_else(|| {
                                                    let TypeExprKind::Tuple(t_elems) = &oate.kind
                                                    else {
                                                        return None;
                                                    };
                                                    let ExprKind::Array(es) = &arg.kind else {
                                                        return None;
                                                    };
                                                    let Some(Expr {
                                                        kind: ExprKind::Tuple(ae_elems),
                                                        ..
                                                    }) = es.first()
                                                    else {
                                                        return None;
                                                    };
                                                    if t_elems.len() != ae_elems.len() {
                                                        return None;
                                                    }
                                                    let mut resolved =
                                                        Vec::with_capacity(t_elems.len());
                                                    for (ate, ae) in
                                                        t_elems.iter().zip(ae_elems.iter())
                                                    {
                                                        let et = self
                                                            .try_resolve_under(
                                                                ate, tpl_mod, tpl_self, base_subst,
                                                                inf_types, inf_consts,
                                                            )
                                                            .or_else(|| {
                                                                self.infer_untyped_int_from_trait_bound(
                                                                    ae,
                                                                    ate,
                                                                    generics,
                                                                    &[],
                                                                    tpl_mod,
                                                                    tpl_self,
                                                                    base_subst,
                                                                    inf_types,
                                                                    inf_consts,
                                                                )
                                                            })
                                                            .or_else(|| {
                                                                self.quick_infer_expr_ty(ae)
                                                            })?;
                                                        resolved.push(et);
                                                    }
                                                    Some(self.sema.types.intern_tuple(resolved))
                                                });
                                            if let Some(item_ty) = item_ty_opt
                                                && let Some(hint) =
                                                    self.infer_iter_expr_hint(arg, item_ty)
                                            {
                                                return Some(hint);
                                            }
                                        }
                                    }
                                }
                            }
                        } else if aname == "Item::Upcast"
                            && tpath.last().is_some_and(|s| s == "IntoIterator")
                            && let ExprKind::Array(es) = &arg.kind
                            && !es.is_empty()
                            && self.quick_infer_expr_ty(arg).is_none()
                            && let Some(interner_ty) = self.try_resolve_under(
                                rhs_ty, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                            )
                            && let Some(target_te) =
                                assoc_bounds.iter().find_map(|(tp2, an2, r2)| {
                                    (tp2 == tpath && an2 == "Item::Upcast::target").then_some(r2)
                                })
                            && let Some(target_ty) = self.try_resolve_under(
                                target_te, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                            )
                            && let Some(upcast_from_tid) =
                                self.sema.traits.iter().enumerate().find_map(|(i, tr)| {
                                    (tr.decl.name == "UpcastFrom").then_some(TraitId(i as u32))
                                })
                        {
                            // Match outer generic constructor (e.g. `Binder::dummy(PredicateKind::Ambiguous)`)
                            // against `impl UpcastFrom<I, FromTy> for TargetTy`.
                            let outer_gid_and_inner: Option<(
                                GenericTypeId,
                                Option<GenericTypeId>,
                            )> = match &es[0].kind {
                                ExprKind::Call {
                                    callee,
                                    args: cargs,
                                } => {
                                    if let ExprKind::Path { segs: csegs, .. } = &callee.kind
                                        && csegs.len() >= 2
                                        && let Some(og) = self
                                            .sema
                                            .resolve_generic_type_path(
                                                &csegs[..csegs.len() - 1],
                                                self.mod_id,
                                            )
                                            .map(|g| self.unwrap_generic_type_alias(g))
                                    {
                                        let inner_g = cargs.first().and_then(|ca| {
                                            let ExprKind::Path { segs: isegs, .. } = &ca.kind
                                            else {
                                                return None;
                                            };
                                            if isegs.len() >= 2 {
                                                self.sema
                                                    .resolve_generic_type_path(
                                                        &isegs[..isegs.len() - 1],
                                                        self.mod_id,
                                                    )
                                                    .map(|g| self.unwrap_generic_type_alias(g))
                                            } else {
                                                None
                                            }
                                        });
                                        Some((og, inner_g))
                                    } else {
                                        None
                                    }
                                }
                                ExprKind::Path { segs: csegs, .. } if csegs.len() >= 2 => self
                                    .sema
                                    .resolve_generic_type_path(
                                        &csegs[..csegs.len() - 1],
                                        self.mod_id,
                                    )
                                    .map(|g| (self.unwrap_generic_type_alias(g), None)),
                                _ => None,
                            };
                            if let Some((want_outer_gid, want_inner_gid)) = outer_gid_and_inner {
                                self.sema.sync_trait_impl_index();
                                let idxs = self
                                    .sema
                                    .trait_impls_by_trait
                                    .get(&upcast_from_tid)
                                    .cloned()
                                    .unwrap_or_default();
                                let mut matched_from: Option<TypeId> = None;
                                let mut ambig = false;
                                for ti_idx in idxs {
                                    let (imp_mod, imp_gens, imp_target, imp_targs) = {
                                        let imp = &self.sema.trait_impls[ti_idx];
                                        (
                                            imp.mod_id,
                                            imp.block.generics.clone(),
                                            imp.block.target.clone(),
                                            imp.block
                                                .trait_path
                                                .as_ref()
                                                .map_or_else(Vec::new, |(_, a)| a.clone()),
                                        )
                                    };
                                    if imp_targs.len() != 2 {
                                        continue;
                                    }
                                    let (GenericArg::Type(i_te), GenericArg::Type(from_te)) =
                                        (&imp_targs[0], &imp_targs[1])
                                    else {
                                        continue;
                                    };
                                    let mut ti_t = BTreeMap::new();
                                    let mut ti_c = BTreeMap::new();
                                    self.sema.unify_type_expr(
                                        &imp_target,
                                        target_ty,
                                        &imp_gens,
                                        &mut ti_t,
                                        &mut ti_c,
                                        imp_mod,
                                        None,
                                    );
                                    self.sema.unify_type_expr(
                                        i_te,
                                        interner_ty,
                                        &imp_gens,
                                        &mut ti_t,
                                        &mut ti_c,
                                        imp_mod,
                                        None,
                                    );
                                    let Some(res_target) = self.try_resolve_under(
                                        &imp_target,
                                        imp_mod,
                                        None,
                                        None,
                                        &ti_t,
                                        &ti_c,
                                    ) else {
                                        continue;
                                    };
                                    if res_target != target_ty {
                                        continue;
                                    }
                                    let Some(res_i) = self
                                        .try_resolve_under(i_te, imp_mod, None, None, &ti_t, &ti_c)
                                    else {
                                        continue;
                                    };
                                    if res_i != interner_ty {
                                        continue;
                                    }
                                    let Some(res_from) = self.try_resolve_under(
                                        from_te, imp_mod, None, None, &ti_t, &ti_c,
                                    ) else {
                                        continue;
                                    };
                                    let Some((fgid, fmargs)) =
                                        self.sema.mono_type_origin.get(&res_from)
                                    else {
                                        continue;
                                    };
                                    if *fgid != want_outer_gid {
                                        continue;
                                    }
                                    if let Some(wig) = want_inner_gid {
                                        let has_inner = fmargs.iter().any(|ma| {
                                            matches!(ma, MonoArg::Type(mt) if self
                                                .sema
                                                .mono_type_origin
                                                .get(mt)
                                                .is_some_and(|(mg, _)| *mg == wig))
                                        });
                                        if !has_inner {
                                            continue;
                                        }
                                    }
                                    if let Some(prev) = matched_from {
                                        if prev != res_from {
                                            ambig = true;
                                            break;
                                        }
                                    } else {
                                        matched_from = Some(res_from);
                                    }
                                }
                                if !ambig && let Some(from_ty) = matched_from {
                                    return Some(
                                        self.sema.types.intern_array(from_ty, es.len() as u64),
                                    );
                                }
                            }
                        }
                    }
                }
                for (tpath, targs) in trait_bound_args {
                    let tlast = tpath.last().map(String::as_str);
                    if tlast == Some("Upcast")
                        && targs.len() == 2
                        && let GenericArg::Type(i_te) = &targs[0]
                        && let Some(interner_ty) = self.try_resolve_under(
                            i_te, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                        )
                    {
                        let var_segs: Option<&[String]> = match &arg.kind {
                            ExprKind::Path { segs, args: __pa }
                                if segs.len() >= 2
                                    && __pa.parent_ty_args().is_empty()
                                    && __pa.ty_args().is_empty() =>
                            {
                                Some(segs)
                            }
                            ExprKind::Call { callee, .. } => match &callee.kind {
                                ExprKind::Path { segs, args: __pa }
                                    if segs.len() >= 2
                                        && __pa.parent_ty_args().is_empty()
                                        && __pa.ty_args().is_empty() =>
                                {
                                    Some(segs)
                                }
                                _ => None,
                            },
                            _ => None,
                        };
                        if let Some(vsegs) = var_segs
                            && let Some((egid, _)) = self
                                .sema
                                .resolve_generic_enum_variant_path(vsegs, self.mod_id)
                            && self.sema.generic_types[egid.0 as usize].generics.len() == 1
                            && matches!(
                                self.sema.generic_types[egid.0 as usize].generics[0],
                                GenericParam::Type(_)
                            )
                            && let Ok(ety) = self.sema.instantiate_generic_type_mono(
                                egid,
                                vec![MonoArg::Type(interner_ty)],
                                arg.span,
                            )
                        {
                            return Some(ety);
                        }
                    }
                    if tlast == Some("Into")
                        && targs.len() == 1
                        && let ExprKind::Range {
                            start: Some(lo),
                            end: Some(hi),
                            inclusive,
                        } = &arg.kind
                        && (is_untyped_int_expr(lo) || is_untyped_int_expr(hi))
                        && let GenericArg::Type(tgt_te) = &targs[0]
                        && let Some(target_ty) = self.try_resolve_under(
                            tgt_te, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                        )
                        && let Some(from_tid) = self.sema.core_trait_id("convert", "From")
                    {
                        let want_range_name = if *inclusive {
                            "RangeInclusive"
                        } else {
                            "Range"
                        };
                        self.sema.sync_trait_impl_index();
                        let idxs = self.sema.collect_trait_impl_candidates(from_tid, target_ty);
                        let mut uniq_range: Option<TypeId> = None;
                        let mut ambig = false;
                        for ti_idx in idxs {
                            let (imp_mod, imp_gens, imp_target, imp_targs) = {
                                let imp = &self.sema.trait_impls[ti_idx];
                                (
                                    imp.mod_id,
                                    imp.block.generics.clone(),
                                    imp.block.target.clone(),
                                    imp.block
                                        .trait_path
                                        .as_ref()
                                        .map_or_else(Vec::new, |(_, a)| a.clone()),
                                )
                            };
                            if !imp_gens.is_empty() || imp_targs.len() != 1 {
                                continue;
                            }
                            let GenericArg::Type(src_te) = &imp_targs[0] else {
                                continue;
                            };
                            let saved = core::mem::take(&mut self.sema.subst_stack);
                            let tgt_ok = self.sema.resolve_type(&imp_target, imp_mod, None).ok()
                                == Some(target_ty);
                            let src_ty_opt = if tgt_ok {
                                self.sema.resolve_type(src_te, imp_mod, None).ok()
                            } else {
                                None
                            };
                            self.sema.subst_stack = saved;
                            if let Some(src_ty) = src_ty_opt
                                && let Some((rgid, rmargs)) =
                                    self.sema.mono_type_origin.get(&src_ty)
                                && self.sema.generic_types[rgid.0 as usize].name == want_range_name
                                && let Some(&MonoArg::Type(et)) = rmargs.first()
                                && self.sema.types.is_int(et)
                            {
                                if let Some(prev) = uniq_range {
                                    if prev != src_ty {
                                        ambig = true;
                                        break;
                                    }
                                } else {
                                    uniq_range = Some(src_ty);
                                }
                            }
                        }
                        if !ambig && let Some(rty) = uniq_range {
                            return Some(rty);
                        }
                    }
                    if tlast == Some("Into")
                        && targs.len() == 1
                        && let ExprKind::Call {
                            callee: cowl_callee,
                            args: cowl_args,
                        } = &arg.kind
                        && cowl_args.len() == 1
                        && let ExprKind::Path {
                            segs: csegs,
                            args: __pa,
                        } = &cowl_callee.kind
                        && __pa.parent_ty_args().is_empty()
                        && __pa.ty_args().is_empty()
                        && csegs.len() >= 2
                        && csegs[csegs.len() - 2] == "Cow"
                        && matches!(csegs.last().map(String::as_str), Some("Borrowed" | "Owned"))
                        && let GenericArg::Type(tgt_te) = &targs[0]
                        && let Some(target_ty) = self.try_resolve_under(
                            tgt_te, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                        )
                        && self
                            .sema
                            .mono_type_origin
                            .get(&target_ty)
                            .is_some_and(|(cgid, _)| {
                                self.sema.generic_types[cgid.0 as usize].name == "Cow"
                            })
                    {
                        return Some(target_ty);
                    }
                    if pte_ref_mut.is_none()
                        && !targs.is_empty()
                        && (super::super::ast_util::is_untyped_float_expr(arg)
                            || is_untyped_int_expr(arg))
                        && let Some(btid) = self.sema.resolve_trait_path(tpath, tpl_mod)
                    {
                        let mut resolved_bt: Vec<TypeId> = Vec::with_capacity(targs.len());
                        let mut all_bt_ok = true;
                        for ga in targs {
                            if let GenericArg::Type(ate) = ga
                                && let Some(at) = self.try_resolve_under(
                                    ate, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                                )
                            {
                                resolved_bt.push(at);
                            } else {
                                all_bt_ok = false;
                                break;
                            }
                        }
                        if all_bt_ok && !resolved_bt.is_empty() {
                            let cands: &[TypeId] =
                                if super::super::ast_util::is_untyped_float_expr(arg) {
                                    &[TY_F32, TY_F64]
                                } else {
                                    &[
                                        TY_U8, TY_U16, TY_U32, TY_U64, TY_U128, TY_USIZE, TY_I8,
                                        TY_I16, TY_I32, TY_I64, TY_I128, TY_ISIZE,
                                    ]
                                };
                            let mut uniq_num: Option<TypeId> = None;
                            let mut multi_num = false;
                            for &ct in cands {
                                if self
                                    .sema
                                    .type_implements_trait_with_args(ct, btid, &resolved_bt)
                                {
                                    if uniq_num.is_some() {
                                        multi_num = true;
                                        break;
                                    }
                                    uniq_num = Some(ct);
                                }
                            }
                            if !multi_num && let Some(ct) = uniq_num {
                                return Some(ct);
                            }
                        }
                    }
                }
                if !is_vec_new && !is_empty_arr && untyped_int_arr_len.is_none() {
                    continue;
                }
                for (tpath, targs) in trait_bound_args {
                    let tlast = tpath.last().map(String::as_str);
                    if matches!(tlast, Some("Into" | "AsRef"))
                        && let Some(GenericArg::Type(target_te)) = targs.first()
                        && let Some(target_ty) = self.try_resolve_under(
                            target_te, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                        )
                    {
                        if let Some(alen) = untyped_int_arr_len {
                            if let TypeKind::Slice(elem_ty) = self.sema.types.get(target_ty).clone()
                                && self.sema.types.is_int(elem_ty)
                            {
                                let arr = self.sema.types.intern_array(elem_ty, alen);
                                return Some(match pte_ref_mut {
                                    Some(rm) => self.sema.types.intern_ref(rm, arr),
                                    None => arr,
                                });
                            }
                            continue;
                        }
                        if is_empty_arr {
                            if let TypeKind::Slice(elem_ty) = self.sema.types.get(target_ty).clone()
                            {
                                if let Some(rm) = empty_slice_ref_mut {
                                    let sl = self.sema.types.intern_slice(elem_ty);
                                    return Some(self.sema.types.intern_ref(rm, sl));
                                }
                                let arr = self.sema.types.intern_array(elem_ty, 0);
                                return Some(match pte_ref_mut.or(empty_arr_ref_mut) {
                                    Some(rm) => self.sema.types.intern_ref(rm, arr),
                                    None => arr,
                                });
                            }
                            continue;
                        }
                        if self.sema.vec_elem_ty(target_ty).is_some() {
                            return Some(target_ty);
                        }
                        let elem_opt = match self.sema.types.get(target_ty).clone() {
                            TypeKind::Slice(e) => Some(e),
                            _ => self
                                .sema
                                .box_inner_ty(target_ty)
                                .and_then(|bi| match self.sema.types.get(bi) {
                                    TypeKind::Slice(e) => Some(*e),
                                    _ => None,
                                })
                                .or_else(|| {
                                    let (cgid, margs) =
                                        self.sema.mono_type_origin.get(&target_ty)?;
                                    if self.sema.generic_types[cgid.0 as usize].name == "Cow"
                                        && let Some(&MonoArg::Type(inner_t)) = margs.first()
                                        && let TypeKind::Slice(e) = *self.sema.types.get(inner_t)
                                    {
                                        Some(e)
                                    } else {
                                        None
                                    }
                                }),
                        };
                        if let Some(elem_ty) = elem_opt
                            && let Ok(vt) = self.sema.instantiate_generic_type_mono(
                                vgid,
                                vec![MonoArg::Type(elem_ty)],
                                arg.span,
                            )
                        {
                            return Some(vt);
                        }
                    }
                }
            }
        }
        None
    }
}
