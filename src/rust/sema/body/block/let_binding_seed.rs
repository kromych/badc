//! Generic call/method return-type seeding for unannotated `let` ident bindings.

use super::*;

impl<'a> BodyChecker<'a> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn infer_let_binding_call_seed(
        &mut self,
        hint: Option<TypeId>,
        name: &str,
        ie: &Expr,
        rem: &[Stmt],
        block: &Block,
        expected: Option<TypeId>,
        partial_ann: Option<&TypeExpr>,
        hint_ty: Option<TypeId>,
        skip_local_hint: bool,
    ) -> Option<TypeId> {
        hint.or_else(|| {
                                    if hint_ty.is_some() || skip_local_hint {
                                        return None;
                                    }
                                    let prev_tgid = self.hint_target_gid;
                                    let prev_inner_tgid = self.hint_inner_target_gid.take();
                                    let prev_seed_types =
                                        core::mem::take(&mut self.hint_target_seed_types);
                                    let prev_idx_ty_l = self.hint_partial_idx_ty;
                                    let prev_crt = self.hint_call_ret_tuple.take();
                                    if let Some(pt) = partial_ann
                                        && let TypeExprKind::Path { args: pa, .. } = &pt.kind
                                        && let Some(GenericArg::Type(idx_te)) = pa.first()
                                        && !type_expr_has_infer(idx_te)
                                        && let Ok(it) = self.sema.resolve_type(
                                            idx_te,
                                            self.mod_id,
                                            self.self_ty,
                                        )
                                    {
                                        self.hint_partial_idx_ty = Some(it);
                                    }
                                    if let ExprKind::Call { callee, .. } = &ie.kind
                                        && let ExprKind::Path { segs, args: __pa } = &callee.kind
                                        && __pa.parent_ty_args().is_empty()
                                        && __pa.ty_args().is_empty()
                                        && let Some(gfid) =
                                            self.sema.resolve_generic_fn_path(segs, self.mod_id)
                                    {
                                        let gfn = &self.sema.generic_fns[gfid.0 as usize];
                                        if let Some(TypeExpr {
                                            kind: TypeExprKind::Tuple(ret_elems),
                                            ..
                                        }) = &gfn.decl.ret
                                            && ret_elems.len() == 2
                                        {
                                            self.hint_call_ret_tuple = Some((
                                                gfn.mod_id,
                                                gfn.decl.generics.clone(),
                                                ret_elems.clone(),
                                            ));
                                        }
                                    }
                                        let mut inner_ie = ie;
                                        let mut peeled_unwrap = false;
                                        loop {
                                            match &inner_ie.kind {
                                                ExprKind::MethodCall(__mc) if let MethodCallExpr {
                                                    receiver, method, ..
                                                } = __mc.as_ref() && matches!(
                                                    method.as_str(),
                                                    "unwrap"
                                                        | "expect"
                                                        | "panic_on_oom"
                                                        | "map_err"
                                                        | "context"
                                                        | "with_context"
                                                        | "read_error"
                                                ) =>
                                                {
                                                    if matches!(
                                                        method.as_str(),
                                                        "unwrap" | "expect" | "panic_on_oom"
                                                    ) {
                                                        peeled_unwrap = true;
                                                    }
                                                    inner_ie = receiver.as_ref();
                                                }
                                                ExprKind::Try(inner) => {
                                                    peeled_unwrap = true;
                                                    inner_ie = inner.as_ref();
                                                }
                                                ExprKind::Unary {
                                                    op: UnaryOp::Deref,
                                                    expr: inner,
                                                } => {
                                                    inner_ie = inner.as_ref();
                                                }
                                                ExprKind::Block { block: b, .. }
                                                    if b.stmts.is_empty()
                                                        && let Some(t) = b.tail.as_deref() =>
                                                {
                                                    inner_ie = t;
                                                }
                                                _ => break,
                                            }
                                        }
                                        self.hint_target_gid = partial_ann
                                            .and_then(|pt| match &pt.kind {
                                                TypeExprKind::Path { segs, .. } => self
                                                    .sema
                                                    .resolve_generic_type_path(segs, self.mod_id)
                                                    .map(|g| self.unwrap_generic_type_alias(g)),
                                                _ => None,
                                            })
                                            .or_else(|| match &inner_ie.kind {
                                            ExprKind::MethodCall(__mc) if let MethodCallExpr {
                                                method,
                                                args: margs,
                                                ..
                                            } = __mc.as_ref() && method == "unwrap_or_else"
                                                && margs.len() == 1
                                                && let ExprKind::Closure { body: cbody, .. } =
                                                    &margs[0].kind
                                                && let ExprKind::Call { callee: ccal, .. } =
                                                    &match &cbody.kind {
                                                        ExprKind::Block { block: cb, .. }
                                                            if cb.stmts.is_empty()
                                                                && let Some(t) = cb.tail.as_deref() =>
                                                        {
                                                            t
                                                        }
                                                        _ => cbody.as_ref(),
                                                    }
                                                    .kind
                                                && let ExprKind::Path {
                                                    segs: csegs,
                                                    args: cpa,
                                                } = &ccal.kind
                                                && csegs.len() >= 2
                                                && cpa.parent_ty_args().is_empty() =>
                                            {
                                                self.sema
                                                    .resolve_generic_type_path(
                                                        &csegs[..csegs.len() - 1],
                                                        self.mod_id,
                                                    )
                                                    .map(|g| self.unwrap_generic_type_alias(g))
                                            }
                                            ExprKind::MethodCall(__mc) if let MethodCallExpr {
                                                method,
                                                ty_args,
                                                ..
                                            } = __mc.as_ref() && !matches!(method.as_str(), "collect" | "try_collect")
                                                && ty_args.len() == 1
                                                && let GenericArg::Type(
                                                    ta_te @ TypeExpr {
                                                        kind: TypeExprKind::Path { segs, .. },
                                                        ..
                                                    },
                                                ) = &ty_args[0]
                                                && type_expr_has_infer(ta_te) =>
                                            {
                                                self.sema
                                                    .resolve_generic_type_path(segs, self.mod_id)
                                                    .map(|g| self.unwrap_generic_type_alias(g))
                                            }
                                            ExprKind::MethodCall(__mc) if let MethodCallExpr {
                                                method,
                                                ty_args,
                                                ..
                                            } = __mc.as_ref() && matches!(method.as_str(), "collect" | "try_collect")
                                                && ty_args.len() == 1
                                                && let GenericArg::Type(TypeExpr {
                                                    kind: TypeExprKind::Path { segs, args },
                                                    ..
                                                }) = &ty_args[0] =>
                                            {
                                                let gid = self
                                                    .sema
                                                    .resolve_generic_type_path(segs, self.mod_id)
                                                    .map(|g| self.unwrap_generic_type_alias(g))?;
                                                if method == "try_collect" {
                                                    Some(gid)
                                                } else if peeled_unwrap
                                                    && (Some(gid) == self.sema.core_result_gid()
                                                        || Some(gid) == self.sema.core_option_gid())
                                                    && let Some(GenericArg::Type(TypeExpr {
                                                        kind: TypeExprKind::Path { segs: isegs, .. },
                                                        ..
                                                    })) = args.first()
                                                {
                                                    self.sema
                                                        .resolve_generic_type_path(isegs, self.mod_id)
                                                        .map(|g| self.unwrap_generic_type_alias(g))
                                                } else if !peeled_unwrap {
                                                    Some(gid)
                                                } else {
                                                    None
                                                }
                                            }
                                            ExprKind::MethodCall(__mc) if let MethodCallExpr {
                                                method,
                                                ..
                                            } = __mc.as_ref() && method == "choose_multiple" => {
                                                self.sema.core_vec_gid()
                                            }
                                            ExprKind::MethodCall(__mc4) if let MethodCallExpr {
                                                receiver,
                                                method,
                                                ..
                                            } = __mc4.as_ref() && method == "then" => {
                                                let _ = receiver;
                                                self.sema.core_option_gid()
                                            }
                                            ExprKind::MethodCall(__mc5) if let MethodCallExpr {
                                                receiver,
                                                method,
                                                ..
                                            } = __mc5.as_ref() && matches!(
                                                method.as_str(),
                                                "map" | "and_then" | "or_else" | "filter"
                                            ) && {
                                                let mut root = receiver.as_ref();
                                                while let ExprKind::MethodCall(__mc) = &root.kind && let MethodCallExpr {
                                                    receiver: r2,
                                                    method: m2,
                                                    ..
                                                } = __mc.as_ref()
                                                {
                                                    if matches!(
                                                        m2.as_str(),
                                                        "map"
                                                            | "and_then"
                                                            | "or_else"
                                                            | "filter"
                                                            | "as_ref"
                                                            | "as_mut"
                                                            | "copied"
                                                            | "cloned"
                                                    ) {
                                                        root = r2.as_ref();
                                                    } else {
                                                        break;
                                                    }
                                                }
                                                self.quick_infer_expr_ty(root)
                                                    .and_then(|rt| self.sema.mono_type_origin.get(&rt))
                                                    .is_some_and(|(og, _)| {
                                                        Some(*og) == self.sema.core_option_gid()
                                                    })
                                            } =>
                                            {
                                                self.sema.core_option_gid()
                                            }
                                            ExprKind::Call { callee, .. } => match &callee.kind {
                                                ExprKind::QualifiedPath(__qe) if let QualifiedPathExpr {
                                                    self_ty: qself,
                                                    trait_path: None,
                                                    ..
                                                } = __qe.as_ref() && type_expr_has_infer(qself)
                                                    && let TypeExprKind::Path { segs, .. } = &qself.kind =>
                                                {
                                                    self.sema
                                                        .resolve_generic_type_path(segs, self.mod_id)
                                                        .map(|g| self.unwrap_generic_type_alias(g))
                                                }
                                                ExprKind::Path { segs, args: __pa } if segs.len() >= 2
                                                    && (__pa.parent_ty_args().is_empty()
                                                        || __pa.parent_ty_args().iter().any(|ga| {
                                                            matches!(ga, GenericArg::Type(t) if type_expr_has_infer(t))
                                                        })) =>
                                                {
                                                    let peeled_unwrap = !core::ptr::eq(inner_ie, ie);
                                                    self.sema
                                                        .resolve_generic_type_path(
                                                            &segs[..segs.len() - 1],
                                                            self.mod_id,
                                                        )
                                                        .and_then(|raw_g| {
                                                            let gid = self
                                                                .unwrap_generic_type_alias(raw_g);
                                                            let pref_gid = if self
                                                                .sema
                                                                .generic_types[raw_g.0 as usize]
                                                                .generics
                                                                .len()
                                                                < self
                                                                    .sema
                                                                    .generic_types[gid.0 as usize]
                                                                    .generics
                                                                    .len()
                                                            {
                                                                raw_g
                                                            } else {
                                                                gid
                                                            };
                                                            let fn_name = segs.last().unwrap();
                                                            let ret_info: Option<(TypeExpr, usize)> = self
                                                                .sema
                                                                .find_generic_impl_for_type_template(gid, fn_name)
                                                                .and_then(|(_, imp, fdecl, _)| {
                                                                    Some((fdecl.ret?, imp.mod_id))
                                                                })
                                                                .or_else(|| {
                                                                    self.sema.sync_trait_impl_index();
                                                                    let cands = self
                                                                        .sema
                                                                        .trait_impl_by_generic_target
                                                                        .get(&(gid, fn_name.clone()))?;
                                                                    if cands.len() == 1 {
                                                                        let imp = &self.sema.trait_impls[cands[0]];
                                                                        let (fdecl, _, fn_mod, _) = self
                                                                            .sema
                                                                            .lookup_trait_impl_or_default_method(
                                                                                imp, fn_name,
                                                                            )?;
                                                                        Some((fdecl.ret?, fn_mod))
                                                                    } else {
                                                                        None
                                                                    }
                                                                });
                                                            if let Some((mut ret_te, rmod)) = ret_info {
                                                                if peeled_unwrap
                                                                    && let TypeExprKind::Path {
                                                                        segs: rsegs,
                                                                        args: rargs,
                                                                    } = &ret_te.kind
                                                                    && matches!(
                                                                        rsegs.last().map(String::as_str),
                                                                        Some("Result" | "Option")
                                                                    )
                                                                    && let Some(GenericArg::Type(ok_te)) =
                                                                        rargs.first()
                                                                {
                                                                    ret_te = ok_te.clone();
                                                                }
                                                                if let TypeExprKind::Path {
                                                                    segs: rsegs,
                                                                    ..
                                                                } = &ret_te.kind
                                                                {
                                                                    if rsegs.as_slice() == ["Self"] {
                                                                        return Some(pref_gid);
                                                                    }
                                                                    return self
                                                                        .sema
                                                                        .resolve_generic_type_path(rsegs, rmod)
                                                                        .map(|rg| {
                                                                            let u = self.unwrap_generic_type_alias(rg);
                                                                            if u == gid {
                                                                                pref_gid
                                                                            } else {
                                                                                self.hint_inner_target_gid = Some(gid);
                                                                                u
                                                                            }
                                                                        });
                                                                }
                                                                return None;
                                                            }
                                                            Some(pref_gid)
                                                        })
                                                }
                                                ExprKind::Path { segs, args: __pa }
                                                    if __pa.ty_args().is_empty()
                                                        || __pa.ty_args().iter().any(|ga| {
                                                            matches!(ga, GenericArg::Type(t) if type_expr_has_infer(t))
                                                        }) =>
                                                {
                                                    self.sema
                                                        .resolve_generic_type_path(
                                                            segs,
                                                            self.mod_id,
                                                        )
                                                        .or_else(|| {
                                                            self.sema
                                                                .resolve_generic_enum_variant_path(
                                                                    segs,
                                                                    self.mod_id,
                                                                )
                                                                .map(|(g, _)| g)
                                                        })
                                                        .or_else(|| {
                                                            let peeled_unwrap =
                                                                !core::ptr::eq(inner_ie, ie);
                                                            let gfid = self
                                                                .sema
                                                                .resolve_generic_fn_path(
                                                                    segs,
                                                                    self.mod_id,
                                                                )?;
                                                            let tpl = &self.sema.generic_fns
                                                                [gfid.0 as usize];
                                                            let ret_te = tpl.decl.ret.clone()?;
                                                            let (rmod, mut exp_rt) = self
                                                                .expand_type_alias_for_unify(
                                                                    tpl.mod_id,
                                                                    ret_te,
                                                                );
                                                            if peeled_unwrap
                                                                && let TypeExprKind::Path {
                                                                    segs: rsegs,
                                                                    args: rargs,
                                                                } = &exp_rt.kind
                                                                && matches!(
                                                                    rsegs
                                                                        .last()
                                                                        .map(String::as_str),
                                                                    Some("Result" | "Option")
                                                                )
                                                                && let Some(GenericArg::Type(
                                                                    ok_te,
                                                                )) = rargs.first()
                                                            {
                                                                exp_rt = ok_te.clone();
                                                            }
                                                            if let TypeExprKind::Path {
                                                                segs: rsegs,
                                                                ..
                                                            } = &exp_rt.kind
                                                            {
                                                                self.sema
                                                                    .resolve_generic_type_path(
                                                                        rsegs, rmod,
                                                                    )
                                                            } else {
                                                                None
                                                            }
                                                        })
                                                        .map(|g| self.unwrap_generic_type_alias(g))
                                                }
                                                _ => None,
                                            },
                                            ExprKind::Block { block: vb, .. }
                                                if vb.tail.as_deref().is_some_and(|vt| {
                                                    is_var_path(vt, "__v")
                                                        || is_var_path(vt, "__vec_lit")
                                                        || is_var_path(vt, "__vec_buf")
                                                }) =>
                                            {
                                                self.sema.core_vec_gid()
                                            }
                                            ExprKind::StructLit(__sl)
                                                if let StructLitExpr { path, ty_args, .. } = __sl.as_ref() && (ty_args.is_empty()
                                                    || ty_args.iter().any(|ga| {
                                                        matches!(ga, GenericArg::Type(t) if type_expr_has_infer(t))
                                                    })) =>
                                            {
                                                self.sema
                                                    .resolve_generic_type_path(path, self.mod_id)
                                                    .map(|g| self.unwrap_generic_type_alias(g))
                                            }
                                            ExprKind::Match { arms, .. } => {
                                                let mut common_gid: Option<GenericTypeId> = None;
                                                let mut all_matched = !arms.is_empty();
                                                for arm in arms {
                                                    let mut tail = &arm.body;
                                                    while let ExprKind::Block { block, .. } = &tail.kind {
                                                        if let Some(t) = block.tail.as_deref() {
                                                            tail = t;
                                                        } else {
                                                            break;
                                                        }
                                                    }
                                                    let arm_gid = match &tail.kind {
                                                        ExprKind::Path { segs, .. } => self
                                                            .sema
                                                            .resolve_generic_enum_variant_path(segs, self.mod_id)
                                                            .map(|(g, _)| g),
                                                        ExprKind::Call { callee, .. } => match &callee.kind {
                                                            ExprKind::Path { segs, .. } => self
                                                                .sema
                                                                .resolve_generic_enum_variant_path(segs, self.mod_id)
                                                                .map(|(g, _)| g),
                                                            _ => None,
                                                        },
                                                        _ => None,
                                                    };
                                                    if let Some(g) = arm_gid {
                                                        if common_gid.is_none_or(|cg| cg == g) {
                                                            common_gid = Some(g);
                                                        } else {
                                                            all_matched = false;
                                                            break;
                                                        }
                                                    } else if !matches!(
                                                        tail.kind,
                                                        ExprKind::Return { .. }
                                                            | ExprKind::Break { .. }
                                                            | ExprKind::Continue { .. }
                                                    ) {
                                                        all_matched = false;
                                                        break;
                                                    }
                                                }
                                                if all_matched && common_gid.is_some() {
                                                    common_gid
                                                } else {
                                                    let rname = arms.iter().find_map(|arm| {
                                                        let mut tail = &arm.body;
                                                        while let ExprKind::Block { block: b, .. } =
                                                            &tail.kind
                                                        {
                                                            if let Some(t) = b.tail.as_deref() {
                                                                tail = t;
                                                            } else {
                                                                break;
                                                            }
                                                        }
                                                        if let ExprKind::Range {
                                                            start,
                                                            end,
                                                            inclusive,
                                                        } = &tail.kind
                                                        {
                                                            match (
                                                                start.is_some(),
                                                                end.is_some(),
                                                                *inclusive,
                                                            ) {
                                                                (true, true, true) => {
                                                                    Some("RangeInclusive")
                                                                }
                                                                (true, true, false) => {
                                                                    Some("Range")
                                                                }
                                                                (true, false, false) => {
                                                                    Some("RangeFrom")
                                                                }
                                                                (false, true, true) => {
                                                                    Some("RangeToInclusive")
                                                                }
                                                                (false, true, false) => {
                                                                    Some("RangeTo")
                                                                }
                                                                _ => None,
                                                            }
                                                        } else {
                                                            None
                                                        }
                                                    });
                                                    rname.and_then(|rn| {
                                                        let cm = self.sema.core_mod_id?;
                                                        let &ops_mod = self.sema.modules[cm]
                                                            .submodules
                                                            .get("ops")?;
                                                        self.sema.modules[ops_mod]
                                                            .generic_types
                                                            .get(rn)
                                                            .copied()
                                                    })
                                                }
                                            }
                                            ExprKind::If { .. } | ExprKind::IfLet(_) => {
                                                let then_blk = match &inner_ie.kind {
                                                    ExprKind::If { then_blk, .. } => {
                                                        then_blk.as_ref()
                                                    }
                                                    ExprKind::IfLet(il) => &il.then_blk,
                                                    _ => unreachable!(),
                                                };
                                                let mut tail = then_blk.tail.as_deref();
                                                while let Some(Expr {
                                                    kind: ExprKind::Block { block: b, .. },
                                                    ..
                                                }) = tail
                                                {
                                                    tail = b.tail.as_deref();
                                                }
                                                tail.and_then(|t| match &t.kind {
                                                    ExprKind::Path { segs, .. } => self
                                                        .sema
                                                        .resolve_generic_enum_variant_path(
                                                            segs,
                                                            self.mod_id,
                                                        )
                                                        .map(|(g, _)| g),
                                                    ExprKind::Call { callee, .. } => {
                                                        match &callee.kind {
                                                            ExprKind::Path { segs, .. } => self
                                                                .sema
                                                                .resolve_generic_enum_variant_path(
                                                                    segs,
                                                                    self.mod_id,
                                                                )
                                                                .map(|(g, _)| g),
                                                            _ => None,
                                                        }
                                                    }
                                                    _ => None,
                                                })
                                            }
                                            ExprKind::MethodCall(__mc7) => { let MethodCallExpr {
                                                receiver,
                                                method,
                                                ..
                                            } = __mc7.as_ref();
                                                let mut chain: Vec<(&Expr, &str)> = vec![(receiver.as_ref(), method.as_str())];
                                                let mut cur_r = receiver.as_ref();
                                                while let ExprKind::MethodCall(__mc) = &cur_r.kind && let MethodCallExpr {
                                                    receiver: r2,
                                                    method: m2,
                                                    ..
                                                } = __mc.as_ref()
                                                {
                                                    chain.push((r2.as_ref(), m2.as_str()));
                                                    cur_r = r2.as_ref();
                                                }
                                                let mut found_gid: Option<GenericTypeId> = None;
                                                for (idx_c, &(r_expr, m_name)) in chain.iter().enumerate() {
                                                    if let Some(rty_raw) = self.quick_infer_expr_ty(r_expr) {
                                                        let mut rty = self.sema.types.deref_inner(rty_raw).unwrap_or(rty_raw);
                                                        let mut found_gim = self
                                                            .sema
                                                            .find_generic_impl_method(rty, m_name)
                                                            .or_else(|| {
                                                                (!self
                                                                    .sema
                                                                    .inherent_methods
                                                                    .contains_key(&(
                                                                        rty,
                                                                        m_name.to_string(),
                                                                    )))
                                                                .then(|| {
                                                                    self.sema
                                                                        .find_trait_impl_method(
                                                                            rty, m_name, None,
                                                                        )
                                                                })
                                                                .flatten()
                                                            });
                                                        if found_gim.is_none()
                                                            && let Some(deref_tid) = self.sema.core_trait_id("ops", "Deref")
                                                        {
                                                            let mut cur_d = rty;
                                                            for _ in 0..4 {
                                                                let Some(dt) = self.sema.resolve_assoc_type(cur_d, Some(deref_tid), "Target") else {
                                                                    break;
                                                                };
                                                                let dt_inner = self.sema.types.deref_inner(dt).unwrap_or(dt);
                                                                if dt_inner == cur_d {
                                                                    break;
                                                                }
                                                                cur_d = dt_inner;
                                                                if let Some(gim) = self
                                                                    .sema
                                                                    .find_generic_impl_method(cur_d, m_name)
                                                                    .or_else(|| {
                                                                        (!self
                                                                            .sema
                                                                            .inherent_methods
                                                                            .contains_key(&(
                                                                                cur_d,
                                                                                m_name.to_string(),
                                                                            )))
                                                                        .then(|| {
                                                                            self.sema
                                                                                .find_trait_impl_method(
                                                                                    cur_d, m_name,
                                                                                    None,
                                                                                )
                                                                        })
                                                                        .flatten()
                                                                    })
                                                                {
                                                                    rty = cur_d;
                                                                    found_gim = Some(gim);
                                                                    break;
                                                                }
                                                            }
                                                        }
                                                        if let Some((_, _, fdecl, _, imp_mod, _)) = found_gim
                                                            && let Some(ret_te) = fdecl.ret.as_ref()
                                                            && let TypeExprKind::Path { segs, .. } = &ret_te.kind
                                                        {
                                                            let base_gid = if segs.as_slice() == ["Self"] {
                                                                self.sema.mono_type_origin.get(&rty).map(|(g, _)| *g)
                                                            } else {
                                                                let raw_g = self
                                                                    .sema
                                                                    .resolve_generic_type_path(segs, imp_mod)
                                                                    .map(|g| self.unwrap_generic_type_alias(g));
                                                                if peeled_unwrap
                                                                    && raw_g.is_some_and(|g| {
                                                                        Some(g) == self.sema.core_result_gid()
                                                                            || Some(g) == self.sema.core_option_gid()
                                                                    })
                                                                {
                                                                    let (_, exp_ret) = self
                                                                        .expand_type_alias_for_unify(
                                                                            imp_mod,
                                                                            ret_te.clone(),
                                                                        );
                                                                    if let TypeExprKind::Path {
                                                                        args: rargs,
                                                                        ..
                                                                    } = &exp_ret.kind
                                                                        && let Some(GenericArg::Type(
                                                                            TypeExpr {
                                                                                kind:
                                                                                    TypeExprKind::Path {
                                                                                        segs: ok_segs,
                                                                                        ..
                                                                                    },
                                                                                ..
                                                                            },
                                                                        )) = rargs.first()
                                                                    {
                                                                        self.sema
                                                                            .resolve_generic_type_path(
                                                                                ok_segs, imp_mod,
                                                                            )
                                                                            .map(|g| {
                                                                                self.unwrap_generic_type_alias(g)
                                                                            })
                                                                    } else {
                                                                        None
                                                                    }
                                                                } else {
                                                                    raw_g
                                                                }
                                                            };
                                                            if let Some(mut g) = base_gid {
                                                                // Verify outer chained calls return `Self` or same generic type `g` (e.g. `NonNull::cast<U>() -> NonNull<U>`).
                                                                let mut chain_ok = true;
                                                                for &(_, outer_m) in chain[..idx_c].iter().rev() {
                                                                    if let Some((_, oimp, ofdecl, _)) =
                                                                        self.sema.find_generic_impl_for_type_template(g, outer_m)
                                                                        && let Some(oret) = ofdecl.ret.as_ref()
                                                                        && let TypeExprKind::Path { segs: osegs, .. } = &oret.kind
                                                                        && (osegs.as_slice() == ["Self"]
                                                                            || self
                                                                                .sema
                                                                                .resolve_generic_type_path(osegs, oimp.mod_id)
                                                                                .map(|og| self.unwrap_generic_type_alias(og))
                                                                                == Some(g))
                                                                    {
                                                                        continue;
                                                                    }
                                                                    chain_ok = false;
                                                                    break;
                                                                }
                                                                if chain_ok {
                                                                    let _ = &mut g;
                                                                    found_gid = Some(g);
                                                                }
                                                            }
                                                        }
                                                        break;
                                                    }
                                                }
                                                found_gid
                                            }
                                            _ => None,
                                        })
                                        .or_else(|| {
                                                fn find_range_name(e: &Expr) -> Option<&'static str> {
                                                    match &e.kind {
                                                        ExprKind::Range {
                                                            start,
                                                            end,
                                                            inclusive,
                                                        } => match (start.is_some(), end.is_some(), *inclusive) {
                                                            (true, true, true) => Some("RangeInclusive"),
                                                            (true, true, false) => Some("Range"),
                                                            (true, false, false) => Some("RangeFrom"),
                                                            (false, true, true) => Some("RangeToInclusive"),
                                                            (false, true, false) => Some("RangeTo"),
                                                            _ => None,
                                                        },
                                                        ExprKind::Block { block, .. } => {
                                                            block.tail.as_deref().and_then(find_range_name)
                                                        }
                                                        ExprKind::If {
                                                            then_blk,
                                                            else_expr,
                                                            ..
                                                        } => then_blk
                                                            .tail
                                                            .as_deref()
                                                            .and_then(find_range_name)
                                                            .or_else(|| {
                                                                else_expr
                                                                    .as_deref()
                                                                    .and_then(find_range_name)
                                                            }),
                                                        _ => None,
                                                    }
                                                }
                                                find_range_name(inner_ie)
                                                    .and_then(|rname| {
                                                        let cm = self.sema.core_mod_id?;
                                                        let &ops_mod = self.sema.modules[cm]
                                                            .submodules
                                                            .get("ops")?;
                                                        self.sema.modules[ops_mod]
                                                            .generic_types
                                                            .get(rname)
                                                            .copied()
                                                    })
                                                    .or_else(|| {
                                                        fn is_option_init(e: &Expr) -> bool {
                                                            match &e.kind {
                                                                ExprKind::Path { segs, args: __pa } if __pa.parent_ty_args().is_empty()
                                                                    && __pa.ty_args().is_empty()
                                                                    && segs.last().map(String::as_str)
                                                                        == Some("None") =>
                                                                {
                                                                    true
                                                                }
                                                                ExprKind::Call { callee, args }
                                                                    if args.len() == 1
                                                                        && matches!(
                                                                            &callee.kind,
                                                                            ExprKind::Path { segs, args: __pa } if __pa.parent_ty_args()
                                                                                .is_empty()
                                                                                && __pa.ty_args()
                                                                                    .is_empty()
                                                                                && segs
                                                                                    .last()
                                                                                    .map(
                                                                                        String::as_str
                                                                                    )
                                                                                    == Some("Some")
                                                                        ) =>
                                                                {
                                                                    true
                                                                }
                                                                ExprKind::Block { block, .. } => {
                                                                    block
                                                                        .tail
                                                                        .as_deref()
                                                                        .is_some_and(is_option_init)
                                                                }
                                                                ExprKind::If {
                                                                    then_blk,
                                                                    else_expr,
                                                                    ..
                                                                } => {
                                                                    then_blk
                                                                        .tail
                                                                        .as_deref()
                                                                        .is_some_and(is_option_init)
                                                                        || else_expr
                                                                            .as_deref()
                                                                            .is_some_and(
                                                                                is_option_init,
                                                                            )
                                                                }
                                                                ExprKind::IfLet(__il) => { let IfLetExpr {
                                                                    then_blk,
                                                                    else_expr,
                                                                    ..
                                                                } = __il.as_ref(); then_blk
                                                                        .tail
                                                                        .as_deref()
                                                                        .is_some_and(is_option_init)
                                                                        || else_expr
                                                                            .as_deref()
                                                                            .is_some_and(
                                                                                is_option_init,
                                                                            ) }
                                                                ExprKind::Match { arms, .. } => {
                                                                    arms.iter().any(|a| {
                                                                        is_option_init(&a.body)
                                                                    })
                                                                }
                                                                _ => false,
                                                            }
                                                        }
                                                        is_option_init(inner_ie)
                                                            .then(|| self.sema.core_option_gid())
                                                            .flatten()
                                                    })
                                                    .or_else(|| {
                                                        if let ExprKind::Block { block, .. } =
                                                            &inner_ie.kind
                                                            && block.tail.as_deref().is_some_and(
                                                                |t| {
                                                                    is_var_path(t, "__vec_lit")
                                                                        || is_var_path(
                                                                            t,
                                                                            "__vec_buf",
                                                                        )
                                                                        || is_var_path(t, "__v")
                                                                },
                                                            )
                                                        {
                                                            self.sema.core_vec_gid()
                                                        } else {
                                                            None
                                                        }
                                                    })
                                                    .or_else(|| self.extract_unannotated_ctor_gid(ie))
                                        });
                                        let prev_pref_slice = self.hint_prefer_slice;
                                        let prev_pref_int = self.hint_prefer_int;
                                        if matches!(
                                            ie.kind,
                                            ExprKind::Array(_) | ExprKind::ArrayRepeat { .. }
                                        ) || matches!(
                                            &ie.kind,
                                            ExprKind::Unary {
                                                op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                                expr: u_inner,
                                            } if matches!(
                                                &u_inner.kind,
                                                ExprKind::Index { base, index }
                                                    if matches!(index.kind, ExprKind::Range { .. })
                                                        && matches!(
                                                            base.kind,
                                                            ExprKind::Array(_)
                                                                | ExprKind::ArrayRepeat { .. }
                                                        )
                                            )
                                        ) {
                                            self.hint_prefer_slice = true;
                                        }
                                        fn expr_has_untyped_int_branch(e: &Expr) -> bool {
                                            match &e.kind {
                                                ExprKind::Block { block, .. } => block
                                                    .tail
                                                    .as_deref()
                                                    .is_some_and(expr_has_untyped_int_branch),
                                                ExprKind::If {
                                                    then_blk,
                                                    else_expr,
                                                    ..
                                                } => {
                                                    then_blk
                                                        .tail
                                                        .as_deref()
                                                        .is_some_and(expr_has_untyped_int_branch)
                                                        || else_expr.as_deref().is_some_and(
                                                            expr_has_untyped_int_branch,
                                                        )
                                                }
                                                ExprKind::IfLet(__il) => { let IfLetExpr {
                                                    then_blk,
                                                    else_expr,
                                                    ..
                                                } = __il.as_ref(); then_blk
                                                        .tail
                                                        .as_deref()
                                                        .is_some_and(expr_has_untyped_int_branch)
                                                        || else_expr.as_deref().is_some_and(
                                                            expr_has_untyped_int_branch,
                                                        ) }
                                                ExprKind::Match { arms, .. } => arms
                                                    .iter()
                                                    .any(|a| expr_has_untyped_int_branch(&a.body)),
                                                _ => is_untyped_int_expr(e),
                                            }
                                        }
                                        let has_untyped_int_br = expr_has_untyped_int_branch(ie);
                                        if has_untyped_int_br {
                                            self.hint_prefer_int = true;
                                        }
                                        let prev_ctor_chain = core::mem::take(&mut self.hint_ctor_chain);
                                        if let Some(outer_gid) = self.hint_target_gid {
                                            let mut chain = vec![self.unwrap_generic_type_alias(outer_gid)];
                                            let mut cur_e = inner_ie;
                                            while let ExprKind::Call { args: cargs, .. } = &cur_e.kind {
                                                let Some(next_arg) = cargs.iter().find(|a| {
                                                    matches!(a.kind, ExprKind::Call { .. })
                                                        && expr_needs_inference_hint(a)
                                                }) else {
                                                    break;
                                                };
                                                let Some(ngid) = self.extract_unannotated_ctor_gid(next_arg) else {
                                                    break;
                                                };
                                                let eff_ngid = self.unwrap_generic_type_alias(ngid);
                                                if Some(eff_ngid) == self.sema.core_vec_gid() {
                                                    break;
                                                }
                                                chain.push(eff_ngid);
                                                cur_e = next_arg;
                                            }
                                            if chain.len() >= 2 {
                                                self.hint_ctor_chain = chain;
                                            }
                                        }
                                        let prev_try_err_hint = self.try_err_hint;
                                        let prev_try_ok_hint_let = self.try_ok_hint;
                                        if self.try_ok_hint.is_none()
                                            && let ExprKind::Call { callee, args } = &ie.kind
                                            && args.len() == 1
                                            && let ExprKind::Path { segs, args: __pa } = &callee.kind
                                            && __pa.parent_ty_args().is_empty()
                                            && __pa.ty_args().is_empty()
                                            && segs.last().map(String::as_str) == Some("Ok")
                                            && !is_untyped_int_expr(&args[0])
                                            && !infer_scan::is_some_untyped_num(&args[0])
                                            && let Some(ok_t) = self.quick_infer_expr_ty(&args[0])
                                            && !self.sema.types.is_unsized(ok_t)
                                        {
                                            self.try_ok_hint = Some(ok_t);
                                        }
                                        if self.try_err_hint.is_none()
                                            && self.hint_target_gid.is_some()
                                            && self.hint_target_gid == self.sema.core_result_gid()
                                            && let ExprKind::Call { callee, .. } = &ie.kind
                                            && let ExprKind::Path { args: __pa, .. } =
                                                &callee.kind
                                            && __pa.parent_ty_args().len() == 2
                                            && let (GenericArg::Type(t0), GenericArg::Type(t1)) =
                                                (&__pa.parent_ty_args()[0], &__pa.parent_ty_args()[1])
                                            && type_expr_has_infer(t0)
                                            && !type_expr_has_infer(t1)
                                            && let Ok(err_ty) = self.sema.resolve_type(
                                                t1,
                                                self.mod_id,
                                                self.self_ty,
                                            )
                                        {
                                            self.try_err_hint = Some(err_ty);
                                        }
                                        if self.try_err_hint.is_none() {
                                            fn extract_branch_err_arg(e: &Expr) -> Option<&Expr> {
                                                let mut cur = e;
                                                while let ExprKind::Block { block: b, .. } =
                                                    &cur.kind
                                                {
                                                    cur = b.tail.as_deref()?;
                                                }
                                                match &cur.kind {
                                                    ExprKind::Call { callee, args }
                                                        if args.len() == 1
                                                            && matches!(
                                                                &callee.kind,
                                                                ExprKind::Path { segs, args: __pa } if __pa.parent_ty_args().is_empty()
                                                                    && __pa.ty_args().is_empty()
                                                                    && segs
                                                                        .last()
                                                                        .map(String::as_str)
                                                                        == Some("Some")
                                                            ) =>
                                                    {
                                                        extract_branch_err_arg(&args[0])
                                                    }
                                                    ExprKind::Call { callee, args }
                                                        if args.len() == 1
                                                            && matches!(
                                                                &callee.kind,
                                                                ExprKind::Path { segs, args: __pa } if __pa.parent_ty_args().is_empty()
                                                                    && __pa.ty_args().is_empty()
                                                                    && segs
                                                                        .last()
                                                                        .map(String::as_str)
                                                                        == Some("Err")
                                                            ) =>
                                                    {
                                                        Some(&args[0])
                                                    }
                                                    ExprKind::If {
                                                        then_blk,
                                                        else_expr,
                                                        ..
                                                    } => then_blk
                                                        .tail
                                                        .as_deref()
                                                        .and_then(extract_branch_err_arg)
                                                        .or_else(|| {
                                                            else_expr
                                                                .as_deref()
                                                                .and_then(extract_branch_err_arg)
                                                        }),
                                                    ExprKind::IfLet(__il) => { let IfLetExpr {
                                                        then_blk,
                                                        else_expr,
                                                        ..
                                                    } = __il.as_ref(); then_blk
                                                        .tail
                                                        .as_deref()
                                                        .and_then(extract_branch_err_arg)
                                                        .or_else(|| {
                                                            else_expr
                                                                .as_deref()
                                                                .and_then(extract_branch_err_arg)
                                                        }) },
                                                    ExprKind::Match { arms, .. } => arms
                                                        .iter()
                                                        .find_map(|a| {
                                                            extract_branch_err_arg(&a.body)
                                                        }),
                                                    _ => None,
                                                }
                                            }
                                            if let Some(err_arg) = extract_branch_err_arg(ie)
                                                && let Some(et) = self.quick_infer_expr_ty(err_arg)
                                                && !self.sema.types.is_unsized(et)
                                            {
                                                self.try_err_hint = Some(et);
                                            }
                                        }
                                        let prev_tuple_slots = core::mem::take(&mut self.hint_partial_tuple_slots);
                                        if let ExprKind::MethodCall(__mc) = &ie.kind && let MethodCallExpr {
                                            receiver: col_recv,
                                            method: col_m,
                                            args: col_args,
                                            ..
                                        } = __mc.as_ref()
                                            && col_m == "collect"
                                            && col_args.is_empty()
                                            && let ExprKind::MethodCall(__mc) = &col_recv.kind && let MethodCallExpr {
                                                receiver: map_recv,
                                                method: map_m,
                                                args: map_args,
                                                ..
                                            } = __mc.as_ref()
                                            && map_m == "map"
                                            && map_args.len() == 1
                                            && let ExprKind::Closure {
                                                params: cparams,
                                                body: cbody,
                                                ..
                                            } = &map_args[0].kind
                                            && cparams.len() == 1
                                            && let Some(in_elem) =
                                                self.infer_for_iter_elem_ty(map_recv, false)
                                        {
                                            let mut ctail = cbody.as_ref();
                                            while let ExprKind::Block { block: cb, .. } = &ctail.kind {
                                                if let Some(t) = cb.tail.as_deref() {
                                                    ctail = t;
                                                } else {
                                                    break;
                                                }
                                            }
                                            if let ExprKind::Tuple(tes) = &ctail.kind
                                                && tes.len() >= 2
                                            {
                                                let cmark = self.hint_env.len();
                                                self.push_pat_hint_bindings(&cparams[0].pat, in_elem, "");
                                                let slots: Vec<Option<TypeId>> = tes
                                                    .iter()
                                                    .map(|e| self.quick_infer_expr_ty_ex(e, false))
                                                    .collect();
                                                self.hint_env.truncate(cmark);
                                                if slots.iter().any(Option::is_some) {
                                                    self.hint_partial_tuple_slots = slots;
                                                }
                                            }
                                        } else if let ExprKind::Block { block: vb, .. } = &ie.kind
                                            && vb.tail.as_deref().is_some_and(|vt| {
                                                is_var_path(vt, "__v")
                                                    || is_var_path(vt, "__vec_lit")
                                                    || is_var_path(vt, "__vec_buf")
                                            })
                                        {
                                            let mut slots: Vec<Option<TypeId>> = Vec::new();
                                            for st in &vb.stmts {
                                                if let StmtKind::Expr {
                                                    expr:
                                                        Expr {
                                                            kind:
                                                                ExprKind::MethodCall(__mc),
                                                            ..
                                                        },
                                                    ..
                                                } = &st.kind && let MethodCallExpr {
                                                                    method: pm,
                                                                    args: pargs,
                                                                    ..
                                                                } = __mc.as_ref()
                                                    && pm == "push"
                                                    && pargs.len() == 1
                                                    && let ExprKind::Tuple(tes) = &pargs[0].kind
                                                    && tes.len() >= 2
                                                {
                                                    if slots.is_empty() {
                                                        slots.resize(tes.len(), None);
                                                    }
                                                    if slots.len() == tes.len() {
                                                        for (slot, e) in
                                                            slots.iter_mut().zip(tes.iter())
                                                        {
                                                            if slot.is_none() {
                                                                *slot = self
                                                                    .quick_infer_expr_ty_ex(e, false);
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                            if slots.iter().any(Option::is_some) {
                                                self.hint_partial_tuple_slots = slots;
                                            }
                                        }
                                        let prev_arr_init = if matches!(&ie.kind, ExprKind::Array(es) if !es.is_empty()) {
                                            Some(self.closure_local_inits.insert(String::from(name), ie.clone()))
                                        } else {
                                            None
                                        };
                                        if let Some(tgid) = self.hint_target_gid
                                            && let ExprKind::Call { callee, args } = &inner_ie.kind
                                            && !args.is_empty()
                                            && let ExprKind::Path { segs, args: __pa } = &callee.kind
                                            && segs.len() >= 2
                                            && __pa.parent_ty_args().is_empty()
                                            && __pa.ty_args().is_empty()
                                        {
                                            let eff_tgid = self.unwrap_generic_type_alias(tgid);
                                            let fn_name = segs.last().unwrap();
                                            if let Some((_, imp, fdecl, _)) = self
                                                .sema
                                                .find_generic_impl_for_type_template(
                                                    eff_tgid, fn_name,
                                                )
                                                && imp.block.generics.len() >= 2
                                                && fdecl.params.len() == args.len()
                                            {
                                                let mut seed_t = BTreeMap::new();
                                                let mut seed_c = BTreeMap::new();
                                                for (a, p) in args.iter().zip(fdecl.params.iter()) {
                                                    if let FnParam::Typed { ty: pte, .. } = p
                                                        && let Some(at) =
                                                            self.quick_infer_expr_ty(a)
                                                    {
                                                        self.sema.unify_type_expr(
                                                            pte,
                                                            at,
                                                            &imp.block.generics,
                                                            &mut seed_t,
                                                            &mut seed_c,
                                                            imp.mod_id,
                                                            None,
                                                        );
                                                    }
                                                }
                                                if !seed_t.is_empty()
                                                    && let TypeExprKind::Path {
                                                        args: targs, ..
                                                    } = &imp.block.target.kind
                                                {
                                                    let tpl_gens = &self.sema.generic_types
                                                        [eff_tgid.0 as usize]
                                                        .generics;
                                                    for (gp, ta) in
                                                        tpl_gens.iter().zip(targs.iter())
                                                    {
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
                                                        ) = (gp, ta) && let TypeGenericParam { name: tname, .. } = __tp.as_ref()
                                                            && ts.len() == 1
                                                            && tas.is_empty()
                                                            && let Some(&sty) = seed_t.get(&ts[0])
                                                        {
                                                            self.hint_target_seed_types
                                                                .insert(tname.clone(), sty);
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                        let is_repeat_with_init = matches!(
                                            &ie.kind,
                                            ExprKind::Call { callee, args }
                                                if args.len() == 1
                                                    && matches!(
                                                        &callee.kind,
                                                        ExprKind::Path { segs, args: __pa }
                                                            if __pa.parent_ty_args().is_empty()
                                                                && __pa.ty_args().is_empty()
                                                                && segs.last().map(String::as_str) == Some("repeat_with")
                                                    )
                                        );
                                        let h = if is_repeat_with_init {
                                            None
                                        } else {
                                            self.infer_local_hint(
                                                name,
                                                rem,
                                                block.tail.as_deref(),
                                                expected,
                                            )
                                            .filter(|&t| {
                                                !has_untyped_int_br || self.sema.types.is_int(t)
                                            })
                                        };
                                        if let Some(old) = prev_arr_init {
                                            match old {
                                                Some(v) => {
                                                    self.closure_local_inits.insert(String::from(name), v);
                                                }
                                                None => {
                                                    self.closure_local_inits.remove(name);
                                                }
                                            }
                                        }
                                        let h = h
                                            .or_else(|| {
                                                if !has_untyped_int_br {
                                                    return None;
                                                }
                                                fn find_closure_call_arg_idx(
                                                    cname: &str,
                                                    vname: &str,
                                                    e: &Expr,
                                                ) -> Option<usize> {
                                                    match &e.kind {
                                                        ExprKind::Call { callee, args } => {
                                                            if is_var_path(callee, cname)
                                                                && let Some(idx) = args
                                                                    .iter()
                                                                    .position(|a| is_var_path(a, vname))
                                                            {
                                                                return Some(idx);
                                                            }
                                                            find_closure_call_arg_idx(cname, vname, callee)
                                                                .or_else(|| {
                                                                    args.iter().find_map(|a| {
                                                                        find_closure_call_arg_idx(
                                                                            cname, vname, a,
                                                                        )
                                                                    })
                                                                })
                                                        }
                                                        ExprKind::Assign { lhs, rhs }
                                                        | ExprKind::CompoundAssign { lhs, rhs, .. }
                                                        | ExprKind::Binary { lhs, rhs, .. } => {
                                                            find_closure_call_arg_idx(cname, vname, rhs)
                                                                .or_else(|| {
                                                                    find_closure_call_arg_idx(
                                                                        cname, vname, lhs,
                                                                    )
                                                                })
                                                        }
                                                        ExprKind::FormatWrite(__fw) => { let FormatWriteExpr {
                                                            target, args, ..
                                                        } = __fw.as_ref(); find_closure_call_arg_idx(
                                                            cname, vname, target,
                                                        )
                                                        .or_else(|| {
                                                            args.iter().find_map(|a| {
                                                                find_closure_call_arg_idx(
                                                                    cname, vname, a,
                                                                )
                                                            })
                                                        }) },
                                                        ExprKind::Tuple(args)
                                                        | ExprKind::Array(args) => {
                                                            args.iter().find_map(|a| {
                                                                find_closure_call_arg_idx(
                                                                    cname, vname, a,
                                                                )
                                                            })
                                                        }
                                                        ExprKind::FormatPrint(__fp) => { let FormatPrintExpr { args, .. } = __fp.as_ref(); args.iter().find_map(|a| {
                                                                find_closure_call_arg_idx(
                                                                    cname, vname, a,
                                                                )
                                                            }) }
                                                        ExprKind::Panic(__pe) => { let PanicExpr { args, .. } = __pe.as_ref(); args.iter().find_map(|a| {
                                                                find_closure_call_arg_idx(
                                                                    cname, vname, a,
                                                                )
                                                            }) }
                                                        ExprKind::MethodCall(__mc) => { let MethodCallExpr {
                                                            receiver, args, ..
                                                        } = __mc.as_ref(); find_closure_call_arg_idx(
                                                            cname, vname, receiver,
                                                        )
                                                        .or_else(|| {
                                                            args.iter().find_map(|a| {
                                                                find_closure_call_arg_idx(
                                                                    cname, vname, a,
                                                                )
                                                            })
                                                        }) },
                                                        ExprKind::Block { block, .. }
                                                        | ExprKind::Loop { body: block, .. } => {
                                                            find_in_stmts(
                                                                cname,
                                                                vname,
                                                                &block.stmts,
                                                                block.tail.as_deref(),
                                                            )
                                                        }
                                                        ExprKind::For(__fe) => { let ForExpr { iter, body, .. } = __fe.as_ref();
                                                            find_closure_call_arg_idx(cname, vname, iter)
                                                                .or_else(|| {
                                                                    find_in_stmts(
                                                                        cname,
                                                                        vname,
                                                                        &body.stmts,
                                                                        body.tail.as_deref(),
                                                                    )
                                                                })
                                                        }
                                                        ExprKind::If {
                                                            cond,
                                                            then_blk,
                                                            else_expr,
                                                        } => find_closure_call_arg_idx(
                                                            cname, vname, cond,
                                                        )
                                                        .or_else(|| {
                                                            find_in_stmts(
                                                                cname,
                                                                vname,
                                                                &then_blk.stmts,
                                                                then_blk.tail.as_deref(),
                                                            )
                                                        })
                                                        .or_else(|| {
                                                            else_expr.as_deref().and_then(|ee| {
                                                                find_closure_call_arg_idx(
                                                                    cname, vname, ee,
                                                                )
                                                            })
                                                        }),
                                                        ExprKind::Unary { expr, .. }
                                                        | ExprKind::Cast { expr, .. }
                                                        | ExprKind::Try(expr) => {
                                                            find_closure_call_arg_idx(
                                                                cname, vname, expr,
                                                            )
                                                        }
                                                        _ => None,
                                                    }
                                                }
                                                fn find_in_stmts(
                                                    cname: &str,
                                                    vname: &str,
                                                    stmts: &[Stmt],
                                                    tail: Option<&Expr>,
                                                ) -> Option<usize> {
                                                    for st in stmts {
                                                        match &st.kind {
                                                            StmtKind::Expr { expr: e, .. } => {
                                                                if let Some(i) =
                                                                    find_closure_call_arg_idx(
                                                                        cname, vname, e,
                                                                    )
                                                                {
                                                                    return Some(i);
                                                                }
                                                            }
                                                            StmtKind::Let(__ls) if let LetStmt {
                                                                init: Some(e), ..
                                                            } = __ls.as_ref() => {
                                                                if let Some(i) =
                                                                    find_closure_call_arg_idx(
                                                                        cname, vname, e,
                                                                    )
                                                                {
                                                                    return Some(i);
                                                                }
                                                            }
                                                            _ => {}
                                                        }
                                                    }
                                                    tail.and_then(|t| {
                                                        find_closure_call_arg_idx(cname, vname, t)
                                                    })
                                                }
                                                for (ci, st) in rem.iter().enumerate() {
                                                    if let StmtKind::Let(__ls) = &st.kind && let LetStmt {
                                                        pat:
                                                            Pat {
                                                                kind:
                                                                    PatKind::Ident {
                                                                        name: cname,
                                                                        subpat: None,
                                                                        ..
                                                                    },
                                                                ..
                                                            },
                                                        init: Some(Expr {
                                                            kind: ExprKind::Closure { .. },
                                                            ..
                                                        }),
                                                        ..
                                                    } = __ls.as_ref()
                                                        && cname != name
                                                        && let Some(aidx) = find_in_stmts(
                                                            cname,
                                                            name,
                                                            &rem[ci + 1..],
                                                            block.tail.as_deref(),
                                                        )
                                                        && let Some((ps, _)) =
                                                            self.infer_closure_sig_hint(
                                                                cname,
                                                                &rem[ci + 1..],
                                                                block.tail.as_deref(),
                                                                expected,
                                                            )
                                                        && let Some(&pt) = ps.get(aidx)
                                                        && self.sema.types.is_int(pt)
                                                    {
                                                        return Some(pt);
                                                    }
                                                }
                                                None
                                            })
                                            .or_else(|| {
                                                if matches!(ie.kind, ExprKind::Call { .. })
                                                    && self.expr_has_unbound_generic_ret(ie)
                                                    && let Some(item_ty) = self
                                                        .infer_iter_item_hint_from_uses(
                                                            name,
                                                            rem,
                                                            block.tail.as_deref(),
                                                            expected,
                                                        )
                                                {
                                                    self.infer_iter_expr_hint(ie, item_ty)
                                                } else if ast_util::is_bare_none_path(ie)
                                                    && let Some(item_ty) = self
                                                        .infer_iter_item_hint_from_uses(
                                                            name,
                                                            rem,
                                                            block.tail.as_deref(),
                                                            expected,
                                                        )
                                                    && !self.sema.types.is_unsized(item_ty)
                                                    && let Some(ogid) = self.sema.core_option_gid()
                                                {
                                                    self.sema
                                                        .instantiate_generic_type_mono(
                                                            ogid,
                                                            vec![MonoArg::Type(item_ty)],
                                                            ie.span,
                                                        )
                                                        .ok()
                                                } else {
                                                    None
                                                }
                                            });
                                        self.hint_partial_tuple_slots = prev_tuple_slots;
                                        let h = h.or_else(|| {
                                            if self.scopes.len() <= 2
                                                && !self.hint_partial_tuple_slots.is_empty()
                                                && let Some(te) = block.tail.as_deref()
                                                && let ExprKind::Tuple(es) = &te.kind
                                                && es.len() == self.hint_partial_tuple_slots.len()
                                            {
                                                for (i, e) in es.iter().enumerate() {
                                                    if let Some(slot_ty) =
                                                        self.hint_partial_tuple_slots[i]
                                                        && let Some(t) =
                                                            self.unwrap_var_use(e, name, slot_ty)
                                                    {
                                                        return Some(t);
                                                    }
                                                }
                                            }
                                            None
                                        });
                                        self.try_err_hint = prev_try_err_hint;
                                        self.try_ok_hint = prev_try_ok_hint_let;
                                        let mut h = h.map(|t| {
                                                let mut cur = ie;
                                                while let ExprKind::Block { block: b, .. } =
                                                    &cur.kind
                                                {
                                                    if b.stmts.is_empty()
                                                        && let Some(bt) = b.tail.as_deref()
                                                    {
                                                        cur = bt;
                                                    } else {
                                                        break;
                                                    }
                                                }
                                                if !matches!(
                                                    self.sema.types.get(t),
                                                    TypeKind::Ref { .. } | TypeKind::Ptr { .. }
                                                ) {
                                                    match &cur.kind {
                                                        ExprKind::Unary {
                                                            op: UnaryOp::AddrOfMut,
                                                            ..
                                                        } => self.sema.types.intern_ref(true, t),
                                                        ExprKind::Unary {
                                                            op: UnaryOp::AddrOf,
                                                            ..
                                                        } => self.sema.types.intern_ref(false, t),
                                                        _ => t,
                                                    }
                                                } else {
                                                    t
                                                }
                                            });
                                        self.hint_prefer_slice = prev_pref_slice;
                                        self.hint_prefer_int = prev_pref_int;
                                        self.hint_target_gid = prev_tgid;
                                        self.hint_inner_target_gid = prev_inner_tgid;
                                        self.hint_target_seed_types = prev_seed_types;
                                        self.hint_partial_idx_ty = prev_idx_ty_l;
                                        self.hint_call_ret_tuple = prev_crt;
                                        self.hint_ctor_chain = prev_ctor_chain;
                                        if let Some(ht) = h
                                            && let ExprKind::Call { callee, .. } = &inner_ie.kind
                                            && let ExprKind::Path { segs, args: __pa } = &callee.kind
                                            && segs.len() >= 2
                                            && !__pa.parent_ty_args().is_empty()
                                            && __pa.parent_ty_args().iter().any(|ga| {
                                                matches!(ga, GenericArg::Type(t) if type_expr_has_infer(t))
                                            })
                                            && let Some(raw_g) = self.sema.resolve_generic_type_path(
                                                &segs[..segs.len() - 1],
                                                self.mod_id,
                                            )
                                            && let Some((og, mut margs)) =
                                                self.sema.mono_type_origin.get(&ht).cloned()
                                            && self.unwrap_generic_type_alias(og)
                                                == self.unwrap_generic_type_alias(raw_g)
                                        { let parent_ty_args = __pa.parent_ty_args();
                                            let mut patched = false;
                                            for (idx, ga) in parent_ty_args.iter().enumerate() {
                                                if let GenericArg::Type(te) = ga
                                                    && !type_expr_has_infer(te)
                                                    && idx < margs.len()
                                                    && let Ok(explicit_t) = self.sema.resolve_type(
                                                        te,
                                                        self.mod_id,
                                                        self.self_ty,
                                                    )
                                                    && margs[idx] != MonoArg::Type(explicit_t)
                                                {
                                                    margs[idx] = MonoArg::Type(explicit_t);
                                                    patched = true;
                                                }
                                            }
                                            if patched
                                                && let Ok(patched_ty) = self
                                                    .sema
                                                    .instantiate_generic_type_mono(
                                                        og, margs, ie.span,
                                                    )
                                            {
                                                h = Some(patched_ty);
                                            }
                                        }
                                        h
                                    })
                                    .or_else(|| {
                                        self.infer_unwrap_ret_hint(
                                            name,
                                            ie,
                                            rem,
                                            block.tail.as_deref(),
                                            expected,
                                        )
                                    })
                                    .or_else(|| {
                                        self.infer_iter_next_hint(
                                            name,
                                            ie,
                                            rem,
                                            block.tail.as_deref(),
                                        )
                                    })
                                    .or_else(|| {
                                        if let ExprKind::Array(arr_es) = &ie.kind
                                            && let Some(Expr {
                                                kind: ExprKind::Tuple(tup_es),
                                                ..
                                            }) = arr_es.first()
                                            && !tup_es.is_empty()
                                        {
                                            for st in rem {
                                                if let StmtKind::Expr {
                                                    expr:
                                                        Expr {
                                                            kind:
                                                                ExprKind::For(__fe),
                                                            ..
                                                        },
                                                    ..
                                                } = &st.kind && let ForExpr {
                                                                    pat: for_pat,
                                                                    iter: for_iter,
                                                                    body: for_body,
                                                                    ..
                                                                } = __fe.as_ref()
                                                    && (is_var_path(for_iter, name)
                                                        || matches!(
                                                            &for_iter.kind,
                                                            ExprKind::MethodCall(__mc) if { let MethodCallExpr {
                                                                receiver,
                                                                method,
                                                                args,
                                                                ..
                                                            } = __mc.as_ref(); args.is_empty()
                                                                && matches!(
                                                                    method.as_str(),
                                                                    "iter"
                                                                        | "iter_mut"
                                                                        | "into_iter"
                                                                )
                                                                && is_var_path(receiver, name) }))
                                                    && let PatKind::Tuple {
                                                        elems: pat_elems,
                                                        ..
                                                    } = &for_pat.kind
                                                    && pat_elems.len() == tup_es.len()
                                                {
                                                    let mut slot_tys =
                                                        Vec::with_capacity(tup_es.len());
                                                    let mut any_scanned = false;
                                                    let mut ok = true;
                                                    for (ej, pj) in
                                                        tup_es.iter().zip(pat_elems.iter())
                                                    {
                                                        let scanned = if let PatKind::Ident {
                                                            name: bname,
                                                            subpat: None,
                                                            ..
                                                        } = &pj.kind
                                                            && bname != name
                                                        {
                                                            self.scan_stmts_for_var_hint(
                                                                bname,
                                                                &for_body.stmts,
                                                                for_body.tail.as_deref(),
                                                                None,
                                                            )
                                                        } else {
                                                            None
                                                        };
                                                        if let Some(st_ty) = scanned
                                                            && !self.sema.types.is_unsized(st_ty)
                                                        {
                                                            any_scanned = true;
                                                            slot_tys.push(st_ty);
                                                        } else if let Some(qt) =
                                                            self.quick_infer_expr_ty(ej)
                                                            && !self.sema.types.is_unsized(qt)
                                                        {
                                                            slot_tys.push(qt);
                                                        } else {
                                                            ok = false;
                                                            break;
                                                        }
                                                    }
                                                    if ok && any_scanned {
                                                        let tup_ty =
                                                            self.sema.types.intern_tuple(slot_tys);
                                                        return Some(self.sema.types.intern_array(
                                                            tup_ty,
                                                            arr_es.len() as u64,
                                                        ));
                                                    }
                                                }
                                            }
                                        }
                                        None
                                    })
                                    .or_else(|| {
                                        if hint_ty.is_some() || skip_local_hint {
                                            None
                                        } else {
                                            self.infer_collection_ctor_hint(
                                                name,
                                                ie,
                                                rem,
                                                block.tail.as_deref(),
                                                expected,
                                                true,
                                            )
                                        }
                                    })
    }
}
