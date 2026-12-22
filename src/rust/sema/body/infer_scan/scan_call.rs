//! Call-expression forward variable-hint scanning.

use super::*;

impl<'a> BodyChecker<'a> {
    #[inline(never)]
    pub(super) fn scan_call_var_hint(
        &mut self,
        name: &str,
        callee: &Expr,
        args: &[Expr],
    ) -> Option<TypeId> {
        let is_local_fn_val = matches!(
            &callee.kind,
            ExprKind::Path { segs, args: __pa } if segs.len() == 1
                && __pa.parent_ty_args().is_empty()
                && __pa.ty_args().is_empty()
                && (self.lookup_local(&segs[0]).is_some()
                    || self.hint_env.get(&segs[0]).is_some())
        );
        if (!matches!(
            callee.kind,
            ExprKind::Path { .. } | ExprKind::QualifiedPath(_)
        ) || is_local_fn_val)
            && let Some(cty) = self.quick_infer_expr_ty(callee)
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
            let fn_params: Option<Vec<TypeId>> = match self.sema.types.get(cinner).clone() {
                TypeKind::FnPtr(fp) => Some(fp.params),
                TypeKind::DynTrait(dt) => dt.fn_sig.map(|(ps, _)| ps),
                _ => self.sema.closures.get(&cinner).map(|c| c.params.clone()),
            };
            if let Some(params) = fn_params {
                for (a, &pt) in args.iter().zip(params.iter()) {
                    if pt != TY_NEVER
                        && let Some(t) = self.unwrap_var_use(a, name, pt)
                    {
                        return Some(t);
                    }
                }
            }
        }
        if let ExprKind::QualifiedPath(__qe) = &callee.kind
            && let QualifiedPathExpr {
                self_ty: ty,
                trait_path,
                trait_args,
                item,
                ..
            } = __qe.as_ref()
            && !args.is_empty()
            && !type_expr_has_infer(ty)
            && let Ok(self_ty) = self.sema.resolve_type(ty, self.mod_id, self.self_ty)
        {
            if trait_path.is_none()
                && args.len() == 1
                && matches!(
                    item.as_str(),
                    "from_be_bytes" | "from_le_bytes" | "from_ne_bytes"
                )
                && self.sema.types.is_numeric(self_ty)
            {
                let nb = self.sema.types.size_of(self_ty);
                let arr_ty = self.sema.types.intern_array(TY_U8, nb);
                if let Some(t) = self.unwrap_var_use(&args[0], name, arr_ty) {
                    return Some(t);
                }
            }
            if trait_path.is_none()
                && let Some(fid) = self.sema.get_inherent_method(self_ty, item)
            {
                let params = self.sema.fn_sigs[fid.0 as usize].params.clone();
                for (a, &pt) in args.iter().zip(params.iter()) {
                    if let Some(t) = self.unwrap_var_use(a, name, pt) {
                        return Some(t);
                    }
                }
            }
            let req_tid = trait_path
                .as_ref()
                .and_then(|tp| self.sema.resolve_trait_path(tp, self.mod_id));
            let resolved_targs: Vec<TypeId> = trait_args
                .iter()
                .filter_map(|ga| match ga {
                    GenericArg::Type(te) if !type_expr_has_infer(te) => {
                        self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                    }
                    _ => None,
                })
                .collect();
            let found = if !resolved_targs.is_empty() {
                self.sema.find_trait_impl_method_with_trait_args(
                    self_ty,
                    item,
                    req_tid,
                    &resolved_targs,
                )
            } else {
                self.sema.find_trait_impl_method(self_ty, item, req_tid)
            };
            if let Some((_, imp_subst, fdecl, _, fn_mod, _)) = found {
                for (a, fp) in args.iter().zip(fdecl.params.iter()) {
                    let pt_opt = match fp {
                        FnParam::SelfParam { is_ref, is_mut, .. } => Some(if *is_ref {
                            self.sema.types.intern_ref(*is_mut, self_ty)
                        } else {
                            self_ty
                        }),
                        FnParam::Typed { ty: pte, .. } => self.try_resolve_under(
                            pte,
                            fn_mod,
                            Some(self_ty),
                            Some(&imp_subst),
                            &BTreeMap::new(),
                            &BTreeMap::new(),
                        ),
                    };
                    if let Some(pt) = pt_opt
                        && let Some(t) = self.unwrap_var_use(a, name, pt)
                    {
                        return Some(t);
                    }
                }
            }
        }
        if let ExprKind::Path { segs, args: __pa } = &callee.kind {
            let parent_ty_args = __pa.parent_ty_args();
            let ty_args = __pa.ty_args();
            if segs.len() >= 2
                && parent_ty_args.is_empty()
                && !args.is_empty()
                && !is_var_path(&args[0], name)
                && let Some(gid) = self
                    .sema
                    .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                && let Some(a0_ty) = self.quick_infer_expr_ty(&args[0])
            {
                let owner_ty = self.sema.types.deref_inner(a0_ty).unwrap_or(a0_ty);
                if self
                    .sema
                    .mono_type_origin
                    .get(&owner_ty)
                    .is_some_and(|&(og, _)| {
                        self.unwrap_generic_type_alias(og) == self.unwrap_generic_type_alias(gid)
                    })
                {
                    let mname = segs.last().unwrap();
                    if let Some(fid) = self.sema.get_inherent_method(owner_ty, mname) {
                        let params = self.sema.fn_sigs[fid.0 as usize].params.clone();
                        for (a, &pt) in args.iter().skip(1).zip(params.iter().skip(1)) {
                            if let Some(t) = self.unwrap_var_use(a, name, pt)
                                && !matches!(self.sema.types.get(t), TypeKind::DynTrait(_))
                            {
                                return Some(t);
                            }
                        }
                    } else if let Some((_, imp_subst, fdecl, _, fn_mod, _)) =
                        self.sema.find_generic_impl_method(owner_ty, mname)
                    {
                        let non_self_params: Vec<&TypeExpr> = fdecl
                            .params
                            .iter()
                            .filter_map(|p| match p {
                                FnParam::Typed { pat, ty, .. }
                                    if !matches!(&pat.kind, PatKind::Ident { name: pn, .. } if pn == "self") =>
                                {
                                    Some(ty)
                                }
                                _ => None,
                            })
                            .collect();
                        for (a, pte) in args.iter().skip(1).zip(non_self_params.iter()) {
                            if let Some(pt) = self.try_resolve_under(
                                pte,
                                fn_mod,
                                Some(owner_ty),
                                Some(&imp_subst),
                                &BTreeMap::new(),
                                &BTreeMap::new(),
                            ) && let Some(t) = self.unwrap_var_use(a, name, pt)
                                && !matches!(self.sema.types.get(t), TypeKind::DynTrait(_))
                            {
                                return Some(t);
                            }
                        }
                    }
                }
            }
            if segs.len() >= 2
                && !parent_ty_args.is_empty()
                && !parent_ty_args
                    .iter()
                    .any(|ga| matches!(ga, GenericArg::Type(t) if type_expr_has_infer(t)))
                && let Some(gid) = self
                    .sema
                    .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                && let Ok(owner_ty) = self.sema.instantiate_generic_type(
                    gid,
                    parent_ty_args,
                    self.mod_id,
                    self.self_ty,
                    callee.span,
                )
            {
                let mname = segs.last().unwrap();
                if let Some(fid) = self.sema.get_inherent_method(owner_ty, mname) {
                    let params = self.sema.fn_sigs[fid.0 as usize].params.clone();
                    for (a, &pt) in args.iter().zip(params.iter()) {
                        if let Some(t) = self.unwrap_var_use(a, name, pt)
                            && !matches!(self.sema.types.get(t), TypeKind::DynTrait(_))
                        {
                            return Some(t);
                        }
                    }
                } else if let Some((imp_idx, mut imp_subst, fdecl, _fattrs, fn_mod, _fn_file)) =
                    self.sema
                        .find_generic_impl_method(owner_ty, mname)
                        .map(|(i, s, f, a, m, fi)| (Some(i), s, f, a, m, fi, false))
                        .or_else(|| {
                            self.sema
                                .find_trait_impl_method(owner_ty, mname, None)
                                .map(|(i, s, f, a, m, fi)| (Some(i), s, f, a, m, fi, true))
                        })
                        .map(|(i, s, f, a, m, fi, is_tr)| ((i, is_tr), s, f, a, m, fi))
                {
                    // Propagate `where` trait bounds from the matched trait impl (e.g.
                    // `impl<T, U, E, F, R> FieldDecode<(T, U), R> for PairEncoder<E, F> where E: FieldDecode<T, R>, F: FieldDecode<U, R>`)
                    // using the caller's known `ty_trait_bound_hints`.
                    if let (Some(ti_idx), true) = imp_idx
                        && !imp_subst.trait_header_bound
                    {
                        let (ti_mod, ti_gens, ti_wtb, ti_tgt_args, ti_trait_id, ti_targs, ti_span) = {
                            let ti = &self.sema.trait_impls[ti_idx];
                            let tgt_args = match &ti.block.target.kind {
                                TypeExprKind::Path { args, .. } => args.to_vec(),
                                _ => Vec::new(),
                            };
                            let targs = ti
                                .block
                                .trait_path
                                .as_ref()
                                .map_or_else(Vec::new, |(_, a)| a.clone());
                            (
                                ti.mod_id,
                                ti.block.generics.clone(),
                                ti.block.where_trait_bounds.clone(),
                                tgt_args,
                                ti.trait_id,
                                targs,
                                ti.block.span,
                            )
                        };
                        let mut param_arg_names: BTreeMap<String, String> = BTreeMap::new();
                        for (tga, pga) in ti_tgt_args.iter().zip(parent_ty_args.iter()) {
                            if let (
                                GenericArg::Type(TypeExpr {
                                    kind: TypeExprKind::Path { segs: ts, args: ta },
                                    ..
                                }),
                                GenericArg::Type(TypeExpr {
                                    kind: TypeExprKind::Path { segs: ps, args: pa },
                                    ..
                                }),
                            ) = (tga, pga)
                                && ts.len() == 1
                                && ta.is_empty()
                                && ps.len() == 1
                                && pa.is_empty()
                            {
                                param_arg_names.insert(ts[0].clone(), ps[0].clone());
                            }
                        }
                        let mut all_bounds: Vec<(TypeExpr, Vec<String>, Vec<GenericArg>)> =
                            Vec::new();
                        for gp in &ti_gens {
                            if let GenericParam::Type(__tp) = gp
                                && let TypeGenericParam {
                                    name: gname,
                                    trait_bound_args,
                                    ..
                                } = __tp.as_ref()
                            {
                                for (tpath, targs) in trait_bound_args {
                                    if !targs.is_empty() {
                                        all_bounds.push((
                                            TypeExpr {
                                                kind: TypeExprKind::Path {
                                                    segs: vec![gname.clone()],
                                                    args: ThinVec::new(),
                                                },
                                                span: Span::DUMMY,
                                            },
                                            tpath.clone(),
                                            targs.clone(),
                                        ));
                                    }
                                }
                            }
                        }
                        all_bounds.extend(ti_wtb);
                        if !all_bounds.is_empty() {
                            let mut inf_t = imp_subst.types.clone();
                            let mut inf_c = imp_subst.consts.clone();
                            for (lhs_te, tpath, targs) in &all_bounds {
                                if targs.is_empty() {
                                    continue;
                                }
                                let Some(btid) = self.sema.resolve_trait_path(tpath, ti_mod) else {
                                    continue;
                                };
                                let Some(lhs_ty) = self.try_resolve_under(
                                    lhs_te,
                                    ti_mod,
                                    Some(owner_ty),
                                    None,
                                    &inf_t,
                                    &inf_c,
                                ) else {
                                    continue;
                                };
                                let caller_param_hints = match &lhs_te.kind {
                                    TypeExprKind::Path { segs, args }
                                        if segs.len() == 1 && args.is_empty() =>
                                    {
                                        param_arg_names.get(&segs[0]).and_then(|cp| {
                                            self.sema
                                                .subst_stack
                                                .last()
                                                .and_then(|s| s.trait_bound_args.get(cp))
                                                .cloned()
                                        })
                                    }
                                    _ => None,
                                };
                                let thints_opt = caller_param_hints
                                    .or_else(|| self.ty_trait_bound_hints.get(&lhs_ty).cloned());
                                if let Some(thints) = thints_opt {
                                    for (htid, hargs) in &thints {
                                        if *htid != btid || hargs.len() != targs.len() {
                                            continue;
                                        }
                                        let compat =
                                            targs.iter().zip(hargs.iter()).all(|(ga, &ht)| {
                                                let GenericArg::Type(te) = ga else {
                                                    return true;
                                                };
                                                match self.try_resolve_under(
                                                    te,
                                                    ti_mod,
                                                    Some(owner_ty),
                                                    None,
                                                    &inf_t,
                                                    &inf_c,
                                                ) {
                                                    Some(rt) => rt == ht,
                                                    None => true,
                                                }
                                            });
                                        if compat {
                                            for (ga, &ht) in targs.iter().zip(hargs.iter()) {
                                                if let GenericArg::Type(te) = ga {
                                                    self.sema.unify_type_expr(
                                                        te,
                                                        ht,
                                                        &ti_gens,
                                                        &mut inf_t,
                                                        &mut inf_c,
                                                        ti_mod,
                                                        Some(owner_ty),
                                                    );
                                                }
                                            }
                                            break;
                                        }
                                    }
                                }
                            }
                            imp_subst.types = inf_t;
                            imp_subst.consts = inf_c;
                            let is_default = self.sema.trait_impl_uses_default_method(
                                &self.sema.trait_impls[ti_idx],
                                mname,
                            );
                            if is_default {
                                self.sema.bind_trait_impl_header_type_args_ex(
                                    &ti_gens,
                                    ti_trait_id,
                                    &ti_targs,
                                    ti_mod,
                                    ti_span,
                                    owner_ty,
                                    &mut imp_subst,
                                    true,
                                );
                            }
                        }
                    }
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
                    if !fdecl.generics.is_empty() && !ty_args.is_empty() {
                        let mut ta_i = 0usize;
                        for gp in &fdecl.generics {
                            if let GenericParam::Type(__tp) = gp
                                && let TypeGenericParam { name: gname, .. } = __tp.as_ref()
                            {
                                while ta_i < ty_args.len()
                                    && !matches!(ty_args[ta_i], GenericArg::Type(_))
                                {
                                    ta_i += 1;
                                }
                                if let Some(GenericArg::Type(te)) = ty_args.get(ta_i) {
                                    if !type_expr_has_infer(te)
                                        && let Ok(rt) =
                                            self.sema.resolve_type(te, self.mod_id, self.self_ty)
                                    {
                                        imp_subst.types.insert(gname.clone(), rt);
                                    }
                                    ta_i += 1;
                                }
                            }
                        }
                    }
                    self.sema.push_subst(imp_subst);
                    let mut found = None;
                    for (a, pte) in args.iter().zip(typed_params.iter()) {
                        if !type_expr_has_infer(pte)
                            && let Ok(pt) = self.sema.resolve_type(pte, fn_mod, Some(owner_ty))
                            && let Some(t) = self.unwrap_var_use(a, name, pt)
                            && !matches!(self.sema.types.get(t), TypeKind::DynTrait(_))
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
            if segs.len() == 1
                && ty_args.is_empty()
                && let Some(lty) = self
                    .hint_env
                    .get(&segs[0])
                    .flatten()
                    .or_else(|| self.capturable_var_ty(&segs[0]))
            {
                let mut derefed = lty;
                for _ in 0..4 {
                    if let Some(d) = self
                        .sema
                        .types
                        .deref_inner(derefed)
                        .or_else(|| self.sema.box_inner_ty(derefed))
                        .or_else(|| self.sema.rc_inner_ty(derefed))
                    {
                        derefed = d;
                    } else {
                        break;
                    }
                }
                if let Some(cinfo) = self.sema.closures.get(&derefed).cloned() {
                    for (a, &pt) in args.iter().zip(cinfo.params.iter()) {
                        if let Some(t) = self.unwrap_var_use(a, name, pt) {
                            return Some(t);
                        }
                    }
                } else if let TypeKind::FnPtr(fp) = self.sema.types.get(derefed).clone() {
                    for (a, &pt) in args.iter().zip(fp.params.iter()) {
                        if pt != TY_NEVER
                            && let Some(t) = self.unwrap_var_use(a, name, pt)
                        {
                            return Some(t);
                        }
                    }
                } else if let TypeKind::DynTrait(dt) = self.sema.types.get(derefed).clone()
                    && let Some((ref dparams, _)) = dt.fn_sig
                {
                    for (a, &pt) in args.iter().zip(dparams.iter()) {
                        if let Some(t) = self.unwrap_var_use(a, name, pt) {
                            return Some(t);
                        }
                    }
                }
            }
            if args.len() == 1
                && segs.last().map(String::as_str) == Some("transmute")
                && ty_args.len() == 2
                && let GenericArg::Type(src_te) = &ty_args[0]
                && !type_expr_has_infer(src_te)
                && let Ok(src_ty) = self.sema.resolve_type(src_te, self.mod_id, self.self_ty)
                && let Some(t) = self.unwrap_var_use(&args[0], name, src_ty)
            {
                return Some(t);
            }
            if args.len() == 2
                && segs.last().map(String::as_str) == Some("swap")
                && segs.len() >= 2
                && segs[segs.len() - 2] == "mem"
            {
                let arg_is_bound_local = |this: &Self, e: &Expr| -> bool {
                    let mut inner = match &e.kind {
                        ExprKind::Unary {
                            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                            expr,
                        } => expr.as_ref(),
                        _ => e,
                    };
                    while let ExprKind::Index { base, .. } = &inner.kind {
                        inner = base.as_ref();
                    }
                    if let ExprKind::Path { segs, args: __pa } = &inner.kind
                        && segs.len() == 1
                        && __pa.parent_ty_args().is_empty()
                        && __pa.ty_args().is_empty()
                    {
                        this.lookup_local(&segs[0]).is_some()
                            || this.hint_env.get(&segs[0]).flatten().is_some()
                    } else {
                        false
                    }
                };
                if expr_mentions_ident(&args[0], name)
                    && !expr_mentions_ident(&args[1], name)
                    && arg_is_bound_local(self, &args[1])
                    && let Some(ot) = self.quick_infer_expr_ty_ex(&args[1], false)
                    && let Some(t) = self.unwrap_var_use(&args[0], name, ot)
                {
                    return Some(t);
                }
                if expr_mentions_ident(&args[1], name)
                    && !expr_mentions_ident(&args[0], name)
                    && arg_is_bound_local(self, &args[0])
                    && let Some(ot) = self.quick_infer_expr_ty_ex(&args[0], false)
                    && let Some(t) = self.unwrap_var_use(&args[1], name, ot)
                {
                    return Some(t);
                }
            }
            if segs.len() == 2
                && args.len() == 1
                && matches!(
                    segs[1].as_str(),
                    "from_be_bytes" | "from_le_bytes" | "from_ne_bytes"
                )
            {
                let byte_len: Option<u64> = match segs[0].as_str() {
                    "u8" | "i8" => Some(1),
                    "u16" | "i16" => Some(2),
                    "u32" | "i32" | "f32" => Some(4),
                    "u64" | "i64" | "f64" | "usize" | "isize" => Some(8),
                    "u128" | "i128" => Some(16),
                    _ => None,
                };
                if let Some(n) = byte_len {
                    let arr_ty = self.sema.types.intern_array(TY_U8, n);
                    if let Some(t) = self.unwrap_var_use(&args[0], name, arr_ty) {
                        return Some(t);
                    }
                }
            }
            if segs.len() == 2
                && !args.is_empty()
                && let Some(prim_ty) = crate::rust::sema::resolve::primitive_type(&segs[0])
                && matches!(
                    segs[1].as_str(),
                    "to_le_bytes"
                        | "to_be_bytes"
                        | "to_ne_bytes"
                        | "swap_bytes"
                        | "reverse_bits"
                        | "count_ones"
                        | "count_zeros"
                        | "leading_zeros"
                        | "trailing_zeros"
                        | "leading_ones"
                        | "trailing_ones"
                        | "to_bits"
                        | "to_le"
                        | "to_be"
                        | "from_le"
                        | "from_be"
                        | "abs"
                        | "signum"
                        | "is_power_of_two"
                        | "next_power_of_two"
                        | "wrapping_add"
                        | "wrapping_sub"
                        | "wrapping_mul"
                        | "wrapping_div"
                        | "wrapping_rem"
                        | "wrapping_neg"
                        | "saturating_add"
                        | "saturating_sub"
                        | "saturating_mul"
                        | "checked_add"
                        | "checked_sub"
                        | "checked_mul"
                        | "checked_div"
                        | "checked_rem"
                        | "overflowing_add"
                        | "overflowing_sub"
                        | "overflowing_mul"
                        | "min"
                        | "max"
                        | "clamp"
                )
            {
                if let Some(t) = self.unwrap_var_use(&args[0], name, prim_ty) {
                    return Some(t);
                }
                if args.len() >= 2
                    && matches!(
                        segs[1].as_str(),
                        "wrapping_add"
                            | "wrapping_sub"
                            | "wrapping_mul"
                            | "wrapping_div"
                            | "wrapping_rem"
                            | "saturating_add"
                            | "saturating_sub"
                            | "saturating_mul"
                            | "checked_add"
                            | "checked_sub"
                            | "checked_mul"
                            | "checked_div"
                            | "checked_rem"
                            | "overflowing_add"
                            | "overflowing_sub"
                            | "overflowing_mul"
                            | "min"
                            | "max"
                            | "clamp"
                    )
                {
                    for a in &args[1..] {
                        if let Some(t) = self.unwrap_var_use(a, name, prim_ty) {
                            return Some(t);
                        }
                    }
                }
            }
            let shadowed_by_local = segs.len() == 1
                && (self.hint_env.get(&segs[0]).is_some() || self.lookup_local(&segs[0]).is_some());
            if segs.len() >= 2
                && let Some(gid) = self
                    .sema
                    .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                && let Some(mname) = segs.last()
            {
                let base_gid = self.unwrap_generic_type_alias(gid);
                if let Some(cands) = self.sema.inherent_methods_by_name.get(mname.as_str()) {
                    let mut matched_fid: Option<crate::rust::hir::FnId> = None;
                    let mut ambiguous = false;
                    for &(ty, fid) in cands {
                        if self
                            .sema
                            .mono_type_origin
                            .get(&ty)
                            .is_some_and(|(g, _)| *g == base_gid)
                        {
                            let sig = &self.sema.fn_sigs[fid.0 as usize];
                            if sig.self_param.is_none() && sig.params.len() == args.len() {
                                if matched_fid.is_some() {
                                    ambiguous = true;
                                    break;
                                }
                                matched_fid = Some(fid);
                            }
                        }
                    }
                    if !ambiguous && let Some(fid) = matched_fid {
                        let params = self.sema.fn_sigs[fid.0 as usize].params.clone();
                        for (a, &pt) in args.iter().zip(params.iter()) {
                            if let Some(t) = self.unwrap_var_use(a, name, pt)
                                && !matches!(self.sema.types.get(t), TypeKind::DynTrait(_))
                            {
                                return Some(t);
                            }
                        }
                    }
                }
                self.sema.sync_generic_impl_index();
                if let Some(imp_idxs) = self.sema.generic_impls_by_gid.get(&base_gid).cloned() {
                    let mut matched_imp: Option<(usize, usize, Vec<GenericParam>, FnDecl)> = None;
                    let mut ambiguous = false;
                    for imp_idx in imp_idxs {
                        let imp = &self.sema.generic_impls[imp_idx];
                        for it in &imp.block.items {
                            if let ItemKind::Fn(fd) = &it.kind
                                && fd.name == *mname
                                && !matches!(fd.params.first(), Some(FnParam::SelfParam { .. }))
                                && fd.params.len() == args.len()
                            {
                                if matched_imp.is_some() {
                                    ambiguous = true;
                                    break;
                                }
                                matched_imp = Some((
                                    imp_idx,
                                    imp.mod_id,
                                    imp.block.generics.clone(),
                                    fd.as_ref().clone(),
                                ));
                            }
                        }
                        if ambiguous {
                            break;
                        }
                    }
                    if !ambiguous
                        && let Some((_imp_idx, imp_mod, imp_generics, fdecl)) = matched_imp
                    {
                        let mut inf_types: BTreeMap<String, TypeId> = BTreeMap::new();
                        let mut inf_consts: BTreeMap<String, (i128, TypeId)> = BTreeMap::new();
                        let ii_tid = self.sema.core_trait_id("iter", "IntoIterator");
                        let it_tid = self.sema.core_trait_id("iter", "Iterator");
                        for (j, (aj, pj)) in args.iter().zip(fdecl.params.iter()).enumerate() {
                            if expr_mentions_ident(aj, name) {
                                continue;
                            }
                            let FnParam::Typed { ty: pte, .. } = pj else {
                                continue;
                            };
                            let Some(aj_ty) = self.quick_infer_expr_ty(aj) else {
                                continue;
                            };
                            let _ = j;
                            self.sema.unify_type_expr(
                                pte,
                                aj_ty,
                                &imp_generics,
                                &mut inf_types,
                                &mut inf_consts,
                                imp_mod,
                                None,
                            );
                            if let TypeExprKind::Path {
                                segs: psegs,
                                args: pargs,
                            } = &pte.kind
                                && psegs.len() == 1
                                && pargs.is_empty()
                                && let Some(GenericParam::Type(__tp)) =
                                    fdecl.generics.iter().find(|gp| {
                                        matches!(gp, GenericParam::Type(__tp1) if { let TypeGenericParam { name: gn, .. } = __tp1.as_ref(); gn == &psegs[0] })
                                    }) && let TypeGenericParam { assoc_bounds, .. } = __tp.as_ref()
                            {
                                let p_name = &psegs[0];
                                let item_te_opt = assoc_bounds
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
                                    .find_map(|(tp, an, at)| {
                                        (matches!(
                                            tp.last().map(String::as_str),
                                            Some("IntoIterator" | "Iterator")
                                        ) && an == "Item")
                                            .then_some(at)
                                    });
                                if let Some(item_te) = item_te_opt {
                                    let elem_ty = self
                                        .sema
                                        .vec_elem_ty(aj_ty)
                                        .or_else(|| match self.sema.types.get(aj_ty) {
                                            TypeKind::Array { elem, .. }
                                            | TypeKind::Slice(elem) => Some(*elem),
                                            _ => None,
                                        })
                                        .or_else(|| {
                                            ii_tid.and_then(|tid| {
                                                self.sema.resolve_assoc_type(
                                                    aj_ty,
                                                    Some(tid),
                                                    "Item",
                                                )
                                            })
                                        })
                                        .or_else(|| {
                                            it_tid.and_then(|tid| {
                                                self.sema.resolve_assoc_type(
                                                    aj_ty,
                                                    Some(tid),
                                                    "Item",
                                                )
                                            })
                                        });
                                    if let Some(et) = elem_ty {
                                        self.sema.unify_type_expr(
                                            item_te,
                                            et,
                                            &imp_generics,
                                            &mut inf_types,
                                            &mut inf_consts,
                                            imp_mod,
                                            None,
                                        );
                                    }
                                }
                            }
                        }
                        // Also seed missing generic params (e.g. `T` in `Picker::new(columns, 1, [], (), ...)`)
                        // from the target variable's own array initializer `[PickerColumn::new("k", |item: &T, _| ...)]`.
                        if let Some(init_e) = self.closure_local_inits.get(name).cloned()
                            && let ExprKind::Array(es) = &init_e.kind
                            && let Some(Expr {
                                kind:
                                    ExprKind::Call {
                                        callee: ec,
                                        args: eargs,
                                    },
                                ..
                            }) = es.first()
                            && let ExprKind::Path { segs: esegs, .. } = &ec.kind
                            && esegs.len() >= 2
                        {
                            for (ai, pi) in args.iter().zip(fdecl.params.iter()) {
                                if !is_var_path(ai, name) {
                                    continue;
                                }
                                let FnParam::Typed { ty: pte, .. } = pi else {
                                    continue;
                                };
                                let TypeExprKind::Path {
                                    segs: psegs,
                                    args: pargs,
                                } = &pte.kind
                                else {
                                    continue;
                                };
                                if psegs.len() != 1 || !pargs.is_empty() {
                                    continue;
                                }
                                let Some(item_te) = fdecl.generics.iter().find_map(|gp| {
                                    let GenericParam::Type(__tp) = gp else {
                                        return None;
                                    };
                                    let TypeGenericParam {
                                        name: gn,
                                        assoc_bounds,
                                        ..
                                    } = __tp.as_ref();
                                    (gn == &psegs[0]).then(|| {
                                        assoc_bounds.iter().find_map(|(tp, an, ate)| {
                                            (matches!(
                                                tp.last().map(String::as_str),
                                                Some("IntoIterator" | "Iterator")
                                            ) && an == "Item")
                                                .then_some(ate)
                                        })
                                    })?
                                }) else {
                                    continue;
                                };
                                let TypeExprKind::Path {
                                    segs: isegs,
                                    args: iargs,
                                } = &item_te.kind
                                else {
                                    continue;
                                };
                                if let Some(elem_gid) = self
                                    .sema
                                    .resolve_generic_type_path(isegs, imp_mod)
                                    .map(|g| self.unwrap_generic_type_alias(g))
                                    && let Some((_, eimp, efdecl, _)) =
                                        self.sema.find_generic_impl_for_type_template(
                                            elem_gid,
                                            esegs.last().unwrap(),
                                        )
                                {
                                    let etyped_ps: Vec<&TypeExpr> = efdecl
                                        .params
                                        .iter()
                                        .filter_map(|p| match p {
                                            FnParam::Typed { ty, .. } => Some(ty),
                                            _ => None,
                                        })
                                        .collect();
                                    let mut einf_t = BTreeMap::new();
                                    let mut einf_c = BTreeMap::new();
                                    for (ea, epte) in eargs.iter().zip(etyped_ps.iter()) {
                                        if let ExprKind::Closure { params: ecp, .. } = &ea.kind {
                                            let (eumod, exp_epte) = self
                                                .expand_type_alias_for_unify(
                                                    eimp.mod_id,
                                                    (*epte).clone(),
                                                );
                                            if let TypeExprKind::FnPtr(__fp) = &exp_epte.kind
                                                && let FnPtrTypeExpr { params: efps, .. } =
                                                    __fp.as_ref()
                                            {
                                                for (cp, fpt) in ecp.iter().zip(efps.iter()) {
                                                    if let Some(c_te) = &cp.ty
                                                        && !type_expr_has_infer(c_te)
                                                        && let Ok(cty) = self.sema.resolve_type(
                                                            c_te,
                                                            self.mod_id,
                                                            self.self_ty,
                                                        )
                                                    {
                                                        self.sema.unify_type_expr(
                                                            fpt,
                                                            cty,
                                                            &eimp.block.generics,
                                                            &mut einf_t,
                                                            &mut einf_c,
                                                            eumod,
                                                            None,
                                                        );
                                                    }
                                                }
                                            }
                                        }
                                    }
                                    for (egp, iga) in eimp.block.generics.iter().zip(iargs.iter()) {
                                        if let (GenericParam::Type(__tp), GenericArg::Type(ite)) =
                                            (egp, iga)
                                            && let TypeGenericParam { name: egn, .. } =
                                                __tp.as_ref()
                                            && let Some(&cty) = einf_t.get(egn)
                                        {
                                            self.sema.unify_type_expr(
                                                ite,
                                                cty,
                                                &imp_generics,
                                                &mut inf_types,
                                                &mut inf_consts,
                                                imp_mod,
                                                None,
                                            );
                                        }
                                    }
                                }
                            }
                        }
                        let mut sub = SubstEnv::default();
                        for (k, v) in inf_types {
                            sub.types.insert(k, v);
                        }
                        for (k, v) in inf_consts {
                            sub.consts.insert(k, v);
                        }
                        self.sema.push_subst(sub);
                        let mut found = None;
                        for (ai, pi) in args.iter().zip(fdecl.params.iter()) {
                            if !expr_mentions_ident(ai, name) {
                                continue;
                            }
                            let FnParam::Typed { ty: pte, .. } = pi else {
                                continue;
                            };
                            if !type_expr_has_infer(pte)
                                && let Ok(pt) = self.sema.resolve_type(pte, imp_mod, None)
                                && let Some(t) = self.unwrap_var_use(ai, name, pt)
                                && !matches!(self.sema.types.get(t), TypeKind::DynTrait(_))
                            {
                                found = Some(t);
                                break;
                            }
                            if let TypeExprKind::Path {
                                segs: psegs,
                                args: pargs,
                            } = &pte.kind
                                && psegs.len() == 1
                                && pargs.is_empty()
                                && let Some(GenericParam::Type(__tp)) =
                                    fdecl.generics.iter().find(|gp| {
                                        matches!(gp, GenericParam::Type(__tp2) if { let TypeGenericParam { name: gn, .. } = __tp2.as_ref(); gn == &psegs[0] })
                                    }) && let TypeGenericParam { assoc_bounds, .. } = __tp.as_ref()
                            {
                                let p_name = &psegs[0];
                                for (tp, an, at) in assoc_bounds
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
                                {
                                    if matches!(
                                        tp.last().map(String::as_str),
                                        Some("IntoIterator" | "Iterator")
                                    ) && an == "Item"
                                        && !type_expr_has_infer(at)
                                        && let Ok(item_ty) =
                                            self.sema.resolve_type(at, imp_mod, None)
                                        && !self.sema.types.is_unsized(item_ty)
                                    {
                                        let seq_ty = if self.hint_target_gid
                                            == self.sema.core_vec_gid()
                                        {
                                            self.sema.core_vec_gid().and_then(|vgid| {
                                                self.sema
                                                    .instantiate_generic_type_mono(
                                                        vgid,
                                                        vec![MonoArg::Type(item_ty)],
                                                        ai.span,
                                                    )
                                                    .ok()
                                            })
                                        } else {
                                            Some(self.sema.types.intern_slice(item_ty))
                                        };
                                        if let Some(sty) = seq_ty {
                                            let var_arg = match &ai.kind {
                                                ExprKind::MethodCall(__mc) if let MethodCallExpr {
                                                    receiver,
                                                    method,
                                                    args,
                                                    ..
                                                } = __mc.as_ref() && method == "into_iter" && args.is_empty() => {
                                                    receiver.as_ref()
                                                }
                                                _ => ai,
                                            };
                                            if let Some(t) = self.unwrap_var_use(var_arg, name, sty)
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
                            }
                        }
                        self.sema.pop_subst();
                        if let Some(t) = found {
                            return Some(t);
                        }
                    }
                }
            }
            if !shadowed_by_local
                && let Some(fid) = self.sema.resolve_fn_path(segs, self.mod_id, self.self_ty)
            {
                let params = self.sema.fn_sigs[fid.0 as usize].params.clone();
                for (a, &pt) in args.iter().zip(params.iter()) {
                    if let Some(t) = self.unwrap_var_use(a, name, pt)
                        && !matches!(self.sema.types.get(t), TypeKind::DynTrait(_))
                    {
                        return Some(t);
                    }
                }
            } else if !shadowed_by_local
                && let Some(eid) = self.sema.resolve_extern_fn_path(segs, self.mod_id)
            {
                let params = self.sema.extern_fns[eid.0 as usize].params.clone();
                for (a, &pt) in args.iter().zip(params.iter()) {
                    if let Some(t) = self.unwrap_var_use(a, name, pt)
                        && !matches!(self.sema.types.get(t), TypeKind::DynTrait(_))
                    {
                        return Some(t);
                    }
                }
            } else if segs.len() >= 2
                && let Some(owner_ty) = self.sema.resolve_type_path_or_assoc(
                    &segs[..segs.len() - 1],
                    self.mod_id,
                    self.self_ty,
                )
                && let Some(fid) = self
                    .sema
                    .get_inherent_method(owner_ty, segs.last().unwrap())
            {
                let params = self.sema.fn_sigs[fid.0 as usize].params.clone();
                for (a, &pt) in args.iter().zip(params.iter()) {
                    if let Some(t) = self.unwrap_var_use(a, name, pt)
                        && !matches!(self.sema.types.get(t), TypeKind::DynTrait(_))
                    {
                        return Some(t);
                    }
                }
            } else if segs.len() >= 2
                && let Some(owner_ty) = self.sema.resolve_type_path_or_assoc(
                    &segs[..segs.len() - 1],
                    self.mod_id,
                    self.self_ty,
                )
                && let Some((_imp_idx, imp_subst, fdecl, _fattrs, fn_mod, _fn_file)) = self
                    .sema
                    .find_generic_impl_method(owner_ty, segs.last().unwrap())
                    .or_else(|| {
                        let mname = segs.last().unwrap();
                        if matches!(mname.as_str(), "from" | "try_from" | "into" | "try_into") {
                            return None;
                        }
                        if let Some(thints) = self.ty_trait_bound_hints.get(&owner_ty).cloned() {
                            for (btid, bargs) in &thints {
                                let m_opt = if !bargs.is_empty() {
                                    self.sema.find_trait_impl_method_with_trait_args(
                                        owner_ty,
                                        mname,
                                        Some(*btid),
                                        bargs,
                                    )
                                } else {
                                    self.sema
                                        .find_trait_impl_method(owner_ty, mname, Some(*btid))
                                };
                                if let Some(m) = m_opt {
                                    return Some(m);
                                }
                            }
                        }
                        let in_scope_tids: Vec<TraitId> = self.sema.modules[self.mod_id]
                            .traits
                            .values()
                            .copied()
                            .collect();
                        for tid in in_scope_tids {
                            if let Some(m) =
                                self.sema.find_trait_impl_method(owner_ty, mname, Some(tid))
                            {
                                let imp = &self.sema.trait_impls[m.0];
                                if !imp.block.trait_path.as_ref().is_some_and(|(_, a)| {
                                    a.iter().any(|ga| !matches!(ga, GenericArg::Const(_)))
                                }) {
                                    return Some(m);
                                }
                            }
                        }
                        let m = self.sema.find_trait_impl_method(owner_ty, mname, None)?;
                        let imp = &self.sema.trait_impls[m.0];
                        if imp.block.trait_path.as_ref().is_some_and(|(_, a)| {
                            a.iter().any(|ga| !matches!(ga, GenericArg::Const(_)))
                        }) {
                            return None;
                        }
                        Some(m)
                    })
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
                    let mut fn_inf_t = BTreeMap::new();
                    let mut fn_inf_c = BTreeMap::new();
                    for (aj, pj) in args.iter().zip(typed_params.iter()) {
                        if expr_mentions_ident(aj, name) {
                            continue;
                        }
                        if let Some(aj_ty) = self.quick_infer_expr_ty_ex(aj, false) {
                            self.sema.unify_type_expr(
                                pj,
                                aj_ty,
                                &fdecl.generics,
                                &mut fn_inf_t,
                                &mut fn_inf_c,
                                fn_mod,
                                Some(owner_ty),
                            );
                        }
                    }
                    for (k, v) in fn_inf_t {
                        eff_subst.types.entry(k).or_insert(v);
                    }
                    for (k, v) in fn_inf_c {
                        eff_subst.consts.entry(k).or_insert(v);
                    }
                }
                self.sema.push_subst(eff_subst);
                let mut found = None;
                for (a, pte) in args.iter().zip(typed_params.iter()) {
                    let pt_opt = if !type_expr_has_infer(pte) {
                        self.sema
                            .resolve_type(pte, fn_mod, Some(owner_ty))
                            .ok()
                            .or_else(|| {
                                if fdecl.name == "is_safe"
                                    && !fdecl.generics.is_empty()
                                    && expr_mentions_ident(a, name)
                                {
                                    let mut tmp_subst =
                                        self.sema.subst_stack.last().cloned().unwrap_or_default();
                                    for gp in &fdecl.generics {
                                        if let GenericParam::Type(__tp) = gp
                                            && let TypeGenericParam { name: gn, .. } = __tp.as_ref()
                                        {
                                            tmp_subst.types.entry(gn.clone()).or_insert(TY_UNIT);
                                        }
                                    }
                                    self.sema.push_subst(tmp_subst);
                                    let r =
                                        self.sema.resolve_type(pte, fn_mod, Some(owner_ty)).ok();
                                    self.sema.pop_subst();
                                    r
                                } else {
                                    None
                                }
                            })
                    } else {
                        None
                    };
                    if let Some(pt) = pt_opt
                        && let Some(t) = self.unwrap_var_use(a, name, pt)
                        && !matches!(self.sema.types.get(t), TypeKind::DynTrait(_))
                    {
                        found = Some(t);
                        break;
                    }
                    if found.is_none()
                        && (self.hint_target_gid == self.sema.core_vec_gid()
                            || (self.hint_target_gid.is_none() && self.hint_prefer_slice))
                        && let TypeExprKind::ImplTrait(__it) = &pte.kind
                        && let ImplTraitTypeExpr { assoc_bounds, .. } = __it.as_ref()
                    {
                        for (tpath, aname, ate) in assoc_bounds {
                            if matches!(
                                tpath.last().map(String::as_str),
                                Some("IntoIterator" | "Iterator")
                            ) && aname == "Item"
                                && !type_expr_has_infer(ate)
                                && let Ok(item_ty) =
                                    self.sema.resolve_type(ate, fn_mod, Some(owner_ty))
                                && !self.sema.types.is_unsized(item_ty)
                            {
                                let seq_ty = if self.hint_target_gid == self.sema.core_vec_gid() {
                                    self.sema.core_vec_gid().and_then(|vgid| {
                                        self.sema
                                            .instantiate_generic_type_mono(
                                                vgid,
                                                vec![MonoArg::Type(item_ty)],
                                                a.span,
                                            )
                                            .ok()
                                    })
                                } else {
                                    Some(self.sema.types.intern_slice(item_ty))
                                };
                                if let Some(sty) = seq_ty {
                                    let var_arg = match &a.kind {
                                        ExprKind::MethodCall(__mc)
                                            if let MethodCallExpr {
                                                receiver,
                                                method,
                                                args,
                                                ..
                                            } = __mc.as_ref()
                                                && method == "into_iter"
                                                && args.is_empty() =>
                                        {
                                            receiver.as_ref()
                                        }
                                        _ => a,
                                    };
                                    if let Some(t) = self.unwrap_var_use(var_arg, name, sty) {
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
                    } = &pte.kind
                        && psegs.len() == 1
                        && pargs.is_empty()
                        && let Some(GenericParam::Type(__tp)) = fdecl.generics.iter().find(|gp| {
                            matches!(gp, GenericParam::Type(__tp3) if { let TypeGenericParam { name: gn, .. } = __tp3.as_ref(); gn == &psegs[0] })
                        }) && let TypeGenericParam {
                            trait_bound_args,
                            assoc_bounds,
                            ..
                        } = __tp.as_ref()
                    {
                        for (tpath, targs) in trait_bound_args {
                            let tlast = tpath.last().map(String::as_str);
                            if matches!(tlast, Some("Into"))
                                && let Some(GenericArg::Type(target_te)) = targs.first()
                                && !type_expr_has_infer(target_te)
                                && let Ok(target_ty) =
                                    self.sema.resolve_type(target_te, fn_mod, Some(owner_ty))
                                && !matches!(self.sema.types.get(target_ty), TypeKind::DynTrait(_))
                                && !self.sema.box_inner_ty(target_ty).is_some_and(|bi| {
                                    matches!(self.sema.types.get(bi), TypeKind::DynTrait(_))
                                })
                                && (self.sema.types.is_numeric(target_ty)
                                    || self.hint_target_gid.is_some_and(|g| {
                                        let eff_g = self.unwrap_generic_type_alias(g);
                                        self.sema.mono_type_origin.get(&target_ty).is_some_and(
                                            |(og, _)| self.unwrap_generic_type_alias(*og) == eff_g,
                                        ) && !self.has_cross_inst_from_impl(eff_g, target_ty)
                                    }))
                                && let Some(t) = self.unwrap_var_use(a, name, target_ty)
                            {
                                found = Some(t);
                                break;
                            }
                        }
                        if found.is_none()
                            && (self.hint_target_gid == self.sema.core_vec_gid()
                                || (self.hint_target_gid.is_none() && self.hint_prefer_slice))
                        {
                            let p_name = &psegs[0];
                            for (tpath, aname, ate) in assoc_bounds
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
                            {
                                if matches!(
                                    tpath.last().map(String::as_str),
                                    Some("IntoIterator" | "Iterator")
                                ) && aname == "Item"
                                    && !type_expr_has_infer(ate)
                                    && let Ok(item_ty) =
                                        self.sema.resolve_type(ate, fn_mod, Some(owner_ty))
                                    && !self.sema.types.is_unsized(item_ty)
                                {
                                    let seq_ty = if self.hint_target_gid == self.sema.core_vec_gid()
                                    {
                                        self.sema.core_vec_gid().and_then(|vgid| {
                                            self.sema
                                                .instantiate_generic_type_mono(
                                                    vgid,
                                                    vec![MonoArg::Type(item_ty)],
                                                    a.span,
                                                )
                                                .ok()
                                        })
                                    } else {
                                        Some(self.sema.types.intern_slice(item_ty))
                                    };
                                    if let Some(sty) = seq_ty {
                                        let var_arg = match &a.kind {
                                            ExprKind::MethodCall(__mc) if let MethodCallExpr {
                                                receiver,
                                                method,
                                                args,
                                                ..
                                            } = __mc.as_ref() && method == "into_iter" && args.is_empty() => {
                                                receiver.as_ref()
                                            }
                                            _ => a,
                                        };
                                        if let Some(t) = self.unwrap_var_use(var_arg, name, sty) {
                                            found = Some(t);
                                            break;
                                        }
                                        // `left.zip(ranges).map(|(r, frag)| (..., Some(frag)))`
                                        if let ExprKind::MethodCall(__mc) = &a.kind && let MethodCallExpr {
                                            receiver: map_recv,
                                            method: map_m,
                                            args: map_args,
                                            ..
                                        } = __mc.as_ref()
                                            && map_m == "map"
                                            && map_args.len() == 1
                                            && let ExprKind::Closure {
                                                params: mparams,
                                                body: mbody,
                                                ..
                                            } = &map_args[0].kind
                                            && mparams.len() == 1
                                            && let PatKind::Tuple {
                                                elems: telems,
                                                rest_pos: None,
                                            } = &mparams[0].pat.kind
                                            && telems.len() == 2
                                            && let ExprKind::MethodCall(__mc) = &map_recv.kind && let MethodCallExpr {
                                                receiver: z_left,
                                                method: z_m,
                                                args: z_args,
                                                ..
                                            } = __mc.as_ref()
                                            && z_m == "zip"
                                            && z_args.len() == 1
                                        {
                                            let slot_idx = if is_var_path(&z_args[0], name) {
                                                Some(1)
                                            } else if is_var_path(z_left, name) {
                                                Some(0)
                                            } else {
                                                None
                                            };
                                            if let Some(si) = slot_idx
                                                && let PatKind::Ident {
                                                    name: slot_var,
                                                    subpat: None,
                                                    ..
                                                } = &telems[si].kind
                                                && let Some(elem_t) =
                                                    self.unwrap_var_use(mbody, slot_var, item_ty)
                                                && !self.sema.types.is_unsized(elem_t)
                                            {
                                                if self.hint_target_gid == self.sema.core_vec_gid()
                                                    && let Some(vgid) = self.sema.core_vec_gid()
                                                    && let Ok(vt) =
                                                        self.sema.instantiate_generic_type_mono(
                                                            vgid,
                                                            vec![MonoArg::Type(elem_t)],
                                                            a.span,
                                                        )
                                                {
                                                    found = Some(vt);
                                                    break;
                                                } else {
                                                    found =
                                                        Some(self.sema.types.intern_slice(elem_t));
                                                    break;
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        if found.is_some() {
                            break;
                        }
                    }
                    let inner_a = match &a.kind {
                        ExprKind::Unary {
                            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                            expr,
                        } => expr.as_ref(),
                        _ => a,
                    };
                    let inner_pte = match &pte.kind {
                        TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                        _ => pte,
                    };
                    if let ExprKind::Closure { params, body, .. } = &inner_a.kind
                        && !params.iter().any(|cp| pat_binds_name(&cp.pat, name))
                    {
                        let fn_bound_opt = match &inner_pte.kind {
                            TypeExprKind::ImplFn(fb) => Some(fb.as_ref()),
                            TypeExprKind::Path {
                                segs: psegs,
                                args: pargs,
                            } if psegs.len() == 1 && pargs.is_empty() => {
                                fdecl.generics.iter().find_map(|g| match g {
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
                        };
                        if let Some(fb) = fn_bound_opt {
                            if let Some(ret_te) = fb.ret.as_ref()
                                && let Ok(rt) =
                                    self.sema.resolve_type(ret_te, fn_mod, Some(owner_ty))
                            {
                                let saved_sub = self.sema.subst_stack.pop();
                                let u = self.unwrap_var_use(body, name, rt);
                                if let Some(s) = saved_sub {
                                    self.sema.subst_stack.push(s);
                                }
                                if let Some(t) = u {
                                    found = Some(t);
                                    break;
                                }
                            }
                            let mark = self.hint_env.len();
                            for (cp, p_te) in params.iter().zip(fb.params.iter()) {
                                if let Ok(pt) = self.sema.resolve_type(p_te, fn_mod, Some(owner_ty))
                                {
                                    self.push_pat_hint_bindings(&cp.pat, pt, name);
                                }
                            }
                            let saved_sub = self.sema.subst_stack.pop();
                            let saved_inf_ret = self.is_inferring_ret;
                            self.is_inferring_ret = true;
                            let cf = self.scan_expr_for_var_hint(name, body);
                            self.is_inferring_ret = saved_inf_ret;
                            if let Some(s) = saved_sub {
                                self.sema.subst_stack.push(s);
                            }
                            self.hint_env.truncate(mark);
                            if cf.is_some() {
                                found = cf;
                                break;
                            }
                        }
                    }
                }
                self.sema.pop_subst();
                if found.is_some() {
                    return found;
                }
            } else if segs.len() >= 2
                && !args.is_empty()
                && let Some(tid) = self
                    .sema
                    .resolve_trait_path(&segs[..segs.len() - 1], self.mod_id)
            {
                let mname = segs.last().unwrap();
                let seed_arg = if !expr_mentions_ident(&args[0], name) {
                    Some((0usize, &args[0]))
                } else if args.len() == 2
                    && matches!(
                        mname.as_str(),
                        "cmp" | "partial_cmp" | "eq" | "ne" | "lt" | "le" | "gt" | "ge"
                    )
                    && !expr_mentions_ident(&args[1], name)
                {
                    Some((1usize, &args[1]))
                } else {
                    None
                };
                if let Some((seed_idx, seed_expr)) = seed_arg
                    && let Some(seed_ty) = self.quick_infer_expr_ty(seed_expr)
                {
                    let seed_deref = self.sema.types.deref_inner(seed_ty);
                    let mut self_cands = Vec::new();
                    if let Some(inner) = seed_deref {
                        self_cands.push(inner);
                    }
                    self_cands.push(seed_ty);
                    if let Some(inner) = self.sema.box_inner_ty(seed_ty)
                        && !self_cands.contains(&inner)
                    {
                        self_cands.push(inner);
                    }
                    for self_cand in self_cands {
                        if let Some((_, imp_subst, fdecl, _, fn_mod, _)) = self
                            .sema
                            .find_trait_impl_method(self_cand, mname, Some(tid))
                        {
                            if seed_idx == 0
                                && matches!(
                                    fdecl.params.first(),
                                    Some(FnParam::SelfParam { is_ref: true, .. })
                                )
                                && seed_deref.is_some()
                                && seed_deref != Some(self_cand)
                            {
                                continue;
                            }
                            for (a, fp) in args.iter().zip(fdecl.params.iter()) {
                                let pt_opt = match fp {
                                    FnParam::SelfParam { is_ref, is_mut, .. } => Some(if *is_ref {
                                        self.sema.types.intern_ref(*is_mut, self_cand)
                                    } else {
                                        self_cand
                                    }),
                                    FnParam::Typed { ty: pte, .. } => self.try_resolve_under(
                                        pte,
                                        fn_mod,
                                        Some(self_cand),
                                        Some(&imp_subst),
                                        &BTreeMap::new(),
                                        &BTreeMap::new(),
                                    ),
                                };
                                if let Some(pt) = pt_opt
                                    && let Some(t) = self.unwrap_var_use(a, name, pt)
                                    && !matches!(self.sema.types.get(t), TypeKind::DynTrait(_))
                                {
                                    return Some(t);
                                }
                            }
                        }
                    }
                }
                // Static trait method with concrete parameter types (e.g. `FromAsm::from_asm(r0)`
                // where `fn from_asm(raw: *mut Opaque) -> Self`).
                let tr_mod = self.sema.traits[tid.0 as usize].mod_id;
                let tr_fn = self.sema.traits[tid.0 as usize]
                    .decl
                    .items
                    .iter()
                    .find_map(|ti| match ti {
                        TraitItem::Fn(f) if f.name == *mname => Some(f.clone()),
                        _ => None,
                    });
                if let Some(fdecl) = tr_fn {
                    for (a, fp) in args.iter().zip(fdecl.params.iter()) {
                        if let FnParam::Typed { ty: pte, .. } = fp
                            && !type_expr_has_infer(pte)
                            && let Ok(pt) = self.sema.resolve_type(pte, tr_mod, None)
                            && let Some(t) = self.unwrap_var_use(a, name, pt)
                            && !matches!(self.sema.types.get(t), TypeKind::DynTrait(_))
                        {
                            return Some(t);
                        }
                    }
                }
            } else if segs.len() >= 2
                && let Some(gid) = self
                    .sema
                    .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                && let Some((_, imp, fdecl, _)) = self.sema.find_generic_impl_for_type_template(
                    self.unwrap_generic_type_alias(gid),
                    segs.last().unwrap(),
                )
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
                let mut all_gens = imp.block.generics.clone();
                all_gens.extend(fdecl.generics.iter().cloned());
                let mut inf_t = BTreeMap::new();
                let mut inf_c = BTreeMap::new();
                let replaced_params: Vec<TypeExpr> = typed_params
                    .iter()
                    .map(|pte| {
                        super::super::ast_util::replace_self_type_expr(pte, &imp.block.target)
                    })
                    .collect();
                for (a, pte) in args.iter().zip(replaced_params.iter()) {
                    if !expr_mentions_ident(a, name)
                        && !matches!(a.kind, ExprKind::Closure { .. })
                        && let Some(aty) = self.quick_infer_expr_ty(a)
                    {
                        self.sema.unify_type_expr(
                            pte, aty, &all_gens, &mut inf_t, &mut inf_c, imp.mod_id, None,
                        );
                    }
                }
                let saved_subst = core::mem::take(&mut self.sema.subst_stack);
                if !inf_t.is_empty() || !inf_c.is_empty() {
                    self.sema.subst_stack.push(SubstEnv {
                        types: inf_t,
                        consts: inf_c,
                        ..SubstEnv::default()
                    });
                }
                for (a, pte) in args.iter().zip(replaced_params.iter()) {
                    if let Ok(pt) = self.sema.resolve_type(pte, imp.mod_id, None) {
                        let cur_subst =
                            core::mem::replace(&mut self.sema.subst_stack, saved_subst.clone());
                        if let Some(t) = self.unwrap_var_use(a, name, pt)
                            && !matches!(self.sema.types.get(t), TypeKind::DynTrait(_))
                        {
                            return Some(t);
                        }
                        self.sema.subst_stack = cur_subst;
                    }
                }
                self.sema.subst_stack = saved_subst;
                if let Some(hgid) = self.hint_target_gid {
                    let eff_hgid = self.unwrap_generic_type_alias(hgid);
                    for (a, pte) in args.iter().zip(replaced_params.iter()) {
                        let inner_a = match &a.kind {
                            ExprKind::Unary {
                                op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                expr,
                            } => expr.as_ref(),
                            _ => a,
                        };
                        if !is_var_path(inner_a, name) {
                            continue;
                        }
                        let inner_pte = match &pte.kind {
                            TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                            _ => pte,
                        };
                        let TypeExprKind::Path {
                            segs: psegs,
                            args: pargs,
                        } = &inner_pte.kind
                        else {
                            continue;
                        };
                        if psegs.len() != 1 || !pargs.is_empty() {
                            continue;
                        }
                        let pname = &psegs[0];
                        let mut bounds: Vec<(Vec<String>, Vec<GenericArg>)> = Vec::new();
                        for gp in &all_gens {
                            if let GenericParam::Type(__tp) = gp
                                && let TypeGenericParam {
                                    name: gn,
                                    trait_bound_args,
                                    ..
                                } = __tp.as_ref()
                                && gn == pname
                            {
                                bounds.extend(trait_bound_args.iter().cloned());
                            }
                        }
                        for (lhs_te, tpath, targs) in imp
                            .block
                            .where_trait_bounds
                            .iter()
                            .chain(fdecl.where_trait_bounds.iter())
                        {
                            if let TypeExprKind::Path {
                                segs: ls, args: la, ..
                            } = &lhs_te.kind
                                && ls.len() == 1
                                && la.is_empty()
                                && &ls[0] == pname
                            {
                                bounds.push((tpath.clone(), targs.clone()));
                            }
                        }
                        for (tpath, targs) in bounds {
                            if targs.is_empty() {
                                continue;
                            }
                            let Some(btid) = self.sema.resolve_trait_path(&tpath, imp.mod_id)
                            else {
                                continue;
                            };
                            let mut resolved_targs: Vec<Option<TypeId>> =
                                Vec::with_capacity(targs.len());
                            for ta in &targs {
                                let rt = match ta {
                                    GenericArg::Type(te) if !type_expr_has_infer(te) => {
                                        self.sema.resolve_type(te, imp.mod_id, None).ok()
                                    }
                                    _ => None,
                                };
                                resolved_targs.push(rt);
                            }
                            if resolved_targs.iter().all(Option::is_none) {
                                continue;
                            }
                            let ti_cands: Vec<(
                                usize,
                                TypeExpr,
                                Vec<GenericParam>,
                                Vec<GenericArg>,
                            )> = self
                                .sema
                                .trait_impls
                                .iter()
                                .filter(|ti| ti.trait_id == Some(btid))
                                .filter_map(|ti| {
                                    let TypeExprKind::Path { segs: tsegs, .. } =
                                        &ti.block.target.kind
                                    else {
                                        return None;
                                    };
                                    let tg =
                                        self.sema.resolve_generic_type_path(tsegs, ti.mod_id)?;
                                    if self.unwrap_generic_type_alias(tg) != eff_hgid {
                                        return None;
                                    }
                                    let (_, ti_targs) = ti.block.trait_path.as_ref()?;
                                    if ti_targs.len() != resolved_targs.len() {
                                        return None;
                                    }
                                    Some((
                                        ti.mod_id,
                                        ti.block.target.clone(),
                                        ti.block.generics.clone(),
                                        ti_targs.clone(),
                                    ))
                                })
                                .collect();
                            for (ti_mod, ti_target, ti_gens, ti_targs) in ti_cands {
                                let mut ti_inf_t = BTreeMap::new();
                                let mut ti_inf_c = BTreeMap::new();
                                for (ta_pat, rt_opt) in ti_targs.iter().zip(resolved_targs.iter()) {
                                    if let (GenericArg::Type(pte_i), Some(rt_i)) = (ta_pat, *rt_opt)
                                    {
                                        self.sema.unify_type_expr(
                                            pte_i,
                                            rt_i,
                                            &ti_gens,
                                            &mut ti_inf_t,
                                            &mut ti_inf_c,
                                            ti_mod,
                                            None,
                                        );
                                    }
                                }
                                if let Some(target_ty) = self.try_resolve_under(
                                    &ti_target, ti_mod, None, None, &ti_inf_t, &ti_inf_c,
                                ) && !self.sema.types.is_unsized(target_ty)
                                {
                                    return Some(target_ty);
                                }
                            }
                        }
                    }
                }
            } else if !shadowed_by_local
                && let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id)
            {
                if let Some(hint) = self.scan_generic_fn_call_var_hint(name, gfid, ty_args, args) {
                    return Some(hint);
                }
            } else if segs.len() >= 2
                && segs.last().map(String::as_str) == Some("from")
                && args.len() == 1
                && parent_ty_args.is_empty()
                && ty_args.is_empty()
                && expr_mentions_ident(&args[0], name)
                && let Some(recv_ty) = self.sema.resolve_type_path_or_assoc(
                    &segs[..segs.len() - 1],
                    self.mod_id,
                    self.self_ty,
                )
                && let Some(from_tid) = self.sema.core_trait_id("convert", "From")
            {
                // Infer source type from `Target::from(x)` when `Target` has a unique
                // non-reflexive `impl From<Src> for Target` (e.g. `char::from(byte)` -> `u8`).
                self.sema.sync_trait_impl_index();
                let mut uniq_src: Option<TypeId> = None;
                let mut multi = false;
                if let Some(t_impls) = self.sema.trait_impls_by_trait.get(&from_tid).cloned() {
                    for idx in t_impls {
                        let imp_ref = &self.sema.trait_impls[idx];
                        if imp_ref.resolved_target != Some(recv_ty)
                            || !imp_ref.block.generics.is_empty()
                        {
                            continue;
                        }
                        let imp_mod = imp_ref.mod_id;
                        let Some(GenericArg::Type(src_te)) = imp_ref
                            .block
                            .trait_path
                            .as_ref()
                            .and_then(|(_, a)| a.first())
                            .cloned()
                        else {
                            continue;
                        };
                        if let Ok(src_ty) = self.sema.resolve_type(&src_te, imp_mod, Some(recv_ty))
                            && src_ty != recv_ty
                        {
                            if uniq_src.is_some_and(|u| u != src_ty) {
                                multi = true;
                                break;
                            }
                            uniq_src = Some(src_ty);
                        }
                    }
                }
                if !multi
                    && let Some(src_ty) = uniq_src
                    && let Some(t) = self.unwrap_var_use(&args[0], name, src_ty)
                {
                    return Some(t);
                }
            } else if segs.len() >= 2
                && !matches!(segs.last().map(String::as_str), Some("from" | "try_from"))
                && let Some(recv_ty) = if !parent_ty_args.is_empty() {
                    let pte = TypeExpr {
                        kind: TypeExprKind::Path {
                            segs: segs[..segs.len() - 1].to_vec(),
                            args: parent_ty_args.to_vec().into(),
                        },
                        span: callee.span,
                    };
                    self.sema.resolve_type(&pte, self.mod_id, self.self_ty).ok()
                } else {
                    self.sema.resolve_type_path_or_assoc(
                        &segs[..segs.len() - 1],
                        self.mod_id,
                        self.self_ty,
                    )
                }
                && let Some((_imp_idx, imp_subst, fdecl, _fattrs, fn_mod, _fn_file)) = {
                    let mname = segs.last().unwrap();
                    let mut m_found = None;
                    if segs.len() == 2
                        && let Some(shints) = self
                            .sema
                            .subst_stack
                            .last()
                            .and_then(|s| s.trait_bound_args.get(&segs[0]))
                            .cloned()
                    {
                        for (btid, bargs) in &shints {
                            if !bargs.is_empty()
                                && let Some(m) = self.sema.find_trait_impl_method_with_trait_args(
                                    recv_ty,
                                    mname,
                                    Some(*btid),
                                    bargs,
                                )
                            {
                                m_found = Some(m);
                                break;
                            }
                        }
                    }
                    if m_found.is_none()
                        && let Some(thints) = self.ty_trait_bound_hints.get(&recv_ty).cloned()
                    {
                        for (btid, bargs) in &thints {
                            if !bargs.is_empty()
                                && let Some(m) = self.sema.find_trait_impl_method_with_trait_args(
                                    recv_ty,
                                    mname,
                                    Some(*btid),
                                    bargs,
                                )
                            {
                                m_found = Some(m);
                                break;
                            }
                        }
                    }
                    m_found.or_else(|| self.sema.find_trait_impl_method(recv_ty, mname, None))
                }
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
                self.sema.push_subst(imp_subst);
                let mut hint_found = None;
                for (a, pte) in args.iter().zip(typed_params.iter()) {
                    if !type_expr_has_infer(pte)
                        && let Ok(pt) = self.sema.resolve_type(pte, fn_mod, Some(recv_ty))
                        && let Some(t) = self.unwrap_var_use(a, name, pt)
                    {
                        hint_found = Some(t);
                        break;
                    }
                }
                self.sema.pop_subst();
                if hint_found.is_some() {
                    return hint_found;
                }
            } else if let Some((enum_ty, v_idx)) =
                self.sema
                    .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                && let TypeKind::Enum(et) = self.sema.types.get(enum_ty).clone()
            {
                for (a, fi) in args.iter().zip(et.variants[v_idx].fields.iter()) {
                    if let Some(t) = self.unwrap_var_use(a, name, fi.ty) {
                        return Some(t);
                    }
                }
            } else if let Some(st_ty) = self.sema.resolve_type_path(segs, self.mod_id, self.self_ty)
                && let TypeKind::Struct(st) = self.sema.types.get(st_ty).clone()
                && st.is_tuple
            {
                for (a, fi) in args.iter().zip(st.fields.iter()) {
                    if let Some(t) = self.unwrap_var_use(a, name, fi.ty) {
                        return Some(t);
                    }
                }
            }
        }
        for a in args {
            if let Some(t) = self.scan_expr_for_var_hint(name, a) {
                return Some(t);
            }
        }
        self.scan_expr_for_var_hint(name, callee)
    }
}
