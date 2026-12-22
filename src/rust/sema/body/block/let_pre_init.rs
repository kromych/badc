//! Pre-initializer `let` inference passes (closures, try/Result, async, and subscriber hints).

use super::*;

impl<'a> BodyChecker<'a> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn apply_let_pre_init_hints(
        &mut self,
        pat: &Pat,
        init: &Option<Expr>,
        block: &Block,
        stmt_idx: usize,
        expected: Option<TypeId>,
        ann_ty: Option<TypeId>,
        mut hint_ty: Option<TypeId>,
        mut set_prov_try: bool,
    ) -> (Option<TypeId>, bool) {
        let st = &block.stmts[stmt_idx];
        if self.provisional_result_err.is_none()
            && let Some(ie) = init
            && let ExprKind::Call { callee, args } = &ie.kind
            && args.len() == 1
            && let ExprKind::Path { segs, .. } = &callee.kind
            && segs.last().map(String::as_str) == Some("maybe_done")
        {
            let err_from_ty = |this: &Self, ty: TypeId| -> Option<TypeId> {
                if let TypeKind::Enum(et) = this.sema.types.get(ty) {
                    et.variants
                        .iter()
                        .find(|v| v.name == "Err" && v.fields.len() == 1)
                        .map(|v| v.fields[0].ty)
                } else {
                    None
                }
            };
            let inferred_err = expected
                .and_then(|et| err_from_ty(self, et))
                .or(self.try_err_hint)
                .or_else(|| {
                    let fut_tid = self.sema.core_future_trait_id()?;
                    let fut_lids: Vec<LocalId> = self
                        .scopes
                        .last()?
                        .iter()
                        .filter_map(|(vname, &lid)| vname.starts_with("_fut").then_some(lid))
                        .collect();
                    for lid in fut_lids {
                        let mut fty = self.locals[lid.0 as usize].ty;
                        if let Some((pg, pm)) = self.sema.mono_type_origin.get(&fty)
                            && Some(*pg) == self.sema.core_pin_gid()
                            && let Some(MonoArg::Type(inner_ref)) = pm.first()
                        {
                            fty = self
                                .sema
                                .types
                                .deref_inner(*inner_ref)
                                .unwrap_or(*inner_ref);
                        }
                        let maybe_fut_ty =
                            self.sema.mono_type_origin.get(&fty).and_then(|(mg, mm)| {
                                (self.sema.generic_types
                                    [self.unwrap_generic_type_alias(*mg).0 as usize]
                                    .name
                                    == "MaybeDone")
                                    .then(|| match mm.first() {
                                        Some(MonoArg::Type(ft)) => Some(*ft),
                                        _ => None,
                                    })
                                    .flatten()
                            });
                        if let Some(fut_ty) = maybe_fut_ty
                            && let Some(out_ty) = self
                                .sema
                                .async_futures
                                .get(&fut_ty)
                                .map(|af| af.output_ty)
                                .or_else(|| {
                                    self.sema
                                        .resolve_assoc_type(fut_ty, Some(fut_tid), "Output")
                                })
                            && let Some(et) = err_from_ty(self, out_ty)
                        {
                            return Some(et);
                        }
                    }
                    None
                });
            if let Some(et) = inferred_err {
                self.provisional_result_err = Some(et);
                set_prov_try = true;
            }
        }
        if init
            .as_ref()
            .is_some_and(|ie| matches!(ie.kind, ExprKind::Closure { .. }))
            && (self.provisional_result_ok.is_some() || self.provisional_result_err.is_some())
        {
            self.provisional_result_ok = None;
            self.provisional_result_err = None;
            set_prov_try = true;
        }
        if ann_ty.is_none()
            && hint_ty.is_none()
            && let PatKind::TupleStruct(__ts) = &pat.kind
            && let TupleStructPat {
                path: tsp,
                elems: tse,
                ..
            } = __ts.as_ref()
            && tse.len() == 1
            && let PatKind::Ident {
                name: inner_name,
                subpat: None,
                ..
            } = &tse[0].kind
            && let Some(ie) = init
            && (self.expr_has_unbound_generic_ret(ie) || expr_needs_inference_hint(ie))
        {
            let rem = &block.stmts[stmt_idx + 1..];
            let vname = tsp.last().map(String::as_str);
            if let Some(inner_ty) =
                self.infer_local_hint(inner_name, rem, block.tail.as_deref(), expected)
                && !self.sema.types.is_unsized(inner_ty)
            {
                if vname == Some("Some")
                    && let Some(opt_gid) = self.sema.core_option_gid()
                    && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                        opt_gid,
                        vec![MonoArg::Type(inner_ty)],
                        st.span,
                    )
                {
                    hint_ty = Some(ot);
                } else if vname == Some("Ok")
                    && matches!(
                        &ie.kind,
                        ExprKind::MethodCall(__mc)
                            if { let MethodCallExpr { method, .. } = __mc.as_ref(); matches!(method.as_str(), "try_into" | "parse") })
                    && let Some(res_gid) = self.sema.core_result_gid()
                {
                    let err_ty = self
                        .sema
                        .resolve_type_path(
                            &[
                                String::new(),
                                String::from("core"),
                                String::from("array"),
                                String::from("TryFromSliceError"),
                            ],
                            self.mod_id,
                            None,
                        )
                        .unwrap_or(TY_UNIT);
                    if let Ok(rt) = self.sema.instantiate_generic_type_mono(
                        res_gid,
                        vec![MonoArg::Type(inner_ty), MonoArg::Type(err_ty)],
                        st.span,
                    ) {
                        hint_ty = Some(rt);
                    }
                }
            }
        }
        if ann_ty.is_none()
            && hint_ty.is_none()
            && let PatKind::TupleStruct(__ts) = &pat.kind
            && let TupleStructPat {
                path: tsp,
                elems: tse,
                ..
            } = __ts.as_ref()
            && tsp.last().map(String::as_str) == Some("Some")
            && tse.len() == 1
            && let PatKind::TupleStruct(__ts) = &tse[0].kind
            && let TupleStructPat {
                path: tsp2,
                elems: tse2,
                ..
            } = __ts.as_ref()
            && tsp2.last().map(String::as_str) == Some("Ok")
            && tse2.len() == 1
            && let PatKind::Ident {
                name: inner_name,
                subpat: None,
                ..
            } = &tse2[0].kind
            && let Some(ie) = init
            && (self.expr_has_unbound_generic_ret(ie) || expr_needs_inference_hint(ie))
            && let Some(opt_gid) = self.sema.core_option_gid()
            && let Some(res_gid) = self.sema.core_result_gid()
        {
            let rem = &block.stmts[stmt_idx + 1..];
            if let Some(inner_ty) =
                self.infer_local_hint(inner_name, rem, block.tail.as_deref(), expected)
                && !self.sema.types.is_unsized(inner_ty)
            {
                let err_ty = (|| {
                    let ExprKind::MethodCall(__mc) = &ie.kind else {
                        return None;
                    };
                    let MethodCallExpr {
                        method,
                        args: margs,
                        ..
                    } = __mc.as_ref();
                    if method != "map" || margs.len() != 1 {
                        return None;
                    }
                    let ExprKind::Closure { body, .. } = &margs[0].kind else {
                        return None;
                    };
                    let ExprKind::MethodCall(__mc) = &body.kind else {
                        return None;
                    };
                    let MethodCallExpr {
                        receiver: br,
                        method: bm,
                        ..
                    } = __mc.as_ref();
                    let rty_raw = self.quick_infer_expr_ty(br)?;
                    let rty = self.sema.types.deref_inner(rty_raw).unwrap_or(rty_raw);
                    let (_, imp_subst, fdecl, _, fn_mod, _) = self
                        .sema
                        .find_generic_impl_method(rty, bm)
                        .or_else(|| self.sema.find_trait_impl_method(rty, bm, None))?;
                    let ret_te = fdecl.ret.as_ref()?;
                    let (umod, exp_ret) = self.expand_type_alias_for_unify(fn_mod, ret_te.clone());
                    let TypeExprKind::Path { args: rargs, .. } = &exp_ret.kind else {
                        return None;
                    };
                    let GenericArg::Type(err_te) = rargs.get(1)? else {
                        return None;
                    };
                    self.try_resolve_under(
                        err_te,
                        umod,
                        Some(rty),
                        Some(&imp_subst),
                        &BTreeMap::new(),
                        &BTreeMap::new(),
                    )
                })()
                .unwrap_or(TY_UNIT);
                if let Ok(rt) = self.sema.instantiate_generic_type_mono(
                    res_gid,
                    vec![MonoArg::Type(inner_ty), MonoArg::Type(err_ty)],
                    st.span,
                ) && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                    opt_gid,
                    vec![MonoArg::Type(rt)],
                    st.span,
                ) {
                    hint_ty = Some(ot);
                }
            }
        }
        if ann_ty.is_none()
            && hint_ty.is_none()
            && let PatKind::TupleStruct(__ts) = &pat.kind
            && let TupleStructPat {
                path: tsp,
                elems: tse,
                ..
            } = __ts.as_ref()
            && tse.len() == 1
            && matches!(tsp.last().map(String::as_str), Some("Ok" | "Some"))
            && let PatKind::Slice(__sl) = &tse[0].kind
            && let SlicePat {
                prefix,
                rest: None,
                suffix,
            } = __sl.as_ref()
            && let Some(ie) = init.as_ref()
            && let ExprKind::Call {
                callee,
                args: cargs,
            } = &ie.kind
            && let ExprKind::Path { segs, args: __pa } = &callee.kind
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
            && let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id)
        {
            let arr_len = (prefix.len() + suffix.len()) as i128;
            let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
            if let Some(ret_te) = &tpl.decl.ret
                && let TypeExprKind::Path { args: rargs, .. } = &ret_te.kind
                && let Some(GenericArg::Type(TypeExpr {
                    kind: TypeExprKind::Array(_, len_e),
                    ..
                })) = rargs.first()
                && let ExprKind::Path { segs: lsegs, args: __pa } = &len_e.kind
                && lsegs.len() == 1
                && __pa.parent_ty_args().is_empty()
                && __pa.ty_args().is_empty()
                && tpl.decl.generics.iter().any(|gp| {
                    matches!(
                        gp,
                        GenericParam::Const(__cp) if { let ConstGenericParam { name, .. } = __cp.as_ref(); name == &lsegs[0] })
                })
            {
                let mut inf_t = BTreeMap::new();
                let mut inf_c = BTreeMap::new();
                inf_c.insert(lsegs[0].clone(), (arr_len, TY_USIZE));
                let ptes: Vec<&TypeExpr> = tpl
                    .decl
                    .params
                    .iter()
                    .filter_map(|p| match p {
                        FnParam::Typed { ty, .. } => Some(ty),
                        _ => None,
                    })
                    .collect();
                for (a, pte) in cargs.iter().zip(ptes.iter()) {
                    if let Some(at) = self.quick_infer_expr_ty(a) {
                        self.sema.unify_type_expr(
                            pte,
                            at,
                            &tpl.decl.generics,
                            &mut inf_t,
                            &mut inf_c,
                            tpl.mod_id,
                            None,
                        );
                    }
                }
                if let Some(rt) =
                    self.try_resolve_under(ret_te, tpl.mod_id, None, None, &inf_t, &inf_c)
                {
                    hint_ty = Some(rt);
                }
            }
        }
        if ann_ty.is_none()
            && hint_ty.is_none()
            && let PatKind::Tuple {
                elems: pelems,
                rest_pos: None,
            } = &pat.kind
            && pelems.len() >= 2
            && let Some(ie) = init.as_ref()
            && matches!(
                ie.kind,
                ExprKind::Match { .. }
                    | ExprKind::If { .. }
                    | ExprKind::Block { .. }
                    | ExprKind::Tuple(_)
            )
            && ast_util::expr_has_untyped_num_lit(ie)
        {
            let rem = &block.stmts[stmt_idx + 1..];
            let mut slot_tys: Vec<TypeId> = Vec::with_capacity(pelems.len());
            let mut any_int = false;
            let mut all_ok = true;
            for (slot_i, pe) in pelems.iter().enumerate() {
                let slot_ty = if let PatKind::Ident {
                    name, subpat: None, ..
                } = &pe.kind
                {
                    self.infer_local_hint(name, rem, block.tail.as_deref(), expected)
                } else {
                    None
                }
                .map(|ht| {
                    if let ExprKind::Tuple(tes) = &ie.kind
                        && tes.get(slot_i).is_some_and(is_untyped_int_expr)
                    {
                        self.sema.types.deref_inner(ht).unwrap_or(ht)
                    } else {
                        ht
                    }
                })
                .or_else(|| {
                    if let ExprKind::Match { scrutinee, .. } = &ie.kind
                        && let ExprKind::Tuple(ses) = &scrutinee.kind
                        && (slot_i == 0 || ses.len() == pelems.len())
                        && let Some(se) = ses.get(slot_i)
                    {
                        self.quick_infer_expr_ty(se)
                    } else {
                        None
                    }
                });
                if let Some(ht) = slot_ty
                    && !self.sema.types.is_unsized(ht)
                {
                    if self.sema.types.is_int(ht) || self.sema.types.is_float(ht) {
                        any_int = true;
                    }
                    slot_tys.push(ht);
                } else {
                    all_ok = false;
                    break;
                }
            }
            if all_ok && any_int {
                hint_ty = Some(self.sema.types.intern_tuple(slot_tys));
            }
        }
        if ann_ty.is_none()
            && hint_ty.is_none()
            && let PatKind::Ident {
                name: opt_var,
                subpat: None,
                ..
            } = &pat.kind
            && let Some(ie) = init.as_ref()
            && matches!(ie.kind, ExprKind::Match { .. } | ExprKind::If { .. })
            && ast_util::expr_has_untyped_num_lit(ie)
            && let Some(some_tup_es) = {
                fn find_some_tuple(e: &Expr) -> Option<&[Expr]> {
                    match &e.kind {
                        ExprKind::Call { callee, args } if args.len() == 1 => {
                            if matches!(
                                &callee.kind,
                                ExprKind::Path { segs, .. }
                                    if segs.last().map(String::as_str) == Some("Some")
                            ) && let ExprKind::Tuple(es) = &args[0].kind
                                && es.len() >= 2
                            {
                                Some(es.as_slice())
                            } else {
                                None
                            }
                        }
                        ExprKind::Block { block, .. } => {
                            block.tail.as_deref().and_then(find_some_tuple)
                        }
                        ExprKind::If {
                            then_blk,
                            else_expr,
                            ..
                        } => then_blk
                            .tail
                            .as_deref()
                            .and_then(find_some_tuple)
                            .or_else(|| else_expr.as_deref().and_then(find_some_tuple)),
                        ExprKind::Match { arms, .. } => {
                            arms.iter().find_map(|a| find_some_tuple(&a.body))
                        }
                        _ => None,
                    }
                }
                find_some_tuple(ie)
            }
            && let Some(opt_gid) = self.sema.core_option_gid()
        {
            let rem = &block.stmts[stmt_idx + 1..];
            let mut slot_tys: Vec<Option<TypeId>> = some_tup_es
                .iter()
                .map(|se| {
                    if is_untyped_int_expr(se) || is_untyped_float_expr(se) {
                        None
                    } else {
                        self.quick_infer_expr_ty_ex(se, false)
                    }
                })
                .collect();
            fn scan_opt_tuple_unwrap(
                this: &mut BodyChecker<'_>,
                opt_var: &str,
                stmts: &[Stmt],
                tail: Option<&Expr>,
                slot_tys: &mut [Option<TypeId>],
            ) {
                for (si, st) in stmts.iter().enumerate() {
                    let sub_rem = &stmts[si + 1..];
                    match &st.kind {
                        StmtKind::Let(__ls)
                            if let LetStmt {
                                pat:
                                    Pat {
                                        kind:
                                            PatKind::Tuple {
                                                elems: pelems,
                                                rest_pos: None,
                                            },
                                        ..
                                    },
                                init:
                                    Some(Expr {
                                        kind: ExprKind::MethodCall(__mc),
                                        ..
                                    }),
                                ..
                            } = __ls.as_ref()
                                && let MethodCallExpr {
                                    receiver,
                                    method,
                                    args,
                                    ..
                                } = __mc.as_ref()
                                && pelems.len() == slot_tys.len()
                                && args.is_empty()
                                && matches!(method.as_str(), "unwrap" | "expect")
                                && is_var_path(receiver, opt_var) =>
                        {
                            for (pi, pe) in pelems.iter().enumerate() {
                                if slot_tys[pi].is_none()
                                    && let PatKind::Ident {
                                        name: pn,
                                        subpat: None,
                                        ..
                                    } = &pe.kind
                                    && let Some(ht) = this.infer_local_hint(pn, sub_rem, tail, None)
                                    && !this.sema.types.is_unsized(ht)
                                {
                                    slot_tys[pi] = Some(ht);
                                }
                            }
                        }
                        StmtKind::Expr { expr, .. } => {
                            if let ExprKind::If {
                                then_blk,
                                else_expr,
                                ..
                            } = &expr.kind
                            {
                                scan_opt_tuple_unwrap(
                                    this,
                                    opt_var,
                                    &then_blk.stmts,
                                    then_blk.tail.as_deref(),
                                    slot_tys,
                                );
                                if let Some(ee) = else_expr.as_deref()
                                    && let ExprKind::Block { block: eb, .. } = &ee.kind
                                {
                                    scan_opt_tuple_unwrap(
                                        this,
                                        opt_var,
                                        &eb.stmts,
                                        eb.tail.as_deref(),
                                        slot_tys,
                                    );
                                }
                            } else if let ExprKind::IfLet(__il) = &expr.kind
                                && let IfLetExpr {
                                    pat:
                                        Pat {
                                            kind: PatKind::TupleStruct(__ts),
                                            ..
                                        },
                                    scrutinee,
                                    then_blk,
                                    ..
                                } = __il.as_ref()
                                && let TupleStructPat { path, elems, .. } = __ts.as_ref()
                                && path.last().map(String::as_str) == Some("Some")
                                && elems.len() == 1
                                && is_var_path(scrutinee, opt_var)
                                && let PatKind::Tuple {
                                    elems: pelems,
                                    rest_pos: None,
                                } = &elems[0].kind
                                && pelems.len() == slot_tys.len()
                            {
                                for (pi, pe) in pelems.iter().enumerate() {
                                    if slot_tys[pi].is_none()
                                        && let PatKind::Ident {
                                            name: pn,
                                            subpat: None,
                                            ..
                                        } = &pe.kind
                                        && let Some(ht) = this.infer_local_hint(
                                            pn,
                                            &then_blk.stmts,
                                            then_blk.tail.as_deref(),
                                            None,
                                        )
                                        && !this.sema.types.is_unsized(ht)
                                    {
                                        slot_tys[pi] = Some(ht);
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
            scan_opt_tuple_unwrap(self, opt_var, rem, block.tail.as_deref(), &mut slot_tys);
            if slot_tys.iter().all(Option::is_some) {
                let resolved: Vec<TypeId> = slot_tys.into_iter().flatten().collect();
                let tup_ty = self.sema.types.intern_tuple(resolved);
                if let Ok(ot) = self.sema.instantiate_generic_type_mono(
                    opt_gid,
                    vec![MonoArg::Type(tup_ty)],
                    st.span,
                ) {
                    hint_ty = Some(ot);
                }
            }
        }
        if ann_ty.is_none()
            && hint_ty.is_none()
            && let PatKind::Ident {
                name: arr_var,
                subpat: None,
                ..
            } = &pat.kind
            && let Some(ie) = init.as_ref()
            && let Some((es, is_ref)) = match &ie.kind {
                ExprKind::Array(es) => Some((es.as_slice(), false)),
                ExprKind::Unary {
                    op: UnaryOp::AddrOf,
                    expr: inner,
                } => match &inner.kind {
                    ExprKind::Array(es) => Some((es.as_slice(), true)),
                    _ => None,
                },
                _ => None,
            }
            && !es.is_empty()
            && ast_util::expr_has_untyped_num_lit(ie)
        {
            let rem = &block.stmts[stmt_idx + 1..];
            if let Some(arr_ty) =
                self.infer_untyped_array_table_hint(arr_var, es, rem, block.tail.as_deref())
            {
                hint_ty = Some(if is_ref {
                    self.sema.types.intern_ref(false, arr_ty)
                } else {
                    arr_ty
                });
            }
        }
        if ann_ty.is_none()
            && hint_ty.is_none()
            && let PatKind::Tuple {
                elems: pelems,
                rest_pos: None,
            } = &pat.kind
            && !pelems.is_empty()
            && let Some(ie) = init.as_ref()
            && let ExprKind::Call { callee, args } = &ie.kind
            && let ExprKind::Path { segs, args: __pa } = &callee.kind
            && segs.len() >= 2
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
            && let Some(raw_gid) = self
                .sema
                .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
        {
            let gid = self.sema.unwrap_generic_type_alias(raw_gid);
            if let Some((_, imp, fdecl, _)) = self
                .sema
                .find_generic_impl_for_type_template(gid, segs.last().unwrap())
                && let Some(ret_te) = &fdecl.ret
                && let TypeExprKind::Tuple(ret_tup) = &ret_te.kind
                && ret_tup.len() == pelems.len()
            {
                let rem = &block.stmts[stmt_idx + 1..];
                let mut all_gens = imp.block.generics.clone();
                all_gens.extend(fdecl.generics.iter().cloned());
                let mut inf_t = BTreeMap::new();
                let mut inf_c = BTreeMap::new();
                for (p, a) in fdecl.params.iter().zip(args.iter()) {
                    if let FnParam::Typed { ty: pte, .. } = p
                        && let Some(aty) = self.quick_infer_expr_ty(a)
                    {
                        self.sema.unify_type_expr(
                            pte, aty, &all_gens, &mut inf_t, &mut inf_c, imp.mod_id, None,
                        );
                    }
                }
                for (pe, rte) in pelems.iter().zip(ret_tup.iter()) {
                    if let PatKind::Ident {
                        name, subpat: None, ..
                    } = &pe.kind
                    {
                        let is_self_te = matches!(
                            &rte.kind,
                            TypeExprKind::Path { segs: rsegs, args: rargs }
                                if rsegs.len() == 1
                                    && rsegs[0] == "Self"
                                    && rargs.is_empty()
                        );
                        let elem_gid = if is_self_te {
                            Some(gid)
                        } else if let TypeExprKind::Path { segs: rsegs, .. } = &rte.kind {
                            self.sema
                                .resolve_generic_type_path(rsegs, imp.mod_id)
                                .map(|g| self.sema.unwrap_generic_type_alias(g))
                        } else {
                            None
                        };
                        let prev_tgid = self.hint_target_gid;
                        if let Some(eg) = elem_gid {
                            self.hint_target_gid = Some(eg);
                        }
                        let h_opt =
                            self.infer_local_hint(name, rem, block.tail.as_deref(), expected);
                        self.hint_target_gid = prev_tgid;
                        if let Some(h) = h_opt {
                            let eff_rte = if is_self_te { &imp.block.target } else { rte };
                            self.sema.unify_type_expr(
                                eff_rte, h, &all_gens, &mut inf_t, &mut inf_c, imp.mod_id, None,
                            );
                        }
                    }
                }
                if !inf_t.is_empty() || !inf_c.is_empty() {
                    let self_ty_opt = self.try_resolve_under(
                        &imp.block.target,
                        imp.mod_id,
                        None,
                        None,
                        &inf_t,
                        &inf_c,
                    );
                    if let Some(rt) = self.try_resolve_under(
                        ret_te,
                        imp.mod_id,
                        self_ty_opt,
                        None,
                        &inf_t,
                        &inf_c,
                    ) {
                        hint_ty = Some(rt);
                    }
                }
            }
        }
        if ann_ty.is_none()
            && hint_ty.is_none()
            && self.provisional_try_ret.is_none()
            && let PatKind::Ident {
                name, subpat: None, ..
            } = &pat.kind
            && matches!(
                self.sema.types.get(self.ret_ty),
                TypeKind::Enum(et)
                    if et.variants.iter().any(|v| v.name == "Err" && v.fields.len() == 1)
            )
        {
            let rem = &block.stmts[stmt_idx + 1..];
            let has_direct_try = rem.iter().any(|rs| {
                matches!(
                    &rs.kind,
                    StmtKind::Expr {
                        expr: Expr {
                            kind: ExprKind::Try(inner),
                            ..
                        },
                        ..
                    } if is_var_path(inner, name)
                ) || matches!(
                    &rs.kind,
                    StmtKind::Let(__ls) if matches!(__ls.as_ref(), LetStmt {
                        init: Some(Expr {
                            kind: ExprKind::Try(inner),
                            ..
                        }),
                        ..
                    } if is_var_path(inner, name)))
            }) || block.tail.as_deref().is_some_and(
                |t| matches!(&t.kind, ExprKind::Try(inner) if is_var_path(inner, name)),
            );
            if has_direct_try {
                self.provisional_try_ret = Some(self.ret_ty);
                if self.provisional_result_err.is_none()
                    && let TypeKind::Enum(et) = self.sema.types.get(self.ret_ty)
                    && let Some(ev) = et
                        .variants
                        .iter()
                        .find(|v| v.name == "Err" && v.fields.len() == 1)
                {
                    self.provisional_result_err = Some(ev.fields[0].ty);
                }
                set_prov_try = true;
            } else if self.try_err_hint.is_none()
                && let Some(Expr {
                    kind: ExprKind::StructLit(__sl),
                    ..
                }) = init.as_ref()
                && let StructLitExpr { fields, .. } = __sl.as_ref()
            {
                let is_tried_field = |e: &Expr| -> bool {
                    matches!(
                        &e.kind,
                        ExprKind::Try(inner)
                            if matches!(
                                &inner.kind,
                                ExprKind::Field {
                                    base,
                                    field: FieldName::Named(fnm),
                                } if is_var_path(base, name)
                                    && fields.iter().any(|(f, _)| f == fnm)
                            )
                    )
                };
                let has_field_try = rem.iter().any(|rs| match &rs.kind {
                    StmtKind::Expr { expr, .. } => is_tried_field(expr),
                    StmtKind::Let(__ls) if let LetStmt { init: Some(e), .. } = __ls.as_ref() => {
                        is_tried_field(e)
                    }
                    _ => false,
                }) || block.tail.as_deref().is_some_and(is_tried_field);
                if has_field_try
                    && let TypeKind::Enum(et) = self.sema.types.get(self.ret_ty)
                    && let Some(ev) = et
                        .variants
                        .iter()
                        .find(|v| v.name == "Err" && v.fields.len() == 1)
                {
                    self.try_err_hint = Some(ev.fields[0].ty);
                    set_prov_try = true;
                }
            } else if self.provisional_result_err.is_none()
                && let Some(ie) = init.as_ref()
                && let ExprKind::Call { callee, args } = &ie.kind
                && args
                    .iter()
                    .any(|a| matches!(a.kind, ExprKind::Closure { .. }))
                && let ExprKind::Path { segs, args: __pa } = &callee.kind
                && segs.len() >= 2
                && __pa.parent_ty_args().is_empty()
                && __pa.ty_args().is_empty()
                && let Some(raw_gid) = self
                    .sema
                    .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                && let TypeKind::Enum(et) = self.sema.types.get(self.ret_ty).clone()
                && let Some(ret_err_ty) = et
                    .variants
                    .iter()
                    .find(|v| v.name == "Err" && v.fields.len() == 1)
                    .map(|v| v.fields[0].ty)
                && let Some(from_tid) = self.sema.core_trait_id("convert", "From")
            {
                let gid = self.unwrap_generic_type_alias(raw_gid);
                let tried_method = rem.iter().find_map(|rs| {
                    let e = match &rs.kind {
                        StmtKind::Expr { expr, .. } => expr,
                        StmtKind::Let(__ls)
                            if let LetStmt { init: Some(e), .. } = __ls.as_ref() =>
                        {
                            e
                        }
                        _ => return None,
                    };
                    let ExprKind::Try(inner) = &e.kind else {
                        return None;
                    };
                    let ExprKind::MethodCall(__mc) = &inner.kind else {
                        return None;
                    };
                    let MethodCallExpr {
                        receiver, method, ..
                    } = __mc.as_ref();
                    is_var_path(receiver, name).then(|| method.clone())
                });
                if let Some(tmeth) = tried_method
                    && let Some((_, imp, fdecl, _)) =
                        self.sema.find_generic_impl_for_type_template(gid, &tmeth)
                    && let Some(ret_te) = &fdecl.ret
                {
                    let (umod, exp_rt) =
                        self.expand_type_alias_for_unify(imp.mod_id, ret_te.clone());
                    if let TypeExprKind::Path {
                        segs: rsegs,
                        args: rargs,
                    } = &exp_rt.kind
                        && rargs.len() == 2
                        && let GenericArg::Type(err_te) = &rargs[1]
                        && self
                            .sema
                            .resolve_generic_type_path(rsegs, umod)
                            .map(|g| self.unwrap_generic_type_alias(g))
                            == self.sema.core_result_gid()
                        && let TypeExprKind::Path {
                            segs: esegs,
                            args: eargs,
                        } = &err_te.kind
                        && !eargs.is_empty()
                        && let Some(err_gid) = self
                            .sema
                            .resolve_generic_type_path(esegs, umod)
                            .map(|g| self.unwrap_generic_type_alias(g))
                    {
                        let cands = self
                            .sema
                            .collect_trait_impl_candidates(from_tid, ret_err_ty);
                        let mut unique_src: Option<TypeId> = None;
                        let mut multi = false;
                        for ti_idx in cands {
                            let imp_mod = self.sema.trait_impls[ti_idx].mod_id;
                            let block = alloc::rc::Rc::clone(&self.sema.trait_impls[ti_idx].block);
                            let Some((_, ref targs)) = block.trait_path else {
                                continue;
                            };
                            let Some(GenericArg::Type(src_te)) = targs.first() else {
                                continue;
                            };
                            let src_matches = match &src_te.kind {
                                TypeExprKind::Path { segs: ssegs, .. } => {
                                    self.sema
                                        .resolve_generic_type_path(ssegs, imp_mod)
                                        .map(|g| self.unwrap_generic_type_alias(g))
                                        == Some(err_gid)
                                }
                                _ => false,
                            };
                            if !src_matches {
                                continue;
                            }
                            let Some(isub) = self.sema.match_impl_target(
                                &block.generics,
                                &block.target,
                                ret_err_ty,
                                imp_mod,
                            ) else {
                                continue;
                            };
                            if let Some(src_ty) = self.try_resolve_under(
                                src_te,
                                imp_mod,
                                Some(ret_err_ty),
                                Some(&isub),
                                &BTreeMap::new(),
                                &BTreeMap::new(),
                            ) {
                                if unique_src.is_some_and(|u| u != src_ty) {
                                    multi = true;
                                    break;
                                }
                                unique_src = Some(src_ty);
                            }
                        }
                        if !multi && let Some(src_ty) = unique_src {
                            let mut inf_t = BTreeMap::new();
                            let mut inf_c = BTreeMap::new();
                            self.sema.unify_type_expr(
                                err_te,
                                src_ty,
                                &imp.block.generics,
                                &mut inf_t,
                                &mut inf_c,
                                umod,
                                None,
                            );
                            if inf_t.len() == 1
                                && let Some(&inner_err) = inf_t.values().next()
                            {
                                self.provisional_result_err = Some(inner_err);
                                set_prov_try = true;
                            }
                        }
                    }
                }
            }
        }
        let is_async_or_pinned_async = |e: &Expr| -> bool {
            let mut cur = e;
            loop {
                match &cur.kind {
                    ExprKind::Async(_) => return true,
                    ExprKind::MethodCall(__mc)
                        if let MethodCallExpr {
                            receiver, method, ..
                        } = __mc.as_ref()
                            && method == "fuse" =>
                    {
                        cur = receiver
                    }
                    ExprKind::Call { callee, args }
                        if args.len() == 1
                            && matches!(
                                &callee.kind,
                                ExprKind::Path { segs, .. }
                                    if matches!(segs.last().map(String::as_str), Some("new" | "new_unchecked" | "pin"))
                            ) =>
                    {
                        cur = &args[0];
                    }
                    ExprKind::StructLit(__sl)
                        if let StructLitExpr { path, fields, .. } = __sl.as_ref()
                            && path.last().map(String::as_str) == Some("Pin")
                            && fields.len() == 1
                            && fields[0].0 == "pointer" =>
                    {
                        cur = &fields[0].1;
                    }
                    ExprKind::Unary {
                        op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                        expr,
                    } => cur = expr,
                    ExprKind::Block { block, .. }
                        if block.stmts.is_empty() && block.tail.is_some() =>
                    {
                        cur = block.tail.as_deref().unwrap();
                    }
                    _ => return false,
                }
            }
        };
        let is_fut_map_path = matches!(
            &init,
            Some(Expr {
                kind: ExprKind::MethodCall(__mc),
                ..
            }) if { let MethodCallExpr { method, args, .. } = __mc.as_ref(); method == "map"
                && args.len() == 1
                && matches!(&args[0].kind, ExprKind::Path { .. }) });
        if ann_ty.is_none()
            && hint_ty.is_none()
            && self.provisional_result_err.is_none()
            && let PatKind::Ident {
                name, subpat: None, ..
            } = &pat.kind
            && let Some(ie) = init
            && (is_async_or_pinned_async(ie) || is_fut_map_path)
            && let Some(fut_tid) = self.sema.core_future_trait_id()
        {
            fn peel_pin_var(e: &Expr) -> Option<&Expr> {
                if matches!(e.kind, ExprKind::Path { .. }) {
                    return Some(e);
                }
                if let ExprKind::Block { block, .. } = &e.kind {
                    if block.stmts.is_empty()
                        && let Some(t) = block.tail.as_deref()
                    {
                        return peel_pin_var(t);
                    }
                    for st in &block.stmts {
                        if let StmtKind::Let(__ls) = &st.kind
                            && let LetStmt { init: Some(ie), .. } = __ls.as_ref()
                            && matches!(ie.kind, ExprKind::Path { .. })
                        {
                            return Some(ie);
                        }
                    }
                }
                if let ExprKind::Call { callee, args } = &e.kind
                    && args.len() == 1
                    && matches!(
                        &callee.kind,
                        ExprKind::Path { segs, .. }
                            if matches!(segs.last().map(String::as_str), Some("new" | "new_unchecked"))
                    )
                {
                    let inner = match &args[0].kind {
                        ExprKind::Unary {
                            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                            expr,
                        } => expr.as_ref(),
                        _ => &args[0],
                    };
                    return peel_pin_var(inner);
                }
                if let ExprKind::StructLit(__sl) = &e.kind
                    && let StructLitExpr { path, fields, .. } = __sl.as_ref()
                    && path.last().map(String::as_str) == Some("Pin")
                    && fields.len() == 1
                    && fields[0].0 == "pointer"
                {
                    let inner = match &fields[0].1.kind {
                        ExprKind::Unary {
                            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                            expr,
                        } => expr.as_ref(),
                        _ => &fields[0].1,
                    };
                    return peel_pin_var(inner);
                }
                None
            }
            fn find_try_join_peer<'b>(
                e: &'b Expr,
                name: &str,
                in_or_select_match: bool,
                in_try: bool,
            ) -> Option<(&'b Expr, bool, bool)> {
                match &e.kind {
                    ExprKind::Call { callee, args } if args.len() == 2 => {
                        let fname = match &callee.kind {
                            ExprKind::Path { segs, .. } => segs.last().map(String::as_str),
                            _ => None,
                        };
                        if fname == Some("try_join") {
                            let a0 = peel_pin_var(&args[0]);
                            let a1 = peel_pin_var(&args[1]);
                            if a0.is_some_and(|x| is_var_path(x, name)) {
                                return Some((a1.unwrap_or(&args[1]), false, in_try));
                            }
                            if a1.is_some_and(|x| is_var_path(x, name)) {
                                return Some((a0.unwrap_or(&args[0]), false, in_try));
                            }
                        }
                        if in_or_select_match && fname == Some("select") {
                            let a0 = peel_pin_var(&args[0]);
                            let a1 = peel_pin_var(&args[1]);
                            if a0.is_some_and(|x| is_var_path(x, name))
                                && let Some(peer) = a1
                            {
                                return Some((peer, true, in_try));
                            }
                            if a1.is_some_and(|x| is_var_path(x, name))
                                && let Some(peer) = a0
                            {
                                return Some((peer, true, in_try));
                            }
                        }
                        args.iter()
                            .find_map(|a| find_try_join_peer(a, name, in_or_select_match, false))
                    }
                    ExprKind::Match { scrutinee, arms } => {
                        let has_either_or = arms.iter().any(|arm| {
                                            matches!(&arm.pat.kind, PatKind::Or(ps)
                                                if ps.iter().any(|p| matches!(&p.kind, PatKind::TupleStruct(__ts) if { let TupleStructPat { path, .. } = __ts.as_ref(); path.last().map(String::as_str) == Some("Left") }))
                                                    && ps.iter().any(|p| matches!(&p.kind, PatKind::TupleStruct(__ts) if { let TupleStructPat { path, .. } = __ts.as_ref(); path.last().map(String::as_str) == Some("Right") })))
                                        });
                        find_try_join_peer(scrutinee, name, has_either_or, false)
                    }
                    ExprKind::Assign { rhs, .. } => {
                        find_try_join_peer(rhs, name, in_or_select_match, false)
                    }
                    ExprKind::Try(base) => find_try_join_peer(base, name, in_or_select_match, true),
                    ExprKind::Field { base, .. } | ExprKind::Unary { expr: base, .. } => {
                        find_try_join_peer(base, name, in_or_select_match, in_try)
                    }
                    ExprKind::MethodCall(__mc) => {
                        let MethodCallExpr {
                            receiver,
                            method,
                            args,
                            ..
                        } = __mc.as_ref();
                        if matches!(method.as_str(), "try_join" | "race")
                            && args.is_empty()
                            && let ExprKind::Tuple(es) = &receiver.kind
                            && es.len() == 2
                        {
                            let same_out = method == "race";
                            let a0 = peel_pin_var(&es[0]);
                            let a1 = peel_pin_var(&es[1]);
                            if a0.is_some_and(|x| is_var_path(x, name)) {
                                return Some((a1.unwrap_or(&es[1]), same_out, in_try));
                            }
                            if a1.is_some_and(|x| is_var_path(x, name)) {
                                return Some((a0.unwrap_or(&es[0]), same_out, in_try));
                            }
                        }
                        find_try_join_peer(receiver, name, in_or_select_match, in_try).or_else(
                            || {
                                args.iter().find_map(|a| {
                                    find_try_join_peer(a, name, in_or_select_match, false)
                                })
                            },
                        )
                    }
                    _ => None,
                }
            }
            let rem = &block.stmts[stmt_idx + 1..];
            let peer_opt = rem
                .iter()
                .find_map(|rs| match &rs.kind {
                    StmtKind::Expr { expr, .. } => find_try_join_peer(expr, name, false, false),
                    StmtKind::Let(__ls) if let LetStmt { init: Some(e), .. } = __ls.as_ref() => {
                        find_try_join_peer(e, name, false, false)
                    }
                    _ => None,
                })
                .or_else(|| {
                    block
                        .tail
                        .as_deref()
                        .and_then(|t| find_try_join_peer(t, name, false, false))
                });
            if let Some((peer, is_same_out_select, is_tried_tj)) = peer_opt {
                if let Some(peer_ty) = self.quick_infer_expr_ty(peer)
                    && let Some(out_ty) =
                        self.sema
                            .resolve_assoc_type(peer_ty, Some(fut_tid), "Output")
                {
                    if is_same_out_select && self.arg_future_output.is_none() {
                        self.arg_future_output = Some(out_ty);
                        set_prov_try = true;
                    }
                    if let TypeKind::Enum(et) = self.sema.types.get(out_ty)
                        && let Some(ev) = et
                            .variants
                            .iter()
                            .find(|v| v.name == "Err" && v.fields.len() == 1)
                    {
                        self.provisional_result_err = Some(ev.fields[0].ty);
                        set_prov_try = true;
                    }
                } else if is_same_out_select
                    && self.arg_future_output.is_none()
                    && let ExprKind::Path { segs: psegs, .. } = &peer.kind
                    && psegs.len() == 1
                    && let Some(peer_init) = rem.iter().find_map(|rs| match &rs.kind {
                        StmtKind::Let(__ls)
                            if let LetStmt {
                                pat,
                                init: Some(pi),
                                ..
                            } = __ls.as_ref()
                                && matches!(
                                    &pat.kind,
                                    PatKind::Ident { name: pn, subpat: None, .. }
                                        if pn == &psegs[0]
                                ) =>
                        {
                            Some(pi)
                        }
                        _ => None,
                    })
                    && let ExprKind::MethodCall(__mc) = &ie.kind
                    && let MethodCallExpr {
                        receiver: cur_r,
                        method: cur_m,
                        args: cur_a,
                        ..
                    } = __mc.as_ref()
                    && cur_m == "map"
                    && cur_a.len() == 1
                    && let ExprKind::Path {
                        segs: cur_vs,
                        args: __pa,
                    } = &cur_a[0].kind
                    && __pa.parent_ty_args().is_empty()
                    && __pa.ty_args().is_empty()
                    && let ExprKind::MethodCall(__mc) = &peer_init.kind
                    && let MethodCallExpr {
                        receiver: peer_r,
                        method: peer_m,
                        args: peer_a,
                        ..
                    } = __mc.as_ref()
                    && peer_m == "map"
                    && peer_a.len() == 1
                    && let ExprKind::Path {
                        segs: peer_vs,
                        args: __pa,
                    } = &peer_a[0].kind
                    && __pa.parent_ty_args().is_empty()
                    && __pa.ty_args().is_empty()
                    && let Some((g1, v1_idx)) = self
                        .sema
                        .resolve_generic_enum_variant_path(cur_vs, self.mod_id)
                    && let Some((g2, v2_idx)) = self
                        .sema
                        .resolve_generic_enum_variant_path(peer_vs, self.mod_id)
                    && g1 == g2
                    && let Some(cur_rty) = self.quick_infer_expr_ty(cur_r)
                    && let Some(cur_out) =
                        self.sema
                            .resolve_assoc_type(cur_rty, Some(fut_tid), "Output")
                    && let Some(peer_rty) = self.quick_infer_expr_ty(peer_r)
                    && let Some(peer_out) =
                        self.sema
                            .resolve_assoc_type(peer_rty, Some(fut_tid), "Output")
                {
                    let gtpl = self.sema.generic_types[g1.0 as usize].clone();
                    if let crate::rust::sema::generics::GenericTypeKind::Enum(ref ed) = gtpl.kind {
                        let mut inf_t = BTreeMap::new();
                        let mut inf_c = BTreeMap::new();
                        for (v_idx, out_t) in [(v1_idx, cur_out), (v2_idx, peer_out)] {
                            if let Some(v) = ed.variants.get(v_idx)
                                && let StructKind::Tuple(ref ftes) = v.kind
                                && ftes.len() == 1
                            {
                                self.sema.unify_type_expr(
                                    &ftes[0].ty,
                                    out_t,
                                    &gtpl.generics,
                                    &mut inf_t,
                                    &mut inf_c,
                                    gtpl.mod_id,
                                    None,
                                );
                            }
                        }
                        if let Ok((_, margs)) = self.finalize_generic_bindings(
                            &gtpl.name,
                            &gtpl.generics,
                            &inf_t,
                            &inf_c,
                            gtpl.mod_id,
                            st.span,
                        ) && let Ok(enum_ty) =
                            self.sema.instantiate_generic_type_mono(g1, margs, st.span)
                        {
                            self.arg_future_output = Some(enum_ty);
                            set_prov_try = true;
                        }
                    }
                } else if is_tried_tj
                    && !is_same_out_select
                    && let TypeKind::Enum(ret_et) = self.sema.types.get(self.ret_ty).clone()
                    && let Some(ev) = ret_et
                        .variants
                        .iter()
                        .find(|v| v.name == "Err" && v.fields.len() == 1)
                {
                    self.provisional_result_err = Some(ev.fields[0].ty);
                    set_prov_try = true;
                }
            } else if self.provisional_result_err.is_none()
                && is_async_or_pinned_async(ie)
                && let Some(err_ty) = rem.iter().find_map(|rs| {
                    let expr = match &rs.kind {
                        StmtKind::Expr { expr, .. } => expr,
                        StmtKind::Let(__ls)
                            if let LetStmt { init: Some(e), .. } = __ls.as_ref() =>
                        {
                            e
                        }
                        _ => return None,
                    };
                    let ExprKind::IfLet(__il) = &expr.kind else {
                        return None;
                    };
                    let IfLetExpr {
                        pat: il_pat,
                        scrutinee: il_scrut,
                        then_blk,
                        ..
                    } = __il.as_ref();
                    let ExprKind::Field {
                        base,
                        field: FieldName::Named(fnm),
                    } = &il_scrut.kind
                    else {
                        return None;
                    };
                    if fnm != "await" || !is_var_path(base, name) {
                        return None;
                    }
                    let PatKind::TupleStruct(__ts) = &il_pat.kind else {
                        return None;
                    };
                    let TupleStructPat { path, elems, .. } = __ts.as_ref();
                    if path.last().map(String::as_str) != Some("Err") || elems.len() != 1 {
                        return None;
                    }
                    let PatKind::Ident {
                        name: err_var,
                        subpat: None,
                        ..
                    } = &elems[0].kind
                    else {
                        return None;
                    };
                    self.infer_local_hint(err_var, &then_blk.stmts, then_blk.tail.as_deref(), None)
                })
            {
                self.provisional_result_err = Some(err_ty);
                set_prov_try = true;
            } else if self.provisional_result_ok.is_none()
                && let Some(sel_outer) = {
                    let mut cur_e = block.tail.as_deref();
                    let mut found = None;
                    for _ in 0..4 {
                        if let Some(Expr {
                            kind: ExprKind::Block { block: b, .. },
                            ..
                        }) = cur_e
                        {
                            if matches!(
                                b.tail.as_deref(),
                                Some(Expr {
                                    kind: ExprKind::Match { scrutinee, .. },
                                    ..
                                }) if is_var_path(scrutinee, "__select_result")
                            ) {
                                found = Some(b);
                                break;
                            }
                            cur_e = b.tail.as_deref();
                        } else {
                            break;
                        }
                    }
                    found
                }
                && let Some(Expr {
                    kind:
                        ExprKind::Match {
                            scrutinee: sel_scrut,
                            arms: sel_arms,
                        },
                    ..
                }) = sel_outer.tail.as_deref()
                && is_var_path(sel_scrut, "__select_result")
                && let Some(sel_inner) = sel_outer.stmts.iter().find_map(|st| match &st.kind {
                    StmtKind::Let(__ls)
                        if let LetStmt {
                            pat:
                                Pat {
                                    kind: PatKind::Ident { name: sn, .. },
                                    ..
                                },
                            init:
                                Some(Expr {
                                    kind: ExprKind::Block { block: sb, .. },
                                    ..
                                }),
                            ..
                        } = __ls.as_ref()
                            && sn == "__select_result" =>
                    {
                        Some(sb)
                    }
                    _ => None,
                })
            {
                // Check `futures::select!` / `select_biased!` tail where `name` is
                // polled and its arm does `result?` while a peer arm has a concrete type.
                let my_vname = sel_inner
                    .stmts
                    .iter()
                    .find_map(|sst| {
                        if let StmtKind::Let(__ls) = &sst.kind
                            && let LetStmt {
                                pat:
                                    Pat {
                                        kind: PatKind::Ident { name: vn, .. },
                                        ..
                                    },
                                init: Some(fie),
                                ..
                            } = __ls.as_ref()
                            && vn.starts_with('_')
                            && !vn.starts_with("__")
                            && ast_util::expr_mentions_ident(fie, name)
                        {
                            Some(vn.clone())
                        } else {
                            None
                        }
                    })
                    .or_else(|| {
                        sel_inner.stmts.iter().find_map(|sst| {
                            if let StmtKind::Let(__ls) = &sst.kind
                                && let LetStmt {
                                    pat:
                                        Pat {
                                            kind: PatKind::Ident { name: pfn, .. },
                                            ..
                                        },
                                    init:
                                        Some(Expr {
                                            kind: ExprKind::Closure { body: pfb, .. },
                                            ..
                                        }),
                                    ..
                                } = __ls.as_ref()
                                && pfn == "__poll_fn"
                                && let ExprKind::Block { block: pb, .. } = &pfb.kind
                            {
                                pb.stmts.iter().find_map(|pst| {
                                    if let StmtKind::Let(__ls) = &pst.kind
                                        && let LetStmt {
                                            pat:
                                                Pat {
                                                    kind: PatKind::Ident { name: vn, .. },
                                                    ..
                                                },
                                            init: Some(fie),
                                            ..
                                        } = __ls.as_ref()
                                        && vn.starts_with('_')
                                        && !vn.starts_with("__")
                                        && ast_util::expr_mentions_ident(fie, name)
                                    {
                                        Some(vn.clone())
                                    } else {
                                        None
                                    }
                                })
                            } else {
                                None
                            }
                        })
                    });
                let arm_tries_res = my_vname.as_deref().is_some_and(|vn| {
                                    sel_arms.iter().any(|a| {
                                        matches!(
                                            &a.pat.kind,
                                            PatKind::TupleStruct(__ts)
                                                if { let TupleStructPat { path, elems, .. } = __ts.as_ref(); path.last().map(String::as_str) == Some(vn)
                                                    && elems.len() == 1
                                                    && matches!(
                                                        &elems[0].kind,
                                                        PatKind::Ident { name: rn, .. }
                                                            if matches!(&a.body.kind, ExprKind::Try(ti) if is_var_path(ti, rn))
                                                    ) })
                                    })
                                });
                if arm_tries_res {
                    let rmark = self.hint_env.len();
                    for rst in rem {
                        if let StmtKind::Let(__ls) = &rst.kind
                            && let LetStmt {
                                pat: rpat,
                                init: Some(rie),
                                ..
                            } = __ls.as_ref()
                            && !ast_util::pat_binds_name(rpat, name)
                            && let Some(rt) = self.quick_infer_expr_ty(rie)
                        {
                            self.push_pat_hint_bindings(rpat, rt, name);
                        }
                    }
                    let peer_arm_ty = block
                        .tail
                        .as_deref()
                        .and_then(|t| self.quick_infer_expr_ty(t));
                    self.hint_env.truncate(rmark);
                    if let Some(pt) = peer_arm_ty
                        && !self.sema.types.is_unsized(pt)
                    {
                        self.provisional_result_ok = Some(pt);
                        set_prov_try = true;
                    }
                }
            }
            if self.provisional_result_err.is_none()
                && self.arg_future_output.is_none()
                && let Some(fut_ty) =
                    self.infer_local_hint(name, rem, block.tail.as_deref(), expected)
                && matches!(self.sema.types.get(fut_ty), TypeKind::DynTrait(_))
                && let Some(out_ty) = self
                    .sema
                    .resolve_assoc_type(fut_ty, Some(fut_tid), "Output")
            {
                self.arg_future_output = Some(out_ty);
                if let TypeKind::Enum(et) = self.sema.types.get(out_ty).clone() {
                    if let Some(ev) = et
                        .variants
                        .iter()
                        .find(|v| v.name == "Err" && v.fields.len() == 1)
                    {
                        self.provisional_result_err = Some(ev.fields[0].ty);
                    }
                    if self.provisional_result_ok.is_none()
                        && let Some(ov) = et
                            .variants
                            .iter()
                            .find(|v| v.name == "Ok" && v.fields.len() == 1)
                    {
                        self.provisional_result_ok = Some(ov.fields[0].ty);
                    }
                }
                set_prov_try = true;
            }
            if self.arg_future_output.is_none() {
                fn find_method_call_with_var<'a>(
                    e: &'a Expr,
                    vname: &str,
                ) -> Option<(&'a Expr, &'a str, usize)> {
                    match &e.kind {
                        ExprKind::MethodCall(__mc) => {
                            let MethodCallExpr {
                                receiver,
                                method,
                                args,
                                ..
                            } = __mc.as_ref();
                            for (ai, a) in args.iter().enumerate() {
                                if is_var_path(a, vname) {
                                    return Some((receiver, method.as_str(), ai));
                                }
                            }
                            find_method_call_with_var(receiver, vname).or_else(|| {
                                args.iter()
                                    .find_map(|a| find_method_call_with_var(a, vname))
                            })
                        }
                        ExprKind::Block { block, .. } => block
                            .stmts
                            .iter()
                            .find_map(|s| match &s.kind {
                                StmtKind::Expr { expr, .. } => {
                                    find_method_call_with_var(expr, vname)
                                }
                                StmtKind::Let(__ls)
                                    if let LetStmt { init: Some(ie), .. } = __ls.as_ref() =>
                                {
                                    find_method_call_with_var(ie, vname)
                                }
                                _ => None,
                            })
                            .or_else(|| {
                                block
                                    .tail
                                    .as_deref()
                                    .and_then(|t| find_method_call_with_var(t, vname))
                            }),
                        _ => None,
                    }
                }
                let call_hit = rem
                    .iter()
                    .find_map(|s| match &s.kind {
                        StmtKind::Expr { expr, .. } => find_method_call_with_var(expr, name),
                        StmtKind::Let(__ls)
                            if let LetStmt { init: Some(ie), .. } = __ls.as_ref() =>
                        {
                            find_method_call_with_var(ie, name)
                        }
                        _ => None,
                    })
                    .or_else(|| {
                        block
                            .tail
                            .as_deref()
                            .and_then(|t| find_method_call_with_var(t, name))
                    });
                if let Some((mrecv, mname, arg_i)) = call_hit
                    && let Some(rty) = self.quick_infer_expr_ty(mrecv)
                {
                    let rbase = self.sema.types.deref_inner(rty).unwrap_or(rty);
                    let fdecl_mod = self
                        .sema
                        .find_generic_impl_method(rbase, mname)
                        .map(|(_, _, fd, _, fm, _)| (fd, fm));
                    if let Some((fd, fmod)) = fdecl_mod
                        && let Some(FnParam::Typed { ty: pte, .. }) = fd.params.get(arg_i + 1)
                        && let TypeExprKind::Path { segs, args: pargs } = &pte.kind
                        && segs.len() == 1
                        && pargs.is_empty()
                        && let Some(out_te) = fd.generics.iter().find_map(|gp| {
                            if let GenericParam::Type(__tp) = gp
                                && let TypeGenericParam {
                                    name: gname,
                                    assoc_bounds,
                                    ..
                                } = __tp.as_ref()
                                && *gname == segs[0]
                            {
                                assoc_bounds.iter().find_map(|(tp, an, ate)| {
                                    (tp.last().map(String::as_str) == Some("Future")
                                        && an == "Output")
                                        .then_some(ate)
                                })
                            } else {
                                None
                            }
                        })
                        && let Ok(out_ty) = self.sema.resolve_type(out_te, fmod, Some(rbase))
                    {
                        self.arg_future_output = Some(out_ty);
                        if let TypeKind::Enum(et) = self.sema.types.get(out_ty).clone() {
                            if let Some(ev) = et
                                .variants
                                .iter()
                                .find(|v| v.name == "Err" && v.fields.len() == 1)
                            {
                                self.provisional_result_err = Some(ev.fields[0].ty);
                            }
                            if self.provisional_result_ok.is_none()
                                && let Some(ov) = et
                                    .variants
                                    .iter()
                                    .find(|v| v.name == "Ok" && v.fields.len() == 1)
                            {
                                self.provisional_result_ok = Some(ov.fields[0].ty);
                            }
                        }
                        set_prov_try = true;
                    }
                }
            }
        }
        if ann_ty.is_none()
            && hint_ty.is_none()
            && self.arg_future_output.is_none()
            && let PatKind::Ident {
                name, subpat: None, ..
            } = &pat.kind
            && let Some(ie) = init
            && let Some(fut_tid) = self.sema.core_future_trait_id()
        {
            let rem = &block.stmts[stmt_idx + 1..];
            if let Some(exp_ty) = expected
                && let Some(tail_e) = block.tail.as_deref()
                && let Some(out_ty) = self
                    .sema
                    .resolve_assoc_type(exp_ty, Some(fut_tid), "Output")
                    .or_else(|| {
                        let mut cur = exp_ty;
                        for _ in 0..3 {
                            if let Some(ot) =
                                self.sema.resolve_assoc_type(cur, Some(fut_tid), "Output")
                            {
                                return Some(ot);
                            }
                            if let Some(inner) = self.sema.box_inner_ty(cur) {
                                cur = inner;
                            } else if let Some((g, ma)) = self.sema.mono_type_origin.get(&cur)
                                && Some(*g) == self.sema.core_pin_gid()
                                && let Some(MonoArg::Type(pt)) = ma.first()
                            {
                                cur = *pt;
                            } else {
                                break;
                            }
                        }
                        None
                    })
            {
                let mut cur = tail_e;
                while let ExprKind::MethodCall(__mc) = &cur.kind
                    && let MethodCallExpr {
                        receiver,
                        method,
                        args,
                        ..
                    } = __mc.as_ref()
                {
                    if args.is_empty()
                        && matches!(method.as_str(), "boxed" | "boxed_local" | "fuse" | "into")
                    {
                        cur = receiver;
                    } else {
                        break;
                    }
                }
                if let ExprKind::MethodCall(__mc) = &cur.kind
                    && let MethodCallExpr { method, args, .. } = __mc.as_ref()
                    && matches!(method.as_str(), "spawn" | "spawn_local")
                    && args.len() == 1
                    && is_var_path(&args[0], name)
                {
                    self.arg_future_output = Some(out_ty);
                    if let TypeKind::Enum(et) = self.sema.types.get(out_ty).clone() {
                        if let Some(ev) = et
                            .variants
                            .iter()
                            .find(|v| v.name == "Err" && v.fields.len() == 1)
                        {
                            self.provisional_result_err = Some(ev.fields[0].ty);
                        }
                        if self.provisional_result_ok.is_none()
                            && let Some(ov) = et
                                .variants
                                .iter()
                                .find(|v| v.name == "Ok" && v.fields.len() == 1)
                        {
                            self.provisional_result_ok = Some(ov.fields[0].ty);
                        }
                    }
                    set_prov_try = true;
                }
            }
            // `let closure = assert_async_fn_closure(async |...| { ... });`
            // followed by `block_on(closure(...))` / `one_poll(closure(...))` inside
            // a block whose outer expected/try_ok_hint supplies the future Output.
            if self.arg_future_output.is_none()
                && let ExprKind::Call { args: cargs, .. } = &ie.kind
                && cargs.iter().any(|a| {
                    matches!(
                        &a.kind,
                        ExprKind::Closure {
                            ret: None,
                            body,
                            ..
                        } if matches!(body.kind, ExprKind::Async(_))
                    )
                })
            {
                fn expr_polls_closure_call(e: &Expr, cname: &str) -> bool {
                    match &e.kind {
                        ExprKind::MethodCall(__mc) => {
                            let MethodCallExpr {
                                receiver,
                                method,
                                args,
                                ..
                            } = __mc.as_ref();
                            if matches!(method.as_str(), "block_on" | "one_poll")
                                && args.iter().any(|a| {
                                    matches!(
                                        &a.kind,
                                        ExprKind::Call { callee, .. }
                                            if is_var_path(callee, cname)
                                    )
                                })
                            {
                                return true;
                            }
                            expr_polls_closure_call(receiver, cname)
                                || args.iter().any(|a| expr_polls_closure_call(a, cname))
                        }
                        ExprKind::Call { callee, args } => {
                            if matches!(
                                &callee.kind,
                                ExprKind::Path { segs, .. }
                                    if matches!(
                                        segs.last().map(String::as_str),
                                        Some("block_on" | "one_poll")
                                    )
                            ) && args.iter().any(|a| {
                                matches!(
                                    &a.kind,
                                    ExprKind::Call { callee: c2, .. }
                                        if is_var_path(c2, cname)
                                )
                            }) {
                                return true;
                            }
                            args.iter().any(|a| expr_polls_closure_call(a, cname))
                        }
                        ExprKind::Closure { body, .. } => expr_polls_closure_call(body, cname),
                        ExprKind::If {
                            then_blk,
                            else_expr,
                            ..
                        } => {
                            then_blk
                                .tail
                                .as_deref()
                                .is_some_and(|t| expr_polls_closure_call(t, cname))
                                || else_expr
                                    .as_deref()
                                    .is_some_and(|el| expr_polls_closure_call(el, cname))
                        }
                        ExprKind::Block { block, .. } => {
                            block
                                .tail
                                .as_deref()
                                .is_some_and(|t| expr_polls_closure_call(t, cname))
                                || block.stmts.iter().any(|st| match &st.kind {
                                    StmtKind::Expr { expr, .. } => {
                                        expr_polls_closure_call(expr, cname)
                                    }
                                    _ => false,
                                })
                        }
                        _ => false,
                    }
                }
                let polls_it = block
                    .tail
                    .as_deref()
                    .is_some_and(|t| expr_polls_closure_call(t, name))
                    || rem.iter().any(|rs| match &rs.kind {
                        StmtKind::Expr { expr, .. } => expr_polls_closure_call(expr, name),
                        _ => false,
                    });
                let out_ty_opt = if polls_it {
                    self.try_ok_hint.or_else(|| {
                        expected.and_then(|et| {
                            let TypeKind::Enum(en) = self.sema.types.get(et) else {
                                return None;
                            };
                            en.variants
                                .iter()
                                .find(|v| v.name == "Ok" && v.fields.len() == 1)
                                .map(|v| v.fields[0].ty)
                        })
                    })
                } else {
                    None
                };
                if let Some(out_ty) = out_ty_opt {
                    self.arg_future_output = Some(out_ty);
                    if let TypeKind::Enum(et) = self.sema.types.get(out_ty).clone() {
                        if let Some(ev) = et
                            .variants
                            .iter()
                            .find(|v| v.name == "Err" && v.fields.len() == 1)
                        {
                            self.provisional_result_err = Some(ev.fields[0].ty);
                        }
                        if self.provisional_result_ok.is_none()
                            && let Some(ov) = et
                                .variants
                                .iter()
                                .find(|v| v.name == "Ok" && v.fields.len() == 1)
                        {
                            self.provisional_result_ok = Some(ov.fields[0].ty);
                        }
                    }
                    set_prov_try = true;
                }
            }
        }
        if ann_ty.is_none()
            && hint_ty.is_none()
            && self.layer_subscriber_hint.is_none()
            && let PatKind::Ident {
                name, subpat: None, ..
            } = &pat.kind
            && let Some(ie) = init
        {
            fn expr_contains_layer_ctor(e: &Expr) -> bool {
                let mut cur = e;
                while let ExprKind::MethodCall(__mc) = &cur.kind
                    && let MethodCallExpr { receiver, .. } = __mc.as_ref()
                {
                    cur = receiver;
                }
                if let ExprKind::Call { callee, args } = &cur.kind
                    && args.is_empty()
                    && matches!(
                        &callee.kind,
                        ExprKind::Path { segs, args: __pa }
                            if __pa.ty_args().is_empty()
                                && segs.last().map(String::as_str) == Some("layer")
                    )
                {
                    return true;
                }
                match &e.kind {
                    ExprKind::If {
                        then_blk,
                        else_expr,
                        ..
                    } => {
                        then_blk.stmts.iter().any(|s| match &s.kind {
                            StmtKind::Let(__ls)
                                if let LetStmt { init: Some(i), .. } = __ls.as_ref() =>
                            {
                                expr_contains_layer_ctor(i)
                            }
                            StmtKind::Expr { expr, .. } => expr_contains_layer_ctor(expr),
                            _ => false,
                        }) || then_blk
                            .tail
                            .as_deref()
                            .is_some_and(expr_contains_layer_ctor)
                            || else_expr.as_deref().is_some_and(expr_contains_layer_ctor)
                    }
                    ExprKind::IfLet(__il) => {
                        let IfLetExpr {
                            then_blk,
                            else_expr,
                            ..
                        } = __il.as_ref();
                        then_blk.stmts.iter().any(|s| match &s.kind {
                            StmtKind::Let(__ls)
                                if let LetStmt { init: Some(i), .. } = __ls.as_ref() =>
                            {
                                expr_contains_layer_ctor(i)
                            }
                            StmtKind::Expr { expr, .. } => expr_contains_layer_ctor(expr),
                            _ => false,
                        }) || then_blk
                            .tail
                            .as_deref()
                            .is_some_and(expr_contains_layer_ctor)
                            || else_expr.as_deref().is_some_and(expr_contains_layer_ctor)
                    }
                    ExprKind::Block { block, .. } => {
                        block.stmts.iter().any(|s| match &s.kind {
                            StmtKind::Let(__ls)
                                if let LetStmt { init: Some(i), .. } = __ls.as_ref() =>
                            {
                                expr_contains_layer_ctor(i)
                            }
                            StmtKind::Expr { expr, .. } => expr_contains_layer_ctor(expr),
                            _ => false,
                        }) || block.tail.as_deref().is_some_and(expr_contains_layer_ctor)
                    }
                    _ => false,
                }
            }
            let is_layer_ctor = expr_contains_layer_ctor(ie);
            let is_then_generic_fn = matches!(
                &ie.kind,
                ExprKind::MethodCall(__mc)
                    if { let MethodCallExpr { method, args, .. } = __mc.as_ref(); method == "then"
                        && args.len() == 1
                        && matches!(
                            &args[0].kind,
                            ExprKind::Path { segs, args: __pa }
                                if __pa.parent_ty_args().is_empty()
                                    && __pa.ty_args().is_empty()
                                    && self
                                        .sema
                                        .resolve_generic_fn_path(segs, self.mod_id)
                                        .is_some_and(|gfid| {
                                            self.sema.generic_fns[gfid.0 as usize]
                                                .decl
                                                .generics
                                                .len()
                                                == 1
                                        })
                        ) });
            if is_layer_ctor || is_then_generic_fn {
                fn find_with_recv<'b>(e: &'b Expr, var: &str) -> Option<&'b Expr> {
                    match &e.kind {
                        ExprKind::Try(inner) => find_with_recv(inner, var),
                        ExprKind::MethodCall(__mc) => {
                            let MethodCallExpr {
                                receiver,
                                method,
                                args,
                                ..
                            } = __mc.as_ref();
                            if method == "with" && args.len() == 1 && is_var_path(&args[0], var) {
                                return Some(receiver.as_ref());
                            }
                            find_with_recv(receiver, var)
                                .or_else(|| args.iter().find_map(|a| find_with_recv(a, var)))
                        }
                        ExprKind::Match { scrutinee, arms } => find_with_recv(scrutinee, var)
                            .or_else(|| arms.iter().find_map(|a| find_with_recv(&a.body, var))),
                        ExprKind::Block { block, .. } => block
                            .stmts
                            .iter()
                            .find_map(|s| match &s.kind {
                                StmtKind::Expr { expr, .. } => find_with_recv(expr, var),
                                StmtKind::Let(__ls)
                                    if let LetStmt { init: Some(i), .. } = __ls.as_ref() =>
                                {
                                    find_with_recv(i, var)
                                }
                                _ => None,
                            })
                            .or_else(|| block.tail.as_deref().and_then(|t| find_with_recv(t, var))),
                        _ => None,
                    }
                }
                fn collect_pat_names<'b>(p: &'b Pat, out: &mut Vec<&'b str>) {
                    match &p.kind {
                        PatKind::Ident { name, subpat, .. } => {
                            out.push(name.as_str());
                            if let Some(sp) = subpat {
                                collect_pat_names(sp, out);
                            }
                        }
                        PatKind::Tuple { elems, .. } => {
                            for e in elems {
                                collect_pat_names(e, out);
                            }
                        }
                        PatKind::TupleStruct(__ts) => {
                            let TupleStructPat { elems, .. } = __ts.as_ref();
                            for e in elems {
                                collect_pat_names(e, out);
                            }
                        }
                        PatKind::Ref { inner, .. } => collect_pat_names(inner, out),
                        _ => {}
                    }
                }
                let rem = &block.stmts[stmt_idx + 1..];
                let mut aliases: Vec<&str> = vec![name.as_str()];
                let mut wrecv_found: Option<&Expr> = None;
                let layer_env_mark = self.hint_env.len();
                for rs in rem {
                    match &rs.kind {
                        StmtKind::Expr { expr, .. } => {
                            if let Some(wr) = aliases.iter().find_map(|v| find_with_recv(expr, v)) {
                                wrecv_found = Some(wr);
                                break;
                            }
                        }
                        StmtKind::Let(__ls)
                            if let LetStmt {
                                pat,
                                ty: lty,
                                init: Some(e),
                                ..
                            } = __ls.as_ref() =>
                        {
                            if let Some(wr) = aliases.iter().find_map(|v| find_with_recv(e, v)) {
                                wrecv_found = Some(wr);
                                break;
                            }
                            if aliases.iter().any(|v| ast_util::expr_mentions_ident(e, v)) {
                                collect_pat_names(pat, &mut aliases);
                            }
                            let bty = lty
                                .as_ref()
                                .filter(|te| !type_expr_has_infer(te))
                                .and_then(|te| {
                                    self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                                })
                                .or_else(|| self.quick_infer_expr_ty(e));
                            if let Some(bt) = bty {
                                self.push_pat_hint_bindings(pat, bt, "");
                            }
                        }
                        _ => {}
                    }
                }
                if wrecv_found.is_none()
                    && let Some(t) = block.tail.as_deref()
                {
                    wrecv_found = aliases.iter().find_map(|v| find_with_recv(t, v));
                }
                if let Some(wrecv) = wrecv_found {
                    fn infer_with_chain_ty(this: &mut BodyChecker<'_>, e: &Expr) -> Option<TypeId> {
                        if let Some(t) = this.quick_infer_expr_ty(e) {
                            return Some(t);
                        }
                        if let ExprKind::MethodCall(__mc) = &e.kind
                            && let MethodCallExpr {
                                receiver,
                                method,
                                args,
                                ..
                            } = __mc.as_ref()
                            && method == "with"
                            && args.len() == 1
                            && let Some(rty) = infer_with_chain_ty(this, receiver)
                            && let Some(lty) = this.quick_infer_expr_ty(&args[0])
                            && let Some((_, imp_subst, fdecl, _, fn_mod, _)) =
                                this.sema.find_trait_impl_method(rty, "with", None)
                            && let Some(ret_te) = &fdecl.ret
                        {
                            let mut inf_t = BTreeMap::new();
                            let mut inf_c = BTreeMap::new();
                            if let Some(FnParam::Typed { ty: pte, .. }) = fdecl.params.get(1) {
                                this.sema.unify_type_expr(
                                    pte,
                                    lty,
                                    &fdecl.generics,
                                    &mut inf_t,
                                    &mut inf_c,
                                    fn_mod,
                                    Some(rty),
                                );
                            }
                            return this.try_resolve_under(
                                ret_te,
                                fn_mod,
                                Some(rty),
                                Some(&imp_subst),
                                &inf_t,
                                &inf_c,
                            );
                        }
                        None
                    }
                    if let Some(sub_ty) = infer_with_chain_ty(self, wrecv) {
                        self.layer_subscriber_hint = Some(sub_ty);
                        set_prov_try = true;
                    }
                }
                self.hint_env.truncate(layer_env_mark);
            }
        }

        (hint_ty, set_prov_try)
    }
}
