//! Constructor hint inference for associative maps.

use super::*;

impl<'a> BodyChecker<'a> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn infer_map_ctor_hint(
        &mut self,
        name: &str,
        init: &Expr,
        rem_stmts: &[Stmt],
        tail: Option<&Expr>,
        default_nums: bool,
        call_args: &[Expr],
        ctor: &str,
        raw_gid: GenericTypeId,
        gid: GenericTypeId,
        raw_arity: usize,
    ) -> Option<TypeId> {
        let kv = self
            .scan_stmts_for_method_args(
                name,
                &[
                    "insert",
                    "insert_full",
                    "insert_sorted",
                    "insert_unique_unchecked",
                ],
                2,
                rem_stmts,
                tail,
                default_nums,
            )
            .map(|ts| (ts[0], ts[1]))
            .or_else(|| {
                self.scan_stmts_for_method_args(
                    name,
                    &["shift_insert", "insert_before"],
                    3,
                    rem_stmts,
                    tail,
                    default_nums,
                )
                .map(|ts| (ts[1], ts[2]))
            })
            .or_else(|| {
                let k = self
                    .scan_stmts_for_single_method_arg(
                        name,
                        "insert",
                        2,
                        0,
                        rem_stmts,
                        tail,
                        default_nums,
                    )
                    .or_else(|| {
                        self.infer_generic_enum_from_push_args(
                            name,
                            &["entry", "insert"],
                            rem_stmts,
                            default_nums,
                            init.span,
                        )
                    })?;
                let v = self.scan_stmts_for_single_method_arg(
                    name,
                    "insert",
                    2,
                    1,
                    rem_stmts,
                    tail,
                    default_nums,
                )?;
                Some((k, v))
            })
            .or_else(|| {
                let et = self.scan_stmts_for_extend_elem_ty(name, rem_stmts, tail, default_nums)?;
                let pair = match self.sema.types.get(et) {
                    TypeKind::Tuple(tt) if tt.elems.len() == 2 => Some((tt.elems[0], tt.elems[1])),
                    _ => None,
                };
                if let Some((e0, e1)) = pair {
                    let mut peel = |t: TypeId| {
                        let inner = match self.sema.types.get(t) {
                            TypeKind::Ref {
                                mutable: false,
                                inner,
                            } if !self.sema.types.is_unsized(*inner) => Some(*inner),
                            _ => None,
                        };
                        if let Some(i) = inner
                            && !self.sema.type_is_non_copy_for_capture(i)
                        {
                            i
                        } else {
                            t
                        }
                    };
                    Some((peel(e0), peel(e1)))
                } else {
                    None
                }
            })
            .or_else(|| {
                // `map.entry(k).or_default().push(v)` -> `(K, Vec<V>)`,
                // nested `map.entry(k1).or_default().entry(k2).or_default().push(v)` ->
                // `(K1, Map<K2, Vec<V>>)`, and
                // `map.entry(k).or_insert_with(Coll::default).insert(v)` -> `(K, Coll<V>)`.
                fn instantiate_map_with_defaults(
                    this: &mut BodyChecker<'_>,
                    map_gid: GenericTypeId,
                    kt: TypeId,
                    vt: TypeId,
                    span: Span,
                ) -> Option<TypeId> {
                    let mut margs = vec![MonoArg::Type(kt), MonoArg::Type(vt)];
                    let g_params = this.sema.generic_types[map_gid.0 as usize].generics.clone();
                    let g_mod = this.sema.generic_types[map_gid.0 as usize].mod_id;
                    for gp in g_params.iter().skip(2) {
                        if let GenericParam::Type(__tp) = gp && let TypeGenericParam {
                            default: Some(d), ..
                        } = __tp.as_ref()
                            && let Ok(dt) = this.sema.resolve_type(d, g_mod, None)
                        {
                            margs.push(MonoArg::Type(dt));
                        }
                    }
                    this.sema
                        .instantiate_generic_type_mono(map_gid, margs, span)
                        .ok()
                }
                fn scan_entry_push(
                    this: &mut BodyChecker<'_>,
                    map_gid: GenericTypeId,
                    name: &str,
                    e: &Expr,
                    default_nums: bool,
                ) -> Option<(TypeId, TypeId)> {
                    match &e.kind {
                        ExprKind::MethodCall(__mc) => { let MethodCallExpr {
                            receiver,
                            method,
                            args,
                            ..
                        } = __mc.as_ref();
                            // Peel 1+ nested `.entry(k_i).or_default()` chains ending
                            // at `name`, followed by `.push(v)` or `.insert(k, v)`.
                            if (method == "push" && args.len() == 1)
                                || (method == "insert" && args.len() == 2)
                            {
                                let mut keys_rev: Vec<(TypeId, Option<GenericTypeId>)> = Vec::new();
                                let mut cur = receiver.as_ref();
                                let mut ok_chain = false;
                                while let ExprKind::MethodCall(__mc) = &cur.kind && let MethodCallExpr {
                                    receiver: od_recv,
                                    method: od_m,
                                    args: od_args,
                                    ..
                                } = __mc.as_ref()
                                    && let Some(level_gid) = (if od_m == "or_default"
                                        && od_args.is_empty()
                                    {
                                        Some(None)
                                    } else if od_m == "or_insert" && od_args.len() == 1 {
                                        this.extract_unannotated_ctor_gid(&od_args[0]).map(Some)
                                    } else if od_m == "or_insert_with" && od_args.len() == 1 {
                                        match &od_args[0].kind {
                                            ExprKind::Path { segs, args: __pa } if segs.len() >= 2
                                                && __pa.parent_ty_args().is_empty()
                                                && __pa.ty_args().is_empty()
                                                && matches!(
                                                    segs.last().map(String::as_str),
                                                    Some("default" | "new")
                                                ) =>
                                            {
                                                this.sema
                                                    .resolve_generic_type_path(
                                                        &segs[..segs.len() - 1],
                                                        this.mod_id,
                                                    )
                                                    .map(Some)
                                            }
                                            ExprKind::Closure { params, body, .. }
                                                if params.is_empty() =>
                                            {
                                                this.extract_unannotated_ctor_gid(body).map(Some)
                                            }
                                            _ => None,
                                        }
                                    } else {
                                        None
                                    })
                                    && let ExprKind::MethodCall(__mc) = &od_recv.kind && let MethodCallExpr {
                                        receiver: ent_recv,
                                        method: ent_m,
                                        args: ent_args,
                                        ..
                                    } = __mc.as_ref()
                                    && ent_m == "entry"
                                    && ent_args.len() == 1
                                {
                                    let Some(kt) = this
                                        .quick_infer_expr_ty_ex(&ent_args[0], default_nums)
                                        .filter(|&t| !this.sema.types.is_unsized(t))
                                    else {
                                        break;
                                    };
                                    keys_rev.push((kt, level_gid));
                                    if is_var_path(ent_recv, name) {
                                        ok_chain = true;
                                        break;
                                    }
                                    cur = ent_recv;
                                }
                                if ok_chain && !keys_rev.is_empty() {
                                    let leaf_val = if method == "push" {
                                        this.quick_infer_expr_ty_ex(&args[0], default_nums)
                                            .filter(|&vt| !this.sema.types.is_unsized(vt))
                                            .and_then(|vt| {
                                                let vgid = keys_rev[0]
                                                    .1
                                                    .map(|g| this.unwrap_generic_type_alias(g))
                                                    .or_else(|| this.sema.core_vec_gid())?;
                                                this.sema
                                                    .instantiate_generic_type_mono(
                                                        vgid,
                                                        vec![MonoArg::Type(vt)],
                                                        e.span,
                                                    )
                                                    .ok()
                                            })
                                    } else {
                                        let lk = this
                                            .quick_infer_expr_ty_ex(&args[0], default_nums)
                                            .filter(|&t| !this.sema.types.is_unsized(t));
                                        let lv = this
                                            .quick_infer_expr_ty_ex(&args[1], default_nums)
                                            .filter(|&t| !this.sema.types.is_unsized(t));
                                        match (lk, lv) {
                                            (Some(kt), Some(vt)) => instantiate_map_with_defaults(
                                                this,
                                                keys_rev[0].1.unwrap_or(map_gid),
                                                kt,
                                                vt,
                                                e.span,
                                            ),
                                            _ => None,
                                        }
                                    };
                                    if let Some(mut cur_v) = leaf_val {
                                        let mut all_ok = true;
                                        for (idx, &(inner_k, _)) in
                                            keys_rev[..keys_rev.len() - 1].iter().enumerate()
                                        {
                                            let lvl_gid = keys_rev[idx + 1].1.unwrap_or(map_gid);
                                            if let Some(mty) = instantiate_map_with_defaults(
                                                this, lvl_gid, inner_k, cur_v, e.span,
                                            ) {
                                                cur_v = mty;
                                            } else {
                                                all_ok = false;
                                                break;
                                            }
                                        }
                                        if all_ok {
                                            return Some((keys_rev.last().unwrap().0, cur_v));
                                        }
                                    }
                                }
                            }
                            if matches!(method.as_str(), "push" | "insert")
                                && args.len() == 1
                                && let ExprKind::MethodCall(__mc) = &receiver.kind && let MethodCallExpr {
                                    receiver: od_recv,
                                    method: od_m,
                                    args: od_args,
                                    ..
                                } = __mc.as_ref()
                                && let ExprKind::MethodCall(__mc) = &od_recv.kind && let MethodCallExpr {
                                    receiver: ent_recv,
                                    method: ent_m,
                                    args: ent_args,
                                    ..
                                } = __mc.as_ref()
                                && ent_m == "entry"
                                && ent_args.len() == 1
                                && is_var_path(ent_recv, name)
                                && let Some(kt) =
                                    this.quick_infer_expr_ty_ex(&ent_args[0], default_nums)
                                && let Some(vt) =
                                    this.quick_infer_expr_ty_ex(&args[0], default_nums)
                                && !this.sema.types.is_unsized(kt)
                                && !this.sema.types.is_unsized(vt)
                            {
                                if method == "push"
                                    && od_m == "or_default"
                                    && od_args.is_empty()
                                    && let Some(vgid) = this.sema.core_vec_gid()
                                    && let Ok(vec_t) = this.sema.instantiate_generic_type_mono(
                                        vgid,
                                        vec![MonoArg::Type(vt)],
                                        e.span,
                                    )
                                {
                                    return Some((kt, vec_t));
                                }
                                if od_m == "or_insert_with"
                                    && od_args.len() == 1
                                    && let Some(coll_segs) = match &od_args[0].kind {
                                        ExprKind::Path { segs, args: __pa } if segs.len() >= 2
                                            && __pa.parent_ty_args().is_empty()
                                            && __pa.ty_args().is_empty()
                                            && matches!(
                                                segs.last().map(String::as_str),
                                                Some("default" | "new")
                                            ) =>
                                        {
                                            Some(&segs[..segs.len() - 1])
                                        }
                                        ExprKind::Closure { params, body, .. }
                                            if params.is_empty() =>
                                        {
                                            if let ExprKind::Call {
                                                callee,
                                                args: cargs,
                                            } = &body.kind
                                                && cargs.is_empty()
                                                && let ExprKind::Path { segs, args: __pa } = &callee.kind
                                                && segs.len() >= 2
                                                && __pa.parent_ty_args().is_empty()
                                                && __pa.ty_args().is_empty()
                                                && matches!(
                                                    segs.last().map(String::as_str),
                                                    Some("default" | "new")
                                                )
                                            {
                                                Some(&segs[..segs.len() - 1])
                                            } else {
                                                None
                                            }
                                        }
                                        _ => None,
                                    }
                                    && let Some(cgid) =
                                        this.sema.resolve_generic_type_path(coll_segs, this.mod_id)
                                    && let Some(coll_t) =
                                        this.instantiate_collect_container(cgid, vt, e.span)
                                {
                                    return Some((kt, coll_t));
                                }
                            }
                            scan_entry_push(this, map_gid, name, receiver, default_nums).or_else(
                                || {
                                    let iter_item = if matches!(
                                        method.as_str(),
                                        "fold"
                                            | "try_fold"
                                            | "for_each"
                                            | "try_for_each"
                                            | "map"
                                            | "filter_map"
                                            | "flat_map"
                                            | "filter"
                                            | "inspect"
                                            | "find"
                                            | "any"
                                            | "all"
                                    ) {
                                        this.infer_for_iter_elem_ty(receiver, default_nums)
                                    } else {
                                        None
                                    };
                                    let item_param_idx =
                                        usize::from(matches!(method.as_str(), "fold" | "try_fold"));
                                    args.iter().find_map(|a| {
                                        if let Some(ity) = iter_item
                                            && let ExprKind::Closure {
                                                params: cparams,
                                                body: cbody,
                                                ..
                                            } = &a.kind
                                            && let Some(ip) = cparams.get(item_param_idx)
                                        {
                                            let mark = this.hint_env.len();
                                            for (pi, cp) in cparams.iter().enumerate() {
                                                if pi == item_param_idx {
                                                    this.push_pat_hint_bindings(&ip.pat, ity, name);
                                                } else if let Some(te) = &cp.ty
                                                    && !type_expr_has_infer(te)
                                                    && let Ok(pt) = this.sema.resolve_type(
                                                        te,
                                                        this.mod_id,
                                                        this.self_ty,
                                                    )
                                                {
                                                    this.push_pat_hint_bindings(&cp.pat, pt, name);
                                                }
                                            }
                                            let res = scan_entry_push(
                                                this,
                                                map_gid,
                                                name,
                                                cbody,
                                                default_nums,
                                            );
                                            this.hint_env.truncate(mark);
                                            return res;
                                        }
                                        scan_entry_push(this, map_gid, name, a, default_nums)
                                    })
                                },
                            )
                        }
                        ExprKind::Closure { params, body, .. } => {
                            let mark = this.hint_env.len();
                            for cp in params {
                                if let Some(te) = &cp.ty
                                    && !type_expr_has_infer(te)
                                    && let Ok(pt) =
                                        this.sema.resolve_type(te, this.mod_id, this.self_ty)
                                {
                                    this.push_pat_hint_bindings(&cp.pat, pt, name);
                                }
                            }
                            let r = scan_entry_push(this, map_gid, name, body, default_nums);
                            this.hint_env.truncate(mark);
                            r
                        }
                        ExprKind::Unary { expr: body, .. } | ExprKind::Try(body) => {
                            scan_entry_push(this, map_gid, name, body, default_nums)
                        }
                        ExprKind::CompoundAssign { lhs, rhs, .. }
                        | ExprKind::Assign { lhs, rhs } => {
                            let inner_lhs = match &lhs.kind {
                                ExprKind::Unary {
                                    op: UnaryOp::Deref,
                                    expr: inner,
                                } => inner.as_ref(),
                                _ => lhs.as_ref(),
                            };
                            if let ExprKind::MethodCall(__mc) = &inner_lhs.kind && let MethodCallExpr {
                                receiver: od_recv,
                                method: od_m,
                                args: od_args,
                                ..
                            } = __mc.as_ref()
                                && ((od_m == "or_default" && od_args.is_empty())
                                    || (od_m == "or_insert" && od_args.len() == 1))
                                && let ExprKind::MethodCall(__mc) = &od_recv.kind && let MethodCallExpr {
                                    receiver: ent_recv,
                                    method: ent_m,
                                    args: ent_args,
                                    ..
                                } = __mc.as_ref()
                                && ent_m == "entry"
                                && ent_args.len() == 1
                                && is_var_path(ent_recv, name)
                                && let Some(kt) = this
                                    .quick_infer_expr_ty_ex(&ent_args[0], default_nums)
                                    .filter(|&t| !this.sema.types.is_unsized(t))
                            {
                                let partial_vt = this
                                    .expected_partial_ty
                                    .as_ref()
                                    .and_then(|(ep_mod, ep_te, _)| {
                                        let TypeExprKind::Path { args: pargs, .. } = &ep_te.kind
                                        else {
                                            return None;
                                        };
                                        let GenericArg::Type(v_te) = pargs.get(1)? else {
                                            return None;
                                        };
                                        if super::super::ast_util::type_expr_has_infer(v_te) {
                                            return None;
                                        }
                                        this.sema.resolve_type(v_te, *ep_mod, this.self_ty).ok()
                                    });
                                let vt = partial_vt
                                    .or_else(|| {
                                        (od_m == "or_insert")
                                            .then(|| {
                                                this.quick_infer_expr_ty_ex(
                                                    &od_args[0],
                                                    default_nums,
                                                )
                                            })
                                            .flatten()
                                    })
                                    .or_else(|| this.quick_infer_expr_ty_ex(rhs, default_nums))
                                    .filter(|&t| !this.sema.types.is_unsized(t));
                                if let Some(vt) = vt {
                                    return Some((kt, vt));
                                }
                            }
                            scan_entry_push(this, map_gid, name, lhs, default_nums)
                                .or_else(|| scan_entry_push(this, map_gid, name, rhs, default_nums))
                        }
                        ExprKind::Call { callee, args } => {
                            scan_entry_push(this, map_gid, name, callee, default_nums).or_else(
                                || {
                                    args.iter().find_map(|a| {
                                        scan_entry_push(this, map_gid, name, a, default_nums)
                                    })
                                },
                            )
                        }
                        ExprKind::Block { block, .. }
                        | ExprKind::Loop { body: block, .. } => scan_entry_push_stmts(
                            this,
                            map_gid,
                            name,
                            &block.stmts,
                            block.tail.as_deref(),
                            default_nums,
                        ),
                        ExprKind::While(__wh) => { let WhileExpr { body: block, .. } = __wh.as_ref(); scan_entry_push_stmts(
                            this,
                            map_gid,
                            name,
                            &block.stmts,
                            block.tail.as_deref(),
                            default_nums,
                        ) },
                        ExprKind::WhileLet(__wl) => { let WhileLetExpr { body: block, .. } = __wl.as_ref(); scan_entry_push_stmts(
                            this,
                            map_gid,
                            name,
                            &block.stmts,
                            block.tail.as_deref(),
                            default_nums,
                        ) },
                        ExprKind::For(__fe) => { let ForExpr {
                            pat, iter, body, ..
                        } = __fe.as_ref();
                            let mark = this.hint_env.len();
                            if let Some(it) = this.infer_for_iter_elem_ty(iter, false) {
                                this.push_pat_hint_bindings(pat, it, name);
                            }
                            let r = scan_entry_push_stmts(
                                this,
                                map_gid,
                                name,
                                &body.stmts,
                                body.tail.as_deref(),
                                default_nums,
                            );
                            this.hint_env.truncate(mark);
                            r
                        }
                        ExprKind::If {
                            cond,
                            then_blk,
                            else_expr,
                        } => {
                            let mark = this.hint_env.len();
                            this.push_cond_let_bindings(cond, name);
                            let r = scan_entry_push_stmts(
                                this,
                                map_gid,
                                name,
                                &then_blk.stmts,
                                then_blk.tail.as_deref(),
                                default_nums,
                            );
                            this.hint_env.truncate(mark);
                            r.or_else(|| {
                                else_expr.as_deref().and_then(|ee| {
                                    scan_entry_push(this, map_gid, name, ee, default_nums)
                                })
                            })
                        }
                        ExprKind::IfLet(__il) => { let IfLetExpr {
                            pat,
                            scrutinee,
                            then_blk,
                            else_expr,
                        } = __il.as_ref();
                            let mark = this.hint_env.len();
                            if let Some(sty) = this.quick_infer_expr_ty_ex(scrutinee, default_nums)
                            {
                                this.push_pat_hint_bindings(pat, sty, name);
                            }
                            let r = scan_entry_push_stmts(
                                this,
                                map_gid,
                                name,
                                &then_blk.stmts,
                                then_blk.tail.as_deref(),
                                default_nums,
                            );
                            this.hint_env.truncate(mark);
                            r.or_else(|| {
                                else_expr.as_deref().and_then(|ee| {
                                    scan_entry_push(this, map_gid, name, ee, default_nums)
                                })
                            })
                        }
                        ExprKind::Match { scrutinee, arms } => {
                            if let ExprKind::MethodCall(__mc) = &scrutinee.kind && let MethodCallExpr {
                                receiver: erecv,
                                method: em,
                                args: eargs,
                                ..
                            } = __mc.as_ref()
                                && em == "entry"
                                && eargs.len() == 1
                                && is_var_path(erecv, name)
                                && let Some(kt) = this
                                    .quick_infer_expr_ty_ex(&eargs[0], default_nums)
                                    .filter(|&t| !this.sema.types.is_unsized(t))
                            {
                                for a in arms {
                                    if let PatKind::TupleStruct(__ts) = &a.pat.kind && let TupleStructPat { path, elems, .. } = __ts.as_ref()
                                        && path.last().map(String::as_str) == Some("Vacant")
                                        && elems.len() == 1
                                        && let PatKind::Ident {
                                            name: vname,
                                            subpat: None,
                                            ..
                                        } = &elems[0].kind
                                    {
                                        let dummy_stmts: &[Stmt] = &[];
                                        if let Some(vt) = this
                                            .scan_stmts_for_method_args(
                                                vname,
                                                &["insert"],
                                                1,
                                                dummy_stmts,
                                                Some(&a.body),
                                                default_nums,
                                            )
                                            .map(|ts| ts[0])
                                            .filter(|&t| !this.sema.types.is_unsized(t))
                                        {
                                            return Some((kt, vt));
                                        }
                                    }
                                }
                            }
                            let sty = this.quick_infer_expr_ty_ex(scrutinee, default_nums);
                            for a in arms {
                                let mark = this.hint_env.len();
                                if let Some(st) = sty {
                                    this.push_pat_hint_bindings(&a.pat, st, name);
                                }
                                let r = scan_entry_push(this, map_gid, name, &a.body, default_nums);
                                this.hint_env.truncate(mark);
                                if r.is_some() {
                                    return r;
                                }
                            }
                            None
                        }
                        _ => None,
                    }
                }
                fn extract_empty_coll_gid(
                    this: &BodyChecker<'_>,
                    e: &Expr,
                ) -> Option<GenericTypeId> {
                    if let ExprKind::Call { callee, args } = &e.kind
                        && args.is_empty()
                        && let ExprKind::Path { segs, args: __pa } = &callee.kind
                        && segs.len() >= 2
                        && __pa.parent_ty_args().is_empty()
                        && __pa.ty_args().is_empty()
                        && matches!(segs.last().map(String::as_str), Some("default" | "new"))
                    {
                        return this
                            .sema
                            .resolve_generic_type_path(&segs[..segs.len() - 1], this.mod_id);
                    }
                    None
                }
                fn extract_tuple_coll_gids(
                    this: &BodyChecker<'_>,
                    e: &Expr,
                ) -> Option<Vec<GenericTypeId>> {
                    let body = match &e.kind {
                        ExprKind::Closure { params, body, .. } if params.is_empty() => {
                            let mut cur = body.as_ref();
                            while let ExprKind::Block { block, .. } = &cur.kind {
                                if let Some(t) = block.tail.as_deref() {
                                    cur = t;
                                } else {
                                    break;
                                }
                            }
                            cur
                        }
                        _ => return None,
                    };
                    let ExprKind::Tuple(elems) = &body.kind else {
                        return None;
                    };
                    if elems.is_empty() {
                        return None;
                    }
                    let mut gids = Vec::with_capacity(elems.len());
                    for el in elems {
                        gids.push(extract_empty_coll_gid(this, el)?);
                    }
                    Some(gids)
                }
                fn scan_entry_push_stmts(
                    this: &mut BodyChecker<'_>,
                    map_gid: GenericTypeId,
                    name: &str,
                    stmts: &[Stmt],
                    tail: Option<&Expr>,
                    default_nums: bool,
                ) -> Option<(TypeId, TypeId)> {
                    type PendingEntryTuple = (
                        String,
                        TypeId,
                        Vec<GenericTypeId>,
                        Vec<Option<TypeId>>,
                        Span,
                    );
                    let mark = this.hint_env.len();
                    let mut pending_entry: Option<(String, TypeId)> = None;
                    let mut pending_tuple: Option<PendingEntryTuple> = None;
                    let mut pending_single: Option<(String, TypeId, GenericTypeId, Span)> = None;
                    fn extract_single_coll_gid(
                        this: &BodyChecker<'_>,
                        arg: &Expr,
                    ) -> Option<GenericTypeId> {
                        let inner = match &arg.kind {
                            ExprKind::Closure { params, body, .. } if params.is_empty() => {
                                match &body.kind {
                                    ExprKind::Call { callee, args } if args.is_empty() => {
                                        callee.as_ref()
                                    }
                                    _ => return None,
                                }
                            }
                            _ => arg,
                        };
                        let ExprKind::Path { segs, args: __pa } = &inner.kind
                        else {
                            return None;
                        }; let parent_ty_args = __pa.parent_ty_args(); let ty_args = __pa.ty_args();
                        if !parent_ty_args.is_empty()
                            || !ty_args.is_empty()
                            || segs.len() < 2
                            || !matches!(segs.last().map(String::as_str), Some("new" | "default"))
                        {
                            return None;
                        }
                        let raw_gid = this
                            .sema
                            .resolve_generic_type_path(&segs[..segs.len() - 1], this.mod_id)?;
                        let gid = this.unwrap_generic_type_alias(raw_gid);
                        let gname = this.sema.generic_types[gid.0 as usize].name.as_str();
                        matches!(gname, "Vec" | "VecDeque" | "HashSet" | "BTreeSet")
                            .then_some(raw_gid)
                    }
                    fn find_single_coll_push(
                        this: &mut BodyChecker<'_>,
                        vname: &str,
                        e: &Expr,
                        default_nums: bool,
                    ) -> Option<TypeId> {
                        match &e.kind {
                            ExprKind::MethodCall(__mc) if let MethodCallExpr {
                                receiver,
                                method,
                                args,
                                ..
                            } = __mc.as_ref() && matches!(
                                method.as_str(),
                                "push" | "push_back" | "push_front" | "insert"
                            ) && args.len() == 1
                                && is_var_path(receiver, vname) =>
                            {
                                this.quick_infer_expr_ty_ex(&args[0], default_nums)
                                    .filter(|&et| !this.sema.types.is_unsized(et))
                            }
                            ExprKind::If {
                                then_blk,
                                else_expr,
                                ..
                            } => then_blk
                                .stmts
                                .iter()
                                .find_map(|s| match &s.kind {
                                    StmtKind::Expr { expr, .. } => {
                                        find_single_coll_push(this, vname, expr, default_nums)
                                    }
                                    _ => None,
                                })
                                .or_else(|| {
                                    then_blk.tail.as_deref().and_then(|t| {
                                        find_single_coll_push(this, vname, t, default_nums)
                                    })
                                })
                                .or_else(|| {
                                    else_expr.as_deref().and_then(|ee| {
                                        find_single_coll_push(this, vname, ee, default_nums)
                                    })
                                }),
                            ExprKind::IfLet(__il) => { let IfLetExpr {
                                then_blk,
                                else_expr,
                                ..
                            } = __il.as_ref(); then_blk
                                .stmts
                                .iter()
                                .find_map(|s| match &s.kind {
                                    StmtKind::Expr { expr, .. } => {
                                        find_single_coll_push(this, vname, expr, default_nums)
                                    }
                                    _ => None,
                                })
                                .or_else(|| {
                                    then_blk.tail.as_deref().and_then(|t| {
                                        find_single_coll_push(this, vname, t, default_nums)
                                    })
                                })
                                .or_else(|| {
                                    else_expr.as_deref().and_then(|ee| {
                                        find_single_coll_push(this, vname, ee, default_nums)
                                    })
                                }) },
                            ExprKind::Block { block, .. } => block
                                .stmts
                                .iter()
                                .find_map(|s| match &s.kind {
                                    StmtKind::Expr { expr, .. } => {
                                        find_single_coll_push(this, vname, expr, default_nums)
                                    }
                                    _ => None,
                                })
                                .or_else(|| {
                                    block.tail.as_deref().and_then(|t| {
                                        find_single_coll_push(this, vname, t, default_nums)
                                    })
                                }),
                            _ => None,
                        }
                    }
                    for st in stmts {
                        match &st.kind {
                            StmtKind::Let(__ls) => { let LetStmt { pat, ty, init, .. } = __ls.as_ref();
                                if let Some(ie) = init
                                    && let Some(r) =
                                        scan_entry_push(this, map_gid, name, ie, default_nums)
                                {
                                    this.hint_env.truncate(mark);
                                    return Some(r);
                                }
                                if let Some(ie) = init
                                    && let PatKind::Ident {
                                        name: bname,
                                        subpat: None,
                                        ..
                                    } = &pat.kind
                                    && let ExprKind::MethodCall(__mc) = &ie.kind && let MethodCallExpr {
                                        receiver,
                                        method,
                                        args,
                                        ..
                                    } = __mc.as_ref()
                                {
                                    if method == "entry"
                                        && args.len() == 1
                                        && is_var_path(receiver, name)
                                        && let Some(kt) =
                                            this.quick_infer_expr_ty_ex(&args[0], default_nums)
                                        && !this.sema.types.is_unsized(kt)
                                    {
                                        pending_entry = Some((bname.clone(), kt));
                                    } else if method == "or_insert_with"
                                        && args.len() == 1
                                        && let Some(gids) = extract_tuple_coll_gids(this, &args[0])
                                    {
                                        let kt_opt = pending_entry
                                            .as_ref()
                                            .and_then(|(en, kt)| {
                                                is_var_path(receiver, en).then_some(*kt)
                                            })
                                            .or_else(|| {
                                                if let ExprKind::MethodCall(__mc) = &receiver.kind && let MethodCallExpr {
                                                    receiver: er,
                                                    method: em,
                                                    args: ea,
                                                    ..
                                                } = __mc.as_ref()
                                                    && em == "entry"
                                                    && ea.len() == 1
                                                    && is_var_path(er, name)
                                                {
                                                    this.quick_infer_expr_ty_ex(
                                                        &ea[0],
                                                        default_nums,
                                                    )
                                                    .filter(|&kt| !this.sema.types.is_unsized(kt))
                                                } else {
                                                    None
                                                }
                                            });
                                        if let Some(kt) = kt_opt {
                                            let slots = vec![None; gids.len()];
                                            pending_tuple =
                                                Some((bname.clone(), kt, gids, slots, ie.span));
                                        }
                                    } else if method == "or_insert_with"
                                        && args.len() == 1
                                        && let Some(cgid) = extract_single_coll_gid(this, &args[0])
                                    {
                                        let kt_opt = pending_entry
                                            .as_ref()
                                            .and_then(|(en, kt)| {
                                                is_var_path(receiver, en).then_some(*kt)
                                            })
                                            .or_else(|| {
                                                if let ExprKind::MethodCall(__mc) = &receiver.kind && let MethodCallExpr {
                                                    receiver: er,
                                                    method: em,
                                                    args: ea,
                                                    ..
                                                } = __mc.as_ref()
                                                    && em == "entry"
                                                    && ea.len() == 1
                                                    && is_var_path(er, name)
                                                {
                                                    this.quick_infer_expr_ty_ex(
                                                        &ea[0],
                                                        default_nums,
                                                    )
                                                    .filter(|&kt| !this.sema.types.is_unsized(kt))
                                                } else {
                                                    None
                                                }
                                            });
                                        if let Some(kt) = kt_opt {
                                            pending_single =
                                                Some((bname.clone(), kt, cgid, ie.span));
                                        }
                                    }
                                }
                                if let Some(bty) = ty
                                    .as_ref()
                                    .filter(|t| !type_expr_has_infer(t))
                                    .and_then(|t| {
                                        this.sema.resolve_type(t, this.mod_id, this.self_ty).ok()
                                    })
                                    .or_else(|| {
                                        init.as_ref().and_then(|ie| {
                                            this.quick_infer_expr_ty_ex(ie, default_nums)
                                        })
                                    })
                                {
                                    this.push_pat_hint_bindings(pat, bty, name);
                                }
                            }
                            StmtKind::Expr { expr, .. } => {
                                if let Some((ref vname, kt, cgid, espan)) = pending_single
                                    && let Some(et) =
                                        find_single_coll_push(this, vname, expr, default_nums)
                                    && let Some(ct) =
                                        this.instantiate_collect_container(cgid, et, espan)
                                {
                                    this.hint_env.truncate(mark);
                                    return Some((kt, ct));
                                }
                                if let Some((ref vname, kt, ref gids, ref mut slots, espan)) =
                                    pending_tuple
                                    && let ExprKind::MethodCall(__mc) = &expr.kind && let MethodCallExpr {
                                        receiver,
                                        method,
                                        args,
                                        ..
                                    } = __mc.as_ref()
                                    && matches!(method.as_str(), "insert" | "push")
                                    && args.len() == 1
                                    && let ExprKind::Field {
                                        base,
                                        field: FieldName::Index(fidx),
                                    } = &receiver.kind
                                    && is_var_path(base, vname)
                                    && (*fidx as usize) < slots.len()
                                    && slots[*fidx as usize].is_none()
                                    && let Some(et) =
                                        this.quick_infer_expr_ty_ex(&args[0], default_nums)
                                    && !this.sema.types.is_unsized(et)
                                {
                                    slots[*fidx as usize] = Some(et);
                                    if slots.iter().all(Option::is_some) {
                                        let mut coll_tys = Vec::with_capacity(gids.len());
                                        let mut all_ok = true;
                                        for (&cgid, et_opt) in gids.iter().zip(slots.iter()) {
                                            if let Some(ct) = this.instantiate_collect_container(
                                                cgid,
                                                et_opt.unwrap(),
                                                espan,
                                            ) {
                                                coll_tys.push(ct);
                                            } else {
                                                all_ok = false;
                                                break;
                                            }
                                        }
                                        if all_ok {
                                            let tup_ty = this.sema.types.intern_tuple(coll_tys);
                                            this.hint_env.truncate(mark);
                                            return Some((kt, tup_ty));
                                        }
                                    }
                                }
                                if let Some(r) =
                                    scan_entry_push(this, map_gid, name, expr, default_nums)
                                {
                                    this.hint_env.truncate(mark);
                                    return Some(r);
                                }
                            }
                            _ => {}
                        }
                    }
                    let r = tail.and_then(|t| {
                        if let Some((ref vname, kt, cgid, espan)) = pending_single
                            && let Some(et) = find_single_coll_push(this, vname, t, default_nums)
                            && let Some(ct) = this.instantiate_collect_container(cgid, et, espan)
                        {
                            return Some((kt, ct));
                        }
                        scan_entry_push(this, map_gid, name, t, default_nums)
                    });
                    this.hint_env.truncate(mark);
                    r
                }
                scan_entry_push_stmts(self, gid, name, rem_stmts, tail, default_nums)
            })
            .or_else(|| {
                // `map.entry(k).or_insert(0)` where value is an untyped int literal
                // and `map[k]` is later used in a typed int context (e.g. `if c { map[k] - 1 } else { u64_val }`).
                if default_nums {
                    return None;
                }
                fn find_entry_untyped_int_key(
                    this: &mut BodyChecker<'_>,
                    name: &str,
                    e: &Expr,
                ) -> Option<TypeId> {
                    match &e.kind {
                        ExprKind::MethodCall(__mc) => { let MethodCallExpr {
                            receiver,
                            method,
                            args,
                            ..
                        } = __mc.as_ref();
                            if method == "or_insert"
                                && args.len() == 1
                                && is_untyped_int_expr(&args[0])
                                && let ExprKind::MethodCall(__mc) = &receiver.kind && let MethodCallExpr {
                                    receiver: er,
                                    method: em,
                                    args: ea,
                                    ..
                                } = __mc.as_ref()
                                && em == "entry"
                                && ea.len() == 1
                                && is_var_path(er, name)
                                && let Some(kt) = this.quick_infer_expr_ty_ex(&ea[0], false)
                                && !this.sema.types.is_unsized(kt)
                            {
                                return Some(kt);
                            }
                            find_entry_untyped_int_key(this, name, receiver).or_else(|| {
                                args.iter()
                                    .find_map(|a| find_entry_untyped_int_key(this, name, a))
                            })
                        }
                        ExprKind::Unary { expr: sub, .. } | ExprKind::Try(sub) => {
                            find_entry_untyped_int_key(this, name, sub)
                        }
                        ExprKind::CompoundAssign { lhs, rhs, .. }
                        | ExprKind::Assign { lhs, rhs }
                        | ExprKind::Binary { lhs, rhs, .. } => {
                            find_entry_untyped_int_key(this, name, lhs)
                                .or_else(|| find_entry_untyped_int_key(this, name, rhs))
                        }
                        ExprKind::Block { block, .. }
                        | ExprKind::Loop { body: block, .. } => {
                            find_key_stmts(this, name, &block.stmts, block.tail.as_deref())
                        }
                        ExprKind::While(__wh) => { let WhileExpr { body: block, .. } = __wh.as_ref(); find_key_stmts(this, name, &block.stmts, block.tail.as_deref()) }
                        ExprKind::WhileLet(__wl) => { let WhileLetExpr { body: block, .. } = __wl.as_ref(); find_key_stmts(this, name, &block.stmts, block.tail.as_deref()) }
                        ExprKind::For(__fe) => { let ForExpr {
                            pat, iter, body, ..
                        } = __fe.as_ref();
                            let mark = this.hint_env.len();
                            if let Some(it) = this.infer_for_iter_elem_ty(iter, false) {
                                this.push_pat_hint_bindings(pat, it, name);
                            }
                            let r = find_key_stmts(this, name, &body.stmts, body.tail.as_deref());
                            this.hint_env.truncate(mark);
                            r
                        }
                        ExprKind::If {
                            then_blk,
                            else_expr,
                            ..
                        } => find_key_stmts(this, name, &then_blk.stmts, then_blk.tail.as_deref())
                            .or_else(|| {
                                else_expr
                                    .as_deref()
                                    .and_then(|ee| find_entry_untyped_int_key(this, name, ee))
                            }),
                        ExprKind::IfLet(__il) => { let IfLetExpr {
                            then_blk,
                            else_expr,
                            ..
                        } = __il.as_ref(); find_key_stmts(this, name, &then_blk.stmts, then_blk.tail.as_deref())
                            .or_else(|| {
                                else_expr
                                    .as_deref()
                                    .and_then(|ee| find_entry_untyped_int_key(this, name, ee))
                            }) },
                        _ => None,
                    }
                }
                fn find_key_stmts(
                    this: &mut BodyChecker<'_>,
                    name: &str,
                    stmts: &[Stmt],
                    tail: Option<&Expr>,
                ) -> Option<TypeId> {
                    for st in stmts {
                        match &st.kind {
                            StmtKind::Expr { expr, .. } => {
                                if let Some(k) = find_entry_untyped_int_key(this, name, expr) {
                                    return Some(k);
                                }
                            }
                            StmtKind::Let(__ls) if let LetStmt { init: Some(ie), .. } = __ls.as_ref() => {
                                if let Some(k) = find_entry_untyped_int_key(this, name, ie) {
                                    return Some(k);
                                }
                            }
                            _ => {}
                        }
                    }
                    tail.and_then(|t| find_entry_untyped_int_key(this, name, t))
                }
                fn expr_indexes_var(e: &Expr, name: &str) -> bool {
                    match &e.kind {
                        ExprKind::Index { base, .. } => is_var_path(base, name),
                        ExprKind::Binary { lhs, rhs, .. } => {
                            expr_indexes_var(lhs, name) || expr_indexes_var(rhs, name)
                        }
                        ExprKind::Unary { expr: sub, .. } => expr_indexes_var(sub, name),
                        ExprKind::Block { block, .. } => block
                            .tail
                            .as_deref()
                            .is_some_and(|t| expr_indexes_var(t, name)),
                        _ => false,
                    }
                }
                fn find_indexed_int_val(
                    this: &mut BodyChecker<'_>,
                    name: &str,
                    e: &Expr,
                ) -> Option<TypeId> {
                    match &e.kind {
                        ExprKind::If {
                            then_blk,
                            else_expr: Some(ee),
                            ..
                        } => {
                            if then_blk
                                .tail
                                .as_deref()
                                .is_some_and(|t| expr_indexes_var(t, name))
                                && !expr_indexes_var(ee, name)
                                && let Some(vt) = this.quick_infer_expr_ty_ex(ee, false)
                                && this.sema.types.is_int(vt)
                            {
                                return Some(vt);
                            }
                            if expr_indexes_var(ee, name)
                                && let Some(tt) = then_blk.tail.as_deref()
                                && !expr_indexes_var(tt, name)
                                && let Some(vt) = this.quick_infer_expr_ty_ex(tt, false)
                                && this.sema.types.is_int(vt)
                            {
                                return Some(vt);
                            }
                            find_val_stmts(this, name, &then_blk.stmts, then_blk.tail.as_deref())
                                .or_else(|| find_indexed_int_val(this, name, ee))
                        }
                        ExprKind::IfLet(__il) if let IfLetExpr {
                            then_blk,
                            else_expr: Some(ee),
                            ..
                        } = __il.as_ref() => {
                            if then_blk
                                .tail
                                .as_deref()
                                .is_some_and(|t| expr_indexes_var(t, name))
                                && !expr_indexes_var(ee, name)
                                && let Some(vt) = this.quick_infer_expr_ty_ex(ee, false)
                                && this.sema.types.is_int(vt)
                            {
                                return Some(vt);
                            }
                            if expr_indexes_var(ee, name)
                                && let Some(tt) = then_blk.tail.as_deref()
                                && !expr_indexes_var(tt, name)
                                && let Some(vt) = this.quick_infer_expr_ty_ex(tt, false)
                                && this.sema.types.is_int(vt)
                            {
                                return Some(vt);
                            }
                            find_val_stmts(this, name, &then_blk.stmts, then_blk.tail.as_deref())
                                .or_else(|| find_indexed_int_val(this, name, ee))
                        }
                        ExprKind::Block { block, .. }
                        | ExprKind::Loop { body: block, .. } => {
                            find_val_stmts(this, name, &block.stmts, block.tail.as_deref())
                        }
                        ExprKind::While(__wh) => { let WhileExpr { body: block, .. } = __wh.as_ref(); find_val_stmts(this, name, &block.stmts, block.tail.as_deref()) }
                        ExprKind::WhileLet(__wl) => { let WhileLetExpr { body: block, .. } = __wl.as_ref(); find_val_stmts(this, name, &block.stmts, block.tail.as_deref()) }
                        ExprKind::For(__fe) => { let ForExpr {
                            pat, iter, body, ..
                        } = __fe.as_ref();
                            let mark = this.hint_env.len();
                            if let Some(it) = this.infer_for_iter_elem_ty(iter, false) {
                                this.push_pat_hint_bindings(pat, it, name);
                            }
                            let r = find_val_stmts(this, name, &body.stmts, body.tail.as_deref());
                            this.hint_env.truncate(mark);
                            r
                        }
                        _ => None,
                    }
                }
                fn find_val_stmts(
                    this: &mut BodyChecker<'_>,
                    name: &str,
                    stmts: &[Stmt],
                    tail: Option<&Expr>,
                ) -> Option<TypeId> {
                    for st in stmts {
                        match &st.kind {
                            StmtKind::Expr { expr, .. } => {
                                if let Some(v) = find_indexed_int_val(this, name, expr) {
                                    return Some(v);
                                }
                            }
                            StmtKind::Let(__ls) if let LetStmt { init: Some(ie), .. } = __ls.as_ref() => {
                                if let Some(v) = find_indexed_int_val(this, name, ie) {
                                    return Some(v);
                                }
                            }
                            _ => {}
                        }
                    }
                    tail.and_then(|t| find_indexed_int_val(this, name, t))
                }
                let kt = find_key_stmts(self, name, rem_stmts, tail)?;
                let vt = self
                    .hint_partial_val_ty
                    .or_else(|| find_val_stmts(self, name, rem_stmts, tail))?;
                Some((kt, vt))
            })
            .or_else(|| {
                // Infer `(K, V)` from `for (k, v) in map` (combined with partial
                // `insert(k_expr, v_expr)` args when one side is e.g. `x.into()`).
                fn scan_for_map_kv(
                    this: &mut BodyChecker<'_>,
                    name: &str,
                    stmts: &[Stmt],
                    tail: Option<&Expr>,
                    k_out: &mut Option<TypeId>,
                    v_out: &mut Option<TypeId>,
                ) {
                    fn visit_expr(
                        this: &mut BodyChecker<'_>,
                        name: &str,
                        e: &Expr,
                        k_out: &mut Option<TypeId>,
                        v_out: &mut Option<TypeId>,
                    ) {
                        if k_out.is_some() && v_out.is_some() {
                            return;
                        }
                        match &e.kind {
                            ExprKind::For(__fe) => { let ForExpr {
                                pat, iter, body, ..
                            } = __fe.as_ref();
                                let iter_is_map = is_var_path(iter, name)
                                    || matches!(
                                        &iter.kind,
                                        ExprKind::MethodCall(__mc)
                                            if { let MethodCallExpr { receiver, method, args, .. } = __mc.as_ref(); method == "into_iter"
                                                && args.is_empty()
                                                && is_var_path(receiver, name) });
                                if iter_is_map
                                    && let PatKind::Tuple { elems, .. } = &pat.kind
                                    && elems.len() == 2
                                {
                                    if k_out.is_none()
                                        && let PatKind::Ident {
                                            name: kn,
                                            subpat: None,
                                            ..
                                        } = &elems[0].kind
                                    {
                                        let prev_tgid = this.hint_target_gid.take();
                                        *k_out = this
                                            .scan_stmts_for_var_hint(
                                                kn,
                                                &body.stmts,
                                                body.tail.as_deref(),
                                                None,
                                            )
                                            .filter(|&t| !this.sema.types.is_unsized(t));
                                        this.hint_target_gid = prev_tgid;
                                    }
                                    if v_out.is_none()
                                        && let PatKind::Ident {
                                            name: vn,
                                            subpat: None,
                                            ..
                                        } = &elems[1].kind
                                    {
                                        let prev_tgid = this.hint_target_gid.take();
                                        *v_out = this
                                            .scan_stmts_for_var_hint(
                                                vn,
                                                &body.stmts,
                                                body.tail.as_deref(),
                                                None,
                                            )
                                            .filter(|&t| !this.sema.types.is_unsized(t));
                                        this.hint_target_gid = prev_tgid;
                                    }
                                } else if !pat_binds_name(pat, name) {
                                    scan_for_map_kv(
                                        this,
                                        name,
                                        &body.stmts,
                                        body.tail.as_deref(),
                                        k_out,
                                        v_out,
                                    );
                                }
                            }
                            ExprKind::Block { block, .. }
                            | ExprKind::Loop { body: block, .. } => {
                                scan_for_map_kv(
                                    this,
                                    name,
                                    &block.stmts,
                                    block.tail.as_deref(),
                                    k_out,
                                    v_out,
                                );
                            }
                            ExprKind::While(__wh) => { let WhileExpr { body: block, .. } = __wh.as_ref(); scan_for_map_kv(
                                    this,
                                    name,
                                    &block.stmts,
                                    block.tail.as_deref(),
                                    k_out,
                                    v_out,
                                ); }
                            ExprKind::WhileLet(__wl) => { let WhileLetExpr { body: block, .. } = __wl.as_ref(); scan_for_map_kv(
                                    this,
                                    name,
                                    &block.stmts,
                                    block.tail.as_deref(),
                                    k_out,
                                    v_out,
                                ); }
                            ExprKind::If {
                                then_blk,
                                else_expr,
                                ..
                            } => {
                                scan_for_map_kv(
                                    this,
                                    name,
                                    &then_blk.stmts,
                                    then_blk.tail.as_deref(),
                                    k_out,
                                    v_out,
                                );
                                if let Some(ee) = else_expr {
                                    visit_expr(this, name, ee, k_out, v_out);
                                }
                            }
                            ExprKind::IfLet(__il) => { let IfLetExpr {
                                then_blk,
                                else_expr,
                                ..
                            } = __il.as_ref(); scan_for_map_kv(
                                    this,
                                    name,
                                    &then_blk.stmts,
                                    then_blk.tail.as_deref(),
                                    k_out,
                                    v_out,
                                );
                                if let Some(ee) = else_expr {
                                    visit_expr(this, name, ee, k_out, v_out);
                                } }
                            _ => {}
                        }
                    }
                    for st in stmts {
                        match &st.kind {
                            StmtKind::Expr { expr, .. } => {
                                visit_expr(this, name, expr, k_out, v_out);
                            }
                            StmtKind::Let(__ls) => { let LetStmt { pat, init, .. } = __ls.as_ref();
                                if let Some(ie) = init {
                                    visit_expr(this, name, ie, k_out, v_out);
                                }
                                if pat_binds_name(pat, name) {
                                    return;
                                }
                            }
                            _ => {}
                        }
                        if k_out.is_some() && v_out.is_some() {
                            return;
                        }
                    }
                    if let Some(t) = tail {
                        visit_expr(this, name, t, k_out, v_out);
                    }
                }
                let mut k_ty = self.scan_stmts_for_single_method_arg(
                    name,
                    "insert",
                    2,
                    0,
                    rem_stmts,
                    tail,
                    default_nums,
                );
                let mut v_ty = self.scan_stmts_for_single_method_arg(
                    name,
                    "insert",
                    2,
                    1,
                    rem_stmts,
                    tail,
                    default_nums,
                );
                if k_ty.is_none() || v_ty.is_none() {
                    scan_for_map_kv(self, name, rem_stmts, tail, &mut k_ty, &mut v_ty);
                }
                if let Some(kt) = k_ty
                    && v_ty.is_none()
                {
                    // `map.insert(k, Coll::default())` paired with
                    // `map.get_mut(...).unwrap().insert(elem)` / `.push(elem)`.
                    fn find_insert_val_ctor(
                        this: &mut BodyChecker<'_>,
                        var: &str,
                        e: &Expr,
                    ) -> Option<GenericTypeId> {
                        match &e.kind {
                            ExprKind::MethodCall(__mc) => { let MethodCallExpr {
                                receiver,
                                method,
                                args,
                                ..
                            } = __mc.as_ref();
                                if method == "insert"
                                    && args.len() == 2
                                    && is_var_path(receiver, var)
                                    && let Some(cgid) = this.extract_unannotated_ctor_gid(&args[1])
                                {
                                    return Some(cgid);
                                }
                                find_insert_val_ctor(this, var, receiver).or_else(|| {
                                    args.iter().find_map(|a| find_insert_val_ctor(this, var, a))
                                })
                            }
                            ExprKind::Block { block: b, .. }
                            | ExprKind::Loop { body: b, .. } => {
                                find_insert_val_ctor_stmts(this, var, &b.stmts, b.tail.as_deref())
                            }
                            ExprKind::While(__wh) => { let WhileExpr { body: b, .. } = __wh.as_ref(); find_insert_val_ctor_stmts(this, var, &b.stmts, b.tail.as_deref()) }
                            ExprKind::WhileLet(__wl) => { let WhileLetExpr { body: b, .. } = __wl.as_ref(); find_insert_val_ctor_stmts(this, var, &b.stmts, b.tail.as_deref()) }
                            ExprKind::For(__fe) => { let ForExpr { body: b, .. } = __fe.as_ref(); find_insert_val_ctor_stmts(this, var, &b.stmts, b.tail.as_deref()) }
                            ExprKind::If {
                                then_blk,
                                else_expr,
                                ..
                            } => find_insert_val_ctor_stmts(
                                this,
                                var,
                                &then_blk.stmts,
                                then_blk.tail.as_deref(),
                            )
                            .or_else(|| {
                                else_expr
                                    .as_deref()
                                    .and_then(|el| find_insert_val_ctor(this, var, el))
                            }),
                            ExprKind::IfLet(__il) => { let IfLetExpr {
                                then_blk,
                                else_expr,
                                ..
                            } = __il.as_ref(); find_insert_val_ctor_stmts(
                                this,
                                var,
                                &then_blk.stmts,
                                then_blk.tail.as_deref(),
                            )
                            .or_else(|| {
                                else_expr
                                    .as_deref()
                                    .and_then(|el| find_insert_val_ctor(this, var, el))
                            }) },
                            ExprKind::Match { arms, .. } => arms
                                .iter()
                                .find_map(|a| find_insert_val_ctor(this, var, &a.body)),
                            _ => None,
                        }
                    }
                    fn find_insert_val_ctor_stmts(
                        this: &mut BodyChecker<'_>,
                        var: &str,
                        stmts: &[Stmt],
                        tail: Option<&Expr>,
                    ) -> Option<GenericTypeId> {
                        for st in stmts {
                            match &st.kind {
                                StmtKind::Expr { expr, .. } => {
                                    if let Some(g) = find_insert_val_ctor(this, var, expr) {
                                        return Some(g);
                                    }
                                }
                                StmtKind::Let(__ls) if let LetStmt {
                                    pat,
                                    init: Some(ie),
                                    ..
                                } = __ls.as_ref() => {
                                    if let Some(g) = find_insert_val_ctor(this, var, ie) {
                                        return Some(g);
                                    }
                                    if pat_binds_name(pat, var) {
                                        return None;
                                    }
                                }
                                StmtKind::Let(__ls) if let LetStmt { pat, .. } = __ls.as_ref() && pat_binds_name(pat, var) => {
                                    return None;
                                }
                                _ => {}
                            }
                        }
                        tail.and_then(|t| find_insert_val_ctor(this, var, t))
                    }
                    fn find_get_mut_elem_ty(
                        this: &mut BodyChecker<'_>,
                        var: &str,
                        e: &Expr,
                        default_nums: bool,
                    ) -> Option<TypeId> {
                        match &e.kind {
                            ExprKind::MethodCall(__mc) => { let MethodCallExpr {
                                receiver,
                                method,
                                args,
                                ..
                            } = __mc.as_ref();
                                if matches!(method.as_str(), "insert" | "push")
                                    && args.len() == 1
                                    && let ExprKind::MethodCall(__mc) = &receiver.kind && let MethodCallExpr {
                                        receiver: ur,
                                        method: um,
                                        ..
                                    } = __mc.as_ref()
                                    && matches!(um.as_str(), "unwrap" | "expect")
                                    && let ExprKind::MethodCall(__mc) = &ur.kind && let MethodCallExpr {
                                        receiver: gr,
                                        method: gm,
                                        ..
                                    } = __mc.as_ref()
                                    && gm == "get_mut"
                                    && is_var_path(gr, var)
                                    && let Some(et) =
                                        this.quick_infer_expr_ty_ex(&args[0], default_nums)
                                    && !this.sema.types.is_unsized(et)
                                {
                                    return Some(et);
                                }
                                find_get_mut_elem_ty(this, var, receiver, default_nums).or_else(
                                    || {
                                        args.iter().find_map(|a| {
                                            find_get_mut_elem_ty(this, var, a, default_nums)
                                        })
                                    },
                                )
                            }
                            ExprKind::For(__fe) => { let ForExpr {
                                pat, iter, body, ..
                            } = __fe.as_ref();
                                let mark = this.hint_env.len();
                                if let Some(it) = this.infer_for_iter_elem_ty(iter, default_nums) {
                                    this.push_pat_hint_bindings(pat, it, var);
                                } else {
                                    this.push_pat_shadow_none(pat, var);
                                }
                                let r = find_get_mut_elem_ty_stmts(
                                    this,
                                    var,
                                    &body.stmts,
                                    body.tail.as_deref(),
                                    default_nums,
                                );
                                this.hint_env.truncate(mark);
                                r
                            }
                            ExprKind::IfLet(__il) => { let IfLetExpr {
                                pat,
                                scrutinee,
                                then_blk,
                                else_expr,
                            } = __il.as_ref();
                                let mark = this.hint_env.len();
                                if let Some(st) =
                                    this.quick_infer_expr_ty_ex(scrutinee, default_nums)
                                {
                                    this.push_pat_hint_bindings(pat, st, var);
                                } else {
                                    this.push_pat_shadow_none(pat, var);
                                }
                                let r = find_get_mut_elem_ty_stmts(
                                    this,
                                    var,
                                    &then_blk.stmts,
                                    then_blk.tail.as_deref(),
                                    default_nums,
                                );
                                this.hint_env.truncate(mark);
                                r.or_else(|| {
                                    else_expr.as_deref().and_then(|el| {
                                        find_get_mut_elem_ty(this, var, el, default_nums)
                                    })
                                })
                            }
                            ExprKind::If {
                                then_blk,
                                else_expr,
                                ..
                            } => find_get_mut_elem_ty_stmts(
                                this,
                                var,
                                &then_blk.stmts,
                                then_blk.tail.as_deref(),
                                default_nums,
                            )
                            .or_else(|| {
                                else_expr.as_deref().and_then(|el| {
                                    find_get_mut_elem_ty(this, var, el, default_nums)
                                })
                            }),
                            ExprKind::Block { block: b, .. }
                            | ExprKind::Loop { body: b, .. } => find_get_mut_elem_ty_stmts(
                                this,
                                var,
                                &b.stmts,
                                b.tail.as_deref(),
                                default_nums,
                            ),
                            ExprKind::While(__wh) => { let WhileExpr { body: b, .. } = __wh.as_ref(); find_get_mut_elem_ty_stmts(
                                this,
                                var,
                                &b.stmts,
                                b.tail.as_deref(),
                                default_nums,
                            ) },
                            ExprKind::WhileLet(__wl) => { let WhileLetExpr { body: b, .. } = __wl.as_ref(); find_get_mut_elem_ty_stmts(
                                this,
                                var,
                                &b.stmts,
                                b.tail.as_deref(),
                                default_nums,
                            ) },
                            ExprKind::Match { arms, .. } => arms.iter().find_map(|a| {
                                find_get_mut_elem_ty(this, var, &a.body, default_nums)
                            }),
                            ExprKind::Try(i) | ExprKind::Unary { expr: i, .. } => {
                                find_get_mut_elem_ty(this, var, i, default_nums)
                            }
                            _ => None,
                        }
                    }
                    fn find_get_mut_elem_ty_stmts(
                        this: &mut BodyChecker<'_>,
                        var: &str,
                        stmts: &[Stmt],
                        tail: Option<&Expr>,
                        default_nums: bool,
                    ) -> Option<TypeId> {
                        let mark = this.hint_env.len();
                        let mut out = None;
                        for st in stmts {
                            match &st.kind {
                                StmtKind::Expr { expr, .. } => {
                                    if let Some(et) =
                                        find_get_mut_elem_ty(this, var, expr, default_nums)
                                    {
                                        out = Some(et);
                                        break;
                                    }
                                }
                                StmtKind::Let(__ls) => { let LetStmt { pat, ty, init, .. } = __ls.as_ref();
                                    if let Some(ie) = init
                                        && let Some(et) =
                                            find_get_mut_elem_ty(this, var, ie, default_nums)
                                    {
                                        out = Some(et);
                                        break;
                                    }
                                    if pat_binds_name(pat, var) {
                                        break;
                                    }
                                    let bty = ty
                                        .as_ref()
                                        .filter(|te| !type_expr_has_infer(te))
                                        .and_then(|te| {
                                            this.sema
                                                .resolve_type(te, this.mod_id, this.self_ty)
                                                .ok()
                                        })
                                        .or_else(|| {
                                            init.as_ref().and_then(|ie| {
                                                this.quick_infer_expr_ty_ex(ie, default_nums)
                                            })
                                        });
                                    if let Some(bt) = bty {
                                        this.push_pat_hint_bindings(pat, bt, var);
                                    } else {
                                        this.push_pat_shadow_none(pat, var);
                                    }
                                }
                                _ => {}
                            }
                        }
                        if out.is_none()
                            && let Some(t) = tail
                        {
                            out = find_get_mut_elem_ty(this, var, t, default_nums);
                        }
                        this.hint_env.truncate(mark);
                        out
                    }
                    if let Some(val_ctor_gid) =
                        find_insert_val_ctor_stmts(self, name, rem_stmts, tail)
                        && let Some(elem_ty) =
                            find_get_mut_elem_ty_stmts(self, name, rem_stmts, tail, default_nums)
                        && let Some(coll_ty) =
                            self.instantiate_collect_container(val_ctor_gid, elem_ty, init.span)
                    {
                        return Some((kt, coll_ty));
                    }
                }
                if k_ty.is_none() || v_ty.is_none() {
                    fn scan_get_if_let(
                        this: &mut BodyChecker<'_>,
                        var: &str,
                        e: &Expr,
                        default_nums: bool,
                        k_ty: &mut Option<TypeId>,
                        v_ty: &mut Option<TypeId>,
                    ) {
                        if k_ty.is_some() && v_ty.is_some() {
                            return;
                        }
                        match &e.kind {
                            ExprKind::IfLet(__il) => { let IfLetExpr {
                                pat,
                                scrutinee,
                                then_blk,
                                else_expr,
                            } = __il.as_ref();
                                if let ExprKind::MethodCall(__mc) = &scrutinee.kind && let MethodCallExpr {
                                    receiver,
                                    method,
                                    args,
                                    ..
                                } = __mc.as_ref()
                                    && matches!(method.as_str(), "get" | "get_mut" | "remove")
                                    && args.len() == 1
                                    && is_var_path(receiver, var)
                                {
                                    if k_ty.is_none() {
                                        let raw_k = match &args[0].kind {
                                            ExprKind::Unary {
                                                op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                                expr,
                                            } => expr.as_ref(),
                                            _ => &args[0],
                                        };
                                        if let Some(kt) = this
                                            .quick_infer_expr_ty_ex(raw_k, default_nums)
                                            .map(|t| this.sema.types.deref_inner(t).unwrap_or(t))
                                            .filter(|&t| !this.sema.types.is_unsized(t))
                                        {
                                            *k_ty = Some(kt);
                                        }
                                    }
                                    if v_ty.is_none()
                                        && let PatKind::TupleStruct(__ts) = &pat.kind && let TupleStructPat { path, elems, .. } = __ts.as_ref()
                                        && path.last().map(String::as_str) == Some("Some")
                                        && elems.len() == 1
                                        && let PatKind::Ident {
                                            name: vname,
                                            subpat: None,
                                            ..
                                        } = &elems[0].kind
                                        && let Some(vt) = this
                                            .scan_stmts_for_var_hint(
                                                vname,
                                                &then_blk.stmts,
                                                then_blk.tail.as_deref(),
                                                None,
                                            )
                                            .map(|t| {
                                                if matches!(method.as_str(), "get" | "get_mut") {
                                                    this.sema.types.deref_inner(t).unwrap_or(t)
                                                } else {
                                                    t
                                                }
                                            })
                                            .filter(|&t| !this.sema.types.is_unsized(t))
                                    {
                                        *v_ty = Some(vt);
                                    }
                                }
                                let mark = this.hint_env.len();
                                if let Some(st) =
                                    this.quick_infer_expr_ty_ex(scrutinee, default_nums)
                                {
                                    this.push_pat_hint_bindings(pat, st, var);
                                } else {
                                    this.push_pat_shadow_none(pat, var);
                                }
                                scan_get_if_let_stmts(
                                    this,
                                    var,
                                    &then_blk.stmts,
                                    then_blk.tail.as_deref(),
                                    default_nums,
                                    k_ty,
                                    v_ty,
                                );
                                this.hint_env.truncate(mark);
                                if let Some(el) = else_expr {
                                    scan_get_if_let(this, var, el, default_nums, k_ty, v_ty);
                                }
                            }
                            ExprKind::MethodCall(__mc) => { let MethodCallExpr {
                                receiver,
                                method,
                                args,
                                ..
                            } = __mc.as_ref();
                                scan_get_if_let(this, var, receiver, default_nums, k_ty, v_ty);
                                let iter_elem = matches!(
                                    method.as_str(),
                                    "map"
                                        | "for_each"
                                        | "filter"
                                        | "filter_map"
                                        | "flat_map"
                                        | "any"
                                        | "all"
                                        | "find"
                                        | "find_map"
                                )
                                .then(|| this.infer_for_iter_elem_ty(receiver, default_nums))
                                .flatten();
                                for a in args {
                                    if let ExprKind::Closure { params, body, .. } = &a.kind {
                                        let mark = this.hint_env.len();
                                        if params.len() == 1
                                            && let Some(it) = iter_elem
                                        {
                                            this.push_pat_hint_bindings(&params[0].pat, it, var);
                                        }
                                        scan_get_if_let(this, var, body, default_nums, k_ty, v_ty);
                                        this.hint_env.truncate(mark);
                                    } else {
                                        scan_get_if_let(this, var, a, default_nums, k_ty, v_ty);
                                    }
                                }
                            }
                            ExprKind::Call { callee, args } => {
                                scan_get_if_let(this, var, callee, default_nums, k_ty, v_ty);
                                for a in args {
                                    scan_get_if_let(this, var, a, default_nums, k_ty, v_ty);
                                }
                            }
                            ExprKind::Block { block: b, .. }
                            | ExprKind::Loop { body: b, .. } => {
                                scan_get_if_let_stmts(
                                    this,
                                    var,
                                    &b.stmts,
                                    b.tail.as_deref(),
                                    default_nums,
                                    k_ty,
                                    v_ty,
                                );
                            }
                            ExprKind::While(__wh) => { let WhileExpr { body: b, .. } = __wh.as_ref(); scan_get_if_let_stmts(
                                    this,
                                    var,
                                    &b.stmts,
                                    b.tail.as_deref(),
                                    default_nums,
                                    k_ty,
                                    v_ty,
                                ); }
                            ExprKind::WhileLet(__wl) => { let WhileLetExpr { body: b, .. } = __wl.as_ref(); scan_get_if_let_stmts(
                                    this,
                                    var,
                                    &b.stmts,
                                    b.tail.as_deref(),
                                    default_nums,
                                    k_ty,
                                    v_ty,
                                ); }
                            ExprKind::For(__fe) => { let ForExpr {
                                pat, iter, body, ..
                            } = __fe.as_ref();
                                let mark = this.hint_env.len();
                                if let Some(it) = this.infer_for_iter_elem_ty(iter, default_nums) {
                                    this.push_pat_hint_bindings(pat, it, var);
                                }
                                scan_get_if_let_stmts(
                                    this,
                                    var,
                                    &body.stmts,
                                    body.tail.as_deref(),
                                    default_nums,
                                    k_ty,
                                    v_ty,
                                );
                                this.hint_env.truncate(mark);
                            }
                            ExprKind::If {
                                then_blk,
                                else_expr,
                                ..
                            } => {
                                scan_get_if_let_stmts(
                                    this,
                                    var,
                                    &then_blk.stmts,
                                    then_blk.tail.as_deref(),
                                    default_nums,
                                    k_ty,
                                    v_ty,
                                );
                                if let Some(el) = else_expr {
                                    scan_get_if_let(this, var, el, default_nums, k_ty, v_ty);
                                }
                            }
                            ExprKind::Match { arms, .. } => {
                                for arm in arms {
                                    scan_get_if_let(this, var, &arm.body, default_nums, k_ty, v_ty);
                                }
                            }
                            ExprKind::Closure { body, .. } => {
                                scan_get_if_let(this, var, body, default_nums, k_ty, v_ty);
                            }
                            _ => {}
                        }
                    }
                    fn scan_get_if_let_stmts(
                        this: &mut BodyChecker<'_>,
                        var: &str,
                        stmts: &[Stmt],
                        tail: Option<&Expr>,
                        default_nums: bool,
                        k_ty: &mut Option<TypeId>,
                        v_ty: &mut Option<TypeId>,
                    ) {
                        let mark = this.hint_env.len();
                        for st in stmts {
                            if k_ty.is_some() && v_ty.is_some() {
                                break;
                            }
                            match &st.kind {
                                StmtKind::Expr { expr, .. } => {
                                    scan_get_if_let(this, var, expr, default_nums, k_ty, v_ty);
                                }
                                StmtKind::Let(__ls) => { let LetStmt { pat, ty, init, .. } = __ls.as_ref();
                                    if let Some(ie) = init {
                                        scan_get_if_let(this, var, ie, default_nums, k_ty, v_ty);
                                    }
                                    let bty = ty
                                        .as_ref()
                                        .filter(|te| !type_expr_has_infer(te))
                                        .and_then(|te| {
                                            this.sema
                                                .resolve_type(te, this.mod_id, this.self_ty)
                                                .ok()
                                        })
                                        .or_else(|| {
                                            init.as_ref().and_then(|ie| {
                                                this.quick_infer_expr_ty_ex(ie, default_nums)
                                            })
                                        });
                                    if let Some(bt) = bty {
                                        this.push_pat_hint_bindings(pat, bt, var);
                                    } else {
                                        this.push_pat_shadow_none(pat, var);
                                    }
                                }
                                _ => {}
                            }
                        }
                        if (k_ty.is_none() || v_ty.is_none())
                            && let Some(t) = tail
                        {
                            scan_get_if_let(this, var, t, default_nums, k_ty, v_ty);
                        }
                        this.hint_env.truncate(mark);
                    }
                    scan_get_if_let_stmts(
                        self,
                        name,
                        rem_stmts,
                        tail,
                        default_nums,
                        &mut k_ty,
                        &mut v_ty,
                    );
                }
                Some((k_ty?, v_ty?))
            })?;
        if raw_gid != gid
            && raw_arity == 2
            && let Ok(t) = self.sema.instantiate_generic_type_mono(
                raw_gid,
                vec![MonoArg::Type(kv.0), MonoArg::Type(kv.1)],
                init.span,
            )
        {
            return Some(t);
        }
        let mut margs = vec![MonoArg::Type(kv.0), MonoArg::Type(kv.1)];
        let g_params = self.sema.generic_types[gid.0 as usize].generics.clone();
        let g_mod = self.sema.generic_types[gid.0 as usize].mod_id;
        let explicit_hasher_ty = if matches!(ctor, "with_hasher" | "with_capacity_and_hasher")
            && let Some(harg) = call_args.last()
        {
            self.quick_infer_expr_ty_ex(harg, default_nums)
        } else {
            None
        };
        for (idx, gp) in g_params.iter().enumerate().skip(2) {
            let def_ty = if idx == 2 && explicit_hasher_ty.is_some() {
                explicit_hasher_ty
            } else {
                match gp {
                    GenericParam::Type(__tp)
                        if let TypeGenericParam {
                            default: Some(d), ..
                        } = __tp.as_ref() =>
                    {
                        self.sema.resolve_type(d, g_mod, None).ok()
                    }
                    _ => None,
                }
                .or_else(|| {
                    if idx == 2 {
                        self.sema.resolve_type_path(
                            &[
                                String::new(),
                                String::from("core"),
                                String::from("hash"),
                                String::from("RandomState"),
                            ],
                            self.mod_id,
                            None,
                        )
                    } else {
                        None
                    }
                })
            }?;
            margs.push(MonoArg::Type(def_ty));
        }
        self.sema
            .instantiate_generic_type_mono(gid, margs, init.span)
            .ok()
    }
}
