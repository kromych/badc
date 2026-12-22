//! Destructuring `let` pattern hint inference (struct, tuple-struct, and tuple patterns).

use super::*;

impl<'a> BodyChecker<'a> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn infer_let_destructure_hints(
        &mut self,
        pat: &Pat,
        init: &Option<Expr>,
        block: &Block,
        stmt_idx: usize,
        expected: Option<TypeId>,
        partial_ann: Option<&TypeExpr>,
        ann_ty: Option<TypeId>,
        mut hint_ty: Option<TypeId>,
    ) -> Option<TypeId> {
        if ann_ty.is_none()
            && let Some((ref_mut_opt, path, pat_targs)) = match &pat.kind {
                PatKind::Struct(__sp) => {
                    let StructPat { path, ty_args, .. } = __sp.as_ref();
                    Some((None, path.as_slice(), ty_args.as_slice()))
                }
                PatKind::TupleStruct(__ts) => {
                    let TupleStructPat { path, .. } = __ts.as_ref();
                    Some((None, path.as_slice(), &[][..]))
                }
                PatKind::Ref { mutable, inner } => match &inner.kind {
                    PatKind::Struct(__sp) => {
                        let StructPat { path, ty_args, .. } = __sp.as_ref();
                        Some((Some(*mutable), path.as_slice(), ty_args.as_slice()))
                    }
                    PatKind::TupleStruct(__ts) => {
                        let TupleStructPat { path, .. } = __ts.as_ref();
                        Some((Some(*mutable), path.as_slice(), &[][..]))
                    }
                    _ => None,
                },
                _ => None,
            }
            && let Some(ie) = init
            && (expr_needs_inference_hint(ie) || self.expr_has_unbound_generic_ret(ie))
        {
            hint_ty = if !pat_targs.is_empty() {
                let te = TypeExpr {
                    kind: TypeExprKind::Path {
                        segs: path.to_vec(),
                        args: pat_targs.to_vec().into(),
                    },
                    span: pat.span,
                };
                self.sema.resolve_type(&te, self.mod_id, self.self_ty).ok()
            } else {
                self.sema
                    .resolve_type_path(path, self.mod_id, self.self_ty)
                    .or_else(|| {
                        self.sema
                            .resolve_enum_variant_path(path, self.mod_id, self.self_ty)
                            .map(|(ety, _)| ety)
                    })
                    .or_else(|| {
                        let inner_pat_kind = match &pat.kind {
                            PatKind::Ref { inner, .. } => &inner.kind,
                            k => k,
                        };
                        let PatKind::TupleStruct(__ts) = inner_pat_kind else {
                            return None;
                        };
                        let TupleStructPat {
                            elems: ts_elems, ..
                        } = __ts.as_ref();
                        let rem = &block.stmts[stmt_idx + 1..];
                        if ts_elems.len() == 1
                            && matches!(path.last().map(String::as_str), Some("Some" | "Ok"))
                            && (path.len() == 1
                                || (path.len() == 2
                                    && matches!(path[0].as_str(), "Option" | "Result")))
                            && let PatKind::Ident {
                                name: fn_var,
                                subpat: None,
                                ..
                            } = &ts_elems[0].kind
                            && let Some(ft) =
                                self.infer_local_hint(fn_var, rem, block.tail.as_deref(), expected)
                            && !self.sema.types.is_unsized(ft)
                        {
                            if path.last().map(String::as_str) == Some("Some")
                                && let Some(ogid) = self.sema.core_option_gid()
                            {
                                return self
                                    .sema
                                    .instantiate_generic_type_mono(
                                        ogid,
                                        vec![MonoArg::Type(ft)],
                                        pat.span,
                                    )
                                    .ok();
                            }
                            if path.last().map(String::as_str) == Some("Ok") {
                                self.provisional_result_ok = Some(ft);
                                self.try_ok_hint = Some(ft);
                                return None;
                            }
                        }
                        let gid = self.sema.resolve_generic_type_path(path, self.mod_id)?;
                        let eff_gid = self.unwrap_generic_type_alias(gid);
                        let tpl = self.sema.generic_types[eff_gid.0 as usize].clone();
                        let GenericTypeKind::Struct(sd) = &tpl.kind else {
                            return None;
                        };
                        let StructKind::Tuple(tfs) = &sd.kind else {
                            return None;
                        };
                        if tfs.len() != ts_elems.len() {
                            return None;
                        }
                        let mut inf_t = BTreeMap::new();
                        let mut inf_c = BTreeMap::new();
                        for (pe, tf) in ts_elems.iter().zip(tfs.iter()) {
                            if let PatKind::Ident {
                                name: fn_var,
                                subpat: None,
                                ..
                            } = &pe.kind
                                && let Some(ft) = self.infer_local_hint(
                                    fn_var,
                                    rem,
                                    block.tail.as_deref(),
                                    expected,
                                )
                            {
                                self.sema.unify_type_expr(
                                    &tf.ty,
                                    ft,
                                    &tpl.generics,
                                    &mut inf_t,
                                    &mut inf_c,
                                    tpl.mod_id,
                                    None,
                                );
                            }
                        }
                        if inf_t.is_empty() && inf_c.is_empty() {
                            return None;
                        }
                        let (_, margs) = self
                            .finalize_generic_bindings(
                                &tpl.name,
                                &tpl.generics,
                                &inf_t,
                                &inf_c,
                                tpl.mod_id,
                                pat.span,
                            )
                            .ok()?;
                        self.sema
                            .instantiate_generic_type_mono(eff_gid, margs, pat.span)
                            .ok()
                    })
            }
            .map(|ty| match ref_mut_opt {
                Some(m) => self.sema.types.intern_ref(m, ty),
                None => ty,
            });
        } else if ann_ty.is_none()
            && let PatKind::Tuple { elems, .. } = &pat.kind
            && let Some(ie) = init
        {
            let rem = &block.stmts[stmt_idx + 1..];
            if elems.is_empty() {
                hint_ty = Some(TY_UNIT);
            } else {
                hint_ty = super::super::super::infer_cx::solve_expr::solve_tuple_binding_ty(
                    self,
                    pat,
                    ie,
                    rem,
                    block.tail.as_deref(),
                    expected,
                );
            }
            if hint_ty.is_none()
                && elems.len() == 2
                && let PatKind::Ident {
                    name: tx_name,
                    subpat: None,
                    ..
                } = &elems[0].kind
            {
                let rx_name = match &elems[1].kind {
                    PatKind::Ident {
                        name, subpat: None, ..
                    } => Some(name.as_str()),
                    _ => None,
                };
                hint_ty = self.infer_channel_ctor_hint(
                    tx_name,
                    rx_name,
                    ie,
                    rem,
                    block.tail.as_deref(),
                    expected,
                );
            }
            if hint_ty.is_none() && elems.len() >= 2 {
                let (ct_inner, had_try) = match &ie.kind {
                    ExprKind::Try(inner) => (inner.as_ref(), true),
                    _ => (ie, false),
                };
                if let ExprKind::MethodCall(__mc) = &ct_inner.kind
                    && let MethodCallExpr {
                        receiver: ct_recv,
                        method: ct_m,
                        ty_args: ct_ta,
                        args: ct_args,
                    } = __mc.as_ref()
                    && ct_m == "collect_tuple"
                    && ct_ta.is_empty()
                    && ct_args.is_empty()
                    && let Some(item_ty) = self.infer_for_iter_elem_ty(ct_recv, false)
                    && !self.sema.types.is_unsized(item_ty)
                {
                    let tup_ty = self.sema.types.intern_tuple(vec![item_ty; elems.len()]);
                    if had_try {
                        hint_ty = Some(tup_ty);
                    } else if let Some(ogid) = self.sema.core_option_gid() {
                        hint_ty = self
                            .sema
                            .instantiate_generic_type_mono(
                                ogid,
                                vec![MonoArg::Type(tup_ty)],
                                pat.span,
                            )
                            .ok();
                    }
                }
            }
            if hint_ty.is_none()
                && elems.len() == 2
                && let ExprKind::MethodCall(__mc) = &ie.kind
                && let MethodCallExpr {
                    receiver: chunk_recv,
                    method: chunk_m,
                    ty_args: chunk_ta,
                    args: chunk_args,
                } = __mc.as_ref()
                && chunk_ta.is_empty()
                && chunk_args.is_empty()
                && matches!(
                    chunk_m.as_str(),
                    "as_chunks"
                        | "as_chunks_mut"
                        | "as_rchunks"
                        | "as_rchunks_mut"
                        | "bp_as_chunks"
                        | "bp_as_chunks_mut"
                        | "bp_as_rchunks"
                )
            {
                let is_rchunk = chunk_m.contains("rchunks");
                let is_mut_c = chunk_m.ends_with("_mut");
                let chunk_slot = if is_rchunk { 1 } else { 0 };
                if let PatKind::Ident {
                    name: cname,
                    subpat: None,
                    ..
                } = &elems[chunk_slot].kind
                    && let Some(raw_chunk_ty) = {
                        let prev_ps = core::mem::replace(&mut self.hint_prefer_slice, true);
                        let res =
                            self.infer_local_hint(cname, rem, block.tail.as_deref(), expected);
                        self.hint_prefer_slice = prev_ps;
                        res
                    }
                {
                    let inner_sl = self
                        .sema
                        .types
                        .deref_inner(raw_chunk_ty)
                        .unwrap_or(raw_chunk_ty);
                    if let TypeKind::Slice(arr_ty) = *self.sema.types.get(inner_sl)
                        && let TypeKind::Array {
                            elem: base_elem, ..
                        } = *self.sema.types.get(arr_ty)
                    {
                        let chunks_ref = self.sema.types.intern_ref(is_mut_c, inner_sl);
                        let rem_sl = self.sema.types.intern_slice(base_elem);
                        let rem_ref = self.sema.types.intern_ref(is_mut_c, rem_sl);
                        hint_ty = Some(if is_rchunk {
                            self.sema.types.intern_tuple(vec![rem_ref, chunks_ref])
                        } else {
                            self.sema.types.intern_tuple(vec![chunks_ref, rem_ref])
                        });
                        let _ = chunk_recv;
                    }
                }
            }
            // Infer generic tuple-returning method/fn calls like
            // `let (read, write) = ctx.new_var();` (`-> (ReadVar<T>, WriteVar<T>)`)
            // by scanning subsequent uses of each bound tuple element.
            if hint_ty.is_none() && elems.len() >= 2 && self.expr_has_unbound_generic_ret(ie) {
                let tuple_sig = match &ie.kind {
                    ExprKind::MethodCall(__mc)
                        if let MethodCallExpr {
                            receiver,
                            method,
                            ty_args,
                            args,
                        } = __mc.as_ref()
                            && ty_args.is_empty() =>
                    {
                        self.quick_infer_expr_ty(receiver).and_then(|rty_raw| {
                            let rty = self.sema.types.deref_inner(rty_raw).unwrap_or(rty_raw);
                            let (_, imp_subst, fdecl, _, fn_mod, _) =
                                self.sema.find_generic_impl_method(rty, method)?;
                            if fdecl.generics.is_empty() || fdecl.params.len() != args.len() + 1 {
                                return None;
                            }
                            let ret_te = fdecl.ret.clone()?;
                            Some((
                                fn_mod,
                                Some(rty),
                                Some(imp_subst),
                                fdecl.generics.clone(),
                                ret_te,
                            ))
                        })
                    }
                    ExprKind::Call { callee, args } => {
                        if let ExprKind::Path { segs, args: __pa } = &callee.kind
                            && __pa.parent_ty_args().is_empty()
                            && __pa.ty_args().is_empty()
                            && let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id)
                        {
                            let gf = &self.sema.generic_fns[gfid.0 as usize];
                            if !gf.decl.generics.is_empty() && gf.decl.params.len() == args.len() {
                                gf.decl.ret.clone().map(|ret_te| {
                                    (gf.mod_id, None, None, gf.decl.generics.clone(), ret_te)
                                })
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    }
                    _ => None,
                };
                if let Some((tpl_mod, tpl_self, imp_subst, fgens, ret_te)) = tuple_sig
                    && let TypeExprKind::Tuple(ref ret_elems) = ret_te.kind
                    && ret_elems.len() == elems.len()
                {
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    for (pat_el, ret_el) in elems.iter().zip(ret_elems.iter()) {
                        let PatKind::Ident {
                            name: ename,
                            subpat: None,
                            ..
                        } = &pat_el.kind
                        else {
                            continue;
                        };
                        let slot_gid = match &ret_el.kind {
                            TypeExprKind::Path { segs, .. } => self
                                .sema
                                .resolve_generic_type_path(segs, tpl_mod)
                                .map(|g| self.unwrap_generic_type_alias(g)),
                            _ => None,
                        };
                        let saved_tgid = core::mem::replace(&mut self.hint_target_gid, slot_gid);
                        let ehint =
                            self.infer_local_hint(ename, rem, block.tail.as_deref(), expected);
                        self.hint_target_gid = saved_tgid;
                        if let Some(ety) = ehint {
                            self.sema.unify_type_expr(
                                ret_el, ety, &fgens, &mut inf_t, &mut inf_c, tpl_mod, tpl_self,
                            );
                            if let TypeExprKind::Array(elem_te, _) = &ret_el.kind {
                                let inner = self.sema.types.deref_inner(ety).unwrap_or(ety);
                                let arr_elem = match self.sema.types.get(inner) {
                                    TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => {
                                        Some(*e)
                                    }
                                    _ => None,
                                };
                                if let Some(ae) = arr_elem {
                                    self.sema.unify_type_expr(
                                        elem_te, ae, &fgens, &mut inf_t, &mut inf_c, tpl_mod,
                                        tpl_self,
                                    );
                                }
                            }
                            if let Some(resolved) = self.try_resolve_under(
                                &ret_te,
                                tpl_mod,
                                tpl_self,
                                imp_subst.as_ref(),
                                &inf_t,
                                &inf_c,
                            ) {
                                hint_ty = Some(resolved);
                                break;
                            }
                        }
                    }
                }
            }
            let tuple_exprs = match &ie.kind {
                ExprKind::Tuple(es) if es.len() == elems.len() => Some(es.as_slice()),
                _ => None,
            };
            let branch_tuple_needs_hint = {
                fn elem_needs_hint_in_block(
                    this: &mut BodyChecker<'_>,
                    x: &Expr,
                    blk_stmts: &[Stmt],
                ) -> bool {
                    if is_untyped_int_expr(x)
                        || is_untyped_float_expr(x)
                        || expr_needs_inference_hint(x)
                        || this.expr_has_unbound_generic_ret(x)
                    {
                        return true;
                    }
                    if let ExprKind::Tuple(es) = &x.kind {
                        return es
                            .iter()
                            .any(|e| elem_needs_hint_in_block(this, e, blk_stmts));
                    }
                    if let ExprKind::Path { segs, args: __pa } = &x.kind
                        && segs.len() == 1
                        && __pa.parent_ty_args().is_empty()
                        && __pa.ty_args().is_empty()
                    {
                        let vname = &segs[0];
                        return blk_stmts.iter().any(|st| {
                            matches!(
                                &st.kind,
                                StmtKind::Let(__ls) if matches!(__ls.as_ref(), LetStmt {
                                    pat: Pat { kind: PatKind::Ident { name, .. }, .. },
                                    ty: None,
                                    init: Some(le),
                                    ..
                                } if name == vname
                                    && (is_untyped_int_expr(le)
                                        || is_untyped_float_expr(le)
                                        || expr_needs_inference_hint(le)
                                        || this.expr_has_unbound_generic_ret(le)
                                        || this.expr_branches_have_unbound_generic(le))))
                        });
                    }
                    false
                }
                fn expr_branch_tuple_needs_hint(
                    this: &mut BodyChecker<'_>,
                    e: &Expr,
                    arity: usize,
                    blk_stmts: &[Stmt],
                ) -> bool {
                    match &e.kind {
                        ExprKind::Tuple(es) if es.len() == arity => es
                            .iter()
                            .any(|x| elem_needs_hint_in_block(this, x, blk_stmts)),
                        ExprKind::Block { block, .. } => block.tail.as_deref().is_some_and(|t| {
                            expr_branch_tuple_needs_hint(this, t, arity, &block.stmts)
                        }),
                        ExprKind::If {
                            then_blk,
                            else_expr,
                            ..
                        } => {
                            then_blk.tail.as_deref().is_some_and(|t| {
                                expr_branch_tuple_needs_hint(this, t, arity, &then_blk.stmts)
                            }) || else_expr.as_deref().is_some_and(|ee| {
                                expr_branch_tuple_needs_hint(this, ee, arity, blk_stmts)
                            })
                        }
                        ExprKind::IfLet(__il) => {
                            let IfLetExpr {
                                then_blk,
                                else_expr,
                                ..
                            } = __il.as_ref();
                            then_blk.tail.as_deref().is_some_and(|t| {
                                expr_branch_tuple_needs_hint(this, t, arity, &then_blk.stmts)
                            }) || else_expr.as_deref().is_some_and(|ee| {
                                expr_branch_tuple_needs_hint(this, ee, arity, blk_stmts)
                            })
                        }
                        ExprKind::Match { arms, .. } => arms
                            .iter()
                            .any(|a| expr_branch_tuple_needs_hint(this, &a.body, arity, blk_stmts)),
                        _ => false,
                    }
                }
                matches!(
                    ie.kind,
                    ExprKind::If { .. }
                        | ExprKind::IfLet(_)
                        | ExprKind::Match { .. }
                        | ExprKind::Block { .. }
                ) && expr_branch_tuple_needs_hint(self, ie, elems.len(), &[])
            };
            let tri_match_scrutinee = if let ExprKind::Match { scrutinee, arms } =
                            &ie.kind
                            && arms.len() == 2
                            && arms.iter().any(|a| {
                                matches!(
                                    &a.pat.kind,
                                    PatKind::TupleStruct(__ts)
                                        if { let TupleStructPat { path, elems: pe, .. } = __ts.as_ref(); path.last().map(String::as_str) == Some("Ok")
                                            && pe.len() == 1
                                            && matches!(&pe[0].kind, PatKind::Ident { name, .. } if is_var_path(&a.body, name)) })
                            })
                        {
                            Some(scrutinee.as_ref())
                        } else {
                            None
                        };
            if hint_ty.is_none()
                && !elems.is_empty()
                && (tuple_exprs.is_some()
                    || partial_ann.is_some()
                    || branch_tuple_needs_hint
                    || tri_match_scrutinee.is_some_and(|s| self.expr_has_unbound_generic_ret(s))
                    || (!matches!(
                        ie.kind,
                        ExprKind::If { .. } | ExprKind::IfLet(_) | ExprKind::Match { .. }
                    ) && (expr_needs_inference_hint(ie)
                        || self.expr_has_unbound_generic_ret(ie)))
                    || self.expr_branches_have_unbound_generic(ie))
            {
                let mut inferred_elems: Vec<Option<TypeId>> = Vec::with_capacity(elems.len());
                // Compute initializers' types BEFORE pushing sibling pattern
                // bindings into `hint_env`, so `let (Some(a), Some(v)) = (a, v)`
                // does not shadow outer `a`/`v` when inferring `&es[i]`.
                let mut from_inits: Vec<Option<TypeId>> = if let Some(es) = tuple_exprs {
                    es.iter().map(|e| self.quick_infer_expr_ty(e)).collect()
                } else {
                    vec![None; elems.len()]
                };
                let sib_mark = self.hint_env.len();
                if let Some(es) = tuple_exprs {
                    for ((subp, e), &et_opt) in elems.iter().zip(es.iter()).zip(from_inits.iter()) {
                        if !expr_needs_inference_hint(e)
                            && let Some(et) = et_opt
                        {
                            self.push_pat_hint_bindings(subp, et, "");
                        }
                    }
                } else if let ExprKind::If { cond, then_blk, .. } = &ie.kind
                    && let Some(Expr {
                        kind: ExprKind::Tuple(es),
                        ..
                    }) = then_blk.tail.as_deref()
                    && es.len() == elems.len()
                {
                    let then_mark = self.hint_env.len();
                    if ast_util::expr_contains_let(cond) {
                        self.push_cond_let_bindings(cond, "");
                    }
                    for st in &then_blk.stmts {
                        if let StmtKind::Let(__ls) = &st.kind
                            && let LetStmt { pat, ty, init, .. } = __ls.as_ref()
                        {
                            let bty = ty
                                .as_ref()
                                .filter(|te| !type_expr_has_infer(te))
                                .and_then(|te| {
                                    self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                                })
                                .or_else(|| {
                                    init.as_ref().and_then(|ie| self.quick_infer_expr_ty(ie))
                                });
                            if let Some(bt) = bty {
                                self.push_pat_hint_bindings(pat, bt, "");
                            } else {
                                self.push_pat_shadow_none(pat, "");
                            }
                        }
                    }
                    let mut inferred_then = vec![None; es.len()];
                    for (j, e) in es.iter().enumerate() {
                        if (!expr_needs_inference_hint(e)
                            || matches!(&e.kind, ExprKind::Call { args, .. } if !args.is_empty()))
                            && !is_untyped_int_expr(e)
                            && !is_untyped_float_expr(e)
                        {
                            inferred_then[j] = self.quick_infer_expr_ty(e);
                        }
                    }
                    self.hint_env.truncate(then_mark);
                    for (j, (subp, et_opt)) in elems.iter().zip(inferred_then).enumerate() {
                        if let Some(et) = et_opt {
                            self.push_pat_hint_bindings(subp, et, "");
                            let is_arr_ref = self.sema.types.deref_inner(et).is_some_and(|inner| {
                                matches!(self.sema.types.get(inner), TypeKind::Array { .. })
                            });
                            if et != TY_NEVER && !is_arr_ref {
                                from_inits[j] = Some(et);
                            }
                        }
                    }
                } else if let ExprKind::IfLet(__il) = &ie.kind
                    && let IfLetExpr {
                        pat: ilpat,
                        scrutinee,
                        then_blk,
                        ..
                    } = __il.as_ref()
                    && let Some(Expr {
                        kind: ExprKind::Tuple(es),
                        ..
                    }) = then_blk.tail.as_deref()
                    && es.len() == elems.len()
                {
                    let sty = self.quick_infer_expr_ty(scrutinee);
                    let then_mark = self.hint_env.len();
                    if let Some(st) = sty {
                        self.push_pat_hint_bindings(ilpat, st, "");
                    } else {
                        self.push_pat_shadow_none(ilpat, "");
                    }
                    for st in &then_blk.stmts {
                        if let StmtKind::Let(__ls) = &st.kind
                            && let LetStmt { pat, ty, init, .. } = __ls.as_ref()
                        {
                            let bty = ty
                                .as_ref()
                                .filter(|te| !type_expr_has_infer(te))
                                .and_then(|te| {
                                    self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                                })
                                .or_else(|| {
                                    init.as_ref().and_then(|ie| self.quick_infer_expr_ty(ie))
                                });
                            if let Some(bt) = bty {
                                self.push_pat_hint_bindings(pat, bt, "");
                            } else {
                                self.push_pat_shadow_none(pat, "");
                            }
                        }
                    }
                    let mut inferred_then = vec![None; es.len()];
                    for (j, e) in es.iter().enumerate() {
                        if (!expr_needs_inference_hint(e)
                            || matches!(&e.kind, ExprKind::Call { args, .. } if !args.is_empty()))
                            && !is_untyped_int_expr(e)
                            && !is_untyped_float_expr(e)
                        {
                            inferred_then[j] = self.quick_infer_expr_ty(e);
                        }
                    }
                    self.hint_env.truncate(then_mark);
                    for (j, (subp, et_opt)) in elems.iter().zip(inferred_then).enumerate() {
                        if let Some(et) = et_opt {
                            self.push_pat_hint_bindings(subp, et, "");
                            let is_arr_ref = self.sema.types.deref_inner(et).is_some_and(|inner| {
                                matches!(self.sema.types.get(inner), TypeKind::Array { .. })
                            });
                            if et != TY_NEVER && !is_arr_ref {
                                from_inits[j] = Some(et);
                            }
                        }
                    }
                } else if let ExprKind::Match { scrutinee, arms } = &ie.kind {
                    let sty = self.quick_infer_expr_ty(scrutinee);
                    for arm in arms {
                        if Self::is_diverging_expr(&arm.body) {
                            continue;
                        }
                        let arm_tup = match &arm.body.kind {
                            ExprKind::Tuple(es) if es.len() == elems.len() => Some(es.as_slice()),
                            ExprKind::Block { block: ab, .. } => {
                                match ab.tail.as_deref().map(|t| &t.kind) {
                                    Some(ExprKind::Tuple(es)) if es.len() == elems.len() => {
                                        Some(es.as_slice())
                                    }
                                    _ => None,
                                }
                            }
                            _ => None,
                        };
                        let Some(es) = arm_tup else {
                            continue;
                        };
                        let arm_mark = self.hint_env.len();
                        if let Some(st) = sty {
                            self.push_pat_hint_bindings(&arm.pat, st, "");
                        } else {
                            self.push_pat_shadow_none(&arm.pat, "");
                        }
                        let mut inferred_arm = vec![None; es.len()];
                        for (j, e) in es.iter().enumerate() {
                            if from_inits[j].is_none()
                                && !self.expr_has_unbound_generic_ret(e)
                                && !ast_util::is_bare_none_path(e)
                                && !is_untyped_int_expr(e)
                                && !is_untyped_float_expr(e)
                            {
                                inferred_arm[j] = self.quick_infer_expr_ty(e);
                            }
                        }
                        self.hint_env.truncate(arm_mark);
                        for (j, (subp, et_opt)) in elems.iter().zip(inferred_arm).enumerate() {
                            if from_inits[j].is_none()
                                && let Some(et) = et_opt
                                && et != TY_NEVER
                                && !self.sema.types.is_unsized(et)
                            {
                                self.push_pat_hint_bindings(subp, et, "");
                                from_inits[j] = Some(et);
                            }
                        }
                    }
                } else if let (ExprKind::MethodCall(__mc), is_try_fold) = match &ie.kind {
                    ExprKind::Try(inner) => (&inner.kind, true),
                    other => (other, false),
                } && let MethodCallExpr {
                    method,
                    ty_args,
                    args: margs,
                    ..
                } = __mc.as_ref()
                    && ((matches!(method.as_str(), "fold" | "map_or") && !is_try_fold)
                        || (method == "try_fold" && is_try_fold))
                    && ty_args.is_empty()
                    && margs.len() == 2
                    && let ExprKind::Tuple(es) = &margs[0].kind
                    && es.len() == elems.len()
                {
                    for (j, (subp, e)) in elems.iter().zip(es.iter()).enumerate() {
                        if !expr_needs_inference_hint(e)
                            && !is_untyped_int_expr(e)
                            && !is_untyped_float_expr(e)
                            && let Some(et) = self.quick_infer_expr_ty(e)
                            && et != TY_NEVER
                            && !self.sema.types.is_unsized(et)
                        {
                            self.push_pat_hint_bindings(subp, et, "");
                            from_inits[j] = Some(et);
                        }
                    }
                }
                let partial_tup_tes: Option<&[TypeExpr]> = partial_ann.and_then(|pt| {
                    if let TypeExprKind::Tuple(tes) = &pt.kind
                        && tes.len() == elems.len()
                    {
                        Some(tes.as_slice())
                    } else {
                        None
                    }
                });
                let tup_ret_gids: Option<Vec<Option<GenericTypeId>>> = if tuple_exprs.is_none()
                    && let ExprKind::Call { callee, .. } = &ie.kind
                    && let ExprKind::Path { segs, args: __pa } = &callee.kind
                    && __pa.parent_ty_args().is_empty()
                    && __pa.ty_args().is_empty()
                    && let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id)
                    && let tpl = &self.sema.generic_fns[gfid.0 as usize]
                    && let Some(TypeExpr {
                        kind: TypeExprKind::Tuple(rtes),
                        ..
                    }) = &tpl.decl.ret
                    && rtes.len() == elems.len()
                {
                    let rmod = tpl.mod_id;
                    let rtes_owned = rtes.clone();
                    Some(
                        rtes_owned
                            .iter()
                            .map(|rte| match &rte.kind {
                                TypeExprKind::Path { segs: rsegs, .. } => self
                                    .sema
                                    .resolve_generic_type_path(rsegs, rmod)
                                    .map(|g| self.unwrap_generic_type_alias(g)),
                                _ => None,
                            })
                            .collect(),
                    )
                } else {
                    None
                };
                for (i, subp) in elems.iter().enumerate() {
                    let from_partial = partial_tup_tes
                                        .and_then(|tes| tes.get(i))
                                        .filter(|te| !type_expr_has_infer(te))
                                        .and_then(|te| {
                                            self.sema
                                                .resolve_type(te, self.mod_id, self.self_ty)
                                                .ok()
                                        })
                                        .or_else(|| {
                                            if matches!(&subp.kind, PatKind::Tuple { elems: te, .. } if te.is_empty()) {
                                                return Some(TY_UNIT);
                                            }
                                            let (ref_mut_opt, path, pat_targs) = match &subp.kind {
                                                PatKind::Struct(__sp) => { let StructPat { path, ty_args, .. } = __sp.as_ref();
                                                    (None, path.as_slice(), ty_args.as_slice())
                                                }
                                                PatKind::TupleStruct(__ts) => { let TupleStructPat { path, .. } = __ts.as_ref();
                                                    (None, path.as_slice(), &[][..])
                                                }
                                                PatKind::Ref { mutable, inner } => match &inner.kind {
                                                    PatKind::Struct(__sp) => { let StructPat { path, ty_args, .. } = __sp.as_ref(); (
                                                        Some(*mutable),
                                                        path.as_slice(),
                                                        ty_args.as_slice(),
                                                    ) },
                                                    PatKind::TupleStruct(__ts) => { let TupleStructPat { path, .. } = __ts.as_ref();
                                                        (Some(*mutable), path.as_slice(), &[][..])
                                                    }
                                                    _ => return None,
                                                },
                                                _ => return None,
                                            };
                                            let base_ty = if !pat_targs.is_empty() {
                                                let te = TypeExpr {
                                                    kind: TypeExprKind::Path {
                                                        segs: path.to_vec(),
                                                        args: pat_targs.to_vec().into(),
                                                    },
                                                    span: subp.span,
                                                };
                                                self.sema
                                                    .resolve_type(&te, self.mod_id, self.self_ty)
                                                    .ok()?
                                            } else {
                                                self.sema
                                                    .resolve_type_path(
                                                        path,
                                                        self.mod_id,
                                                        self.self_ty,
                                                    )
                                                    .or_else(|| {
                                                        self.sema
                                                            .resolve_enum_variant_path(
                                                                path,
                                                                self.mod_id,
                                                                self.self_ty,
                                                            )
                                                            .map(|(ety, _)| ety)
                                                    })?
                                            };
                                            Some(match ref_mut_opt {
                                                Some(m) => self.sema.types.intern_ref(m, base_ty),
                                                None => base_ty,
                                            })
                                        });
                    let from_use = from_partial.or_else(|| {
                                        if let PatKind::Ident {
                                            name, subpat: None, ..
                                        } = &subp.kind
                                        {
                                            let prev_tgid = self.hint_target_gid;
                                            if let Some(slot_gid) = tup_ret_gids
                                                .as_ref()
                                                .and_then(|gs| gs.get(i))
                                                .copied()
                                                .flatten()
                                            {
                                                self.hint_target_gid = Some(slot_gid);
                                            } else if let Some(TypeExpr {
                                                kind: TypeExprKind::Path { segs: pt_segs, .. },
                                                ..
                                            }) =
                                                partial_tup_tes.and_then(|tes| tes.get(i))
                                                && let Some(pt_gid) = self
                                                    .sema
                                                    .resolve_generic_type_path(pt_segs, self.mod_id)
                                            {
                                                self.hint_target_gid =
                                                    Some(self.unwrap_generic_type_alias(pt_gid));
                                            } else if let ExprKind::Tuple(es) = &ie.kind
                                                && let Some(ej) = es.get(i)
                                            {
                                                self.hint_target_gid =
                                                    self.extract_unannotated_ctor_gid(ej);
                                            } else if let Some((then_blk, eb)) = match &ie.kind {
                                                ExprKind::If {
                                                    then_blk,
                                                    else_expr: Some(eb),
                                                    ..
                                                } => Some((then_blk.as_ref(), eb)),
                                                ExprKind::IfLet(il) => {
                                                    il.else_expr.as_ref().map(|eb| (&il.then_blk, eb))
                                                }
                                                _ => None,
                                            }
                                                && [
                                                    then_blk.tail.as_deref(),
                                                    match &eb.kind {
                                                        ExprKind::Block { block, .. } => {
                                                            block.tail.as_deref()
                                                        }
                                                        _ => Some(eb.as_ref()),
                                                    },
                                                ]
                                                .into_iter()
                                                .flatten()
                                                .any(|t| {
                                                    if let ExprKind::Tuple(es) = &t.kind
                                                        && let Some(ej) = es.get(i)
                                                    {
                                                        self.extract_unannotated_ctor_gid(ej)
                                                            == self.sema.core_vec_gid()
                                                    } else {
                                                        false
                                                    }
                                                })
                                            {
                                                self.hint_target_gid = self.sema.core_vec_gid();
                                            } else if let ExprKind::Match { arms, .. } = &ie.kind
                                                && arms.iter().any(|arm| {
                                                    let tail = match &arm.body.kind {
                                                        ExprKind::Block { block, .. } => {
                                                            block.tail.as_deref()
                                                        }
                                                        _ => Some(&arm.body),
                                                    };
                                                    tail.and_then(|t| match &t.kind {
                                                        ExprKind::Tuple(es) => es.get(i),
                                                        _ => None,
                                                    })
                                                    .is_some_and(|ej| {
                                                        self.extract_unannotated_ctor_gid(ej)
                                                            == self.sema.core_vec_gid()
                                                    })
                                                })
                                            {
                                                self.hint_target_gid = self.sema.core_vec_gid();
                                            } else if let ExprKind::MethodCall(__mc) = &ie.kind && let MethodCallExpr {
                                                receiver,
                                                method,
                                                args,
                                                ..
                                            } = __mc.as_ref()
                                            {
                                                if method == "unzip"
                                                    && args.is_empty()
                                                    && matches!(
                                                        &receiver.kind,
                                                        ExprKind::MethodCall(__mc)
                                                            if { let MethodCallExpr { method: tm, args: ta, .. } = __mc.as_ref(); tm == "then" && ta.len() == 1 })
                                                {
                                                    self.hint_target_gid =
                                                        self.sema.core_option_gid();
                                                } else if let Some(raw_rty) =
                                                    self.quick_infer_expr_ty(receiver)
                                                {
                                                    let rty = self
                                                        .sema
                                                        .types
                                                        .deref_inner(raw_rty)
                                                        .unwrap_or(raw_rty);
                                                    if let Some((_, _, fdecl, _, fn_mod, _)) = self
                                                        .sema
                                                        .find_generic_impl_method(rty, method)
                                                        && let Some(ret_te) = &fdecl.ret
                                                        && let TypeExprKind::Tuple(tes) =
                                                            &ret_te.kind
                                                        && let Some(TypeExpr {
                                                            kind:
                                                                TypeExprKind::Path { segs, .. },
                                                            ..
                                                        }) = tes.get(i)
                                                        && let Some(g) = self
                                                            .sema
                                                            .resolve_generic_type_path(segs, fn_mod)
                                                    {
                                                        self.hint_target_gid =
                                                            Some(self.unwrap_generic_type_alias(g));
                                                    }
                                                }
                                            }
                                            let prev_opt_arr_len = self.hint_option_array_len;
                                            self.hint_option_array_len = {
                                                let slot_some_arr_len = |t: &Expr| -> Option<u64> {
                                                    let ExprKind::Tuple(es) = &t.kind else {
                                                        return None;
                                                    };
                                                    let ej = es.get(i)?;
                                                    let ExprKind::Call { callee, args } = &ej.kind
                                                    else {
                                                        return None;
                                                    };
                                                    if args.len() != 1 {
                                                        return None;
                                                    }
                                                    if !matches!(
                                                        &callee.kind,
                                                        ExprKind::Path { segs, .. }
                                                            if segs.last().map(String::as_str)
                                                                == Some("Some")
                                                    ) {
                                                        return None;
                                                    }
                                                    match &args[0].kind {
                                                        ExprKind::Array(aes) => {
                                                            Some(aes.len() as u64)
                                                        }
                                                        _ => None,
                                                    }
                                                };
                                                match &ie.kind {
                                                    ExprKind::If {
                                                        then_blk,
                                                        else_expr,
                                                        ..
                                                    } => {  then_blk
                                                        .tail
                                                        .as_deref()
                                                        .and_then(slot_some_arr_len)
                                                        .or_else(|| {
                                                            else_expr.as_deref().and_then(|eb| {
                                                                let et = match &eb.kind {
                                                                    ExprKind::Block {
                                                                        block,
                                                                        ..
                                                                    } => block.tail.as_deref(),
                                                                    _ => Some(eb),
                                                                };
                                                                et.and_then(slot_some_arr_len)
                                                            })
                                                        }) },
                                                    ExprKind::IfLet(__il) => { let IfLetExpr {
                                                        then_blk,
                                                        else_expr,
                                                        ..
                                                    } = __il.as_ref(); then_blk
                                                        .tail
                                                        .as_deref()
                                                        .and_then(slot_some_arr_len)
                                                        .or_else(|| {
                                                            else_expr.as_deref().and_then(|eb| {
                                                                let et = match &eb.kind {
                                                                    ExprKind::Block {
                                                                        block,
                                                                        ..
                                                                    } => block.tail.as_deref(),
                                                                    _ => Some(eb),
                                                                };
                                                                et.and_then(slot_some_arr_len)
                                                            })
                                                        }) },
                                                    _ => None,
                                                }
                                            };
                                            let res = tuple_exprs
                                                .and_then(|es| {
                                                    self.infer_collection_ctor_hint(
                                                        name,
                                                        &es[i],
                                                        rem,
                                                        block.tail.as_deref(),
                                                        expected,
                                                        false,
                                                    )
                                                })
                                                .or_else(|| {
                                                    let slot_arr_len = tuple_exprs
                                                        .and_then(|es| es.get(i))
                                                        .and_then(|ej| match &ej.kind {
                                                            ExprKind::Array(aes) => {
                                                                Some(aes.len() as u64)
                                                            }
                                                            ExprKind::ArrayRepeat {
                                                                count, ..
                                                            } => self
                                                                .sema
                                                                .eval_const_expr(
                                                                    count,
                                                                    Some(TY_USIZE),
                                                                    self.mod_id,
                                                                    self.self_ty,
                                                                )
                                                                .ok()
                                                                .and_then(|(cv, _)| cv.as_i128())
                                                                .filter(|&n| n >= 0)
                                                                .map(|n| n as u64),
                                                            _ => None,
                                                        });
                                                    let prev_ps = self.hint_prefer_slice;
                                                    if slot_arr_len.is_some() {
                                                        self.hint_prefer_slice = true;
                                                    }
                                                    let prev_slot_tgid = self.hint_target_gid;
                                                    if self.hint_target_gid.is_none()
                                                        && let ExprKind::Match { arms, .. } = &ie.kind
                                                        && arms.iter().any(|arm| {
                                                            let es_opt = match &arm.body.kind {
                                                                ExprKind::Tuple(es)
                                                                    if es.len() == elems.len() =>
                                                                {
                                                                    Some(es.as_slice())
                                                                }
                                                                ExprKind::Block { block: ab, .. } => {
                                                                    match ab.tail.as_deref().map(|t| &t.kind) {
                                                                        Some(ExprKind::Tuple(es))
                                                                            if es.len() == elems.len() =>
                                                                        {
                                                                            Some(es.as_slice())
                                                                        }
                                                                        _ => None,
                                                                    }
                                                                }
                                                                _ => None,
                                                            };
                                                            es_opt.is_some_and(|es| {
                                                                ast_util::is_bare_none_path(&es[i])
                                                                    || matches!(
                                                                        &es[i].kind,
                                                                        ExprKind::Call { callee, args }
                                                                            if args.len() == 1
                                                                                && matches!(
                                                                                    &callee.kind,
                                                                                    ExprKind::Path { segs, .. }
                                                                                        if segs.last().map(String::as_str)
                                                                                            == Some("Some")
                                                                                )
                                                                    )
                                                            })
                                                        })
                                                    {
                                                        self.hint_target_gid =
                                                            self.sema.core_option_gid();
                                                    }
                                                    let raw = self.infer_local_hint(
                                                        name,
                                                        rem,
                                                        block.tail.as_deref(),
                                                        expected,
                                                    );
                                                    self.hint_target_gid = prev_slot_tgid;
                                                    self.hint_prefer_slice = prev_ps;
                                                    raw.map(|h| {
                                                        if let Some(alen) = slot_arr_len {
                                                            let inner = self
                                                                .sema
                                                                .types
                                                                .deref_inner(h)
                                                                .unwrap_or(h);
                                                            if let TypeKind::Slice(elem) =
                                                                *self.sema.types.get(inner)
                                                                && !self.sema.types.is_unsized(elem)
                                                            {
                                                                return self
                                                                    .sema
                                                                    .types
                                                                    .intern_array(elem, alen);
                                                            }
                                                        }
                                                        h
                                                    })
                                                })
                                                .or_else(|| {
                                                    if expected.is_some() {
                                                        return None;
                                                    }
                                                    let (pr_mod, pr_te, pr_sub) =
                                                        self.partial_rpit_ret.clone()?;
                                                    let tail = block.tail.as_deref()?;
                                                    let (umod, exp_pr) = self
                                                        .expand_type_alias_for_unify(pr_mod, pr_te);
                                                    let (inner_expr, inner_te) = match (
                                                        &tail.kind,
                                                        &exp_pr.kind,
                                                    ) {
                                                        (
                                                            ExprKind::Call { callee, args },
                                                            TypeExprKind::Path {
                                                                segs: rsegs,
                                                                args: rargs,
                                                            },
                                                        ) if args.len() == 1
                                                            && matches!(
                                                                &callee.kind,
                                                                ExprKind::Path { segs, .. }
                                                                    if matches!(
                                                                        segs.last()
                                                                            .map(String::as_str),
                                                                        Some("Ok" | "Some")
                                                                    )
                                                            )
                                                            && matches!(
                                                                rsegs.last().map(String::as_str),
                                                                Some("Result" | "Option")
                                                            )
                                                            && let Some(GenericArg::Type(
                                                                ok_te,
                                                            )) = rargs.first() =>
                                                        {
                                                            (&args[0], ok_te)
                                                        }
                                                        _ => (tail, &exp_pr),
                                                    };
                                                    if let (
                                                        ExprKind::Tuple(tes),
                                                        TypeExprKind::Tuple(xtes),
                                                    ) = (&inner_expr.kind, &inner_te.kind)
                                                        && tes.len() == xtes.len()
                                                        && let Some(idx) = tes
                                                            .iter()
                                                            .position(|e| is_var_path(e, name))
                                                        && !type_expr_has_infer(&xtes[idx])
                                                        && !crate::rust::sema::type_expr_has_impl_trait(
                                                            &xtes[idx],
                                                        )
                                                    {
                                                        let resolved = if let Some(ref s) = pr_sub {
                                                            self.sema.push_subst(s.clone());
                                                            let r = self
                                                                .sema
                                                                .resolve_type(
                                                                    &xtes[idx],
                                                                    umod,
                                                                    self.self_ty,
                                                                )
                                                                .ok()
                                                                .or_else(|| {
                                                                    (umod != pr_mod)
                                                                        .then(|| {
                                                                            self.sema
                                                                                .resolve_type(
                                                                                    &xtes[idx],
                                                                                    pr_mod,
                                                                                    self.self_ty,
                                                                                )
                                                                                .ok()
                                                                        })
                                                                        .flatten()
                                                                });
                                                            self.sema.pop_subst();
                                                            r
                                                        } else {
                                                            self.sema
                                                                .resolve_type(
                                                                    &xtes[idx],
                                                                    umod,
                                                                    self.self_ty,
                                                                )
                                                                .ok()
                                                                .or_else(|| {
                                                                    (umod != pr_mod)
                                                                        .then(|| {
                                                                            self.sema
                                                                                .resolve_type(
                                                                                    &xtes[idx],
                                                                                    pr_mod,
                                                                                    self.self_ty,
                                                                                )
                                                                                .ok()
                                                                        })
                                                                        .flatten()
                                                                })
                                                        };
                                                        return resolved;
                                                    }
                                                    None
                                                })
                                                .or_else(|| {
                                                    tuple_exprs.and_then(|es| {
                                                        self.infer_collection_ctor_hint(
                                                            name,
                                                            &es[i],
                                                            rem,
                                                            block.tail.as_deref(),
                                                            expected,
                                                            true,
                                                        )
                                                    })
                                                });
                                            self.hint_option_array_len = prev_opt_arr_len;
                                            self.hint_target_gid = prev_tgid;
                                            res
                                        } else if let PatKind::Tuple {
                                            elems: nested_elems,
                                            rest_pos: None,
                                        } = &subp.kind
                                            && !nested_elems.is_empty()
                                        {
                                            fn infer_nested_pat_ty(
                                                this: &mut BodyChecker<'_>,
                                                p: &Pat,
                                                rem: &[Stmt],
                                                tail: Option<&Expr>,
                                                expected: Option<TypeId>,
                                            ) -> Option<TypeId> {
                                                match &p.kind {
                                                    PatKind::Ident {
                                                        name,
                                                        subpat: None,
                                                        ..
                                                    } => this
                                                        .infer_local_hint(name, rem, tail, expected)
                                                        .filter(|&t| !this.sema.types.is_unsized(t)),
                                                    PatKind::Tuple {
                                                        elems,
                                                        rest_pos: None,
                                                    } => {
                                                        if elems.is_empty() {
                                                            return Some(TY_UNIT);
                                                        }
                                                        let mut ts = Vec::with_capacity(elems.len());
                                                        for ep in elems {
                                                            ts.push(infer_nested_pat_ty(
                                                                this, ep, rem, tail, expected,
                                                            )?);
                                                        }
                                                        Some(this.sema.types.intern_tuple(ts))
                                                    }
                                                    _ => None,
                                                }
                                            }
                                            infer_nested_pat_ty(
                                                self,
                                                subp,
                                                rem,
                                                block.tail.as_deref(),
                                                expected,
                                            )
                                        } else {
                                            None
                                        }
                                    });
                    let from_init = from_inits[i];
                    let chosen = if let Some(es) = tuple_exprs {
                        if is_untyped_int_expr(&es[i]) {
                            from_use.filter(|&t| self.sema.types.is_int(t))
                        } else if is_untyped_float_expr(&es[i]) {
                            from_use.filter(|&t| self.sema.types.is_float(t))
                        } else if let Some(ut) = from_use
                            && let TypeKind::Slice(elem) = self
                                .sema
                                .types
                                .get(self.sema.types.deref_inner(ut).unwrap_or(ut))
                                .clone()
                        {
                            match &es[i].kind {
                                ExprKind::Array(arr) => {
                                    Some(self.sema.types.intern_array(elem, arr.len() as u64))
                                }
                                ExprKind::ArrayRepeat { count, .. } => self
                                    .sema
                                    .eval_const_expr(
                                        count,
                                        Some(TY_USIZE),
                                        self.mod_id,
                                        self.self_ty,
                                    )
                                    .ok()
                                    .and_then(|(cv, _)| cv.as_i128())
                                    .filter(|&n| n >= 0)
                                    .map(|n| self.sema.types.intern_array(elem, n as u64)),
                                _ => from_init.or(from_use),
                            }
                        } else {
                            from_init.or(from_use)
                        }
                    } else {
                        from_use.or(from_init)
                    };
                    let has_unsized_field = |t: TypeId| -> bool {
                        if self.sema.types.is_unsized(t) {
                            return true;
                        }
                        match self.sema.types.get(t) {
                            TypeKind::Enum(et) => et
                                .variants
                                .iter()
                                .any(|v| v.fields.iter().any(|f| self.sema.types.is_unsized(f.ty))),
                            _ => false,
                        }
                    };
                    let chosen_ok = chosen.filter(|&t| !has_unsized_field(t));
                    if let Some(ct) = chosen_ok {
                        self.push_pat_hint_bindings(subp, ct, "");
                    }
                    inferred_elems.push(chosen_ok);
                }
                if let Some(es) = tuple_exprs
                    && inferred_elems.iter().any(Option::is_some)
                    && inferred_elems.iter().any(Option::is_none)
                {
                    for _ in 0..elems.len() {
                        let mut changed = false;
                        for (i, subp) in elems.iter().enumerate() {
                            if inferred_elems[i].is_some() {
                                continue;
                            }
                            let is_int = is_untyped_int_expr(&es[i]);
                            let is_flt = is_untyped_float_expr(&es[i]);
                            if !is_int && !is_flt {
                                continue;
                            }
                            if let PatKind::Ident {
                                name, subpat: None, ..
                            } = &subp.kind
                                && let Some(ut) = self.infer_local_hint(
                                    name,
                                    rem,
                                    block.tail.as_deref(),
                                    expected,
                                )
                                && ((is_int && self.sema.types.is_int(ut))
                                    || (is_flt && self.sema.types.is_float(ut)))
                            {
                                self.push_pat_hint_bindings(subp, ut, "");
                                inferred_elems[i] = Some(ut);
                                changed = true;
                            }
                        }
                        if !changed {
                            break;
                        }
                    }
                }
                self.hint_env.truncate(sib_mark);

                hint_ty = self.infer_let_tuple_post_pass(
                    ie,
                    elems,
                    tuple_exprs,
                    inferred_elems,
                    tri_match_scrutinee,
                    rem,
                    block,
                    hint_ty,
                );
            }
        } else {
            hint_ty = self
                .infer_let_slice_pat_hint(pat, init, block, stmt_idx, expected, ann_ty, hint_ty);
        }
        hint_ty
    }
}
