//! Closure signature and sibling closure-array return hint inference.

use super::*;

impl<'a> BodyChecker<'a> {
    pub(in super::super) fn infer_closure_sig_hint(
        &mut self,
        name: &str,
        rem_stmts: &[Stmt],
        tail: Option<&Expr>,
        block_expected: Option<TypeId>,
    ) -> Option<(Vec<TypeId>, Option<TypeId>)> {
        let env_mark = self.hint_env.len();
        let saved_cli = self.closure_local_inits.clone();
        let mut found: Option<(Vec<TypeId>, Option<TypeId>)> = None;
        for (si, st) in rem_stmts.iter().enumerate() {
            match &st.kind {
                StmtKind::Let(__ls) => {
                    let LetStmt { pat, ty, init, .. } = __ls.as_ref();
                    let ann = ty
                        .as_ref()
                        .filter(|te| !type_expr_has_infer(te))
                        .and_then(|te| self.sema.resolve_type(te, self.mod_id, self.self_ty).ok())
                        .or_else(|| {
                            if let PatKind::Ident {
                                name: vname,
                                subpat: None,
                                ..
                            } = &pat.kind
                                && vname != name
                            {
                                self.infer_local_hint(
                                    vname,
                                    &rem_stmts[si + 1..],
                                    tail,
                                    block_expected,
                                )
                                .filter(|&t| !self.sema.types.is_unsized(t))
                                .or_else(|| {
                                    let te = ty.as_ref()?;
                                    let TypeExprKind::Path { segs, .. } = &te.kind else {
                                        return None;
                                    };
                                    let vgid = self.sema.core_vec_gid()?;
                                    let rgid =
                                        self.sema.resolve_generic_type_path(segs, self.mod_id)?;
                                    if self.unwrap_generic_type_alias(rgid) != vgid {
                                        return None;
                                    }
                                    let raw_it = self.infer_iter_item_hint_from_uses(
                                        vname,
                                        &rem_stmts[si + 1..],
                                        tail,
                                        block_expected,
                                    )?;
                                    let elem_ty =
                                        self.sema.types.deref_inner(raw_it).unwrap_or(raw_it);
                                    if self.sema.types.is_unsized(elem_ty) {
                                        return None;
                                    }
                                    self.sema
                                        .instantiate_generic_type_mono(
                                            vgid,
                                            vec![MonoArg::Type(elem_ty)],
                                            st.span,
                                        )
                                        .ok()
                                })
                            } else {
                                None
                            }
                        });
                    if let Some(ie) = init
                        && ann.is_none()
                        && let PatKind::Ident {
                            name: vname,
                            subpat: None,
                            ..
                        } = &pat.kind
                        && vname != name
                        && let ExprKind::MethodCall(__mc) = &ie.kind
                        && let MethodCallExpr {
                            receiver: mrecv,
                            method: mm,
                            args: margs,
                            ..
                        } = __mc.as_ref()
                        && mm == "map"
                        && margs.len() == 1
                        && is_var_path(&margs[0], name)
                        && let Some(ret_item) = self.infer_iter_item_hint_from_uses(
                            vname,
                            &rem_stmts[si + 1..],
                            tail,
                            block_expected,
                        )
                    {
                        let p_sig = self
                            .quick_infer_expr_ty(mrecv)
                            .and_then(|rty| self.method_param_closure_hint(rty, mm, 0))
                            .map(|(ps, _)| ps)
                            .unwrap_or_default();
                        found = Some((p_sig, Some(ret_item)));
                        break;
                    }
                    if let Some(ie) = init
                        && self.closure_sig_infer_depth < 6
                        && let PatKind::Ident {
                            name: cname,
                            subpat: None,
                            ..
                        } = &pat.kind
                        && cname != name
                        && let ExprKind::Closure {
                            params: cparams,
                            body: cbody,
                            ..
                        } = &ie.kind
                        && !cparams.iter().any(|cp| pat_binds_name(&cp.pat, name))
                        && (cparams.is_empty()
                            || cparams
                                .iter()
                                .any(|cp| cp.ty.as_ref().is_none_or(type_expr_has_infer)))
                        && expr_mentions_ident(cbody, name)
                    {
                        let saved_kph = core::mem::take(&mut self.closure_known_param_hints);
                        self.closure_known_param_hints = cparams
                            .iter()
                            .map(|cp| {
                                cp.ty
                                    .as_ref()
                                    .filter(|te| !type_expr_has_infer(te))
                                    .and_then(|te| {
                                        self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                                    })
                            })
                            .collect();
                        self.closure_sig_infer_depth += 1;
                        let cname_sig = self.infer_closure_sig_hint(
                            cname,
                            &rem_stmts[si + 1..],
                            tail,
                            block_expected,
                        );
                        self.closure_sig_infer_depth -= 1;
                        self.closure_known_param_hints = saved_kph;
                        if let Some((cname_ps, cname_ret)) = cname_sig {
                            let cmark = self.hint_env.len();
                            for (pi, cp) in cparams.iter().enumerate() {
                                let pty = if let Some(te) = &cp.ty {
                                    if type_expr_has_infer(te) {
                                        cname_ps.get(pi).copied().and_then(|et| {
                                            self.resolve_partial_type_expr(te, et).ok()
                                        })
                                    } else {
                                        self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                                    }
                                } else {
                                    cname_ps.get(pi).copied()
                                };
                                if let Some(pt) = pty {
                                    self.push_pat_hint_bindings(&cp.pat, pt, name);
                                }
                            }
                            let inner_sig = self.scan_expr_for_closure_sig(name, cbody, cname_ret);
                            self.hint_env.truncate(cmark);
                            if let Some(sig) = inner_sig {
                                let complete = sig.1.is_some()
                                    && (!sig.0.is_empty()
                                        || self.closure_known_param_hints.is_empty());
                                if complete {
                                    found = Some(sig);
                                    break;
                                } else {
                                    found = Some(match found {
                                        None => sig,
                                        Some((fp, fr)) => {
                                            let merged_params = if fp.is_empty() {
                                                sig.0
                                            } else if fp.len() == sig.0.len() {
                                                fp.iter()
                                                    .zip(sig.0.iter())
                                                    .map(|(&a, &b)| {
                                                        if a == TY_I32
                                                            && b != TY_I32
                                                            && self.sema.types.is_int(b)
                                                        {
                                                            b
                                                        } else if let Some(u) =
                                                            self.unify_ref_deref_branch(a, b)
                                                        {
                                                            u
                                                        } else {
                                                            a
                                                        }
                                                    })
                                                    .collect()
                                            } else {
                                                fp
                                            };
                                            (merged_params, fr.or(sig.1))
                                        }
                                    });
                                }
                            }
                        }
                    }
                    if let Some(ie) = init
                        && ann.is_none()
                        && let PatKind::Tuple {
                            elems: pelems,
                            rest_pos: None,
                        } = &pat.kind
                    {
                        if let ExprKind::Tuple(ies) = &ie.kind
                            && ies.len() == pelems.len()
                        {
                            for (ep, ie_i) in pelems.iter().zip(ies.iter()) {
                                if !expr_mentions_ident(ie_i, name) {
                                    continue;
                                }
                                let elem_ann = if let PatKind::Ident {
                                    name: vname,
                                    subpat: None,
                                    ..
                                } = &ep.kind
                                    && vname != name
                                {
                                    self.infer_local_hint(
                                        vname,
                                        &rem_stmts[si + 1..],
                                        tail,
                                        block_expected,
                                    )
                                    .filter(|&t| !self.sema.types.is_unsized(t))
                                } else {
                                    None
                                };
                                if let Some(sig) =
                                    self.scan_expr_for_closure_sig(name, ie_i, elem_ann)
                                {
                                    found = Some(sig);
                                    break;
                                }
                            }
                            if found.is_some() {
                                break;
                            }
                        }
                        let parse_inner = match &ie.kind {
                            ExprKind::Try(inner) => inner.as_ref(),
                            _ => ie,
                        };
                        if pelems.len() == 2
                            && let ExprKind::MethodCall(__mc) = &parse_inner.kind
                            && let MethodCallExpr {
                                receiver: preceiver,
                                method: pm,
                                args: pargs,
                                ..
                            } = __mc.as_ref()
                            && matches!(pm.as_str(), "parse" | "parse_complete")
                            && pargs.len() == 1
                            && expr_mentions_ident(preceiver, name)
                        {
                            fn peel_nom_parser(mut e: &Expr) -> (&Expr, bool) {
                                let mut had_opt = false;
                                for _ in 0..8 {
                                    let ExprKind::Call { callee, args } = &e.kind else {
                                        break;
                                    };
                                    let ExprKind::Path { segs, .. } = &callee.kind else {
                                        break;
                                    };
                                    match (segs.last().map(String::as_str), args.len()) {
                                        (Some("terminated"), 2) => e = &args[0],
                                        (Some("preceded"), 2) => e = &args[1],
                                        (Some("delimited"), 3) => e = &args[1],
                                        (Some("opt"), 1) => {
                                            had_opt = true;
                                            e = &args[0];
                                        }
                                        _ => break,
                                    }
                                }
                                (e, had_opt)
                            }
                            fn collect_nom_pairs<'a>(
                                p: &'a Pat,
                                e: &'a Expr,
                                had_opt: bool,
                                out: &mut Vec<(&'a str, &'a Expr, bool)>,
                            ) {
                                let (peeled, o2) = peel_nom_parser(e);
                                let opt = had_opt || o2;
                                match (&p.kind, &peeled.kind) {
                                    (
                                        PatKind::Tuple {
                                            elems: ps,
                                            rest_pos: None,
                                        },
                                        ExprKind::Tuple(es),
                                    ) if ps.len() == es.len() => {
                                        for (pp, ee) in ps.iter().zip(es.iter()) {
                                            collect_nom_pairs(pp, ee, opt, out);
                                        }
                                    }
                                    (
                                        PatKind::Ident {
                                            name: vn,
                                            subpat: None,
                                            ..
                                        },
                                        _,
                                    ) => {
                                        out.push((vn.as_str(), peeled, opt));
                                    }
                                    _ => {}
                                }
                            }
                            let mut pairs = Vec::new();
                            collect_nom_pairs(&pelems[1], preceiver, false, &mut pairs);
                            for (vn, pe, opt_wrapped) in pairs {
                                if vn == name {
                                    continue;
                                }
                                if let ExprKind::Call {
                                    callee,
                                    args: cargs,
                                } = &pe.kind
                                    && is_var_path(callee, name)
                                    && cargs.len() == 1
                                    && is_untyped_int_expr(&cargs[0])
                                    && let Some(raw_ht) = self.infer_local_hint(
                                        vn,
                                        &rem_stmts[si + 1..],
                                        tail,
                                        block_expected,
                                    )
                                {
                                    let eff_ht = if opt_wrapped
                                        && let Some((og, ma)) =
                                            self.sema.mono_type_origin.get(&raw_ht)
                                        && Some(*og) == self.sema.core_option_gid()
                                        && let Some(&MonoArg::Type(it)) = ma.first()
                                    {
                                        it
                                    } else {
                                        raw_ht
                                    };
                                    if self.sema.types.is_int(eff_ht) {
                                        found = Some((vec![eff_ht], None));
                                        break;
                                    }
                                }
                            }
                            if found.is_some() {
                                break;
                            }
                        }
                    }
                    if let Some(ie) = init
                        && let Some(sig) = self.scan_expr_for_closure_sig(name, ie, ann)
                    {
                        let has_coercible_param = sig.0.iter().any(|&pt| {
                            matches!(
                                self.sema.types.get(pt),
                                TypeKind::Ref { mutable: false, inner }
                                    if self.sema.is_string_ty(*inner)
                                        || self.sema.vec_elem_ty(*inner).is_some()
                            )
                        });
                        let complete = !has_coercible_param
                            && sig.1.is_some()
                            && (!sig.0.is_empty() || self.closure_known_param_hints.is_empty());
                        if complete {
                            found = Some(sig);
                            break;
                        } else {
                            found = Some(match found {
                                None => sig,
                                Some((fp, fr)) => {
                                    let merged_params = if fp.is_empty() {
                                        sig.0
                                    } else if fp.len() == sig.0.len() {
                                        fp.iter()
                                            .zip(sig.0.iter())
                                            .map(|(&a, &b)| {
                                                if a == TY_I32
                                                    && b != TY_I32
                                                    && self.sema.types.is_int(b)
                                                {
                                                    b
                                                } else if let Some(u) =
                                                    self.unify_ref_deref_branch(a, b)
                                                {
                                                    u
                                                } else {
                                                    a
                                                }
                                            })
                                            .collect()
                                    } else {
                                        fp
                                    };
                                    (merged_params, fr.or(sig.1))
                                }
                            });
                        }
                    }
                    if pat_binds_name(pat, name) {
                        break;
                    }
                    if let Some(bty) = ann.or_else(|| {
                        init.as_ref()
                            .and_then(|ie| self.quick_infer_expr_ty_ex(ie, true))
                    }) {
                        self.push_pat_hint_bindings(pat, bty, name);
                    } else if let Some(ie) = init
                        && let PatKind::Ident {
                            name: vname,
                            subpat: None,
                            ..
                        } = &pat.kind
                        && vname != name
                    {
                        self.closure_local_inits.insert(vname.clone(), ie.clone());
                    }
                }
                StmtKind::Expr { expr, .. } => {
                    if let Some(sig) = self.scan_expr_for_closure_sig(name, expr, None) {
                        let has_coercible_param = sig.0.iter().any(|&pt| {
                            matches!(
                                self.sema.types.get(pt),
                                TypeKind::Ref { mutable: false, inner }
                                    if self.sema.is_string_ty(*inner)
                                        || self.sema.vec_elem_ty(*inner).is_some()
                            )
                        });
                        let complete = !has_coercible_param
                            && sig.1.is_some()
                            && (!sig.0.is_empty() || self.closure_known_param_hints.is_empty());
                        if complete {
                            found = Some(sig);
                            break;
                        } else {
                            found = Some(match found {
                                None => sig,
                                Some((fp, fr)) => {
                                    let merged_params = if fp.is_empty() {
                                        sig.0
                                    } else if fp.len() == sig.0.len() {
                                        fp.iter()
                                            .zip(sig.0.iter())
                                            .map(|(&a, &b)| {
                                                if a == TY_I32
                                                    && b != TY_I32
                                                    && self.sema.types.is_int(b)
                                                {
                                                    b
                                                } else if let Some(u) =
                                                    self.unify_ref_deref_branch(a, b)
                                                {
                                                    u
                                                } else {
                                                    a
                                                }
                                            })
                                            .collect()
                                    } else {
                                        fp
                                    };
                                    (merged_params, fr.or(sig.1))
                                }
                            });
                        }
                    }
                }
                StmtKind::Item(_) => {}
            }
        }
        if found.as_ref().is_none_or(|(_, r)| r.is_none())
            && let Some(tsig) =
                tail.and_then(|t| self.scan_expr_for_closure_sig(name, t, block_expected))
            && (found.is_none() || tsig.1.is_some())
        {
            found = Some(tsig);
        }
        self.closure_local_inits = saved_cli;
        self.hint_env.truncate(env_mark);
        found
    }

    fn scan_expr_for_closure_sig(
        &mut self,
        name: &str,
        expr: &Expr,
        expected: Option<TypeId>,
    ) -> Option<(Vec<TypeId>, Option<TypeId>)> {
        match &expr.kind {
            ExprKind::Try(inner) => {
                let inner_exp = expected.and_then(|ok_ty| {
                    if self.sema.types.is_unsized(ok_ty) {
                        return None;
                    }
                    if let TypeKind::Enum(ret_et) = self.sema.types.get(self.ret_ty).clone() {
                        if let Some(err_v) = ret_et
                            .variants
                            .iter()
                            .find(|v| v.name == "Err" && v.fields.len() == 1)
                            && let Some(res_gid) = self.sema.core_result_gid()
                        {
                            return self
                                .sema
                                .instantiate_generic_type_mono(
                                    res_gid,
                                    vec![MonoArg::Type(ok_ty), MonoArg::Type(err_v.fields[0].ty)],
                                    expr.span,
                                )
                                .ok();
                        }
                        if ret_et
                            .variants
                            .iter()
                            .any(|v| v.name == "Some" && v.fields.len() == 1)
                            && let Some(opt_gid) = self.sema.core_option_gid()
                        {
                            return self
                                .sema
                                .instantiate_generic_type_mono(
                                    opt_gid,
                                    vec![MonoArg::Type(ok_ty)],
                                    expr.span,
                                )
                                .ok();
                        }
                    }
                    None
                });
                self.scan_expr_for_closure_sig(name, inner, inner_exp)
            }
            ExprKind::Call { callee, args } => {
                if args.len() == 1
                    && let Some(exp_ty) = expected
                    && let ExprKind::Path { segs, .. } = &callee.kind
                    && let Some(last) = segs.last().map(String::as_str)
                {
                    let inner_exp = match last {
                        "new" => self
                            .sema
                            .box_inner_ty(exp_ty)
                            .or_else(|| self.sema.rc_inner_ty(exp_ty)),
                        "Some" => match self.sema.types.get(exp_ty) {
                            TypeKind::Enum(et) => et
                                .variants
                                .iter()
                                .find(|v| v.name == "Some" && v.fields.len() == 1)
                                .map(|v| v.fields[0].ty),
                            _ => None,
                        },
                        _ => None,
                    };
                    if let Some(ie_ty) = inner_exp {
                        if is_var_path(&args[0], name) {
                            match self.sema.types.get(ie_ty).clone() {
                                TypeKind::DynTrait(dt) => {
                                    if let Some((ps, ret)) = dt.fn_sig {
                                        return Some((ps, Some(ret)));
                                    }
                                }
                                TypeKind::FnPtr(fp) => {
                                    return Some((fp.params, Some(fp.ret)));
                                }
                                _ => {}
                            }
                        } else if let Some(sig) =
                            self.scan_expr_for_closure_sig(name, &args[0], Some(ie_ty))
                        {
                            return Some(sig);
                        }
                    }
                }
                if is_var_path(callee, name) {
                    let mut ptys = Vec::with_capacity(args.len());
                    let mut all_ok = true;
                    for (i, a) in args.iter().enumerate() {
                        if let Some(aty) = self
                            .quick_infer_expr_ty(a)
                            .or_else(|| self.closure_known_param_hints.get(i).copied().flatten())
                            .or_else(|| {
                                if is_untyped_int_expr(a) {
                                    Some(TY_I32)
                                } else if is_untyped_float_expr(a) {
                                    Some(TY_F64)
                                } else {
                                    None
                                }
                            })
                        {
                            ptys.push(aty);
                        } else {
                            all_ok = false;
                            break;
                        }
                    }
                    if all_ok {
                        return Some((ptys, expected));
                    }
                    if expected.is_some() {
                        return Some((Vec::new(), expected));
                    }
                }
                if let ExprKind::Path { segs, args: __pa } = &callee.kind
                    && let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id)
                {
                    let call_ty_args = __pa.ty_args();
                    let (tpl_mod, tpl_gens, typed_params) = {
                        let tpl = &self.sema.generic_fns[gfid.0 as usize];
                        let ps: Vec<TypeExpr> = tpl
                            .decl
                            .params
                            .iter()
                            .filter_map(|p| match p {
                                FnParam::Typed { ty, .. } => Some(ty.clone()),
                                _ => None,
                            })
                            .collect();
                        (tpl.mod_id, tpl.decl.generics.clone(), ps)
                    };
                    for (a, pte) in args.iter().zip(typed_params.iter()) {
                        if !is_var_path(a, name) {
                            continue;
                        }
                        let inner = match &pte.kind {
                            TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                            _ => pte,
                        };
                        let fb_opt: Option<&FnBound> = match &inner.kind {
                            TypeExprKind::ImplFn(fb) => Some(fb.as_ref()),
                            TypeExprKind::Path {
                                segs: psegs,
                                args: pargs,
                            } if psegs.len() == 1 && pargs.is_empty() => {
                                tpl_gens.iter().find_map(|g| match g {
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
                        let Some(fb) = fb_opt else {
                            continue;
                        };
                        let mut call_subst_t = BTreeMap::new();
                        for (gp, ga) in tpl_gens.iter().zip(call_ty_args.iter()) {
                            if let (GenericParam::Type(__tp), GenericArg::Type(te)) = (gp, ga)
                                && let TypeGenericParam { name: gn, .. } = __tp.as_ref()
                                && !type_expr_has_infer(te)
                                && let Ok(t) = self.sema.resolve_type(te, self.mod_id, self.self_ty)
                            {
                                call_subst_t.insert(gn.clone(), t);
                            }
                        }
                        let saved_subst = core::mem::take(&mut self.sema.subst_stack);
                        if !call_subst_t.is_empty() {
                            self.sema.subst_stack.push(SubstEnv {
                                types: call_subst_t,
                                ..SubstEnv::default()
                            });
                        }
                        let mut ptys = Vec::with_capacity(fb.params.len());
                        let mut ok = true;
                        for fp in &fb.params {
                            if let Ok(t) = self.sema.resolve_type(fp, tpl_mod, None) {
                                ptys.push(t);
                            } else {
                                ok = false;
                                break;
                            }
                        }
                        let rty = fb
                            .ret
                            .as_deref()
                            .and_then(|rt| self.sema.resolve_type(rt, tpl_mod, None).ok());
                        self.sema.subst_stack = saved_subst;
                        if ok {
                            return Some((ptys, rty));
                        }
                        if rty.is_some() {
                            return Some((Vec::new(), rty));
                        }
                    }
                }
                if let ExprKind::Path { segs, .. } = &callee.kind
                    && segs.len() >= 2
                    && let Some(gid) = self
                        .sema
                        .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                    && let Some((_, imp, fdecl, _)) = self.sema.find_generic_impl_for_type_template(
                        self.unwrap_generic_type_alias(gid),
                        segs.last().unwrap(),
                    )
                {
                    let mut all_gens = imp.block.generics.clone();
                    all_gens.extend(fdecl.generics.iter().cloned());
                    let typed_params: Vec<TypeExpr> = fdecl
                        .params
                        .iter()
                        .filter_map(|p| match p {
                            FnParam::Typed { ty, .. } => Some(ty.clone()),
                            _ => None,
                        })
                        .collect();
                    for (a, pte) in args.iter().zip(typed_params.iter()) {
                        let (eff_a, eff_pte) = match (&a.kind, &pte.kind) {
                            (
                                ExprKind::Call {
                                    callee: ac,
                                    args: aa,
                                },
                                TypeExprKind::Path { segs: ps, args: pa },
                            ) if aa.len() == 1
                                && matches!(
                                    &ac.kind,
                                    ExprKind::Path { segs: as_, .. }
                                        if as_.last().map(String::as_str) == Some("Some")
                                )
                                && ps.last().map(String::as_str) == Some("Option")
                                && let Some(GenericArg::Type(inner_t)) = pa.first() =>
                            {
                                (&aa[0], inner_t)
                            }
                            _ => (a, pte),
                        };
                        let inner_a = match &eff_a.kind {
                            ExprKind::Unary {
                                op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                expr,
                            } => expr.as_ref(),
                            _ => eff_a,
                        };
                        if !is_var_path(inner_a, name) {
                            continue;
                        }
                        let inner_pte = match &eff_pte.kind {
                            TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                            _ => eff_pte,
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
                        let gp_match = all_gens.iter().find_map(|g| match g {
                            GenericParam::Type(__tp)
                                if let TypeGenericParam {
                                    name: gn,
                                    fn_bound,
                                    trait_bounds,
                                    ..
                                } = __tp.as_ref()
                                    && gn == &psegs[0] =>
                            {
                                Some((fn_bound.clone(), trait_bounds.clone()))
                            }
                            _ => None,
                        });
                        if let Some((fb_opt, tbounds)) = gp_match {
                            let found_fb = fb_opt.map(|fb| (imp.mod_id, fb)).or_else(|| {
                                for tb in &tbounds {
                                    let Some(btid) = self.sema.resolve_trait_path(tb, imp.mod_id)
                                    else {
                                        continue;
                                    };
                                    for ti in &self.sema.trait_impls {
                                        if ti.trait_id != Some(btid) {
                                            continue;
                                        }
                                        let TypeExprKind::Path {
                                            segs: ts, args: ta, ..
                                        } = &ti.block.target.kind
                                        else {
                                            continue;
                                        };
                                        if ts.len() != 1 || !ta.is_empty() {
                                            continue;
                                        }
                                        if let Some(fb) =
                                            ti.block.generics.iter().find_map(|gp| match gp {
                                                GenericParam::Type(__tp)
                                                    if let TypeGenericParam {
                                                        name: tn,
                                                        fn_bound: Some(fb),
                                                        ..
                                                    } = __tp.as_ref()
                                                        && tn == &ts[0] =>
                                                {
                                                    Some(fb.clone())
                                                }
                                                _ => None,
                                            })
                                        {
                                            return Some((ti.mod_id, fb));
                                        }
                                    }
                                }
                                None
                            });
                            if let Some((fb_mod, fb)) = found_fb {
                                let saved_subst = core::mem::take(&mut self.sema.subst_stack);
                                let mut ptys = Vec::with_capacity(fb.params.len());
                                let mut ok = true;
                                for fp in &fb.params {
                                    if let Ok(t) = self.sema.resolve_type(fp, fb_mod, None) {
                                        ptys.push(t);
                                    } else {
                                        ok = false;
                                        break;
                                    }
                                }
                                let rty = if ok {
                                    fb.ret.as_deref().and_then(|rt| {
                                        self.sema.resolve_type(rt, fb_mod, None).ok()
                                    })
                                } else {
                                    None
                                };
                                self.sema.subst_stack = saved_subst;
                                if ok {
                                    return Some((ptys, rty));
                                }
                            }
                        }
                    }
                }
                let concrete_param_tys: Option<Vec<TypeId>> =
                    if let ExprKind::Path { segs, args: __pa } = &callee.kind
                        && __pa.parent_ty_args().is_empty()
                        && __pa.ty_args().is_empty()
                    {
                        self.sema
                            .resolve_fn_path(segs, self.mod_id, self.self_ty)
                            .map(|fid| self.sema.fn_sigs[fid.0 as usize].params.clone())
                            .or_else(|| {
                                if segs.len() >= 2
                                    && let Some(owner) = self.sema.resolve_type_path_or_assoc(
                                        &segs[..segs.len() - 1],
                                        self.mod_id,
                                        self.self_ty,
                                    )
                                {
                                    if let Some(fid) =
                                        self.sema.get_inherent_method(owner, segs.last().unwrap())
                                    {
                                        Some(self.sema.fn_sigs[fid.0 as usize].params.clone())
                                    } else if let Some((_, imp_subst, fdecl, _, fn_mod, _)) = self
                                        .sema
                                        .find_generic_impl_method(owner, segs.last().unwrap())
                                        && fdecl.generics.is_empty()
                                    {
                                        let mut ptys = Vec::with_capacity(fdecl.params.len());
                                        let mut all_ok = true;
                                        for fp in &fdecl.params {
                                            if let FnParam::Typed { ty: pte, .. } = fp {
                                                if let Some(pt) = self.try_resolve_under(
                                                    pte,
                                                    fn_mod,
                                                    Some(owner),
                                                    Some(&imp_subst),
                                                    &BTreeMap::new(),
                                                    &BTreeMap::new(),
                                                ) {
                                                    ptys.push(pt);
                                                } else {
                                                    all_ok = false;
                                                    break;
                                                }
                                            }
                                        }
                                        all_ok.then_some(ptys)
                                    } else {
                                        None
                                    }
                                } else {
                                    None
                                }
                            })
                            .or_else(|| {
                                let exp_ty = expected?;
                                let vname = segs.last()?.as_str();
                                match self.sema.types.get(exp_ty) {
                                    TypeKind::Enum(et) => et
                                        .variants
                                        .iter()
                                        .find(|v| v.name == vname && v.fields.len() == args.len())
                                        .map(|v| v.fields.iter().map(|f| f.ty).collect()),
                                    TypeKind::Struct(st)
                                        if st.is_tuple
                                            && st.fields.len() == args.len()
                                            && st.name.rsplit("::").next() == Some(vname) =>
                                    {
                                        Some(st.fields.iter().map(|f| f.ty).collect())
                                    }
                                    _ => None,
                                }
                            })
                    } else {
                        None
                    };
                if let ExprKind::Path { segs, .. } = &callee.kind
                    && segs.len() >= 2
                    && let Some(owner_ty) = self.sema.resolve_type_path(
                        &segs[..segs.len() - 1],
                        self.mod_id,
                        self.self_ty,
                    )
                    && let Some((_, imp_subst, fdecl, _, fn_mod, _)) = self
                        .sema
                        .find_generic_impl_method(owner_ty, segs.last().unwrap())
                    && !fdecl.generics.is_empty()
                {
                    let typed_params: Vec<&TypeExpr> = fdecl
                        .params
                        .iter()
                        .filter_map(|p| match p {
                            FnParam::Typed { ty, .. } => Some(ty),
                            _ => None,
                        })
                        .collect();
                    for (a, pte) in args.iter().zip(typed_params.iter()) {
                        let ExprKind::Closure {
                            params: cparams,
                            body: cbody,
                            ..
                        } = &a.kind
                        else {
                            continue;
                        };
                        if cparams.iter().any(|cp| pat_binds_name(&cp.pat, name))
                            || !expr_mentions_ident(cbody, name)
                        {
                            continue;
                        }
                        let inner_p = match &pte.kind {
                            TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                            _ => *pte,
                        };
                        let fb_opt = match &inner_p.kind {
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
                        };
                        if let Some(fb) = fb_opt {
                            let mark = self.hint_env.len();
                            for (cp, fp_te) in cparams.iter().zip(fb.params.iter()) {
                                if let Some(pt) = self.try_resolve_under(
                                    fp_te,
                                    fn_mod,
                                    Some(owner_ty),
                                    Some(&imp_subst),
                                    &BTreeMap::new(),
                                    &BTreeMap::new(),
                                ) {
                                    self.push_pat_hint_bindings(&cp.pat, pt, name);
                                }
                            }
                            let c_ret = fb.ret.as_deref().and_then(|rt| {
                                self.try_resolve_under(
                                    rt,
                                    fn_mod,
                                    Some(owner_ty),
                                    Some(&imp_subst),
                                    &BTreeMap::new(),
                                    &BTreeMap::new(),
                                )
                            });
                            let res = self.scan_expr_for_closure_sig(name, cbody, c_ret);
                            self.hint_env.truncate(mark);
                            if res.is_some() {
                                return res;
                            }
                        }
                    }
                }
                for (ai, a) in args.iter().enumerate() {
                    let a_exp = concrete_param_tys
                        .as_ref()
                        .and_then(|ps| ps.get(ai).copied());
                    if let Some(sig) = self.scan_expr_for_closure_sig(name, a, a_exp) {
                        return Some(sig);
                    }
                }
                self.scan_expr_for_closure_sig(name, callee, None)
            }
            ExprKind::Return { value: Some(v) } => {
                let rexp = if self.is_inferring_ret {
                    self.inferred_ret
                } else {
                    Some(self.ret_ty)
                };
                self.scan_expr_for_closure_sig(name, v, rexp)
            }
            ExprKind::Assign { lhs, rhs } => {
                let lhs_ty = self.quick_infer_expr_ty(lhs);
                self.scan_expr_for_closure_sig(name, rhs, lhs_ty)
                    .or_else(|| self.scan_expr_for_closure_sig(name, lhs, None))
            }
            ExprKind::Binary {
                op: BinOpKind::LogAnd,
                lhs,
                rhs,
            } => {
                if let Some(sig) = self.scan_expr_for_closure_sig(name, lhs, None) {
                    return Some(sig);
                }
                let mark = self.hint_env.len();
                self.push_cond_let_bindings(lhs, name);
                let res = self.scan_expr_for_closure_sig(name, rhs, None);
                self.hint_env.truncate(mark);
                res
            }
            ExprKind::Binary { op, lhs, rhs }
                if !matches!(
                    op,
                    BinOpKind::LogAnd | BinOpKind::LogOr | BinOpKind::Shl | BinOpKind::Shr
                ) =>
            {
                let arith_op = matches!(
                    op,
                    BinOpKind::Add
                        | BinOpKind::Sub
                        | BinOpKind::Mul
                        | BinOpKind::Div
                        | BinOpKind::Rem
                        | BinOpKind::BitAnd
                        | BinOpKind::BitOr
                        | BinOpKind::BitXor
                );
                let norm = |this: &Self, e: &Expr, t: TypeId| -> Option<TypeId> {
                    if super::super::ast_util::expr_has_untyped_num_lit(e) {
                        return None;
                    }
                    if arith_op
                        && let Some(inner) = this.sema.types.deref_inner(t)
                        && this.sema.types.is_numeric(inner)
                    {
                        return Some(inner);
                    }
                    Some(t)
                };
                let skip_scalar_mul_div = matches!(op, BinOpKind::Mul | BinOpKind::Div)
                    && !self.closure_known_param_hints.is_empty()
                    && self.closure_known_param_hints.iter().all(Option::is_some);
                let lhs_ty = self
                    .quick_infer_expr_ty(lhs)
                    .and_then(|t| norm(self, lhs, t))
                    .filter(|&t| {
                        !(skip_scalar_mul_div && self.sema.types.is_numeric(t))
                            && (!arith_op || self.sema.types.is_numeric(t))
                    });
                let rhs_ty = self
                    .quick_infer_expr_ty(rhs)
                    .and_then(|t| norm(self, rhs, t))
                    .filter(|&t| {
                        !(skip_scalar_mul_div && self.sema.types.is_numeric(t))
                            && (!arith_op || self.sema.types.is_numeric(t))
                    });
                self.scan_expr_for_closure_sig(name, rhs, lhs_ty)
                    .or_else(|| self.scan_expr_for_closure_sig(name, lhs, rhs_ty))
            }
            ExprKind::Binary { lhs, rhs, .. } | ExprKind::CompoundAssign { lhs, rhs, .. } => self
                .scan_expr_for_closure_sig(name, rhs, None)
                .or_else(|| self.scan_expr_for_closure_sig(name, lhs, None)),
            ExprKind::AssertEq(__aq) => {
                let AssertEqExpr { lhs, rhs, .. } = __aq.as_ref();
                self.scan_expr_for_closure_sig(name, rhs, None)
                    .or_else(|| self.scan_expr_for_closure_sig(name, lhs, None))
            }
            ExprKind::Unary {
                op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                expr: inner,
            } => {
                if is_var_path(inner, name)
                    && let Some(exp_ty) = expected
                    && let Some(pointee) = self.sema.types.deref_inner(exp_ty)
                    && let TypeKind::DynTrait(dt) = self.sema.types.get(pointee).clone()
                    && let Some((ps, ret)) = dt.fn_sig
                {
                    return Some((ps, Some(ret)));
                }
                self.scan_expr_for_closure_sig(name, inner, None)
            }
            ExprKind::Unary { expr: inner, .. } => {
                self.scan_expr_for_closure_sig(name, inner, None)
            }
            ExprKind::MethodCall(__mc) => {
                let MethodCallExpr {
                    receiver,
                    method,
                    ty_args,
                    args,
                } = __mc.as_ref();
                if is_var_path(receiver, name)
                    && matches!(method.as_str(), "map" | "and_then")
                    && args.len() == 1
                    && let ExprKind::Closure {
                        params: cparams,
                        body: cbody,
                        ..
                    } = &args[0].kind
                    && cparams.len() == 1
                    && let PatKind::Ident {
                        name: pname,
                        subpat: None,
                        ..
                    } = &cparams[0].pat.kind
                    && let Some(sig) = self.scan_expr_for_closure_sig(pname, cbody, None)
                {
                    return Some(sig);
                }
                if matches!(method.as_str(), "unwrap_or" | "unwrap_or_else")
                    && args.len() == 1
                    && let ExprKind::Call {
                        callee,
                        args: cargs,
                    } = &receiver.kind
                    && is_var_path(callee, name)
                    && let Some(ogid) = self.sema.core_option_gid()
                {
                    let val_ty = if method == "unwrap_or" {
                        self.quick_infer_expr_ty(&args[0])
                    } else if let ExprKind::Closure { body, .. } = &args[0].kind {
                        self.quick_infer_expr_ty(body)
                    } else {
                        None
                    };
                    if let Some(vt) = val_ty
                        && !self.sema.types.is_unsized(vt)
                        && let Ok(opt_ty) = self.sema.instantiate_generic_type_mono(
                            ogid,
                            vec![MonoArg::Type(vt)],
                            expr.span,
                        )
                    {
                        let mut ptys = Vec::with_capacity(cargs.len());
                        let mut all_ok = true;
                        for (ci, ca) in cargs.iter().enumerate() {
                            if let Some(aty) = self
                                .quick_infer_expr_ty(ca)
                                .or_else(|| {
                                    self.closure_known_param_hints.get(ci).copied().flatten()
                                })
                                .or_else(|| {
                                    if is_untyped_int_expr(ca) {
                                        Some(TY_I32)
                                    } else if is_untyped_float_expr(ca) {
                                        Some(TY_F64)
                                    } else {
                                        None
                                    }
                                })
                            {
                                ptys.push(aty);
                            } else {
                                all_ok = false;
                                break;
                            }
                        }
                        return Some((if all_ok { ptys } else { Vec::new() }, Some(opt_ty)));
                    }
                }
                if matches!(method.as_str(), "or" | "or_else")
                    && args.len() == 1
                    && let ExprKind::Call {
                        callee,
                        args: cargs,
                    } = &receiver.kind
                    && is_var_path(callee, name)
                {
                    let sib_ty = if method == "or" {
                        self.quick_infer_expr_ty(&args[0])
                    } else if let ExprKind::Closure { body, .. } = &args[0].kind {
                        self.quick_infer_expr_ty(body)
                    } else {
                        None
                    };
                    if let Some(st) = sib_ty
                        && !self.sema.types.is_unsized(st)
                    {
                        let mut ptys = Vec::with_capacity(cargs.len());
                        let mut all_ok = true;
                        for (ci, ca) in cargs.iter().enumerate() {
                            if let Some(aty) = self
                                .quick_infer_expr_ty(ca)
                                .or_else(|| {
                                    self.closure_known_param_hints.get(ci).copied().flatten()
                                })
                                .or_else(|| {
                                    if is_untyped_int_expr(ca) {
                                        Some(TY_I32)
                                    } else if is_untyped_float_expr(ca) {
                                        Some(TY_F64)
                                    } else {
                                        None
                                    }
                                })
                            {
                                ptys.push(aty);
                            } else {
                                all_ok = false;
                                break;
                            }
                        }
                        return Some((if all_ok { ptys } else { Vec::new() }, Some(st)));
                    }
                }
                if is_var_path(receiver, name)
                    && let Some(sig) =
                        self.blanket_fn_trait_method_closure_hint(method, args.len(), expected)
                {
                    return Some(sig);
                }
                if method == "collect"
                    && args.is_empty()
                    && let Some(exp_ty) = expected
                    && let ExprKind::MethodCall(__mc) = &receiver.kind
                    && let MethodCallExpr {
                        receiver: mrecv,
                        method: mm,
                        args: margs,
                        ..
                    } = __mc.as_ref()
                    && mm == "map"
                    && margs.len() == 1
                    && let Some(col_item) =
                        self.infer_collect_elem_ty(receiver, ty_args, Some(exp_ty))
                {
                    if is_var_path(&margs[0], name) {
                        let p_sig = self
                            .quick_infer_expr_ty(mrecv)
                            .and_then(|rty| self.method_param_closure_hint(rty, mm, 0))
                            .map(|(ps, _)| ps)
                            .unwrap_or_default();
                        return Some((p_sig, Some(col_item)));
                    }
                    if let ExprKind::Closure {
                        params: cparams,
                        body: cbody,
                        ..
                    } = &margs[0].kind
                        && !cparams.iter().any(|cp| pat_binds_name(&cp.pat, name))
                    {
                        let mark = self.hint_env.len();
                        if let Some(mrty) = self.quick_infer_expr_ty(mrecv)
                            && let Some((c_ps, _)) = self.method_param_closure_hint(mrty, mm, 0)
                        {
                            for (cp, &pt) in cparams.iter().zip(c_ps.iter()) {
                                self.push_pat_hint_bindings(&cp.pat, pt, name);
                            }
                        }
                        let res = self.scan_expr_for_closure_sig(name, cbody, Some(col_item));
                        self.hint_env.truncate(mark);
                        if let Some(sig) = res {
                            return Some(sig);
                        }
                    }
                }
                let rty_opt = self.quick_infer_expr_ty(receiver);
                if is_var_path(receiver, name)
                    && method == "parse_next"
                    && args.len() == 1
                    && let Some(a0_ty) = self.quick_infer_expr_ty(&args[0])
                {
                    return Some((vec![a0_ty], None));
                }
                for (i, a) in args.iter().enumerate() {
                    let a_inner = match &a.kind {
                        ExprKind::Unary {
                            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                            expr: inner,
                        } => inner.as_ref(),
                        _ => a,
                    };
                    if is_var_path(a_inner, name) {
                        if let Some(rty) = rty_opt
                            && let Some(sig) = self.method_param_closure_hint(rty, method, i)
                        {
                            return Some(sig);
                        }
                        if rty_opt.is_none() {
                            if method == "map_err"
                                && i == 0
                                && let ExprKind::MethodCall(__mc) = &receiver.kind
                                && let MethodCallExpr {
                                    method: pm,
                                    ty_args: pta,
                                    args: pargs,
                                    ..
                                } = __mc.as_ref()
                                && pm == "parse"
                                && pta.is_empty()
                                && pargs.is_empty()
                                && let Some(exp_ty) = expected
                                && let TypeKind::Enum(et) = self.sema.types.get(exp_ty).clone()
                                && let Some(ok_ty) = et
                                    .variants
                                    .iter()
                                    .find(|v| v.name == "Ok" && v.fields.len() == 1)
                                    .map(|v| v.fields[0].ty)
                                && let Some(fs_tid) = self.sema.core_trait_id("str", "FromStr")
                                && let Some(parse_err_ty) =
                                    self.sema.resolve_assoc_type(ok_ty, Some(fs_tid), "Err")
                            {
                                let err_ty = et
                                    .variants
                                    .iter()
                                    .find(|v| v.name == "Err" && v.fields.len() == 1)
                                    .map(|v| v.fields[0].ty);
                                return Some((vec![parse_err_ty], err_ty));
                            }
                            // Peel builder chains (`Picker::new(columns, 1, [], (), ...).with_preview(...)`)
                            // to infer generic type args on `Picker<T, D>` from concrete args and partial
                            // closure-annotated element arrays (`columns`).
                            let mut base_r = receiver.as_ref();
                            for _ in 0..8 {
                                if let ExprKind::MethodCall(__mc) = &base_r.kind
                                    && let MethodCallExpr {
                                        receiver: br,
                                        method: bm,
                                        ..
                                    } = __mc.as_ref()
                                    && (bm.starts_with("with_")
                                        || bm.starts_with("truncate_")
                                        || bm.starts_with("set_"))
                                {
                                    base_r = br.as_ref();
                                } else {
                                    break;
                                }
                            }
                            if let ExprKind::Call {
                                callee: bcal,
                                args: bargs,
                            } = &base_r.kind
                                && let ExprKind::Path { segs: bsegs, .. } = &bcal.kind
                                && bsegs.len() >= 2
                                && let Some(bgid) = self
                                    .sema
                                    .resolve_generic_type_path(
                                        &bsegs[..bsegs.len() - 1],
                                        self.mod_id,
                                    )
                                    .map(|g| self.unwrap_generic_type_alias(g))
                                && let Some((_, imp, fdecl, _)) =
                                    self.sema.find_generic_impl_for_type_template(
                                        bgid,
                                        bsegs.last().unwrap(),
                                    )
                            {
                                let mut all_gens = imp.block.generics.clone();
                                all_gens.extend(fdecl.generics.iter().cloned());
                                let mut inf_t = BTreeMap::new();
                                let mut inf_c = BTreeMap::new();
                                let typed_ps: Vec<&TypeExpr> = fdecl
                                    .params
                                    .iter()
                                    .filter_map(|p| match p {
                                        FnParam::Typed { ty, .. } => Some(ty),
                                        _ => None,
                                    })
                                    .collect();
                                for (ba, pte) in bargs.iter().zip(typed_ps.iter()) {
                                    if let Some(bt) = self.quick_infer_expr_ty(ba) {
                                        self.sema.unify_type_expr(
                                            pte, bt, &all_gens, &mut inf_t, &mut inf_c, imp.mod_id,
                                            None,
                                        );
                                    } else if let ExprKind::Path { segs: vsegs, .. } = &ba.kind
                                        && vsegs.len() == 1
                                        && let TypeExprKind::Path {
                                            segs: psegs,
                                            args: pargs,
                                        } = &pte.kind
                                        && psegs.len() == 1
                                        && pargs.is_empty()
                                        && let Some(item_te) = all_gens.iter().find_map(|gp| {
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
                                        })
                                        && let TypeExprKind::Path {
                                            segs: isegs,
                                            args: iargs,
                                        } = &item_te.kind
                                        && let Some(elem_gid) = self
                                            .sema
                                            .resolve_generic_type_path(isegs, imp.mod_id)
                                            .map(|g| self.unwrap_generic_type_alias(g))
                                        && let Some(init_e) =
                                            self.closure_local_inits.get(&vsegs[0]).cloned()
                                    {
                                        // Inspect array/vec elements like `PickerColumn::new("kind", |item: &Sym, _| ...)`
                                        let sample_el = match &init_e.kind {
                                            ExprKind::Array(es) => es.first(),
                                            _ => None,
                                        };
                                        if let Some(Expr {
                                            kind:
                                                ExprKind::Call {
                                                    callee: ec,
                                                    args: eargs,
                                                },
                                            ..
                                        }) = sample_el
                                            && let ExprKind::Path { segs: esegs, .. } = &ec.kind
                                            && esegs.len() >= 2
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
                                                if let ExprKind::Closure { params: ecp, .. } =
                                                    &ea.kind
                                                {
                                                    let (eumod, exp_epte) = self
                                                        .expand_type_alias_for_unify(
                                                            eimp.mod_id,
                                                            (*epte).clone(),
                                                        );
                                                    if let TypeExprKind::FnPtr(__fp) =
                                                        &exp_epte.kind
                                                        && let FnPtrTypeExpr {
                                                            params: efps, ..
                                                        } = __fp.as_ref()
                                                    {
                                                        for (cp, fpt) in ecp.iter().zip(efps.iter())
                                                        {
                                                            if let Some(c_te) = &cp.ty
                                                                && !type_expr_has_infer(c_te)
                                                                && let Ok(cty) =
                                                                    self.sema.resolve_type(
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
                                            for (egp, iga) in
                                                eimp.block.generics.iter().zip(iargs.iter())
                                            {
                                                if let (
                                                    GenericParam::Type(__tp),
                                                    GenericArg::Type(ite),
                                                ) = (egp, iga)
                                                    && let TypeGenericParam { name: egn, .. } =
                                                        __tp.as_ref()
                                                    && let Some(&cty) = einf_t.get(egn)
                                                {
                                                    self.sema.unify_type_expr(
                                                        ite, cty, &all_gens, &mut inf_t,
                                                        &mut inf_c, imp.mod_id, None,
                                                    );
                                                }
                                            }
                                        }
                                    }
                                }
                                if let Some(owner_ty) = self.try_resolve_under(
                                    &imp.block.target,
                                    imp.mod_id,
                                    None,
                                    None,
                                    &inf_t,
                                    &inf_c,
                                ) && let Some(sig) =
                                    self.method_param_closure_hint(owner_ty, method, i)
                                {
                                    return Some(sig);
                                }
                            }
                        }
                        if i == 0 && args.len() == 1 && method == "map_err" && rty_opt.is_none() {
                            let err_ty_opt = match &receiver.kind {
                                ExprKind::Call { callee, .. } => {
                                    if let ExprKind::Path { segs, .. } = &callee.kind
                                        && let Some(gfid) =
                                            self.sema.resolve_generic_fn_path(segs, self.mod_id)
                                        && let tpl = self.sema.generic_fns[gfid.0 as usize].clone()
                                        && let Some(ref ret_te) = tpl.decl.ret
                                        && let (umod, exp_rt) = self
                                            .expand_type_alias_for_unify(tpl.mod_id, ret_te.clone())
                                        && let TypeExprKind::Path {
                                            segs: rsegs,
                                            args: rargs,
                                        } = &exp_rt.kind
                                        && rargs.len() == 2
                                        && matches!(
                                            rsegs.last().map(String::as_str),
                                            Some("Result" | "CoreResult")
                                        )
                                        && let GenericArg::Type(err_te) = &rargs[1]
                                    {
                                        self.sema.resolve_type(err_te, umod, None).ok()
                                    } else {
                                        None
                                    }
                                }
                                ExprKind::MethodCall(__mc)
                                    if let MethodCallExpr { method: pm, .. } = __mc.as_ref()
                                        && pm == "parse" =>
                                {
                                    expected
                                        .map(|et| {
                                            if let TypeKind::Enum(en) = self.sema.types.get(et)
                                                && let Some(ov) = en
                                                    .variants
                                                    .iter()
                                                    .find(|v| v.name == "Ok" && v.fields.len() == 1)
                                            {
                                                ov.fields[0].ty
                                            } else {
                                                et
                                            }
                                        })
                                        .and_then(|ok_t| {
                                            let fs_tid =
                                                self.sema.core_trait_id("str", "FromStr")?;
                                            self.sema.resolve_assoc_type(ok_t, Some(fs_tid), "Err")
                                        })
                                }
                                _ => None,
                            };
                            if let Some(et) = err_ty_opt {
                                return Some((vec![et], None));
                            }
                        }
                        if i == 0
                            && args.len() == 1
                            && matches!(
                                method.as_str(),
                                "position"
                                    | "rposition"
                                    | "any"
                                    | "all"
                                    | "find"
                                    | "filter"
                                    | "inspect"
                                    | "map"
                                    | "flat_map"
                                    | "filter_map"
                                    | "for_each"
                                    | "find_map"
                                    | "map_while"
                            )
                            && let Some(elem_ty) = self.infer_for_iter_elem_ty(receiver, false)
                        {
                            let pty = if matches!(method.as_str(), "find" | "filter" | "inspect") {
                                self.sema.types.intern_ref(false, elem_ty)
                            } else {
                                elem_ty
                            };
                            let rty_hint = matches!(
                                method.as_str(),
                                "position" | "rposition" | "any" | "all" | "find" | "filter"
                            )
                            .then_some(TY_BOOL);
                            return Some((vec![pty], rty_hint));
                        }
                    }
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
                        if let Some(rty) = rty_opt
                            && let Some((c_ps, _)) = self.method_param_closure_hint(rty, method, i)
                        {
                            for (cp, &pt) in cparams.iter().zip(c_ps.iter()) {
                                self.push_pat_hint_bindings(&cp.pat, pt, name);
                            }
                        } else {
                            if matches!(method.as_str(), "fold" | "try_fold")
                                && i == 1
                                && cparams.len() == 2
                                && let Some(item_ty) = self.infer_for_iter_elem_ty(receiver, false)
                            {
                                self.push_pat_hint_bindings(&cparams[1].pat, item_ty, name);
                            }
                            for cp in cparams {
                                if let Some(te) = &cp.ty
                                    && !type_expr_has_infer(te)
                                    && let Ok(pt) =
                                        self.sema.resolve_type(te, self.mod_id, self.self_ty)
                                {
                                    self.push_pat_hint_bindings(&cp.pat, pt, name);
                                }
                            }
                        }
                        let cbody_exp = if method == "unwrap_or_else" && i == 0 {
                            expected
                        } else {
                            None
                        };
                        let res = self.scan_expr_for_closure_sig(name, cbody, cbody_exp);
                        self.hint_env.truncate(mark);
                        if let Some(sig) = res {
                            return Some(sig);
                        }
                        continue;
                    }
                    let arg_exp = rty_opt.and_then(|rty| {
                        let base_rty = self.sema.types.deref_inner(rty).unwrap_or(rty);
                        if i == 0 && matches!(method.as_str(), "push" | "push_front" | "push_back")
                        {
                            if let Some(et) = self.sema.vec_elem_ty(base_rty) {
                                return Some(et);
                            }
                            if let Some((gid, margs)) = self.sema.mono_type_origin.get(&base_rty)
                                && self.sema.generic_types[gid.0 as usize].name == "VecDeque"
                                && let Some(MonoArg::Type(et)) = margs.first()
                            {
                                return Some(*et);
                            }
                        }
                        if let Some(fid) = self.sema.get_inherent_method(base_rty, method)
                            && let sig = &self.sema.fn_sigs[fid.0 as usize]
                            && sig.self_param.is_some()
                        {
                            return sig.params.get(i + 1).copied();
                        }
                        if let Some((_, imp_subst, fdecl, _, imp_mod, _)) =
                            self.sema.find_generic_impl_method(base_rty, method)
                            && let Some(FnParam::Typed { ty: pte, .. }) = fdecl
                                .params
                                .iter()
                                .filter(|p| matches!(p, FnParam::Typed { .. }))
                                .nth(i)
                        {
                            return self.try_resolve_under(
                                pte,
                                imp_mod,
                                Some(base_rty),
                                Some(&imp_subst),
                                &BTreeMap::new(),
                                &BTreeMap::new(),
                            );
                        }
                        None
                    });
                    if let Some(sig) = self.scan_expr_for_closure_sig(name, a, arg_exp) {
                        return Some(sig);
                    }
                }
                self.scan_expr_for_closure_sig(name, receiver, None)
            }
            ExprKind::Closure { params, body, .. } => {
                if params.iter().any(|cp| pat_binds_name(&cp.pat, name)) {
                    return None;
                }
                let mark = self.hint_env.len();
                for cp in params {
                    if let Some(te) = &cp.ty
                        && !type_expr_has_infer(te)
                        && let Ok(pt) = self.sema.resolve_type(te, self.mod_id, self.self_ty)
                    {
                        self.push_pat_hint_bindings(&cp.pat, pt, name);
                    }
                }
                let res = self.scan_expr_for_closure_sig(name, body, None);
                self.hint_env.truncate(mark);
                res
            }
            ExprKind::Block { block, .. } => {
                self.infer_closure_sig_hint(name, &block.stmts, block.tail.as_deref(), expected)
            }
            ExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => {
                let then_exp = expected.or_else(|| {
                    else_expr.as_deref().and_then(|ee| {
                        (!expr_mentions_ident(ee, name))
                            .then(|| self.quick_infer_expr_ty(ee))
                            .flatten()
                    })
                });
                let else_exp = expected.or_else(|| {
                    then_blk.tail.as_deref().and_then(|t| {
                        (!expr_mentions_ident(t, name))
                            .then(|| self.quick_infer_expr_ty(t))
                            .flatten()
                    })
                });
                self.scan_expr_for_closure_sig(name, cond, None)
                    .or_else(|| {
                        let mark = self.hint_env.len();
                        self.push_cond_let_bindings(cond, name);
                        let res = self.infer_closure_sig_hint(
                            name,
                            &then_blk.stmts,
                            then_blk.tail.as_deref(),
                            then_exp,
                        );
                        self.hint_env.truncate(mark);
                        res
                    })
                    .or_else(|| {
                        else_expr
                            .as_deref()
                            .and_then(|e| self.scan_expr_for_closure_sig(name, e, else_exp))
                    })
            }
            ExprKind::IfLet(__il) => {
                let IfLetExpr {
                    pat,
                    scrutinee,
                    then_blk,
                    else_expr,
                } = __il.as_ref();
                if let Some(sig) = self.scan_expr_for_closure_sig(name, scrutinee, None) {
                    return Some(sig);
                }
                let mark = self.hint_env.len();
                if let Some(sty) = self.quick_infer_expr_ty(scrutinee) {
                    self.push_pat_hint_bindings(pat, sty, name);
                }
                let then_sig = self.infer_closure_sig_hint(
                    name,
                    &then_blk.stmts,
                    then_blk.tail.as_deref(),
                    expected,
                );
                self.hint_env.truncate(mark);
                then_sig.or_else(|| {
                    else_expr
                        .as_deref()
                        .and_then(|e| self.scan_expr_for_closure_sig(name, e, expected))
                })
            }
            ExprKind::Tuple(es) | ExprKind::Array(es) => {
                for e in es {
                    if let Some(sig) = self.scan_expr_for_closure_sig(name, e, None) {
                        return Some(sig);
                    }
                }
                None
            }
            ExprKind::StructLit(__sl) => {
                let StructLitExpr {
                    path, fields, base, ..
                } = __sl.as_ref();
                let struct_ty = self.sema.resolve_type_path(path, self.mod_id, self.self_ty);
                for (fname, fval) in fields {
                    let fval_inner = match &fval.kind {
                        ExprKind::Unary {
                            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                            expr,
                        } => expr.as_ref(),
                        ExprKind::Call { callee, args }
                            if args.len() == 1
                                && matches!(
                                    &callee.kind,
                                    ExprKind::Path { segs, .. }
                                        if segs.len() >= 2
                                            && matches!(
                                                segs[segs.len() - 2].as_str(),
                                                "Box" | "Arc" | "Rc"
                                            )
                                            && segs.last().map(String::as_str) == Some("new")
                                ) =>
                        {
                            &args[0]
                        }
                        _ => fval,
                    };
                    if is_var_path(fval_inner, name)
                        && let Some(st_ty) = struct_ty
                        && let TypeKind::Struct(st) = self.sema.types.get(st_ty).clone()
                        && let Some(fi) = st.fields.iter().find(|f| f.name == *fname)
                    {
                        let inner_ft = self
                            .sema
                            .box_inner_ty(fi.ty)
                            .or_else(|| self.sema.rc_inner_ty(fi.ty))
                            .or_else(|| {
                                self.sema.mono_type_origin.get(&fi.ty).and_then(|(g, m)| {
                                    (self.sema.generic_types[g.0 as usize].name == "Arc")
                                        .then(|| match m.first() {
                                            Some(MonoArg::Type(t)) => Some(*t),
                                            _ => None,
                                        })
                                        .flatten()
                                })
                            })
                            .or_else(|| self.sema.types.deref_inner(fi.ty))
                            .unwrap_or(fi.ty);
                        match self.sema.types.get(inner_ft).clone() {
                            TypeKind::DynTrait(dt) if dt.fn_sig.is_some() => {
                                let (ps, r) = dt.fn_sig.unwrap();
                                return Some((ps, Some(r)));
                            }
                            TypeKind::FnPtr(fp) => {
                                return Some((fp.params, Some(fp.ret)));
                            }
                            _ => {}
                        }
                    }
                    let field_exp = struct_ty.and_then(|st_ty| match self.sema.types.get(st_ty) {
                        TypeKind::Struct(st) => {
                            st.fields.iter().find(|f| f.name == *fname).map(|f| f.ty)
                        }
                        _ => None,
                    });
                    if let Some(sig) = self.scan_expr_for_closure_sig(name, fval, field_exp) {
                        return Some(sig);
                    }
                }
                base.as_deref()
                    .and_then(|b| self.scan_expr_for_closure_sig(name, b, None))
            }
            ExprKind::For(__fe) => {
                let ForExpr {
                    pat, iter, body, ..
                } = __fe.as_ref();
                if let Some(sig) = self.scan_expr_for_closure_sig(name, iter, None) {
                    return Some(sig);
                }
                let mark = self.hint_env.len();
                if let Some(et) = self.infer_for_iter_elem_ty(iter, true).or_else(|| {
                    if let PatKind::Ident {
                        name: sname,
                        subpat: None,
                        ..
                    } = &pat.kind
                        && sname != name
                    {
                        self.scan_stmts_for_var_hint(sname, &body.stmts, body.tail.as_deref(), None)
                    } else {
                        None
                    }
                }) {
                    self.push_pat_hint_bindings(pat, et, name);
                }
                let res =
                    self.infer_closure_sig_hint(name, &body.stmts, body.tail.as_deref(), None);
                self.hint_env.truncate(mark);
                res
            }
            ExprKind::While(__wh) => {
                let WhileExpr { cond, body, .. } = __wh.as_ref();
                self.scan_expr_for_closure_sig(name, cond, None)
                    .or_else(|| {
                        self.infer_closure_sig_hint(name, &body.stmts, body.tail.as_deref(), None)
                    })
            }
            ExprKind::WhileLet(__wl) => {
                let WhileLetExpr {
                    pat,
                    scrutinee,
                    body,
                    ..
                } = __wl.as_ref();
                if let Some(sig) = self.scan_expr_for_closure_sig(name, scrutinee, None) {
                    return Some(sig);
                }
                let mark = self.hint_env.len();
                if let Some(sty) = self.quick_infer_expr_ty(scrutinee) {
                    self.push_pat_hint_bindings(pat, sty, name);
                }
                let res =
                    self.infer_closure_sig_hint(name, &body.stmts, body.tail.as_deref(), None);
                self.hint_env.truncate(mark);
                res
            }
            ExprKind::Loop { body, .. } => {
                self.infer_closure_sig_hint(name, &body.stmts, body.tail.as_deref(), None)
            }
            ExprKind::Match { scrutinee, arms } => {
                if let Some(sig) = self.scan_expr_for_closure_sig(name, scrutinee, None) {
                    return Some(sig);
                }
                let sty = self.quick_infer_expr_ty(scrutinee);
                let arm_expected = expected.or_else(|| {
                    // Infer expected match type from sibling arms not mentioning `name`,
                    // merging tuple slots across arms when some arms contain `None`.
                    let mut tuple_slots: Option<Vec<Option<TypeId>>> = None;
                    for arm in arms {
                        if expr_mentions_ident(&arm.body, name) {
                            continue;
                        }
                        let mark = self.hint_env.len();
                        if let Some(st) = sty {
                            self.push_pat_hint_bindings(&arm.pat, st, name);
                        }
                        let direct = self.quick_infer_expr_ty_ex(&arm.body, false);
                        if let Some(dt) = direct
                            && dt != TY_NEVER
                            && !self.sema.types.is_unsized(dt)
                        {
                            self.hint_env.truncate(mark);
                            return Some(dt);
                        }
                        let tail_e = match &arm.body.kind {
                            ExprKind::Block { block, .. } => {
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
                                                init.as_ref().and_then(|ie| {
                                                    self.quick_infer_expr_ty_ex(ie, false)
                                                })
                                            });
                                        if let Some(bt) = bty {
                                            self.push_pat_hint_bindings(pat, bt, name);
                                        }
                                    }
                                }
                                block.tail.as_deref()
                            }
                            _ => Some(&arm.body),
                        };
                        if let Some(Expr {
                            kind: ExprKind::Tuple(es),
                            ..
                        }) = tail_e
                            && !es.is_empty()
                        {
                            let slots = tuple_slots.get_or_insert_with(|| vec![None; es.len()]);
                            if slots.len() == es.len() {
                                for (slot, e) in slots.iter_mut().zip(es.iter()) {
                                    if slot.is_none()
                                        && let Some(et) = self.quick_infer_expr_ty_ex(e, false)
                                        && et != TY_NEVER
                                        && !self.sema.types.is_unsized(et)
                                    {
                                        *slot = Some(et);
                                    }
                                }
                            }
                        }
                        self.hint_env.truncate(mark);
                    }
                    tuple_slots.and_then(|slots| {
                        slots
                            .into_iter()
                            .collect::<Option<Vec<TypeId>>>()
                            .map(|elems| self.sema.types.intern_tuple(elems))
                    })
                });
                let mut merged: Option<(Vec<TypeId>, Option<TypeId>)> = None;
                for arm in arms {
                    let mark = self.hint_env.len();
                    let pat_ty = match &arm.pat.kind {
                        PatKind::Struct(__sp) => {
                            let StructPat { path, .. } = __sp.as_ref();
                            self.sema
                                .resolve_enum_variant_path(path, self.mod_id, self.self_ty)
                                .map(|(ety, _)| ety)
                                .or_else(|| {
                                    self.sema.resolve_type_path(path, self.mod_id, self.self_ty)
                                })
                        }
                        PatKind::TupleStruct(__ts) => {
                            let TupleStructPat { path, .. } = __ts.as_ref();
                            self.sema
                                .resolve_enum_variant_path(path, self.mod_id, self.self_ty)
                                .map(|(ety, _)| ety)
                                .or_else(|| {
                                    self.sema.resolve_type_path(path, self.mod_id, self.self_ty)
                                })
                        }
                        _ => None,
                    };
                    let eff_st = match (sty, pat_ty) {
                        (Some(st), Some(pt))
                            if self.sema.types.deref_inner(st).unwrap_or(st) != pt =>
                        {
                            Some(pt)
                        }
                        (Some(st), _) => Some(st),
                        (None, Some(pt)) => Some(pt),
                        (None, None) => arm_expected.filter(|&exp| {
                            matches!(
                                &arm.pat.kind,
                                PatKind::TupleStruct(__ts)
                                    if { let TupleStructPat { path, elems, .. } = __ts.as_ref(); path.last().map(String::as_str) == Some("Some")
                                        && elems.len() == 1 }) && self
                                .sema
                                .mono_type_origin
                                .get(&exp)
                                .is_some_and(|&(og, _)| Some(og) == self.sema.core_option_gid())
                        }),
                    };
                    if let Some(st) = eff_st {
                        self.push_pat_hint_bindings(&arm.pat, st, name);
                    }
                    let res = arm
                        .guard
                        .as_ref()
                        .and_then(|g| self.scan_expr_for_closure_sig(name, g, Some(TY_BOOL)))
                        .or_else(|| {
                            if let Some(g) = &arm.guard {
                                self.push_cond_let_bindings(g, name);
                            }
                            self.scan_expr_for_closure_sig(name, &arm.body, arm_expected)
                        });
                    self.hint_env.truncate(mark);
                    if let Some(sig) = res {
                        merged = Some(match merged {
                            None => sig,
                            Some((fp, fr)) => {
                                let merged_params = if fp.is_empty() {
                                    sig.0
                                } else if fp.len() == sig.0.len() {
                                    fp.iter()
                                        .zip(sig.0.iter())
                                        .map(|(&a, &b)| {
                                            if a == TY_I32
                                                && b != TY_I32
                                                && self.sema.types.is_int(b)
                                            {
                                                b
                                            } else if let Some(u) =
                                                self.unify_ref_deref_branch(a, b)
                                            {
                                                u
                                            } else {
                                                a
                                            }
                                        })
                                        .collect()
                                } else {
                                    fp
                                };
                                (merged_params, fr.or(sig.1))
                            }
                        });
                    }
                }
                merged
            }
            ExprKind::FormatPrint(__fp) => {
                let FormatPrintExpr { args, .. } = __fp.as_ref();
                for a in args {
                    if let Some(sig) = self.scan_expr_for_closure_sig(name, a, None) {
                        return Some(sig);
                    }
                }
                None
            }
            ExprKind::Panic(__pe) => {
                let PanicExpr { args, .. } = __pe.as_ref();
                for a in args {
                    if let Some(sig) = self.scan_expr_for_closure_sig(name, a, None) {
                        return Some(sig);
                    }
                }
                None
            }
            ExprKind::FormatWrite(__fw) => {
                let FormatWriteExpr { target, args, .. } = __fw.as_ref();
                self.scan_expr_for_closure_sig(name, target, None)
                    .or_else(|| {
                        for a in args {
                            if let Some(sig) = self.scan_expr_for_closure_sig(name, a, None) {
                                return Some(sig);
                            }
                        }
                        None
                    })
            }
            ExprKind::Field { base, .. } => self.scan_expr_for_closure_sig(name, base, None),
            ExprKind::Async(__ae) => {
                let AsyncExpr { body, .. } = __ae.as_ref();
                self.infer_closure_sig_hint(name, &body.stmts, body.tail.as_deref(), None)
            }
            _ => None,
        }
    }

    pub(in super::super) fn method_param_closure_hint(
        &mut self,
        rty: TypeId,
        method: &str,
        arg_idx: usize,
    ) -> Option<(Vec<TypeId>, Option<TypeId>)> {
        let mut cur = rty;
        loop {
            if let Some((impl_idx, mut imp_subst, fdecl, _attrs, imp_mod, _file)) =
                self.sema.find_generic_impl_method(cur, method)
            {
                for gp in &fdecl.generics {
                    match gp {
                        GenericParam::Type(__tp) => {
                            let TypeGenericParam { name, .. } = __tp.as_ref();
                            imp_subst.types.remove(name);
                        }
                        GenericParam::Const(__cp) => {
                            let ConstGenericParam { name, .. } = __cp.as_ref();
                            imp_subst.consts.remove(name);
                        }
                    }
                }
                let typed_params: Vec<&TypeExpr> = fdecl
                    .params
                    .iter()
                    .filter_map(|p| match p {
                        FnParam::Typed { ty, .. } => Some(ty),
                        _ => None,
                    })
                    .collect();
                if let Some(&pte) = typed_params.get(arg_idx) {
                    let mut all_gens = self.sema.generic_impls[impl_idx].block.generics.clone();
                    all_gens.extend(fdecl.generics.iter().cloned());
                    if let Some(sig) = self.closure_hint_for_param(
                        pte,
                        &all_gens,
                        imp_mod,
                        Some(cur),
                        Some(&imp_subst),
                        &BTreeMap::new(),
                        &BTreeMap::new(),
                        None,
                    ) {
                        return Some(sig);
                    }
                }
            }
            if let Some((impl_idx, mut imp_subst, fdecl, _attrs, fn_mod, _file)) = self
                .sema
                .find_trait_impl_method_ex(cur, method, None, &[], true)
            {
                for gp in &fdecl.generics {
                    match gp {
                        GenericParam::Type(__tp) => {
                            let TypeGenericParam { name, .. } = __tp.as_ref();
                            imp_subst.types.remove(name);
                        }
                        GenericParam::Const(__cp) => {
                            let ConstGenericParam { name, .. } = __cp.as_ref();
                            imp_subst.consts.remove(name);
                        }
                    }
                }
                let typed_params: Vec<&TypeExpr> = fdecl
                    .params
                    .iter()
                    .filter_map(|p| match p {
                        FnParam::Typed { ty, .. } => Some(ty),
                        _ => None,
                    })
                    .collect();
                if let Some(&pte) = typed_params.get(arg_idx) {
                    if let Some(tid) = self.sema.trait_impls[impl_idx].trait_id {
                        let tr_mod = self.sema.traits[tid.0 as usize].mod_id;
                        let supers = self.sema.traits[tid.0 as usize].decl.supertraits.clone();
                        let entry = imp_subst
                            .trait_bound_args
                            .entry(String::from("Self"))
                            .or_default();
                        if !entry.iter().any(|(t, _)| *t == tid) {
                            entry.push((tid, Vec::new()));
                        }
                        for spath in &supers {
                            if let Some(stid) = self.sema.resolve_trait_path(spath, tr_mod)
                                && !entry.iter().any(|(t, _)| *t == stid)
                            {
                                entry.push((stid, Vec::new()));
                            }
                        }
                    }
                    let mut all_gens = self.sema.trait_impls[impl_idx].block.generics.clone();
                    all_gens.extend(fdecl.generics.iter().cloned());
                    if let Some(sig) = self.closure_hint_for_param(
                        pte,
                        &all_gens,
                        fn_mod,
                        Some(cur),
                        Some(&imp_subst),
                        &BTreeMap::new(),
                        &BTreeMap::new(),
                        None,
                    ) {
                        return Some(sig);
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
        None
    }

    fn blanket_fn_trait_method_closure_hint(
        &mut self,
        method: &str,
        arg_count: usize,
        expected: Option<TypeId>,
    ) -> Option<(Vec<TypeId>, Option<TypeId>)> {
        fn subst_self_assocs(te: &TypeExpr, assocs: &[(String, TypeExpr)]) -> TypeExpr {
            let kind = match &te.kind {
                TypeExprKind::Path { segs, args } => {
                    if segs.len() == 2
                        && segs[0] == "Self"
                        && args.is_empty()
                        && let Some((_, rep)) = assocs.iter().find(|(n, _)| n == &segs[1])
                    {
                        return rep.clone();
                    }
                    TypeExprKind::Path {
                        segs: segs.clone(),
                        args: args
                            .iter()
                            .map(|ga| match ga {
                                GenericArg::Type(t) => {
                                    GenericArg::Type(subst_self_assocs(t, assocs))
                                }
                                GenericArg::Const(c) => GenericArg::Const(c.clone()),
                            })
                            .collect(),
                    }
                }
                TypeExprKind::Ref { mutable, inner } => TypeExprKind::Ref {
                    mutable: *mutable,
                    inner: Box::new(subst_self_assocs(inner, assocs)),
                },
                TypeExprKind::Tuple(es) => {
                    TypeExprKind::Tuple(es.iter().map(|e| subst_self_assocs(e, assocs)).collect())
                }
                other => other.clone(),
            };
            TypeExpr {
                kind,
                span: te.span,
            }
        }
        self.sema.sync_trait_impl_index();
        let cand_idxs: Vec<usize> = self
            .sema
            .trait_fn_bound_blanket_by_method
            .get(method)
            .cloned()
            .unwrap_or_default();
        for idx in cand_idxs {
            let imp_ref = &self.sema.trait_impls[idx];
            if let Some(tid) = imp_ref.trait_id {
                let in_scope = self.sema.modules[self.mod_id]
                    .traits
                    .values()
                    .any(|&t| t == tid)
                    || self.sema.modules[self.sema.traits[tid.0 as usize].mod_id].crate_root
                        == self.sema.modules[self.mod_id].crate_root;
                if !in_scope {
                    continue;
                }
            }
            if imp_ref.resolved_target.is_some() {
                continue;
            }
            let TypeExprKind::Path { segs, args } = &imp_ref.block.target.kind else {
                continue;
            };
            if segs.len() != 1 || !args.is_empty() {
                continue;
            }
            let pname = segs[0].as_str();
            let Some(fb) = imp_ref.block.generics.iter().find_map(|g| match g {
                GenericParam::Type(__tp)
                    if let TypeGenericParam {
                        name,
                        fn_bound: Some(fb),
                        ..
                    } = __tp.as_ref()
                        && name == pname =>
                {
                    Some(fb.clone())
                }
                _ => None,
            }) else {
                continue;
            };
            let imp = self.sema.trait_impls[idx].clone();
            let Some((fdecl, _, fn_mod, _)) =
                self.sema.lookup_trait_impl_or_default_method(&imp, method)
            else {
                continue;
            };
            if !matches!(fdecl.params.first(), Some(FnParam::SelfParam { .. }))
                || fdecl.params.len() != arg_count + 1
            {
                continue;
            }
            let assocs: Vec<(String, TypeExpr)> = imp
                .block
                .items
                .iter()
                .filter_map(|it| match &it.kind {
                    ItemKind::TypeAlias(__ta) => {
                        let TypeAliasDecl { name, ty, .. } = __ta.as_ref();
                        Some((name.clone(), ty.clone()))
                    }
                    _ => None,
                })
                .collect();
            let mut inf_types = BTreeMap::new();
            let mut inf_consts = BTreeMap::new();
            if let (Some(ret_te), Some(exp)) = (&fdecl.ret, expected) {
                let sub_ret = subst_self_assocs(ret_te, &assocs);
                self.sema.unify_type_expr(
                    &sub_ret,
                    exp,
                    &imp.block.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    fn_mod,
                    None,
                );
            }
            let mut ptys = Vec::with_capacity(fb.params.len());
            let mut ok = true;
            for pte in &fb.params {
                if let Some(pt) =
                    self.try_resolve_under(pte, imp.mod_id, None, None, &inf_types, &inf_consts)
                {
                    ptys.push(pt);
                } else {
                    ok = false;
                    break;
                }
            }
            if !ok {
                continue;
            }
            let ret_opt = fb.ret.as_deref().and_then(|rte| {
                self.try_resolve_under(rte, imp.mod_id, None, None, &inf_types, &inf_consts)
            });
            return Some((ptys, ret_opt));
        }
        None
    }

    /// Infer unified return types for sibling closures placed into a common array
    /// (e.g. `futures::select!` poller closures returning `Option<Poll<__PrivResult<T0, T1>>>`).
    pub(in super::super) fn infer_block_closure_array_ret_hints(
        &mut self,
        stmts: &[Stmt],
    ) -> BTreeMap<String, TypeId> {
        let mut out = BTreeMap::new();
        let Some(fut_tid) = self.sema.core_future_trait_id() else {
            return out;
        };
        let Some(poll_gid) = self.sema.core_poll_gid() else {
            return out;
        };
        let Some(opt_gid) = self.sema.core_option_gid() else {
            return out;
        };

        fn find_poll_map_variant(e: &Expr) -> Option<(&Expr, &[String], bool)> {
            match &e.kind {
                ExprKind::Block { block, .. } => block
                    .tail
                    .as_deref()
                    .and_then(find_poll_map_variant)
                    .or_else(|| {
                        block.stmts.iter().find_map(|st| match &st.kind {
                            StmtKind::Expr { expr, .. } => find_poll_map_variant(expr),
                            _ => None,
                        })
                    }),
                ExprKind::If {
                    then_blk,
                    else_expr,
                    ..
                } => then_blk
                    .tail
                    .as_deref()
                    .and_then(find_poll_map_variant)
                    .or_else(|| else_expr.as_deref().and_then(find_poll_map_variant)),
                ExprKind::Call { callee, args } if args.len() == 1 => {
                    let is_some = matches!(
                        &callee.kind,
                        ExprKind::Path { segs, .. } if segs.last().map(String::as_str) == Some("Some")
                    );
                    find_poll_map_variant(&args[0])
                        .map(|(r, vs, wrapped)| (r, vs, wrapped || is_some))
                }
                ExprKind::MethodCall(__mc)
                    if let MethodCallExpr {
                        receiver,
                        method,
                        args,
                        ..
                    } = __mc.as_ref()
                        && method == "map"
                        && args.len() == 1 =>
                {
                    if let ExprKind::Path { segs, args: __pa } = &args[0].kind
                        && __pa.parent_ty_args().is_empty()
                        && __pa.ty_args().is_empty()
                        && segs.len() >= 2
                    {
                        Some((receiver.as_ref(), segs.as_slice(), false))
                    } else {
                        None
                    }
                }
                _ => None,
            }
        }

        let mut closure_bodies: BTreeMap<&str, &Expr> = BTreeMap::new();
        for st in stmts {
            if let StmtKind::Let(__ls) = &st.kind
                && let LetStmt {
                    pat:
                        Pat {
                            kind:
                                PatKind::Ident {
                                    name, subpat: None, ..
                                },
                            ..
                        },
                    ty: None,
                    init:
                        Some(Expr {
                            kind:
                                ExprKind::Closure {
                                    ret: None, body, ..
                                },
                            ..
                        }),
                    ..
                } = __ls.as_ref()
            {
                closure_bodies.insert(name.as_str(), body.as_ref());
            }
        }
        if closure_bodies.is_empty() {
            return out;
        }

        for st in stmts {
            let StmtKind::Let(__ls) = &st.kind else {
                continue;
            };
            let LetStmt {
                init:
                    Some(Expr {
                        kind: ExprKind::Array(elems),
                        span: arr_span,
                        ..
                    }),
                ..
            } = __ls.as_ref()
            else {
                continue;
            };
            if elems.is_empty() {
                continue;
            }
            let mut names: Vec<&str> = Vec::with_capacity(elems.len());
            let mut all_closures = true;
            for el in elems {
                if let ExprKind::Path { segs, args: __pa } = &el.kind
                    && segs.len() == 1
                    && __pa.parent_ty_args().is_empty()
                    && __pa.ty_args().is_empty()
                    && closure_bodies.contains_key(segs[0].as_str())
                {
                    names.push(segs[0].as_str());
                } else {
                    all_closures = false;
                    break;
                }
            }
            if !all_closures {
                continue;
            }
            let mut target_gid: Option<GenericTypeId> = None;
            let mut wrapped_some = false;
            let mut inf_types: BTreeMap<String, TypeId> = BTreeMap::new();
            let mut inf_consts: BTreeMap<String, (i128, TypeId)> = BTreeMap::new();
            let mut ok = true;
            for &cname in &names {
                let cbody = closure_bodies[cname];
                let Some((recv, vsegs, in_some)) = find_poll_map_variant(cbody) else {
                    ok = false;
                    break;
                };
                wrapped_some |= in_some;
                let Some((egid, vidx)) = self
                    .sema
                    .resolve_generic_enum_variant_path(vsegs, self.mod_id)
                else {
                    ok = false;
                    break;
                };
                if let Some(prev) = target_gid {
                    if prev != egid {
                        ok = false;
                        break;
                    }
                } else {
                    target_gid = Some(egid);
                }
                let fut_var_name = match &recv.kind {
                    ExprKind::Call { callee, args } if !args.is_empty() => {
                        let is_poll = matches!(
                            &callee.kind,
                            ExprKind::Path { segs, .. }
                                if matches!(segs.last().map(String::as_str), Some("poll_unpin" | "poll"))
                        );
                        if is_poll {
                            let mut a0 = &args[0];
                            while let ExprKind::Unary {
                                op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                expr,
                            } = &a0.kind
                            {
                                a0 = expr;
                            }
                            if let ExprKind::Path { segs, .. } = &a0.kind
                                && segs.len() == 1
                            {
                                Some(segs[0].as_str())
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    }
                    _ => None,
                };
                let Some(mut cur_ty) = fut_var_name.and_then(|vn| self.capturable_var_ty(vn))
                else {
                    ok = false;
                    break;
                };
                let mut out_ty = self
                    .sema
                    .resolve_assoc_type(cur_ty, Some(fut_tid), "Output");
                for _ in 0..3 {
                    if out_ty.is_some() {
                        break;
                    }
                    let next = self
                        .sema
                        .pin_inner_ty(cur_ty)
                        .or_else(|| self.sema.types.deref_inner(cur_ty));
                    let Some(nt) = next else {
                        break;
                    };
                    if nt == cur_ty {
                        break;
                    }
                    cur_ty = nt;
                    out_ty = self
                        .sema
                        .resolve_assoc_type(cur_ty, Some(fut_tid), "Output");
                }
                let Some(out_ty) = out_ty else {
                    ok = false;
                    break;
                };
                let tpl = self.sema.generic_types[egid.0 as usize].clone();
                if let GenericTypeKind::Enum(ed) = &tpl.kind
                    && let Some(var) = ed.variants.get(vidx)
                    && let StructKind::Tuple(tfs) = &var.kind
                    && tfs.len() == 1
                {
                    self.sema.unify_type_expr_allow_never(
                        &tfs[0].ty,
                        out_ty,
                        &tpl.generics,
                        &mut inf_types,
                        &mut inf_consts,
                        tpl.mod_id,
                        None,
                    );
                } else {
                    ok = false;
                    break;
                }
            }
            if !ok {
                continue;
            }
            let Some(egid) = target_gid else {
                continue;
            };
            let tpl = self.sema.generic_types[egid.0 as usize].clone();
            let mut margs = Vec::with_capacity(tpl.generics.len());
            let mut all_bound = true;
            for gp in &tpl.generics {
                match gp {
                    GenericParam::Type(__tp) => {
                        let TypeGenericParam { name, .. } = __tp.as_ref();
                        if let Some(&t) = inf_types.get(name) {
                            margs.push(MonoArg::Type(t));
                        } else {
                            all_bound = false;
                            break;
                        }
                    }
                    GenericParam::Const(__cp) => {
                        let ConstGenericParam { name, .. } = __cp.as_ref();
                        if let Some(&(v, _)) = inf_consts.get(name) {
                            margs.push(MonoArg::Const(v));
                        } else {
                            all_bound = false;
                            break;
                        }
                    }
                }
            }
            if !all_bound {
                continue;
            }
            let Ok(enum_ty) = self
                .sema
                .instantiate_generic_type_mono(egid, margs, *arr_span)
            else {
                continue;
            };
            let Ok(poll_ty) = self.sema.instantiate_generic_type_mono(
                poll_gid,
                vec![MonoArg::Type(enum_ty)],
                *arr_span,
            ) else {
                continue;
            };
            let ret_ty = if wrapped_some {
                let Ok(ot) = self.sema.instantiate_generic_type_mono(
                    opt_gid,
                    vec![MonoArg::Type(poll_ty)],
                    *arr_span,
                ) else {
                    continue;
                };
                ot
            } else {
                poll_ty
            };
            for &cname in &names {
                out.insert(String::from(cname), ret_ty);
            }
        }
        out
    }
}
