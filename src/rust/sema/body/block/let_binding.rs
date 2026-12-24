//! Top-level hint inference for unannotated `let ident = expr;` bindings.

use super::*;

impl<'a> BodyChecker<'a> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn infer_let_ident_hints(
        &mut self,
        name: &str,
        by_ref_mut: Option<bool>,
        ie: &Expr,
        rem: &[Stmt],
        block: &Block,
        expected: Option<TypeId>,
        partial_ann: Option<&TypeExpr>,
        block_closure_ret_hints: &BTreeMap<String, TypeId>,
        mut closure_sig_hint: ClosureSigHint,
        mut hint_ty: Option<TypeId>,
        mut iter_item_hint: Option<TypeId>,
    ) -> (ClosureSigHint, Option<TypeId>, Option<TypeId>) {
        let mut cl_ie = ie;
        while let ExprKind::Block { block: b, .. } = &cl_ie.kind {
            if b.stmts.is_empty()
                && let Some(t) = b.tail.as_deref()
            {
                cl_ie = t;
            } else {
                break;
            }
        }
        let closure_all_params_typed = match &cl_ie.kind {
            ExprKind::Closure { params, .. } => params
                .iter()
                .all(|cp| cp.ty.as_ref().is_some_and(|te| !type_expr_has_infer(te))),
            _ => false,
        };
        let closure_body_needs_hint = match &cl_ie.kind {
            ExprKind::Closure { ret, body, .. } => {
                let tail_local_needs_hint = match &body.kind {
                    ExprKind::Block { block: cb, .. } => cb.tail.as_deref().is_some_and(|t| {
                        if let ExprKind::Path { segs, args: __pa } = &t.kind
                            && segs.len() == 1
                            && __pa.parent_ty_args().is_empty()
                            && __pa.ty_args().is_empty()
                        {
                            let tname = &segs[0];
                            cb.stmts.iter().any(|s| {
                                matches!(
                                    &s.kind,
                                    StmtKind::Let(__ls)
                                        if matches!(__ls.as_ref(), LetStmt { pat, ty: None, init: Some(ini), .. } if ast_util::pat_binds_name(pat, tname)
                                            && expr_needs_inference_hint(ini)))
                            })
                        } else {
                            false
                        }
                    }),
                    _ => false,
                };
                let body_is_diverging = {
                    let mut cur = body.as_ref();
                    while let ExprKind::Block { block: b, .. } = &cur.kind {
                        if let Some(t) = b.tail.as_deref() {
                            cur = t;
                        } else if let Some(Stmt {
                            kind: StmtKind::Expr { expr, .. },
                            ..
                        }) = b.stmts.last()
                        {
                            cur = expr;
                        } else {
                            break;
                        }
                    }
                    matches!(cur.kind, ExprKind::Panic(_))
                };
                let body_is_concrete_struct = matches!(
                    &body.kind,
                    ExprKind::StructLit(__sl)
                        if { let StructLitExpr { path, ty_args, .. } = __sl.as_ref(); ty_args.is_empty()
                            && self
                                .sema
                                .resolve_type_path(path, self.mod_id, self.self_ty)
                                .is_some() });
                ret.as_ref().is_none_or(|r| type_expr_has_infer(r))
                    && !body_is_concrete_struct
                    && (expr_needs_inference_hint(body)
                        || self.expr_has_unbound_generic_ret(body)
                        || tail_local_needs_hint
                        || body_is_diverging)
            }
            _ => true,
        };
        let init_contains_untyped_closure = {
            fn has_uc(e: &Expr) -> bool {
                match &e.kind {
                    ExprKind::Closure { params, .. } => params
                        .iter()
                        .any(|cp| cp.ty.as_ref().is_none_or(type_expr_has_infer)),
                    ExprKind::Call { args, .. } => args.iter().any(has_uc),
                    ExprKind::Block { block, .. } => block.tail.as_deref().is_some_and(has_uc),
                    ExprKind::If {
                        then_blk,
                        else_expr,
                        ..
                    } => {
                        then_blk.tail.as_deref().is_some_and(has_uc)
                            || else_expr.as_deref().is_some_and(has_uc)
                    }
                    ExprKind::IfLet(__il) => {
                        let IfLetExpr {
                            then_blk,
                            else_expr,
                            ..
                        } = __il.as_ref();
                        then_blk.tail.as_deref().is_some_and(has_uc)
                            || else_expr.as_deref().is_some_and(has_uc)
                    }
                    ExprKind::Match { arms, .. } => arms.iter().any(|a| has_uc(&a.body)),
                    _ => false,
                }
            }
            has_uc(ie)
        };
        let is_callable_path = matches!(
            &ie.kind,
            ExprKind::Path { segs, args: __pa }
                if segs.len() >= 2
                    && __pa.ty_args().is_empty()
                    && self
                        .sema
                        .resolve_const_path(segs, self.mod_id, self.self_ty)
                        .is_none()
                    && !self
                        .sema
                        .resolve_type_path(&segs[..segs.len() - 1], self.mod_id, self.self_ty)
                        .is_some_and(|et| match self.sema.types.get(et) {
                            TypeKind::Enum(e) => e
                                .variants
                                .iter()
                                .any(|v| v.name == segs[segs.len() - 1] && v.fields.is_empty()),
                            _ => false,
                        })
        );
        if (expr_is_closure_like(ie) && (!closure_all_params_typed || closure_body_needs_hint))
            || init_contains_untyped_closure
            || self.expr_has_unbound_generic_ret(ie)
            || is_callable_path
            || matches!(
                &ie.kind,
                ExprKind::If { then_blk, .. }
                    if then_blk.tail.as_deref().is_some_and(|t| matches!(
                        &t.kind,
                        ExprKind::Path { segs, args: __pa }
                            if __pa.ty_args().is_empty()
                                && (segs.len() >= 2
                                    || self
                                        .sema
                                        .resolve_generic_fn_path(segs, self.mod_id)
                                        .is_some())
                    ))
            )
        {
            let prev_ckph = core::mem::take(&mut self.closure_known_param_hints);
            if let ExprKind::Closure {
                params: cparams, ..
            } = &cl_ie.kind
            {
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
            }
            let need_ret = !expr_is_closure_like(ie) || closure_body_needs_hint;
            if matches!(ie.kind, ExprKind::Closure { .. })
                && let Some((ps, ret_opt)) =
                    crate::rust::sema::infer_cx::solve_expr::solve_local_closure_sig(
                        self,
                        name,
                        ie,
                        rem,
                        block.tail.as_deref(),
                        expected,
                    )
                && !ps.is_empty()
                && (!need_ret || ret_opt.is_some())
            {
                closure_sig_hint = Some((ps, ret_opt));
            } else {
                closure_sig_hint = self.infer_closure_sig_hint_ex(
                    name,
                    rem,
                    block.tail.as_deref(),
                    expected,
                    need_ret,
                );
            }
            self.closure_known_param_hints = prev_ckph;
            if closure_sig_hint
                .as_ref()
                .is_none_or(|(_, r)| closure_body_needs_hint && r.is_none())
                && let Some(ht) = self.infer_local_hint(name, rem, block.tail.as_deref(), expected)
            {
                let sig_opt = match self.sema.types.get(ht).clone() {
                    TypeKind::FnPtr(fp) => Some((fp.params, fp.ret)),
                    TypeKind::DynTrait(dt) => dt.fn_sig.clone(),
                    _ => None,
                };
                if let Some((fp_params, fp_ret)) = sig_opt {
                    if let Some((ps, _)) = closure_sig_hint
                        && !ps.is_empty()
                    {
                        closure_sig_hint = Some((ps, Some(fp_ret)));
                    } else {
                        closure_sig_hint = Some((fp_params, Some(fp_ret)));
                    }
                }
            }
            if !closure_body_needs_hint && let Some((ps, _)) = closure_sig_hint {
                closure_sig_hint = Some((ps, None));
            }
        }
        if closure_body_needs_hint
            && closure_sig_hint.as_ref().is_none_or(|(_, r)| r.is_none())
            && expr_is_closure_like(ie)
            && let Some(&cr) = block_closure_ret_hints.get(name)
        {
            let ps = closure_sig_hint.map(|(p, _)| p).unwrap_or_default();
            closure_sig_hint = Some((ps, Some(cr)));
        }
        if closure_sig_hint.as_ref().is_none_or(|(_, r)| r.is_none())
            && let ExprKind::Closure {
                params: cparams,
                ret: None,
                body: cbody,
                ..
            } = &ie.kind
            && cparams.is_empty()
            && let Some(opt_ret) = self.infer_zero_arg_closure_opt_tuple_ret(
                name,
                cbody,
                rem,
                block.tail.as_deref(),
                ie.span,
            )
        {
            closure_sig_hint = Some((Vec::new(), Some(opt_ret)));
        }
        if closure_sig_hint.as_ref().is_none_or(|(_, r)| r.is_none())
            && let ExprKind::Closure {
                params: cparams,
                ret: None,
                ..
            } = &ie.kind
            && cparams.is_empty()
        {
            // `let f = || { ... }; let (a, (b0, b1, b2)) = join(g, f); stats.x += b0;`
            for (si, st) in rem.iter().enumerate() {
                if let StmtKind::Let(__ls) = &st.kind
                    && let LetStmt {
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
                                kind: ExprKind::Call { callee, args },
                                ..
                            }),
                        ..
                    } = __ls.as_ref()
                    && pelems.len() == args.len()
                    && matches!(
                        &callee.kind,
                        ExprKind::Path { segs, .. }
                            if segs.last().map(String::as_str) == Some("join")
                    )
                    && let Some(pos) = args.iter().position(|a| is_var_path(a, name))
                {
                    let after = &rem[si + 1..];
                    let sub_pat = &pelems[pos];
                    let join_mark = self.hint_env.len();
                    for (k, (sib_pat, sib_arg)) in pelems.iter().zip(args.iter()).enumerate() {
                        if k == pos {
                            continue;
                        }
                        let sib_ret = self.quick_infer_expr_ty(sib_arg).and_then(|t| {
                            self.sema.closures.get(&t).map(|c| c.ret).or_else(|| {
                                match self.sema.types.get(t) {
                                    TypeKind::FnPtr(fp) => Some(fp.ret),
                                    _ => None,
                                }
                            })
                        });
                        if let Some(rt) = sib_ret {
                            self.push_pat_hint_bindings(sib_pat, rt, "");
                        }
                    }
                    let inferred_ret = match &sub_pat.kind {
                        PatKind::Ident {
                            name: bname,
                            subpat: None,
                            ..
                        } => self.scan_stmts_for_var_hint(
                            bname,
                            after,
                            block.tail.as_deref(),
                            expected,
                        ),
                        PatKind::Tuple {
                            elems: sub_es,
                            rest_pos: None,
                        } if !sub_es.is_empty() => {
                            let mut elem_tys = Vec::with_capacity(sub_es.len());
                            let mut all_ok = true;
                            for sp in sub_es {
                                if let PatKind::Ident {
                                    name: bname,
                                    subpat: None,
                                    ..
                                } = &sp.kind
                                    && let Some(bt) = self.scan_stmts_for_var_hint(
                                        bname,
                                        after,
                                        block.tail.as_deref(),
                                        expected,
                                    )
                                {
                                    elem_tys.push(bt);
                                } else {
                                    all_ok = false;
                                    break;
                                }
                            }
                            all_ok.then(|| self.sema.types.intern_tuple(elem_tys))
                        }
                        _ => None,
                    };
                    self.hint_env.truncate(join_mark);
                    if let Some(rt) = inferred_ret {
                        closure_sig_hint = Some((Vec::new(), Some(rt)));
                        break;
                    }
                }
            }
        }
        if name == "__vec_val"
            && let Some(et) = expected
                .filter(|_| {
                    block
                        .tail
                        .as_deref()
                        .is_some_and(|t| is_var_path(t, "__vec_buf"))
                })
                .and_then(|t| self.sema.vec_elem_ty(t))
                .or_else(|| {
                    self.lookup_local("__vec_buf")
                        .and_then(|(_, vty)| self.sema.vec_elem_ty(vty))
                })
        {
            hint_ty = Some(et);
        } else if let ExprKind::MethodCall(__mc) = &ie.kind
            && let MethodCallExpr {
                receiver,
                method,
                ty_args,
                args,
                ..
            } = __mc.as_ref()
            && method == "into"
            && ty_args.is_empty()
            && args.is_empty()
            && let ExprKind::Path { segs, args: __pa } = &receiver.kind
            && segs.len() == 1
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
            && let Some(&into_target) = self.param_into_hints.get(&segs[0])
        {
            hint_ty = Some(into_target);
        } else if !self.expr_is_concrete_non_generic(ie)
            && (expr_needs_inference_hint(ie)
                || self.expr_has_unbound_generic_ret(ie)
                || self.expr_branches_have_unbound_generic(ie))
            || matches!(
                &ie.kind,
                ExprKind::Call { callee, .. }
                    if matches!(
                        &callee.kind,
                        ExprKind::Path { segs, args: __pa }
                            if segs.len() >= 2
                                && __pa.parent_ty_args().is_empty()
                                && __pa.ty_args().is_empty()
                                && self
                                    .sema
                                    .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                                    .is_some()
                    )
            )
            || matches!(
                &ie.kind,
                ExprKind::StructLit(__sl)
                    if { let StructLitExpr { path, ty_args, .. } = __sl.as_ref(); ty_args.is_empty()
                        && self
                            .sema
                            .resolve_generic_type_path(path, self.mod_id)
                            .is_some() })
            || matches!(&ie.kind, ExprKind::Async(__ae) if matches!(__ae.as_ref(), AsyncExpr { ret: None, .. }))
            || matches!(
                &ie.kind,
                ExprKind::Field {
                    base,
                    field: FieldName::Named(fnm),
                } if fnm == "await" && matches!(base.kind, ExprKind::Async(_))
            )
            || matches!(
                &ie.kind,
                ExprKind::Call { callee, args }
                    if args.len() == 1
                        && matches!(
                            &callee.kind,
                            ExprKind::Path { segs, args: __pa }
                                if __pa.parent_ty_args().is_empty()
                                    && __pa.ty_args().is_empty()
                                    && matches!(
                                        segs.last().map(String::as_str),
                                        Some("repeat_with" | "from_fn")
                                    )
                        )
            )
            || matches!(
                &ie.kind,
                ExprKind::Call { callee, args }
                    if args.is_empty()
                        && matches!(
                            callee.kind,
                            ExprKind::Closure { ret: None, .. }
                        )
            )
            || (!self.sema.subst_stack.is_empty()
                && matches!(
                    &ie.kind,
                    ExprKind::MethodCall(__mc)
                        if { let MethodCallExpr { method, args, .. } = __mc.as_ref(); method == "clone" && args.is_empty() }))
            || matches!(
                &ie.kind,
                ExprKind::Path { segs, args: __pa } if __pa.parent_ty_args().is_empty()
                    && __pa.ty_args().is_empty()
                    && self
                        .sema
                        .resolve_generic_fn_path(segs, self.mod_id)
                        .is_some()
            )
            || matches!(
                &ie.kind,
                ExprKind::MethodCall(__mc)
                    if { let MethodCallExpr { method, args, .. } = __mc.as_ref(); method == "unwrap_or_default" && args.is_empty() })
            || {
                if let ExprKind::MethodCall(__mc) = &ie.kind
                    && let MethodCallExpr { receiver, .. } = __mc.as_ref()
                    && let ExprKind::Path { segs, args: __pa } = &receiver.kind
                    && segs.len() == 1
                    && __pa.parent_ty_args().is_empty()
                    && __pa.ty_args().is_empty()
                {
                    self.lookup_local(&segs[0]).is_some_and(|(lid, _)| {
                        self.deferred_empty_vecs
                            .get(&lid)
                            .is_some_and(|d| d.resolved_ty.is_none())
                    })
                } else {
                    false
                }
            }
            || matches!(
                &ie.kind,
                ExprKind::MethodCall(__mc)
                    if { let MethodCallExpr { args, .. } = __mc.as_ref(); args.iter().any(|a| matches!(
                        &a.kind,
                        ExprKind::Closure { body, .. }
                            if matches!(&body.kind, ExprKind::Match { arms, .. } if arms.is_empty())
                                || matches!(&body.kind, ExprKind::Panic(_))
                    )) })
            || matches!(
                &ie.kind,
                ExprKind::ArrayRepeat { value, .. }
                    if is_untyped_int_expr(value) || is_untyped_float_expr(value)
            )
            || (matches!(
                &ie.kind,
                ExprKind::Block { block: vb, .. }
                    if vb.tail.as_deref().is_some_and(|vt| {
                        is_var_path(vt, "__v")
                            || is_var_path(vt, "__vec_lit")
                            || is_var_path(vt, "__vec_buf")
                    })
            ) && ast_util::expr_has_untyped_num_lit(ie))
            || matches!(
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
            )
            || {
                let mut cur = ie;
                loop {
                    match &cur.kind {
                        ExprKind::Block { block: b, .. }
                            if b.stmts.is_empty()
                                && let Some(t) = b.tail.as_deref() =>
                        {
                            cur = t;
                        }
                        ExprKind::Try(inner) => cur = inner,
                        _ => break,
                    }
                }
                if let ExprKind::MethodCall(__mc) = &cur.kind
                    && let MethodCallExpr {
                        receiver,
                        method,
                        ty_args,
                        ..
                    } = __mc.as_ref()
                    && ty_args.is_empty()
                    && let Some(rty_raw) = self.quick_infer_expr_ty(receiver)
                {
                    let mut rty = self.sema.types.deref_inner(rty_raw).unwrap_or(rty_raw);
                    let mut found_gim =
                        self.sema.find_generic_impl_method(rty, method).or_else(|| {
                            (!self
                                .sema
                                .inherent_methods
                                .contains_key(&(rty, method.clone())))
                            .then(|| self.sema.find_trait_impl_method(rty, method, None))
                            .flatten()
                        });
                    if found_gim.is_none()
                        && let Some(deref_tid) = self.sema.core_trait_id("ops", "Deref")
                    {
                        let mut cur_d = rty;
                        for _ in 0..4 {
                            let Some(dt) =
                                self.sema
                                    .resolve_assoc_type(cur_d, Some(deref_tid), "Target")
                            else {
                                break;
                            };
                            let dt_inner = self.sema.types.deref_inner(dt).unwrap_or(dt);
                            if dt_inner == cur_d {
                                break;
                            }
                            cur_d = dt_inner;
                            if let Some(gim) = self
                                .sema
                                .find_generic_impl_method(cur_d, method)
                                .or_else(|| {
                                    (!self
                                        .sema
                                        .inherent_methods
                                        .contains_key(&(cur_d, method.clone())))
                                    .then(|| self.sema.find_trait_impl_method(cur_d, method, None))
                                    .flatten()
                                })
                            {
                                rty = cur_d;
                                found_gim = Some(gim);
                                break;
                            }
                        }
                    }
                    let _ = rty;
                    found_gim.is_some_and(|(_, _, fdecl, ..)| {
                        fdecl.generics.iter().any(|gp| {
                            let GenericParam::Type(__tp) = gp else {
                                return false;
                            };
                            let TypeGenericParam { name: gn, .. } = __tp.as_ref();
                            !fdecl.params.iter().any(|p| match p {
                                FnParam::Typed { ty, .. } => {
                                    ast_util::type_expr_mentions_ident(ty, gn)
                                }
                                FnParam::SelfParam { .. } => false,
                            })
                        })
                    })
                } else {
                    false
                }
            }
        {
            if hint_ty.is_none()
                && let Some(inferred) =
                    crate::rust::sema::infer_cx::solve_expr::solve_local_binding_ty(
                        self,
                        name,
                        by_ref_mut,
                        ie,
                        rem,
                        block.tail.as_deref(),
                        expected,
                        partial_ann,
                        false,
                    )
            {
                return (closure_sig_hint, Some(inferred), iter_item_hint);
            }
            let init_mc = {
                let mut cur = ie;
                while let ExprKind::Block { block: b, .. } = &cur.kind {
                    if b.stmts.is_empty()
                        && let Some(t) = b.tail.as_deref()
                    {
                        cur = t;
                    } else {
                        break;
                    }
                }
                match &cur.kind {
                    ExprKind::MethodCall(__mc)
                        if let MethodCallExpr {
                            receiver: mc_recv,
                            method: mc_method,
                            ty_args: mc_targs,
                            ..
                        } = __mc.as_ref()
                            && mc_targs.is_empty() =>
                    {
                        Some((mc_recv.as_ref(), mc_method.as_str()))
                    }
                    _ => None,
                }
            };
            let assoc_chain_hint = init_mc.and_then(|(mc_recv, mc_method)| {
                self.infer_method_ret_from_next_call_assoc_bounds(
                    name,
                    mc_recv,
                    mc_method,
                    rem,
                    block.tail.as_deref(),
                    expected,
                )
            });
            if let Some(ach) = assoc_chain_hint {
                hint_ty = Some(ach);
            }
            let if_has_concrete_vec_then = matches!(
                &ie.kind,
                ExprKind::If {
                    then_blk,
                    else_expr: Some(_),
                    ..
                } if then_blk.tail.as_deref().is_some_and(|t| {
                    matches!(
                        &t.kind,
                        ExprKind::Block { block: vb, .. }
                            if vb.stmts.len() >= 2
                                && vb.tail.as_deref().is_some_and(|vt| {
                                    is_var_path(vt, "__v")
                                        || is_var_path(vt, "__vec_lit")
                                        || is_var_path(vt, "__vec_buf")
                                })
                                && vb.stmts[1..].iter().any(|st| {
                                    matches!(
                                        &st.kind,
                                        StmtKind::Expr {
                                            expr: Expr {
                                                kind: ExprKind::MethodCall(__mc),
                                                ..
                                            },
                                            ..
                                        } if { let MethodCallExpr {
                                                    method,
                                                    args,
                                                    ..
                                                } = __mc.as_ref(); method == "push"
                                            && args.len() == 1
                                            && !expr_needs_inference_hint(&args[0])
                                            && !ast_util::expr_has_untyped_num_lit(&args[0]) })
                                })
                    )
                })
            );
            let match_has_concrete_nominal_arms = if let ExprKind::Match { arms, .. } = &ie.kind
                && !arms.is_empty()
            {
                fn arm_div(e: &Expr) -> bool {
                    match &e.kind {
                        ExprKind::Return { .. }
                        | ExprKind::Break { value: None, .. }
                        | ExprKind::Continue { .. } => true,
                        ExprKind::Try(inner) => matches!(
                            &inner.kind,
                            ExprKind::Call { callee, .. }
                                if matches!(
                                    &callee.kind,
                                    ExprKind::Path { segs, .. }
                                        if segs.last().map(String::as_str) == Some("Err")
                                )
                        ),
                        ExprKind::Block { block, .. } => {
                            if let Some(t) = block.tail.as_deref() {
                                arm_div(t)
                            } else {
                                block.stmts.last().is_some_and(|st| {
                                    matches!(
                                        &st.kind,
                                        StmtKind::Expr { expr, .. }
                                            if arm_div(expr)
                                    )
                                })
                            }
                        }
                        _ => false,
                    }
                }
                let mut common_ty: Option<TypeId> = None;
                let mut all_ok = true;
                for arm in arms {
                    if arm_div(&arm.body) {
                        continue;
                    }
                    let arm_mark = self.hint_env.len();
                    self.push_pat_shadow_none(&arm.pat, "");
                    let arm_ty = self.quick_infer_expr_ty_ex(&arm.body, false);
                    self.hint_env.truncate(arm_mark);
                    if let Some(at) = arm_ty
                        && !self.sema.mono_type_origin.contains_key(&at)
                        && matches!(
                            self.sema.types.get(at),
                            TypeKind::Struct(_) | TypeKind::Enum(_)
                        )
                        && common_ty.is_none_or(|ct| ct == at)
                    {
                        common_ty = Some(at);
                    } else {
                        all_ok = false;
                        break;
                    }
                }
                all_ok && common_ty.is_some()
            } else {
                false
            };
            let direct_concrete_prim_vec = matches!(
                &ie.kind,
                ExprKind::Block { block: vb, .. }
                    if vb.stmts.len() >= 2
                        && vb.tail.as_deref().is_some_and(|vt| {
                            is_var_path(vt, "__v")
                                || is_var_path(vt, "__vec_lit")
                                || is_var_path(vt, "__vec_buf")
                        })
                        && vb.stmts[1..].iter().any(|st| {
                            matches!(
                                &st.kind,
                                StmtKind::Expr {
                                    expr: Expr {
                                        kind: ExprKind::MethodCall(__mc),
                                        ..
                                    },
                                    ..
                                } if { let MethodCallExpr {
                                            method,
                                            args,
                                            ..
                                        } = __mc.as_ref(); method == "push"
                                    && args.len() == 1
                                    && !expr_needs_inference_hint(&args[0])
                                    && !is_untyped_int_expr(&args[0])
                                    && !is_untyped_float_expr(&args[0])
                                    && self
                                        .quick_infer_expr_ty_ex(&args[0], false)
                                        .is_some_and(|et| {
                                            self.sema.types.is_int(et)
                                                || self.sema.types.is_float(et)
                                                || et == TY_BOOL
                                                || et == TY_CHAR
                                        }) })
                        })
            );
            let skip_local_hint = if_has_concrete_vec_then
                || direct_concrete_prim_vec
                || match_has_concrete_nominal_arms;
            let hint = if hint_ty.is_some() || skip_local_hint {
                None
            } else {
                let prev_tgid_ctor = self.hint_target_gid;
                let prev_idx_ty = self.hint_partial_idx_ty;
                let prev_val_ty = self.hint_partial_val_ty;
                let prev_arr_len = self.hint_partial_array_len;
                self.hint_partial_idx_ty = None;
                self.hint_partial_val_ty = None;
                self.hint_partial_array_len = None;
                if let Some(pt) = partial_ann
                    && let TypeExprKind::Path { segs, args: pa } = &pt.kind
                    && let Some(raw_g) = self.sema.resolve_generic_type_path(segs, self.mod_id)
                {
                    let gid = self.unwrap_generic_type_alias(raw_g);
                    self.hint_target_gid =
                        if self.sema.generic_types[raw_g.0 as usize].generics.len()
                            < self.sema.generic_types[gid.0 as usize].generics.len()
                        {
                            Some(raw_g)
                        } else {
                            Some(gid)
                        };
                    if let Some(GenericArg::Type(idx_te)) = pa.first() {
                        if !type_expr_has_infer(idx_te)
                            && let Ok(it) =
                                self.sema.resolve_type(idx_te, self.mod_id, self.self_ty)
                        {
                            self.hint_partial_idx_ty = Some(it);
                        } else if let TypeExprKind::Array(el_te, len_expr) = &idx_te.kind
                            && type_expr_has_infer(el_te)
                            && let Ok((cv, _)) = self.sema.eval_const_expr(
                                len_expr,
                                Some(TY_USIZE),
                                self.mod_id,
                                self.self_ty,
                            )
                            && let Some(n) = cv.as_i128()
                            && n >= 0
                        {
                            self.hint_partial_array_len = Some(n as u64);
                        }
                    }
                    if let Some(GenericArg::Type(val_te)) = pa.get(1)
                        && !type_expr_has_infer(val_te)
                        && let Ok(vt) = self.sema.resolve_type(val_te, self.mod_id, self.self_ty)
                    {
                        self.hint_partial_val_ty = Some(vt);
                    }
                }
                let r = self
                    .infer_collection_ctor_hint(
                        name,
                        ie,
                        rem,
                        block.tail.as_deref(),
                        expected,
                        false,
                    )
                    .filter(|&ht| !self.sema.types.is_unsized(ht));
                self.hint_partial_idx_ty = prev_idx_ty;
                self.hint_partial_val_ty = prev_val_ty;
                self.hint_partial_array_len = prev_arr_len;
                self.hint_target_gid = prev_tgid_ctor;
                r
            };

            let hint = self.infer_let_binding_call_seed(
                hint,
                name,
                ie,
                rem,
                block,
                expected,
                partial_ann,
                hint_ty,
                skip_local_hint,
            );
            let hint = if let Some(ht) = hint
                && let Some(pt) = partial_ann
                && let TypeExprKind::Path { segs, args: pa } = &pt.kind
                && !pa.is_empty()
                && pa
                    .iter()
                    .any(|ga| matches!(ga, GenericArg::Type(t) if !type_expr_has_infer(t)))
                && let Some(raw_g) = self.sema.resolve_generic_type_path(segs, self.mod_id)
                && let Some((og, mut margs)) = self.sema.mono_type_origin.get(&ht).cloned()
                && self.unwrap_generic_type_alias(og) == self.unwrap_generic_type_alias(raw_g)
            {
                let mut patched = false;
                let alias_param_map: Option<Vec<Option<usize>>> = if raw_g != og {
                    let rgt = &self.sema.generic_types[raw_g.0 as usize];
                    if let crate::rust::sema::generics::GenericTypeKind::Alias(TypeExpr {
                        kind: TypeExprKind::Path { args: aargs, .. },
                        ..
                    }) = &rgt.kind
                    {
                        Some(
                            rgt.generics
                                .iter()
                                .map(|gp| {
                                    let gp_name = match gp {
                                        GenericParam::Const(__cp) => {
                                            let ConstGenericParam { name, .. } = __cp.as_ref();
                                            name.as_str()
                                        }
                                        GenericParam::Type(__tp) => {
                                            let TypeGenericParam { name, .. } = __tp.as_ref();
                                            name.as_str()
                                        }
                                    };
                                    aargs.iter().position(|aa| {
                                        matches!(
                                            aa,
                                            GenericArg::Type(TypeExpr {
                                                kind: TypeExprKind::Path {
                                                    segs: s,
                                                    args: a,
                                                },
                                                ..
                                            }) if s.len() == 1
                                                && a.is_empty()
                                                && s[0] == gp_name
                                        )
                                    })
                                })
                                .collect(),
                        )
                    } else {
                        None
                    }
                } else {
                    None
                };
                for (idx, ga) in pa.iter().enumerate() {
                    let dst_idx = match &alias_param_map {
                        Some(m) => match m.get(idx).copied().flatten() {
                            Some(di) => di,
                            None => continue,
                        },
                        None => idx,
                    };
                    if let GenericArg::Type(te) = ga
                        && !type_expr_has_infer(te)
                        && dst_idx < margs.len()
                        && let Ok(explicit_t) =
                            self.sema.resolve_type(te, self.mod_id, self.self_ty)
                        && margs[dst_idx] != MonoArg::Type(explicit_t)
                    {
                        margs[dst_idx] = MonoArg::Type(explicit_t);
                        patched = true;
                    }
                }
                if patched
                    && let Ok(patched_ty) =
                        self.sema.instantiate_generic_type_mono(og, margs, ie.span)
                {
                    Some(patched_ty)
                } else {
                    hint
                }
            } else {
                hint
            };
            let hint = if hint_ty.is_none()
                && !skip_local_hint
                && let ExprKind::Tuple(es) = &ie.kind
                && es.len() >= 2
                && hint.is_none_or(|ht| {
                    !matches!(
                        self.sema.types.get(ht),
                        TypeKind::Tuple(tt) if tt.elems.len() == es.len()
                    )
                }) {
                // Infer `let mut pairs = (ArrayVec::<_, 14>::new(), ...);`
                // from downstream `pairs.0.push(val)` calls even if `pairs.extend(...)`
                // earlier produced a non-tuple `Vec<...>` hint.
                (|| -> Option<TypeId> {
                    let any_partial_ctor = es.iter().any(|e| {
                        matches!(
                            &e.kind,
                            ExprKind::Call { callee, args }
                                if args.is_empty()
                                    && matches!(
                                        &callee.kind,
                                        ExprKind::Path { args: __pa, .. }
                                            if __pa.parent_ty_args().iter().any(|ga| {
                                                matches!(
                                                    ga,
                                                    GenericArg::Type(t) if type_expr_has_infer(t)
                                                )
                                            })
                                    )
                        )
                    });
                    if !any_partial_ctor {
                        return None;
                    }
                    fn find_tuple_field_push_arg<'b>(
                        e: &'b Expr,
                        var: &str,
                        idx: usize,
                    ) -> Option<&'b Expr> {
                        match &e.kind {
                            ExprKind::MethodCall(__mc) => {
                                let MethodCallExpr {
                                    receiver,
                                    method,
                                    args,
                                    ..
                                } = __mc.as_ref();
                                if method == "push"
                                    && args.len() == 1
                                    && let ExprKind::Field {
                                        base,
                                        field: FieldName::Index(fi),
                                    } = &receiver.kind
                                    && *fi as usize == idx
                                    && is_var_path(base, var)
                                {
                                    return Some(&args[0]);
                                }
                                find_tuple_field_push_arg(receiver, var, idx).or_else(|| {
                                    args.iter()
                                        .find_map(|a| find_tuple_field_push_arg(a, var, idx))
                                })
                            }
                            ExprKind::Block { block, .. } | ExprKind::Loop { body: block, .. } => {
                                find_tuple_field_push_in_stmts(
                                    &block.stmts,
                                    block.tail.as_deref(),
                                    var,
                                    idx,
                                )
                            }
                            ExprKind::While(__wh) => {
                                let WhileExpr { body: block, .. } = __wh.as_ref();
                                find_tuple_field_push_in_stmts(
                                    &block.stmts,
                                    block.tail.as_deref(),
                                    var,
                                    idx,
                                )
                            }
                            ExprKind::WhileLet(__wl) => {
                                let WhileLetExpr { body: block, .. } = __wl.as_ref();
                                find_tuple_field_push_in_stmts(
                                    &block.stmts,
                                    block.tail.as_deref(),
                                    var,
                                    idx,
                                )
                            }
                            ExprKind::For(__fe) => {
                                let ForExpr { body: block, .. } = __fe.as_ref();
                                find_tuple_field_push_in_stmts(
                                    &block.stmts,
                                    block.tail.as_deref(),
                                    var,
                                    idx,
                                )
                            }
                            ExprKind::If {
                                cond,
                                then_blk,
                                else_expr,
                            } => find_tuple_field_push_arg(cond, var, idx)
                                .or_else(|| {
                                    find_tuple_field_push_in_stmts(
                                        &then_blk.stmts,
                                        then_blk.tail.as_deref(),
                                        var,
                                        idx,
                                    )
                                })
                                .or_else(|| {
                                    else_expr
                                        .as_deref()
                                        .and_then(|ee| find_tuple_field_push_arg(ee, var, idx))
                                }),
                            ExprKind::IfLet(__il) => {
                                let IfLetExpr {
                                    scrutinee,
                                    then_blk,
                                    else_expr,
                                    ..
                                } = __il.as_ref();
                                find_tuple_field_push_arg(scrutinee, var, idx)
                                    .or_else(|| {
                                        find_tuple_field_push_in_stmts(
                                            &then_blk.stmts,
                                            then_blk.tail.as_deref(),
                                            var,
                                            idx,
                                        )
                                    })
                                    .or_else(|| {
                                        else_expr
                                            .as_deref()
                                            .and_then(|ee| find_tuple_field_push_arg(ee, var, idx))
                                    })
                            }
                            ExprKind::Match { scrutinee, arms } => {
                                find_tuple_field_push_arg(scrutinee, var, idx).or_else(|| {
                                    arms.iter()
                                        .find_map(|a| find_tuple_field_push_arg(&a.body, var, idx))
                                })
                            }
                            _ => None,
                        }
                    }
                    fn find_tuple_field_push_in_stmts<'b>(
                        stmts: &'b [Stmt],
                        tail: Option<&'b Expr>,
                        var: &str,
                        idx: usize,
                    ) -> Option<&'b Expr> {
                        stmts
                            .iter()
                            .find_map(|s| match &s.kind {
                                StmtKind::Expr { expr, .. } => {
                                    find_tuple_field_push_arg(expr, var, idx)
                                }
                                StmtKind::Let(__ls)
                                    if let LetStmt { init: Some(i), .. } = __ls.as_ref() =>
                                {
                                    find_tuple_field_push_arg(i, var, idx)
                                }
                                _ => None,
                            })
                            .or_else(|| tail.and_then(|t| find_tuple_field_push_arg(t, var, idx)))
                    }
                    let mut slot_tys = Vec::with_capacity(es.len());
                    for (j, ej) in es.iter().enumerate() {
                        if let ExprKind::Call { callee, args } = &ej.kind
                            && args.is_empty()
                            && let ExprKind::Path { segs, args: __pa } = &callee.kind
                            && segs.len() >= 2
                            && !__pa.parent_ty_args().is_empty()
                            && let Some(gid) = self
                                .sema
                                .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                        {
                            let parent_ty_args = __pa.parent_ty_args();
                            let has_infer = parent_ty_args.iter().any(|ga| {
                                matches!(
                                    ga,
                                    GenericArg::Type(t) if type_expr_has_infer(t)
                                )
                            });
                            let push_ty = if has_infer {
                                let arg_e = find_tuple_field_push_in_stmts(
                                    rem,
                                    block.tail.as_deref(),
                                    name,
                                    j,
                                )?;
                                self.quick_infer_expr_ty(arg_e)
                            } else {
                                None
                            };
                            let mut margs = Vec::with_capacity(parent_ty_args.len());
                            let mut ok = true;
                            for ga in parent_ty_args {
                                match ga {
                                    GenericArg::Type(t)
                                        if matches!(t.kind, TypeExprKind::Infer) =>
                                    {
                                        if let Some(pt) = push_ty {
                                            margs.push(MonoArg::Type(pt));
                                        } else {
                                            ok = false;
                                            break;
                                        }
                                    }
                                    GenericArg::Type(t) => {
                                        if let Ok(rt) =
                                            self.sema.resolve_type(t, self.mod_id, self.self_ty)
                                        {
                                            margs.push(MonoArg::Type(rt));
                                        } else if let TypeExprKind::Path {
                                            segs: csegs,
                                            args: cargs,
                                        } = &t.kind
                                            && cargs.is_empty()
                                            && let Some((cv, _)) = self.sema.resolve_const_path(
                                                csegs,
                                                self.mod_id,
                                                self.self_ty,
                                            )
                                            && let Some(v) = cv.as_i128()
                                        {
                                            margs.push(MonoArg::Const(v));
                                        } else {
                                            ok = false;
                                            break;
                                        }
                                    }
                                    GenericArg::Const(ce) => {
                                        if let Ok((cv, _)) = self.sema.eval_const_expr(
                                            ce,
                                            Some(TY_USIZE),
                                            self.mod_id,
                                            self.self_ty,
                                        ) && let Some(v) = cv.as_i128()
                                        {
                                            margs.push(MonoArg::Const(v));
                                        } else {
                                            ok = false;
                                            break;
                                        }
                                    }
                                }
                            }
                            if ok
                                && let Ok(cty) =
                                    self.sema.instantiate_generic_type_mono(gid, margs, ej.span)
                            {
                                slot_tys.push(cty);
                                continue;
                            }
                            return None;
                        }
                        let qt = self.quick_infer_expr_ty(ej)?;
                        slot_tys.push(qt);
                    }
                    Some(self.sema.types.intern_tuple(slot_tys))
                })()
                .or(hint)
            } else {
                hint
            };

            (closure_sig_hint, hint_ty) = self.apply_let_binding_hint(
                name,
                ie,
                rem,
                block,
                partial_ann,
                hint,
                closure_sig_hint,
                hint_ty,
            );
            (hint_ty, iter_item_hint) = self.infer_let_binding_fallbacks(
                name,
                by_ref_mut,
                ie,
                rem,
                block,
                expected,
                partial_ann,
                hint_ty,
                iter_item_hint,
            );
        }
        (closure_sig_hint, hint_ty, iter_item_hint)
    }
}
