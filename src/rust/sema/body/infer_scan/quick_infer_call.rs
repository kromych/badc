//! Quick bottom-up type inference for function and constructor call expressions.

use super::*;

impl<'a> BodyChecker<'a> {
    pub(super) fn quick_infer_call_expr_ty(
        &mut self,
        expr: &Expr,
        callee: &Expr,
        args: &[Expr],
    ) -> Option<TypeId> {
        if args.len() == 1
            && let ExprKind::Path { segs, args: __pa } = &callee.kind
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
            && segs.len() >= 2
            && segs[segs.len() - 2] == "slice"
            && let Some(is_mut) = match segs.last().map(String::as_str) {
                Some("from_ref") => Some(false),
                Some("from_mut") => Some(true),
                _ => None,
            }
            && let Some(aty) = self.quick_infer_expr_ty(&args[0])
            && let Some(elem) = self.sema.types.deref_inner(aty)
            && !self.sema.types.is_unsized(elem)
        {
            let sl = self.sema.types.intern_slice(elem);
            return Some(self.sema.types.intern_ref(is_mut, sl));
        }
        if args.is_empty()
            && let ExprKind::Closure {
                params: cparams,
                ret: cret,
                body: cbody,
                ..
            } = &callee.kind
            && cparams.is_empty()
        {
            if let Some(rt) = cret.as_deref()
                && !type_expr_has_infer(rt)
                && let Ok(t) = self.sema.resolve_type(rt, self.mod_id, self.self_ty)
            {
                return Some(t);
            }
            if let Some(t) = self.quick_infer_expr_ty(cbody) {
                return Some(t);
            }
            if let ExprKind::Block { block, .. } = &cbody.kind
                && let Some(tail) = block.tail.as_deref()
                && let ExprKind::Call {
                    callee: tc,
                    args: targs,
                } = &tail.kind
                && targs.len() == 1
                && let ExprKind::Path {
                    segs: tsegs,
                    args: __pa,
                } = &tc.kind
                && __pa.parent_ty_args().is_empty()
                && __pa.ty_args().is_empty()
                && tsegs.last().map(String::as_str) == Some("Ok")
                && let Some(ok_ty) = self.quick_infer_expr_ty(&targs[0])
                && let Some(rgid) = self.sema.core_result_gid()
            {
                let mut err_ty = None;
                for st in &block.stmts {
                    if let StmtKind::Expr {
                        expr:
                            Expr {
                                kind: ExprKind::Try(inner),
                                ..
                            },
                        ..
                    } = &st.kind
                        && let Some(it) = self.quick_infer_expr_ty(inner)
                        && let TypeKind::Enum(et) = self.sema.types.get(it)
                        && let Some(ev) = et
                            .variants
                            .iter()
                            .find(|v| v.name == "Err" && v.fields.len() == 1)
                    {
                        err_ty = Some(ev.fields[0].ty);
                        break;
                    }
                }
                if let Some(et) = err_ty
                    && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                        rgid,
                        vec![MonoArg::Type(ok_ty), MonoArg::Type(et)],
                        expr.span,
                    )
                {
                    return Some(rt);
                }
            }
        }
        if let Some(cty) = self.quick_infer_expr_ty(callee) {
            let cinner = self.sema.types.deref_inner(cty).unwrap_or(cty);
            if let TypeKind::FnPtr(fp) = self.sema.types.get(cinner) {
                return Some(fp.ret);
            }
            if let Some(cinfo) = self.sema.closures.get(&cinner) {
                return Some(cinfo.ret);
            }
        }
        if let ExprKind::QualifiedPath(__qe) = &callee.kind
            && let QualifiedPathExpr {
                self_ty: qself,
                trait_path,
                item,
                ..
            } = __qe.as_ref()
            && !type_expr_has_infer(qself)
            && let Ok(sty) = self.sema.resolve_type(qself, self.mod_id, self.self_ty)
        {
            if trait_path.is_none() {
                if matches!(item.as_str(), "from" | "default") {
                    return Some(sty);
                }
                if let Some(fid) = self.sema.get_inherent_method(sty, item) {
                    if let Err(e) = self.sema.ensure_rpit_fn_checked(fid) {
                        self.sema.errors.push(e);
                    }
                    return Some(self.sema.fn_sigs[fid.0 as usize].ret);
                }
                if let Some((_, imp_subst, fdecl, _, imp_mod, _)) =
                    self.sema.find_generic_impl_method(sty, item)
                {
                    let Some(ret_te) = &fdecl.ret else {
                        return Some(TY_UNIT);
                    };
                    if matches!(
                        &ret_te.kind,
                        TypeExprKind::Path { segs, args }
                            if segs.len() == 1 && segs[0] == "Self" && args.is_empty()
                    ) {
                        return Some(sty);
                    }
                    self.sema.push_subst(imp_subst);
                    let res = self.sema.resolve_type(ret_te, imp_mod, Some(sty)).ok();
                    self.sema.pop_subst();
                    if res.is_some() {
                        return res;
                    }
                }
            } else if let Some(tp) = trait_path
                && let Some(tid) = self.sema.resolve_trait_path(tp, self.mod_id)
                && let Some((_, imp_subst, fdecl, _, imp_mod, _)) =
                    self.sema.find_trait_impl_method(sty, item, Some(tid))
            {
                let Some(ret_te) = &fdecl.ret else {
                    return Some(TY_UNIT);
                };
                if matches!(
                    &ret_te.kind,
                    TypeExprKind::Path { segs, args }
                        if segs.len() == 1 && segs[0] == "Self" && args.is_empty()
                ) {
                    return Some(sty);
                }
                self.sema.push_subst(imp_subst);
                let res = self.sema.resolve_type(ret_te, imp_mod, Some(sty)).ok();
                self.sema.pop_subst();
                if res.is_some() {
                    return res;
                }
            }
        }
        if let ExprKind::Path { segs, args: __pa } = &callee.kind {
            let parent_ty_args = __pa.parent_ty_args();
            let ty_args = __pa.ty_args();
            if parent_ty_args.is_empty()
                && ty_args.is_empty()
                && let Some(et) = self.quick_infer_generic_enum_ctor(segs, args, false, expr.span)
            {
                return Some(et);
            }
            if parent_ty_args.is_empty()
                && ty_args.is_empty()
                && let Some((et, _)) =
                    self.sema
                        .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
            {
                return Some(et);
            }
            if args.len() == 1
                && parent_ty_args.is_empty()
                && ty_args.is_empty()
                && segs.last().map(String::as_str) == Some("Some")
                && !is_untyped_int_expr(&args[0])
                && !is_untyped_float_expr(&args[0])
                && let Some(inner_t) = self.quick_infer_expr_ty(&args[0])
                && let Some(opt_gid) = self.sema.core_option_gid()
                && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                    opt_gid,
                    vec![MonoArg::Type(inner_t)],
                    expr.span,
                )
            {
                return Some(ot);
            }
            if segs.len() >= 2
                && parent_ty_args.is_empty()
                && ty_args.is_empty()
                && args.len() == 1
                && segs.last().map(String::as_str) == Some("clone")
                && let Some(arg_ty) = self.quick_infer_expr_ty(&args[0])
            {
                return Some(self.sema.types.deref_inner(arg_ty).unwrap_or(arg_ty));
            }
            if segs.len() >= 2
                && parent_ty_args.is_empty()
                && ty_args.is_empty()
                && args.len() == 1
                && matches!(segs.last().map(String::as_str), Some("from" | "default"))
                && let Some(tty) = self.sema.resolve_type_path_or_assoc(
                    &segs[..segs.len() - 1],
                    self.mod_id,
                    self.self_ty,
                )
            {
                return Some(tty);
            }
            if segs.len() == 1
                && parent_ty_args.is_empty()
                && ty_args.is_empty()
                && let Some(vty) = self
                    .hint_env
                    .get(&segs[0])
                    .flatten()
                    .or_else(|| self.capturable_var_ty(&segs[0]))
            {
                let mut inner_v = self.sema.types.deref_inner(vty).unwrap_or(vty);
                if let Some(bin) = self.sema.box_inner_ty(inner_v) {
                    inner_v = bin;
                }
                if let Some(cinfo) = self.sema.closures.get(&inner_v) {
                    return Some(cinfo.ret);
                }
                if let TypeKind::FnPtr(fp) = self.sema.types.get(inner_v) {
                    return Some(fp.ret);
                }
                if let TypeKind::DynTrait(dt) = self.sema.types.get(inner_v)
                    && let Some((_, r)) = dt.fn_sig
                {
                    return Some(r);
                }
            }
            if let Some(fid) = self.sema.resolve_fn_path(segs, self.mod_id, self.self_ty) {
                if let Err(e) = self.sema.ensure_rpit_fn_checked(fid) {
                    self.sema.errors.push(e);
                }
                return Some(self.sema.fn_sigs[fid.0 as usize].ret);
            }
            if let Some(eid) = self.sema.resolve_extern_fn_path(segs, self.mod_id) {
                return Some(self.sema.extern_fns[eid.0 as usize].ret);
            }
            if segs.last().map(String::as_str) == Some("replace")
                && args.len() == 2
                && let Some(src_ty) = self.quick_infer_expr_ty(&args[1])
            {
                return Some(src_ty);
            }
            if let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id) {
                let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
                if let Some(ret_te) = &tpl.decl.ret
                    && !crate::rust::sema::type_expr_has_impl_trait(ret_te)
                {
                    let mut inf_types = BTreeMap::new();
                    let mut inf_consts = BTreeMap::new();
                    for (gp, ga) in tpl.decl.generics.iter().zip(ty_args.iter()) {
                        match (gp, ga) {
                            (GenericParam::Type(__tp), GenericArg::Type(te))
                                if let TypeGenericParam { name, .. } = __tp.as_ref()
                                    && !type_expr_has_infer(te) =>
                            {
                                if let Ok(t) = self.sema.resolve_type(te, self.mod_id, self.self_ty)
                                {
                                    inf_types.insert(name.clone(), t);
                                }
                            }
                            (GenericParam::Const(__cp), GenericArg::Const(ce)) => {
                                let ConstGenericParam { name, ty, .. } = __cp.as_ref();
                                if let Ok(cty) = self.sema.resolve_type(ty, tpl.mod_id, None)
                                    && let Ok((cv, _)) = self.sema.eval_const_expr(
                                        ce,
                                        Some(cty),
                                        self.mod_id,
                                        self.self_ty,
                                    )
                                    && let Some(v) = cv.as_i128()
                                {
                                    inf_consts.insert(name.clone(), (v, cty));
                                }
                            }
                            _ => {}
                        }
                    }
                    let typed_params: Vec<&TypeExpr> = tpl
                        .decl
                        .params
                        .iter()
                        .filter_map(|p| match p {
                            FnParam::Typed { ty, .. } => Some(ty),
                            _ => None,
                        })
                        .collect();
                    for (a, pte) in args.iter().zip(typed_params.iter()) {
                        if let Some(at) = self.quick_infer_expr_ty(a) {
                            self.sema.unify_type_expr(
                                pte,
                                at,
                                &tpl.decl.generics,
                                &mut inf_types,
                                &mut inf_consts,
                                tpl.mod_id,
                                None,
                            );
                        }
                    }
                    if args.is_empty()
                        && ty_args.is_empty()
                        && inf_types.is_empty()
                        && segs.last().map(String::as_str) == Some("empty")
                        && let Some(item_ty) = self.rpit_iter_item
                        && tpl.decl.generics.len() == 1
                        && let GenericParam::Type(__tp) = &tpl.decl.generics[0]
                        && let TypeGenericParam { name, .. } = __tp.as_ref()
                    {
                        inf_types.insert(name.clone(), item_ty);
                    }
                    if let Some(rt) = self.try_resolve_under(
                        ret_te,
                        tpl.mod_id,
                        None,
                        None,
                        &inf_types,
                        &inf_consts,
                    ) {
                        return Some(rt);
                    }
                }
            }
            if segs.len() >= 2
                && segs.last().map(String::as_str) == Some("from_raw")
                && args.len() == 1
                && segs[segs.len() - 2] == "Box"
                && let Some(bgid) = self
                    .sema
                    .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                && let Some(pty) = self.quick_infer_expr_ty(&args[0])
                && let TypeKind::Ptr { inner, .. } = *self.sema.types.get(pty)
                && let Ok(bty) = self.sema.instantiate_generic_type_mono(
                    bgid,
                    vec![MonoArg::Type(inner)],
                    expr.span,
                )
            {
                return Some(bty);
            }
            if let Some(st_ty) = self.sema.resolve_type_path(segs, self.mod_id, self.self_ty) {
                return Some(st_ty);
            }
            if segs.len() >= 2
                && let Some(recv_ty) =
                    self.sema
                        .resolve_type_path(&segs[..segs.len() - 1], self.mod_id, self.self_ty)
            {
                let mname = segs.last().unwrap();
                if let Some(fid) = self.sema.get_inherent_method(recv_ty, mname) {
                    return Some(self.sema.fn_sigs[fid.0 as usize].ret);
                }
                if let Some((_idx, imp_subst, fdecl, _attrs, fn_mod, _file)) = self
                    .sema
                    .find_generic_impl_method(recv_ty, mname)
                    .or_else(|| {
                        (args.len() == 1)
                            .then(|| self.quick_infer_expr_ty(&args[0]))
                            .flatten()
                            .and_then(|aty| {
                                self.sema.find_trait_impl_method_with_trait_args(
                                    recv_ty,
                                    mname,
                                    None,
                                    &[aty],
                                )
                            })
                    })
                    .or_else(|| self.sema.find_trait_impl_method(recv_ty, mname, None))
                {
                    if let Some(ref ret_te) = fdecl.ret {
                        let mut inf_types = BTreeMap::new();
                        let mut inf_consts = BTreeMap::new();
                        if !fdecl.generics.is_empty() {
                            for (gp, ga) in fdecl.generics.iter().zip(ty_args.iter()) {
                                if let (GenericParam::Type(__tp), GenericArg::Type(p_te)) = (gp, ga)
                                    && let TypeGenericParam { name, .. } = __tp.as_ref()
                                    && !type_expr_has_infer(p_te)
                                    && let Ok(cty) =
                                        self.sema.resolve_type(p_te, self.mod_id, self.self_ty)
                                {
                                    inf_types.insert(name.clone(), cty);
                                }
                            }
                            let typed_params: Vec<&TypeExpr> = fdecl
                                .params
                                .iter()
                                .filter_map(|p| match p {
                                    FnParam::Typed { pat, ty, .. }
                                        if !matches!(
                                            &pat.kind,
                                            PatKind::Ident { name, .. } if name == "self"
                                        ) =>
                                    {
                                        Some(ty)
                                    }
                                    _ => None,
                                })
                                .collect();
                            for (a, pte) in args.iter().zip(typed_params.iter()) {
                                if let Some(at) = self.quick_infer_expr_ty(a) {
                                    self.sema.unify_type_expr(
                                        pte,
                                        at,
                                        &fdecl.generics,
                                        &mut inf_types,
                                        &mut inf_consts,
                                        fn_mod,
                                        Some(recv_ty),
                                    );
                                }
                            }
                        }
                        if let Some(rt) = self.try_resolve_under(
                            ret_te,
                            fn_mod,
                            Some(recv_ty),
                            Some(&imp_subst),
                            &inf_types,
                            &inf_consts,
                        ) {
                            return Some(rt);
                        }
                    } else if fdecl.generics.is_empty() {
                        return Some(TY_UNIT);
                    }
                }
            }
            if segs.len() >= 2
                && parent_ty_args.is_empty()
                && let Some(tid) = self
                    .sema
                    .resolve_trait_path(&segs[..segs.len() - 1], self.mod_id)
            {
                let mname = segs.last().unwrap();
                let tr = self.sema.traits[tid.0 as usize].clone();
                if let Some(fdecl) = tr.decl.items.iter().find_map(|it| match it {
                    TraitItem::Fn(f) if f.name == *mname => Some(f),
                    _ => None,
                }) {
                    let takes_self = fdecl.params.first().is_some_and(|p| match p {
                        FnParam::SelfParam { .. } => true,
                        FnParam::Typed { pat, .. } => matches!(
                            &pat.kind,
                            PatKind::Ident { name, .. } if name == "self"
                        ),
                    });
                    let self_arg_ty = if takes_self {
                        args.first()
                            .and_then(|a| self.quick_infer_expr_ty(a))
                            .map(|t| self.sema.types.deref_inner(t).unwrap_or(t))
                    } else {
                        None
                    };
                    if let Some(ref ret_te) = fdecl.ret {
                        if let Some(rt) = self.try_resolve_under(
                            ret_te,
                            tr.mod_id,
                            self_arg_ty,
                            None,
                            &BTreeMap::new(),
                            &BTreeMap::new(),
                        ) {
                            return Some(rt);
                        }
                    } else if fdecl.generics.is_empty() {
                        return Some(TY_UNIT);
                    }
                }
            }
            if segs.len() >= 2
                && let Some(gid) = self
                    .sema
                    .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                && let ugid = self.unwrap_generic_type_alias(gid)
                && ty_args.is_empty()
                && let fn_name = segs.last().unwrap()
                && self
                    .sema
                    .find_generic_impl_for_type_template(gid, fn_name)
                    .is_none()
                && (ugid == gid
                    || self
                        .sema
                        .find_generic_impl_for_type_template(ugid, fn_name)
                        .is_none())
            {
                let matching_fids: Vec<_> = self
                    .sema
                    .inherent_methods_by_name
                    .get(fn_name)
                    .map(|list| {
                        list.iter()
                            .filter_map(|&(ty_id, fid)| {
                                if self
                                    .sema
                                    .mono_type_origin
                                    .get(&ty_id)
                                    .is_some_and(|(og, _)| *og == ugid || *og == gid)
                                    && self.sema.fn_sigs[fid.0 as usize].params.len() == args.len()
                                {
                                    Some(fid)
                                } else {
                                    None
                                }
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                if matching_fids.len() == 1 {
                    return Some(self.sema.fn_sigs[matching_fids[0].0 as usize].ret);
                }
            }
            if segs.len() >= 2
                && let Some(gid) = self
                    .sema
                    .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                && let ugid = self.unwrap_generic_type_alias(gid)
                && let Some((matched_via_ugid, imp, fdecl)) = {
                    self.sema.sync_generic_impl_index();
                    let fn_name = segs.last().unwrap();
                    self.sema
                        .find_generic_impl_for_type_template(gid, fn_name)
                        .map(|(_, imp, fdecl, _)| (false, imp, fdecl))
                        .or_else(|| {
                            (ugid != gid)
                                .then(|| {
                                    self.sema
                                        .find_generic_impl_for_type_template(ugid, fn_name)
                                        .map(|(_, imp, fdecl, _)| (true, imp, fdecl))
                                })
                                .flatten()
                        })
                }
                && let Some(ret_te) = &fdecl.ret
            {
                let mut inf_types = BTreeMap::new();
                let mut inf_consts = BTreeMap::new();
                if matched_via_ugid
                    && let TypeExprKind::Path { args: targs, .. } = &imp.block.target.kind
                {
                    let raw_tpl = self.sema.generic_types[gid.0 as usize].clone();
                    if let GenericTypeKind::Alias(TypeExpr {
                        kind: TypeExprKind::Path { args: aargs, .. },
                        ..
                    }) = &raw_tpl.kind
                    {
                        for (ta, aa) in targs.iter().zip(aargs.iter()) {
                            if let (GenericArg::Type(t_te), GenericArg::Type(a_te)) = (ta, aa)
                                && !type_expr_has_infer(a_te)
                                && let Ok(cty) = self.sema.resolve_type(a_te, raw_tpl.mod_id, None)
                            {
                                self.sema.unify_type_expr(
                                    t_te,
                                    cty,
                                    &imp.block.generics,
                                    &mut inf_types,
                                    &mut inf_consts,
                                    imp.mod_id,
                                    None,
                                );
                            }
                        }
                    }
                }
                if !parent_ty_args.is_empty()
                    && let TypeExprKind::Path { args: targs, .. } = &imp.block.target.kind
                {
                    for (ta, pa) in targs.iter().zip(parent_ty_args.iter()) {
                        match (ta, pa) {
                            (GenericArg::Type(t_te), GenericArg::Type(p_te))
                                if !type_expr_has_infer(p_te) =>
                            {
                                if let Ok(cty) =
                                    self.sema.resolve_type(p_te, self.mod_id, self.self_ty)
                                {
                                    self.sema.unify_type_expr(
                                        t_te,
                                        cty,
                                        &imp.block.generics,
                                        &mut inf_types,
                                        &mut inf_consts,
                                        imp.mod_id,
                                        None,
                                    );
                                } else if let TypeExprKind::Path {
                                    segs: tsegs,
                                    args: ta_empty,
                                } = &t_te.kind
                                    && tsegs.len() == 1
                                    && ta_empty.is_empty()
                                    && imp.block.generics.iter().any(|gp| {
                                        matches!(
                                            gp,
                                            GenericParam::Const(__cp)
                                                if { let ConstGenericParam { name, .. } = __cp.as_ref(); name == &tsegs[0] })
                                    })
                                    && let TypeExprKind::Path {
                                        segs: psegs,
                                        args: pa_empty,
                                    } = &p_te.kind
                                    && pa_empty.is_empty()
                                    && let Some((cv, cty)) = self.sema.resolve_const_path(
                                        psegs,
                                        self.mod_id,
                                        self.self_ty,
                                    )
                                    && let Some(iv) = cv.as_i128()
                                {
                                    inf_consts.insert(tsegs[0].clone(), (iv, cty));
                                }
                            }
                            (GenericArg::Type(t_te), GenericArg::Const(p_ce)) => {
                                if let TypeExprKind::Path {
                                    segs: tsegs,
                                    args: ta_empty,
                                } = &t_te.kind
                                    && tsegs.len() == 1
                                    && ta_empty.is_empty()
                                    && let Ok((cv, cty)) = self.sema.eval_const_expr(
                                        p_ce,
                                        None,
                                        self.mod_id,
                                        self.self_ty,
                                    )
                                    && let Some(iv) = cv.as_i128()
                                {
                                    inf_consts.insert(tsegs[0].clone(), (iv, cty));
                                }
                            }
                            (GenericArg::Const(t_ce), GenericArg::Const(p_ce)) => {
                                if let ExprKind::Path { segs: csegs, .. } = &t_ce.kind
                                    && csegs.len() == 1
                                    && let Ok((cv, cty)) = self.sema.eval_const_expr(
                                        p_ce,
                                        None,
                                        self.mod_id,
                                        self.self_ty,
                                    )
                                    && let Some(iv) = cv.as_i128()
                                {
                                    inf_consts.insert(csegs[0].clone(), (iv, cty));
                                }
                            }
                            _ => {}
                        }
                    }
                }
                if !ty_args.is_empty() {
                    for (gp, ga) in fdecl.generics.iter().zip(ty_args.iter()) {
                        match (gp, ga) {
                            (GenericParam::Type(__tp), GenericArg::Type(p_te))
                                if let TypeGenericParam { name, .. } = __tp.as_ref()
                                    && !type_expr_has_infer(p_te) =>
                            {
                                if let Ok(cty) =
                                    self.sema.resolve_type(p_te, self.mod_id, self.self_ty)
                                {
                                    inf_types.insert(name.clone(), cty);
                                }
                            }
                            (GenericParam::Const(__cp), GenericArg::Const(p_ce)) => {
                                let ConstGenericParam { name, .. } = __cp.as_ref();
                                if let Ok((cv, cty)) =
                                    self.sema
                                        .eval_const_expr(p_ce, None, self.mod_id, self.self_ty)
                                    && let Some(iv) = cv.as_i128()
                                {
                                    inf_consts.insert(name.clone(), (iv, cty));
                                }
                            }
                            _ => {}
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
                for (a, pte) in args.iter().zip(typed_params.iter()) {
                    if let Some(at) = self.quick_infer_expr_ty(a) {
                        self.sema.unify_type_expr(
                            pte,
                            at,
                            &imp.block.generics,
                            &mut inf_types,
                            &mut inf_consts,
                            imp.mod_id,
                            None,
                        );
                    } else if let ExprKind::Closure {
                        params: cparams, ..
                    } = &a.kind
                    {
                        let (umod, exp_pte) =
                            self.expand_type_alias_for_unify(imp.mod_id, (*pte).clone());
                        let expected_fparams: Option<Vec<TypeExpr>> = match &exp_pte.kind {
                            TypeExprKind::FnPtr(__fp) => {
                                let FnPtrTypeExpr { params: fps, .. } = __fp.as_ref();
                                Some(fps.clone())
                            }
                            TypeExprKind::ImplFn(fb) => Some(fb.params.clone()),
                            TypeExprKind::Path { segs: ps, args: pa }
                                if ps.len() == 1 && pa.is_empty() =>
                            {
                                fdecl
                                    .generics
                                    .iter()
                                    .chain(imp.block.generics.iter())
                                    .find_map(|gp| match gp {
                                        GenericParam::Type(__tp)
                                            if let TypeGenericParam {
                                                name,
                                                fn_bound: Some(fb),
                                                ..
                                            } = __tp.as_ref()
                                                && name == &ps[0] =>
                                        {
                                            Some(fb.params.clone())
                                        }
                                        _ => None,
                                    })
                            }
                            _ => None,
                        };
                        if let Some(fps) = expected_fparams
                            && fps.len() == cparams.len()
                        {
                            for (cp, fpt) in cparams.iter().zip(fps.iter()) {
                                if let Some(c_te) = &cp.ty
                                    && !type_expr_has_infer(c_te)
                                    && let Ok(cty) =
                                        self.sema.resolve_type(c_te, self.mod_id, self.self_ty)
                                {
                                    self.sema.unify_type_expr(
                                        fpt,
                                        cty,
                                        &imp.block.generics,
                                        &mut inf_types,
                                        &mut inf_consts,
                                        umod,
                                        None,
                                    );
                                }
                            }
                        }
                        continue;
                    } else {
                        continue;
                    }
                    if let Some(at) = self.quick_infer_expr_ty(a) {
                        let (p_inner_te, at_inner) = match &pte.kind {
                            TypeExprKind::Ref { inner, .. } => (
                                inner.as_ref(),
                                self.sema.types.deref_inner(at).unwrap_or(at),
                            ),
                            _ => (*pte, at),
                        };
                        if let TypeExprKind::Path {
                            segs: psegs,
                            args: pargs,
                        } = &p_inner_te.kind
                            && psegs.len() == 1
                            && pargs.is_empty()
                        {
                            let abounds: Vec<(Vec<String>, String, TypeExpr)> = fdecl
                                .generics
                                .iter()
                                .find_map(|gp| match gp {
                                    GenericParam::Type(__tp)
                                        if let TypeGenericParam {
                                            name, assoc_bounds, ..
                                        } = __tp.as_ref()
                                            && name == &psegs[0] =>
                                    {
                                        Some(assoc_bounds.clone())
                                    }
                                    _ => None,
                                })
                                .unwrap_or_default();
                            for (tp, an, ate) in &abounds {
                                let tid_opt = if an == "Item"
                                    && matches!(
                                        tp.last().map(String::as_str),
                                        Some("IntoIterator" | "Iterator")
                                    ) {
                                    self.sema
                                        .core_trait_id("iter", "IntoIterator")
                                        .or_else(|| self.sema.core_trait_id("iter", "Iterator"))
                                } else {
                                    self.sema.resolve_trait_path(tp, imp.mod_id)
                                };
                                let resolved_assoc = tid_opt
                                    .and_then(|tid| {
                                        self.sema.resolve_assoc_type(at_inner, Some(tid), an)
                                    })
                                    .or_else(|| self.sema.resolve_assoc_type(at_inner, None, an))
                                    .or_else(|| {
                                        (an == "Item").then(|| {
                                            self.sema.core_trait_id("iter", "Iterator").and_then(
                                                |it| {
                                                    self.sema.resolve_assoc_type(
                                                        at_inner,
                                                        Some(it),
                                                        "Item",
                                                    )
                                                },
                                            )
                                        })?
                                    });
                                if let Some(assoc_ty) = resolved_assoc {
                                    self.sema.unify_type_expr(
                                        ate,
                                        assoc_ty,
                                        &imp.block.generics,
                                        &mut inf_types,
                                        &mut inf_consts,
                                        imp.mod_id,
                                        None,
                                    );
                                }
                            }
                        }
                    }
                }
                let ret_replaced =
                    super::super::ast_util::replace_self_type_expr(ret_te, &imp.block.target);
                if let Some(rt) = self.try_resolve_under(
                    &ret_replaced,
                    imp.mod_id,
                    None,
                    None,
                    &inf_types,
                    &inf_consts,
                ) {
                    return Some(rt);
                }
                if let TypeExprKind::Path { args: targs, .. } = &imp.block.target.kind {
                    let target_tpl = self.sema.generic_types[ugid.0 as usize].clone();
                    let mut filled_any = false;
                    for (ta, gp) in targs.iter().zip(target_tpl.generics.iter()) {
                        if let (
                            GenericArg::Type(TypeExpr {
                                kind: TypeExprKind::Path { segs: ts, args: pa },
                                ..
                            }),
                            GenericParam::Type(__tp),
                        ) = (ta, gp)
                            && let TypeGenericParam {
                                default: Some(def_te),
                                ..
                            } = __tp.as_ref()
                            && ts.len() == 1
                            && pa.is_empty()
                            && !inf_types.contains_key(&ts[0])
                            && !fdecl.params.iter().any(|p| match p {
                                FnParam::Typed { ty: pte, .. } => {
                                    super::super::ast_util::type_expr_mentions_ident(pte, &ts[0])
                                }
                                FnParam::SelfParam { .. } => false,
                            })
                            && let Some(def_ty) = self.try_resolve_under(
                                def_te,
                                target_tpl.mod_id,
                                None,
                                None,
                                &inf_types,
                                &inf_consts,
                            )
                        {
                            inf_types.insert(ts[0].clone(), def_ty);
                            filled_any = true;
                        }
                    }
                    if filled_any
                        && let Some(rt) = self.try_resolve_under(
                            &ret_replaced,
                            imp.mod_id,
                            None,
                            None,
                            &inf_types,
                            &inf_consts,
                        )
                    {
                        return Some(rt);
                    }
                }
            }
            if !args.is_empty()
                && let Some(sgid) = self.sema.resolve_generic_type_path(segs, self.mod_id)
            {
                let stpl = self.sema.generic_types[sgid.0 as usize].clone();
                if let GenericTypeKind::Struct(sd) = &stpl.kind
                    && let StructKind::Tuple(tfields) = &sd.kind
                    && tfields.len() == args.len()
                {
                    let mut inf_types = BTreeMap::new();
                    let mut inf_consts = BTreeMap::new();
                    for (gp, ga) in stpl.generics.iter().zip(ty_args.iter()) {
                        if let (GenericParam::Type(__tp), GenericArg::Type(p_te)) = (gp, ga)
                            && let TypeGenericParam { name, .. } = __tp.as_ref()
                            && !type_expr_has_infer(p_te)
                            && let Ok(cty) = self.sema.resolve_type(p_te, self.mod_id, self.self_ty)
                        {
                            inf_types.insert(name.clone(), cty);
                        }
                    }
                    for (a, tf) in args.iter().zip(tfields.iter()) {
                        if let Some(at) = self.quick_infer_expr_ty(a) {
                            self.sema.unify_type_expr(
                                &tf.ty,
                                at,
                                &stpl.generics,
                                &mut inf_types,
                                &mut inf_consts,
                                stpl.mod_id,
                                None,
                            );
                        }
                    }
                    let mut margs = Vec::with_capacity(stpl.generics.len());
                    let mut ok = true;
                    for gp in &stpl.generics {
                        match gp {
                            GenericParam::Type(__tp) => {
                                let TypeGenericParam { name, default, .. } = __tp.as_ref();
                                if let Some(&ty) = inf_types.get(name) {
                                    margs.push(MonoArg::Type(ty));
                                } else if let Some(dte) = default
                                    && let Some(dty) = self.try_resolve_under(
                                        dte,
                                        stpl.mod_id,
                                        None,
                                        None,
                                        &inf_types,
                                        &inf_consts,
                                    )
                                {
                                    margs.push(MonoArg::Type(dty));
                                } else {
                                    ok = false;
                                    break;
                                }
                            }
                            GenericParam::Const(__cp) => {
                                let ConstGenericParam { name, .. } = __cp.as_ref();
                                if let Some(&(cv, _)) = inf_consts.get(name) {
                                    margs.push(MonoArg::Const(cv));
                                } else {
                                    ok = false;
                                    break;
                                }
                            }
                        }
                    }
                    if ok
                        && let Ok(sty) = self
                            .sema
                            .instantiate_generic_type_mono(sgid, margs, expr.span)
                    {
                        return Some(sty);
                    }
                }
            }
            if segs.len() >= 2
                && matches!(
                    segs.last().map(String::as_str),
                    Some("Owned" | "Borrowed" | "from")
                )
                && args.len() == 1
                && let Some(cow_gid) = self
                    .sema
                    .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                && self.sema.generic_types[cow_gid.0 as usize].name == "Cow"
                && let Some(at) = self.quick_infer_expr_ty(&args[0])
            {
                let cow_b = if self.sema.is_string_ty(at) {
                    Some(TY_STR)
                } else if matches!(segs.last().map(String::as_str), Some("Borrowed" | "from")) {
                    self.sema.types.deref_inner(at)
                } else {
                    None
                };
                if let Some(b_ty) = cow_b
                    && let Ok(ct) = self.sema.instantiate_generic_type_mono(
                        cow_gid,
                        vec![MonoArg::Type(b_ty)],
                        expr.span,
                    )
                {
                    return Some(ct);
                }
            }
            if segs.len() >= 2
                && segs.last().map(String::as_str) == Some("from")
                && args.len() == 1
                && parent_ty_args.is_empty()
                && ty_args.is_empty()
                && let Some(raw_gid) = self
                    .sema
                    .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                && let Some(at) = self.quick_infer_expr_ty(&args[0])
                && let Some(from_tid) = self.sema.core_trait_id("convert", "From")
            {
                let eff_gid = self.unwrap_generic_type_alias(raw_gid);
                self.sema.sync_trait_impl_index();
                if let Some(mut cands) = self
                    .sema
                    .trait_impl_by_generic_target
                    .get(&(eff_gid, String::from("from")))
                    .cloned()
                {
                    cands.sort_by_key(|&idx| {
                        usize::from(!self.sema.trait_impls[idx].block.generics.is_empty())
                    });
                    for ti_idx in cands {
                        let (imp_tid, imp_mod, imp_gens, imp_target, imp_targs) = {
                            let imp = &self.sema.trait_impls[ti_idx];
                            (
                                imp.trait_id,
                                imp.mod_id,
                                imp.block.generics.clone(),
                                imp.block.target.clone(),
                                imp.block
                                    .trait_path
                                    .as_ref()
                                    .map_or_else(Vec::new, |(_, a)| a.clone()),
                            )
                        };
                        if imp_tid != Some(from_tid) {
                            continue;
                        }
                        let Some(GenericArg::Type(src_te)) = imp_targs.first() else {
                            continue;
                        };
                        let mut inf_t = BTreeMap::new();
                        let mut inf_c = BTreeMap::new();
                        self.sema.unify_type_expr(
                            src_te, at, &imp_gens, &mut inf_t, &mut inf_c, imp_mod, None,
                        );
                        if self.try_resolve_under(src_te, imp_mod, None, None, &inf_t, &inf_c)
                            != Some(at)
                        {
                            continue;
                        }
                        if let Some(resolved) =
                            self.try_resolve_under(&imp_target, imp_mod, None, None, &inf_t, &inf_c)
                        {
                            return Some(resolved);
                        }
                    }
                }
            }
            if segs.len() >= 2
                && let Some(et_ty) =
                    self.sema
                        .resolve_type_path(&segs[..segs.len() - 1], self.mod_id, self.self_ty)
                && matches!(self.sema.types.get(et_ty), TypeKind::Enum(_))
            {
                return Some(et_ty);
            }
            if segs.len() >= 2
                && !args.is_empty()
                && let Some((egid, v_idx)) = self
                    .sema
                    .resolve_generic_enum_variant_path(segs, self.mod_id)
                && Some(egid) != self.sema.core_option_gid()
                && Some(egid) != self.sema.core_result_gid()
            {
                let etpl = self.sema.generic_types[egid.0 as usize].clone();
                if let GenericTypeKind::Enum(ed) = &etpl.kind
                    && let Some(v) = ed.variants.get(v_idx)
                    && let StructKind::Tuple(tfields) = &v.kind
                    && tfields.len() == args.len()
                {
                    let mut inf_types = BTreeMap::new();
                    let mut inf_consts = BTreeMap::new();
                    for (gp, ga) in etpl.generics.iter().zip(parent_ty_args.iter()) {
                        if let (GenericParam::Type(__tp), GenericArg::Type(p_te)) = (gp, ga)
                            && let TypeGenericParam { name, .. } = __tp.as_ref()
                            && !type_expr_has_infer(p_te)
                            && let Ok(cty) = self.sema.resolve_type(p_te, self.mod_id, self.self_ty)
                        {
                            inf_types.insert(name.clone(), cty);
                        }
                    }
                    for (a, tf) in args.iter().zip(tfields.iter()) {
                        if let Some(at) = self.quick_infer_expr_ty(a) {
                            self.sema.unify_type_expr(
                                &tf.ty,
                                at,
                                &etpl.generics,
                                &mut inf_types,
                                &mut inf_consts,
                                etpl.mod_id,
                                None,
                            );
                        }
                    }
                    let mut margs = Vec::with_capacity(etpl.generics.len());
                    let mut ok = true;
                    for gp in &etpl.generics {
                        match gp {
                            GenericParam::Type(__tp) => {
                                let TypeGenericParam { name, .. } = __tp.as_ref();
                                if let Some(&t) = inf_types.get(name) {
                                    margs.push(MonoArg::Type(t));
                                } else {
                                    ok = false;
                                    break;
                                }
                            }
                            GenericParam::Const(__cp) => {
                                let ConstGenericParam { name, .. } = __cp.as_ref();
                                if let Some(&(v, _)) = inf_consts.get(name) {
                                    margs.push(MonoArg::Const(v));
                                } else {
                                    ok = false;
                                    break;
                                }
                            }
                        }
                    }
                    if ok
                        && let Ok(inst_ty) = self
                            .sema
                            .instantiate_generic_type_mono(egid, margs, expr.span)
                    {
                        return Some(inst_ty);
                    }
                }
            }
            if segs.len() >= 2
                && segs.last().map(String::as_str) == Some("try_from")
                && args.len() == 1
                && let Some(dst_ty) =
                    self.sema
                        .resolve_type_path(&segs[..segs.len() - 1], self.mod_id, self.self_ty)
                && let Some(res_gid) = self.sema.core_result_gid()
                && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                    res_gid,
                    vec![MonoArg::Type(dst_ty), MonoArg::Type(TY_UNIT)],
                    expr.span,
                )
            {
                return Some(rt);
            }
            if segs.len() >= 2
                && segs.last().map(String::as_str) == Some("from")
                && args.len() == 1
                && let Some(dst_ty) =
                    self.sema
                        .resolve_type_path(&segs[..segs.len() - 1], self.mod_id, self.self_ty)
            {
                return Some(dst_ty);
            }
            if segs.len() >= 2
                && segs[segs.len() - 2] == "String"
                && matches!(
                    segs.last().map(String::as_str),
                    Some("new" | "from" | "with_capacity")
                )
            {
                return self.sema.core_string_ty();
            }
            if segs.last().map(String::as_str) == Some("Ready")
                && args.len() == 1
                && let Some(pgid) = self.sema.core_poll_gid()
                && let Some(aty) = self.quick_infer_expr_ty(&args[0])
                && let Ok(pt) = self.sema.instantiate_generic_type_mono(
                    pgid,
                    vec![MonoArg::Type(aty)],
                    expr.span,
                )
            {
                return Some(pt);
            }
            if matches!(segs.last().map(String::as_str), Some("Ok" | "Err"))
                && args.len() == 1
                && parent_ty_args.len() == 2
                && let Some(rgid) = self.sema.core_result_gid()
            {
                let is_ok = segs.last().map(String::as_str) == Some("Ok");
                let mut resolve_slot = |ga: &GenericArg, from_arg: bool| -> Option<TypeId> {
                    match ga {
                        GenericArg::Type(te) if !type_expr_has_infer(te) => {
                            self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                        }
                        GenericArg::Type(_) if from_arg => self.quick_infer_expr_ty(&args[0]),
                        _ => None,
                    }
                };
                if let (Some(ok_t), Some(err_t)) = (
                    resolve_slot(&parent_ty_args[0], is_ok),
                    resolve_slot(&parent_ty_args[1], !is_ok),
                ) && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                    rgid,
                    vec![MonoArg::Type(ok_t), MonoArg::Type(err_t)],
                    expr.span,
                ) {
                    return Some(rt);
                }
            }
            if segs.last().map(String::as_str) == Some("Some")
                && args.len() == 1
                && let Some(ogid) = self.sema.core_option_gid()
                && let Some(aty) = self.quick_infer_expr_ty(&args[0])
                && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                    ogid,
                    vec![MonoArg::Type(aty)],
                    expr.span,
                )
            {
                return Some(ot);
            }
            if segs.len() >= 2
                && segs.last().map(String::as_str) == Some("new")
                && args.len() == 1
                && let Some(gid) = self
                    .sema
                    .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                && self.sema.generic_types[gid.0 as usize].generics.len() == 1
                && {
                    let ugid = self.unwrap_generic_type_alias(gid);
                    self.sema.sync_generic_impl_index();
                    self.sema
                        .find_generic_impl_for_type_template(gid, "new")
                        .is_none()
                        && self
                            .sema
                            .find_generic_impl_for_type_template(ugid, "new")
                            .is_none()
                }
            {
                let aty = self.quick_infer_expr_ty(&args[0]).or_else(|| {
                    if is_untyped_int_expr(&args[0]) {
                        Some(TY_I32)
                    } else if is_untyped_float_expr(&args[0]) {
                        Some(TY_F64)
                    } else {
                        None
                    }
                })?;
                return self
                    .sema
                    .instantiate_generic_type_mono(gid, vec![MonoArg::Type(aty)], expr.span)
                    .ok();
            }
            if segs.len() == 1
                && segs[0] == "Some"
                && args.len() == 1
                && let Some(ogid) = self.sema.core_option_gid()
            {
                let aty = self.quick_infer_expr_ty(&args[0]).or_else(|| {
                    if is_untyped_int_expr(&args[0]) {
                        Some(TY_I32)
                    } else if is_untyped_float_expr(&args[0]) {
                        Some(TY_F64)
                    } else {
                        None
                    }
                })?;
                return self
                    .sema
                    .instantiate_generic_type_mono(ogid, vec![MonoArg::Type(aty)], expr.span)
                    .ok();
            }
        }
        if let Some(cty) = self.quick_infer_expr_ty(callee) {
            if let TypeKind::FnPtr(fp) = self.sema.types.get(cty) {
                return Some(fp.ret);
            }
            if let Some(ci) = self.sema.closures.get(&cty) {
                return Some(ci.ret);
            }
        }
        None
    }
}
