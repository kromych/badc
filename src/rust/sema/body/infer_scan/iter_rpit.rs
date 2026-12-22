//! Iterator element, RPIT iterator item, and generic-struct let-binding type inference.

use super::*;

impl<'a> BodyChecker<'a> {
    pub(in super::super) fn infer_for_iter_elem_ty(
        &mut self,
        iter: &Expr,
        default_nums: bool,
    ) -> Option<TypeId> {
        if let ExprKind::Try(inner) = &iter.kind
            && let Some(ity) = self.quick_infer_expr_ty_ex(inner, default_nums)
            && let TypeKind::Enum(et) = self.sema.types.get(ity).clone()
            && let Some(v) = et
                .variants
                .iter()
                .find(|v| matches!(v.name.as_str(), "Some" | "Ok") && v.fields.len() == 1)
        {
            let payload = v.fields[0].ty;
            let inner_p = self.sema.types.deref_inner(payload).unwrap_or(payload);
            let elem =
                self.sema
                    .vec_elem_ty(inner_p)
                    .or_else(|| match self.sema.types.get(inner_p) {
                        TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                        _ => None,
                    });
            if let Some(e) = elem {
                return Some(if self.sema.types.deref_inner(payload).is_some() {
                    self.sema.types.intern_ref(false, e)
                } else {
                    e
                });
            }
            let unboxed = self
                .sema
                .box_inner_ty(inner_p)
                .or_else(|| self.sema.types.deref_inner(inner_p))
                .unwrap_or(inner_p);
            if let TypeKind::DynTrait(dt) = self.sema.types.get(unboxed).clone()
                && let Some(&(_, item_ty)) = dt.assoc_bindings.iter().find(|(k, _)| k == "Item")
            {
                return Some(item_ty);
            }
            if let Some(iter_tid) = self.sema.core_trait_id("iter", "Iterator")
                && let Some(item_ty) = self
                    .sema
                    .resolve_assoc_type(payload, Some(iter_tid), "Item")
            {
                return Some(item_ty);
            }
        }
        if let ExprKind::Call { callee, args } = &iter.kind
            && args.len() == 2
            && let ExprKind::Path { segs, .. } = &callee.kind
            && segs.last().map(String::as_str) == Some("zip")
            && let Some(e0) = self.infer_for_iter_elem_ty(&args[0], default_nums)
            && let Some(e1) = self.infer_for_iter_elem_ty(&args[1], default_nums)
        {
            return Some(self.sema.types.intern_tuple(vec![e0, e1]));
        }
        if let ExprKind::Call { callee, args } = &iter.kind
            && args.len() == 2
            && let ExprKind::Path { segs, .. } = &callee.kind
            && segs.last().map(String::as_str) == Some("elaborate")
            && let Some(e1) = self.infer_for_iter_elem_ty(&args[1], default_nums)
        {
            return Some(e1);
        }
        if let ExprKind::Call { callee, .. } = &iter.kind
            && let ExprKind::Path { segs, .. } = &callee.kind
            && let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id)
        {
            let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
            if let Some(TypeExpr {
                kind: TypeExprKind::ImplTrait(__it),
                ..
            }) = &tpl.decl.ret
                && let ImplTraitTypeExpr { assoc_bounds, .. } = __it.as_ref()
                && let Some((_, _, item_te)) =
                    assoc_bounds.iter().find(|(_, aname, _)| aname == "Item")
                && let Ok(item_ty) = self.sema.resolve_type(item_te, tpl.mod_id, None)
            {
                return Some(item_ty);
            }
        }
        if let ExprKind::Range { start, end, .. } = &iter.kind {
            return start
                .as_deref()
                .and_then(|e| self.quick_infer_expr_ty_ex(e, false))
                .or_else(|| {
                    end.as_deref()
                        .and_then(|e| self.quick_infer_expr_ty_ex(e, false))
                })
                .or_else(|| {
                    if default_nums {
                        start
                            .as_deref()
                            .and_then(|e| self.quick_infer_expr_ty_ex(e, true))
                            .or_else(|| {
                                end.as_deref()
                                    .and_then(|e| self.quick_infer_expr_ty_ex(e, true))
                            })
                    } else {
                        None
                    }
                });
        }
        if let ExprKind::MethodCall(__mc) = &iter.kind
            && let MethodCallExpr {
                receiver,
                method,
                args,
                ..
            } = __mc.as_ref()
            && args.is_empty()
            && matches!(method.as_str(), "iter_enumerated" | "iter_enumerated_mut")
            && let Some(rty) = self.quick_infer_expr_ty_ex(receiver, default_nums)
        {
            let mut cur = rty;
            while let Some(inner) = self.sema.types.deref_inner(cur) {
                cur = inner;
            }
            if let Some((gid, margs)) = self.sema.mono_type_origin.get(&cur).cloned()
                && matches!(
                    self.sema.generic_types[gid.0 as usize].name.as_str(),
                    "IndexVec" | "IndexSlice"
                )
                && margs.len() >= 2
                && let (&MonoArg::Type(it), &MonoArg::Type(et)) = (&margs[0], &margs[1])
            {
                let er = self
                    .sema
                    .types
                    .intern_ref(method == "iter_enumerated_mut", et);
                return Some(self.sema.types.intern_tuple(vec![it, er]));
            }
        }
        if let ExprKind::MethodCall(__mc) = &iter.kind
            && let MethodCallExpr {
                receiver,
                method,
                args,
                ..
            } = __mc.as_ref()
        {
            if let Some(rty_raw) = self.quick_infer_expr_ty_ex(receiver, default_nums) {
                let rty = self.sema.types.deref_inner(rty_raw).unwrap_or(rty_raw);
                if let Some((_, imp_subst, fdecl, _, fn_mod, _)) = self
                    .sema
                    .find_generic_impl_method(rty, method)
                    .or_else(|| self.sema.find_trait_impl_method(rty, method, None))
                    && let Some(TypeExpr {
                        kind: TypeExprKind::ImplTrait(__it),
                        ..
                    }) = &fdecl.ret
                    && let ImplTraitTypeExpr { assoc_bounds, .. } = __it.as_ref()
                    && let Some((_, _, item_te)) = assoc_bounds.iter().find(|(tp, an, _)| {
                        an == "Item"
                            && matches!(
                                tp.last().map(String::as_str),
                                Some("Iterator" | "IntoIterator")
                            )
                    })
                    && let Some(item_ty) = self.try_resolve_under(
                        item_te,
                        fn_mod,
                        Some(rty),
                        Some(&imp_subst),
                        &BTreeMap::new(),
                        &BTreeMap::new(),
                    )
                {
                    return Some(item_ty);
                }
            }
            if matches!(
                method.as_str(),
                "iter_instantiated" | "iter_instantiated_copied"
            ) && args.len() == 2
            {
                // `EarlyBinder<I, Iter>::iter_instantiated(cx, args)` yields `Unnormalized<I, Iter::Item>`,
                // including when `receiver` is a method call returning `EarlyBinder<I, impl IntoIterator<Item = T>>`.
                let mut eb_info: Option<(GenericTypeId, TypeId, TypeId)> = None;
                if let Some(rty) = self.quick_infer_expr_ty_ex(receiver, default_nums)
                    && let Some((eb_gid, margs)) = self.sema.mono_type_origin.get(&rty).cloned()
                    && margs.len() == 2
                    && let (MonoArg::Type(i_ty), MonoArg::Type(iter_ty)) = (&margs[0], &margs[1])
                    && let Some(raw_item) = self
                        .sema
                        .traits
                        .iter()
                        .enumerate()
                        .find_map(|(ti, tr)| {
                            (tr.decl.name == "SliceLike").then_some(TraitId(ti as u32))
                        })
                        .and_then(|sl_tid| {
                            self.sema.resolve_assoc_type(*iter_ty, Some(sl_tid), "Item")
                        })
                        .or_else(|| {
                            let ii_tid = self.sema.core_trait_id("iter", "IntoIterator")?;
                            self.sema.resolve_assoc_type(*iter_ty, Some(ii_tid), "Item")
                        })
                {
                    let item_ty = if method == "iter_instantiated_copied" {
                        self.sema.types.deref_inner(raw_item).unwrap_or(raw_item)
                    } else {
                        raw_item
                    };
                    eb_info = Some((eb_gid, *i_ty, item_ty));
                } else if let ExprKind::MethodCall(__mc) = &receiver.kind
                    && let MethodCallExpr {
                        receiver: r2,
                        method: m2,
                        ..
                    } = __mc.as_ref()
                    && let Some(r2_ty_raw) = self.quick_infer_expr_ty_ex(r2, default_nums)
                {
                    let r2_ty = self.sema.types.deref_inner(r2_ty_raw).unwrap_or(r2_ty_raw);
                    if let Some((_, imp_subst, fdecl, _, fn_mod, _)) = self
                        .sema
                        .find_generic_impl_method(r2_ty, m2)
                        .or_else(|| self.sema.find_trait_impl_method(r2_ty, m2, None))
                        && let Some(TypeExpr {
                            kind:
                                TypeExprKind::Path {
                                    segs: rsegs,
                                    args: rargs,
                                },
                            ..
                        }) = &fdecl.ret
                        && let Some(raw_eb_gid) = self.sema.resolve_generic_type_path(rsegs, fn_mod)
                    {
                        let eb_gid = self.unwrap_generic_type_alias(raw_eb_gid);
                        let i_ty_opt = if rargs.len() == 2
                            && let GenericArg::Type(i_te) = &rargs[0]
                        {
                            self.try_resolve_under(
                                i_te,
                                fn_mod,
                                Some(r2_ty),
                                Some(&imp_subst),
                                &BTreeMap::new(),
                                &BTreeMap::new(),
                            )
                        } else if rargs.len() == 1 {
                            Some(r2_ty)
                        } else {
                            None
                        };
                        let iter_arg = rargs.last();
                        if let Some(i_ty) = i_ty_opt
                            && let Some(GenericArg::Type(TypeExpr {
                                kind: TypeExprKind::ImplTrait(__it),
                                ..
                            })) = iter_arg
                            && let ImplTraitTypeExpr { assoc_bounds, .. } = __it.as_ref()
                            && let Some((_, _, item_te)) =
                                assoc_bounds.iter().find(|(tp, an, _)| {
                                    an == "Item"
                                        && matches!(
                                            tp.last().map(String::as_str),
                                            Some("IntoIterator" | "Iterator")
                                        )
                                })
                            && let Some(raw_item) = self.try_resolve_under(
                                item_te,
                                fn_mod,
                                Some(r2_ty),
                                Some(&imp_subst),
                                &BTreeMap::new(),
                                &BTreeMap::new(),
                            )
                        {
                            let item_ty = if method == "iter_instantiated_copied" {
                                self.sema.types.deref_inner(raw_item).unwrap_or(raw_item)
                            } else {
                                raw_item
                            };
                            eb_info = Some((eb_gid, i_ty, item_ty));
                        }
                    }
                }
                if let Some((eb_gid, i_ty, item_ty)) = eb_info {
                    let eb_mod = self.sema.generic_types[eb_gid.0 as usize].mod_id;
                    let eb_root = self.sema.modules[eb_mod].crate_root;
                    if let Some(un_gid) = self
                        .sema
                        .resolve_generic_type_path(&[String::from("Unnormalized")], eb_mod)
                        .or_else(|| {
                            self.sema
                                .resolve_generic_type_path(&[String::from("Unnormalized")], eb_root)
                        })
                        .map(|g| self.unwrap_generic_type_alias(g))
                        && self.sema.generic_types[un_gid.0 as usize].generics.len() == 2
                        && let Ok(un_ty) = self.sema.instantiate_generic_type_mono(
                            un_gid,
                            vec![MonoArg::Type(i_ty), MonoArg::Type(item_ty)],
                            iter.span,
                        )
                    {
                        return Some(un_ty);
                    }
                    return Some(item_ty);
                }
            }
            if args.len() == 1
                && matches!(
                    method.as_str(),
                    "chunks"
                        | "chunks_exact"
                        | "rchunks"
                        | "rchunks_exact"
                        | "windows"
                        | "chunks_mut"
                        | "chunks_exact_mut"
                        | "rchunks_mut"
                        | "rchunks_exact_mut"
                )
                && let Some(rty) = self.quick_infer_expr_ty_ex(receiver, default_nums)
            {
                let mut inner = self.sema.types.deref_inner(rty).unwrap_or(rty);
                let mut elem = None;
                for _ in 0..4 {
                    elem =
                        self.sema
                            .vec_elem_ty(inner)
                            .or_else(|| match self.sema.types.get(inner) {
                                TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                                _ => None,
                            });
                    if elem.is_some() {
                        break;
                    }
                    if let Some(dtid) = self.sema.core_trait_id("ops", "Deref")
                        && let Some(target) =
                            self.sema.resolve_assoc_type(inner, Some(dtid), "Target")
                        && target != inner
                    {
                        inner = target;
                    } else {
                        break;
                    }
                }
                if let Some(el) = elem {
                    let sl = self.sema.types.intern_slice(el);
                    let is_mut = method.ends_with("_mut");
                    return Some(self.sema.types.intern_ref(is_mut, sl));
                }
            }
            if args.is_empty() {
                if method == "enumerate"
                    && let Some(inner_elem) = self.infer_for_iter_elem_ty(receiver, default_nums)
                {
                    return Some(self.sema.types.intern_tuple(vec![TY_USIZE, inner_elem]));
                }
                if matches!(method.as_str(), "rev" | "peekable" | "fuse" | "into_iter")
                    && let Some(inner_elem) = self.infer_for_iter_elem_ty(receiver, default_nums)
                {
                    return Some(inner_elem);
                }
                if method == "flatten"
                    && let Some(outer_elem) = self.infer_for_iter_elem_ty(receiver, default_nums)
                {
                    if let Some(ii_tid) = self.sema.core_trait_id("iter", "IntoIterator")
                        && let Some(it) =
                            self.sema
                                .resolve_assoc_type(outer_elem, Some(ii_tid), "Item")
                    {
                        return Some(it);
                    }
                    if let Some(it_tid) = self.sema.core_trait_id("iter", "Iterator")
                        && let Some(it) =
                            self.sema
                                .resolve_assoc_type(outer_elem, Some(it_tid), "Item")
                    {
                        return Some(it);
                    }
                }
            }
            if matches!(
                method.as_str(),
                "split"
                    | "rsplit"
                    | "split_terminator"
                    | "rsplit_terminator"
                    | "split_inclusive"
                    | "splitn"
                    | "rsplitn"
                    | "split_whitespace"
                    | "split_ascii_whitespace"
                    | "lines"
            ) && let Some(rty) = self.quick_infer_expr_ty(receiver)
            {
                let base = self.sema.types.deref_inner(rty).unwrap_or(rty);
                let is_str =
                    self.sema.types.is_str_ref(rty)
                        || base == TY_STR
                        || self.sema.core_string_ty() == Some(base)
                        || self.sema.core_trait_id("ops", "Deref").and_then(|dtid| {
                            self.sema.resolve_assoc_type(base, Some(dtid), "Target")
                        }) == Some(TY_STR);
                if is_str {
                    return Some(TY_STR_REF);
                }
            }
            if args.is_empty() {
                if matches!(method.as_str(), "iter" | "iter_mut")
                    && let Some(rty) = self.quick_infer_expr_ty_ex(receiver, default_nums)
                {
                    if method == "iter" {
                        // Trait-defined `iter(self)` on a receiver type (e.g. `SliceLike::iter` on
                        // `I::LocalDefIds = &[LocalDefId]` yielding `LocalDefId` rather than `&LocalDefId`).
                        let mut bound_tids: Vec<TraitId> = self
                            .assoc_ty_param_bounds
                            .get(&rty)
                            .cloned()
                            .unwrap_or_default();
                        let mut mcur = Some(self.mod_id);
                        while let Some(mid) = mcur {
                            for &tid in self.sema.modules[mid].traits.values() {
                                if !bound_tids.contains(&tid) {
                                    bound_tids.push(tid);
                                }
                            }
                            if !self.sema.modules[mid].is_transparent_scope {
                                break;
                            }
                            mcur = self.sema.modules[mid].parent;
                        }
                        for tid in bound_tids {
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
                            if has_by_val_iter
                                && self
                                    .sema
                                    .find_trait_impl_method(rty, "iter", Some(tid))
                                    .is_some()
                                && let Some(item_ty) =
                                    self.sema.resolve_assoc_type(rty, Some(tid), "Item")
                            {
                                return Some(item_ty);
                            }
                        }
                    }
                    let mut inner = self.sema.types.deref_inner(rty).unwrap_or(rty);
                    let mut elem = None;
                    for _ in 0..4 {
                        elem = self.sema.vec_elem_ty(inner).or_else(|| {
                            match self.sema.types.get(inner) {
                                TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                                _ => None,
                            }
                        });
                        if elem.is_some() {
                            break;
                        }
                        if let Some(dtid) = self.sema.core_trait_id("ops", "Deref")
                            && let Some(dt) =
                                self.sema.resolve_assoc_type(inner, Some(dtid), "Target")
                            && dt != inner
                        {
                            inner = dt;
                        } else {
                            break;
                        }
                    }
                    if let Some(e) = elem {
                        return Some(self.sema.types.intern_ref(method == "iter_mut", e));
                    }
                }
                if matches!(method.as_str(), "copied" | "cloned")
                    && let Some(inner_elem) = self.infer_for_iter_elem_ty(receiver, default_nums)
                {
                    return Some(
                        self.sema
                            .types
                            .deref_inner(inner_elem)
                            .unwrap_or(inner_elem),
                    );
                }
                if matches!(
                    method.as_str(),
                    "bytes" | "chars" | "char_indices" | "encode_utf16"
                ) && let Some(rty) = self.quick_infer_expr_ty_ex(receiver, default_nums)
                {
                    let inner = self.sema.types.deref_inner(rty).unwrap_or(rty);
                    if matches!(self.sema.types.get(inner), TypeKind::Str)
                        || self.sema.is_string_ty(inner)
                    {
                        return Some(match method.as_str() {
                            "bytes" => TY_U8,
                            "chars" => TY_CHAR,
                            "encode_utf16" => TY_U16,
                            _ => self.sema.types.intern_tuple(vec![TY_USIZE, TY_CHAR]),
                        });
                    }
                }
            } else if args.len() == 1 {
                if matches!(
                    method.as_str(),
                    "split"
                        | "rsplit"
                        | "split_inclusive"
                        | "split_terminator"
                        | "rsplit_terminator"
                ) && let Some(rty) = self.quick_infer_expr_ty_ex(receiver, default_nums)
                {
                    let mut inner = rty;
                    while let Some(d) = self.sema.types.deref_inner(inner) {
                        inner = d;
                    }
                    if matches!(self.sema.types.get(inner), TypeKind::Str)
                        || self.sema.is_string_ty(inner)
                    {
                        return Some(TY_STR_REF);
                    }
                }
                if method == "drain"
                    && let Some(rty) = self.quick_infer_expr_ty_ex(receiver, default_nums)
                {
                    let inner = self.sema.types.deref_inner(rty).unwrap_or(rty);
                    if let Some(e) = self.sema.vec_elem_ty(inner).or_else(|| {
                        self.sema
                            .mono_type_origin
                            .get(&inner)
                            .and_then(|(gid, ma)| {
                                if self.sema.generic_types[gid.0 as usize].name == "VecDeque"
                                    && let Some(&MonoArg::Type(e)) = ma.first()
                                {
                                    Some(e)
                                } else {
                                    None
                                }
                            })
                    }) {
                        return Some(e);
                    }
                }
                if method == "zip"
                    && let Some(lhs_elem) = self.infer_for_iter_elem_ty(receiver, default_nums)
                    && let Some(rhs_elem) = self.infer_for_iter_elem_ty(&args[0], default_nums)
                {
                    return Some(self.sema.types.intern_tuple(vec![lhs_elem, rhs_elem]));
                }
                if method == "chain"
                    && let Some(inner_elem) = self
                        .infer_for_iter_elem_ty(receiver, default_nums)
                        .or_else(|| self.infer_for_iter_elem_ty(&args[0], default_nums))
                {
                    return Some(inner_elem);
                }
                if matches!(
                    method.as_str(),
                    "filter"
                        | "take"
                        | "skip"
                        | "inspect"
                        | "take_while"
                        | "skip_while"
                        | "step_by"
                ) && let Some(inner_elem) = self.infer_for_iter_elem_ty(receiver, default_nums)
                {
                    return Some(inner_elem);
                }
                if method == "flat_map"
                    && let Some(inner_elem) = self.infer_for_iter_elem_ty(receiver, default_nums)
                    && let ExprKind::Closure {
                        params: cparams,
                        body: cbody,
                        ..
                    } = &args[0].kind
                    && cparams.len() == 1
                {
                    let mark = self.hint_env.len();
                    self.push_pat_hint_bindings(&cparams[0].pat, inner_elem, "");
                    let mapped = self.quick_infer_expr_ty_ex(cbody, default_nums);
                    self.hint_env.truncate(mark);
                    if let Some(mt) = mapped {
                        if let Some(ve) = self.sema.vec_elem_ty(mt) {
                            return Some(ve);
                        }
                        if let Some(ii_tid) = self.sema.core_trait_id("iter", "IntoIterator")
                            && let Some(item_ty) =
                                self.sema.resolve_assoc_type(mt, Some(ii_tid), "Item")
                        {
                            return Some(item_ty);
                        }
                    }
                }
                if method == "map" && args.len() == 1 {
                    let inner_elem = self.infer_for_iter_elem_ty(receiver, default_nums);
                    if let ExprKind::Closure {
                        params: cparams,
                        body: cbody,
                        ..
                    } = &args[0].kind
                        && cparams.len() == 1
                    {
                        let mark = self.hint_env.len();
                        if let Some(ie) = inner_elem {
                            self.push_pat_hint_bindings(&cparams[0].pat, ie, "");
                        } else {
                            self.push_pat_shadow_none(&cparams[0].pat, "");
                        }
                        let mapped = self.quick_infer_expr_ty_ex(cbody, default_nums);
                        self.hint_env.truncate(mark);
                        if let Some(mt) = mapped {
                            return Some(mt);
                        }
                    } else if let Some(inner_elem) = inner_elem
                        && let ExprKind::Path { segs, args: __pa } = &args[0].kind
                        && __pa.parent_ty_args().is_empty()
                        && __pa.ty_args().is_empty()
                    {
                        if segs.last().map(String::as_str) == Some("Some")
                            && let Some(ogid) = self.sema.core_option_gid()
                            && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                                ogid,
                                vec![MonoArg::Type(inner_elem)],
                                iter.span,
                            )
                        {
                            return Some(ot);
                        }
                        if let Some(st_ty) = self
                            .sema
                            .resolve_type_path(segs, self.mod_id, self.self_ty)
                            .filter(|&st_ty| {
                                matches!(self.sema.types.get(st_ty), TypeKind::Struct(st) if st.is_tuple && st.fields.len() == 1)
                            })
                        {
                            return Some(st_ty);
                        }
                        if let Some((ety, _)) =
                            self.sema
                                .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                        {
                            return Some(ety);
                        }
                        if segs.len() == 1
                            && let Some(cty) = self.quick_infer_expr_ty(&args[0])
                        {
                            let mut cinner = cty;
                            for _ in 0..4 {
                                if let Some(d) = self
                                    .sema
                                    .types
                                    .deref_inner(cinner)
                                    .or_else(|| self.sema.box_inner_ty(cinner))
                                    .or_else(|| self.sema.rc_inner_ty(cinner))
                                {
                                    cinner = d;
                                } else {
                                    break;
                                }
                            }
                            let fn_ret = match self.sema.types.get(cinner) {
                                TypeKind::FnPtr(fp) => Some(fp.ret),
                                TypeKind::DynTrait(dt) => dt.fn_sig.as_ref().map(|(_, r)| *r),
                                _ => self.sema.closures.get(&cinner).map(|c| c.ret),
                            };
                            if let Some(rt) = fn_ret {
                                return Some(rt);
                            }
                        }
                        if let Some(fid) =
                            self.sema.resolve_fn_path(segs, self.mod_id, self.self_ty)
                        {
                            return Some(self.sema.fn_sigs[fid.0 as usize].ret);
                        }
                        if segs.len() >= 2
                            && let Some(pty) = self.sema.resolve_type_path(
                                &segs[..segs.len() - 1],
                                self.mod_id,
                                self.self_ty,
                            )
                        {
                            let fname = segs.last().unwrap().as_str();
                            if let Some(fid) = self.sema.get_inherent_method(pty, fname) {
                                return Some(self.sema.fn_sigs[fid.0 as usize].ret);
                            }
                            if let Some((_, imp_subst, fdecl, _, imp_mod, _)) =
                                self.sema.find_generic_impl_method(pty, fname)
                                && let Some(ret_te) = &fdecl.ret
                                && let Some(rt) = self.try_resolve_under(
                                    ret_te,
                                    imp_mod,
                                    Some(pty),
                                    Some(&imp_subst),
                                    &BTreeMap::new(),
                                    &BTreeMap::new(),
                                )
                            {
                                return Some(rt);
                            }
                            if let Some((_, imp_subst, fdecl, _, fn_mod, _)) =
                                self.sema.find_trait_impl_method(pty, fname, None)
                                && let Some(ret_te) = &fdecl.ret
                                && let Some(rt) = self.try_resolve_under(
                                    ret_te,
                                    fn_mod,
                                    Some(pty),
                                    Some(&imp_subst),
                                    &BTreeMap::new(),
                                    &BTreeMap::new(),
                                )
                            {
                                return Some(rt);
                            }
                        } else if segs.len() >= 2
                            && let Some(gid) = self
                                .sema
                                .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                        {
                            let target_gid = self.unwrap_generic_type_alias(gid);
                            let mut cur = inner_elem;
                            let mut recv_ty = None;
                            for _ in 0..4 {
                                if self
                                    .sema
                                    .mono_type_origin
                                    .get(&cur)
                                    .is_some_and(|(og, _)| *og == target_gid)
                                {
                                    recv_ty = Some(cur);
                                    break;
                                }
                                if let Some(inner) = self.sema.types.deref_inner(cur) {
                                    cur = inner;
                                } else {
                                    break;
                                }
                            }
                            if let Some(pty) = recv_ty {
                                let fname = segs.last().unwrap().as_str();
                                if let Some(fid) = self.sema.get_inherent_method(pty, fname) {
                                    return Some(self.sema.fn_sigs[fid.0 as usize].ret);
                                }
                                if let Some((_, imp_subst, fdecl, _, imp_mod, _)) =
                                    self.sema.find_generic_impl_method(pty, fname)
                                    && let Some(ret_te) = &fdecl.ret
                                    && let Some(rt) = self.try_resolve_under(
                                        ret_te,
                                        imp_mod,
                                        Some(pty),
                                        Some(&imp_subst),
                                        &BTreeMap::new(),
                                        &BTreeMap::new(),
                                    )
                                {
                                    return Some(rt);
                                }
                                if let Some((_, imp_subst, fdecl, _, fn_mod, _)) =
                                    self.sema.find_trait_impl_method(pty, fname, None)
                                    && let Some(ret_te) = &fdecl.ret
                                    && let Some(rt) = self.try_resolve_under(
                                        ret_te,
                                        fn_mod,
                                        Some(pty),
                                        Some(&imp_subst),
                                        &BTreeMap::new(),
                                        &BTreeMap::new(),
                                    )
                                {
                                    return Some(rt);
                                }
                            }
                        }
                    }
                }
                if method == "filter_map"
                    && let Some(inner_elem) = self.infer_for_iter_elem_ty(receiver, default_nums)
                {
                    let opt_ty = if let ExprKind::Closure {
                        params: cparams,
                        body: cbody,
                        ..
                    } = &args[0].kind
                        && cparams.len() == 1
                    {
                        let mark = self.hint_env.len();
                        self.push_pat_hint_bindings(&cparams[0].pat, inner_elem, "");
                        let mapped = self.quick_infer_expr_ty_ex(cbody, default_nums);
                        self.hint_env.truncate(mark);
                        mapped
                    } else if let ExprKind::Path { segs, args: __pa } = &args[0].kind
                        && __pa.parent_ty_args().is_empty()
                        && __pa.ty_args().is_empty()
                    {
                        let local_ret = if segs.len() == 1
                            && let Some(cty) = self.quick_infer_expr_ty(&args[0])
                        {
                            let mut cinner = cty;
                            for _ in 0..4 {
                                if let Some(d) = self
                                    .sema
                                    .types
                                    .deref_inner(cinner)
                                    .or_else(|| self.sema.box_inner_ty(cinner))
                                    .or_else(|| self.sema.rc_inner_ty(cinner))
                                {
                                    cinner = d;
                                } else {
                                    break;
                                }
                            }
                            match self.sema.types.get(cinner) {
                                TypeKind::FnPtr(fp) => Some(fp.ret),
                                TypeKind::DynTrait(dt) => dt.fn_sig.as_ref().map(|(_, r)| *r),
                                _ => self.sema.closures.get(&cinner).map(|c| c.ret),
                            }
                        } else {
                            None
                        };
                        if local_ret.is_some() {
                            local_ret
                        } else if let Some(fid) =
                            self.sema.resolve_fn_path(segs, self.mod_id, self.self_ty)
                        {
                            Some(self.sema.fn_sigs[fid.0 as usize].ret)
                        } else if segs.len() >= 2
                            && let Some(gid) = self
                                .sema
                                .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                        {
                            let target_gid = self.unwrap_generic_type_alias(gid);
                            let mut cur = inner_elem;
                            let mut recv_ty = None;
                            for _ in 0..4 {
                                if self
                                    .sema
                                    .mono_type_origin
                                    .get(&cur)
                                    .is_some_and(|(og, _)| *og == target_gid)
                                {
                                    recv_ty = Some(cur);
                                    break;
                                }
                                if let Some(d) = self.sema.types.deref_inner(cur) {
                                    cur = d;
                                } else {
                                    break;
                                }
                            }
                            let mname = segs.last().unwrap();
                            recv_ty.and_then(|rt| {
                                if let Some(fid) = self.sema.get_inherent_method(rt, mname) {
                                    Some(self.sema.fn_sigs[fid.0 as usize].ret)
                                } else if let Some((_, imp_subst, fdecl, _, fn_mod, _)) =
                                    self.sema.find_generic_impl_method(rt, mname)
                                    && fdecl.generics.is_empty()
                                    && let Some(ret_te) = &fdecl.ret
                                {
                                    self.try_resolve_under(
                                        ret_te,
                                        fn_mod,
                                        Some(rt),
                                        Some(&imp_subst),
                                        &BTreeMap::new(),
                                        &BTreeMap::new(),
                                    )
                                } else {
                                    None
                                }
                            })
                        } else {
                            None
                        }
                    } else {
                        None
                    };
                    if let Some(ot) = opt_ty
                        && let TypeKind::Enum(et) = self.sema.types.get(ot).clone()
                        && let Some(sv) = et
                            .variants
                            .iter()
                            .find(|v| v.name == "Some" && v.fields.len() == 1)
                    {
                        return Some(sv.fields[0].ty);
                    }
                }
            }
            // Generic impl method returning `impl Iterator<Item = T>` (e.g. `ChildGraph<T>::iter`).
            if let Some(rty_raw) = self.quick_infer_expr_ty_ex(receiver, default_nums) {
                let mut cur = rty_raw;
                loop {
                    if let Some((impl_idx, imp_subst, fdecl, fattrs, imp_mod, imp_file)) =
                        self.sema.find_generic_impl_method(cur, method)
                        && fdecl.generics.is_empty()
                        && fdecl
                            .ret
                            .as_ref()
                            .is_some_and(crate::rust::sema::type_expr_has_impl_trait)
                    {
                        let impl_gens = self.sema.generic_impls[impl_idx].block.generics.clone();
                        let mut mono_args = Vec::with_capacity(impl_gens.len());
                        for gp in &impl_gens {
                            match gp {
                                GenericParam::Type(__tp) => {
                                    let TypeGenericParam { name, .. } = __tp.as_ref();
                                    if let Some(&tid) = imp_subst.types.get(name) {
                                        mono_args.push(MonoArg::Type(tid));
                                    }
                                }
                                GenericParam::Const(__cp) => {
                                    let ConstGenericParam { name, .. } = __cp.as_ref();
                                    if let Some(&(val, _)) = imp_subst.consts.get(name) {
                                        mono_args.push(MonoArg::Const(val));
                                    }
                                }
                            }
                        }
                        if let Ok(fid) = self.sema.instantiate_mono_fn(
                            MonoFnKey::ImplMethod {
                                impl_idx,
                                method_name: method.clone(),
                            },
                            mono_args,
                            imp_mod,
                            imp_file,
                            Some(cur),
                            &fdecl,
                            &fattrs,
                            imp_subst,
                            iter.span,
                        ) {
                            if let Err(e) = self.sema.ensure_rpit_fn_checked(fid) {
                                self.sema.errors.push(e);
                            }
                            let rpit_ret = self.sema.fn_sigs[fid.0 as usize].ret;
                            if let Some(ii_tid) = self.sema.core_trait_id("iter", "IntoIterator")
                                && let Some(item_ty) =
                                    self.sema.resolve_assoc_type(rpit_ret, Some(ii_tid), "Item")
                            {
                                return Some(item_ty);
                            }
                        }
                    }
                    if let TypeKind::Ref { inner, .. } = self.sema.types.get(cur)
                        && !self.sema.types.is_unsized(*inner)
                    {
                        cur = *inner;
                        continue;
                    }
                    break;
                }
            }
        }
        let ity = self.quick_infer_expr_ty_ex(iter, default_nums)?;
        self.sema.vec_elem_ty(ity).or_else(|| {
            let is_ref = matches!(self.sema.types.get(ity), TypeKind::Ref { .. });
            let inner = self.sema.types.deref_inner(ity).unwrap_or(ity);
            let inner = self.sema.box_inner_ty(inner).unwrap_or(inner);
            match self.sema.types.get(inner) {
                TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => {
                    if is_ref {
                        Some(self.sema.types.intern_ref(false, *e))
                    } else {
                        Some(*e)
                    }
                }
                _ => {
                    if is_ref {
                        self.sema
                            .core_trait_id("iter", "IntoIterator")
                            .and_then(|tid| self.sema.resolve_assoc_type(ity, Some(tid), "Item"))
                            .or_else(|| {
                                self.sema.core_trait_id("iter", "Iterator").and_then(|tid| {
                                    self.sema.resolve_assoc_type(ity, Some(tid), "Item")
                                })
                            })
                    } else {
                        self.sema
                            .core_trait_id("iter", "Iterator")
                            .and_then(|tid| self.sema.resolve_assoc_type(ity, Some(tid), "Item"))
                            .or_else(|| {
                                self.sema
                                    .core_trait_id("iter", "IntoIterator")
                                    .and_then(|tid| {
                                        self.sema.resolve_assoc_type(ity, Some(tid), "Item")
                                    })
                            })
                    }
                }
            }
        })
    }

    /// Infer a variable's type when it is passed into a generic struct literal
    /// (`let mut m = Machine { active: &mut active, .. }`) and a subsequent method call
    /// on `m` constrains the struct's generic parameters via argument types / associated
    /// type bounds (`fn push_root<M: Monitor<Data = D>>(&mut self, monitor: &mut M, ..)`).
    pub(super) fn infer_var_from_generic_struct_let(
        &mut self,
        var: &str,
        holder: &str,
        mgid: GenericTypeId,
        fields: &[(String, Expr)],
        rem_stmts: &[Stmt],
        tail: Option<&Expr>,
    ) -> Option<TypeId> {
        let mgid = self.unwrap_generic_type_alias(mgid);
        let (tpl_mod, tpl_generics, sfields) = {
            let tpl = &self.sema.generic_types[mgid.0 as usize];
            let fs = match &tpl.kind {
                GenericTypeKind::Struct(sd) => match &sd.kind {
                    StructKind::Named(fs) => fs.clone(),
                    _ => return None,
                },
                _ => return None,
            };
            (tpl.mod_id, tpl.generics.clone(), fs)
        };
        let (target_fval, target_fte) = fields.iter().find_map(|(fname, fval)| {
            if !expr_mentions_ident(fval, var) {
                return None;
            }
            let sf = sfields.iter().find(|sf| sf.name == *fname)?;
            Some((fval, sf.ty.clone()))
        })?;
        // Collect method calls `holder.method(args...)` in `rem_stmts` / `tail`.
        fn collect_holder_calls<'b>(
            holder: &str,
            e: &'b Expr,
            out: &mut Vec<(&'b str, &'b [Expr])>,
        ) {
            match &e.kind {
                ExprKind::MethodCall(__mc) => {
                    let MethodCallExpr {
                        receiver,
                        method,
                        args,
                        ..
                    } = __mc.as_ref();
                    if is_var_path(receiver, holder) {
                        out.push((method.as_str(), args.as_slice()));
                    }
                    collect_holder_calls(holder, receiver, out);
                    for a in args {
                        collect_holder_calls(holder, a, out);
                    }
                }
                ExprKind::Try(inner)
                | ExprKind::Unary { expr: inner, .. }
                | ExprKind::Cast { expr: inner, .. }
                | ExprKind::Field { base: inner, .. } => collect_holder_calls(holder, inner, out),
                ExprKind::Match { scrutinee, arms } => {
                    collect_holder_calls(holder, scrutinee, out);
                    for a in arms {
                        collect_holder_calls(holder, &a.body, out);
                    }
                }
                ExprKind::Block { block, .. } | ExprKind::Loop { body: block, .. } => {
                    for st in &block.stmts {
                        match &st.kind {
                            StmtKind::Expr { expr, .. } => collect_holder_calls(holder, expr, out),
                            StmtKind::Let(__ls)
                                if let LetStmt { init: Some(ie), .. } = __ls.as_ref() =>
                            {
                                collect_holder_calls(holder, ie, out)
                            }
                            _ => {}
                        }
                    }
                    if let Some(t) = block.tail.as_deref() {
                        collect_holder_calls(holder, t, out);
                    }
                }
                ExprKind::TryBlock(__tb) => {
                    let TryBlockExpr { body: block, .. } = __tb.as_ref();
                    for st in &block.stmts {
                        match &st.kind {
                            StmtKind::Expr { expr, .. } => collect_holder_calls(holder, expr, out),
                            StmtKind::Let(__ls)
                                if let LetStmt { init: Some(ie), .. } = __ls.as_ref() =>
                            {
                                collect_holder_calls(holder, ie, out)
                            }
                            _ => {}
                        }
                    }
                    if let Some(t) = block.tail.as_deref() {
                        collect_holder_calls(holder, t, out);
                    }
                }
                ExprKind::If {
                    cond,
                    then_blk,
                    else_expr,
                } => {
                    collect_holder_calls(holder, cond, out);
                    for st in &then_blk.stmts {
                        if let StmtKind::Expr { expr, .. } = &st.kind {
                            collect_holder_calls(holder, expr, out);
                        }
                    }
                    if let Some(t) = then_blk.tail.as_deref() {
                        collect_holder_calls(holder, t, out);
                    }
                    if let Some(ee) = else_expr {
                        collect_holder_calls(holder, ee, out);
                    }
                }
                _ => {}
            }
        }
        let mut calls = Vec::new();
        for st in rem_stmts {
            match &st.kind {
                StmtKind::Expr { expr, .. } => collect_holder_calls(holder, expr, &mut calls),
                StmtKind::Let(__ls) if let LetStmt { init: Some(ie), .. } = __ls.as_ref() => {
                    collect_holder_calls(holder, ie, &mut calls)
                }
                _ => {}
            }
        }
        if let Some(t) = tail {
            collect_holder_calls(holder, t, &mut calls);
        }
        if calls.is_empty() {
            return None;
        }
        // Unify struct generic params from sibling fields first (e.g. `host: &mut CtfeHost`).
        let mut inf_types: BTreeMap<String, TypeId> = BTreeMap::new();
        let mut inf_consts: BTreeMap<String, (i128, TypeId)> = BTreeMap::new();
        for (fname, fval) in fields {
            if expr_mentions_ident(fval, var) {
                continue;
            }
            if let Some(sf) = sfields.iter().find(|sf| sf.name == *fname)
                && let Some(aty) = self.quick_infer_expr_ty(fval)
            {
                self.sema.unify_type_expr(
                    &sf.ty,
                    aty,
                    &tpl_generics,
                    &mut inf_types,
                    &mut inf_consts,
                    tpl_mod,
                    None,
                );
            }
        }
        // Scan inherent generic impls for `mgid` matching any collected call.
        self.sema.sync_generic_impl_index();
        for (mname, margs) in calls {
            let cand_gis: Vec<(usize, usize)> = self
                .sema
                .generic_impl_by_gid_method
                .get(&(mgid, String::from(mname)))
                .cloned()
                .unwrap_or_default();
            for (idx, item_idx) in cand_gis {
                let imp_mod = self.sema.generic_impls[idx].mod_id;
                let imp_block = self.sema.generic_impls[idx].block.clone();
                let ItemKind::Fn(fdecl) = &imp_block.items[item_idx].kind else {
                    continue;
                };
                let fdecl = fdecl.clone();
                let typed_params: Vec<TypeExpr> = fdecl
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
                if typed_params.len() != margs.len() {
                    continue;
                }
                let mut all_gens = imp_block.generics.clone();
                all_gens.extend(fdecl.generics.iter().cloned());
                let mut m_types = inf_types.clone();
                let mut m_consts = inf_consts.clone();
                for (a, pte) in margs.iter().zip(typed_params.iter()) {
                    if let Some(aty) = self.quick_infer_expr_ty(a) {
                        self.sema.unify_type_expr(
                            pte,
                            aty,
                            &all_gens,
                            &mut m_types,
                            &mut m_consts,
                            imp_mod,
                            None,
                        );
                    }
                }
                // Propagate associated-type bounds such as `M: Monitor<Data = D>`.
                for gp in &all_gens {
                    if let GenericParam::Type(__tp) = gp
                        && let TypeGenericParam {
                            name: gname,
                            assoc_bounds,
                            ..
                        } = __tp.as_ref()
                        && let Some(&concrete_ty) = m_types.get(gname)
                    {
                        for (tpath, aname, rhs_te) in assoc_bounds {
                            let req_tid = self.sema.resolve_trait_path(tpath, imp_mod);
                            if let Some(assoc_ty) =
                                self.sema.resolve_assoc_type(concrete_ty, req_tid, aname)
                            {
                                self.sema.unify_type_expr(
                                    rhs_te,
                                    assoc_ty,
                                    &all_gens,
                                    &mut m_types,
                                    &mut m_consts,
                                    imp_mod,
                                    None,
                                );
                            }
                        }
                    }
                }
                // Map impl target args back to the struct's generic parameter names.
                let mut struct_types = inf_types.clone();
                if let TypeExprKind::Path { args: targs, .. } = &imp_block.target.kind {
                    for (gp, ta) in tpl_generics.iter().zip(targs.iter()) {
                        if let (GenericParam::Type(__tp), GenericArg::Type(te)) = (gp, ta)
                            && let TypeGenericParam { name: sg, .. } = __tp.as_ref()
                            && let Some(rt) =
                                self.try_resolve_under(te, imp_mod, None, None, &m_types, &m_consts)
                        {
                            struct_types.entry(sg.clone()).or_insert(rt);
                        }
                    }
                }
                if let Some(fty) = self.try_resolve_under(
                    &target_fte,
                    tpl_mod,
                    None,
                    None,
                    &struct_types,
                    &inf_consts,
                ) && let Some(t) = self.unwrap_var_use(target_fval, var, fty)
                {
                    return Some(t);
                }
            }
        }
        None
    }

    pub(in super::super) fn infer_rpit_iter_item_from_uses(
        &mut self,
        iter_name: &str,
        init: &Expr,
        rem_stmts: &[Stmt],
        tail: Option<&Expr>,
    ) -> Option<TypeId> {
        let mut cur = init;
        while let ExprKind::MethodCall(__mc) = &cur.kind
            && let MethodCallExpr {
                receiver,
                method,
                args,
                ..
            } = __mc.as_ref()
        {
            if matches!(method.as_str(), "peekable" | "fuse") && args.is_empty() {
                cur = receiver.as_ref();
            } else {
                break;
            }
        }
        let ExprKind::MethodCall(__mc) = &cur.kind else {
            return None;
        };
        let MethodCallExpr {
            receiver,
            method,
            ty_args,
            ..
        } = __mc.as_ref();
        if !ty_args.is_empty() {
            return None;
        }
        let raw_rty = self.quick_infer_expr_ty(receiver)?;
        let rty = self.sema.types.deref_inner(raw_rty).unwrap_or(raw_rty);
        let (_, imp_subst, fdecl, _, fn_mod, _) =
            self.sema.find_generic_impl_method(rty, method)?;
        if fdecl.generics.is_empty() {
            return None;
        }
        let Some(TypeExpr {
            kind: TypeExprKind::ImplTrait(__it),
            ..
        }) = &fdecl.ret
        else {
            return None;
        };
        let ImplTraitTypeExpr { assoc_bounds, .. } = __it.as_ref();
        let item_te = assoc_bounds.iter().find_map(|(tp, an, rhs)| {
            (tp.last().map(String::as_str) == Some("Iterator") && an == "Item").then_some(rhs)
        })?;
        // Walk field chain `[f1, f2, ...]` through generic struct templates starting at `item_te`.
        fn resolve_field_chain_te(
            this: &mut BodyChecker<'_>,
            root_te: &TypeExpr,
            root_mod: usize,
            fields: &[String],
        ) -> Option<(TypeExpr, usize)> {
            let mut cur_te = root_te.clone();
            let mut cur_mod = root_mod;
            for fname in fields {
                let TypeExprKind::Path { segs, args } = &cur_te.kind else {
                    return None;
                };
                let raw_gid = this.sema.resolve_generic_type_path(segs, cur_mod)?;
                let gid = this.unwrap_generic_type_alias(raw_gid);
                let tpl = this.sema.generic_types[gid.0 as usize].clone();
                let GenericTypeKind::Struct(sd) = &tpl.kind else {
                    return None;
                };
                let StructKind::Named(sfields) = &sd.kind else {
                    return None;
                };
                let fte = sfields.iter().find(|sf| &sf.name == fname)?.ty.clone();
                // Substitute `tpl.generics` -> `args` in `fte`.
                let mut map: BTreeMap<String, TypeExpr> = BTreeMap::new();
                for (gp, ga) in tpl.generics.iter().zip(args.iter()) {
                    if let (GenericParam::Type(__tp), GenericArg::Type(ate)) = (gp, ga)
                        && let TypeGenericParam { name, .. } = __tp.as_ref()
                    {
                        map.insert(name.clone(), ate.clone());
                    }
                }
                fn subst_te(te: &TypeExpr, map: &BTreeMap<String, TypeExpr>) -> TypeExpr {
                    match &te.kind {
                        TypeExprKind::Path { segs, args } if segs.len() == 1 && args.is_empty() => {
                            if let Some(rep) = map.get(&segs[0]) {
                                return rep.clone();
                            }
                            te.clone()
                        }
                        TypeExprKind::Path { segs, args } => {
                            let new_args = args
                                .iter()
                                .map(|ga| match ga {
                                    GenericArg::Type(t) => GenericArg::Type(subst_te(t, map)),
                                    other => other.clone(),
                                })
                                .collect();
                            TypeExpr {
                                kind: TypeExprKind::Path {
                                    segs: segs.clone(),
                                    args: new_args,
                                },
                                span: te.span,
                            }
                        }
                        TypeExprKind::Ref { mutable, inner } => TypeExpr {
                            kind: TypeExprKind::Ref {
                                mutable: *mutable,
                                inner: Box::new(subst_te(inner, map)),
                            },
                            span: te.span,
                        },
                        _ => te.clone(),
                    }
                }
                cur_te = subst_te(&fte, &map);
                cur_mod = tpl.mod_id;
            }
            Some((cur_te, cur_mod))
        }
        fn extract_field_chain(e: &Expr, var: &str) -> Option<Vec<String>> {
            let mut chain = Vec::new();
            let mut cur = e;
            loop {
                match &cur.kind {
                    ExprKind::Field {
                        base,
                        field: FieldName::Named(nm),
                    } => {
                        chain.push(nm.clone());
                        cur = base.as_ref();
                    }
                    ExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr,
                    } => {
                        cur = expr.as_ref();
                    }
                    _ => break,
                }
            }
            if is_var_path(cur, var) && !chain.is_empty() {
                chain.reverse();
                Some(chain)
            } else {
                None
            }
        }
        fn collect_field_ty_clues(
            this: &mut BodyChecker<'_>,
            var: &str,
            e: &Expr,
            out: &mut Vec<(Vec<String>, TypeId)>,
        ) {
            match &e.kind {
                ExprKind::Binary { lhs, rhs, .. } => {
                    if let Some(ch) = extract_field_chain(lhs, var)
                        && let Some(rt) = this.quick_infer_expr_ty(rhs)
                    {
                        out.push((ch, rt));
                    } else if let Some(ch) = extract_field_chain(rhs, var)
                        && let Some(lt) = this.quick_infer_expr_ty(lhs)
                    {
                        out.push((ch, lt));
                    }
                    collect_field_ty_clues(this, var, lhs, out);
                    collect_field_ty_clues(this, var, rhs, out);
                }
                ExprKind::If {
                    cond,
                    then_blk,
                    else_expr,
                } => {
                    collect_field_ty_clues(this, var, cond, out);
                    collect_field_ty_clues_blk(this, var, then_blk, out);
                    if let Some(ee) = else_expr {
                        collect_field_ty_clues(this, var, ee, out);
                    }
                }
                ExprKind::Block { block, .. } | ExprKind::Loop { body: block, .. } => {
                    collect_field_ty_clues_blk(this, var, block, out);
                }
                ExprKind::While(__wh) => {
                    let WhileExpr { body: block, .. } = __wh.as_ref();
                    collect_field_ty_clues_blk(this, var, block, out);
                }
                ExprKind::Return { value: Some(v) }
                | ExprKind::Unary { expr: v, .. }
                | ExprKind::Try(v) => {
                    collect_field_ty_clues(this, var, v, out);
                }
                ExprKind::MethodCall(__mc) => {
                    let MethodCallExpr { receiver, args, .. } = __mc.as_ref();
                    collect_field_ty_clues(this, var, receiver, out);
                    for a in args {
                        collect_field_ty_clues(this, var, a, out);
                    }
                }
                ExprKind::Call { callee, args } => {
                    collect_field_ty_clues(this, var, callee, out);
                    for a in args {
                        collect_field_ty_clues(this, var, a, out);
                    }
                }
                _ => {}
            }
        }
        fn collect_field_ty_clues_blk(
            this: &mut BodyChecker<'_>,
            var: &str,
            blk: &Block,
            out: &mut Vec<(Vec<String>, TypeId)>,
        ) {
            for st in &blk.stmts {
                match &st.kind {
                    StmtKind::Expr { expr, .. } => collect_field_ty_clues(this, var, expr, out),
                    StmtKind::Let(__ls) if let LetStmt { init: Some(ie), .. } = __ls.as_ref() => {
                        collect_field_ty_clues(this, var, ie, out);
                    }
                    _ => {}
                }
            }
            if let Some(t) = blk.tail.as_deref() {
                collect_field_ty_clues(this, var, t, out);
            }
        }
        fn scan_for_iter_clues(
            this: &mut BodyChecker<'_>,
            iter_name: &str,
            e: &Expr,
            out: &mut Vec<(Vec<String>, TypeId)>,
        ) {
            match &e.kind {
                ExprKind::IfLet(__il) => {
                    let IfLetExpr {
                        pat,
                        scrutinee,
                        then_blk: body,
                        ..
                    } = __il.as_ref();
                    if let ExprKind::MethodCall(__mc) = &scrutinee.kind
                        && let MethodCallExpr {
                            receiver,
                            method,
                            args,
                            ..
                        } = __mc.as_ref()
                        && is_var_path(receiver, iter_name)
                        && matches!(method.as_str(), "peek" | "peek_mut" | "next")
                        && args.is_empty()
                        && let PatKind::TupleStruct(__ts) = &pat.kind
                        && let TupleStructPat { path, elems, .. } = __ts.as_ref()
                        && path.last().map(String::as_str) == Some("Some")
                        && elems.len() == 1
                        && let PatKind::Ident {
                            name: bind_name,
                            subpat: None,
                            ..
                        } = &elems[0].kind
                    {
                        collect_field_ty_clues_blk(this, bind_name, body, out);
                    }
                    scan_for_iter_clues_blk(this, iter_name, body, out);
                }
                ExprKind::WhileLet(__wl) => {
                    let WhileLetExpr {
                        pat,
                        scrutinee,
                        body,
                        ..
                    } = __wl.as_ref();
                    if let ExprKind::MethodCall(__mc) = &scrutinee.kind
                        && let MethodCallExpr {
                            receiver,
                            method,
                            args,
                            ..
                        } = __mc.as_ref()
                        && is_var_path(receiver, iter_name)
                        && matches!(method.as_str(), "peek" | "peek_mut" | "next")
                        && args.is_empty()
                        && let PatKind::TupleStruct(__ts) = &pat.kind
                        && let TupleStructPat { path, elems, .. } = __ts.as_ref()
                        && path.last().map(String::as_str) == Some("Some")
                        && elems.len() == 1
                        && let PatKind::Ident {
                            name: bind_name,
                            subpat: None,
                            ..
                        } = &elems[0].kind
                    {
                        collect_field_ty_clues_blk(this, bind_name, body, out);
                    }
                    scan_for_iter_clues_blk(this, iter_name, body, out);
                }
                ExprKind::For(__fe) => {
                    let ForExpr {
                        pat, iter, body, ..
                    } = __fe.as_ref();
                    if is_var_path(iter, iter_name)
                        && let PatKind::Ident {
                            name: bind_name,
                            subpat: None,
                            ..
                        } = &pat.kind
                    {
                        collect_field_ty_clues_blk(this, bind_name, body, out);
                    }
                    scan_for_iter_clues_blk(this, iter_name, body, out);
                }
                ExprKind::MethodCall(__mc) => {
                    let MethodCallExpr {
                        receiver,
                        method,
                        args,
                        ..
                    } = __mc.as_ref();
                    scan_for_iter_clues(this, iter_name, receiver, out);
                    let iter_elem = if matches!(
                        method.as_str(),
                        "map" | "filter_map" | "flat_map" | "for_each" | "try_for_each"
                    ) && args.len() == 1
                    {
                        this.infer_for_iter_elem_ty(receiver, false)
                    } else {
                        None
                    };
                    for (ai, a) in args.iter().enumerate() {
                        if ai == 0
                            && let Some(elem_t) = iter_elem
                            && let ExprKind::Closure {
                                params,
                                body: cbody,
                                ..
                            } = &a.kind
                            && params.len() == 1
                        {
                            let mark = this.hint_env.len();
                            this.push_pat_hint_bindings(&params[0].pat, elem_t, iter_name);
                            scan_for_iter_clues(this, iter_name, cbody, out);
                            this.hint_env.truncate(mark);
                        } else {
                            scan_for_iter_clues(this, iter_name, a, out);
                        }
                    }
                }
                ExprKind::Block { block, .. } | ExprKind::Loop { body: block, .. } => {
                    scan_for_iter_clues_blk(this, iter_name, block, out);
                }
                ExprKind::While(__wh) => {
                    let WhileExpr { body: block, .. } = __wh.as_ref();
                    scan_for_iter_clues_blk(this, iter_name, block, out);
                }
                ExprKind::If {
                    cond,
                    then_blk,
                    else_expr,
                } => {
                    scan_for_iter_clues(this, iter_name, cond, out);
                    scan_for_iter_clues_blk(this, iter_name, then_blk, out);
                    if let Some(ee) = else_expr {
                        scan_for_iter_clues(this, iter_name, ee, out);
                    }
                }
                ExprKind::Closure { body, .. } => {
                    scan_for_iter_clues(this, iter_name, body, out);
                }
                ExprKind::Call { callee, args } => {
                    scan_for_iter_clues(this, iter_name, callee, out);
                    for a in args {
                        scan_for_iter_clues(this, iter_name, a, out);
                    }
                }
                _ => {}
            }
        }
        fn scan_for_iter_clues_blk(
            this: &mut BodyChecker<'_>,
            iter_name: &str,
            blk: &Block,
            out: &mut Vec<(Vec<String>, TypeId)>,
        ) {
            for st in &blk.stmts {
                match &st.kind {
                    StmtKind::Expr { expr, .. } => scan_for_iter_clues(this, iter_name, expr, out),
                    StmtKind::Let(__ls) if let LetStmt { init: Some(ie), .. } = __ls.as_ref() => {
                        scan_for_iter_clues(this, iter_name, ie, out);
                    }
                    _ => {}
                }
            }
            if let Some(t) = blk.tail.as_deref() {
                scan_for_iter_clues(this, iter_name, t, out);
            }
        }
        let mut clues = Vec::new();
        for st in rem_stmts {
            match &st.kind {
                StmtKind::Expr { expr, .. } => {
                    scan_for_iter_clues(self, iter_name, expr, &mut clues)
                }
                StmtKind::Let(__ls) if let LetStmt { init: Some(ie), .. } = __ls.as_ref() => {
                    scan_for_iter_clues(self, iter_name, ie, &mut clues);
                }
                _ => {}
            }
        }
        if let Some(t) = tail {
            scan_for_iter_clues(self, iter_name, t, &mut clues);
        }
        if clues.is_empty() {
            return None;
        }
        let mut inf_t = BTreeMap::new();
        let mut inf_c = BTreeMap::new();
        for (chain, clue_ty) in clues {
            if let Some((leaf_te, _)) = resolve_field_chain_te(self, item_te, fn_mod, &chain) {
                self.sema.unify_type_expr(
                    &leaf_te,
                    clue_ty,
                    &fdecl.generics,
                    &mut inf_t,
                    &mut inf_c,
                    fn_mod,
                    Some(rty),
                );
            }
        }
        if inf_t.is_empty() && inf_c.is_empty() {
            return None;
        }
        self.try_resolve_under(item_te, fn_mod, Some(rty), Some(&imp_subst), &inf_t, &inf_c)
    }
}
