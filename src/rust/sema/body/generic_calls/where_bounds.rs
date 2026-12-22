//! `where`-clause bound propagation, trait-bound argument solving, and nom parser seeding.

use super::*;

impl<'a> BodyChecker<'a> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn solve_where_trait_bound_fwd(
        &mut self,
        lhs_ty: TypeId,
        req_tid: TraitId,
        known_targs: &[Option<MonoArg>],
        depth: u32,
    ) -> Option<Vec<Option<MonoArg>>> {
        if depth > 3 {
            return None;
        }
        self.sema.sync_trait_impl_index();
        let cand_idxs = self.sema.collect_trait_impl_candidates(req_tid, lhs_ty);
        if cand_idxs.is_empty() {
            return None;
        }
        let tr_mod = self.sema.traits[req_tid.0 as usize].mod_id;
        let tr_gens = self.sema.traits[req_tid.0 as usize].decl.generics.clone();
        let mut unique_match: Option<Vec<Option<MonoArg>>> = if known_targs.len() == 1
            && known_targs[0].is_none()
            && matches!(
                self.sema.types.get(lhs_ty),
                TypeKind::Bool
                    | TypeKind::Char
                    | TypeKind::Int(_)
                    | TypeKind::Float(_)
                    | TypeKind::Str
            )
            && (Some(req_tid) == self.sema.core_trait_id("cmp", "PartialEq")
                || Some(req_tid) == self.sema.core_trait_id("cmp", "PartialOrd"))
        {
            Some(vec![Some(MonoArg::Type(lhs_ty))])
        } else {
            None
        };
        for idx in cand_idxs {
            let imp = self.sema.trait_impls[idx].clone();
            let Some((_, ref imp_targs)) = imp.block.trait_path else {
                continue;
            };
            if imp_targs.len() > tr_gens.len()
                || known_targs.len() > tr_gens.len()
                || (imp_targs.len() > known_targs.len()
                    && !(known_targs.len()..imp_targs.len()).all(|k| {
                        matches!(
                            tr_gens.get(k),
                            Some(GenericParam::Type(__tp)) if matches!(__tp.as_ref(), TypeGenericParam {
                                default: Some(_),
                                ..
                            }))
                    }))
                || (imp_targs.len() < known_targs.len()
                    && !(imp_targs.len()..known_targs.len()).all(|k| {
                        matches!(
                            tr_gens.get(k),
                            Some(GenericParam::Type(__tp)) if matches!(__tp.as_ref(), TypeGenericParam {
                                default: Some(_),
                                ..
                            }))
                    }))
                || imp_targs.iter().any(|ga| matches!(ga, GenericArg::Type(te) if super::super::super::type_expr_has_impl_trait(te)))
            {
                continue;
            }
            let mut imp_inf_t = BTreeMap::new();
            let mut imp_inf_c = BTreeMap::new();
            self.sema.unify_type_expr(
                &imp.block.target,
                lhs_ty,
                &imp.block.generics,
                &mut imp_inf_t,
                &mut imp_inf_c,
                imp.mod_id,
                None,
            );
            if self.try_resolve_under(
                &imp.block.target,
                imp.mod_id,
                None,
                None,
                &imp_inf_t,
                &imp_inf_c,
            ) != Some(lhs_ty)
            {
                continue;
            }
            for (ia, kt) in imp_targs.iter().zip(known_targs.iter()) {
                match (ia, kt) {
                    (GenericArg::Type(ite), Some(MonoArg::Type(rt))) => {
                        self.sema.unify_type_expr(
                            ite,
                            *rt,
                            &imp.block.generics,
                            &mut imp_inf_t,
                            &mut imp_inf_c,
                            imp.mod_id,
                            Some(lhs_ty),
                        );
                    }
                    (_, Some(MonoArg::Const(rv))) => {
                        let cname = match ia {
                            GenericArg::Type(TypeExpr {
                                kind: TypeExprKind::Path { segs, args },
                                ..
                            }) if segs.len() == 1 && args.is_empty() => Some(segs[0].as_str()),
                            GenericArg::Const(Expr {
                                kind: ExprKind::Path { segs, .. },
                                ..
                            }) if segs.len() == 1 => Some(segs[0].as_str()),
                            _ => None,
                        };
                        if let Some(cname) = cname && let Some(GenericParam::Const(__cp)) = imp.block.generics.iter().find(
                            |gp| matches!(gp, GenericParam::Const(__cp1) if { let ConstGenericParam { name, .. } = __cp1.as_ref(); name == cname }),
                        ) && let ConstGenericParam {
                            ty: cty_te,
                            ..
                        } = __cp.as_ref() {
                            let cty = self
                                .try_resolve_under(
                                    cty_te,
                                    imp.mod_id,
                                    Some(lhs_ty),
                                    None,
                                    &imp_inf_t,
                                    &imp_inf_c,
                                )
                                .unwrap_or(TY_I128);
                            imp_inf_c.insert(String::from(cname), (*rv, cty));
                        }
                    }
                    _ => {}
                }
            }
            let mut all_known_match = true;
            for (gidx, (ia, kt)) in imp_targs.iter().zip(known_targs.iter()).enumerate() {
                match (ia, kt) {
                    (GenericArg::Type(ite), Some(MonoArg::Type(rt))) => {
                        if let Some(r) = self.try_resolve_under(
                            ite,
                            imp.mod_id,
                            Some(lhs_ty),
                            None,
                            &imp_inf_t,
                            &imp_inf_c,
                        ) {
                            if r != *rt {
                                all_known_match = false;
                                break;
                            }
                        } else if let TypeExprKind::Path { segs: isegs, .. } = &ite.kind
                            && let Some(raw_igid) =
                                self.sema.resolve_generic_type_path(isegs, imp.mod_id)
                        {
                            let eff_igid = self.unwrap_generic_type_alias(raw_igid);
                            let rt_matches =
                                self.sema.mono_type_origin.get(rt).is_some_and(|&(rg, _)| {
                                    self.unwrap_generic_type_alias(rg) == eff_igid
                                });
                            if !rt_matches {
                                all_known_match = false;
                                break;
                            }
                        }
                    }
                    (_, Some(MonoArg::Const(rv))) => {
                        let cty = match tr_gens.get(gidx) {
                            Some(GenericParam::Const(__cp)) => {
                                let ConstGenericParam { ty: cty_te, .. } = __cp.as_ref();
                                self.sema
                                    .resolve_type(cty_te, tr_mod, None)
                                    .unwrap_or(TY_I128)
                            }
                            _ => TY_I128,
                        };
                        self.sema.push_subst(SubstEnv {
                            types: imp_inf_t.clone(),
                            consts: imp_inf_c.clone(),
                            ..SubstEnv::default()
                        });
                        let ev = self.sema.eval_generic_const_arg(
                            ia,
                            cty,
                            imp.mod_id,
                            Some(lhs_ty),
                            Span::DUMMY,
                        );
                        self.sema.pop_subst();
                        if ev.ok() != Some(*rv) {
                            all_known_match = false;
                            break;
                        }
                    }
                    _ => {}
                }
            }
            if !all_known_match {
                continue;
            }
            // Solve nested `where` trait bounds (and inline generic trait bounds) on this impl
            // when some impl generic params are still unbound (e.g. `impl<T, R> MessageEncode<T, R>
            // for TableEncoder where T: StructEncodeMetadata<R>`).
            let any_unbound = imp.block.generics.iter().any(|gp| match gp {
                GenericParam::Type(__tp) => {
                    let TypeGenericParam { name, .. } = __tp.as_ref();
                    !imp_inf_t.contains_key(name)
                }
                GenericParam::Const(__cp) => {
                    let ConstGenericParam { name, .. } = __cp.as_ref();
                    !imp_inf_c.contains_key(name)
                }
            });
            if any_unbound && depth < 3 {
                let mut nested_bounds: Vec<(TypeExpr, Vec<String>, Vec<GenericArg>)> =
                    imp.block.where_trait_bounds.clone();
                for gp in &imp.block.generics {
                    if let GenericParam::Type(__tp) = gp
                        && let TypeGenericParam {
                            name,
                            trait_bound_args,
                            ..
                        } = __tp.as_ref()
                    {
                        for (bp, ba) in trait_bound_args {
                            nested_bounds.push((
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
                for (w_lhs, w_tp, w_ta) in &nested_bounds {
                    let Some(w_lhs_ty) = self.try_resolve_under(
                        w_lhs,
                        imp.mod_id,
                        Some(lhs_ty),
                        None,
                        &imp_inf_t,
                        &imp_inf_c,
                    ) else {
                        continue;
                    };
                    let Some(w_tid) = self.sema.resolve_trait_path(w_tp, imp.mod_id) else {
                        continue;
                    };
                    let w_tr_mod = self.sema.traits[w_tid.0 as usize].mod_id;
                    let w_tr_gens = self.sema.traits[w_tid.0 as usize].decl.generics.clone();
                    let w_known: Vec<Option<MonoArg>> = w_ta
                        .iter()
                        .enumerate()
                        .map(|(gi, ga)| {
                            if let Some(GenericParam::Const(__cp)) = w_tr_gens.get(gi)
                                && let ConstGenericParam { ty: cty_te, .. } = __cp.as_ref()
                            {
                                let cty = self
                                    .sema
                                    .resolve_type(cty_te, w_tr_mod, None)
                                    .unwrap_or(TY_I128);
                                self.sema.push_subst(SubstEnv {
                                    types: imp_inf_t.clone(),
                                    consts: imp_inf_c.clone(),
                                    ..SubstEnv::default()
                                });
                                let ev = self.sema.eval_generic_const_arg(
                                    ga,
                                    cty,
                                    imp.mod_id,
                                    Some(lhs_ty),
                                    Span::DUMMY,
                                );
                                self.sema.pop_subst();
                                ev.ok().map(MonoArg::Const)
                            } else if let GenericArg::Type(ate) = ga {
                                self.try_resolve_under(
                                    ate,
                                    imp.mod_id,
                                    Some(lhs_ty),
                                    None,
                                    &imp_inf_t,
                                    &imp_inf_c,
                                )
                                .map(MonoArg::Type)
                            } else {
                                None
                            }
                        })
                        .collect();
                    if w_known.is_empty() || !w_known.iter().any(Option::is_none) {
                        continue;
                    }
                    if let Some(w_res) =
                        self.solve_where_trait_bound_fwd(w_lhs_ty, w_tid, &w_known, depth + 1)
                    {
                        for (ga, rt) in w_ta.iter().zip(w_res.iter()) {
                            if let (GenericArg::Type(ate), Some(MonoArg::Type(rty))) = (ga, rt) {
                                self.sema.unify_type_expr(
                                    ate,
                                    *rty,
                                    &imp.block.generics,
                                    &mut imp_inf_t,
                                    &mut imp_inf_c,
                                    imp.mod_id,
                                    Some(lhs_ty),
                                );
                            }
                        }
                    }
                }
            }
            let mut imp_sub = SubstEnv {
                types: imp_inf_t.clone(),
                consts: imp_inf_c.clone(),
                ..SubstEnv::default()
            };
            if !imp.block.generics.is_empty() {
                self.sema.bind_generic_trait_bound_args(
                    &imp.block.generics,
                    imp.mod_id,
                    Some(lhs_ty),
                    &mut imp_sub,
                );
            }
            if !imp.block.where_trait_bounds.is_empty() {
                self.sema.bind_where_trait_bound_args(
                    &imp.block.where_trait_bounds,
                    imp.mod_id,
                    Some(lhs_ty),
                    &mut imp_sub,
                );
            }
            let mut resolved = Vec::with_capacity(known_targs.len());
            let mut filled_new = false;
            let mut conflict = false;
            for (gidx, (ia, kt)) in imp_targs.iter().zip(known_targs.iter()).enumerate() {
                let r = if matches!(tr_gens.get(gidx), Some(GenericParam::Const(_))) {
                    kt.clone()
                } else if let GenericArg::Type(ite) = ia {
                    self.try_resolve_under(
                        ite,
                        imp.mod_id,
                        Some(lhs_ty),
                        Some(&imp_sub),
                        &BTreeMap::new(),
                        &BTreeMap::new(),
                    )
                    .map(MonoArg::Type)
                } else {
                    None
                };
                if let Some(k) = kt.as_ref() {
                    if let Some(rv) = r.as_ref() {
                        if k != rv {
                            conflict = true;
                            break;
                        }
                    } else if matches!(ia, GenericArg::Type(_)) {
                        conflict = true;
                        break;
                    }
                }
                if kt.is_none() && r.is_some() {
                    filled_new = true;
                }
                resolved.push(r);
            }
            if !conflict && resolved.len() < known_targs.len() {
                let mut tr_sub = SubstEnv::default();
                for (k, gp) in tr_gens.iter().enumerate() {
                    if let (GenericParam::Type(__tp), Some(Some(MonoArg::Type(rt)))) =
                        (gp, resolved.get(k))
                        && let TypeGenericParam { name, .. } = __tp.as_ref()
                    {
                        tr_sub.types.insert(name.clone(), *rt);
                    }
                }
                for (gidx, kt) in known_targs.iter().enumerate().skip(resolved.len()) {
                    let r = if let Some(GenericParam::Type(__tp)) = tr_gens.get(gidx)
                        && let TypeGenericParam {
                            name,
                            default: Some(def_te),
                            ..
                        } = __tp.as_ref()
                    {
                        self.sema.push_subst(tr_sub.clone());
                        let res = self.sema.resolve_type(def_te, tr_mod, Some(lhs_ty)).ok();
                        self.sema.pop_subst();
                        if let Some(rt) = res {
                            tr_sub.types.insert(name.clone(), rt);
                        }
                        res.map(MonoArg::Type)
                    } else {
                        None
                    };
                    if let (Some(k), Some(rv)) = (kt.as_ref(), r.as_ref())
                        && k != rv
                    {
                        conflict = true;
                        break;
                    }
                    if kt.is_none() && r.is_some() {
                        filled_new = true;
                    }
                    resolved.push(r);
                }
            }
            if conflict || !filled_new {
                continue;
            }
            if let Some(ref prev) = unique_match {
                if *prev != resolved {
                    return None;
                }
            } else {
                unique_match = Some(resolved);
            }
        }
        unique_match
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn resolve_borrow_target_ty(
        &mut self,
        lhs_ty: TypeId,
        target_param: &str,
        generics: &[GenericParam],
        tpl_mod: usize,
        self_ty: Option<TypeId>,
    ) -> TypeId {
        if self.sema.satisfies_param_bounds(
            lhs_ty,
            target_param,
            generics,
            None,
            tpl_mod,
            self_ty,
            1,
        ) {
            return lhs_ty;
        }
        let mut cur = lhs_ty;
        for _ in 0..4 {
            let next = self
                .sema
                .types
                .deref_inner(cur)
                .or_else(|| self.sema.box_inner_ty(cur))
                .or_else(|| self.sema.rc_inner_ty(cur));
            let Some(nt) = next else {
                break;
            };
            if nt == cur {
                break;
            }
            if self.sema.satisfies_param_bounds(
                nt,
                target_param,
                generics,
                None,
                tpl_mod,
                self_ty,
                1,
            ) {
                return nt;
            }
            cur = nt;
        }
        lhs_ty
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn fill_borrow_target_types(
        &mut self,
        generics: &[GenericParam],
        where_trait_bounds: &[(TypeExpr, Vec<String>, Vec<GenericArg>)],
        tpl_mod: usize,
        self_ty: Option<TypeId>,
        base_subst: Option<&SubstEnv>,
        inf_types: &BTreeMap<String, TypeId>,
        inf_consts: &BTreeMap<String, (i128, TypeId)>,
        out_types: &mut BTreeMap<String, TypeId>,
    ) -> bool {
        let mut added = false;
        for (blhs, btp, bta) in where_trait_bounds {
            if matches!(btp.last().map(String::as_str), Some("Borrow" | "BorrowMut"))
                && bta.len() == 1
                && let GenericArg::Type(TypeExpr {
                    kind: TypeExprKind::Path { segs: rs, args: ra },
                    ..
                }) = &bta[0]
                && rs.len() == 1
                && ra.is_empty()
                && !out_types.contains_key(&rs[0])
                && let Some(lty) = self
                    .try_resolve_under(blhs, tpl_mod, self_ty, base_subst, inf_types, inf_consts)
            {
                let chosen = self.resolve_borrow_target_ty(lty, &rs[0], generics, tpl_mod, self_ty);
                out_types.insert(rs[0].clone(), chosen);
                added = true;
            }
        }
        for gp in generics {
            if let GenericParam::Type(__tp) = gp
                && let TypeGenericParam {
                    name,
                    trait_bound_args,
                    ..
                } = __tp.as_ref()
                && let Some(&lty) = inf_types.get(name)
            {
                for (btp, bta) in trait_bound_args {
                    if matches!(btp.last().map(String::as_str), Some("Borrow" | "BorrowMut"))
                        && bta.len() == 1
                        && let GenericArg::Type(TypeExpr {
                            kind: TypeExprKind::Path { segs: rs, args: ra },
                            ..
                        }) = &bta[0]
                        && rs.len() == 1
                        && ra.is_empty()
                        && !out_types.contains_key(&rs[0])
                    {
                        let chosen =
                            self.resolve_borrow_target_ty(lty, &rs[0], generics, tpl_mod, self_ty);
                        out_types.insert(rs[0].clone(), chosen);
                        added = true;
                    }
                }
            }
        }
        added
    }

    #[allow(clippy::too_many_arguments)]
    pub(in super::super) fn propagate_where_bounds(
        &mut self,
        where_assoc: &[(TypeExpr, Vec<String>, String, TypeExpr)],
        where_traits: &[(TypeExpr, Vec<String>, Vec<GenericArg>)],
        generics: &[GenericParam],
        tpl_mod: usize,
        self_ty: Option<TypeId>,
        base_subst: Option<&SubstEnv>,
        inf_types: &mut BTreeMap<String, TypeId>,
        inf_consts: &mut BTreeMap<String, (i128, TypeId)>,
        allow_fwd: bool,
    ) {
        for _ in 0..3 {
            let before = inf_types.len() + inf_consts.len();
            for (lhs_te, tpath, assoc_name, rhs_te) in where_assoc {
                let Some(lhs_ty) = self
                    .try_resolve_under(lhs_te, tpl_mod, self_ty, base_subst, inf_types, inf_consts)
                else {
                    continue;
                };
                let req_tid = self.sema.resolve_trait_path(tpath, tpl_mod);
                if let Some(actual) = self.sema.resolve_assoc_type(lhs_ty, req_tid, assoc_name) {
                    self.sema.unify_type_expr(
                        rhs_te, actual, generics, inf_types, inf_consts, tpl_mod, self_ty,
                    );
                }
            }
            if allow_fwd {
                let mut borrow_adds = inf_types.clone();
                if self.fill_borrow_target_types(
                    generics,
                    where_traits,
                    tpl_mod,
                    self_ty,
                    base_subst,
                    inf_types,
                    inf_consts,
                    &mut borrow_adds,
                ) {
                    for (k, v) in borrow_adds {
                        inf_types.entry(k).or_insert(v);
                    }
                }
            }
            for (lhs_te, tpath, targs) in where_traits {
                if let Some(lhs_ty) = self
                    .try_resolve_under(lhs_te, tpl_mod, self_ty, base_subst, inf_types, inf_consts)
                {
                    if allow_fwd
                        && !targs.is_empty()
                        && let Some(req_tid) = self.sema.resolve_trait_path(tpath, tpl_mod)
                    {
                        if targs.len() == 1
                            && (Some(req_tid) == self.sema.core_trait_id("borrow", "Borrow")
                                || Some(req_tid) == self.sema.core_trait_id("borrow", "BorrowMut"))
                            && let GenericArg::Type(ate) = &targs[0]
                        {
                            let b_before = inf_types.len() + inf_consts.len();
                            self.sema.unify_type_expr(
                                ate, lhs_ty, generics, inf_types, inf_consts, tpl_mod, self_ty,
                            );
                            if inf_types.len() + inf_consts.len() == b_before {
                                let mut cur = lhs_ty;
                                for _ in 0..4 {
                                    let next = self
                                        .sema
                                        .types
                                        .deref_inner(cur)
                                        .or_else(|| self.sema.box_inner_ty(cur))
                                        .or_else(|| self.sema.rc_inner_ty(cur));
                                    let Some(nt) = next else {
                                        break;
                                    };
                                    if nt == cur {
                                        break;
                                    }
                                    self.sema.unify_type_expr(
                                        ate, nt, generics, inf_types, inf_consts, tpl_mod, self_ty,
                                    );
                                    if inf_types.len() + inf_consts.len() > b_before {
                                        break;
                                    }
                                    cur = nt;
                                }
                            }
                        }
                        if targs.len() == 1
                            && Some(req_tid) == self.sema.core_trait_id("convert", "Into")
                            && let GenericArg::Type(ate) = &targs[0]
                            && self
                                .try_resolve_under(
                                    ate, tpl_mod, self_ty, base_subst, inf_types, inf_consts,
                                )
                                .is_none()
                        {
                            let b_into = inf_types.len() + inf_consts.len();
                            self.sema.unify_type_expr(
                                ate, lhs_ty, generics, inf_types, inf_consts, tpl_mod, self_ty,
                            );
                            if inf_types.len() + inf_consts.len() == b_into
                                && let TypeExprKind::Path { segs: aseg, .. } = &ate.kind
                                && let Some(ate_gid) = self
                                    .sema
                                    .resolve_generic_type_path(aseg, tpl_mod)
                                    .map(|g| self.unwrap_generic_type_alias(g))
                                && let Some(from_tid) = self.sema.core_trait_id("convert", "From")
                            {
                                self.sema.sync_trait_impl_index();
                                let from_cands = self
                                    .sema
                                    .trait_impls_by_trait
                                    .get(&from_tid)
                                    .cloned()
                                    .unwrap_or_default();
                                for fidx in from_cands {
                                    let (fmod, fgens, ftgt, ftargs, fwa, fwt) = {
                                        let fi = &self.sema.trait_impls[fidx];
                                        (
                                            fi.mod_id,
                                            fi.block.generics.clone(),
                                            fi.block.target.clone(),
                                            fi.block
                                                .trait_path
                                                .as_ref()
                                                .map_or_else(Vec::new, |(_, a)| a.clone()),
                                            fi.block.where_assoc_bounds.clone(),
                                            fi.block.where_trait_bounds.clone(),
                                        )
                                    };
                                    let TypeExprKind::Path { segs: ftsegs, .. } = &ftgt.kind else {
                                        continue;
                                    };
                                    if self
                                        .sema
                                        .resolve_generic_type_path(ftsegs, fmod)
                                        .map(|g| self.unwrap_generic_type_alias(g))
                                        != Some(ate_gid)
                                    {
                                        continue;
                                    }
                                    let Some(GenericArg::Type(farg_te)) = ftargs.first() else {
                                        continue;
                                    };
                                    let mut finf_t = BTreeMap::new();
                                    let mut finf_c = BTreeMap::new();
                                    self.sema.unify_type_expr(
                                        farg_te,
                                        lhs_ty,
                                        &fgens,
                                        &mut finf_t,
                                        &mut finf_c,
                                        fmod,
                                        None,
                                    );
                                    if self.try_resolve_under(
                                        farg_te, fmod, None, None, &finf_t, &finf_c,
                                    ) != Some(lhs_ty)
                                    {
                                        continue;
                                    }
                                    let fsub = SubstEnv {
                                        types: finf_t.clone(),
                                        consts: finf_c.clone(),
                                        ..SubstEnv::default()
                                    };
                                    if !self.sema.satisfies_subst_bounds_for_self(
                                        &fsub, &fgens, fmod, None, 1,
                                    ) || !self.sema.satisfies_where_trait_bounds(
                                        &fsub, &fgens, &fwt, fmod, None, 1,
                                    ) {
                                        continue;
                                    }
                                    if !fwa.is_empty() || !fwt.is_empty() {
                                        self.propagate_where_bounds(
                                            &fwa,
                                            &fwt,
                                            &fgens,
                                            fmod,
                                            None,
                                            None,
                                            &mut finf_t,
                                            &mut finf_c,
                                            true,
                                        );
                                    }
                                    if let Some(resolved_tgt) = self.try_resolve_under(
                                        &ftgt, fmod, None, None, &finf_t, &finf_c,
                                    ) {
                                        self.sema.unify_type_expr(
                                            ate,
                                            resolved_tgt,
                                            generics,
                                            inf_types,
                                            inf_consts,
                                            tpl_mod,
                                            self_ty,
                                        );
                                        if inf_types.len() + inf_consts.len() > b_into {
                                            break;
                                        }
                                    }
                                }
                            }
                        }
                        let tr_mod = self.sema.traits[req_tid.0 as usize].mod_id;
                        let tr_gens = self.sema.traits[req_tid.0 as usize].decl.generics.clone();
                        let known: Vec<Option<MonoArg>> = targs
                            .iter()
                            .enumerate()
                            .map(|(gi, ga)| {
                                if let Some(GenericParam::Const(__cp)) = tr_gens.get(gi)
                                    && let ConstGenericParam { ty: cty_te, .. } = __cp.as_ref()
                                {
                                    let cty = self
                                        .sema
                                        .resolve_type(cty_te, tr_mod, None)
                                        .unwrap_or(TY_I128);
                                    let mut merged = base_subst.cloned().unwrap_or_default();
                                    for (k, &v) in inf_types.iter() {
                                        merged.types.insert(k.clone(), v);
                                    }
                                    for (k, &v) in inf_consts.iter() {
                                        merged.consts.insert(k.clone(), v);
                                    }
                                    self.sema.push_subst(merged);
                                    let ev = self.sema.eval_generic_const_arg(
                                        ga,
                                        cty,
                                        tpl_mod,
                                        self_ty,
                                        Span::DUMMY,
                                    );
                                    self.sema.pop_subst();
                                    ev.ok().map(MonoArg::Const)
                                } else if let GenericArg::Type(ate) = ga {
                                    self.try_resolve_under(
                                        ate, tpl_mod, self_ty, base_subst, inf_types, inf_consts,
                                    )
                                    .map(MonoArg::Type)
                                } else {
                                    None
                                }
                            })
                            .collect();
                        let allow_all_none = known.iter().any(Option::is_some)
                            || !matches!(
                                self.sema.traits[req_tid.0 as usize].decl.name.as_str(),
                                "From"
                                    | "Into"
                                    | "TryFrom"
                                    | "TryInto"
                                    | "AsRef"
                                    | "AsMut"
                                    | "Borrow"
                                    | "BorrowMut"
                                    | "PartialEq"
                                    | "PartialOrd"
                                    | "Add"
                                    | "Sub"
                                    | "Mul"
                                    | "Div"
                                    | "Rem"
                                    | "BitAnd"
                                    | "BitOr"
                                    | "BitXor"
                                    | "Shl"
                                    | "Shr"
                                    | "Index"
                                    | "IndexMut"
                                    | "Fn"
                                    | "FnMut"
                                    | "FnOnce"
                            );
                        if known.len() == targs.len()
                            && allow_all_none
                            && known.iter().any(Option::is_none)
                            && let Some(solved) =
                                self.solve_where_trait_bound_fwd(lhs_ty, req_tid, &known, 0)
                        {
                            for (ga, rt) in targs.iter().zip(solved.iter()) {
                                if let (GenericArg::Type(ate), Some(MonoArg::Type(rty))) = (ga, rt)
                                {
                                    self.sema.unify_type_expr(
                                        ate, *rty, generics, inf_types, inf_consts, tpl_mod,
                                        self_ty,
                                    );
                                }
                            }
                        }
                    }
                    continue;
                }
                let Some(req_tid) = self.sema.resolve_trait_path(tpath, tpl_mod) else {
                    continue;
                };
                if Some(req_tid) == self.sema.core_trait_id("iter", "FromIterator")
                    && !matches!(&lhs_te.kind, TypeExprKind::Path { args, .. } if !args.is_empty())
                {
                    continue;
                }
                let mut req_targs = Vec::with_capacity(targs.len());
                let mut all_targs_ok = true;
                for ga in targs {
                    if let GenericArg::Type(ate) = ga {
                        if let Some(t) = self.try_resolve_under(
                            ate, tpl_mod, self_ty, base_subst, inf_types, inf_consts,
                        ) {
                            req_targs.push(t);
                        } else {
                            all_targs_ok = false;
                            break;
                        }
                    }
                }
                if !all_targs_ok || req_targs.is_empty() {
                    continue;
                }
                if tpath.last().map(String::as_str) == Some("Accumulate")
                    && self.nom_parser_ie.is_some()
                    && let Some(ok_ty) = self.try_ok_hint
                {
                    self.sema.unify_type_expr(
                        lhs_te, ok_ty, generics, inf_types, inf_consts, tpl_mod, self_ty,
                    );
                    continue;
                }
                let lhs_outer_gid = match &lhs_te.kind {
                    TypeExprKind::Path { segs, .. } => {
                        self.sema.resolve_generic_type_path(segs, tpl_mod)
                    }
                    _ => None,
                };
                let n = self.sema.trait_impls.len();
                for idx in 0..n {
                    if self.sema.trait_impls[idx].trait_id != Some(req_tid) {
                        continue;
                    }
                    let imp = self.sema.trait_impls[idx].clone();
                    if let Some(lgid) = lhs_outer_gid
                        && let TypeExprKind::Path { segs: tsegs, .. } = &imp.block.target.kind
                        && self.sema.resolve_generic_type_path(tsegs, imp.mod_id) != Some(lgid)
                    {
                        continue;
                    }
                    let Some((_, ref imp_targs)) = imp.block.trait_path else {
                        continue;
                    };
                    if imp_targs.len() != req_targs.len() {
                        continue;
                    }
                    let mut imp_inf_t = BTreeMap::new();
                    let mut imp_inf_c = BTreeMap::new();
                    for (ia, &rt) in imp_targs.iter().zip(req_targs.iter()) {
                        if let GenericArg::Type(ite) = ia {
                            self.sema.unify_type_expr(
                                ite,
                                rt,
                                &imp.block.generics,
                                &mut imp_inf_t,
                                &mut imp_inf_c,
                                imp.mod_id,
                                None,
                            );
                        }
                    }
                    let all_imp_bound = imp.block.generics.iter().all(|gp| match gp {
                        GenericParam::Type(__tp) => {
                            let TypeGenericParam { name, .. } = __tp.as_ref();
                            imp_inf_t.contains_key(name)
                        }
                        GenericParam::Const(__cp) => {
                            let ConstGenericParam { name, .. } = __cp.as_ref();
                            imp_inf_c.contains_key(name)
                        }
                    });
                    if !all_imp_bound {
                        continue;
                    }
                    // Verify resolved impl trait args actually equal `req_targs`.
                    let mut targs_match = true;
                    for (ia, &rt) in imp_targs.iter().zip(req_targs.iter()) {
                        if let GenericArg::Type(ite) = ia
                            && self.try_resolve_under(
                                ite, imp.mod_id, None, None, &imp_inf_t, &imp_inf_c,
                            ) != Some(rt)
                        {
                            targs_match = false;
                            break;
                        }
                    }
                    if !targs_match {
                        continue;
                    }
                    if let Some(resolved_target) = self.try_resolve_under(
                        &imp.block.target,
                        imp.mod_id,
                        None,
                        None,
                        &imp_inf_t,
                        &imp_inf_c,
                    ) {
                        self.sema.unify_type_expr(
                            lhs_te,
                            resolved_target,
                            generics,
                            inf_types,
                            inf_consts,
                            tpl_mod,
                            self_ty,
                        );
                        if self
                            .try_resolve_under(
                                lhs_te, tpl_mod, self_ty, base_subst, inf_types, inf_consts,
                            )
                            .is_some()
                        {
                            break;
                        }
                    }
                }
            }
            if inf_types.len() + inf_consts.len() == before {
                break;
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_check_trait_bound_arg_with_known_args(
        &mut self,
        a: &Expr,
        pte: &TypeExpr,
        generics: &[GenericParam],
        where_trait_bounds: &[(TypeExpr, Vec<String>, Vec<GenericArg>)],
        tpl_mod: usize,
        self_ty: Option<TypeId>,
        eff_impl_subst: Option<&SubstEnv>,
        inf_types: &mut BTreeMap<String, TypeId>,
        inf_consts: &mut BTreeMap<String, (i128, TypeId)>,
    ) -> Option<Result<HirExpr, RustError>> {
        let TypeExprKind::Path {
            segs: psegs,
            args: pargs,
        } = &pte.kind
        else {
            return None;
        };
        if psegs.len() != 1 || !pargs.is_empty() {
            return None;
        }
        let pname = &psegs[0];
        if inf_types.contains_key(pname) {
            return None;
        }
        let mut bounds: Vec<(Vec<String>, Vec<GenericArg>)> = Vec::new();
        for gp in generics {
            if let GenericParam::Type(__tp) = gp
                && let TypeGenericParam {
                    name,
                    trait_bound_args,
                    ..
                } = __tp.as_ref()
                && name == pname
            {
                bounds.extend(trait_bound_args.iter().cloned());
            }
        }
        for (lhs, tp, ta) in where_trait_bounds {
            if !ta.is_empty()
                && matches!(
                    &lhs.kind,
                    TypeExprKind::Path { segs, args }
                        if segs.len() == 1 && args.is_empty() && &segs[0] == pname
                )
            {
                bounds.push((tp.clone(), ta.clone()));
            }
        }
        if bounds.is_empty() {
            // Also check 0-arg trait bounds (e.g. `H: Heuristic`) when `a` is `Wrapper::new(|x| ...)`
            // and there is a unique blanket impl `impl<F: Fn(P...) -> R> Heuristic for Wrapper<F>`.
            let mut zero_arg_tids: Vec<TraitId> = Vec::new();
            for gp in generics {
                if let GenericParam::Type(__tp) = gp
                    && let TypeGenericParam {
                        name, trait_bounds, ..
                    } = __tp.as_ref()
                    && name == pname
                {
                    for tp in trait_bounds {
                        if let Some(tid) = self.sema.resolve_trait_path(tp, tpl_mod) {
                            zero_arg_tids.push(tid);
                        }
                    }
                }
            }
            for (lhs, tp, ta) in where_trait_bounds {
                if ta.is_empty()
                    && matches!(
                        &lhs.kind,
                        TypeExprKind::Path { segs, args }
                            if segs.len() == 1 && args.is_empty() && &segs[0] == pname
                    )
                    && let Some(tid) = self.sema.resolve_trait_path(tp, tpl_mod)
                {
                    zero_arg_tids.push(tid);
                }
            }
            if !zero_arg_tids.is_empty()
                && let ExprKind::Call {
                    callee: w_callee,
                    args: w_args,
                } = &a.kind
                && w_args.len() == 1
                && let ExprKind::Closure {
                    params: cparams, ..
                } = &w_args[0].kind
                && cparams.iter().any(|cp| cp.ty.is_none())
                && let ExprKind::Path {
                    segs: wsegs,
                    args: __pa,
                } = &w_callee.kind
                && wsegs.len() >= 2
                && __pa.parent_ty_args().is_empty()
                && __pa.ty_args().is_empty()
                && let Some(raw_wgid) = self
                    .sema
                    .resolve_generic_type_path(&wsegs[..wsegs.len() - 1], self.mod_id)
            {
                let wgid = self.unwrap_generic_type_alias(raw_wgid);
                self.sema.sync_trait_impl_index();
                for btid in zero_arg_tids {
                    let Some(idxs) = self.sema.trait_impls_by_trait.get(&btid).cloned() else {
                        continue;
                    };
                    let mut found_sig: Option<(Vec<TypeId>, Option<TypeId>)> = None;
                    let mut ambig = false;
                    for imp_idx in idxs {
                        let (imp_mod, block) = {
                            let imp = &self.sema.trait_impls[imp_idx];
                            (imp.mod_id, alloc::rc::Rc::clone(&imp.block))
                        };
                        let TypeExprKind::Path {
                            segs: tsegs,
                            args: targs,
                        } = &block.target.kind
                        else {
                            continue;
                        };
                        if targs.len() != 1
                            || self
                                .sema
                                .resolve_generic_type_path(tsegs, imp_mod)
                                .map(|g| self.unwrap_generic_type_alias(g))
                                != Some(wgid)
                        {
                            continue;
                        }
                        let GenericArg::Type(TypeExpr {
                            kind:
                                TypeExprKind::Path {
                                    segs: fsegs,
                                    args: fargs,
                                },
                            ..
                        }) = &targs[0]
                        else {
                            continue;
                        };
                        if fsegs.len() != 1 || !fargs.is_empty() {
                            continue;
                        }
                        let fb_opt = block
                            .generics
                            .iter()
                            .find_map(|gp| match gp {
                                GenericParam::Type(__tp)
                                    if let TypeGenericParam {
                                        name,
                                        fn_bound: Some(fb),
                                        ..
                                    } = __tp.as_ref()
                                        && name == &fsegs[0] =>
                                {
                                    Some(fb.clone())
                                }
                                _ => None,
                            })
                            .or_else(|| {
                                block.where_trait_bounds.iter().find_map(|(lhs, tp, ta)| {
                                    if tp.len() == 1
                                        && tp[0] == "__fn_bound"
                                        && matches!(
                                            &lhs.kind,
                                            TypeExprKind::Path { segs: ls, args: la }
                                                if ls.len() == 1
                                                    && la.is_empty()
                                                    && ls[0] == fsegs[0]
                                        )
                                        && let Some(GenericArg::Type(TypeExpr {
                                            kind: TypeExprKind::ImplFn(fb),
                                            ..
                                        })) = ta.first()
                                    {
                                        Some(fb.as_ref().clone())
                                    } else {
                                        None
                                    }
                                })
                            });
                        let Some(fb) = fb_opt else {
                            continue;
                        };
                        if fb.params.len() != cparams.len() {
                            continue;
                        }
                        let saved_subst = core::mem::take(&mut self.sema.subst_stack);
                        let mut ps = Vec::with_capacity(fb.params.len());
                        let mut ok = true;
                        for pte in &fb.params {
                            if let Ok(pt) = self.sema.resolve_type(pte, imp_mod, None) {
                                ps.push(pt);
                            } else {
                                ok = false;
                                break;
                            }
                        }
                        let ret_opt = if ok {
                            match &fb.ret {
                                Some(rte) => self.sema.resolve_type(rte, imp_mod, None).ok(),
                                None => Some(TY_UNIT),
                            }
                        } else {
                            None
                        };
                        self.sema.subst_stack = saved_subst;
                        if ok {
                            let sig = (ps, ret_opt);
                            if let Some(ref prev) = found_sig {
                                if prev != &sig {
                                    ambig = true;
                                    break;
                                }
                            } else {
                                found_sig = Some(sig);
                            }
                        }
                    }
                    if !ambig && let Some(csig) = found_sig {
                        let saved_csig = self.expected_closure_sig.take();
                        self.expected_closure_sig = Some(csig);
                        let res = self.check_expr(a, None);
                        self.expected_closure_sig = saved_csig;
                        return Some(res);
                    }
                }
            }
            return None;
        }
        self.sema.sync_trait_impl_index();
        for (tpath, bargs) in bounds {
            if bargs.is_empty() {
                continue;
            }
            let Some(btid) = self.sema.resolve_trait_path(&tpath, tpl_mod) else {
                continue;
            };
            let known_bargs: Vec<Option<TypeId>> = bargs
                .iter()
                .map(|ga| match ga {
                    GenericArg::Type(te) => self.try_resolve_under(
                        te,
                        tpl_mod,
                        self_ty,
                        eff_impl_subst,
                        inf_types,
                        inf_consts,
                    ),
                    GenericArg::Const(_) => None,
                })
                .collect();
            if !known_bargs.iter().any(Option::is_some) {
                continue;
            }
            {
                let (ref_mut_opt, inner_expr) = match &a.kind {
                    ExprKind::Unary {
                        op: UnaryOp::AddrOf,
                        expr,
                    } => (Some(false), expr.as_ref()),
                    ExprKind::Unary {
                        op: UnaryOp::AddrOfMut,
                        expr,
                    } => (Some(true), expr.as_ref()),
                    _ => (None, a),
                };
                let is_default_call = matches!(
                    &inner_expr.kind,
                    ExprKind::Call { callee, args: ca }
                        if ca.is_empty()
                            && matches!(
                                &callee.kind,
                                ExprKind::Path { segs, args: __pa }
                                    if __pa.parent_ty_args().is_empty()
                                        && __pa.ty_args().is_empty()
                                        && segs.len() >= 2
                                        && segs[segs.len() - 2] == "Default"
                                        && segs[segs.len() - 1] == "default"
                            )
                );
                if is_default_call {
                    let def_tid = self.sema.core_trait_id("default", "Default");
                    let concrete_bargs: Vec<TypeId> =
                        known_bargs.iter().flatten().copied().collect();
                    if let Some(&bt) = concrete_bargs.first()
                        && def_tid.is_none_or(|dt| self.sema.type_implements_trait(bt, dt))
                    {
                        let cand_ty = match ref_mut_opt {
                            Some(m) => self.sema.types.intern_ref(m, bt),
                            None => bt,
                        };
                        if self
                            .sema
                            .type_implements_trait_with_args(cand_ty, btid, &concrete_bargs)
                        {
                            return Some(self.check_expr(a, Some(cand_ty)));
                        }
                    }
                }
            }
            if Some(btid) == self.sema.core_trait_id("convert", "Into")
                && let Some(Some(target_ty)) = known_bargs.first()
            {
                if let ExprKind::Array(es) = &a.kind
                    && es.is_empty()
                    && let Some(elem_ty) = self.sema.vec_elem_ty(*target_ty)
                {
                    let arr0 = self.sema.types.intern_array(elem_ty, 0);
                    return Some(self.check_expr(a, Some(arr0)));
                }
                if let Some(tgt_gid) = self.sema.mono_type_origin.get(target_ty).map(|(g, _)| *g)
                    && let ExprKind::Call { callee, .. } = &a.kind
                    && let ExprKind::Path { segs, args: __pa } = &callee.kind
                    && segs.len() >= 2
                    && __pa.parent_ty_args().is_empty()
                    && let Some(arg_gid) = self
                        .sema
                        .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                    && self.unwrap_generic_type_alias(arg_gid)
                        == self.unwrap_generic_type_alias(tgt_gid)
                {
                    return Some(self.check_expr(a, Some(*target_ty)));
                }
            }
            if let ExprKind::Tuple(elems) = &a.kind
                && elems.len() >= 2
            {
                let Some((elem_tid, arg_map)) =
                    self.find_tuple_trait_elem_bound(btid, elems.len(), known_bargs.len())
                else {
                    continue;
                };
                fn expr_contains_closure(e: &Expr) -> bool {
                    match &e.kind {
                        ExprKind::Closure { .. } => true,
                        ExprKind::Call { callee, args } => {
                            expr_contains_closure(callee) || args.iter().any(expr_contains_closure)
                        }
                        ExprKind::MethodCall(__mc) => {
                            let MethodCallExpr { receiver, args, .. } = __mc.as_ref();
                            expr_contains_closure(receiver)
                                || args.iter().any(expr_contains_closure)
                        }
                        ExprKind::Tuple(es) | ExprKind::Array(es) => {
                            es.iter().any(expr_contains_closure)
                        }
                        ExprKind::Block { block, .. } => {
                            block.tail.as_deref().is_some_and(expr_contains_closure)
                        }
                        _ => false,
                    }
                }
                let has_closure_elem = elems.iter().any(expr_contains_closure);
                if !has_closure_elem {
                    continue;
                }
                let mut cur_bargs = known_bargs.clone();
                let mut hir_elems: Vec<Option<HirExpr>> = vec![None; elems.len()];
                let mut first_err: Option<RustError> = None;
                for pass in 0..=elems.len() {
                    let mut progressed = false;
                    let is_last = pass == elems.len();
                    for (k, elem_expr) in elems.iter().enumerate() {
                        if hir_elems[k].is_some() {
                            continue;
                        }
                        let elem_known: Vec<Option<TypeId>> = arg_map
                            .iter()
                            .map(|opt_idx| {
                                opt_idx.and_then(|idx| cur_bargs.get(idx).copied().flatten())
                            })
                            .collect();
                        let csig_opt = self.try_infer_trait_bound_closure_sig(
                            elem_expr,
                            elem_tid,
                            &elem_known,
                        );
                        let should_check = match &csig_opt {
                            Some((_, true)) => true,
                            Some((_, false)) => is_last,
                            None => true,
                        };
                        if !should_check {
                            continue;
                        }
                        let saved_csig = self.expected_closure_sig.take();
                        if let Some((csig, _)) = csig_opt {
                            self.expected_closure_sig = Some(csig);
                        }
                        let res = self.check_expr(elem_expr, None);
                        self.expected_closure_sig = saved_csig;
                        match res {
                            Ok(he) => {
                                let mut elem_out = elem_known;
                                self.update_trait_args_from_impl(elem_tid, he.ty, &mut elem_out);
                                for (opt_idx, resolved_t) in arg_map.iter().zip(elem_out.iter()) {
                                    if let (Some(idx), Some(ty)) = (opt_idx, resolved_t)
                                        && cur_bargs.get(*idx).copied().flatten().is_none()
                                        && let Some(slot) = cur_bargs.get_mut(*idx)
                                    {
                                        *slot = Some(*ty);
                                    }
                                }
                                hir_elems[k] = Some(he);
                                progressed = true;
                            }
                            Err(e) => {
                                first_err = Some(e);
                                break;
                            }
                        }
                    }
                    if first_err.is_some() || hir_elems.iter().all(Option::is_some) || !progressed {
                        break;
                    }
                }
                if let Some(e) = first_err {
                    return Some(Err(e));
                }
                if hir_elems.iter().all(Option::is_some) {
                    for (ga, opt_ty) in bargs.iter().zip(cur_bargs.iter()) {
                        if let (GenericArg::Type(te), Some(ty)) = (ga, opt_ty) {
                            self.sema.unify_type_expr(
                                te, *ty, generics, inf_types, inf_consts, tpl_mod, self_ty,
                            );
                        }
                    }
                    let vals: Vec<HirExpr> = hir_elems.into_iter().flatten().collect();
                    let tys: Vec<TypeId> = vals.iter().map(|h| h.ty).collect();
                    let tup_ty = self.sema.types.intern_tuple(tys);
                    return Some(Ok(HirExpr {
                        kind: HirExprKind::TupleInit(vals),
                        ty: tup_ty,
                        span: a.span,
                    }));
                }
            } else if let Some((csig, true)) =
                self.try_infer_trait_bound_closure_sig(a, btid, &known_bargs)
            {
                let saved_csig = self.expected_closure_sig.take();
                self.expected_closure_sig = Some(csig);
                let res = self.check_expr(a, None);
                self.expected_closure_sig = saved_csig;
                if let Ok(ref he) = res {
                    let mut cur_bargs = known_bargs.clone();
                    self.update_trait_args_from_impl(btid, he.ty, &mut cur_bargs);
                    for (ga, opt_ty) in bargs.iter().zip(cur_bargs.iter()) {
                        if let (GenericArg::Type(te), Some(ty)) = (ga, opt_ty) {
                            self.sema.unify_type_expr(
                                te, *ty, generics, inf_types, inf_consts, tpl_mod, self_ty,
                            );
                        }
                    }
                }
                return Some(res);
            } else if tpath.last().map(String::as_str) == Some("Parser")
                && known_bargs.len() == 3
                && let [Some(i_ty), Some(o_ty), Some(e_ty)] = known_bargs.as_slice()
                && self.sema.traits[btid.0 as usize]
                    .decl
                    .items
                    .iter()
                    .any(|it| matches!(it, TraitItem::Fn(fd) if fd.name == "parse"))
                && let Some(rgid) = self.sema.core_result_gid()
                && let tmod = self.sema.traits[btid.0 as usize].mod_id
                && let Some(egid) = self
                    .sema
                    .resolve_generic_type_path(&[String::from("Err")], tmod)
                    .or_else(|| {
                        self.sema.resolve_generic_type_path(
                            &[String::from("crate"), String::from("Err")],
                            tmod,
                        )
                    })
                && let Ok(nom_err_ty) = self.sema.instantiate_generic_type_mono(
                    egid,
                    vec![MonoArg::Type(*e_ty)],
                    a.span,
                )
                && let ok_tup = self.sema.types.intern_tuple(vec![*i_ty, *o_ty])
                && let Ok(ires_ty) = self.sema.instantiate_generic_type_mono(
                    rgid,
                    vec![MonoArg::Type(ok_tup), MonoArg::Type(nom_err_ty)],
                    a.span,
                )
            {
                let saved_csig = self.expected_closure_sig.take();
                self.expected_closure_sig = Some((vec![*i_ty], Some(ires_ty)));
                let res = self.check_expr(a, None);
                self.expected_closure_sig = saved_csig;
                return Some(res);
            }
        }
        None
    }

    pub(super) fn find_tuple_trait_elem_bound(
        &self,
        btid: TraitId,
        arity: usize,
        num_targs: usize,
    ) -> Option<(TraitId, Vec<Option<usize>>)> {
        let idxs = self.sema.trait_impls_by_trait.get(&btid)?;
        for &imp_idx in idxs {
            let imp = &self.sema.trait_impls[imp_idx];
            let TypeExprKind::Tuple(t_elems) = &imp.block.target.kind else {
                continue;
            };
            if t_elems.len() != arity {
                continue;
            }
            let Some((_, ref imp_targs)) = imp.block.trait_path else {
                continue;
            };
            if imp_targs.len() != num_targs {
                continue;
            }
            let targ_names: Vec<Option<&str>> = imp_targs
                .iter()
                .map(|ga| match ga {
                    GenericArg::Type(TypeExpr {
                        kind: TypeExprKind::Path { segs, args },
                        ..
                    }) if segs.len() == 1 && args.is_empty() => Some(segs[0].as_str()),
                    _ => None,
                })
                .collect();
            let TypeExprKind::Path {
                segs: e0_segs,
                args: e0_args,
            } = &t_elems[0].kind
            else {
                continue;
            };
            if e0_segs.len() != 1 || !e0_args.is_empty() {
                continue;
            }
            let e0_name = e0_segs[0].as_str();
            let bound_opt = imp
                .block
                .generics
                .iter()
                .find_map(|gp| match gp {
                    GenericParam::Type(__tp)
                        if let TypeGenericParam {
                            name,
                            trait_bound_args,
                            ..
                        } = __tp.as_ref()
                            && name == e0_name =>
                    {
                        trait_bound_args.first().cloned()
                    }
                    _ => None,
                })
                .or_else(|| {
                    imp.block
                        .where_trait_bounds
                        .iter()
                        .find_map(|(lhs, tp, ta)| {
                            if !ta.is_empty()
                                && matches!(
                                    &lhs.kind,
                                    TypeExprKind::Path { segs, args }
                                        if segs.len() == 1 && args.is_empty() && segs[0] == e0_name
                                )
                            {
                                Some((tp.clone(), ta.clone()))
                            } else {
                                None
                            }
                        })
                });
            let Some((et_path, et_args)) = bound_opt else {
                continue;
            };
            let Some(elem_tid) = self.sema.resolve_trait_path(&et_path, imp.mod_id) else {
                continue;
            };
            let arg_map: Vec<Option<usize>> = et_args
                .iter()
                .map(|ga| match ga {
                    GenericArg::Type(TypeExpr {
                        kind: TypeExprKind::Path { segs, args },
                        ..
                    }) if segs.len() == 1 && args.is_empty() => targ_names
                        .iter()
                        .position(|tn| *tn == Some(segs[0].as_str())),
                    _ => None,
                })
                .collect();
            return Some((elem_tid, arg_map));
        }
        None
    }

    pub(super) fn update_trait_args_from_impl(
        &mut self,
        req_tid: TraitId,
        concrete_ty: TypeId,
        known_targs: &mut [Option<TypeId>],
    ) {
        if known_targs.iter().all(Option::is_some) {
            return;
        }
        let cands = self
            .sema
            .collect_trait_impl_candidates(req_tid, concrete_ty);
        for imp_idx in cands {
            let (imp_mod, block) = {
                let imp = &self.sema.trait_impls[imp_idx];
                (imp.mod_id, alloc::rc::Rc::clone(&imp.block))
            };
            let Some((_, ref imp_targs)) = block.trait_path else {
                continue;
            };
            if imp_targs.len() != known_targs.len() {
                continue;
            }
            let Some(subst) =
                self.sema
                    .match_impl_target(&block.generics, &block.target, concrete_ty, imp_mod)
            else {
                continue;
            };
            let mut matched = true;
            let mut out: Vec<Option<TypeId>> = Vec::with_capacity(known_targs.len());
            self.sema.push_subst(subst);
            for (ga, known) in imp_targs.iter().zip(known_targs.iter()) {
                let resolved = match ga {
                    GenericArg::Type(te) => {
                        self.sema.resolve_type(te, imp_mod, Some(concrete_ty)).ok()
                    }
                    GenericArg::Const(_) => None,
                };
                if let (Some(k), Some(r)) = (known, resolved)
                    && *k != r
                {
                    matched = false;
                    break;
                }
                out.push(resolved);
            }
            self.sema.pop_subst();
            if matched {
                for (slot, r) in known_targs.iter_mut().zip(out) {
                    if slot.is_none() && r.is_some() {
                        *slot = r;
                    }
                }
                return;
            }
        }
    }

    #[allow(clippy::type_complexity)]
    pub(super) fn try_infer_trait_bound_closure_sig(
        &mut self,
        expr: &Expr,
        req_tid: TraitId,
        known_targs: &[Option<TypeId>],
    ) -> Option<((Vec<TypeId>, Option<TypeId>), bool)> {
        let find_fn_bound = |pte: &TypeExpr,
                             gens: &[GenericParam],
                             where_tb: &[(TypeExpr, Vec<String>, Vec<GenericArg>)]|
         -> Option<FnBound> {
            let unwrapped = match &pte.kind {
                TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                _ => pte,
            };
            match &unwrapped.kind {
                TypeExprKind::ImplFn(fb) => Some(fb.as_ref().clone()),
                TypeExprKind::Path { segs, args } if segs.len() == 1 && args.is_empty() => gens
                    .iter()
                    .find_map(|gp| match gp {
                        GenericParam::Type(__tp)
                            if let TypeGenericParam {
                                name,
                                fn_bound: Some(fb),
                                ..
                            } = __tp.as_ref()
                                && name == &segs[0] =>
                        {
                            Some(fb.clone())
                        }
                        _ => None,
                    })
                    .or_else(|| {
                        where_tb.iter().find_map(|(lhs, tp, ta)| {
                            if tp.len() == 1
                                && tp[0] == "__fn_bound"
                                && matches!(
                                    &lhs.kind,
                                    TypeExprKind::Path { segs: ls, args: la }
                                        if ls.len() == 1 && la.is_empty() && ls[0] == segs[0]
                                )
                                && let Some(GenericArg::Type(TypeExpr {
                                    kind: TypeExprKind::ImplFn(fb),
                                    ..
                                })) = ta.first()
                            {
                                Some(fb.as_ref().clone())
                            } else {
                                None
                            }
                        })
                    }),
                _ => None,
            }
        };
        let match_target_via_trait = |this: &mut Self,
                                      ret_gid: GenericTypeId,
                                      ret_args: &[GenericArg],
                                      fn_gens: &[GenericParam],
                                      fn_mod: usize,
                                      fn_t: &mut BTreeMap<String, TypeId>,
                                      fn_c: &mut BTreeMap<String, (i128, TypeId)>|
         -> bool {
            let Some(idxs) = this.sema.trait_impls_by_trait.get(&req_tid).cloned() else {
                return false;
            };
            for imp_idx in idxs {
                let (imp_mod, block) = {
                    let imp = &this.sema.trait_impls[imp_idx];
                    (imp.mod_id, alloc::rc::Rc::clone(&imp.block))
                };
                let TypeExprKind::Path {
                    segs: tsegs,
                    args: targs,
                } = &block.target.kind
                else {
                    continue;
                };
                let Some(tgid) = this
                    .sema
                    .resolve_generic_type_path(tsegs, imp_mod)
                    .map(|g| this.unwrap_generic_type_alias(g))
                else {
                    continue;
                };
                if tgid != ret_gid || targs.len() != ret_args.len() {
                    continue;
                }
                let Some((_, ref imp_targs)) = block.trait_path else {
                    continue;
                };
                if imp_targs.len() != known_targs.len() {
                    continue;
                }
                let mut ti_t = BTreeMap::new();
                let mut ti_c = BTreeMap::new();
                for (ga, known) in imp_targs.iter().zip(known_targs.iter()) {
                    if let (GenericArg::Type(te), Some(kty)) = (ga, known) {
                        this.sema.unify_type_expr(
                            te,
                            *kty,
                            &block.generics,
                            &mut ti_t,
                            &mut ti_c,
                            imp_mod,
                            None,
                        );
                    }
                }
                if ti_t.is_empty() && ti_c.is_empty() {
                    continue;
                }
                let mut bound_any = false;
                for (rga, tga) in ret_args.iter().zip(targs.iter()) {
                    if let (GenericArg::Type(rte), GenericArg::Type(tte)) = (rga, tga)
                        && let Some(kty) =
                            this.try_resolve_under(tte, imp_mod, None, None, &ti_t, &ti_c)
                    {
                        this.sema
                            .unify_type_expr(rte, kty, fn_gens, fn_t, fn_c, fn_mod, None);
                        bound_any = true;
                    }
                }
                if bound_any {
                    return true;
                }
            }
            false
        };

        match &expr.kind {
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr {
                    receiver,
                    method,
                    ty_args,
                    args,
                } = __mc.as_ref()
                    && ty_args.is_empty()
                    && args.len() == 1
                    && matches!(args[0].kind, ExprKind::Closure { .. }) =>
            {
                let raw_rty = self.quick_infer_expr_ty(receiver)?;
                let rty = self.sema.types.deref_inner(raw_rty).unwrap_or(raw_rty);
                let (_, imp_subst, fdecl, _, fn_mod, _) = self
                    .sema
                    .find_generic_impl_method(rty, method)
                    .or_else(|| self.sema.find_trait_impl_method(rty, method, None))?;
                let ret_te = fdecl.ret.as_ref()?;
                let (umod, exp_ret) = self.expand_type_alias_for_unify(fn_mod, ret_te.clone());
                let TypeExprKind::Path {
                    segs: rsegs,
                    args: rargs,
                } = &exp_ret.kind
                else {
                    return None;
                };
                let ret_gid = self
                    .sema
                    .resolve_generic_type_path(rsegs, umod)
                    .map(|g| self.unwrap_generic_type_alias(g))?;
                let mut fn_t = BTreeMap::new();
                let mut fn_c = BTreeMap::new();
                if !match_target_via_trait(
                    self,
                    ret_gid,
                    rargs,
                    &fdecl.generics,
                    fn_mod,
                    &mut fn_t,
                    &mut fn_c,
                ) {
                    return None;
                }
                let p1_te = fdecl.params.get(1).and_then(|p| match p {
                    FnParam::Typed { ty, .. } => Some(ty),
                    _ => None,
                })?;
                let fb = find_fn_bound(p1_te, &fdecl.generics, &fdecl.where_trait_bounds)?;
                let mut resolved_ps = Vec::with_capacity(fb.params.len());
                let mut ready = true;
                for fp in &fb.params {
                    if let Some(pt) = self.try_resolve_under(
                        fp,
                        fn_mod,
                        Some(rty),
                        Some(&imp_subst),
                        &fn_t,
                        &fn_c,
                    ) {
                        resolved_ps.push(pt);
                    } else {
                        ready = false;
                        break;
                    }
                }
                let resolved_ret = fb.ret.as_deref().and_then(|fr| {
                    self.try_resolve_under(fr, fn_mod, Some(rty), Some(&imp_subst), &fn_t, &fn_c)
                });
                Some(((resolved_ps, resolved_ret), ready))
            }
            ExprKind::Call { callee, args }
                if args.len() == 1 && matches!(args[0].kind, ExprKind::Closure { .. }) =>
            {
                let ExprKind::Path { segs, args: __pa } = &callee.kind else {
                    return None;
                };
                let parent_ty_args = __pa.parent_ty_args();
                let ty_args = __pa.ty_args();
                if segs.len() < 2 || !parent_ty_args.is_empty() || !ty_args.is_empty() {
                    return None;
                }
                let gid = self
                    .sema
                    .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                    .map(|g| self.unwrap_generic_type_alias(g))?;
                let fn_name = segs.last()?.as_str();
                let (_, imp, fdecl, _) = self
                    .sema
                    .find_generic_impl_for_type_template(gid, fn_name)?;
                let TypeExprKind::Path {
                    args: target_args, ..
                } = &imp.block.target.kind
                else {
                    return None;
                };
                let mut all_gens = imp.block.generics.clone();
                all_gens.extend(fdecl.generics.iter().cloned());
                let mut all_where = fdecl.where_trait_bounds.clone();
                all_where.extend(imp.block.where_trait_bounds.iter().cloned());
                let mut fn_t = BTreeMap::new();
                let mut fn_c = BTreeMap::new();
                if !match_target_via_trait(
                    self,
                    gid,
                    target_args,
                    &all_gens,
                    imp.mod_id,
                    &mut fn_t,
                    &mut fn_c,
                ) {
                    return None;
                }
                let p0_te = fdecl.params.first().and_then(|p| match p {
                    FnParam::Typed { ty, .. } => Some(ty),
                    _ => None,
                })?;
                let fb = find_fn_bound(p0_te, &all_gens, &all_where)?;
                let mut resolved_ps = Vec::with_capacity(fb.params.len());
                let mut ready = true;
                for fp in &fb.params {
                    if let Some(pt) =
                        self.try_resolve_under(fp, imp.mod_id, None, None, &fn_t, &fn_c)
                    {
                        resolved_ps.push(pt);
                    } else {
                        ready = false;
                        break;
                    }
                }
                let resolved_ret = fb.ret.as_deref().and_then(|fr| {
                    self.try_resolve_under(fr, imp.mod_id, None, None, &fn_t, &fn_c)
                });
                Some(((resolved_ps, resolved_ret), ready))
            }
            _ => None,
        }
    }

    pub(super) fn infer_some_option_from_trait_bound(
        &mut self,
        a: &Expr,
        pte: &TypeExpr,
        decl: &FnDecl,
        tpl_mod: usize,
    ) -> Option<TypeId> {
        let ExprKind::Call {
            callee,
            args: cargs,
        } = &a.kind
        else {
            return None;
        };
        if cargs.len() != 1 {
            return None;
        }
        let inner_needs_hint = super::super::expr_needs_inference_hint(&cargs[0])
            || matches!(
                &cargs[0].kind,
                ExprKind::MethodCall(__mc) if { let MethodCallExpr {
                    method,
                    ty_args,
                    args: margs,
                    ..
                } = __mc.as_ref(); matches!(method.as_str(), "into" | "try_into" | "collect" | "parse")
                    && ty_args.is_empty()
                    && margs.is_empty() });
        if !inner_needs_hint {
            return None;
        }
        let ExprKind::Path {
            segs: csegs,
            args: __pa,
        } = &callee.kind
        else {
            return None;
        };
        let cpta = __pa.parent_ty_args();
        let cta = __pa.ty_args();
        if !cpta.is_empty() || !cta.is_empty() || csegs.last().map(String::as_str) != Some("Some") {
            return None;
        }
        let TypeExprKind::Path { segs, args: pargs } = &pte.kind else {
            return None;
        };
        if segs.len() != 1 || !pargs.is_empty() {
            return None;
        }
        let gp_name = &segs[0];
        let GenericParam::Type(__tp) = decl
            .generics
            .iter()
            .find(|gp| matches!(gp, GenericParam::Type(__tp2) if { let TypeGenericParam { name, .. } = __tp2.as_ref(); name == gp_name }))?
        else {
            return None;
        };
        let TypeGenericParam { trait_bounds, .. } = __tp.as_ref();
        let opt_gid = self.sema.core_option_gid()?;
        let mut bound_paths: Vec<&[String]> = trait_bounds.iter().map(Vec::as_slice).collect();
        for (lhs, tp, targs) in &decl.where_trait_bounds {
            if targs.is_empty()
                && matches!(
                    &lhs.kind,
                    TypeExprKind::Path { segs: ws, args: wa }
                        if ws.len() == 1 && wa.is_empty() && &ws[0] == gp_name
                )
            {
                bound_paths.push(tp.as_slice());
            }
        }
        for bpath in bound_paths {
            if let Some(btid) = self.sema.resolve_trait_path(bpath, tpl_mod)
                && let Some(spec_ty) =
                    self.find_unique_concrete_trait_target_for_method(opt_gid, "", Some(btid))
            {
                return Some(spec_ty);
            }
        }
        None
    }

    pub(in super::super) fn seed_nom_parser_generics(
        &self,
        decl: &FnDecl,
        tpl_mod: usize,
        inf_types: &mut BTreeMap<String, TypeId>,
    ) -> bool {
        let Some((nom_i, raw_nom_e)) = self.nom_parser_ie else {
            return false;
        };
        if decl.generics.is_empty() {
            return false;
        }
        // In winnow 0.5.x, `Parser::parse_next` returns `PResult<O, E> = Result<O, ErrMode<E>>`,
        // so `E` is the inner error inside `ErrMode<E>` rather than `ErrMode<E>` itself.
        let is_presult_winnow = {
            let mut found_presult = false;
            let parser_tid = self
                .sema
                .resolve_trait_path(&[String::from("Parser")], tpl_mod)
                .or_else(|| {
                    self.sema.resolve_trait_path(
                        &[String::from("crate"), String::from("Parser")],
                        tpl_mod,
                    )
                });
            if let Some(tid) = parser_tid {
                found_presult = self.sema.traits[tid.0 as usize]
                    .decl
                    .items
                    .iter()
                    .any(|it| {
                        matches!(
                            it,
                            TraitItem::Fn(fd)
                                if fd.name == "parse_next"
                                    && matches!(
                                        fd.ret.as_ref().map(|r| &r.kind),
                                        Some(TypeExprKind::Path { segs, .. })
                                            if matches!(
                                                segs.last().map(String::as_str),
                                                Some("PResult" | "ModalResult")
                                            )
                                    )
                        )
                    });
            }
            found_presult
        };
        let nom_e = if is_presult_winnow
            && let Some((egid, emargs)) = self.sema.mono_type_origin.get(&raw_nom_e)
            && self.sema.generic_types[egid.0 as usize].name == "ErrMode"
            && emargs.len() == 1
            && let MonoArg::Type(inner_e) = emargs[0]
        {
            inner_e
        } else {
            raw_nom_e
        };
        let is_gp = |s: &str| {
            decl.generics
                .iter()
                .any(|gp| matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == s }))
        };
        let bare_gp = |te: &TypeExpr| -> Option<String> {
            match &te.kind {
                TypeExprKind::Path { segs, args }
                    if segs.len() == 1 && args.is_empty() && is_gp(&segs[0]) =>
                {
                    Some(segs[0].clone())
                }
                _ => None,
            }
        };
        let mut added = false;
        let bind =
            |inf: &mut BTreeMap<String, TypeId>, gname: String, ty: TypeId, flag: &mut bool| {
                if let alloc::collections::btree_map::Entry::Vacant(e) = inf.entry(gname) {
                    e.insert(ty);
                    *flag = true;
                }
            };
        let inspect_iresult =
            |te: &TypeExpr, inf: &mut BTreeMap<String, TypeId>, flag: &mut bool| {
                if let TypeExprKind::Path { segs, args } = &te.kind
                    && segs.last().map(String::as_str) == Some("IResult")
                {
                    if let Some(GenericArg::Type(i_te)) = args.first()
                        && let Some(gn) = bare_gp(i_te)
                    {
                        bind(inf, gn, nom_i, flag);
                    }
                    if let Some(GenericArg::Type(e_te)) = args.get(2)
                        && let Some(gn) = bare_gp(e_te)
                    {
                        bind(inf, gn, nom_e, flag);
                    }
                }
            };
        if let Some(ret_te) = &decl.ret {
            match &ret_te.kind {
                TypeExprKind::ImplFn(fb) => {
                    if let Some(fr) = fb.ret.as_deref() {
                        inspect_iresult(fr, inf_types, &mut added);
                        if added
                            && fb.params.len() == 1
                            && let Some(gn) = bare_gp(&fb.params[0])
                        {
                            bind(inf_types, gn, nom_i, &mut added);
                        }
                    }
                }
                TypeExprKind::ImplTrait(__it) => {
                    let ImplTraitTypeExpr {
                        bound_args,
                        assoc_bounds,
                        ..
                    } = __it.as_ref();
                    for (bp, ba) in bound_args {
                        if bp.last().map(String::as_str) == Some("Parser") {
                            if let Some(GenericArg::Type(i_te)) = ba.first()
                                && let Some(gn) = bare_gp(i_te)
                            {
                                bind(inf_types, gn, nom_i, &mut added);
                            }
                            if ba.len() >= 3
                                && let Some(GenericArg::Type(e_te)) = ba.get(2)
                                && let Some(gn) = bare_gp(e_te)
                            {
                                bind(inf_types, gn, nom_e, &mut added);
                            }
                        }
                    }
                    for (bp, aname, ate) in assoc_bounds {
                        if bp.last().map(String::as_str) == Some("Parser") {
                            if aname == "Error"
                                && let Some(gn) = bare_gp(ate)
                            {
                                bind(inf_types, gn, nom_e, &mut added);
                            } else if aname == "Output"
                                && let Some(ok_ty) = self.try_ok_hint
                                && let Some(gn) = bare_gp(ate)
                            {
                                bind(inf_types, gn, ok_ty, &mut added);
                            }
                        }
                    }
                }
                _ => inspect_iresult(ret_te, inf_types, &mut added),
            }
        }
        for gp in &decl.generics {
            if let GenericParam::Type(__tp) = gp
                && let TypeGenericParam {
                    name,
                    trait_bound_args,
                    ..
                } = __tp.as_ref()
            {
                for (bp, ba) in trait_bound_args {
                    if matches!(
                        bp.last().map(String::as_str),
                        Some("ParseError" | "ParserError")
                    ) {
                        bind(inf_types, name.clone(), nom_e, &mut added);
                        if let Some(GenericArg::Type(i_te)) = ba.first()
                            && let Some(gn) = bare_gp(i_te)
                        {
                            bind(inf_types, gn, nom_i, &mut added);
                        }
                    }
                }
            }
        }
        for (lhs, bp, ba) in &decl.where_trait_bounds {
            if matches!(
                bp.last().map(String::as_str),
                Some("ParseError" | "ParserError")
            ) {
                if let Some(gn) = bare_gp(lhs) {
                    bind(inf_types, gn, nom_e, &mut added);
                }
                if let Some(GenericArg::Type(i_te)) = ba.first()
                    && let Some(gn) = bare_gp(i_te)
                {
                    bind(inf_types, gn, nom_i, &mut added);
                }
            }
        }
        added
    }
}
