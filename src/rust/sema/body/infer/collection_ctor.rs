//! Collection constructor hint dispatch, wrapper unwrapping, smart pointers, and partial turbofish.

use super::*;

impl<'a> BodyChecker<'a> {
    #[allow(clippy::too_many_arguments)]
    pub(in crate::rust::sema) fn infer_collection_ctor_hint(
        &mut self,
        name: &str,
        init: &Expr,
        rem_stmts: &[Stmt],
        tail: Option<&Expr>,
        block_expected: Option<TypeId>,
        default_nums: bool,
    ) -> Option<TypeId> {
        if let ExprKind::Try(inner) = &init.kind {
            return self.infer_collection_ctor_hint(
                name,
                inner,
                rem_stmts,
                tail,
                block_expected,
                default_nums,
            );
        }
        if let ExprKind::MethodCall(__mc) = &init.kind
            && let MethodCallExpr {
                receiver: inner,
                method,
                args,
                ty_args,
            } = __mc.as_ref()
            && args.is_empty()
            && ty_args.is_empty()
            && matches!(method.as_str(), "panic_on_oom" | "unwrap" | "expect")
            && let Some(h) = self.infer_collection_ctor_hint(
                name,
                inner,
                rem_stmts,
                tail,
                block_expected,
                default_nums,
            )
        {
            return Some(h);
        }
        if let ExprKind::Block { block, .. } = &init.kind
            && let Some(btail) = block.tail.as_deref()
            && let Some(h) = self.infer_collection_ctor_hint(
                name,
                btail,
                rem_stmts,
                tail,
                block_expected,
                default_nums,
            )
        {
            return Some(h);
        }
        if let ExprKind::Match { scrutinee, arms } = &init.kind {
            let unwraps_ok_or_some = arms.iter().any(|a| {
                matches!(
                    &a.pat.kind,
                    PatKind::TupleStruct(__ts)
                        if { let TupleStructPat { path, elems, .. } = __ts.as_ref(); elems.len() == 1
                            && matches!(path.last().map(String::as_str), Some("Ok" | "Some"))
                            && matches!(
                                &elems[0].kind,
                                PatKind::Ident { name: bn, subpat: None, .. }
                                    if is_var_path(&a.body, bn)
                            ) })
            });
            if unwraps_ok_or_some
                && let Some(h) = self.infer_collection_ctor_hint(
                    name,
                    scrutinee,
                    rem_stmts,
                    tail,
                    block_expected,
                    default_nums,
                )
            {
                return Some(h);
            }
            for a in arms {
                let abody = match &a.body.kind {
                    ExprKind::Block { block, .. } => block.tail.as_deref().unwrap_or(&a.body),
                    _ => &a.body,
                };
                if let ExprKind::Call { callee, args } = &abody.kind
                    && args.is_empty()
                    && let ExprKind::Path { segs, args: __pa } = &callee.kind
                    && __pa.parent_ty_args().is_empty()
                    && __pa.ty_args().is_empty()
                    && segs.len() >= 2
                    && segs[segs.len() - 2] == "Vec"
                    && segs[segs.len() - 1] == "new"
                    && let Some(vgid) = self.sema.core_vec_gid()
                {
                    if let Some(vh) = self.infer_collection_ctor_hint(
                        name,
                        abody,
                        rem_stmts,
                        tail,
                        block_expected,
                        default_nums,
                    ) {
                        return Some(vh);
                    }
                    if self.ctor_hint_depth < 4 {
                        self.ctor_hint_depth += 1;
                        let sh =
                            self.scan_stmts_for_var_hint(name, rem_stmts, tail, block_expected);
                        self.ctor_hint_depth -= 1;
                        if let Some(st) = sh {
                            let inner = self.sema.types.deref_inner(st).unwrap_or(st);
                            if let TypeKind::Slice(el) = *self.sema.types.get(inner)
                                && let Ok(vt) = self.sema.instantiate_generic_type_mono(
                                    vgid,
                                    vec![MonoArg::Type(el)],
                                    init.span,
                                )
                            {
                                return Some(vt);
                            }
                        }
                    }
                }
            }
            if self.ctor_hint_depth < 4
                && arms.iter().any(|a| {
                    let abody = match &a.body.kind {
                        ExprKind::Block { block, .. } => block.tail.as_deref().unwrap_or(&a.body),
                        _ => &a.body,
                    };
                    matches!(
                        &abody.kind,
                        ExprKind::Call { callee, .. }
                            if matches!(
                                &callee.kind,
                                ExprKind::Path { segs, args: __pa }
                                    if __pa.parent_ty_args().is_empty()
                                        && __pa.ty_args().is_empty()
                                        && segs.len() >= 2
                                        && self.sema.resolve_generic_enum_variant_path(segs, self.mod_id).is_some()
                            )
                    )
                })
            {
                self.ctor_hint_depth += 1;
                let sh = self.scan_stmts_for_var_hint(name, rem_stmts, tail, block_expected);
                self.ctor_hint_depth -= 1;
                if let Some(st) = sh {
                    return Some(st);
                }
            }
        }
        if let ExprKind::Unary {
            op: op @ (UnaryOp::AddrOf | UnaryOp::AddrOfMut),
            expr: inner,
        } = &init.kind
        {
            return self
                .infer_collection_ctor_hint(name, inner, rem_stmts, tail, None, default_nums)
                .map(|t| {
                    self.sema
                        .types
                        .intern_ref(matches!(op, UnaryOp::AddrOfMut), t)
                });
        }
        if let ExprKind::MethodCall(__mc) = &init.kind
            && let MethodCallExpr {
                receiver,
                method,
                ty_args: mta,
                args: margs,
            } = __mc.as_ref()
            && method == "pipe"
            && mta.is_empty()
            && margs.len() == 1
            && let ExprKind::Path { segs, args: __pa } = &margs[0].kind
            && segs.len() >= 2
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
        {
            if segs[segs.len() - 2] == "ManuallyDrop"
                && segs.last().map(String::as_str) == Some("new")
            {
                if let Some(inner_ty) = self.infer_collection_ctor_hint(
                    name,
                    receiver,
                    rem_stmts,
                    tail,
                    block_expected,
                    default_nums,
                ) && let Some(md_gid) = self.sema.resolve_generic_type_path(
                    &[
                        String::new(),
                        String::from("core"),
                        String::from("mem"),
                        String::from("ManuallyDrop"),
                    ],
                    self.mod_id,
                ) {
                    return self
                        .sema
                        .instantiate_generic_type_mono(
                            md_gid,
                            vec![MonoArg::Type(inner_ty)],
                            init.span,
                        )
                        .ok();
                }
                return None;
            }
            let synth_call = Expr {
                kind: ExprKind::Call {
                    callee: Box::new(margs[0].clone()),
                    args: vec![receiver.as_ref().clone()],
                },
                span: init.span,
            };
            return self.infer_collection_ctor_hint(
                name,
                &synth_call,
                rem_stmts,
                tail,
                block_expected,
                default_nums,
            );
        }
        if let ExprKind::If {
            then_blk,
            else_expr: Some(ee),
            ..
        } = &init.kind
        {
            let is_default_call = |e: &Expr| -> bool {
                let inner = match &e.kind {
                    ExprKind::Block { block, .. } => block.tail.as_deref().unwrap_or(e),
                    _ => e,
                };
                matches!(
                    &inner.kind,
                    ExprKind::Call { callee, args }
                        if args.is_empty()
                            && matches!(
                                &callee.kind,
                                ExprKind::Path { segs, args: __pa }
                                    if __pa.parent_ty_args().is_empty()
                                        && __pa.ty_args().is_empty()
                                        && segs.last().map(String::as_str) == Some("default")
                            )
                )
            };
            if let Some(tt) = then_blk.tail.as_deref()
                && is_default_call(ee)
                && let Some(h) = self.infer_collection_ctor_hint(
                    name,
                    tt,
                    rem_stmts,
                    tail,
                    block_expected,
                    default_nums,
                )
            {
                return Some(h);
            }
            if let Some(tt) = then_blk.tail.as_deref()
                && is_default_call(tt)
                && let Some(h) = self.infer_collection_ctor_hint(
                    name,
                    ee,
                    rem_stmts,
                    tail,
                    block_expected,
                    default_nums,
                )
            {
                return Some(h);
            }
        }
        if let ExprKind::Block { block, .. } = &init.kind
            && block
                .tail
                .as_deref()
                .is_some_and(|t| is_var_path(t, "__vec_buf"))
            && let Some(val_init) = block.stmts.iter().find_map(|st| match &st.kind {
                StmtKind::Let(__ls)
                    if let LetStmt {
                        pat:
                            Pat {
                                kind: PatKind::Ident { name: vn, .. },
                                ..
                            },
                        init: Some(vi),
                        ..
                    } = __ls.as_ref()
                        && vn == "__vec_val" =>
                {
                    Some(vi)
                }
                StmtKind::Expr {
                    expr:
                        Expr {
                            kind: ExprKind::If { then_blk, .. },
                            ..
                        },
                    ..
                } => then_blk.stmts.iter().find_map(|ist| match &ist.kind {
                    StmtKind::Let(__ls)
                        if let LetStmt {
                            pat:
                                Pat {
                                    kind: PatKind::Ident { name: vn, .. },
                                    ..
                                },
                            init: Some(vi),
                            ..
                        } = __ls.as_ref()
                            && vn == "__vec_val" =>
                    {
                        Some(vi)
                    }
                    _ => None,
                }),
                _ => None,
            })
            && let Some(elem_ty) =
                self.scan_stmts_for_indexed_elem_ty(name, val_init, rem_stmts, tail, default_nums)
            && !self.sema.types.is_unsized(elem_ty)
            && let Some(vgid) = self.sema.core_vec_gid()
            && let Ok(vty) = self.sema.instantiate_generic_type_mono(
                vgid,
                vec![MonoArg::Type(elem_ty)],
                init.span,
            )
        {
            return Some(vty);
        }
        if let ExprKind::Block { block, .. } = &init.kind
            && let Some(vname) = match block.tail.as_deref().map(|t| &t.kind) {
                Some(ExprKind::Path { segs, .. })
                    if segs.len() == 1
                        && matches!(segs[0].as_str(), "__v" | "__vec_lit" | "__vec_buf") =>
                {
                    Some(segs[0].as_str())
                }
                _ => None,
            }
            && let Some(tup_es) = block.stmts.iter().find_map(|st| {
                if let StmtKind::Expr {
                    expr:
                        Expr {
                            kind: ExprKind::MethodCall(__mc),
                            ..
                        },
                    ..
                } = &st.kind
                    && let MethodCallExpr {
                        receiver,
                        method,
                        args: margs,
                        ..
                    } = __mc.as_ref()
                    && method == "push"
                    && margs.len() == 1
                    && is_var_path(receiver, vname)
                    && let ExprKind::Tuple(es) = &margs[0].kind
                    && !es.is_empty()
                {
                    Some(es)
                } else {
                    None
                }
            })
        {
            let mut slot_tys: Vec<Option<TypeId>> = Vec::with_capacity(tup_es.len());
            let mut missing = 0usize;
            for e in tup_es {
                if !super::super::expr_needs_inference_hint(e)
                    && let Some(t) = self.quick_infer_expr_ty_ex(e, default_nums)
                {
                    slot_tys.push(Some(t));
                } else {
                    slot_tys.push(None);
                    missing += 1;
                }
            }
            if missing > 0 && missing < tup_es.len() {
                for st in rem_stmts {
                    let StmtKind::Expr { expr: se, .. } = &st.kind else {
                        continue;
                    };
                    if let ExprKind::WhileLet(__wl) = &se.kind
                        && let WhileLetExpr {
                            pat,
                            scrutinee,
                            body,
                            ..
                        } = __wl.as_ref()
                        && let ExprKind::MethodCall(__mc) = &scrutinee.kind
                        && let MethodCallExpr {
                            receiver: srecv,
                            method: smeth,
                            args: sargs,
                            ..
                        } = __mc.as_ref()
                        && is_var_path(srecv, name)
                        && matches!(smeth.as_str(), "pop" | "pop_front" | "pop_back")
                        && sargs.is_empty()
                        && let PatKind::TupleStruct(__ts) = &pat.kind
                        && let TupleStructPat {
                            path: spath,
                            elems: selems,
                            ..
                        } = __ts.as_ref()
                        && spath.last().map(String::as_str) == Some("Some")
                        && selems.len() == 1
                        && let PatKind::Tuple {
                            elems: pelems,
                            rest_pos: None,
                        } = &selems[0].kind
                        && pelems.len() == tup_es.len()
                    {
                        let mark = self.hint_env.len();
                        for (pi, st_opt) in slot_tys.iter().enumerate() {
                            if let Some(st_ty) = *st_opt {
                                self.push_pat_hint_bindings(&pelems[pi], st_ty, name);
                            }
                        }
                        for pi in 0..tup_es.len() {
                            if slot_tys[pi].is_none()
                                && let PatKind::Ident {
                                    name: sname,
                                    subpat: None,
                                    ..
                                } = &pelems[pi].kind
                                && self.ctor_hint_depth < 4
                            {
                                self.ctor_hint_depth += 1;
                                let inf = self.infer_collection_ctor_hint(
                                    sname,
                                    &tup_es[pi],
                                    &body.stmts,
                                    body.tail.as_deref(),
                                    None,
                                    default_nums,
                                );
                                self.ctor_hint_depth -= 1;
                                if let Some(t) = inf {
                                    slot_tys[pi] = Some(t);
                                }
                            }
                        }
                        self.hint_env.truncate(mark);
                        if slot_tys.iter().all(Option::is_some) {
                            let elems: Vec<TypeId> =
                                slot_tys.into_iter().map(Option::unwrap).collect();
                            let tup_ty = self.sema.types.intern_tuple(elems);
                            if let Some(vgid) = self.sema.core_vec_gid()
                                && let Ok(vty) = self.sema.instantiate_generic_type_mono(
                                    vgid,
                                    vec![MonoArg::Type(tup_ty)],
                                    init.span,
                                )
                            {
                                return Some(vty);
                            }
                        }
                        break;
                    }
                }
            }
        }
        if let ExprKind::Path { segs, args: __pa } = &init.kind
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
            && segs.len() >= 2
            && let Some((egid, _)) = self
                .sema
                .resolve_generic_enum_variant_path(segs, self.mod_id)
            && self.ctor_hint_depth < 4
        {
            let prev_tgid = self.hint_target_gid.replace(egid);
            self.ctor_hint_depth += 1;
            let h = self.scan_stmts_for_var_hint(name, rem_stmts, tail, block_expected);
            self.ctor_hint_depth -= 1;
            self.hint_target_gid = prev_tgid;
            if let Some(t) = h {
                return Some(t);
            }
        }
        if let ExprKind::MethodCall(__mc) = &init.kind
            && let MethodCallExpr {
                receiver,
                method,
                ty_args,
                ..
            } = __mc.as_ref()
            && ty_args.is_empty()
            && self.ctor_hint_depth < 4
            && let Some(raw_rty) = self.quick_infer_expr_ty(receiver)
        {
            let rty = self.sema.types.deref_inner(raw_rty).unwrap_or(raw_rty);
            let ret_gid = self
                .sema
                .find_generic_impl_method(rty, method)
                .or_else(|| self.sema.find_trait_impl_method(rty, method, None))
                .and_then(|(_, _, fdecl, _, fn_mod, _)| {
                    if fdecl.generics.is_empty() {
                        return None;
                    }
                    let TypeExprKind::Path { segs, .. } = &fdecl.ret.as_ref()?.kind else {
                        return None;
                    };
                    self.sema.resolve_generic_type_path(segs, fn_mod)
                });
            if let Some(rgid) = ret_gid {
                let prev_tgid = self.hint_target_gid.replace(rgid);
                self.ctor_hint_depth += 1;
                let h = self.scan_stmts_for_var_hint(name, rem_stmts, tail, block_expected);
                self.ctor_hint_depth -= 1;
                self.hint_target_gid = prev_tgid;
                if let Some(t) = h {
                    return Some(t);
                }
            }
        }
        let ExprKind::Call {
            callee,
            args: call_args,
        } = &init.kind
        else {
            return None;
        };
        let ExprKind::Path { segs, args: __pa } = &callee.kind else {
            return None;
        };
        let parent_ty_args = __pa.parent_ty_args();
        let ty_args = __pa.ty_args();
        let parent_has_infer = parent_ty_args
            .iter()
            .any(|ga| matches!(ga, GenericArg::Type(t) if type_expr_has_infer(t)));
        if segs.len() >= 2
            && segs.last().map(String::as_str) == Some("new")
            && matches!(
                segs[segs.len() - 2].as_str(),
                "Arc"
                    | "Rc"
                    | "Box"
                    | "Mutex"
                    | "RwLock"
                    | "RefCell"
                    | "Cell"
                    | "UnsafeCell"
                    | "Cursor"
            )
            && (parent_ty_args.is_empty() || parent_has_infer)
            && ty_args.is_empty()
            && call_args.len() == 1
            && self.ctor_hint_depth < 6
            && let Some(gid) = self
                .sema
                .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
            && {
                let gparams = &self.sema.generic_types[gid.0 as usize].generics;
                gparams.len() == 1 && matches!(gparams[0], GenericParam::Type(_))
            }
        {
            let peeled_expected = block_expected.and_then(|exp| {
                if let Some((og, margs)) = self.sema.mono_type_origin.get(&exp)
                    && *og == gid
                    && let Some(MonoArg::Type(inner_t)) = margs.first()
                {
                    Some(*inner_t)
                } else {
                    None
                }
            });
            let inner_block_expected = peeled_expected.or(block_expected);
            self.ctor_hint_depth += 1;
            let inner_hint = self
                .infer_collection_ctor_hint(
                    name,
                    &call_args[0],
                    rem_stmts,
                    tail,
                    inner_block_expected,
                    default_nums,
                )
                .or_else(|| {
                    if matches!(
                        &call_args[0].kind,
                        ExprKind::Path { segs: ns, args: __pa }
                            if __pa.parent_ty_args().is_empty()
                                && __pa.ty_args().is_empty()
                                && ns.last().map(String::as_str) == Some("None")
                    ) && let Some(ogid) = self.sema.core_option_gid()
                    {
                        self.infer_wrapped_none_option_ty(
                            name,
                            ogid,
                            rem_stmts,
                            tail,
                            block_expected,
                            init.span,
                        )
                    } else if let ExprKind::Call {
                        callee: vc,
                        args: va,
                    } = &call_args[0].kind
                        && let ExprKind::Path { segs: vs, args: __pa } = &vc.kind
                        && __pa.parent_ty_args().is_empty()
                        && __pa.ty_args().is_empty()
                        && vs.len() >= 2
                        && matches!(
                            vs.last().map(String::as_str),
                            Some("new" | "default" | "with_capacity")
                        )
                        && let Some(vgid) = self
                            .sema
                            .resolve_generic_type_path(&vs[..vs.len() - 1], self.mod_id)
                            .map(|g| self.unwrap_generic_type_alias(g))
                    {
                        if Some(vgid) == self.sema.core_vec_gid() && va.len() <= 1 {
                            self.infer_wrapped_empty_vec_ty(
                                name,
                                vgid,
                                rem_stmts,
                                tail,
                                default_nums,
                                init.span,
                            )
                        } else {
                            self.infer_wrapped_generic_ctor_ty(
                                name,
                                vgid,
                                vs.last().unwrap(),
                                va,
                                rem_stmts,
                                tail,
                                default_nums,
                                init.span,
                            )
                        }
                    } else if let ExprKind::ArrayRepeat { value, count } = &call_args[0].kind
                        && (is_untyped_int_expr(value)
                            || super::super::ast_util::is_untyped_float_expr(value)
                            || self.expr_has_unbound_generic_ret(value))
                        && let Ok((cv, _)) = self.sema.eval_const_expr(
                            count,
                            Some(TY_USIZE),
                            self.mod_id,
                            self.self_ty,
                        )
                        && let Some(n) = cv.as_i128().filter(|&n| n >= 0)
                    {
                        let prev_ps = core::mem::replace(&mut self.hint_prefer_slice, true);
                        let raw_h = self.scan_stmts_for_var_hint(name, rem_stmts, tail, None);
                        self.hint_prefer_slice = prev_ps;
                        raw_h.and_then(|ht| {
                            let base = self.sema.types.deref_inner(ht).unwrap_or(ht);
                            let elem = match *self.sema.types.get(base) {
                                TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => e,
                                _ => return None,
                            };
                            (!self.sema.types.is_unsized(elem))
                                .then(|| self.sema.types.intern_array(elem, n as u64))
                        })
                    } else if let ExprKind::Call {
                        callee: ev_callee,
                        args: ev_args,
                    } = &call_args[0].kind
                        && let ExprKind::Path { segs: ev_segs, args: __pa } = &ev_callee.kind
                        && __pa.parent_ty_args().is_empty()
                        && __pa.ty_args().is_empty()
                        && let Some((egid, init_vidx)) = self
                            .sema
                            .resolve_generic_enum_variant_path(ev_segs, self.mod_id)
                        && let tpl = self.sema.generic_types[egid.0 as usize].clone()
                        && let crate::rust::sema::generics::GenericTypeKind::Enum(ref ed) = tpl.kind
                    {
                        let mut inf_t = BTreeMap::new();
                        let mut inf_c = BTreeMap::new();
                        if let Some(iv) = ed.variants.get(init_vidx)
                            && let StructKind::Tuple(ref ftes) = iv.kind
                        {
                            for (ft, fa) in ftes.iter().zip(ev_args.iter()) {
                                if let Some(at) = self.quick_infer_expr_ty(fa) {
                                    self.sema.unify_type_expr(
                                        &ft.ty,
                                        at,
                                        &tpl.generics,
                                        &mut inf_t,
                                        &mut inf_c,
                                        tpl.mod_id,
                                        None,
                                    );
                                }
                            }
                        }
                        let is_into_inner_of = |e: &Expr| -> bool {
                            matches!(
                                &e.kind,
                                ExprKind::MethodCall(__mc)
                                    if { let MethodCallExpr { receiver, method, args, ty_args } = __mc.as_ref(); method == "into_inner"
                                        && args.is_empty()
                                        && ty_args.is_empty()
                                        && is_var_path(receiver, name) })
                        };
                        let match_arms_and_exp: Option<(&[MatchArm], Option<TypeId>)> = rem_stmts
                            .iter()
                            .find_map(|st| match &st.kind {
                                StmtKind::Expr {
                                    expr:
                                        Expr {
                                            kind: ExprKind::Match { scrutinee, arms },
                                            ..
                                        },
                                    ..
                                } if is_into_inner_of(scrutinee) => Some((arms.as_slice(), None)),
                                _ => None,
                            })
                            .or_else(|| {
                                tail.and_then(|te| match &te.kind {
                                    ExprKind::Match { scrutinee, arms }
                                        if is_into_inner_of(scrutinee) =>
                                    {
                                        Some((arms.as_slice(), block_expected))
                                    }
                                    _ => None,
                                })
                            });
                        if let Some((arms, m_exp)) = match_arms_and_exp {
                            let eff_exp = m_exp.or((!self.is_inferring_ret).then_some(self.ret_ty));
                            for arm in arms {
                                let PatKind::TupleStruct(__ts) = &arm.pat.kind
                                else {
                                    continue;
                                }; let TupleStructPat {
                                    path: apath,
                                    elems: aelems,
                                    ..
                                } = __ts.as_ref();
                                let Some(vname) = apath.last() else {
                                    continue;
                                };
                                let Some(vdecl) = ed.variants.iter().find(|v| v.name == *vname)
                                else {
                                    continue;
                                };
                                let StructKind::Tuple(ref ftes) = vdecl.kind else {
                                    continue;
                                };
                                for (ft, pe) in ftes.iter().zip(aelems.iter()) {
                                    let PatKind::Ident {
                                        name: bname,
                                        subpat: None,
                                        ..
                                    } = &pe.kind
                                    else {
                                        continue;
                                    };
                                    let mut arm_tail = &arm.body;
                                    while let ExprKind::Block { block: ab, .. } = &arm_tail.kind {
                                        if let Some(t) = ab.tail.as_deref() {
                                            arm_tail = t;
                                        } else {
                                            break;
                                        }
                                    }
                                    let bound_ty = eff_exp
                                        .and_then(|et| self.unwrap_var_use(arm_tail, bname, et))
                                        .or_else(|| self.scan_expr_for_var_hint(bname, &arm.body));
                                    if let Some(bt) = bound_ty {
                                        self.sema.unify_type_expr(
                                            &ft.ty,
                                            bt,
                                            &tpl.generics,
                                            &mut inf_t,
                                            &mut inf_c,
                                            tpl.mod_id,
                                            None,
                                        );
                                    }
                                }
                            }
                        }
                        self.finalize_generic_bindings(
                            &tpl.name,
                            &tpl.generics,
                            &inf_t,
                            &inf_c,
                            tpl.mod_id,
                            init.span,
                        )
                        .ok()
                        .and_then(|(_, margs)| {
                            self.sema
                                .instantiate_generic_type_mono(egid, margs, init.span)
                                .ok()
                        })
                    } else {
                        None
                    }
                })
                .or_else(|| {
                    if segs[segs.len() - 2] == "Cursor"
                        && let ExprKind::Call {
                            callee: inner_c,
                            args: inner_a,
                        } = &call_args[0].kind
                        && inner_a.len() <= 1
                        && let ExprKind::Path { segs: isegs, args: __pa } = &inner_c.kind
                        && __pa.parent_ty_args().is_empty()
                        && __pa.ty_args().is_empty()
                        && isegs.len() >= 2
                        && isegs[isegs.len() - 2] == "Vec"
                        && matches!(
                            isegs.last().map(String::as_str),
                            Some("new" | "with_capacity")
                        )
                        && self.scan_stmts_for_io_byte_buf_use(name, rem_stmts, tail)
                        && let Some(vgid) = self.sema.core_vec_gid()
                    {
                        self.sema
                            .instantiate_generic_type_mono(
                                vgid,
                                vec![MonoArg::Type(TY_U8)],
                                call_args[0].span,
                            )
                            .ok()
                    } else {
                        None
                    }
                })
                .or_else(|| {
                    let exp = inner_block_expected?;
                    let te = tail?;
                    fn expr_extracts_alias(e: &Expr, aliases: &[(String, bool)]) -> Option<bool> {
                        if let ExprKind::Path { segs, args: __pa } = &e.kind
                            && segs.len() == 1
                            && __pa.parent_ty_args().is_empty()
                            && __pa.ty_args().is_empty()
                        {
                            return aliases.iter().find(|(a, _)| a == &segs[0]).map(|(_, u)| *u);
                        }
                        match &e.kind {
                            ExprKind::Unary {
                                op: UnaryOp::Deref,
                                expr: operand,
                            }
                            | ExprKind::Try(operand) => {
                                expr_extracts_alias(operand, aliases).map(|_| true)
                            }
                            ExprKind::MethodCall(__mc) if let MethodCallExpr {
                                receiver, method, ..
                            } = __mc.as_ref() && matches!(
                                method.as_str(),
                                "lock"
                                    | "try_lock"
                                    | "read"
                                    | "try_read"
                                    | "write"
                                    | "try_write"
                                    | "borrow"
                                    | "try_borrow"
                                    | "borrow_mut"
                                    | "try_borrow_mut"
                                    | "into_inner"
                                    | "get"
                                    | "take"
                                    | "unwrap"
                                    | "expect"
                                    | "clone"
                                    | "to_vec"
                                    | "to_owned"
                                    | "as_ref"
                                    | "as_mut"
                                    | "deref"
                                    | "deref_mut"
                            ) =>
                            {
                                expr_extracts_alias(receiver, aliases).map(|_| true)
                            }
                            ExprKind::Block { block, .. } if block.stmts.is_empty() => block
                                .tail
                                .as_deref()
                                .and_then(|t| expr_extracts_alias(t, aliases)),
                            _ => None,
                        }
                    }
                    let mut aliases: Vec<(String, bool)> = vec![(name.to_string(), false)];
                    for st in rem_stmts {
                        if let StmtKind::Let(__ls) = &st.kind && let LetStmt {
                            pat:
                                Pat {
                                    kind:
                                        PatKind::Ident {
                                            name: bname,
                                            subpat: None,
                                            ..
                                        },
                                    ..
                                },
                            init: Some(bi),
                            ..
                        } = __ls.as_ref()
                        {
                            if let Some(u) = expr_extracts_alias(bi, &aliases) {
                                aliases.retain(|(a, _)| a != bname);
                                aliases.push((bname.clone(), u));
                            } else {
                                aliases.retain(|(a, _)| a != bname);
                            }
                        }
                    }
                    let unwrapped = expr_extracts_alias(te, &aliases)?;
                    if !unwrapped && peeled_expected.is_none() {
                        return None;
                    }
                    let inner_arg = &call_args[0];
                    let is_untyped_int =
                        matches!(&inner_arg.kind, ExprKind::IntLit { suffix: None, .. })
                            || matches!(
                                &inner_arg.kind,
                                ExprKind::Unary {
                                    op: UnaryOp::Neg,
                                    expr: operand,
                                } if matches!(operand.kind, ExprKind::IntLit { suffix: None, .. })
                            );
                    if is_untyped_int && self.sema.types.is_int(exp) {
                        return Some(exp);
                    }
                    let is_untyped_float =
                        matches!(&inner_arg.kind, ExprKind::FloatLit(__fl) if matches!(__fl.as_ref(), FloatLitExpr { suffix: None, .. }))
                            || matches!(
                                &inner_arg.kind,
                                ExprKind::Unary {
                                    op: UnaryOp::Neg,
                                    expr: operand,
                                } if matches!(&operand.kind, ExprKind::FloatLit(__fl) if matches!(__fl.as_ref(), FloatLitExpr { suffix: None, .. }))
                            );
                    if is_untyped_float && self.sema.types.is_float(exp) {
                        return Some(exp);
                    }
                    if let ExprKind::Call {
                        callee: inner_c,
                        args: inner_a,
                    } = &inner_arg.kind
                        && inner_a.len() <= 1
                        && let ExprKind::Path { segs: isegs, args: __pa } = &inner_c.kind
                        && __pa.parent_ty_args().is_empty()
                        && __pa.ty_args().is_empty()
                        && isegs.len() >= 2
                        && matches!(
                            isegs.last().map(String::as_str),
                            Some("new" | "with_capacity" | "default")
                        )
                        && let Some(raw_igid) = self
                            .sema
                            .resolve_generic_type_path(&isegs[..isegs.len() - 1], self.mod_id)
                        && self
                            .sema
                            .mono_type_origin
                            .get(&exp)
                            .is_some_and(|(og, _)| *og == self.unwrap_generic_type_alias(raw_igid))
                    {
                        return Some(exp);
                    }
                    None
                });
            self.ctor_hint_depth -= 1;
            if let Some(inner_ty) = inner_hint
                && let Ok(wrapped_ty) = self.sema.instantiate_generic_type_mono(
                    gid,
                    vec![MonoArg::Type(inner_ty)],
                    init.span,
                )
            {
                return Some(wrapped_ty);
            }
        }
        if segs.len() >= 2
            && segs.last().map(String::as_str) == Some("new")
            && segs[segs.len() - 2] == "Wrap"
            && parent_ty_args.is_empty()
            && ty_args.is_empty()
            && call_args.len() == 1
            && let Some(exp) = block_expected
            && let Some(mut t) = tail
        {
            while let ExprKind::Block { block: b, .. } = &t.kind {
                if b.stmts.is_empty()
                    && let Some(bt) = b.tail.as_deref()
                {
                    t = bt;
                } else {
                    break;
                }
            }
            if let ExprKind::MethodCall(__mc) = &t.kind
                && let MethodCallExpr {
                    receiver,
                    method,
                    args,
                    ..
                } = __mc.as_ref()
                && matches!(method.as_str(), "transmute_ref" | "transmute_mut")
                && args.is_empty()
                && is_var_path(receiver, name)
                && let Some(src_ty) = self.quick_infer_expr_ty_ex(&call_args[0], default_nums)
                && let Some(gid) = self
                    .sema
                    .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                && let Ok(wrap_ty) = self.sema.instantiate_generic_type_mono(
                    self.unwrap_generic_type_alias(gid),
                    vec![MonoArg::Type(src_ty), MonoArg::Type(exp)],
                    init.span,
                )
            {
                return Some(wrap_ty);
            }
        }
        if segs.len() == 1
            && parent_ty_args.is_empty()
            && ty_args.is_empty()
            && let Some(exp) = block_expected
            && let Some(t) = tail
            && let ExprKind::Field { base, field } = &t.kind
            && is_var_path(base, name)
            && let Some(gid) = self.sema.resolve_generic_type_path(segs, self.mod_id)
        {
            let eff_gid = self.unwrap_generic_type_alias(gid);
            let tpl = self.sema.generic_types[eff_gid.0 as usize].clone();
            let field_te_opt = match (&tpl.kind, field) {
                (GenericTypeKind::Struct(sd), FieldName::Index(idx)) => match &sd.kind {
                    StructKind::Tuple(tfs) => tfs.get(*idx as usize).map(|f| f.ty.clone()),
                    _ => None,
                },
                (GenericTypeKind::Struct(sd), FieldName::Named(fnm)) => match &sd.kind {
                    StructKind::Named(nfs) => {
                        nfs.iter().find(|f| f.name == *fnm).map(|f| f.ty.clone())
                    }
                    _ => None,
                },
                _ => None,
            };
            if let Some(fte) = field_te_opt {
                let mut inf_types: BTreeMap<String, TypeId> = BTreeMap::new();
                let mut inf_consts: BTreeMap<String, (i128, TypeId)> = BTreeMap::new();
                self.sema.unify_type_expr(
                    &fte,
                    exp,
                    &tpl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    tpl.mod_id,
                    None,
                );
                if let Ok((_, margs)) = self.finalize_generic_bindings(
                    &tpl.name,
                    &tpl.generics,
                    &inf_types,
                    &inf_consts,
                    tpl.mod_id,
                    init.span,
                ) && let Ok(st_ty) = self
                    .sema
                    .instantiate_generic_type_mono(eff_gid, margs, init.span)
                {
                    return Some(st_ty);
                }
            }
        }
        if segs.len() == 1
            && parent_ty_args.is_empty()
            && ty_args.is_empty()
            && call_args.len() == 1
            && let Some((egid, _)) = self
                .sema
                .resolve_generic_enum_variant_path(segs, self.mod_id)
        {
            let tpl = self.sema.generic_types[egid.0 as usize].clone();
            if tpl.generics.len() == 2
                && let GenericTypeKind::Enum(ed) = &tpl.kind
            {
                let mut inf_types: BTreeMap<String, TypeId> = BTreeMap::new();
                let mut inf_consts: BTreeMap<String, (i128, TypeId)> = BTreeMap::new();
                let mut apply_variant = |this: &mut Self, vname: &str, varg: &Expr| -> bool {
                    let Some(var_def) = ed.variants.iter().find(|v| v.name == vname) else {
                        return false;
                    };
                    let StructKind::Tuple(fte_list) = &var_def.kind else {
                        return false;
                    };
                    if fte_list.len() != 1 {
                        return false;
                    }
                    if let Some(aty) = this.quick_infer_expr_ty_ex(varg, default_nums) {
                        this.sema.unify_type_expr(
                            &fte_list[0].ty,
                            aty,
                            &tpl.generics,
                            &mut inf_types,
                            &mut inf_consts,
                            tpl.mod_id,
                            None,
                        );
                        return true;
                    }
                    false
                };
                apply_variant(self, &segs[0], &call_args[0]);
                for st in rem_stmts {
                    let StmtKind::Expr { expr, .. } = &st.kind else {
                        continue;
                    };
                    let other_opt = match &expr.kind {
                        ExprKind::Binary {
                            op: BinOpKind::Eq | BinOpKind::Ne,
                            lhs,
                            rhs,
                        } => {
                            if is_var_path(lhs, name) {
                                Some(rhs.as_ref())
                            } else if is_var_path(rhs, name) {
                                Some(lhs.as_ref())
                            } else {
                                None
                            }
                        }
                        ExprKind::AssertEq(__aq) => {
                            let AssertEqExpr { lhs, rhs, .. } = __aq.as_ref();
                            if is_var_path(lhs, name) {
                                Some(rhs.as_ref())
                            } else if is_var_path(rhs, name) {
                                Some(lhs.as_ref())
                            } else {
                                None
                            }
                        }
                        ExprKind::Assign { lhs, rhs } if is_var_path(lhs, name) => {
                            Some(rhs.as_ref())
                        }
                        _ => None,
                    };
                    if let Some(Expr {
                        kind:
                            ExprKind::Call {
                                callee: oc,
                                args: oa,
                            },
                        ..
                    }) = other_opt
                        && oa.len() == 1
                        && let ExprKind::Path {
                            segs: osegs,
                            args: __pa,
                        } = &oc.kind
                        && __pa.parent_ty_args().is_empty()
                        && __pa.ty_args().is_empty()
                        && let Some(ov) = osegs.last()
                    {
                        apply_variant(self, ov, &oa[0]);
                    }
                }
                if inf_types.len() == 2
                    && let (GenericParam::Type(__tp), GenericParam::Type(__tp1)) =
                        (&tpl.generics[0], &tpl.generics[1])
                    && let TypeGenericParam { name: g1, .. } = __tp1.as_ref()
                    && let TypeGenericParam { name: g0, .. } = __tp.as_ref()
                    && let (Some(&t0), Some(&t1)) =
                        (inf_types.get(g0.as_str()), inf_types.get(g1.as_str()))
                {
                    return self
                        .sema
                        .instantiate_generic_type_mono(
                            egid,
                            vec![MonoArg::Type(t0), MonoArg::Type(t1)],
                            init.span,
                        )
                        .ok();
                }
            }
            return None;
        }
        if segs.len() < 2
            || (!parent_ty_args.is_empty() && !parent_has_infer)
            || !ty_args.is_empty()
        {
            return None;
        }
        let ctor = segs.last()?.as_str();
        let raw_gid = self
            .sema
            .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
            .or_else(|| {
                (ctor == "default")
                    .then_some(self.hint_target_gid)
                    .flatten()
            })?;
        let mut gid = raw_gid;
        for _ in 0..4 {
            let tpl = &self.sema.generic_types[gid.0 as usize];
            if let crate::rust::sema::generics::GenericTypeKind::Alias(TypeExpr {
                kind: TypeExprKind::Path { segs: asegs, .. },
                ..
            }) = &tpl.kind
                && let Some(next_gid) = self.sema.resolve_generic_type_path(asegs, tpl.mod_id)
            {
                gid = next_gid;
            } else {
                break;
            }
        }
        let partial_smallvec_len: Option<u64> = if parent_has_infer && parent_ty_args.len() == 1 {
            if let GenericArg::Type(pte) = &parent_ty_args[0]
                && let TypeExprKind::Array(elem_te, len_expr) = &pte.kind
                && type_expr_has_infer(elem_te)
                && let Ok((cv, _)) =
                    self.sema
                        .eval_const_expr(len_expr, Some(TY_USIZE), self.mod_id, self.self_ty)
                && let Some(n) = cv.as_i128()
                && n >= 0
            {
                Some(n as u64)
            } else {
                None
            }
        } else if ctor == "default" {
            self.hint_partial_array_len
        } else {
            None
        };
        if let Some(n) = partial_smallvec_len
            && let Some(elem) = self
                .scan_stmts_for_method_args(name, &["push"], 1, rem_stmts, tail, default_nums)
                .map(|ts| ts[0])
                .or_else(|| {
                    self.scan_stmts_for_method_args(
                        name,
                        &["extend_from_slice"],
                        1,
                        rem_stmts,
                        tail,
                        default_nums,
                    )
                    .and_then(|ts| {
                        let inner = self.sema.types.deref_inner(ts[0]).unwrap_or(ts[0]);
                        match *self.sema.types.get(inner) {
                            TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(e),
                            _ => self.sema.vec_elem_ty(inner),
                        }
                    })
                })
                .or_else(|| self.scan_stmts_for_extend_elem_ty(name, rem_stmts, tail, default_nums))
                .or_else(|| {
                    self.infer_smallvec_partial_tuple_push(name, rem_stmts, default_nums, init.span)
                })
        {
            let arr_ty = self.sema.types.intern_array(elem, n);
            return self
                .sema
                .instantiate_generic_type_mono(gid, vec![MonoArg::Type(arr_ty)], init.span)
                .ok();
        }
        if parent_has_infer && parent_ty_args.len() == 1 {
            if let GenericArg::Type(pte) = &parent_ty_args[0] {
                // `TomlSink::<Option<_>>::new(...)` / `TomlSink::<Vec<_>>::new(...)`:
                // infer inner arg from `.into_inner()` usage in `rem_stmts` / `tail`.
                if let TypeExprKind::Path {
                    segs: psegs,
                    args: pargs,
                } = &pte.kind
                    && pargs.len() == 1
                    && let Some(inner_res) =
                        self.infer_into_inner_usage_ty(name, rem_stmts, tail, block_expected)
                    && let Some(outer_gid) = self.sema.resolve_generic_type_path(psegs, self.mod_id)
                    && self
                        .sema
                        .mono_type_origin
                        .get(&inner_res)
                        .is_some_and(|(og, _)| *og == outer_gid)
                {
                    return self
                        .sema
                        .instantiate_generic_type_mono(
                            gid,
                            vec![MonoArg::Type(inner_res)],
                            init.span,
                        )
                        .ok();
                }
            }
            return None;
        }
        if parent_has_infer && parent_ty_args.len() >= 2 {
            // `let mut v = ContextIterWrapper::<ConstructorVec<_>, _>::default(); foo(ctx, ..., &mut v);`
            // where `foo`'s param has bound `Extend<ElemTy>` and `ctx: &mut C`.
            if ctor == "default"
                && let Some(extend_tid) = self.sema.core_trait_id("iter", "Extend")
            {
                fn find_extend_elem_in_expr(
                    this: &mut BodyChecker<'_>,
                    vname: &str,
                    extend_tid: TraitId,
                    e: &Expr,
                ) -> Option<(TypeId, Option<TypeId>)> {
                    match &e.kind {
                        ExprKind::Call { callee, args } => {
                            for (ai, a) in args.iter().enumerate() {
                                let is_v = is_var_path(a, vname)
                                    || matches!(
                                        &a.kind,
                                        ExprKind::Unary {
                                            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                            expr: inner,
                                        } if is_var_path(inner, vname)
                                    );
                                if is_v
                                    && let ExprKind::Path { segs, .. } = &callee.kind
                                    && let Some(gfid) =
                                        this.sema.resolve_generic_fn_path(segs, this.mod_id)
                                {
                                    let gf = this.sema.generic_fns[gfid.0 as usize].clone();
                                    let mut p_idx = 0usize;
                                    for p in &gf.decl.params {
                                        let FnParam::Typed { ty: pte, .. } = p else {
                                            continue;
                                        };
                                        if p_idx == ai {
                                            let inner_p = match &pte.kind {
                                                TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                                                _ => pte,
                                            };
                                            if let TypeExprKind::Path { segs: ps, args: pa } =
                                                &inner_p.kind
                                                && ps.len() == 1
                                                && pa.is_empty()
                                            {
                                                let pname = &ps[0];
                                                for gp in &gf.decl.generics {
                                                    if let GenericParam::Type(__tp) = gp
                                                        && let TypeGenericParam {
                                                            name,
                                                            trait_bound_args,
                                                            ..
                                                        } = __tp.as_ref()
                                                        && name == pname
                                                    {
                                                        for (bp, bargs) in trait_bound_args {
                                                            if this
                                                                .sema
                                                                .resolve_trait_path(bp, gf.mod_id)
                                                                == Some(extend_tid)
                                                                && let Some(GenericArg::Type(ete)) =
                                                                    bargs.first()
                                                                && let Ok(et) =
                                                                    this.sema.resolve_type(
                                                                        ete, gf.mod_id, None,
                                                                    )
                                                            {
                                                                let ctx_ty = (ai > 0)
                                                                    .then(|| {
                                                                        this.quick_infer_expr_ty(
                                                                            &args[0],
                                                                        )
                                                                        .map(|ct| {
                                                                            this.sema
                                                                                .types
                                                                                .deref_inner(ct)
                                                                                .unwrap_or(ct)
                                                                        })
                                                                    })
                                                                    .flatten();
                                                                return Some((et, ctx_ty));
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                            break;
                                        }
                                        p_idx += 1;
                                    }
                                }
                            }
                            args.iter()
                                .find_map(|a| find_extend_elem_in_expr(this, vname, extend_tid, a))
                        }
                        ExprKind::Block { block, .. } | ExprKind::Loop { body: block, .. } => {
                            for st in &block.stmts {
                                if let StmtKind::Expr { expr, .. } = &st.kind
                                    && let Some(t) =
                                        find_extend_elem_in_expr(this, vname, extend_tid, expr)
                                {
                                    return Some(t);
                                }
                            }
                            block
                                .tail
                                .as_deref()
                                .and_then(|t| find_extend_elem_in_expr(this, vname, extend_tid, t))
                        }
                        ExprKind::While(__wh) => {
                            let WhileExpr { body: block, .. } = __wh.as_ref();
                            for st in &block.stmts {
                                if let StmtKind::Expr { expr, .. } = &st.kind
                                    && let Some(t) =
                                        find_extend_elem_in_expr(this, vname, extend_tid, expr)
                                {
                                    return Some(t);
                                }
                            }
                            block
                                .tail
                                .as_deref()
                                .and_then(|t| find_extend_elem_in_expr(this, vname, extend_tid, t))
                        }
                        ExprKind::WhileLet(__wl) => {
                            let WhileLetExpr { body: block, .. } = __wl.as_ref();
                            for st in &block.stmts {
                                if let StmtKind::Expr { expr, .. } = &st.kind
                                    && let Some(t) =
                                        find_extend_elem_in_expr(this, vname, extend_tid, expr)
                                {
                                    return Some(t);
                                }
                            }
                            block
                                .tail
                                .as_deref()
                                .and_then(|t| find_extend_elem_in_expr(this, vname, extend_tid, t))
                        }
                        ExprKind::For(__fe) => {
                            let ForExpr { body: block, .. } = __fe.as_ref();
                            for st in &block.stmts {
                                if let StmtKind::Expr { expr, .. } = &st.kind
                                    && let Some(t) =
                                        find_extend_elem_in_expr(this, vname, extend_tid, expr)
                                {
                                    return Some(t);
                                }
                            }
                            block
                                .tail
                                .as_deref()
                                .and_then(|t| find_extend_elem_in_expr(this, vname, extend_tid, t))
                        }
                        _ => None,
                    }
                }
                let mut found_elem: Option<(TypeId, Option<TypeId>)> = None;
                for st in rem_stmts {
                    if let StmtKind::Expr { expr, .. } = &st.kind
                        && let Some(et) = find_extend_elem_in_expr(self, name, extend_tid, expr)
                    {
                        found_elem = Some(et);
                        break;
                    }
                }
                if found_elem.is_none()
                    && let Some(t) = tail
                {
                    found_elem = find_extend_elem_in_expr(self, name, extend_tid, t);
                }
                if let Some((elem_ty, ctx_ty)) = found_elem {
                    fn fill_infer_with_ty(
                        this: &mut BodyChecker<'_>,
                        te: &TypeExpr,
                        elem_ty: TypeId,
                        span: Span,
                    ) -> Option<TypeId> {
                        match &te.kind {
                            TypeExprKind::Infer => Some(elem_ty),
                            TypeExprKind::Path { segs, args } if !args.is_empty() => {
                                let g = this.sema.resolve_generic_type_path(segs, this.mod_id)?;
                                let mut margs = Vec::with_capacity(args.len());
                                for ga in args {
                                    if let GenericArg::Type(t) = ga {
                                        margs.push(MonoArg::Type(fill_infer_with_ty(
                                            this, t, elem_ty, span,
                                        )?));
                                    } else {
                                        return None;
                                    }
                                }
                                this.sema.instantiate_generic_type_mono(g, margs, span).ok()
                            }
                            _ => this.sema.resolve_type(te, this.mod_id, this.self_ty).ok(),
                        }
                    }
                    let inst_gid = if raw_gid != gid
                        && self.sema.generic_types[raw_gid.0 as usize].generics.len()
                            == parent_ty_args.len()
                    {
                        raw_gid
                    } else {
                        gid
                    };
                    let mut margs = Vec::with_capacity(parent_ty_args.len());
                    let mut all_ok = true;
                    for (ai, ga) in parent_ty_args.iter().enumerate() {
                        let slot_fill = if ai == 1
                            && let Some(ct) = ctx_ty
                            && matches!(
                                ga,
                                GenericArg::Type(TypeExpr {
                                    kind: TypeExprKind::Infer,
                                    ..
                                })
                            ) {
                            ct
                        } else {
                            elem_ty
                        };
                        if let GenericArg::Type(te) = ga
                            && let Some(rt) = fill_infer_with_ty(self, te, slot_fill, init.span)
                        {
                            margs.push(MonoArg::Type(rt));
                        } else {
                            all_ok = false;
                            break;
                        }
                    }
                    if all_ok
                        && let Ok(cty) = self
                            .sema
                            .instantiate_generic_type_mono(inst_gid, margs, init.span)
                    {
                        return Some(cty);
                    }
                }
            }
            // `ArrayVec::<_, 96>::new()` -> infer the `_` element type from `.push(elem)`.
            let infer_positions: Vec<usize> = parent_ty_args
                .iter()
                .enumerate()
                .filter_map(|(i, ga)| {
                    matches!(ga, GenericArg::Type(te) if matches!(te.kind, TypeExprKind::Infer))
                        .then_some(i)
                })
                .collect();
            if infer_positions.len() == 1
                && let Some(elem) = self
                    .scan_stmts_for_method_args(
                        name,
                        &["push", "try_push"],
                        1,
                        rem_stmts,
                        tail,
                        default_nums,
                    )
                    .map(|ts| ts[0])
            {
                let inst_gid = if raw_gid != gid
                    && self.sema.generic_types[raw_gid.0 as usize].generics.len()
                        == parent_ty_args.len()
                {
                    raw_gid
                } else {
                    gid
                };
                let tpl_gens = self.sema.generic_types[inst_gid.0 as usize]
                    .generics
                    .clone();
                let mut margs = Vec::with_capacity(parent_ty_args.len());
                let mut ok = true;
                for (i, ga) in parent_ty_args.iter().enumerate() {
                    if i == infer_positions[0] {
                        margs.push(MonoArg::Type(elem));
                        continue;
                    }
                    match (ga, tpl_gens.get(i)) {
                        (
                            GenericArg::Type(TypeExpr {
                                kind: TypeExprKind::Path { segs, args },
                                span: te_span,
                            }),
                            Some(GenericParam::Const(__cp)),
                        ) if let ConstGenericParam { ty, .. } = __cp.as_ref()
                            && args.is_empty() =>
                        {
                            let cty = self
                                .sema
                                .resolve_type(ty, self.mod_id, self.self_ty)
                                .unwrap_or(TY_USIZE);
                            let cv_opt = if segs.len() == 1
                                && let Some((cv, _)) = self.lookup_local_const(&segs[0])
                            {
                                Some(cv)
                            } else {
                                let synth = Expr {
                                    kind: ExprKind::Path {
                                        segs: segs.clone(),
                                        args: PathArgs::EMPTY,
                                    },
                                    span: *te_span,
                                };
                                self.sema
                                    .eval_const_expr(&synth, Some(cty), self.mod_id, self.self_ty)
                                    .ok()
                                    .map(|(cv, _)| cv)
                            };
                            if let Some(cv) = cv_opt
                                && let Some(v) = cv.as_i128()
                            {
                                margs.push(MonoArg::Const(v));
                            } else {
                                ok = false;
                                break;
                            }
                        }
                        (GenericArg::Type(te), _) if !type_expr_has_infer(te) => {
                            if let Ok(rt) = self.sema.resolve_type(te, self.mod_id, self.self_ty) {
                                margs.push(MonoArg::Type(rt));
                            } else {
                                ok = false;
                                break;
                            }
                        }
                        (GenericArg::Const(ce), gp_opt) => {
                            let cty = match gp_opt {
                                Some(GenericParam::Const(__cp)) => {
                                    let ConstGenericParam { ty, .. } = __cp.as_ref();
                                    self.sema
                                        .resolve_type(ty, self.mod_id, self.self_ty)
                                        .unwrap_or(TY_USIZE)
                                }
                                _ => TY_USIZE,
                            };
                            if let Ok((cv, _)) =
                                self.sema
                                    .eval_const_expr(ce, Some(cty), self.mod_id, self.self_ty)
                                && let Some(v) = cv.as_i128()
                            {
                                margs.push(MonoArg::Const(v));
                            } else {
                                ok = false;
                                break;
                            }
                        }
                        _ => {
                            ok = false;
                            break;
                        }
                    }
                }
                if ok {
                    return self
                        .sema
                        .instantiate_generic_type_mono(inst_gid, margs, init.span)
                        .ok();
                }
            }
            if !parent_ty_args
                .iter()
                .all(|ga| matches!(ga, GenericArg::Type(t) if type_expr_has_infer(t)))
            {
                return None;
            }
        }
        fn tail_returns_var(e: &Expr, name: &str) -> bool {
            if is_var_path(e, name) {
                return true;
            }
            match &e.kind {
                ExprKind::Block { block, .. } => block
                    .tail
                    .as_deref()
                    .is_some_and(|t| tail_returns_var(t, name)),
                ExprKind::If {
                    then_blk,
                    else_expr,
                    ..
                } => {
                    then_blk
                        .tail
                        .as_deref()
                        .is_some_and(|t| tail_returns_var(t, name))
                        || else_expr
                            .as_deref()
                            .is_some_and(|ee| tail_returns_var(ee, name))
                }
                ExprKind::IfLet(__il) => {
                    let IfLetExpr {
                        then_blk,
                        else_expr,
                        ..
                    } = __il.as_ref();
                    then_blk
                        .tail
                        .as_deref()
                        .is_some_and(|t| tail_returns_var(t, name))
                        || else_expr
                            .as_deref()
                            .is_some_and(|ee| tail_returns_var(ee, name))
                }
                ExprKind::Match { arms, .. } => {
                    arms.iter().any(|a| tail_returns_var(&a.body, name))
                }
                _ => false,
            }
        }
        if let Some(exp_ty) = block_expected
            && tail.is_some_and(|t| tail_returns_var(t, name))
            && self
                .sema
                .mono_type_origin
                .get(&exp_ty)
                .is_some_and(|(og, _)| *og == gid)
        {
            return Some(exp_ty);
        }
        let raw_name = self.sema.generic_types[raw_gid.0 as usize].name.clone();
        let raw_arity = self.sema.generic_types[raw_gid.0 as usize].generics.len();
        if matches!(ctor, "new" | "with_capacity")
            && raw_name == "FuturesUnordered"
            && raw_arity == 1
            && let Some(elem) = self
                .scan_stmts_for_method_args(name, &["push"], 1, rem_stmts, tail, default_nums)
                .map(|ts| ts[0])
        {
            return self
                .sema
                .instantiate_generic_type_mono(raw_gid, vec![MonoArg::Type(elem)], init.span)
                .ok();
        }
        let type_name = self.sema.generic_types[gid.0 as usize].name.clone();
        let type_arity = self.sema.generic_types[gid.0 as usize].generics.len();
        if let ControlFlow::Break(res) = self.infer_index_map_ctor_hint(
            name,
            init,
            rem_stmts,
            tail,
            default_nums,
            call_args,
            parent_ty_args,
            ctor,
            gid,
            &type_name,
            type_arity,
        ) {
            return res;
        }
        if matches!(
            ctor,
            "new"
                | "with_capacity"
                | "with_hasher"
                | "with_capacity_and_hasher"
                | "default"
                | "new_empty"
                | "empty"
        ) {
            if matches!(
                type_name.as_str(),
                "HashMap" | "BTreeMap" | "IndexMap" | "UnordMap"
            ) {
                return self.infer_map_ctor_hint(
                    name,
                    init,
                    rem_stmts,
                    tail,
                    default_nums,
                    call_args,
                    ctor,
                    raw_gid,
                    gid,
                    raw_arity,
                );
            }
            if let ControlFlow::Break(res) = self.infer_seq_set_ctor_hint(
                name,
                init,
                rem_stmts,
                tail,
                block_expected,
                default_nums,
                call_args,
                ctor,
                raw_gid,
                gid,
                raw_arity,
                &type_name,
                type_arity,
            ) {
                return res;
            }
        }
        self.infer_generic_collection_ctor_fallback(
            name,
            init,
            rem_stmts,
            tail,
            block_expected,
            default_nums,
            gid,
        )
    }

    fn infer_smallvec_partial_tuple_push(
        &mut self,
        name: &str,
        rem_stmts: &[Stmt],
        default_nums: bool,
        _span: Span,
    ) -> Option<TypeId> {
        fn collect_push_tuples<'b>(name: &str, stmts: &'b [Stmt], out: &mut Vec<&'b [Expr]>) {
            fn walk_expr<'b>(name: &str, e: &'b Expr, out: &mut Vec<&'b [Expr]>) {
                match &e.kind {
                    ExprKind::MethodCall(__mc)
                        if let MethodCallExpr {
                            receiver,
                            method,
                            args,
                            ..
                        } = __mc.as_ref()
                            && method == "push"
                            && args.len() == 1
                            && is_var_path(receiver, name) =>
                    {
                        if let ExprKind::Tuple(es) = &args[0].kind {
                            out.push(es.as_slice());
                        }
                    }
                    ExprKind::Block { block, .. } | ExprKind::Loop { body: block, .. } => {
                        collect_push_tuples(name, &block.stmts, out);
                        if let Some(t) = block.tail.as_deref() {
                            walk_expr(name, t, out);
                        }
                    }
                    ExprKind::While(__wh) => {
                        let WhileExpr { body: block, .. } = __wh.as_ref();
                        collect_push_tuples(name, &block.stmts, out);
                        if let Some(t) = block.tail.as_deref() {
                            walk_expr(name, t, out);
                        }
                    }
                    ExprKind::WhileLet(__wl) => {
                        let WhileLetExpr { body: block, .. } = __wl.as_ref();
                        collect_push_tuples(name, &block.stmts, out);
                        if let Some(t) = block.tail.as_deref() {
                            walk_expr(name, t, out);
                        }
                    }
                    ExprKind::For(__fe) => {
                        let ForExpr { body: block, .. } = __fe.as_ref();
                        collect_push_tuples(name, &block.stmts, out);
                        if let Some(t) = block.tail.as_deref() {
                            walk_expr(name, t, out);
                        }
                    }
                    ExprKind::If {
                        then_blk,
                        else_expr,
                        ..
                    } => {
                        collect_push_tuples(name, &then_blk.stmts, out);
                        if let Some(t) = then_blk.tail.as_deref() {
                            walk_expr(name, t, out);
                        }
                        if let Some(ee) = else_expr.as_deref() {
                            walk_expr(name, ee, out);
                        }
                    }
                    ExprKind::IfLet(__il) => {
                        let IfLetExpr {
                            then_blk,
                            else_expr,
                            ..
                        } = __il.as_ref();
                        collect_push_tuples(name, &then_blk.stmts, out);
                        if let Some(t) = then_blk.tail.as_deref() {
                            walk_expr(name, t, out);
                        }
                        if let Some(ee) = else_expr.as_deref() {
                            walk_expr(name, ee, out);
                        }
                    }
                    ExprKind::Match { arms, .. } => {
                        for a in arms {
                            walk_expr(name, &a.body, out);
                        }
                    }
                    _ => {}
                }
            }
            for st in stmts {
                match &st.kind {
                    StmtKind::Expr { expr, .. } => walk_expr(name, expr, out),
                    StmtKind::Let(__ls) if let LetStmt { init: Some(ie), .. } = __ls.as_ref() => {
                        walk_expr(name, ie, out)
                    }
                    _ => {}
                }
            }
        }
        let mut pushed_tuples = Vec::new();
        collect_push_tuples(name, rem_stmts, &mut pushed_tuples);
        let first_tup = pushed_tuples.first()?;
        if first_tup.len() < 2 {
            return None;
        }
        let mut slots: Vec<Option<TypeId>> = vec![None; first_tup.len()];
        for tup in &pushed_tuples {
            if tup.len() != slots.len() {
                continue;
            }
            for (slot, e) in slots.iter_mut().zip(tup.iter()) {
                if slot.is_none()
                    && !super::super::ast_util::is_bare_none_path(e)
                    && let Some(t) = self.quick_infer_expr_ty_ex(e, default_nums)
                {
                    *slot = Some(t);
                }
            }
        }
        if slots.iter().all(Option::is_some) {
            return Some(
                self.sema
                    .types
                    .intern_tuple(slots.into_iter().map(Option::unwrap).collect()),
            );
        }
        if slots.iter().all(Option::is_none) {
            return None;
        }
        let prov_elems: Vec<TypeId> = slots.iter().map(|s| s.unwrap_or(TY_UNIT)).collect();
        let prov_tup = self.sema.types.intern_tuple(prov_elems);
        let prov_ref = self.sema.types.intern_ref(true, prov_tup);
        for st in rem_stmts {
            let StmtKind::Expr { expr, .. } = &st.kind else {
                continue;
            };
            let ExprKind::For(__fe) = &expr.kind else {
                continue;
            };
            let ForExpr {
                pat, iter, body, ..
            } = __fe.as_ref();
            let iter_is_var = match &iter.kind {
                ExprKind::MethodCall(__mc)
                    if let MethodCallExpr {
                        receiver,
                        method,
                        args,
                        ..
                    } = __mc.as_ref()
                        && args.is_empty()
                        && matches!(method.as_str(), "iter_mut" | "iter" | "into_iter")
                        && is_var_path(receiver, name) =>
                {
                    true
                }
                ExprKind::Unary {
                    op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                    expr: inner,
                } if is_var_path(inner, name) => true,
                _ => false,
            };
            if !iter_is_var {
                continue;
            }
            let PatKind::Ident {
                name: loop_var,
                subpat: None,
                ..
            } = &pat.kind
            else {
                continue;
            };
            let mark = self.hint_env.len();
            self.hint_env.push((loop_var.clone(), Some(prov_ref)));
            for bst in &body.stmts {
                if let StmtKind::Expr {
                    expr:
                        Expr {
                            kind: ExprKind::Assign { lhs, rhs },
                            ..
                        },
                    ..
                } = &bst.kind
                    && let ExprKind::Field {
                        base,
                        field: FieldName::Index(fidx),
                    } = &lhs.kind
                    && is_var_path(base, loop_var)
                    && let idx = *fidx as usize
                    && idx < slots.len()
                    && slots[idx].is_none()
                    && let Some(rt) = self.quick_infer_expr_ty_ex(rhs, default_nums)
                {
                    slots[idx] = Some(rt);
                }
            }
            self.hint_env.truncate(mark);
        }
        if slots.iter().all(Option::is_some) {
            return Some(
                self.sema
                    .types
                    .intern_tuple(slots.into_iter().map(Option::unwrap).collect()),
            );
        }
        None
    }

    pub(in crate::rust::sema) fn extract_unannotated_ctor_gid(
        &self,
        expr: &Expr,
    ) -> Option<GenericTypeId> {
        self.extract_unannotated_ctor_gid_ex(expr, false)
    }

    fn extract_unannotated_ctor_gid_ex(
        &self,
        expr: &Expr,
        unwrapped_try: bool,
    ) -> Option<GenericTypeId> {
        match &expr.kind {
            ExprKind::Try(inner) => self.extract_unannotated_ctor_gid_ex(inner, true),
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr {
                    method,
                    ty_args,
                    args,
                    ..
                } = __mc.as_ref()
                    && method == "collect"
                    && args.is_empty()
                    && ty_args.len() == 1
                    && let GenericArg::Type(te) = &ty_args[0]
                    && type_expr_has_infer(te)
                    && let TypeExprKind::Path { segs, .. } = &te.kind =>
            {
                self.sema
                    .resolve_generic_type_path(segs, self.mod_id)
                    .map(|g| self.unwrap_generic_type_alias(g))
            }
            ExprKind::Call { callee, .. } => {
                let ExprKind::Path { segs, args: __pa } = &callee.kind else {
                    return None;
                };
                let parent_ty_args = __pa.parent_ty_args();
                let ty_args = __pa.ty_args();
                let has_infer_parent_arg = parent_ty_args
                    .iter()
                    .any(|ga| matches!(ga, GenericArg::Type(te) if type_expr_has_infer(te)));
                if !ty_args.is_empty() {
                    return None;
                }
                if segs.len() >= 2
                    && (parent_ty_args.is_empty() || has_infer_parent_arg)
                    && let Some(raw) = self
                        .sema
                        .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                {
                    let unwrapped = self.unwrap_generic_type_alias(raw);
                    let last_name = segs.last().map(String::as_str).unwrap_or("");
                    let is_known_ctor = last_name == "new"
                        || last_name.starts_with("new_")
                        || last_name == "default"
                        || last_name == "with_capacity"
                        || last_name.starts_with("with_")
                        || last_name.starts_with("from_elem")
                        || last_name.starts_with("from_fn")
                        || last_name == "load"
                        || last_name == "open"
                        || last_name == "from_reader"
                        || last_name == "from_slice";
                    if is_known_ctor {
                        return if self.sema.generic_types[raw.0 as usize].generics.len()
                            < self.sema.generic_types[unwrapped.0 as usize].generics.len()
                        {
                            Some(raw)
                        } else {
                            Some(unwrapped)
                        };
                    }
                }
                if parent_ty_args.is_empty()
                    && let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id)
                    && let gf = &self.sema.generic_fns[gfid.0 as usize]
                    && let Some(ref ret_te) = gf.decl.ret
                    && let Some(vec_gid) = self.sema.core_vec_gid()
                {
                    let check_vec = |te: &TypeExpr| -> bool {
                        matches!(
                            &te.kind,
                            TypeExprKind::Path { segs: rsegs, args: rargs }
                                if !rargs.is_empty()
                                    && self
                                        .sema
                                        .resolve_generic_type_path(rsegs, gf.mod_id)
                                        .map(|g| self.unwrap_generic_type_alias(g))
                                        == Some(vec_gid)
                        )
                    };
                    if !unwrapped_try && check_vec(ret_te) {
                        return Some(vec_gid);
                    }
                    if unwrapped_try
                        && let TypeExprKind::Path {
                            segs: rsegs,
                            args: rargs,
                        } = &ret_te.kind
                        && let Some(GenericArg::Type(ok_te)) = rargs.first()
                        && let Some(rgid) = self
                            .sema
                            .resolve_generic_type_path(rsegs, gf.mod_id)
                            .map(|g| self.unwrap_generic_type_alias(g))
                        && (Some(rgid) == self.sema.core_result_gid()
                            || Some(rgid) == self.sema.core_option_gid())
                        && check_vec(ok_te)
                    {
                        return Some(vec_gid);
                    }
                }
                None
            }
            ExprKind::Block { block, .. } => {
                if block.stmts.is_empty() {
                    return block
                        .tail
                        .as_deref()
                        .and_then(|t| self.extract_unannotated_ctor_gid_ex(t, unwrapped_try));
                }
                if let Some(StmtKind::Let(__ls)) = block.stmts.first().map(|s| &s.kind)
                    && let LetStmt {
                        pat,
                        init: Some(ie),
                        ..
                    } = __ls.as_ref()
                    && let PatKind::Ident { name, .. } = &pat.kind
                    && block.tail.as_deref().is_some_and(|t| is_var_path(t, name))
                    && block.stmts.len() == 1
                {
                    return self.extract_unannotated_ctor_gid_ex(ie, unwrapped_try);
                }
                None
            }
            ExprKind::If {
                else_expr: Some(_), ..
            }
            | ExprKind::IfLet(_)
                if match &expr.kind {
                    ExprKind::If { else_expr, .. } => else_expr.is_some(),
                    ExprKind::IfLet(il) => il.else_expr.is_some(),
                    _ => false,
                } =>
            {
                let (then_blk, ee) = match &expr.kind {
                    ExprKind::If {
                        then_blk,
                        else_expr: Some(ee),
                        ..
                    } => (then_blk.as_ref(), ee),
                    ExprKind::IfLet(il) => (&il.then_blk, il.else_expr.as_ref().unwrap()),
                    _ => unreachable!(),
                };
                let is_opt_branch = |e: &Expr| -> bool {
                    let mut cur = e;
                    while let ExprKind::Block { block, .. } = &cur.kind {
                        if let Some(t) = block.tail.as_deref() {
                            cur = t;
                        } else {
                            return false;
                        }
                    }
                    super::super::ast_util::is_bare_none_path(cur)
                        || matches!(
                            &cur.kind,
                            ExprKind::Call { callee, args }
                                if args.len() == 1
                                    && matches!(
                                        &callee.kind,
                                        ExprKind::Path { segs, .. }
                                            if segs.last().map(String::as_str) == Some("Some")
                                    )
                        )
                };
                if then_blk.tail.as_deref().is_some_and(is_opt_branch) || is_opt_branch(ee) {
                    self.sema.core_option_gid()
                } else {
                    None
                }
            }
            ExprKind::Path { segs, args: __pa }
                if __pa.parent_ty_args().is_empty()
                    && __pa.ty_args().is_empty()
                    && segs.len() >= 2 =>
            {
                self.sema
                    .resolve_generic_enum_variant_path(segs, self.mod_id)
                    .map(|(gid, _)| gid)
            }
            _ => None,
        }
    }

    /// Infer the return type of `var.into_inner()` from its usage in `rem_stmts` / `tail`
    /// (e.g. `if let Some(err) = errors.into_inner() { Err(err) }` or `(val, errors.into_inner())`).
    fn infer_into_inner_usage_ty(
        &mut self,
        var: &str,
        rem_stmts: &[Stmt],
        tail: Option<&Expr>,
        block_expected: Option<TypeId>,
    ) -> Option<TypeId> {
        let is_into_inner = |e: &Expr| -> bool {
            matches!(
                &e.kind,
                ExprKind::MethodCall(__mc)
                    if { let MethodCallExpr { receiver, method, args, ty_args } = __mc.as_ref(); method == "into_inner"
                        && args.is_empty()
                        && ty_args.is_empty()
                        && is_var_path(receiver, var) })
        };
        let check_expr_usage = |this: &mut Self, e: &Expr, exp: Option<TypeId>| -> Option<TypeId> {
            if is_into_inner(e) {
                return exp;
            }
            if let ExprKind::Tuple(es) = &e.kind
                && let Some(et) = exp
                && let TypeKind::Tuple(tt) = this.sema.types.get(et).clone()
                && tt.elems.len() == es.len()
            {
                for (sub, &sub_ty) in es.iter().zip(tt.elems.iter()) {
                    if is_into_inner(sub) {
                        return Some(sub_ty);
                    }
                }
            }
            if let ExprKind::IfLet(__il) = &e.kind
                && let IfLetExpr {
                    pat,
                    scrutinee,
                    then_blk,
                    ..
                } = __il.as_ref()
                && is_into_inner(scrutinee)
                && let PatKind::TupleStruct(__ts) = &pat.kind
                && let TupleStructPat { path, elems, .. } = __ts.as_ref()
                && elems.len() == 1
                && path.last().map(String::as_str) == Some("Some")
                && let PatKind::Ident {
                    name: bname,
                    subpat: None,
                    ..
                } = &elems[0].kind
                && let Some(inner_ty) =
                    this.infer_local_hint(bname, &then_blk.stmts, then_blk.tail.as_deref(), exp)
                && let Some(opt_gid) = this.sema.core_option_gid()
            {
                return this
                    .sema
                    .instantiate_generic_type_mono(opt_gid, vec![MonoArg::Type(inner_ty)], e.span)
                    .ok();
            }
            None
        };
        for st in rem_stmts {
            match &st.kind {
                StmtKind::Expr { expr, .. } => {
                    if let Some(t) = check_expr_usage(self, expr, None) {
                        return Some(t);
                    }
                }
                StmtKind::Let(__ls)
                    if let LetStmt {
                        ty, init: Some(ie), ..
                    } = __ls.as_ref() =>
                {
                    let ann = ty
                        .as_ref()
                        .filter(|te| !type_expr_has_infer(te))
                        .and_then(|te| self.sema.resolve_type(te, self.mod_id, self.self_ty).ok());
                    if let Some(t) = check_expr_usage(self, ie, ann) {
                        return Some(t);
                    }
                }
                _ => {}
            }
        }
        if let Some(t) = tail {
            return check_expr_usage(self, t, block_expected);
        }
        None
    }

    fn infer_wrapped_none_option_ty(
        &mut self,
        name: &str,
        opt_gid: GenericTypeId,
        stmts: &[Stmt],
        tail: Option<&Expr>,
        block_expected: Option<TypeId>,
        span: Span,
    ) -> Option<TypeId> {
        let is_wrapped_access = |e: &Expr| -> bool {
            let mut cur = e;
            loop {
                match &cur.kind {
                    ExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr,
                    } => cur = expr,
                    ExprKind::MethodCall(__mc5)
                        if let MethodCallExpr {
                            receiver,
                            method,
                            args,
                            ..
                        } = __mc5.as_ref()
                            && args.is_empty()
                            && matches!(
                                method.as_str(),
                                "take" | "clone" | "as_ref" | "as_mut"
                            ) =>
                    {
                        cur = receiver;
                    }
                    _ => break,
                }
            }
            if let ExprKind::MethodCall(__mc) = &cur.kind
                && let MethodCallExpr {
                    receiver,
                    method,
                    args,
                    ..
                } = __mc.as_ref()
                && args.is_empty()
                && matches!(
                    method.as_str(),
                    "lock" | "write" | "read" | "borrow_mut" | "borrow" | "into_inner" | "unwrap"
                )
            {
                if is_var_path(receiver, name) {
                    return true;
                }
                if let ExprKind::MethodCall(__mc) = &receiver.kind
                    && let MethodCallExpr {
                        receiver: r2,
                        method: m2,
                        args: a2,
                        ..
                    } = __mc.as_ref()
                    && a2.is_empty()
                    && matches!(m2.as_str(), "lock" | "write" | "read")
                    && is_var_path(r2, name)
                {
                    return true;
                }
            }
            false
        };
        let mut try_if_let_some = |expr: &Expr, exp_opt: Option<TypeId>| -> Option<TypeId> {
            let ExprKind::IfLet(__il) = &expr.kind else {
                return None;
            };
            let IfLetExpr {
                pat,
                scrutinee,
                then_blk,
                ..
            } = __il.as_ref();
            if !is_wrapped_access(scrutinee) {
                return None;
            }
            let PatKind::TupleStruct(__ts) = &pat.kind else {
                return None;
            };
            let TupleStructPat { path, elems, .. } = __ts.as_ref();
            if elems.len() != 1 || path.last().map(String::as_str) != Some("Some") {
                return None;
            }
            let PatKind::Ident {
                name: bname,
                subpat: None,
                ..
            } = &elems[0].kind
            else {
                return None;
            };
            let t = self.scan_stmts_for_var_hint(
                bname,
                &then_blk.stmts,
                then_blk.tail.as_deref(),
                exp_opt,
            )?;
            (!self.sema.types.is_unsized(t)).then_some(t)
        };
        if let Some(te) = tail
            && let Some(t) = try_if_let_some(te, block_expected)
        {
            return self
                .sema
                .instantiate_generic_type_mono(opt_gid, vec![MonoArg::Type(t)], span)
                .ok();
        }
        for st in stmts {
            if let StmtKind::Expr { expr, .. } = &st.kind
                && let Some(t) = try_if_let_some(expr, None)
            {
                return self
                    .sema
                    .instantiate_generic_type_mono(opt_gid, vec![MonoArg::Type(t)], span)
                    .ok();
            }
        }
        fn scan_some_assign(
            this: &mut BodyChecker<'_>,
            name: &str,
            expr: &Expr,
            is_acc: &dyn Fn(&Expr) -> bool,
        ) -> Option<TypeId> {
            match &expr.kind {
                ExprKind::Assign { lhs, rhs } if is_acc(lhs) => {
                    if let ExprKind::Call { callee, args } = &rhs.kind
                        && args.len() == 1
                        && let ExprKind::Path { segs, .. } = &callee.kind
                        && segs.last().map(String::as_str) == Some("Some")
                    {
                        return this.quick_infer_expr_ty(&args[0]);
                    }
                    None
                }
                ExprKind::MethodCall(__mc) => {
                    let MethodCallExpr {
                        receiver,
                        method,
                        args,
                        ..
                    } = __mc.as_ref();
                    if is_var_path(receiver, name)
                        && matches!(method.as_str(), "set" | "replace")
                        && args.len() == 1
                        && let ExprKind::Call {
                            callee,
                            args: sargs,
                        } = &args[0].kind
                        && sargs.len() == 1
                        && let ExprKind::Path { segs, .. } = &callee.kind
                        && segs.last().map(String::as_str) == Some("Some")
                    {
                        return this.quick_infer_expr_ty(&sargs[0]);
                    }
                    if is_acc(receiver)
                        && matches!(method.as_str(), "replace" | "insert")
                        && args.len() == 1
                        && let Some(t) = this.quick_infer_expr_ty(&args[0])
                    {
                        return Some(t);
                    }
                    scan_some_assign(this, name, receiver, is_acc).or_else(|| {
                        args.iter()
                            .find_map(|a| scan_some_assign(this, name, a, is_acc))
                    })
                }
                ExprKind::Call { callee, args } => scan_some_assign(this, name, callee, is_acc)
                    .or_else(|| {
                        args.iter()
                            .find_map(|a| scan_some_assign(this, name, a, is_acc))
                    }),
                ExprKind::Closure { body, .. } => scan_some_assign(this, name, body, is_acc),
                ExprKind::Block { block, .. } | ExprKind::Loop { body: block, .. } => block
                    .stmts
                    .iter()
                    .find_map(|s| match &s.kind {
                        StmtKind::Expr { expr, .. } => scan_some_assign(this, name, expr, is_acc),
                        StmtKind::Let(__ls)
                            if let LetStmt { init: Some(ie), .. } = __ls.as_ref() =>
                        {
                            scan_some_assign(this, name, ie, is_acc)
                        }
                        _ => None,
                    })
                    .or_else(|| {
                        block
                            .tail
                            .as_deref()
                            .and_then(|t| scan_some_assign(this, name, t, is_acc))
                    }),
                ExprKind::While(__wh) => {
                    let WhileExpr { body: block, .. } = __wh.as_ref();
                    block
                        .stmts
                        .iter()
                        .find_map(|s| match &s.kind {
                            StmtKind::Expr { expr, .. } => {
                                scan_some_assign(this, name, expr, is_acc)
                            }
                            StmtKind::Let(__ls)
                                if let LetStmt { init: Some(ie), .. } = __ls.as_ref() =>
                            {
                                scan_some_assign(this, name, ie, is_acc)
                            }
                            _ => None,
                        })
                        .or_else(|| {
                            block
                                .tail
                                .as_deref()
                                .and_then(|t| scan_some_assign(this, name, t, is_acc))
                        })
                }
                ExprKind::WhileLet(__wl) => {
                    let WhileLetExpr { body: block, .. } = __wl.as_ref();
                    block
                        .stmts
                        .iter()
                        .find_map(|s| match &s.kind {
                            StmtKind::Expr { expr, .. } => {
                                scan_some_assign(this, name, expr, is_acc)
                            }
                            StmtKind::Let(__ls)
                                if let LetStmt { init: Some(ie), .. } = __ls.as_ref() =>
                            {
                                scan_some_assign(this, name, ie, is_acc)
                            }
                            _ => None,
                        })
                        .or_else(|| {
                            block
                                .tail
                                .as_deref()
                                .and_then(|t| scan_some_assign(this, name, t, is_acc))
                        })
                }
                ExprKind::For(__fe) => {
                    let ForExpr { body: block, .. } = __fe.as_ref();
                    block
                        .stmts
                        .iter()
                        .find_map(|s| match &s.kind {
                            StmtKind::Expr { expr, .. } => {
                                scan_some_assign(this, name, expr, is_acc)
                            }
                            StmtKind::Let(__ls)
                                if let LetStmt { init: Some(ie), .. } = __ls.as_ref() =>
                            {
                                scan_some_assign(this, name, ie, is_acc)
                            }
                            _ => None,
                        })
                        .or_else(|| {
                            block
                                .tail
                                .as_deref()
                                .and_then(|t| scan_some_assign(this, name, t, is_acc))
                        })
                }
                ExprKind::If {
                    cond,
                    then_blk,
                    else_expr,
                } => scan_some_assign(this, name, cond, is_acc)
                    .or_else(|| {
                        then_blk
                            .stmts
                            .iter()
                            .find_map(|s| match &s.kind {
                                StmtKind::Expr { expr, .. } => {
                                    scan_some_assign(this, name, expr, is_acc)
                                }
                                _ => None,
                            })
                            .or_else(|| {
                                then_blk
                                    .tail
                                    .as_deref()
                                    .and_then(|t| scan_some_assign(this, name, t, is_acc))
                            })
                    })
                    .or_else(|| {
                        else_expr
                            .as_deref()
                            .and_then(|e| scan_some_assign(this, name, e, is_acc))
                    }),
                ExprKind::IfLet(__il) => {
                    let IfLetExpr {
                        pat,
                        scrutinee,
                        then_blk,
                        else_expr,
                    } = __il.as_ref();
                    let mark = this.hint_env.len();
                    if let Some(sty) = this.quick_infer_expr_ty(scrutinee) {
                        this.push_pat_hint_bindings(pat, sty, name);
                    }
                    let r = then_blk
                        .stmts
                        .iter()
                        .find_map(|s| match &s.kind {
                            StmtKind::Expr { expr, .. } => {
                                scan_some_assign(this, name, expr, is_acc)
                            }
                            _ => None,
                        })
                        .or_else(|| {
                            then_blk
                                .tail
                                .as_deref()
                                .and_then(|t| scan_some_assign(this, name, t, is_acc))
                        });
                    this.hint_env.truncate(mark);
                    r.or_else(|| {
                        else_expr
                            .as_deref()
                            .and_then(|e| scan_some_assign(this, name, e, is_acc))
                    })
                }
                _ => None,
            }
        }
        for st in stmts {
            let e_opt = match &st.kind {
                StmtKind::Expr { expr, .. } => Some(expr),
                StmtKind::Let(__ls) if let LetStmt { init: Some(ie), .. } = __ls.as_ref() => {
                    Some(ie)
                }
                _ => None,
            };
            if let Some(e) = e_opt
                && let Some(t) = scan_some_assign(self, name, e, &is_wrapped_access)
                && !self.sema.types.is_unsized(t)
            {
                return self
                    .sema
                    .instantiate_generic_type_mono(opt_gid, vec![MonoArg::Type(t)], span)
                    .ok();
            }
        }
        None
    }

    fn infer_wrapped_empty_vec_ty(
        &mut self,
        name: &str,
        vec_gid: GenericTypeId,
        stmts: &[Stmt],
        tail: Option<&Expr>,
        default_nums: bool,
        span: Span,
    ) -> Option<TypeId> {
        fn is_locked_var(e: &Expr, names: &[String]) -> bool {
            let mut cur = e;
            for _ in 0..4 {
                match &cur.kind {
                    ExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr,
                    } => cur = expr,
                    ExprKind::MethodCall(__mc)
                        if let MethodCallExpr {
                            receiver,
                            method,
                            args,
                            ..
                        } = __mc.as_ref()
                            && args.is_empty()
                            && matches!(
                                method.as_str(),
                                "lock"
                                    | "write"
                                    | "read"
                                    | "borrow_mut"
                                    | "borrow"
                                    | "unwrap"
                                    | "expect"
                            ) =>
                    {
                        cur = receiver;
                    }
                    _ => break,
                }
            }
            names.iter().any(|n| is_var_path(cur, n))
        }
        fn scan_e(
            this: &mut BodyChecker<'_>,
            names: &mut Vec<String>,
            e: &Expr,
            default_nums: bool,
        ) -> Option<TypeId> {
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
                        && is_locked_var(receiver, names)
                        && let Some(et) = this.quick_infer_expr_ty_ex(&args[0], default_nums)
                        && !this.sema.types.is_unsized(et)
                    {
                        return Some(et);
                    }
                    scan_e(this, names, receiver, default_nums).or_else(|| {
                        args.iter()
                            .find_map(|a| scan_e(this, names, a, default_nums))
                    })
                }
                ExprKind::Call { callee, args } => scan_e(this, names, callee, default_nums)
                    .or_else(|| {
                        args.iter()
                            .find_map(|a| scan_e(this, names, a, default_nums))
                    }),
                ExprKind::Block { block, .. } | ExprKind::Loop { body: block, .. } => scan_s(
                    this,
                    names,
                    &block.stmts,
                    block.tail.as_deref(),
                    default_nums,
                ),
                ExprKind::While(__wh) => {
                    let WhileExpr { body: block, .. } = __wh.as_ref();
                    scan_s(
                        this,
                        names,
                        &block.stmts,
                        block.tail.as_deref(),
                        default_nums,
                    )
                }
                ExprKind::WhileLet(__wl) => {
                    let WhileLetExpr { body: block, .. } = __wl.as_ref();
                    scan_s(
                        this,
                        names,
                        &block.stmts,
                        block.tail.as_deref(),
                        default_nums,
                    )
                }
                ExprKind::For(__fe) => {
                    let ForExpr { body: block, .. } = __fe.as_ref();
                    scan_s(
                        this,
                        names,
                        &block.stmts,
                        block.tail.as_deref(),
                        default_nums,
                    )
                }
                ExprKind::If {
                    cond,
                    then_blk,
                    else_expr,
                } => scan_e(this, names, cond, default_nums)
                    .or_else(|| {
                        scan_s(
                            this,
                            names,
                            &then_blk.stmts,
                            then_blk.tail.as_deref(),
                            default_nums,
                        )
                    })
                    .or_else(|| {
                        else_expr
                            .as_deref()
                            .and_then(|el| scan_e(this, names, el, default_nums))
                    }),
                ExprKind::IfLet(__il) => {
                    let IfLetExpr {
                        pat,
                        scrutinee,
                        then_blk,
                        else_expr,
                    } = __il.as_ref();
                    scan_e(this, names, scrutinee, default_nums)
                        .or_else(|| {
                            let sty = this
                                .quick_infer_expr_ty_ex(scrutinee, default_nums)
                                .or_else(|| match &pat.kind {
                                    PatKind::Path(path) => this
                                        .sema
                                        .resolve_enum_variant_path(path, this.mod_id, this.self_ty)
                                        .map(|(ety, _)| ety),
                                    PatKind::Struct(__sp) => {
                                        let StructPat { path, .. } = __sp.as_ref();
                                        this.sema
                                            .resolve_enum_variant_path(
                                                path,
                                                this.mod_id,
                                                this.self_ty,
                                            )
                                            .map(|(ety, _)| ety)
                                    }
                                    PatKind::TupleStruct(__ts) => {
                                        let TupleStructPat { path, .. } = __ts.as_ref();
                                        this.sema
                                            .resolve_enum_variant_path(
                                                path,
                                                this.mod_id,
                                                this.self_ty,
                                            )
                                            .map(|(ety, _)| ety)
                                    }
                                    _ => None,
                                });
                            let mark = this.hint_env.len();
                            if let Some(st) = sty {
                                this.push_pat_hint_bindings(pat, st, "");
                            }
                            let res = scan_s(
                                this,
                                names,
                                &then_blk.stmts,
                                then_blk.tail.as_deref(),
                                default_nums,
                            );
                            this.hint_env.truncate(mark);
                            res
                        })
                        .or_else(|| {
                            else_expr
                                .as_deref()
                                .and_then(|el| scan_e(this, names, el, default_nums))
                        })
                }
                ExprKind::Match { scrutinee, arms } => {
                    if let Some(t) = scan_e(this, names, scrutinee, default_nums) {
                        return Some(t);
                    }
                    let sty = this
                        .quick_infer_expr_ty_ex(scrutinee, default_nums)
                        .or_else(|| {
                            arms.iter().find_map(|a| match &a.pat.kind {
                                PatKind::Path(path) => this
                                    .sema
                                    .resolve_enum_variant_path(path, this.mod_id, this.self_ty)
                                    .map(|(ety, _)| ety),
                                PatKind::Struct(__sp) => {
                                    let StructPat { path, .. } = __sp.as_ref();
                                    this.sema
                                        .resolve_enum_variant_path(path, this.mod_id, this.self_ty)
                                        .map(|(ety, _)| ety)
                                }
                                PatKind::TupleStruct(__ts) => {
                                    let TupleStructPat { path, .. } = __ts.as_ref();
                                    this.sema
                                        .resolve_enum_variant_path(path, this.mod_id, this.self_ty)
                                        .map(|(ety, _)| ety)
                                }
                                _ => None,
                            })
                        });
                    for a in arms {
                        let mark = this.hint_env.len();
                        if let Some(st) = sty {
                            this.push_pat_hint_bindings(&a.pat, st, "");
                        }
                        let res = scan_e(this, names, &a.body, default_nums);
                        this.hint_env.truncate(mark);
                        if res.is_some() {
                            return res;
                        }
                    }
                    None
                }
                ExprKind::Closure { body, .. }
                | ExprKind::Unary { expr: body, .. }
                | ExprKind::Try(body) => scan_e(this, names, body, default_nums),
                ExprKind::Tuple(es) | ExprKind::Array(es) => {
                    es.iter().find_map(|x| scan_e(this, names, x, default_nums))
                }
                _ => None,
            }
        }
        fn scan_s(
            this: &mut BodyChecker<'_>,
            names: &mut Vec<String>,
            stmts: &[Stmt],
            tail: Option<&Expr>,
            default_nums: bool,
        ) -> Option<TypeId> {
            let names_mark = names.len();
            let env_mark = this.hint_env.len();
            for st in stmts {
                match &st.kind {
                    StmtKind::Expr { expr, .. } => {
                        if let Some(t) = scan_e(this, names, expr, default_nums) {
                            this.hint_env.truncate(env_mark);
                            names.truncate(names_mark);
                            return Some(t);
                        }
                    }
                    StmtKind::Let(__ls) => {
                        let LetStmt { pat, ty, init, .. } = __ls.as_ref();
                        if let Some(ie) = init {
                            if let PatKind::Ident {
                                name: alias,
                                subpat: None,
                                ..
                            } = &pat.kind
                                && let ExprKind::MethodCall(__mc) = &ie.kind
                                && let MethodCallExpr {
                                    receiver,
                                    method,
                                    args,
                                    ..
                                } = __mc.as_ref()
                                && method == "clone"
                                && args.is_empty()
                                && names.iter().any(|n| is_var_path(receiver, n))
                            {
                                if !names.iter().any(|n| n == alias) {
                                    names.push(alias.clone());
                                }
                                continue;
                            }
                            if let Some(t) = scan_e(this, names, ie, default_nums) {
                                this.hint_env.truncate(env_mark);
                                names.truncate(names_mark);
                                return Some(t);
                            }
                        }
                        let bty = ty
                            .as_ref()
                            .filter(|te| !type_expr_has_infer(te))
                            .and_then(|te| {
                                this.sema.resolve_type(te, this.mod_id, this.self_ty).ok()
                            })
                            .or_else(|| {
                                init.as_ref()
                                    .and_then(|ie| this.quick_infer_expr_ty_ex(ie, default_nums))
                            });
                        if let Some(bt) = bty {
                            this.push_pat_hint_bindings(pat, bt, "");
                        }
                    }
                    _ => {}
                }
            }
            let res = tail.and_then(|t| scan_e(this, names, t, default_nums));
            this.hint_env.truncate(env_mark);
            names.truncate(names_mark);
            res
        }
        let mut names = vec![String::from(name)];
        let elem_ty = scan_s(self, &mut names, stmts, tail, default_nums)?;
        self.sema
            .instantiate_generic_type_mono(vec_gid, vec![MonoArg::Type(elem_ty)], span)
            .ok()
    }

    #[allow(clippy::too_many_arguments)]
    fn infer_wrapped_generic_ctor_ty(
        &mut self,
        name: &str,
        gid: GenericTypeId,
        ctor_name: &str,
        ctor_args: &[Expr],
        stmts: &[Stmt],
        tail: Option<&Expr>,
        default_nums: bool,
        span: Span,
    ) -> Option<TypeId> {
        let tpl = self.sema.generic_types[gid.0 as usize].clone();
        if tpl.generics.is_empty() {
            return None;
        }
        let mut inf_t: BTreeMap<String, TypeId> = BTreeMap::new();
        let mut inf_c: BTreeMap<String, (i128, TypeId)> = BTreeMap::new();
        // Seed generic params already determined by constructor arguments (e.g. `Network::new(rng.clone())`).
        if let Some((_, imp, fdecl, _)) = self
            .sema
            .find_generic_impl_for_type_template(gid, ctor_name)
        {
            let mut ctor_t = BTreeMap::new();
            let mut ctor_c = BTreeMap::new();
            let non_self_ps: Vec<&TypeExpr> = fdecl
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
            for (a, pte) in ctor_args.iter().zip(non_self_ps.iter()) {
                if let Some(at) = self.quick_infer_expr_ty_ex(a, default_nums) {
                    self.sema.unify_type_expr(
                        pte,
                        at,
                        &imp.block.generics,
                        &mut ctor_t,
                        &mut ctor_c,
                        imp.mod_id,
                        None,
                    );
                }
            }
            if let TypeExprKind::Path { args: targs, .. } = &imp.block.target.kind {
                for (gp, ta) in tpl.generics.iter().zip(targs.iter()) {
                    if let (
                        GenericParam::Type(__tp),
                        GenericArg::Type(TypeExpr {
                            kind: TypeExprKind::Path { segs, args },
                            ..
                        }),
                    ) = (gp, ta)
                        && let TypeGenericParam { name: tname, .. } = __tp.as_ref()
                        && segs.len() == 1
                        && args.is_empty()
                        && let Some(&sty) = ctor_t.get(&segs[0])
                    {
                        inf_t.insert(tname.clone(), sty);
                    }
                }
            }
        }
        let all_bound = |it: &BTreeMap<String, TypeId>, ic: &BTreeMap<String, (i128, TypeId)>| {
            tpl.generics.iter().all(|gp| match gp {
                GenericParam::Type(__tp) => {
                    let TypeGenericParam { name, .. } = __tp.as_ref();
                    it.contains_key(name)
                }
                GenericParam::Const(__cp) => {
                    let ConstGenericParam { name, .. } = __cp.as_ref();
                    ic.contains_key(name)
                }
            })
        };
        fn is_locked_var(e: &Expr, names: &[String]) -> bool {
            let mut cur = e;
            for _ in 0..4 {
                match &cur.kind {
                    ExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr,
                    } => cur = expr,
                    ExprKind::MethodCall(__mc)
                        if let MethodCallExpr {
                            receiver,
                            method,
                            args,
                            ..
                        } = __mc.as_ref()
                            && args.is_empty()
                            && matches!(
                                method.as_str(),
                                "lock"
                                    | "write"
                                    | "read"
                                    | "borrow_mut"
                                    | "borrow"
                                    | "unwrap"
                                    | "expect"
                            ) =>
                    {
                        cur = receiver;
                    }
                    _ => break,
                }
            }
            names.iter().any(|n| is_var_path(cur, n))
        }
        #[allow(clippy::too_many_arguments)]
        fn scan_e(
            this: &mut BodyChecker<'_>,
            gid: GenericTypeId,
            tpl_gens: &[GenericParam],
            names: &mut Vec<String>,
            e: &Expr,
            default_nums: bool,
            inf_t: &mut BTreeMap<String, TypeId>,
            inf_c: &mut BTreeMap<String, (i128, TypeId)>,
        ) {
            match &e.kind {
                ExprKind::MethodCall(__mc) => {
                    let MethodCallExpr {
                        receiver,
                        method,
                        args,
                        ..
                    } = __mc.as_ref();
                    if !args.is_empty()
                        && is_locked_var(receiver, names)
                        && let Some((_, imp, fdecl, _)) =
                            this.sema.find_generic_impl_for_type_template(gid, method)
                    {
                        let non_self_ps: Vec<&TypeExpr> = fdecl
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
                        let mut m_t = BTreeMap::new();
                        let mut m_c = BTreeMap::new();
                        for (a, pte) in args.iter().zip(non_self_ps.iter()) {
                            if let Some(at) = this.quick_infer_expr_ty_ex(a, default_nums) {
                                this.sema.unify_type_expr(
                                    pte,
                                    at,
                                    &imp.block.generics,
                                    &mut m_t,
                                    &mut m_c,
                                    imp.mod_id,
                                    None,
                                );
                            }
                        }
                        if let TypeExprKind::Path { args: targs, .. } = &imp.block.target.kind {
                            for (gp, ta) in tpl_gens.iter().zip(targs.iter()) {
                                if let (
                                    GenericParam::Type(__tp),
                                    GenericArg::Type(TypeExpr {
                                        kind: TypeExprKind::Path { segs, args },
                                        ..
                                    }),
                                ) = (gp, ta)
                                    && let TypeGenericParam { name: tname, .. } = __tp.as_ref()
                                    && segs.len() == 1
                                    && args.is_empty()
                                    && let Some(&sty) = m_t.get(&segs[0])
                                    && !this.sema.types.is_unsized(sty)
                                {
                                    inf_t.entry(tname.clone()).or_insert(sty);
                                }
                            }
                        }
                    }
                    scan_e(
                        this,
                        gid,
                        tpl_gens,
                        names,
                        receiver,
                        default_nums,
                        inf_t,
                        inf_c,
                    );
                    for a in args {
                        scan_e(this, gid, tpl_gens, names, a, default_nums, inf_t, inf_c);
                    }
                }
                ExprKind::Call { callee, args } => {
                    scan_e(
                        this,
                        gid,
                        tpl_gens,
                        names,
                        callee,
                        default_nums,
                        inf_t,
                        inf_c,
                    );
                    for a in args {
                        scan_e(this, gid, tpl_gens, names, a, default_nums, inf_t, inf_c);
                    }
                }
                ExprKind::Block { block, .. } | ExprKind::Loop { body: block, .. } => {
                    scan_s(
                        this,
                        gid,
                        tpl_gens,
                        names,
                        &block.stmts,
                        block.tail.as_deref(),
                        default_nums,
                        inf_t,
                        inf_c,
                    );
                }
                ExprKind::While(__wh) => {
                    let WhileExpr { body: block, .. } = __wh.as_ref();
                    scan_s(
                        this,
                        gid,
                        tpl_gens,
                        names,
                        &block.stmts,
                        block.tail.as_deref(),
                        default_nums,
                        inf_t,
                        inf_c,
                    );
                }
                ExprKind::WhileLet(__wl) => {
                    let WhileLetExpr { body: block, .. } = __wl.as_ref();
                    scan_s(
                        this,
                        gid,
                        tpl_gens,
                        names,
                        &block.stmts,
                        block.tail.as_deref(),
                        default_nums,
                        inf_t,
                        inf_c,
                    );
                }
                ExprKind::For(__fe) => {
                    let ForExpr { body: block, .. } = __fe.as_ref();
                    scan_s(
                        this,
                        gid,
                        tpl_gens,
                        names,
                        &block.stmts,
                        block.tail.as_deref(),
                        default_nums,
                        inf_t,
                        inf_c,
                    );
                }
                ExprKind::If {
                    cond,
                    then_blk,
                    else_expr,
                } => {
                    scan_e(this, gid, tpl_gens, names, cond, default_nums, inf_t, inf_c);
                    scan_s(
                        this,
                        gid,
                        tpl_gens,
                        names,
                        &then_blk.stmts,
                        then_blk.tail.as_deref(),
                        default_nums,
                        inf_t,
                        inf_c,
                    );
                    if let Some(el) = else_expr {
                        scan_e(this, gid, tpl_gens, names, el, default_nums, inf_t, inf_c);
                    }
                }
                ExprKind::IfLet(__il) => {
                    let IfLetExpr {
                        pat,
                        scrutinee,
                        then_blk,
                        else_expr,
                    } = __il.as_ref();
                    scan_e(
                        this,
                        gid,
                        tpl_gens,
                        names,
                        scrutinee,
                        default_nums,
                        inf_t,
                        inf_c,
                    );
                    let sty = this
                        .quick_infer_expr_ty_ex(scrutinee, default_nums)
                        .or_else(|| match &pat.kind {
                            PatKind::Path(path) => this
                                .sema
                                .resolve_enum_variant_path(path, this.mod_id, this.self_ty)
                                .map(|(ety, _)| ety),
                            PatKind::Struct(__sp) => {
                                let StructPat { path, .. } = __sp.as_ref();
                                this.sema
                                    .resolve_enum_variant_path(path, this.mod_id, this.self_ty)
                                    .map(|(ety, _)| ety)
                            }
                            PatKind::TupleStruct(__ts) => {
                                let TupleStructPat { path, .. } = __ts.as_ref();
                                this.sema
                                    .resolve_enum_variant_path(path, this.mod_id, this.self_ty)
                                    .map(|(ety, _)| ety)
                            }
                            _ => None,
                        });
                    let mark = this.hint_env.len();
                    if let Some(st) = sty {
                        this.push_pat_hint_bindings(pat, st, "");
                    }
                    scan_s(
                        this,
                        gid,
                        tpl_gens,
                        names,
                        &then_blk.stmts,
                        then_blk.tail.as_deref(),
                        default_nums,
                        inf_t,
                        inf_c,
                    );
                    this.hint_env.truncate(mark);
                    if let Some(el) = else_expr {
                        scan_e(this, gid, tpl_gens, names, el, default_nums, inf_t, inf_c);
                    }
                }
                ExprKind::Match { scrutinee, arms } => {
                    scan_e(
                        this,
                        gid,
                        tpl_gens,
                        names,
                        scrutinee,
                        default_nums,
                        inf_t,
                        inf_c,
                    );
                    let sty = this
                        .quick_infer_expr_ty_ex(scrutinee, default_nums)
                        .or_else(|| {
                            arms.iter().find_map(|a| match &a.pat.kind {
                                PatKind::Path(path) => this
                                    .sema
                                    .resolve_enum_variant_path(path, this.mod_id, this.self_ty)
                                    .map(|(ety, _)| ety),
                                PatKind::Struct(__sp) => {
                                    let StructPat { path, .. } = __sp.as_ref();
                                    this.sema
                                        .resolve_enum_variant_path(path, this.mod_id, this.self_ty)
                                        .map(|(ety, _)| ety)
                                }
                                PatKind::TupleStruct(__ts) => {
                                    let TupleStructPat { path, .. } = __ts.as_ref();
                                    this.sema
                                        .resolve_enum_variant_path(path, this.mod_id, this.self_ty)
                                        .map(|(ety, _)| ety)
                                }
                                _ => None,
                            })
                        });
                    for a in arms {
                        let mark = this.hint_env.len();
                        if let Some(st) = sty {
                            this.push_pat_hint_bindings(&a.pat, st, "");
                        }
                        scan_e(
                            this,
                            gid,
                            tpl_gens,
                            names,
                            &a.body,
                            default_nums,
                            inf_t,
                            inf_c,
                        );
                        this.hint_env.truncate(mark);
                    }
                }
                ExprKind::Closure { body, .. }
                | ExprKind::Unary { expr: body, .. }
                | ExprKind::Try(body) => {
                    scan_e(this, gid, tpl_gens, names, body, default_nums, inf_t, inf_c);
                }
                ExprKind::Tuple(es) | ExprKind::Array(es) => {
                    for x in es {
                        scan_e(this, gid, tpl_gens, names, x, default_nums, inf_t, inf_c);
                    }
                }
                _ => {}
            }
        }
        #[allow(clippy::too_many_arguments)]
        fn scan_s(
            this: &mut BodyChecker<'_>,
            gid: GenericTypeId,
            tpl_gens: &[GenericParam],
            names: &mut Vec<String>,
            stmts: &[Stmt],
            tail: Option<&Expr>,
            default_nums: bool,
            inf_t: &mut BTreeMap<String, TypeId>,
            inf_c: &mut BTreeMap<String, (i128, TypeId)>,
        ) {
            let names_mark = names.len();
            let env_mark = this.hint_env.len();
            for st in stmts {
                match &st.kind {
                    StmtKind::Expr { expr, .. } => {
                        scan_e(this, gid, tpl_gens, names, expr, default_nums, inf_t, inf_c);
                    }
                    StmtKind::Let(__ls) => {
                        let LetStmt { pat, ty, init, .. } = __ls.as_ref();
                        if let Some(ie) = init {
                            if let PatKind::Ident {
                                name: alias,
                                subpat: None,
                                ..
                            } = &pat.kind
                                && let ExprKind::MethodCall(__mc) = &ie.kind
                                && let MethodCallExpr {
                                    receiver,
                                    method,
                                    args,
                                    ..
                                } = __mc.as_ref()
                                && method == "clone"
                                && args.is_empty()
                                && names.iter().any(|n| is_var_path(receiver, n))
                            {
                                if !names.iter().any(|n| n == alias) {
                                    names.push(alias.clone());
                                }
                                continue;
                            }
                            scan_e(this, gid, tpl_gens, names, ie, default_nums, inf_t, inf_c);
                        }
                        let bty = ty
                            .as_ref()
                            .filter(|te| !type_expr_has_infer(te))
                            .and_then(|te| {
                                this.sema.resolve_type(te, this.mod_id, this.self_ty).ok()
                            })
                            .or_else(|| {
                                init.as_ref()
                                    .and_then(|ie| this.quick_infer_expr_ty_ex(ie, default_nums))
                            });
                        if let Some(bt) = bty {
                            this.push_pat_hint_bindings(pat, bt, "");
                        }
                    }
                    _ => {}
                }
            }
            if let Some(t) = tail {
                scan_e(this, gid, tpl_gens, names, t, default_nums, inf_t, inf_c);
            }
            this.hint_env.truncate(env_mark);
            names.truncate(names_mark);
        }
        let mut names = vec![String::from(name)];
        if !all_bound(&inf_t, &inf_c) {
            scan_s(
                self,
                gid,
                &tpl.generics,
                &mut names,
                stmts,
                tail,
                default_nums,
                &mut inf_t,
                &mut inf_c,
            );
        }
        if !all_bound(&inf_t, &inf_c) {
            return None;
        }
        let mut margs = Vec::with_capacity(tpl.generics.len());
        for gp in &tpl.generics {
            match gp {
                GenericParam::Type(__tp) => {
                    let TypeGenericParam { name, .. } = __tp.as_ref();
                    margs.push(MonoArg::Type(inf_t[name]))
                }
                GenericParam::Const(__cp) => {
                    let ConstGenericParam { name, .. } = __cp.as_ref();
                    margs.push(MonoArg::Const(inf_c[name].0))
                }
            }
        }
        self.sema
            .instantiate_generic_type_mono(gid, margs, span)
            .ok()
    }
}
