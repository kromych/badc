//! Method-call forward variable-hint scanning (receiver method signatures, trait impls, and unique methods).

use super::*;

impl<'a> BodyChecker<'a> {
    pub(super) fn scan_method_call_traits_var_hint(
        &mut self,
        name: &str,
        expr: &Expr,
        receiver: &Expr,
        method: &str,
        method_ty_args: &[GenericArg],
        args: &[Expr],
    ) -> Option<TypeId> {
        // Infer argument type from known receiver method signatures (e.g.
        // `x.checked_add(rem)` or `cursor.advance(len)`).
        // Never infer hints from a receiver whose type is an unresolved
        // deferred-empty-container placeholder (e.g. `FuturesUnordered::new()`).
        let recv_is_unresolved_deferred = matches!(
            &receiver.kind,
            ExprKind::Path { segs, args: __pa }
                if segs.len() == 1
                    && __pa.parent_ty_args().is_empty()
                    && __pa.ty_args().is_empty()
                    && self.lookup_local(&segs[0]).is_some_and(|(lid, _)| {
                        self.deferred_empty_vecs
                            .get(&lid)
                            .is_some_and(|d| d.resolved_ty.is_none())
                    })
        );
        if !args.is_empty()
            && !recv_is_unresolved_deferred
            && self.quick_infer_expr_ty(receiver).is_none()
            && args.iter().any(|a| expr_mentions_ident(a, name))
        {
            let mut root = receiver;
            for _ in 0..8 {
                if let ExprKind::MethodCall(__mc) = &root.kind
                    && let MethodCallExpr { receiver: r, .. } = __mc.as_ref()
                {
                    root = r;
                } else {
                    break;
                }
            }
            if let ExprKind::Call { callee, .. } = &root.kind
                && let ExprKind::Path { segs, .. } = &callee.kind
                && segs.len() >= 2
                && let Some(raw_gid) = self
                    .sema
                    .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                && let Some((_, imp, fdecl, _)) = self.sema.find_generic_impl_for_type_template(
                    self.unwrap_generic_type_alias(raw_gid),
                    method,
                )
            {
                let typed_params: Vec<&TypeExpr> = fdecl
                    .params
                    .iter()
                    .filter_map(|p| match p {
                        FnParam::Typed { pat, ty, .. }
                            if !matches!(
                                &pat.kind,
                                PatKind::Ident { name: pn, .. } if pn == "self"
                            ) =>
                        {
                            Some(ty)
                        }
                        _ => None,
                    })
                    .collect();
                for (a, pte) in args.iter().zip(typed_params.iter()) {
                    if expr_mentions_ident(a, name)
                        && let Ok(pt) = self.sema.resolve_type(pte, imp.mod_id, None)
                        && !matches!(self.sema.types.get(pt), TypeKind::DynTrait(_))
                        && let Some(t) = self.unwrap_var_use(a, name, pt)
                    {
                        return Some(t);
                    }
                }
            }
        }
        if self.hint_prefer_int
            && args.len() == 1
            && matches!(
                method,
                "get" | "get_mut" | "get_unchecked" | "get_unchecked_mut"
            )
            && self.quick_infer_expr_ty(receiver).is_none()
            && let Some(t) = self.unwrap_var_use(&args[0], name, TY_USIZE)
        {
            return Some(t);
        }
        if !args.is_empty()
            && !recv_is_unresolved_deferred
            && let Some(rty_raw) = self.quick_infer_expr_ty(receiver)
        {
            let mut rty = rty_raw;
            while let TypeKind::Ref { inner, .. } = self.sema.types.get(rty).clone() {
                rty = inner;
            }
            if let Some(seq_elem) =
                self.sema
                    .vec_elem_ty(rty)
                    .or_else(|| match self.sema.types.get(rty) {
                        TypeKind::Array { elem, .. } | TypeKind::Slice(elem) => Some(*elem),
                        _ => None,
                    })
                && args.len() == 1
            {
                if matches!(
                    method,
                    "get"
                        | "get_mut"
                        | "get_unchecked"
                        | "get_unchecked_mut"
                        | "chunks"
                        | "chunks_exact"
                        | "chunks_mut"
                        | "chunks_exact_mut"
                        | "rchunks"
                        | "rchunks_exact"
                        | "rchunks_mut"
                        | "rchunks_exact_mut"
                        | "windows"
                ) && let Some(t) = self.unwrap_var_use(&args[0], name, TY_USIZE)
                {
                    return Some(t);
                }
                if method == "contains" {
                    let elem_ref = self.sema.types.intern_ref(false, seq_elem);
                    if let Some(t) = self.unwrap_var_use(&args[0], name, elem_ref) {
                        return Some(t);
                    }
                }
                if matches!(
                    method,
                    "starts_with" | "ends_with" | "strip_prefix" | "strip_suffix"
                ) {
                    let sl = self.sema.types.intern_slice(seq_elem);
                    let slice_ref = self.sema.types.intern_ref(false, sl);
                    if let Some(t) = self.unwrap_var_use(&args[0], name, slice_ref) {
                        return Some(t);
                    }
                }
                if method == "extend"
                    && is_var_path(&args[0], name)
                    && self
                        .hint_target_gid
                        .is_none_or(|g| Some(g) == self.sema.core_vec_gid())
                    && let Some(vgid) = self.sema.core_vec_gid()
                    && let Ok(vty) = self.sema.instantiate_generic_type_mono(
                        vgid,
                        vec![MonoArg::Type(seq_elem)],
                        expr.span,
                    )
                {
                    return Some(vty);
                }
            }
            if args.len() == 1
                && let Some((gid, margs)) = self.sema.mono_type_origin.get(&rty).cloned()
                && matches!(
                    self.sema.generic_types[gid.0 as usize].name.as_str(),
                    "HashMap" | "BTreeMap" | "HashSet" | "BTreeSet"
                )
                && let Some(&MonoArg::Type(key_ty)) = margs.first()
            {
                if matches!(
                    method,
                    "get"
                        | "get_mut"
                        | "get_key_value"
                        | "contains_key"
                        | "remove"
                        | "remove_entry"
                        | "contains"
                        | "take"
                ) && !(is_var_path(&args[0], name)
                    && (matches!(
                        self.sema.types.get(key_ty),
                        TypeKind::Ref { mutable: false, .. }
                    ) || self.sema.is_string_ty(key_ty)
                        || self.sema.vec_elem_ty(key_ty).is_some()
                        || matches!(
                            self.sema.types.get(key_ty),
                            TypeKind::Struct(st)
                                if matches!(st.name.as_str(), "PathBuf" | "OsString" | "CString")
                        )))
                {
                    let key_ref = self.sema.types.intern_ref(false, key_ty);
                    if let Some(t) = self.unwrap_var_use(&args[0], name, key_ref) {
                        return Some(t);
                    }
                }
                if method == "range" {
                    if is_var_path(&args[0], name)
                        && let Some(cm) = self.sema.core_mod_id
                        && let Some(&ops_mod) = self.sema.modules[cm].submodules.get("ops")
                        && let Some(&rgid) = self.sema.modules[ops_mod].generic_types.get("Range")
                        && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                            rgid,
                            vec![MonoArg::Type(key_ty)],
                            expr.span,
                        )
                    {
                        return Some(rt);
                    }
                    if let ExprKind::Range { start, end, .. } = &args[0].kind {
                        if let Some(s) = start
                            && let Some(t) = self.unwrap_var_use(s, name, key_ty)
                        {
                            return Some(t);
                        }
                        if let Some(e) = end
                            && let Some(t) = self.unwrap_var_use(e, name, key_ty)
                        {
                            return Some(t);
                        }
                    }
                }
            }
            if matches!(self.sema.types.get(rty), TypeKind::Ptr { .. }) && args.len() == 1 {
                let ptr_arg_ty = match method {
                    "add" | "sub" | "wrapping_add" | "wrapping_sub" | "byte_add" | "byte_sub" => {
                        Some(TY_USIZE)
                    }
                    "offset" | "wrapping_offset" | "byte_offset" => Some(TY_ISIZE),
                    _ => None,
                };
                if let Some(pt) = ptr_arg_ty
                    && let Some(t) = self.unwrap_var_use(&args[0], name, pt)
                {
                    return Some(t);
                }
            }
            if self.sema.types.is_int(rty)
                && args.len() == 1
                && matches!(
                    method,
                    "checked_add"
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
                        | "min"
                        | "max"
                )
                && let Some(t) = self.unwrap_var_use(&args[0], name, rty)
            {
                return Some(t);
            }
            let peeled_dyn_rty = {
                let deref_tid = self.sema.core_trait_id("ops", "Deref");
                let mut cur = rty;
                for _ in 0..8 {
                    if matches!(self.sema.types.get(cur), TypeKind::DynTrait(_)) {
                        break;
                    }
                    if let Some(inner) = self.sema.types.deref_inner(cur) {
                        cur = inner;
                    } else if let Some(bi) = self
                        .sema
                        .box_inner_ty(cur)
                        .or_else(|| self.sema.rc_inner_ty(cur))
                    {
                        cur = bi;
                    } else if let TypeKind::Struct(st) = self.sema.types.get(cur).clone()
                        && (st.name.starts_with("Pin<") || st.name.starts_with("Arc<"))
                        && let Some(f0) = st.fields.first()
                    {
                        cur = self.sema.types.deref_inner(f0.ty).unwrap_or(f0.ty);
                    } else if let Some(dtid) = deref_tid
                        && let Some(target) =
                            self.sema.resolve_assoc_type(cur, Some(dtid), "Target")
                        && target != cur
                    {
                        cur = target;
                    } else {
                        break;
                    }
                }
                cur
            };
            let skip_inherent_for_tp_var =
                match &receiver.kind {
                    ExprKind::Path { segs, args: __pa }
                        if segs.len() == 1
                            && __pa.parent_ty_args().is_empty()
                            && __pa.ty_args().is_empty() =>
                    {
                        let vn = &segs[0];
                        self.type_param_vars.contains(vn)
                            && self.param_trait_bound_hints.get(vn).is_some_and(|hints| {
                                hints.iter().any(|(btid, _)| {
                                    self.sema.traits[btid.0 as usize].decl.items.iter().any(
                                        |it| matches!(it, TraitItem::Fn(f) if f.name == method),
                                    )
                                })
                            })
                    }
                    _ => false,
                };
            if !skip_inherent_for_tp_var
                && let Some(fid) = self
                    .sema
                    .get_inherent_method(rty, method)
                    .or_else(|| self.sema.get_inherent_method(rty_raw, method))
            {
                let params = self.sema.fn_sigs[fid.0 as usize].params.clone();
                for (a, &pt) in args.iter().zip(params.iter().skip(1)) {
                    if let Some(t) = self.unwrap_var_use(a, name, pt) {
                        return Some(t);
                    }
                }
            } else if !skip_inherent_for_tp_var
                && let TypeKind::DynTrait(dt) = self.sema.types.get(peeled_dyn_rty).clone()
                && dt.trait_id < self.sema.traits.len()
            {
                let mut traits_to_check = vec![TraitId(dt.trait_id as u32)];
                traits_to_check.extend(self.sema.collect_supertraits(TraitId(dt.trait_id as u32)));
                for tid in traits_to_check {
                    let tr_tpl = self.sema.traits[tid.0 as usize].clone();
                    if let Some(fdecl) = tr_tpl.decl.items.iter().find_map(|it| match it {
                        TraitItem::Fn(f) if f.name == method => Some(f.clone()),
                        _ => None,
                    }) {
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
                        let mut subst = SubstEnv::default();
                        let mut ti = 0usize;
                        for gp in &tr_tpl.decl.generics {
                            if let GenericParam::Type(__tp) = gp
                                && let TypeGenericParam { name: gname, .. } = __tp.as_ref()
                                && let Some(&targ) = dt.type_args.get(ti)
                            {
                                subst.types.insert(gname.clone(), targ);
                                ti += 1;
                            }
                        }
                        self.sema.push_subst(subst);
                        let mut found = None;
                        for (a, pte) in args.iter().zip(typed_params.iter()) {
                            if !type_expr_has_infer(pte)
                                && let Ok(pt) =
                                    self.sema.resolve_type(pte, tr_tpl.mod_id, Some(rty))
                                && let Some(t) = self.unwrap_var_use(a, name, pt)
                            {
                                found = Some(t);
                                break;
                            }
                        }
                        self.sema.pop_subst();
                        if found.is_some() {
                            return found;
                        }
                    }
                }
            } else {
                let mut resolved_rty = rty;
                let mut resolved_generic = if skip_inherent_for_tp_var {
                    None
                } else {
                    self.sema.find_generic_impl_method(rty, method)
                }
                .or_else(|| {
                    if skip_inherent_for_tp_var
                        && let ExprKind::Path { segs, .. } = &receiver.kind
                        && segs.len() == 1
                        && let Some(hints) = self.param_trait_bound_hints.get(&segs[0]).cloned()
                    {
                        for (btid, bargs) in &hints {
                            if rty_raw != rty
                                && let Some(m) = self.sema.find_trait_impl_method_ex(
                                    rty_raw,
                                    method,
                                    Some(*btid),
                                    bargs,
                                    true,
                                )
                            {
                                resolved_rty = rty_raw;
                                return Some(m);
                            }
                            if let Some(m) = self.sema.find_trait_impl_method_ex(
                                rty,
                                method,
                                Some(*btid),
                                bargs,
                                true,
                            ) {
                                return Some(m);
                            }
                        }
                    }
                    if let Some(hints) = self
                        .ty_trait_bound_hints
                        .get(&rty_raw)
                        .or_else(|| self.ty_trait_bound_hints.get(&rty))
                        .cloned()
                    {
                        for (btid, bargs) in &hints {
                            if rty_raw != rty
                                && let Some(m) = self.sema.find_trait_impl_method_ex(
                                    rty_raw,
                                    method,
                                    Some(*btid),
                                    bargs,
                                    true,
                                )
                            {
                                resolved_rty = rty_raw;
                                return Some(m);
                            }
                            if let Some(m) = self.sema.find_trait_impl_method_ex(
                                rty,
                                method,
                                Some(*btid),
                                bargs,
                                true,
                            ) {
                                return Some(m);
                            }
                        }
                    }
                    if method == "extend"
                        && let Some(et) = self.sema.vec_elem_ty(rty)
                        && let Some(ext_tid) = self.sema.core_trait_id("iter", "Extend")
                        && let Some(m) = self.sema.find_trait_impl_method_ex(
                            rty,
                            method,
                            Some(ext_tid),
                            &[et],
                            true,
                        )
                    {
                        return Some(m);
                    }
                    let in_scope_tids: Vec<TraitId> = self.sema.modules[self.mod_id]
                        .traits
                        .values()
                        .copied()
                        .collect();
                    for tid in in_scope_tids {
                        if let Some(m) = self.sema.find_trait_impl_method(rty, method, Some(tid))
                            && m.2.params.len() == args.len() + 1
                        {
                            return Some(m);
                        }
                    }
                    self.sema.find_trait_impl_method(rty, method, None)
                });
                if rty_raw != rty
                    && (resolved_generic.is_none()
                        || (!method_ty_args.is_empty()
                            && resolved_generic.as_ref().is_some_and(|(_, _, fd, ..)| {
                                fd.generics.len() < method_ty_args.len()
                            })))
                {
                    let raw_cand = self
                        .sema
                        .find_generic_impl_method(rty_raw, method)
                        .or_else(|| self.sema.find_trait_impl_method(rty_raw, method, None));
                    if raw_cand.is_some() {
                        resolved_generic = raw_cand;
                        resolved_rty = rty_raw;
                    }
                }
                if resolved_generic.is_none()
                    && let Some(deref_tid) = self.sema.core_trait_id("ops", "Deref")
                {
                    let mut cur_dt = rty;
                    for _ in 0..10 {
                        let Some(raw_dt) =
                            self.sema
                                .resolve_assoc_type(cur_dt, Some(deref_tid), "Target")
                        else {
                            break;
                        };
                        let dt = self.sema.types.deref_inner(raw_dt).unwrap_or(raw_dt);
                        if dt == cur_dt {
                            break;
                        }
                        if let Some(fid) = self.sema.get_inherent_method(dt, method) {
                            let params = self.sema.fn_sigs[fid.0 as usize].params.clone();
                            for (a, &pt) in args.iter().zip(params.iter().skip(1)) {
                                if let Some(t) = self.unwrap_var_use(a, name, pt) {
                                    return Some(t);
                                }
                            }
                        }
                        resolved_generic = self
                            .sema
                            .find_generic_impl_method(dt, method)
                            .or_else(|| self.sema.find_trait_impl_method(dt, method, None));
                        if resolved_generic.is_some() {
                            resolved_rty = dt;
                            break;
                        }
                        if let TypeKind::Array { elem, .. } = *self.sema.types.get(dt) {
                            let sl = self.sema.types.intern_slice(elem);
                            resolved_generic = self.sema.find_trait_impl_method(sl, method, None);
                            if resolved_generic.is_some() {
                                resolved_rty = sl;
                                break;
                            }
                        }
                        cur_dt = dt;
                    }
                }
                if let Some((_imp_idx, imp_subst, fdecl, _fattrs, fn_mod, _fn_file)) =
                    resolved_generic
                {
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
                    let mut eff_subst = imp_subst;
                    if !fdecl.generics.is_empty() {
                        for gp in &fdecl.generics {
                            match gp {
                                GenericParam::Type(__tp) => {
                                    let TypeGenericParam { name, .. } = __tp.as_ref();
                                    eff_subst.types.remove(name);
                                }
                                GenericParam::Const(__cp) => {
                                    let ConstGenericParam { name, .. } = __cp.as_ref();
                                    eff_subst.consts.remove(name);
                                }
                            }
                        }
                        let mut inf_t = BTreeMap::new();
                        let mut inf_c = BTreeMap::new();
                        if !method_ty_args.is_empty() {
                            let _ = self.bind_explicit_generic_args(
                                &fdecl.generics,
                                method_ty_args,
                                &mut inf_t,
                                &mut inf_c,
                                fn_mod,
                                expr.span,
                            );
                        }
                        self.sema.push_subst(eff_subst.clone());
                        for (a, pte) in args.iter().zip(typed_params.iter()) {
                            if !expr_mentions_ident(a, name)
                                && let Some(at) = self.quick_infer_expr_ty(a)
                            {
                                self.sema.unify_type_expr(
                                    pte,
                                    at,
                                    &fdecl.generics,
                                    &mut inf_t,
                                    &mut inf_c,
                                    fn_mod,
                                    Some(resolved_rty),
                                );
                            } else if !expr_mentions_ident(a, name)
                                && let Some(fb) = match &pte.kind {
                                    TypeExprKind::ImplFn(fb) => Some(fb.as_ref()),
                                    TypeExprKind::Path {
                                        segs: psegs,
                                        args: pargs,
                                    } if psegs.len() == 1 && pargs.is_empty() => {
                                        fdecl.generics.iter().find_map(|gp| match gp {
                                            GenericParam::Type(__tp)
                                                if let TypeGenericParam {
                                                    name: gname,
                                                    fn_bound: Some(fb),
                                                    ..
                                                } = __tp.as_ref()
                                                    && gname == &psegs[0] =>
                                            {
                                                Some(fb)
                                            }
                                            _ => None,
                                        })
                                    }
                                    _ => None,
                                }
                                && let Some(ret_te) = fb.ret.as_deref()
                                && {
                                    let mut ca = a;
                                    while let ExprKind::Block { block: cb, .. } = &ca.kind {
                                        if let Some(t) = cb.tail.as_deref() {
                                            ca = t;
                                        } else {
                                            break;
                                        }
                                    }
                                    matches!(ca.kind, ExprKind::Closure { .. })
                                }
                            {
                                let cmark = self.hint_env.len();
                                let mut ca = a;
                                while let ExprKind::Block { block: cb, .. } = &ca.kind {
                                    for st in &cb.stmts {
                                        if let StmtKind::Let(__ls) = &st.kind
                                            && let LetStmt {
                                                pat,
                                                ty,
                                                init: Some(ie),
                                                ..
                                            } = __ls.as_ref()
                                        {
                                            let lt = ty
                                                .as_ref()
                                                .filter(|t| !type_expr_has_infer(t))
                                                .and_then(|t| {
                                                    self.sema
                                                        .resolve_type(t, self.mod_id, self.self_ty)
                                                        .ok()
                                                })
                                                .or_else(|| self.quick_infer_expr_ty(ie));
                                            if let Some(lt) = lt {
                                                self.push_pat_hint_bindings(pat, lt, name);
                                            }
                                        }
                                    }
                                    if let Some(t) = cb.tail.as_deref() {
                                        ca = t;
                                    } else {
                                        break;
                                    }
                                }
                                if let ExprKind::Closure {
                                    params: cparams,
                                    ret: cret,
                                    body: cbody,
                                    ..
                                } = &ca.kind
                                {
                                    if cparams.len() == fb.params.len() {
                                        for (cp, fpte) in cparams.iter().zip(fb.params.iter()) {
                                            if let Ok(pt) = self.sema.resolve_type(
                                                fpte,
                                                fn_mod,
                                                Some(resolved_rty),
                                            ) {
                                                self.push_pat_hint_bindings(&cp.pat, pt, name);
                                            }
                                        }
                                    }
                                    let (is_async_body, eff_cbody) = match &cbody.kind {
                                        ExprKind::Async(__ae) => {
                                            let AsyncExpr {
                                                body: ab,
                                                ret: aret,
                                                ..
                                            } = __ae.as_ref();
                                            (true, (aret.as_deref(), Some(ab), cbody.as_ref()))
                                        }
                                        _ => (false, (cret.as_deref(), None, cbody.as_ref())),
                                    };
                                    let body_ty_opt = eff_cbody
                                        .0
                                        .filter(|t| !type_expr_has_infer(t))
                                        .and_then(|t| {
                                            self.sema
                                                .resolve_type(t, self.mod_id, self.self_ty)
                                                .ok()
                                        })
                                        .or_else(|| {
                                            if let Some(ab) = eff_cbody.1 {
                                                let amark = self.hint_env.len();
                                                for st in &ab.stmts {
                                                    if let StmtKind::Let(__ls) = &st.kind
                                                        && let LetStmt {
                                                            pat,
                                                            ty,
                                                            init: Some(ie),
                                                            ..
                                                        } = __ls.as_ref()
                                                    {
                                                        let lt = ty
                                                            .as_ref()
                                                            .filter(|t| !type_expr_has_infer(t))
                                                            .and_then(|t| {
                                                                self.sema
                                                                    .resolve_type(
                                                                        t,
                                                                        self.mod_id,
                                                                        self.self_ty,
                                                                    )
                                                                    .ok()
                                                            })
                                                            .or_else(|| {
                                                                self.quick_infer_expr_ty(ie)
                                                            });
                                                        if let Some(lt) = lt {
                                                            self.push_pat_hint_bindings(
                                                                pat, lt, name,
                                                            );
                                                        }
                                                    }
                                                }
                                                let at = ab
                                                    .tail
                                                    .as_deref()
                                                    .and_then(|t| self.quick_infer_expr_ty(t));
                                                self.hint_env.truncate(amark);
                                                at
                                            } else {
                                                self.quick_infer_expr_ty(eff_cbody.2)
                                            }
                                        });
                                    self.hint_env.truncate(cmark);
                                    if let Some(body_ty) = body_ty_opt {
                                        let mut unified_fut_out = false;
                                        if is_async_body
                                            && let TypeExprKind::Path {
                                                segs: rsegs,
                                                args: rargs,
                                            } = &ret_te.kind
                                            && rsegs.len() == 1
                                            && rargs.is_empty()
                                            && let Some(GenericParam::Type(__tp)) = fdecl.generics.iter().find(|gp| {
                                                matches!(gp, GenericParam::Type(__tp1) if { let TypeGenericParam { name, .. } = __tp1.as_ref(); name == &rsegs[0] })
                                            }) && let TypeGenericParam {
                                                assoc_bounds, ..
                                            } = __tp.as_ref()
                                            && let Some((_, _, out_te)) = assoc_bounds.iter().find(
                                                |(tp, an, _)| {
                                                    tp.last().map(String::as_str)
                                                        == Some("Future")
                                                        && an == "Output"
                                                },
                                            )
                                        {
                                            self.sema.unify_type_expr(
                                                out_te,
                                                body_ty,
                                                &fdecl.generics,
                                                &mut inf_t,
                                                &mut inf_c,
                                                fn_mod,
                                                Some(resolved_rty),
                                            );
                                            unified_fut_out = true;
                                        }
                                        if !unified_fut_out {
                                            self.sema.unify_type_expr(
                                                ret_te,
                                                body_ty,
                                                &fdecl.generics,
                                                &mut inf_t,
                                                &mut inf_c,
                                                fn_mod,
                                                Some(resolved_rty),
                                            );
                                        }
                                    }
                                } else {
                                    self.hint_env.truncate(cmark);
                                }
                            } else if !expr_mentions_ident(a, name)
                                && let Some(err_ty) = self.try_err_hint
                                && let Some(res_gid) = self.sema.core_result_gid()
                                && let ExprKind::Path {
                                    segs: asegs,
                                    args: __pa,
                                } = &a.kind
                                && __pa.parent_ty_args().is_empty()
                                && __pa.ty_args().is_empty()
                                && asegs.last().map(String::as_str) == Some("Ok")
                                && let Some(fb) = match &pte.kind {
                                    TypeExprKind::ImplFn(fb) => Some(fb.as_ref()),
                                    TypeExprKind::Path {
                                        segs: psegs,
                                        args: pargs,
                                    } if psegs.len() == 1 && pargs.is_empty() => {
                                        fdecl.generics.iter().find_map(|gp| match gp {
                                            GenericParam::Type(__tp)
                                                if let TypeGenericParam {
                                                    name: gname,
                                                    fn_bound: Some(fb),
                                                    ..
                                                } = __tp.as_ref()
                                                    && gname == &psegs[0] =>
                                            {
                                                Some(fb)
                                            }
                                            _ => None,
                                        })
                                    }
                                    _ => None,
                                }
                                && fb.params.len() == 1
                                && let Some(ret_te) = fb.ret.as_deref()
                                && let Ok(ok_ty) = self.sema.resolve_type(
                                    &fb.params[0],
                                    fn_mod,
                                    Some(resolved_rty),
                                )
                                && let Ok(res_ty) = self.sema.instantiate_generic_type_mono(
                                    res_gid,
                                    vec![MonoArg::Type(ok_ty), MonoArg::Type(err_ty)],
                                    a.span,
                                )
                            {
                                self.sema.unify_type_expr(
                                    ret_te,
                                    res_ty,
                                    &fdecl.generics,
                                    &mut inf_t,
                                    &mut inf_c,
                                    fn_mod,
                                    Some(resolved_rty),
                                );
                            }
                        }
                        for (wt_lhs, wt_path, wt_args) in &fdecl.where_trait_bounds {
                            if wt_path.last().map(String::as_str) == Some("Borrow")
                                && wt_args.len() == 1
                                && let GenericArg::Type(q_te) = &wt_args[0]
                                && let Ok(lhs_ty) =
                                    self.sema.resolve_type(wt_lhs, fn_mod, Some(resolved_rty))
                                && let Some(btid) = self.sema.core_trait_id("borrow", "Borrow")
                            {
                                self.sema.sync_trait_impl_index();
                                let idxs = self.sema.collect_trait_impl_candidates(btid, lhs_ty);
                                let mut uniq_q: Option<TypeId> = None;
                                let mut multi_q = false;
                                for ti_idx in idxs {
                                    let imp = &self.sema.trait_impls[ti_idx];
                                    let imp_mod = imp.mod_id;
                                    let block = alloc::rc::Rc::clone(&imp.block);
                                    if matches!(
                                        &block.target.kind,
                                        TypeExprKind::Path { segs, args }
                                            if segs.len() == 1 && args.is_empty()
                                                && block.generics.iter().any(|gp| matches!(
                                                    gp,
                                                    GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == &segs[0] }))
                                    ) {
                                        continue;
                                    }
                                    let Some(sub) = self.sema.match_impl_target(
                                        &block.generics,
                                        &block.target,
                                        lhs_ty,
                                        imp_mod,
                                    ) else {
                                        continue;
                                    };
                                    let Some(GenericArg::Type(bt_te)) =
                                        block.trait_path.as_ref().and_then(|(_, ta)| ta.first())
                                    else {
                                        continue;
                                    };
                                    self.sema.push_subst(sub);
                                    let resolved_q =
                                        self.sema.resolve_type(bt_te, imp_mod, Some(lhs_ty)).ok();
                                    self.sema.pop_subst();
                                    if let Some(rq) = resolved_q
                                        && rq != lhs_ty
                                    {
                                        if uniq_q.is_some_and(|u| u != rq) {
                                            multi_q = true;
                                            break;
                                        }
                                        uniq_q = Some(rq);
                                    }
                                }
                                if !multi_q && let Some(rq) = uniq_q {
                                    self.sema.unify_type_expr(
                                        q_te,
                                        rq,
                                        &fdecl.generics,
                                        &mut inf_t,
                                        &mut inf_c,
                                        fn_mod,
                                        Some(resolved_rty),
                                    );
                                }
                            }
                        }
                        self.sema.pop_subst();
                        for (k, v) in inf_t {
                            eff_subst.types.insert(k, v);
                        }
                        for (k, v) in inf_c {
                            eff_subst.consts.insert(k, v);
                        }
                    }
                    self.sema.push_subst(eff_subst);
                    let mut found = None;
                    for (a, pte) in args.iter().zip(typed_params.iter()) {
                        if !type_expr_has_infer(pte)
                            && let Ok(pt) = self.sema.resolve_type(pte, fn_mod, Some(resolved_rty))
                            && let Some(t) = self.unwrap_var_use(a, name, pt)
                        {
                            found = Some(t);
                            break;
                        }
                        let (pte_ref_mut, pte_inner) = match &pte.kind {
                            TypeExprKind::Ref { mutable, inner } => {
                                (Some(*mutable), inner.as_ref())
                            }
                            _ => (None, pte),
                        };
                        if found.is_none()
                            && self.hint_collect_container.is_none()
                            && pte_ref_mut.is_none()
                            && is_var_path(a, name)
                            && let TypeExprKind::Path {
                                segs: csegs,
                                args: cargs,
                            } = &pte_inner.kind
                            && !cargs.is_empty()
                            && let Some(cgid) = self.sema.resolve_generic_type_path(csegs, fn_mod)
                            && self.sema.generic_types[cgid.0 as usize]
                                .generics
                                .iter()
                                .filter(|gp| matches!(gp, GenericParam::Type(__tp) if matches!(__tp.as_ref(), TypeGenericParam { default: None, .. })))
                                .count()
                                == 1
                        {
                            self.hint_collect_container = Some(cgid);
                        }
                        let skip_ambig_extend =
                            method == "extend" && self.sema.is_string_ty(resolved_rty);
                        if found.is_none()
                            && !skip_ambig_extend
                            && let TypeExprKind::ImplTrait(__it) = &pte_inner.kind
                            && let ImplTraitTypeExpr { assoc_bounds, .. } = __it.as_ref()
                        {
                            for (tpath, aname, ate) in assoc_bounds {
                                let tlast = tpath.last().map(String::as_str);
                                let is_iter_like =
                                    matches!(tlast, Some("IntoIterator" | "Iterator"))
                                        || self.sema.resolve_trait_path(tpath, fn_mod).is_some_and(
                                            |tid| {
                                                let ii =
                                                    self.sema.core_trait_id("iter", "IntoIterator");
                                                let it =
                                                    self.sema.core_trait_id("iter", "Iterator");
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
                                        );
                                let is_non_std_iter_like = is_iter_like
                                    && !matches!(tlast, Some("IntoIterator" | "Iterator"));
                                if is_iter_like
                                    && aname == "Item"
                                    && !type_expr_has_infer(ate)
                                    && let Ok(item_ty) =
                                        self.sema.resolve_type(ate, fn_mod, Some(resolved_rty))
                                    && !self.sema.types.is_unsized(item_ty)
                                {
                                    let item_for_container = if pte_ref_mut.is_none()
                                        && matches!(
                                            a.kind,
                                            ExprKind::Unary {
                                                op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                                ..
                                            }
                                        ) {
                                        self.sema.types.deref_inner(item_ty).unwrap_or(item_ty)
                                    } else {
                                        item_ty
                                    };
                                    let seq_ty = if self.hint_target_gid == self.sema.core_vec_gid()
                                    {
                                        self.sema.core_vec_gid().and_then(|vgid| {
                                            self.sema
                                                .instantiate_generic_type_mono(
                                                    vgid,
                                                    vec![MonoArg::Type(item_for_container)],
                                                    a.span,
                                                )
                                                .ok()
                                        })
                                    } else if self.hint_target_gid == self.sema.core_option_gid() {
                                        self.sema.core_option_gid().and_then(|ogid| {
                                            self.sema
                                                .instantiate_generic_type_mono(
                                                    ogid,
                                                    vec![MonoArg::Type(item_for_container)],
                                                    a.span,
                                                )
                                                .ok()
                                        })
                                    } else if matches!(a.kind, ExprKind::Array(_))
                                        || (self.hint_target_gid.is_none()
                                            && (is_non_std_iter_like
                                                || self.hint_prefer_slice
                                                || self.hint_option_array_len.is_some()))
                                    {
                                        let sl = self.sema.types.intern_slice(item_ty);
                                        if pte_ref_mut.is_none()
                                            && let ExprKind::Unary {
                                                op: op @ (UnaryOp::AddrOf | UnaryOp::AddrOfMut),
                                                ..
                                            } = &a.kind
                                        {
                                            Some(
                                                self.sema
                                                    .types
                                                    .intern_ref(*op == UnaryOp::AddrOfMut, sl),
                                            )
                                        } else {
                                            Some(sl)
                                        }
                                    } else {
                                        None
                                    };
                                    if let Some(sty) = seq_ty {
                                        let exp_arg = match pte_ref_mut {
                                            Some(m) => self.sema.types.intern_ref(m, sty),
                                            None => sty,
                                        };
                                        if let Some(t) = self.unwrap_var_use(a, name, exp_arg) {
                                            found = Some(t);
                                            break;
                                        }
                                    }
                                }
                            }
                            if found.is_some() {
                                break;
                            }
                        }
                        if let TypeExprKind::Path {
                                    segs: psegs,
                                    args: pargs,
                                } = &pte_inner.kind
                                    && psegs.len() == 1
                                    && pargs.is_empty()
                                    && let Some(GenericParam::Type(__tp)) = fdecl.generics.iter().find(|gp| {
                                        matches!(gp, GenericParam::Type(__tp2) if { let TypeGenericParam { name: gn, .. } = __tp2.as_ref(); gn == &psegs[0] })
                                    }) && let TypeGenericParam {
                                        trait_bound_args,
                                        assoc_bounds,
                                        ..
                                    } = __tp.as_ref()
                                {
                                    let p_name = &psegs[0];
                                    for (tpath, aname, ate) in (!skip_ambig_extend)
                                        .then(|| {
                                            assoc_bounds
                                                .iter()
                                                .map(|(tp, an, at)| (tp, an, at))
                                                .chain(fdecl.where_assoc_bounds.iter().filter_map(
                                                    |(lhs_te, tp, an, at)| {
                                                        matches!(
                                                            &lhs_te.kind,
                                                            TypeExprKind::Path { segs, args }
                                                                if segs.len() == 1
                                                                    && args.is_empty()
                                                                    && &segs[0] == p_name
                                                        )
                                                        .then_some((tp, an, at))
                                                    },
                                                ))
                                        })
                                        .into_iter()
                                        .flatten()
                                    {
                                        let tlast = tpath.last().map(String::as_str);
                                        if tlast == Some("IntoIterator")
                                            && aname == "IntoIter"
                                            && is_var_path(a, name)
                                            && self.hint_target_gid == self.sema.core_vec_gid()
                                            && let TypeExprKind::Path {
                                                segs: rsegs,
                                                args: rargs,
                                            } = &ate.kind
                                            && rsegs.len() == 1
                                            && rargs.is_empty()
                                            && let Some(GenericParam::Type(__tp)) = fdecl.generics.iter().find(|gp| {
                                                matches!(gp, GenericParam::Type(__tp3) if { let TypeGenericParam { name: gn, .. } = __tp3.as_ref(); gn == &rsegs[0] })
                                            }) && let TypeGenericParam {
                                                assoc_bounds: iab, ..
                                            } = __tp.as_ref()
                                            && let Some(oate) = iab.iter().find_map(|(itp, ian, iat)| {
                                                (ian == "Item"
                                                    && itp.last().is_some_and(|s| {
                                                        matches!(
                                                            s.as_str(),
                                                            "Iterator"
                                                                | "IntoIterator"
                                                                | "ExactSizeIterator"
                                                                | "DoubleEndedIterator"
                                                                | "FusedIterator"
                                                        )
                                                    }))
                                                .then_some(iat)
                                            })
                                            && let TypeExprKind::Tuple(t_elems) = &oate.kind
                                            && t_elems.len() == self.hint_partial_tuple_slots.len()
                                            && let Some(vgid) = self.sema.core_vec_gid()
                                        {
                                            let mut resolved_elems =
                                                Vec::with_capacity(t_elems.len());
                                            let mut all_ok = true;
                                            for (slot_i, te_el) in t_elems.iter().enumerate() {
                                                if let Some(known) =
                                                    self.hint_partial_tuple_slots[slot_i]
                                                {
                                                    resolved_elems.push(known);
                                                } else if let TypeExprKind::Path {
                                                    segs: es,
                                                    args: ea,
                                                } = &te_el.kind
                                                    && let Some(rn) = es.last().map(String::as_str)
                                                    && matches!(
                                                        rn,
                                                        "Range"
                                                            | "RangeInclusive"
                                                            | "RangeFrom"
                                                            | "RangeTo"
                                                            | "RangeToInclusive"
                                                    )
                                                    && ea.len() == 1
                                                    && let GenericArg::Type(TypeExpr {
                                                        kind:
                                                            TypeExprKind::Path {
                                                                segs: ps,
                                                                args: pa,
                                                            },
                                                        ..
                                                    }) = &ea[0]
                                                    && ps.len() == 1
                                                    && pa.is_empty()
                                                    && let Some(int_t) =
                                                        self.unique_int_for_param_bounds(
                                                            &ps[0],
                                                            &fdecl.generics,
                                                            fn_mod,
                                                        )
                                                    && let Some(cm) = self.sema.core_mod_id
                                                    && let Some(&ops_mod) = self.sema.modules[cm]
                                                        .submodules
                                                        .get("ops")
                                                    && let Some(&rgid) = self.sema.modules[ops_mod]
                                                        .generic_types
                                                        .get(rn)
                                                    && let Ok(rty_el) = self
                                                        .sema
                                                        .instantiate_generic_type_mono(
                                                            rgid,
                                                            vec![MonoArg::Type(int_t)],
                                                            a.span,
                                                        )
                                                {
                                                    resolved_elems.push(rty_el);
                                                } else if let Ok(ct) = self.sema.resolve_type(
                                                    te_el,
                                                    fn_mod,
                                                    Some(resolved_rty),
                                                ) {
                                                    resolved_elems.push(ct);
                                                } else {
                                                    all_ok = false;
                                                    break;
                                                }
                                            }
                                            if all_ok {
                                                let item_t = self
                                                    .sema
                                                    .types
                                                    .intern_tuple(resolved_elems);
                                                if let Ok(vty) =
                                                    self.sema.instantiate_generic_type_mono(
                                                        vgid,
                                                        vec![MonoArg::Type(item_t)],
                                                        a.span,
                                                    )
                                                {
                                                    found = Some(vty);
                                                    break;
                                                }
                                            }
                                        }
                                        let is_iter_like = matches!(tlast, Some("IntoIterator" | "Iterator"))
                                            || self.sema.resolve_trait_path(tpath, fn_mod).is_some_and(|tid| {
                                                let ii = self.sema.core_trait_id("iter", "IntoIterator");
                                                let it = self.sema.core_trait_id("iter", "Iterator");
                                                self.sema.traits[tid.0 as usize].decl.supertraits.iter().any(|sp| {
                                                    let st = self.sema.resolve_trait_path(sp, self.sema.traits[tid.0 as usize].mod_id);
                                                    st.is_some() && (st == ii || st == it)
                                                })
                                            });
                                        let is_non_std_iter_like = is_iter_like
                                            && !matches!(tlast, Some("IntoIterator" | "Iterator"));
                                        if is_iter_like && aname == "Item"
                                            && !type_expr_has_infer(ate)
                                            && let Ok(item_ty) = self.sema.resolve_type(
                                                ate,
                                                fn_mod,
                                                Some(resolved_rty),
                                            )
                                            && !self.sema.types.is_unsized(item_ty)
                                        {
                                            let item_for_container = if pte_ref_mut.is_none()
                                                && matches!(
                                                    a.kind,
                                                    ExprKind::Unary {
                                                        op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                                        ..
                                                    }
                                                ) {
                                                self.sema
                                                    .types
                                                    .deref_inner(item_ty)
                                                    .unwrap_or(item_ty)
                                            } else {
                                                item_ty
                                            };
                                            let seq_ty = if self.hint_target_gid
                                                == self.sema.core_vec_gid()
                                            {
                                                self.sema.core_vec_gid().and_then(|vgid| {
                                                    self.sema
                                                        .instantiate_generic_type_mono(
                                                            vgid,
                                                            vec![MonoArg::Type(item_for_container)],
                                                            a.span,
                                                        )
                                                        .ok()
                                                })
                                            } else if self.hint_target_gid
                                                == self.sema.core_option_gid()
                                            {
                                                self.sema.core_option_gid().and_then(|ogid| {
                                                    self.sema
                                                        .instantiate_generic_type_mono(
                                                            ogid,
                                                            vec![MonoArg::Type(item_for_container)],
                                                            a.span,
                                                        )
                                                        .ok()
                                                })
                                            } else if matches!(a.kind, ExprKind::Array(_))
                                                || (self.hint_target_gid.is_none()
                                                    && (is_non_std_iter_like
                                                        || self.hint_prefer_slice
                                                        || self.hint_option_array_len.is_some()))
                                            {
                                                let sl = self.sema.types.intern_slice(item_ty);
                                                if pte_ref_mut.is_none()
                                                    && let ExprKind::Unary {
                                                        op:
                                                            op @ (UnaryOp::AddrOf
                                                            | UnaryOp::AddrOfMut),
                                                        ..
                                                    } = &a.kind
                                                {
                                                    Some(
                                                        self.sema.types.intern_ref(
                                                            *op == UnaryOp::AddrOfMut,
                                                            sl,
                                                        ),
                                                    )
                                                } else {
                                                    Some(sl)
                                                }
                                            } else {
                                                None
                                            };
                                            if let Some(sty) = seq_ty {
                                                let exp_arg = match pte_ref_mut {
                                                    Some(m) => self.sema.types.intern_ref(m, sty),
                                                    None => sty,
                                                };
                                                if let Some(t) =
                                                    self.unwrap_var_use(a, name, exp_arg)
                                                {
                                                    found = Some(t);
                                                    break;
                                                }
                                            }
                                        }
                                    }
                                    if found.is_some() {
                                        break;
                                    }
                                    for (tpath, targs) in trait_bound_args
                                        .iter()
                                        .map(|(tp, ta)| (tp, ta))
                                        .chain(fdecl.where_trait_bounds.iter().filter_map(
                                            |(lhs_te, tp, ta)| {
                                                matches!(
                                                    &lhs_te.kind,
                                                    TypeExprKind::Path { segs, args }
                                                        if segs.len() == 1
                                                            && args.is_empty()
                                                            && &segs[0] == p_name
                                                )
                                                .then_some((tp, ta))
                                            },
                                        ))
                                    {
                                        let tlast = tpath.last().map(String::as_str);
                                        if matches!(
                                            tlast,
                                            Some("AsRef" | "RangeBounds" | "Extend" | "Into" | "Pointer")
                                        )
                                            && let Some(GenericArg::Type(target_te)) = targs.first()
                                            && !type_expr_has_infer(target_te)
                                            && let Ok(target_ty) =
                                                self.sema.resolve_type(target_te, fn_mod, Some(resolved_rty))
                                        {
                                            let found_t = if tlast == Some("Pointer") {
                                                if pte_ref_mut.is_none()
                                                    && !self.sema.types.is_unsized(target_ty)
                                                    && let Some(tgid) = self.hint_target_gid
                                                    && let eff_tgid = self.unwrap_generic_type_alias(tgid)
                                                    && self.sema.generic_types[eff_tgid.0 as usize]
                                                        .generics
                                                        .len()
                                                        == 1
                                                    && let Ok(pty) = self.sema.instantiate_generic_type_mono(
                                                        eff_tgid,
                                                        vec![MonoArg::Type(target_ty)],
                                                        a.span,
                                                    )
                                                {
                                                    self.unwrap_var_use(a, name, pty)
                                                } else {
                                                    None
                                                }
                                            } else if tlast == Some("Into") {
                                                if pte_ref_mut.is_none()
                                                    && !self.sema.types.is_unsized(target_ty)
                                                    && !matches!(
                                                        self.sema.types.get(target_ty),
                                                        TypeKind::DynTrait(_)
                                                    )
                                                    && (self.sema.types.is_numeric(target_ty)
                                                        || self.hint_target_gid.is_some_and(|g| {
                                                            let eff_g =
                                                                self.unwrap_generic_type_alias(g);
                                                            self.sema
                                                                .mono_type_origin
                                                                .get(&target_ty)
                                                                .is_some_and(|(og, _)| {
                                                                    self.unwrap_generic_type_alias(
                                                                        *og,
                                                                    ) == eff_g
                                                                })
                                                                && !self.has_cross_inst_from_impl(
                                                                    eff_g, target_ty,
                                                                )
                                                        }))
                                                {
                                                    self.unwrap_var_use(a, name, target_ty)
                                                } else {
                                                    None
                                                }
                                            } else if tlast == Some("Extend") {
                                                if self.hint_target_gid == self.sema.core_vec_gid()
                                                    && let Some(vgid) = self.sema.core_vec_gid()
                                                    && let Ok(vty) = self.sema.instantiate_generic_type_mono(
                                                        vgid,
                                                        vec![MonoArg::Type(target_ty)],
                                                        a.span,
                                                    )
                                                {
                                                    let exp_arg = match pte_ref_mut {
                                                        Some(m) => self.sema.types.intern_ref(m, vty),
                                                        None => vty,
                                                    };
                                                    self.unwrap_var_use(a, name, exp_arg)
                                                } else {
                                                    None
                                                }
                                            } else if tlast == Some("AsRef") {
                                                let ref_t =
                                                    self.sema.types.intern_ref(false, target_ty);
                                                self.unwrap_var_use(a, name, ref_t)
                                                    .or_else(|| self.unwrap_var_use(a, name, target_ty))
                                            } else {
                                                self.unwrap_var_use(a, name, target_ty)
                                            };
                                            if let Some(t) = found_t {
                                                found = Some(t);
                                                break;
                                            }
                                        } else if (if pte_ref_mut.is_none() {
                                            is_var_path(a, name)
                                        } else {
                                            matches!(
                                                &a.kind,
                                                ExprKind::Unary {
                                                    op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                                    expr,
                                                } if is_var_path(expr, name)
                                            )
                                        })
                                            && let Some(tgid) = self.hint_target_gid
                                            && let eff_tgid = self.unwrap_generic_type_alias(tgid)
                                            && let Some(GenericArg::Type(target_te)) = targs.first()
                                            && !type_expr_has_infer(target_te)
                                            && let Ok(target_ty) = self.sema.resolve_type(
                                                target_te,
                                                fn_mod,
                                                Some(resolved_rty),
                                            )
                                            && let Some(btid) =
                                                self.sema.resolve_trait_path(tpath, fn_mod)
                                        {
                                            self.sema.sync_trait_impl_index();
                                            let cand_idxs = self
                                                .sema
                                                .trait_impls_by_trait
                                                .get(&btid)
                                                .cloned()
                                                .unwrap_or_default();
                                            for ti_idx in cand_idxs {
                                                let (imp_mod, imp_gens, imp_target, imp_targs) = {
                                                    let imp = &self.sema.trait_impls[ti_idx];
                                                    let Some((_, ref ta)) = imp.block.trait_path
                                                    else {
                                                        continue;
                                                    };
                                                    (
                                                        imp.mod_id,
                                                        imp.block.generics.clone(),
                                                        imp.block.target.clone(),
                                                        ta.clone(),
                                                    )
                                                };
                                                let TypeExprKind::Path { segs: tsegs, .. } =
                                                    &imp_target.kind
                                                else {
                                                    continue;
                                                };
                                                let Some(igid) = self
                                                    .sema
                                                    .resolve_generic_type_path(tsegs, imp_mod)
                                                    .map(|g| self.unwrap_generic_type_alias(g))
                                                else {
                                                    continue;
                                                };
                                                if igid != eff_tgid {
                                                    continue;
                                                }
                                                let Some(GenericArg::Type(imp_ta0)) =
                                                    imp_targs.first()
                                                else {
                                                    continue;
                                                };
                                                let mut inf_t2 = BTreeMap::new();
                                                let mut inf_c2 = BTreeMap::new();
                                                self.sema.unify_type_expr(
                                                    imp_ta0,
                                                    target_ty,
                                                    &imp_gens,
                                                    &mut inf_t2,
                                                    &mut inf_c2,
                                                    imp_mod,
                                                    None,
                                                );
                                                if (!inf_t2.is_empty() || !inf_c2.is_empty())
                                                    && let Some(inst) = self.try_resolve_under(
                                                        &imp_target,
                                                        imp_mod,
                                                        None,
                                                        None,
                                                        &inf_t2,
                                                        &inf_c2,
                                                    )
                                                {
                                                    found = Some(inst);
                                                    break;
                                                }
                                            }
                                            if found.is_some() {
                                                break;
                                            }
                                        }
                                    }
                                    if found.is_some() {
                                        break;
                                    }
                                }
                        if found.is_none()
                            && let TypeExprKind::Path {
                                segs: opt_segs,
                                args: opt_args,
                            } = &pte_inner.kind
                            && opt_segs.last().map(String::as_str) == Some("Option")
                            && opt_args.len() == 1
                            && let GenericArg::Type(inner_te) = &opt_args[0]
                            && let Some(opt_gid) = self.sema.core_option_gid()
                        {
                            let bound_specs: Vec<(Vec<String>, Vec<GenericArg>)> =
                                match &inner_te.kind {
                                    TypeExprKind::ImplTrait(__it) => {
                                        let ImplTraitTypeExpr { bound_args, .. } = __it.as_ref();
                                        bound_args.clone()
                                    }
                                    TypeExprKind::Path { segs: ps, args: pa }
                                        if ps.len() == 1 && pa.is_empty() =>
                                    {
                                        fdecl
                                            .generics
                                            .iter()
                                            .find_map(|gp| match gp {
                                                GenericParam::Type(__tp)
                                                    if let TypeGenericParam {
                                                        name: gn,
                                                        trait_bound_args,
                                                        ..
                                                    } = __tp.as_ref()
                                                        && gn == &ps[0] =>
                                                {
                                                    Some(trait_bound_args.clone())
                                                }
                                                _ => None,
                                            })
                                            .unwrap_or_default()
                                    }
                                    _ => Vec::new(),
                                };
                            for (bt_path, bt_args) in &bound_specs {
                                let Some(btid) = self.sema.resolve_trait_path(bt_path, fn_mod)
                                else {
                                    continue;
                                };
                                let btr = self.sema.traits[btid.0 as usize].clone();
                                let mut tsubst = SubstEnv::default();
                                for (gp, ga) in btr.decl.generics.iter().zip(bt_args.iter()) {
                                    if let (GenericParam::Type(__tp), GenericArg::Type(ate)) =
                                        (gp, ga)
                                        && let TypeGenericParam { name: gn, .. } = __tp.as_ref()
                                        && let Ok(at) =
                                            self.sema.resolve_type(ate, fn_mod, Some(resolved_rty))
                                    {
                                        tsubst.types.insert(gn.clone(), at);
                                    }
                                }
                                let saved_ts = core::mem::take(&mut self.sema.subst_stack);
                                self.sema.push_subst(tsubst);
                                let mut into_target = None;
                                for (sp, sargs) in &btr.decl.supertrait_bound_args {
                                    if sp.last().map(String::as_str) == Some("Into")
                                        && let Some(GenericArg::Type(tgt_te)) = sargs.first()
                                        && let Ok(tgt_ty) =
                                            self.sema.resolve_type(tgt_te, btr.mod_id, None)
                                    {
                                        into_target = Some(tgt_ty);
                                        break;
                                    }
                                }
                                self.sema.subst_stack = saved_ts;
                                if let Some(tgt_ty) = into_target
                                    && let Ok(opt_ty) = self.sema.instantiate_generic_type_mono(
                                        opt_gid,
                                        vec![MonoArg::Type(tgt_ty)],
                                        a.span,
                                    )
                                    && let Some(t) = self.unwrap_var_use(a, name, opt_ty)
                                {
                                    found = Some(t);
                                    break;
                                }
                            }
                            if found.is_some() {
                                break;
                            }
                        }
                    }
                    type ClosureScanItem<'a> = (Vec<(Pat, TypeId)>, Option<Vec<TypeId>>, &'a Expr);
                    let mut closure_scans: Vec<ClosureScanItem<'_>> = Vec::new();
                    for (a, pte) in args.iter().zip(typed_params.iter()) {
                        if let ExprKind::Closure {
                            params: cparams,
                            body: cbody,
                            ..
                        } = &a.kind
                            && !cparams.iter().any(|p| pat_binds_name(&p.pat, name))
                        {
                            let fb_opt = match &pte.kind {
                                TypeExprKind::ImplFn(fb) => Some(fb.as_ref()),
                                TypeExprKind::Path { segs, args: pa }
                                    if segs.len() == 1 && pa.is_empty() =>
                                {
                                    fdecl
                                        .generics
                                        .iter()
                                        .find_map(|gp| match gp {
                                            GenericParam::Type(__tp)
                                                if let TypeGenericParam {
                                                    name: gn,
                                                    fn_bound: Some(fb),
                                                    ..
                                                } = __tp.as_ref()
                                                    && gn == &segs[0] =>
                                            {
                                                Some(fb)
                                            }
                                            _ => None,
                                        })
                                        .or_else(|| {
                                            fdecl.where_trait_bounds.iter().find_map(
                                                |(lhs, tp, ta)| {
                                                    if tp.len() == 1
                                                        && tp[0] == "__fn_bound"
                                                        && matches!(
                                                            &lhs.kind,
                                                            TypeExprKind::Path {
                                                                segs: ls,
                                                                args: la,
                                                            } if ls.len() == 1
                                                                && la.is_empty()
                                                                && ls[0] == segs[0]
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
                                                },
                                            )
                                        })
                                }
                                _ => None,
                            };
                            if let Some(fb) = fb_opt
                                && fb.params.len() == cparams.len()
                            {
                                let mut bound_ps = Vec::new();
                                for (cp, fbp) in cparams.iter().zip(fb.params.iter()) {
                                    if !type_expr_has_infer(fbp)
                                        && let Ok(pty) =
                                            self.sema.resolve_type(fbp, fn_mod, Some(resolved_rty))
                                    {
                                        bound_ps.push((cp.pat.clone(), pty));
                                    }
                                }
                                let inner_ps = fb.ret.as_deref().and_then(|rt| {
                                    let inner_fb = match &rt.kind {
                                        TypeExprKind::ImplFn(ifb) => Some(ifb.as_ref()),
                                        TypeExprKind::Path { segs: rs, args: ra }
                                            if rs.len() == 1 && ra.is_empty() =>
                                        {
                                            fdecl
                                                .generics
                                                .iter()
                                                .find_map(|gp| match gp {
                                                    GenericParam::Type(__tp)
                                                        if let TypeGenericParam {
                                                            name: gn,
                                                            fn_bound: Some(ifb),
                                                            ..
                                                        } = __tp.as_ref()
                                                            && gn == &rs[0] =>
                                                    {
                                                        Some(ifb)
                                                    }
                                                    _ => None,
                                                })
                                                .or_else(|| {
                                                    fdecl.where_trait_bounds.iter().find_map(
                                                    |(lhs, tp, ta)| {
                                                        if tp.len() == 1
                                                            && tp[0] == "__fn_bound"
                                                            && matches!(
                                                                &lhs.kind,
                                                                TypeExprKind::Path {
                                                                    segs: ls,
                                                                    args: la,
                                                                } if ls.len() == 1
                                                                    && la.is_empty()
                                                                    && ls[0] == rs[0]
                                                            )
                                                            && let Some(GenericArg::Type(
                                                                TypeExpr {
                                                                    kind: TypeExprKind::ImplFn(ifb),
                                                                    ..
                                                                },
                                                            )) = ta.first()
                                                        {
                                                            Some(ifb.as_ref())
                                                        } else {
                                                            None
                                                        }
                                                    },
                                                )
                                                })
                                        }
                                        _ => None,
                                    }?;
                                    let mut ips = Vec::with_capacity(inner_fb.params.len());
                                    for ip in &inner_fb.params {
                                        if type_expr_has_infer(ip) {
                                            return None;
                                        }
                                        ips.push(
                                            self.sema
                                                .resolve_type(ip, fn_mod, Some(resolved_rty))
                                                .ok()?,
                                        );
                                    }
                                    (!ips.is_empty()).then_some(ips)
                                });
                                if !bound_ps.is_empty() {
                                    closure_scans.push((bound_ps, inner_ps, cbody.as_ref()));
                                }
                            }
                        }
                    }
                    self.sema.pop_subst();
                    if found.is_some() {
                        return found;
                    }
                    for (bound_ps, inner_ps, cbody) in closure_scans {
                        let mark = self.hint_env.len();
                        for (cpat, pty) in &bound_ps {
                            self.push_pat_hint_bindings(cpat, *pty, name);
                        }
                        let saved_inf_ret = self.is_inferring_ret;
                        self.is_inferring_ret = true;
                        let saved_inner_sig =
                            inner_ps.map(|ips| self.rpit_inner_fn_sig.replace((ips, None)));
                        let res = self.scan_expr_for_var_hint(name, cbody);
                        if let Some(prev_isig) = saved_inner_sig {
                            self.rpit_inner_fn_sig = prev_isig;
                        }
                        self.is_inferring_ret = saved_inf_ret;
                        self.hint_env.truncate(mark);
                        if res.is_some() {
                            return res;
                        }
                    }
                }
            }
        } else if !args.is_empty() {
            let arg_mentions_var = |a: &Expr| -> bool {
                let inner = match &a.kind {
                    ExprKind::Unary {
                        op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                        expr,
                    } => expr.as_ref(),
                    _ => a,
                };
                is_var_path(inner, name)
                    || matches!(
                        &inner.kind,
                        ExprKind::Index { base, .. } if is_var_path(base, name)
                    )
            };
            if let Some((arg_idx, target_arg)) =
                args.iter().enumerate().find(|(_, a)| arg_mentions_var(a))
            {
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
                let mut uniq_pt: Option<TypeId> = None;
                let mut conflict = has_inherent;
                self.sema.sync_traits_method_index();
                let trait_cands: Vec<(usize, usize)> = if conflict {
                    Vec::new()
                } else {
                    self.sema
                        .traits_by_method_name
                        .get(method)
                        .cloned()
                        .unwrap_or_default()
                };
                for (ti, ii) in trait_cands {
                    let td = &self.sema.traits[ti];
                    let tid = TraitId(ti as u32);
                    let in_scope = td.mod_id == self.mod_id
                        || self.sema.modules[self.mod_id]
                            .traits
                            .values()
                            .any(|&t| t == tid);
                    if !in_scope {
                        continue;
                    }
                    let tmod = td.mod_id;
                    let info_opt = match &self.sema.traits[ti].decl.items[ii] {
                        TraitItem::Fn(m)
                            if matches!(m.params.first(), Some(FnParam::SelfParam { .. })) =>
                        {
                            let typed: Vec<&TypeExpr> = m
                                .params
                                .iter()
                                .skip(1)
                                .filter_map(|p| match p {
                                    FnParam::Typed { ty, .. } => Some(ty),
                                    _ => None,
                                })
                                .collect();
                            if typed.len() == args.len() {
                                Some((typed[arg_idx].clone(), m.generics.clone()))
                            } else {
                                None
                            }
                        }
                        _ => None,
                    };
                    let Some((pte, mgens)) = info_opt else {
                        continue;
                    };
                    if type_expr_has_infer(&pte) {
                        conflict = true;
                        break;
                    }
                    let resolved_pt = self.sema.resolve_type(&pte, tmod, None).ok().or_else(|| {
                        if let TypeExprKind::Path {
                            segs: psegs,
                            args: pargs,
                        } = &pte.kind
                            && psegs.len() == 1
                            && pargs.is_empty()
                            && let Some(GenericParam::Type(__tp)) = mgens.iter().find(|gp| {
                                matches!(gp, GenericParam::Type(__tp4) if { let TypeGenericParam { name: gn, .. } = __tp4.as_ref(); gn == &psegs[0] })
                            }) && let TypeGenericParam {
                                trait_bound_args, ..
                            } = __tp.as_ref()
                        {
                            for (tpath, targs) in trait_bound_args {
                                if tpath.last().map(String::as_str) == Some("AsRef")
                                    && let Some(GenericArg::Type(target_te)) = targs.first()
                                    && !type_expr_has_infer(target_te)
                                    && let Ok(target_ty) =
                                        self.sema.resolve_type(target_te, tmod, None)
                                {
                                    return Some(self.sema.types.intern_ref(false, target_ty));
                                }
                            }
                        }
                        None
                    });
                    let Some(pt) = resolved_pt else {
                        conflict = true;
                        break;
                    };
                    if let Some(prev) = uniq_pt {
                        if prev != pt {
                            conflict = true;
                            break;
                        }
                    } else {
                        uniq_pt = Some(pt);
                    }
                }
                if !conflict
                    && let Some(pt) = uniq_pt
                    && let Some(t) = self.unwrap_var_use(target_arg, name, pt)
                {
                    return Some(t);
                }
            }
        }
        if !args.is_empty()
            && is_var_path(&args[0], name)
            && matches!(
                method,
                "reserve"
                    | "reserve_exact"
                    | "try_reserve"
                    | "try_reserve_exact"
                    | "resize"
                    | "truncate"
                    | "split_off"
            )
        {
            return Some(TY_USIZE);
        }
        // Infer a range endpoint variable from a downstream iterator closure
        // (e.g. `let n = ...; (0..n).map(|k| byte(a, ra + k, sa)).sum()`).
        {
            let mut root = receiver;
            while let ExprKind::MethodCall(__mc) = &root.kind
                && let MethodCallExpr {
                    receiver: r,
                    method: m,
                    ..
                } = __mc.as_ref()
                && matches!(
                    m.as_str(),
                    "filter"
                        | "inspect"
                        | "take"
                        | "skip"
                        | "rev"
                        | "cycle"
                        | "peekable"
                        | "fuse"
                        | "step_by"
                        | "into_iter"
                )
            {
                root = r;
            }
            if let ExprKind::Range { start, end, .. } = &root.kind {
                let (c_arg, pidx, by_ref) = match method {
                    "map" | "flat_map" | "filter_map" | "for_each" | "any" | "all" | "find_map"
                    | "position" | "try_for_each" => (args.first(), 0usize, false),
                    "filter" | "find" | "inspect" | "min_by_key" | "max_by_key" => {
                        (args.first(), 0usize, true)
                    }
                    "fold" | "try_fold" => (args.get(1), 1usize, false),
                    _ => (None, 0usize, false),
                };
                if let Some(Expr {
                    kind: ExprKind::Closure { params, body, .. },
                    ..
                }) = c_arg
                    && let Some(cp) = params.get(pidx)
                {
                    let pat_info = match &cp.pat.kind {
                        PatKind::Ident {
                            name: pn,
                            subpat: None,
                            ..
                        } => Some((pn.as_str(), false)),
                        PatKind::Ref { inner, .. } => match &inner.kind {
                            PatKind::Ident {
                                name: pn,
                                subpat: None,
                                ..
                            } => Some((pn.as_str(), true)),
                            _ => None,
                        },
                        _ => None,
                    };
                    if let Some((pname, peeled_pat_ref)) = pat_info
                        && pname != name
                        && let Some(raw) = self.scan_expr_for_var_hint(pname, body)
                    {
                        let elem = if by_ref && !peeled_pat_ref {
                            self.sema.types.deref_inner(raw).unwrap_or(raw)
                        } else {
                            raw
                        };
                        if !self.sema.types.is_unsized(elem) {
                            if let Some(s) = start.as_deref()
                                && let Some(t) = self.unwrap_var_use(s, name, elem)
                            {
                                return Some(t);
                            }
                            if let Some(e) = end.as_deref()
                                && let Some(t) = self.unwrap_var_use(e, name, elem)
                            {
                                return Some(t);
                            }
                        }
                    }
                }
            }
        }
        let recv_ty_for_cb = self.quick_infer_expr_ty(receiver);
        for (ai, a) in args.iter().enumerate() {
            if let ExprKind::Closure {
                params: cparams,
                body: cbody,
                ..
            } = &a.kind
            {
                if cparams.iter().any(|cp| pat_binds_name(&cp.pat, name)) {
                    continue;
                }
                let mark = self.hint_env.len();
                let mut pushed = false;
                if let Some(rty) = recv_ty_for_cb
                    && let Some((c_ps, _)) = self.method_param_closure_hint(rty, method, ai)
                {
                    for (cp, &pt) in cparams.iter().zip(c_ps.iter()) {
                        self.push_pat_hint_bindings(&cp.pat, pt, name);
                    }
                    pushed = true;
                }
                if !pushed {
                    for cp in cparams {
                        if let Some(te) = &cp.ty
                            && !type_expr_has_infer(te)
                            && let Ok(pt) = self.sema.resolve_type(te, self.mod_id, self.self_ty)
                        {
                            self.push_pat_hint_bindings(&cp.pat, pt, name);
                        }
                    }
                }
                let res = self.scan_expr_for_var_hint(name, cbody);
                self.hint_env.truncate(mark);
                if let Some(t) = res {
                    return Some(t);
                }
                continue;
            }
            if let Some(t) = self.scan_expr_for_var_hint(name, a) {
                return Some(t);
            }
        }
        let recv_is_var_or_slice = is_var_path(receiver, name)
            || matches!(
                &receiver.kind,
                ExprKind::Index { base, index }
                    if is_var_path(base, name)
                        && matches!(index.kind, ExprKind::Range { .. })
            );
        if recv_is_var_or_slice && args.len() == 1 {
            if matches!(
                method,
                "copy_from_slice" | "clone_from_slice" | "swap_with_slice"
            ) && let Some(at) = self.quick_infer_expr_ty(&args[0])
            {
                let inner = self.sema.types.deref_inner(at).unwrap_or(at);
                let elem = match self.sema.types.get(inner) {
                    TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                    _ => self.sema.vec_elem_ty(inner),
                };
                if let Some(et) = elem {
                    return Some(self.sema.types.intern_slice(et));
                }
            } else if method == "fill"
                && let Some(et) = self.quick_infer_expr_ty(&args[0])
            {
                return Some(self.sema.types.intern_slice(et));
            } else if method == "contains"
                && is_var_path(receiver, name)
                && let Some(rgid) = self.hint_target_gid
                && matches!(
                    self.sema.generic_types[rgid.0 as usize].name.as_str(),
                    "Range" | "RangeInclusive" | "RangeFrom" | "RangeTo" | "RangeToInclusive"
                )
                && let Some(at) = self.quick_infer_expr_ty(&args[0])
            {
                let elem = self.sema.types.deref_inner(at).unwrap_or(at);
                if !self.sema.types.is_unsized(elem)
                    && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                        rgid,
                        vec![MonoArg::Type(elem)],
                        expr.span,
                    )
                {
                    return Some(rt);
                }
            }
        }
        if matches!(method, "sum" | "product")
            && args.is_empty()
            && method_ty_args.len() == 1
            && let GenericArg::Type(sum_te) = &method_ty_args[0]
            && !type_expr_has_infer(sum_te)
            && let Ok(sum_ty) = self.sema.resolve_type(sum_te, self.mod_id, self.self_ty)
            && self.sema.types.is_numeric(sum_ty)
            && let ExprKind::MethodCall(__mc) = &receiver.kind
            && let MethodCallExpr {
                receiver: ir,
                method: im,
                args: ia,
                ..
            } = __mc.as_ref()
            && ia.is_empty()
            && matches!(im.as_str(), "iter" | "into_iter" | "iter_mut")
            && (is_var_path(ir, name)
                || matches!(
                    &ir.kind,
                    ExprKind::Index { base, index }
                        if is_var_path(base, name) && matches!(index.kind, ExprKind::Range { .. })
                ))
        {
            if self.hint_target_gid.is_none() {
                return Some(self.sema.types.intern_slice(sum_ty));
            }
            if let Some(vgid) = self.sema.core_vec_gid()
                && let Ok(vty) = self.sema.instantiate_generic_type_mono(
                    vgid,
                    vec![MonoArg::Type(sum_ty)],
                    expr.span,
                )
            {
                return Some(vty);
            }
        }
        if method == "copy_within" && args.len() == 2 {
            if let Some(t) = self.unwrap_var_use(&args[1], name, TY_USIZE) {
                return Some(t);
            }
            if let ExprKind::Range { start, end, .. } = &args[0].kind {
                if let Some(s) = start.as_deref()
                    && let Some(t) = self.unwrap_var_use(s, name, TY_USIZE)
                {
                    return Some(t);
                }
                if let Some(e) = end.as_deref()
                    && let Some(t) = self.unwrap_var_use(e, name, TY_USIZE)
                {
                    return Some(t);
                }
            }
        }
        if method == "contains"
            && args.len() == 1
            && let ExprKind::Range { start, end, .. } = &receiver.kind
            && let Some(at) = self.quick_infer_expr_ty(&args[0])
            && let Some(elem) = self.sema.types.deref_inner(at)
            && !self.sema.types.is_unsized(elem)
        {
            if let Some(s) = start.as_deref()
                && let Some(t) = self.unwrap_var_use(s, name, elem)
            {
                return Some(t);
            }
            if let Some(e) = end.as_deref()
                && let Some(t) = self.unwrap_var_use(e, name, elem)
            {
                return Some(t);
            }
        }
        if matches!(method, "or" | "or_else")
            && args.len() == 1
            && let ExprKind::MethodCall(__mc) = &receiver.kind
            && let MethodCallExpr {
                receiver: inner_r,
                method: inner_m,
                args: inner_a,
                ..
            } = __mc.as_ref()
            && inner_a.is_empty()
            && matches!(
                inner_m.as_str(),
                "pop" | "pop_front" | "pop_back" | "first" | "last"
            )
            && is_var_path(inner_r, name)
            && let Some(tgid) = self.hint_target_gid
            && matches!(
                self.sema.generic_types[tgid.0 as usize].name.as_str(),
                "Vec" | "VecDeque"
            )
        {
            let alt_opt_ty = if method == "or" {
                self.quick_infer_expr_ty(&args[0])
            } else if let ExprKind::Closure { params, body, .. } = &args[0].kind
                && params.is_empty()
            {
                self.quick_infer_expr_ty(body)
            } else {
                None
            };
            if let Some(opt_ty) = alt_opt_ty
                && let TypeKind::Enum(et) = self.sema.types.get(opt_ty).clone()
                && let Some(sv) = et
                    .variants
                    .iter()
                    .find(|v| v.name == "Some" && v.fields.len() == 1)
            {
                let mut elem_ty = sv.fields[0].ty;
                if matches!(inner_m.as_str(), "first" | "last") {
                    elem_ty = self.sema.types.deref_inner(elem_ty).unwrap_or(elem_ty);
                }
                if !self.sema.types.is_unsized(elem_ty)
                    && let Ok(cty) = self.sema.instantiate_generic_type_mono(
                        tgid,
                        vec![MonoArg::Type(elem_ty)],
                        expr.span,
                    )
                {
                    return Some(cty);
                }
            }
        }
        if is_var_path(receiver, name)
            && let Some(opt_gid) = self.hint_target_gid
            && Some(opt_gid) == self.sema.core_option_gid()
        {
            let (c_arg, by_ref) = match method {
                "and_then" | "map" | "is_some_and" => (args.first(), false),
                "filter" | "inspect" => (args.first(), true),
                "map_or" | "map_or_else" => (args.get(1), false),
                _ => (None, false),
            };
            if let Some(Expr {
                kind: ExprKind::Closure { params, body, .. },
                ..
            }) = c_arg
                && params.len() == 1
            {
                let pat_info = match &params[0].pat.kind {
                    PatKind::Ident {
                        name: pn,
                        subpat: None,
                        ..
                    } => Some((pn.as_str(), false)),
                    PatKind::Ref { inner, .. } => match &inner.kind {
                        PatKind::Ident {
                            name: pn,
                            subpat: None,
                            ..
                        } => Some((pn.as_str(), true)),
                        _ => None,
                    },
                    _ => None,
                };
                if let Some((pname, peeled_pat_ref)) = pat_info
                    && pname != name
                    && let Some(raw) = self.scan_expr_for_var_hint(pname, body)
                {
                    let inner = if by_ref && !peeled_pat_ref {
                        self.sema.types.deref_inner(raw).unwrap_or(raw)
                    } else {
                        raw
                    };
                    if !self.sema.types.is_unsized(inner)
                        && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                            opt_gid,
                            vec![MonoArg::Type(inner)],
                            expr.span,
                        )
                    {
                        return Some(ot);
                    }
                }
            }
        }
        if is_var_path(receiver, name) {
            // Infer generic builder receiver type from a method taking a closure whose
            // return type binds the builder's type parameter (e.g. `builder.add(|_| Dev::new())`).
            if let Some(tgid) = self.hint_target_gid
                && !args.is_empty()
                && args
                    .iter()
                    .any(|a| matches!(a.kind, ExprKind::Closure { .. }))
            {
                self.sema.sync_generic_impl_index();
                let cand_gis: Vec<(usize, usize)> = self
                    .sema
                    .generic_impl_by_gid_method
                    .get(&(tgid, String::from(method)))
                    .cloned()
                    .unwrap_or_default();
                for (gi, ii) in cand_gis {
                    let imp = self.sema.generic_impls[gi].clone();
                    let ItemKind::Fn(m_fdecl) = &imp.block.items[ii].kind else {
                        continue;
                    };
                    if imp.block.generics.is_empty()
                        || !matches!(m_fdecl.params.first(), Some(FnParam::SelfParam { .. }))
                    {
                        continue;
                    }
                    let typed_ps: Vec<&TypeExpr> = m_fdecl
                        .params
                        .iter()
                        .filter_map(|p| match p {
                            FnParam::Typed { ty, .. } => Some(ty),
                            _ => None,
                        })
                        .collect();
                    if typed_ps.len() != args.len() {
                        continue;
                    }
                    let mut m_all_gens = imp.block.generics.clone();
                    m_all_gens.extend(m_fdecl.generics.iter().cloned());
                    let mut m_inf_t = BTreeMap::new();
                    let mut m_inf_c = BTreeMap::new();
                    for (a, pte) in args.iter().zip(typed_ps.iter()) {
                        let ExprKind::Closure { body, .. } = &a.kind else {
                            continue;
                        };
                        let fn_ret_te = match &pte.kind {
                            TypeExprKind::ImplFn(fb) => fb.ret.as_deref(),
                            TypeExprKind::Path {
                                segs: psegs,
                                args: pargs,
                            } if psegs.len() == 1 && pargs.is_empty() => {
                                m_fdecl.generics.iter().find_map(|gp| match gp {
                                    GenericParam::Type(__tp)
                                        if let TypeGenericParam {
                                            name: fn_p,
                                            fn_bound: Some(fb),
                                            ..
                                        } = __tp.as_ref()
                                            && fn_p == &psegs[0] =>
                                    {
                                        fb.ret.as_deref()
                                    }
                                    _ => None,
                                })
                            }
                            _ => None,
                        };
                        let Some(fb_ret_te) = fn_ret_te else {
                            continue;
                        };
                        let cbody_ty = match &body.kind {
                            ExprKind::Block { block, .. } => {
                                let mark = self.hint_env.len();
                                for st in &block.stmts {
                                    if let StmtKind::Let(__ls) = &st.kind
                                        && let LetStmt { pat, ty, init, .. } = __ls.as_ref()
                                    {
                                        let bty = ty
                                            .as_ref()
                                            .filter(|te| !type_expr_has_infer(te))
                                            .and_then(|te| {
                                                self.sema
                                                    .resolve_type(te, self.mod_id, self.self_ty)
                                                    .ok()
                                            })
                                            .or_else(|| {
                                                init.as_ref()
                                                    .and_then(|ie| self.quick_infer_expr_ty(ie))
                                            });
                                        if let Some(bt) = bty {
                                            self.push_pat_hint_bindings(pat, bt, "");
                                        }
                                    }
                                }
                                let res = block
                                    .tail
                                    .as_deref()
                                    .and_then(|t| self.quick_infer_expr_ty(t));
                                self.hint_env.truncate(mark);
                                res
                            }
                            _ => self.quick_infer_expr_ty(body),
                        };
                        if let Some(cty) = cbody_ty {
                            self.sema.unify_type_expr(
                                fb_ret_te,
                                cty,
                                &m_all_gens,
                                &mut m_inf_t,
                                &mut m_inf_c,
                                imp.mod_id,
                                None,
                            );
                        }
                    }
                    if (!m_inf_t.is_empty() || !m_inf_c.is_empty())
                        && let Some(recv_ty) = self.try_resolve_under(
                            &imp.block.target,
                            imp.mod_id,
                            None,
                            None,
                            &m_inf_t,
                            &m_inf_c,
                        )
                    {
                        return Some(recv_ty);
                    }
                }
            }
            if method == "chars" && args.is_empty() && self.hint_target_gid.is_none() {
                return Some(TY_STR_REF);
            }
            let is_builtin_common = matches!(
                method,
                "parse"
                    | "len"
                    | "is_empty"
                    | "trim"
                    | "trim_start"
                    | "trim_end"
                    | "split"
                    | "rsplit"
                    | "split_once"
                    | "rsplit_once"
                    | "splitn"
                    | "rsplitn"
                    | "split_inclusive"
                    | "split_terminator"
                    | "rsplit_terminator"
                    | "starts_with"
                    | "ends_with"
                    | "strip_prefix"
                    | "strip_suffix"
                    | "contains"
                    | "find"
                    | "rfind"
                    | "replace"
                    | "repeat"
                    | "get"
                    | "get_mut"
                    | "iter"
                    | "iter_mut"
                    | "into_iter"
                    | "chars"
                    | "bytes"
                    | "as_bytes"
                    | "as_str"
                    | "as_slice"
                    | "to_string"
                    | "to_owned"
                    | "to_vec"
                    | "to_ascii_lowercase"
                    | "to_ascii_uppercase"
                    | "clone"
                    | "copied"
                    | "cloned"
                    | "into"
                    | "from"
                    | "map"
                    | "filter"
                    | "collect"
                    | "push"
                    | "pop"
                    | "insert"
                    | "remove"
                    | "clear"
                    | "first"
                    | "last"
            );
            if !is_builtin_common {
                self.sema.sync_generic_impl_index();
                self.sema.sync_traits_method_index();
                let mut uniq: Option<TypeId> = None;
                let mut multi =
                    self.sema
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
                                        )
                                )
                            })
                        })
                        || self
                            .sema
                            .traits_by_method_name
                            .get(method)
                            .is_some_and(|cands| {
                                cands.iter().any(|&(ti, ii)| {
                                    matches!(
                                        &self.sema.traits[ti].decl.items[ii],
                                        TraitItem::Fn(m)
                                            if matches!(
                                                m.params.first(),
                                                Some(FnParam::SelfParam { .. })
                                            )
                                    )
                                })
                            });
                if !multi && let Some(list) = self.sema.inherent_methods_by_name.get(method) {
                    for &(ity, fid) in list {
                        let sig = &self.sema.fn_sigs[fid.0 as usize];
                        if sig.self_param.is_some() && sig.params.len() == args.len() + 1 {
                            if uniq.is_some() {
                                multi = true;
                                break;
                            }
                            uniq = Some(ity);
                        }
                    }
                }
                if !multi && let Some(ity) = uniq {
                    return Some(ity);
                }
            }
            // Generic impl method whose first argument has type `Self` or `&Self`
            // (e.g. `s1.carrying_add(&Uint::select(&Uint::ZERO, &l0, ...), Limb::ZERO)`).
            if !is_builtin_common
                && !args.is_empty()
                && let Some(a0_ty) = self.quick_infer_expr_ty(&args[0])
            {
                let a0_inner = self.sema.types.deref_inner(a0_ty).unwrap_or(a0_ty);
                if matches!(
                    self.sema.types.get(a0_inner),
                    TypeKind::Struct(_) | TypeKind::Enum(_)
                ) && let Some((_, imp_subst, fdecl, _, imp_mod, _)) =
                    self.sema.find_generic_impl_method(a0_inner, method)
                    && fdecl.params.len() == args.len() + 1
                    && let Some(FnParam::Typed { ty: p1_te, .. }) = fdecl.params.get(1)
                    && let Some(p1_ty) = self.try_resolve_under(
                        p1_te,
                        imp_mod,
                        Some(a0_inner),
                        Some(&imp_subst),
                        &BTreeMap::new(),
                        &BTreeMap::new(),
                    )
                    && (p1_ty == a0_ty || self.sema.types.deref_inner(p1_ty) == Some(a0_inner))
                {
                    return Some(a0_inner);
                }
            }
            // Unique in-scope generic trait method on a `&dyn Trait<...>` receiver
            // (e.g. `resolver.dyn_resolve(self, resource, input).await`).
            if !is_builtin_common && self.hint_target_gid.is_none() {
                self.sema.sync_generic_impl_index();
                let has_inherent = self
                    .sema
                    .inherent_methods_by_name
                    .get(method)
                    .is_some_and(|v| !v.is_empty())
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
                                        )
                                )
                            })
                        });
                let mut cand_trait: Option<(TraitId, FnDecl, usize)> = None;
                let mut multi_trait = has_inherent;
                if !multi_trait {
                    self.sema.sync_traits_method_index();
                    let t_cands: Vec<(usize, usize)> = self
                        .sema
                        .traits_by_method_name
                        .get(method)
                        .cloned()
                        .unwrap_or_default();
                    for (ti, ii) in t_cands {
                        let td = &self.sema.traits[ti];
                        if td.decl.generics.is_empty() {
                            continue;
                        }
                        let tid = TraitId(ti as u32);
                        let in_scope = td.mod_id == self.mod_id
                            || self.sema.modules[self.mod_id]
                                .traits
                                .values()
                                .any(|&t| t == tid);
                        if !in_scope {
                            continue;
                        }
                        if let TraitItem::Fn(dm) = &td.decl.items[ii]
                            && dm.params.len() == args.len() + 1
                            && dm.generics.is_empty()
                            && matches!(
                                dm.params.first(),
                                Some(FnParam::SelfParam { is_ref: true, .. })
                            )
                        {
                            if cand_trait.is_some() {
                                multi_trait = true;
                                break;
                            }
                            cand_trait = Some((tid, dm.clone(), td.mod_id));
                        }
                    }
                }
                if !multi_trait && let Some((tid, dm, tmod)) = cand_trait {
                    let (tname, tgens) = {
                        let tr = &self.sema.traits[tid.0 as usize];
                        (tr.decl.name.clone(), tr.decl.generics.clone())
                    };
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    for (p, a) in dm.params.iter().skip(1).zip(args.iter()) {
                        if let FnParam::Typed { ty: pte, .. } = p
                            && let Some(at) = self.quick_infer_expr_ty(a)
                        {
                            self.sema.unify_type_expr(
                                pte, at, &tgens, &mut inf_t, &mut inf_c, tmod, None,
                            );
                        }
                    }
                    if !self.is_inferring_ret
                        && let Some(ref ret_te) = dm.ret
                    {
                        fn extract_async_output(te: &TypeExpr) -> &TypeExpr {
                            if let TypeExprKind::Path { segs, args } = &te.kind
                                && matches!(segs.last().map(String::as_str), Some("Pin" | "Box"))
                                && let Some(GenericArg::Type(inner)) = args.first()
                            {
                                return extract_async_output(inner);
                            }
                            if let TypeExprKind::DynTrait(__dt) = &te.kind
                                && let DynTraitTypeExpr { assoc_bindings, .. } = __dt.as_ref()
                                && let Some((_, out_te)) =
                                    assoc_bindings.iter().find(|(k, _)| k == "Output")
                            {
                                return out_te;
                            }
                            te
                        }
                        let out_te = extract_async_output(ret_te);
                        self.sema.unify_type_expr(
                            out_te,
                            self.ret_ty,
                            &tgens,
                            &mut inf_t,
                            &mut inf_c,
                            tmod,
                            None,
                        );
                    }
                    let mut dt_args = Vec::new();
                    let mut all_ok = true;
                    for gp in &tgens {
                        if let GenericParam::Type(__tp) = gp
                            && let TypeGenericParam { name: gname, .. } = __tp.as_ref()
                        {
                            if let Some(&t) = inf_t.get(gname) {
                                dt_args.push(t);
                            } else {
                                all_ok = false;
                                break;
                            }
                        }
                    }
                    if all_ok {
                        let dyn_ty = self.sema.types.intern_dyn_trait(DynTraitType {
                            trait_id: tid.0 as usize,
                            name: tname,
                            type_args: dt_args,
                            assoc_bindings: Vec::new(),
                            fn_sig: None,
                        });
                        return Some(self.sema.types.intern_ref(false, dyn_ty));
                    }
                }
            }
        }
        self.scan_expr_for_var_hint(name, receiver)
    }
}
