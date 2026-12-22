//! Receiver expression checking and contextual hint propagation for method calls.

use super::*;

impl<'a> BodyChecker<'a> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn check_method_receiver(
        &mut self,
        receiver: &Expr,
        method: &str,
        ty_args: &[GenericArg],
        args: &[Expr],
        expected: Option<TypeId>,
        eff_expected: Option<TypeId>,
        incoming_try_ok: Option<TypeId>,
        recv_exp: Option<TypeId>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let collect_alias_err: Option<TypeId> = if matches!(method, "collect" | "collect_vec")
            && args.is_empty()
            && let Some(GenericArg::Type(TypeExpr {
                kind: TypeExprKind::Path { segs, .. },
                ..
            })) = ty_args.first()
            && let Some(raw_gid) = self.sema.resolve_generic_type_path(segs, self.mod_id)
            && let gid = self.unwrap_generic_type_alias(raw_gid)
            && raw_gid != gid
            && Some(gid) == self.sema.core_result_gid()
            && let crate::rust::sema::generics::GenericTypeKind::Alias(aliased) =
                self.sema.generic_types[raw_gid.0 as usize].kind.clone()
            && let alias_mod = self.sema.generic_types[raw_gid.0 as usize].mod_id
            && let TypeExprKind::Path { args: aargs, .. } = &aliased.kind
            && let Some(GenericArg::Type(err_te)) = aargs.get(1)
            && !super::super::ast_util::type_expr_has_infer(err_te)
        {
            self.sema.resolve_type(err_te, alias_mod, None).ok()
        } else {
            None
        };
        let saved_collect_prov_err =
            collect_alias_err.map(|e| self.provisional_result_err.replace(e));
        let res = self.check_method_receiver_inner(
            receiver,
            method,
            ty_args,
            args,
            expected,
            eff_expected,
            incoming_try_ok,
            recv_exp,
            span,
        );
        if let Some(prev) = saved_collect_prov_err {
            self.provisional_result_err = prev;
        }
        res
    }

    #[allow(clippy::too_many_arguments)]
    fn check_method_receiver_inner(
        &mut self,
        receiver: &Expr,
        method: &str,
        ty_args: &[GenericArg],
        args: &[Expr],
        expected: Option<TypeId>,
        eff_expected: Option<TypeId>,
        incoming_try_ok: Option<TypeId>,
        mut recv_exp: Option<TypeId>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let hrecv = if recv_exp.is_none()
            && matches!(method, "next" | "next_back" | "last")
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = eff_expected
            && let TypeKind::Enum(et) = self.sema.types.get(exp_ty).clone()
            && let Some(sv) = et
                .variants
                .iter()
                .find(|v| v.name == "Some" && v.fields.len() == 1)
            && matches!(
                &receiver.kind,
                ExprKind::Call { .. } | ExprKind::MethodCall(_)
            ) {
            self.check_iter_expr_with_item_hint(receiver, sv.fields[0].ty)?
        } else if recv_exp.is_none()
            && method == "collect"
            && args.is_empty()
            && ty_args.len() == 1
            && let GenericArg::Type(TypeExpr {
                kind:
                    TypeExprKind::Path {
                        segs: c_segs,
                        args: c_args,
                    },
                ..
            }) = &ty_args[0]
            && c_args.len() == 2
            && matches!(c_segs.last().map(String::as_str), Some("Result"))
            && let GenericArg::Type(ok_te) = &c_args[0]
            && let GenericArg::Type(err_te) = &c_args[1]
            && super::super::type_expr_has_infer(err_te)
            && let TypeExprKind::Path {
                segs: ok_segs,
                args: ok_args,
            } = &ok_te.kind
            && ok_args.len() == 1
            && let GenericArg::Type(elem_te) = &ok_args[0]
            && !super::super::type_expr_has_infer(elem_te)
            && self
                .sema
                .resolve_generic_type_path(ok_segs, self.mod_id)
                .map(|g| self.unwrap_generic_type_alias(g))
                == self.sema.core_vec_gid()
            && let ExprKind::MethodCall(__mc) = &receiver.kind
            && let MethodCallExpr {
                receiver: ii_recv,
                method: ii_m,
                ty_args: ii_ta,
                args: ii_args,
            } = __mc.as_ref()
            && ii_m == "into_iter"
            && ii_ta.is_empty()
            && ii_args.is_empty()
            && let Ok(h_ii_recv) = self.check_expr(ii_recv, None)
            && self
                .sema
                .find_generic_impl_method(h_ii_recv.ty, "into_iter")
                .is_some_and(|(_, _, fd, ..)| fd.generics.len() == 1)
        {
            let synthetic_ii = vec![GenericArg::Type(elem_te.clone())];
            self.check_method_call_on_hir(
                h_ii_recv,
                ii_recv.span,
                ii_m,
                &synthetic_ii,
                ii_args,
                None,
                receiver.span,
                0,
            )?
        } else if recv_exp.is_none()
            && matches!(method, "collect" | "collect_vec")
            && args.is_empty()
            && let Some(item_ty) = {
                let saved_tok = self.try_ok_hint;
                if self.try_ok_hint.is_none() {
                    self.try_ok_hint = incoming_try_ok;
                }
                let r = self.infer_collect_elem_ty(receiver, ty_args, eff_expected);
                self.try_ok_hint = saved_tok;
                r
            }
        {
            self.check_iter_expr_with_item_hint(receiver, item_ty)?
        } else if recv_exp.is_none()
            && method == "reduce"
            && args.len() == 2
            && ty_args.is_empty()
            && let Some(exp_ty) = eff_expected
        {
            self.check_iter_expr_with_item_hint(receiver, exp_ty)?
        } else if recv_exp.is_none()
            && matches!(
                method,
                "filter"
                    | "inspect"
                    | "find"
                    | "map"
                    | "filter_map"
                    | "flat_map"
                    | "for_each"
                    | "any"
                    | "all"
                    | "find_map"
            )
            && args.len() == 1
            && let ExprKind::Closure {
                params: cparams, ..
            } = &args[0].kind
            && cparams.len() == 1
            && let Some(pte) = &cparams[0].ty
            && !super::super::type_expr_has_infer(pte)
            && matches!(
                &receiver.kind,
                ExprKind::MethodCall(__mc)
                    if { let MethodCallExpr { method: rm, .. } = __mc.as_ref(); matches!(rm.as_str(), "filter_map" | "map" | "flat_map" | "scan") })
            && let Ok(raw_pt) = self.sema.resolve_type(pte, self.mod_id, self.self_ty)
            && let Some(item_ty) = if matches!(method, "filter" | "inspect" | "find") {
                match self.sema.types.get(raw_pt) {
                    TypeKind::Ref {
                        mutable: false,
                        inner,
                    } => Some(*inner),
                    _ => None,
                }
            } else {
                Some(raw_pt)
            }
            && !self.sema.types.is_unsized(item_ty)
        {
            self.check_iter_expr_with_item_hint(receiver, item_ty)?
        } else if recv_exp.is_none()
            && matches!(
                method,
                "map"
                    | "flat_map"
                    | "filter_map"
                    | "for_each"
                    | "filter"
                    | "any"
                    | "all"
                    | "inspect"
                    | "find"
                    | "find_map"
            )
            && args.len() == 1
            && let ExprKind::Closure {
                params: cparams, ..
            } = &args[0].kind
            && cparams.len() == 1
            && let Some(tup_arity) = {
                let mut cur_p = &cparams[0].pat;
                while let PatKind::Ref { inner, .. } = &cur_p.kind {
                    cur_p = inner;
                }
                match &cur_p.kind {
                    PatKind::Tuple {
                        elems,
                        rest_pos: None,
                    } if !elems.is_empty() => Some(elems.len()),
                    _ => None,
                }
            }
            && let Some((tup_recv, tup_m, tup_span, wrappers)) = {
                let mut cur = receiver;
                let mut wraps: Vec<(&str, &[GenericArg], &[Expr], Span)> = Vec::new();
                let mut found_tup = None;
                for _ in 0..8 {
                    let ExprKind::MethodCall(__mc) = &cur.kind else {
                        break;
                    };
                    let MethodCallExpr {
                        receiver: r,
                        method: m,
                        ty_args: mta,
                        args: ma,
                    } = __mc.as_ref();
                    if matches!(
                        m.as_str(),
                        "tuples" | "tuple_combinations" | "tuple_windows"
                    ) && mta.is_empty()
                        && ma.is_empty()
                    {
                        found_tup = Some((r.as_ref(), m.as_str(), cur.span, wraps));
                        break;
                    }
                    if matches!(
                        m.as_str(),
                        "take" | "skip" | "rev" | "step_by" | "last" | "next" | "nth" | "fuse"
                    ) && mta.is_empty()
                    {
                        wraps.push((m.as_str(), mta.as_slice(), ma.as_slice(), cur.span));
                        cur = r;
                    } else {
                        break;
                    }
                }
                found_tup
            }
        {
            let h_inner = self.check_expr(tup_recv, None)?;
            let item_ty = self
                .sema
                .core_trait_id("iter", "Iterator")
                .and_then(|it_tid| {
                    self.sema
                        .resolve_assoc_type(h_inner.ty, Some(it_tid), "Item")
                })
                .or_else(|| {
                    self.sema
                        .core_trait_id("iter", "IntoIterator")
                        .and_then(|ii_tid| {
                            self.sema
                                .resolve_assoc_type(h_inner.ty, Some(ii_tid), "Item")
                        })
                });
            let ret_exp = item_ty.and_then(|ity| {
                let tup_ty = self.sema.types.intern_tuple(vec![ity; tup_arity]);
                let in_scope_tid = self
                    .sema
                    .resolve_trait_path(&[String::from("Itertools")], self.mod_id);
                let (_, _, fdecl, _, fn_mod, _) = in_scope_tid
                    .and_then(|tid| {
                        self.sema
                            .find_trait_impl_method_ex(h_inner.ty, tup_m, Some(tid), &[], true)
                    })
                    .or_else(|| {
                        self.sema
                            .find_trait_impl_method_ex(h_inner.ty, tup_m, None, &[], true)
                    })?;
                let ret_te = fdecl.ret.as_ref()?;
                let TypeExprKind::Path { segs: rsegs, .. } = &ret_te.kind else {
                    return None;
                };
                let rgid = self
                    .sema
                    .resolve_generic_type_path(rsegs, fn_mod)
                    .map(|g| self.unwrap_generic_type_alias(g))?;
                self.sema
                    .instantiate_generic_type_mono(
                        rgid,
                        vec![MonoArg::Type(h_inner.ty), MonoArg::Type(tup_ty)],
                        tup_span,
                    )
                    .ok()
            });
            let mut h_cur = self.check_method_call_on_hir(
                h_inner,
                tup_recv.span,
                tup_m,
                &[],
                &[],
                ret_exp,
                tup_span,
                0,
            )?;
            let mut prev_span = tup_span;
            for (wm, wta, wa, wsp) in wrappers.into_iter().rev() {
                h_cur =
                    self.check_method_call_on_hir(h_cur, prev_span, wm, wta, wa, None, wsp, 0)?;
                prev_span = wsp;
            }
            h_cur
        } else if recv_exp.is_none()
            && method == "fold"
            && args.len() == 2
            && ty_args.is_empty()
            && let Some(exp_ty) = eff_expected.or_else(|| self.quick_infer_expr_ty(&args[0]))
            && let ExprKind::Closure {
                params: cparams,
                body: fbody,
                ..
            } = &args[1].kind
            && cparams.len() == 2
            && let PatKind::Ident {
                name: item_nm,
                subpat: None,
                ..
            } = &cparams[1].pat.kind
            && let Some(fold_item_ty) = {
                let mark = self.hint_env.len();
                self.push_pat_hint_bindings(&cparams[0].pat, exp_ty, "");
                let direct = self
                    .scan_expr_for_var_hint(item_nm, fbody)
                    .filter(|&t| !self.sema.types.is_unsized(t));
                let inferred = direct.or_else(|| {
                    if let TypeKind::Tuple(ts) = self.sema.types.get(exp_ty).clone()
                        && !ts.elems.is_empty()
                    {
                        fn scan_tuple_slot_binop(
                            this: &mut BodyChecker<'_>,
                            e: &Expr,
                            var: &str,
                            slots: &mut [Option<TypeId>],
                        ) {
                            let match_var_idx = |ex: &Expr| -> Option<usize> {
                                if let ExprKind::Field {
                                    base,
                                    field: FieldName::Index(fi),
                                } = &ex.kind
                                    && super::super::ast_util::is_var_path(base, var)
                                {
                                    Some(*fi as usize)
                                } else {
                                    None
                                }
                            };
                            match &e.kind {
                                ExprKind::Binary {
                                    op:
                                        BinOpKind::Add
                                        | BinOpKind::Sub
                                        | BinOpKind::Mul
                                        | BinOpKind::Div
                                        | BinOpKind::Rem
                                        | BinOpKind::BitAnd
                                        | BinOpKind::BitOr
                                        | BinOpKind::BitXor,
                                    lhs,
                                    rhs,
                                } => {
                                    if let Some(fi) = match_var_idx(lhs)
                                        && fi < slots.len()
                                        && slots[fi].is_none()
                                        && let Some(rt) = this.quick_infer_expr_ty(rhs)
                                        && this.sema.types.is_numeric(rt)
                                    {
                                        slots[fi] = Some(rt);
                                    } else if let Some(fi) = match_var_idx(rhs)
                                        && fi < slots.len()
                                        && slots[fi].is_none()
                                        && let Some(lt) = this.quick_infer_expr_ty(lhs)
                                        && this.sema.types.is_numeric(lt)
                                    {
                                        slots[fi] = Some(lt);
                                    }
                                    scan_tuple_slot_binop(this, lhs, var, slots);
                                    scan_tuple_slot_binop(this, rhs, var, slots);
                                }
                                ExprKind::Tuple(es) => {
                                    for x in es {
                                        scan_tuple_slot_binop(this, x, var, slots);
                                    }
                                }
                                ExprKind::Block { block, .. } => {
                                    for st in &block.stmts {
                                        match &st.kind {
                                            StmtKind::Expr { expr, .. } => {
                                                scan_tuple_slot_binop(this, expr, var, slots);
                                            }
                                            StmtKind::Let(__ls)
                                                if let LetStmt { init: Some(ie), .. } =
                                                    __ls.as_ref() =>
                                            {
                                                scan_tuple_slot_binop(this, ie, var, slots);
                                            }
                                            _ => {}
                                        }
                                    }
                                    if let Some(t) = block.tail.as_deref() {
                                        scan_tuple_slot_binop(this, t, var, slots);
                                    }
                                }
                                _ => {}
                            }
                        }
                        let mut slots = vec![None; ts.elems.len()];
                        scan_tuple_slot_binop(self, fbody, item_nm, &mut slots);
                        if slots.iter().all(Option::is_some) {
                            Some(
                                self.sema
                                    .types
                                    .intern_tuple(slots.into_iter().flatten().collect()),
                            )
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                });
                self.hint_env.truncate(mark);
                inferred
            }
        {
            self.check_iter_expr_with_item_hint(receiver, fold_item_ty)?
        } else if recv_exp.is_none()
            && method == "try_collect"
            && args.is_empty()
            && let Some(target_b) = incoming_try_ok.or_else(|| {
                expected.and_then(|et| {
                    if let TypeKind::Enum(en) = self.sema.types.get(et)
                        && let Some(v) = en
                            .variants
                            .iter()
                            .find(|v| (v.name == "Ok" || v.name == "Some") && v.fields.len() == 1)
                    {
                        Some(v.fields[0].ty)
                    } else {
                        None
                    }
                })
            })
            && let Some(elem_ty) = self.infer_collect_elem_ty(receiver, &[], Some(target_b))
        {
            let saved_tok = self.try_ok_hint;
            self.try_ok_hint = Some(elem_ty);
            let r = self.check_expr(receiver, None);
            self.try_ok_hint = saved_tok;
            r?
        } else if recv_exp.is_none()
            && method == "unzip"
            && args.is_empty()
            && let Some(exp_ty) = expected
            && let TypeKind::Tuple(ts) = self.sema.types.get(exp_ty).clone()
            && ts.elems.len() == 2
            && let Some(ogid) = self.sema.core_option_gid()
            && let (Some(a), Some(b)) = (
                self.sema
                    .mono_type_origin
                    .get(&ts.elems[0])
                    .and_then(|(g, ma)| {
                        (*g == ogid)
                            .then(|| match ma.first() {
                                Some(MonoArg::Type(t)) => Some(*t),
                                _ => None,
                            })
                            .flatten()
                    }),
                self.sema
                    .mono_type_origin
                    .get(&ts.elems[1])
                    .and_then(|(g, ma)| {
                        (*g == ogid)
                            .then(|| match ma.first() {
                                Some(MonoArg::Type(t)) => Some(*t),
                                _ => None,
                            })
                            .flatten()
                    }),
            )
            && self.infer_for_iter_elem_ty(receiver, false).is_none()
            && let pair_ty = self.sema.types.intern_tuple(vec![a, b])
            && let Ok(opt_pair) =
                self.sema
                    .instantiate_generic_type_mono(ogid, vec![MonoArg::Type(pair_ty)], span)
        {
            self.check_expr(receiver, Some(opt_pair))?
        } else if recv_exp.is_none()
            && method == "unzip"
            && args.is_empty()
            && let Some(exp_ty) = expected
            && let TypeKind::Tuple(ts) = self.sema.types.get(exp_ty).clone()
            && ts.elems.len() == 2
            && let (Some(a), Some(b)) = (
                self.infer_collect_elem_ty(receiver, &[], Some(ts.elems[0])),
                self.infer_collect_elem_ty(receiver, &[], Some(ts.elems[1])),
            )
        {
            let pair_ty = self.sema.types.intern_tuple(vec![a, b]);
            self.check_iter_expr_with_item_hint(receiver, pair_ty)?
        } else if recv_exp.is_none()
            && matches!(method, "sum" | "product")
            && args.is_empty()
            && let Some(sum_ty) = ty_args
                .first()
                .and_then(|ga| match ga {
                    GenericArg::Type(te) if !super::super::type_expr_has_infer(te) => {
                        self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                    }
                    _ => None,
                })
                .or(eff_expected)
            && self.sema.types.is_numeric(sum_ty)
            && !self
                .infer_for_iter_elem_ty(receiver, false)
                .is_some_and(|it| self.sema.types.deref_inner(it) == Some(sum_ty))
        {
            self.check_iter_expr_with_item_hint(receiver, sum_ty)?
        } else if recv_exp.is_none()
            && method == "chain"
            && ty_args.is_empty()
            && args.len() == 1
            && (expr_needs_inference_hint(receiver)
                || self.expr_has_unbound_generic_ret(receiver)
                || {
                    let mut cur = receiver;
                    while let ExprKind::MethodCall(__mc) = &cur.kind
                        && let MethodCallExpr { receiver: r, .. } = __mc.as_ref()
                    {
                        cur = r;
                    }
                    is_bare_none_path(cur)
                        || matches!(
                            &cur.kind,
                            ExprKind::Call { callee, args: cargs }
                                if cargs.len() == 1
                                    && (is_untyped_int_expr(&cargs[0])
                                        || super::super::ast_util::is_untyped_num_lit(&cargs[0]))
                                    && matches!(
                                        &callee.kind,
                                        ExprKind::Path { segs, args: __pa }
                                            if __pa.parent_ty_args().is_empty()
                                                && __pa.ty_args().is_empty()
                                                && matches!(
                                                    segs.last().map(String::as_str),
                                                    Some("once" | "repeat")
                                                )
                                    )
                        )
                        || matches!(&cur.kind, ExprKind::Array(es)
                        if es.is_empty()
                            || es.iter().any(|e| {
                                expr_needs_inference_hint(e)
                                    || self.expr_has_unbound_generic_ret(e)
                            }))
                })
            && let Some(other_item) = self
                .infer_for_iter_elem_ty(&args[0], false)
                .or_else(|| {
                    let oty = self.quick_infer_expr_ty(&args[0])?;
                    self.sema
                        .core_trait_id("iter", "Iterator")
                        .and_then(|it_tid| self.sema.resolve_assoc_type(oty, Some(it_tid), "Item"))
                        .or_else(|| {
                            let ii_tid = self.sema.core_trait_id("iter", "IntoIterator")?;
                            self.sema.resolve_assoc_type(oty, Some(ii_tid), "Item")
                        })
                })
                .or_else(|| {
                    // `iter.map(|&e| e.try_into()).chain(opt.map(Ok))`: infer `Result<T, E>` from
                    // `opt: Option<T>` + `TryFrom<Src> for T` on the receiver's iterator item.
                    let ExprKind::MethodCall(__mc) = &args[0].kind else {
                        return None;
                    };
                    let MethodCallExpr {
                        receiver: opt_recv,
                        method: om,
                        args: oargs,
                        ty_args: ota,
                    } = __mc.as_ref();
                    if om != "map" || !ota.is_empty() || oargs.len() != 1 {
                        return None;
                    }
                    let ExprKind::Path {
                        segs: ok_segs,
                        args: __pa,
                    } = &oargs[0].kind
                    else {
                        return None;
                    };
                    let ok_pta = __pa.parent_ty_args();
                    let ok_ta = __pa.ty_args();
                    if !ok_pta.is_empty()
                        || !ok_ta.is_empty()
                        || ok_segs.last().map(String::as_str) != Some("Ok")
                    {
                        return None;
                    }
                    let opt_ty = self.quick_infer_expr_ty(opt_recv)?;
                    let ok_ty = match self.sema.types.get(opt_ty) {
                        TypeKind::Enum(et) => et
                            .variants
                            .iter()
                            .find(|v| v.name == "Some" && v.fields.len() == 1)
                            .map(|v| v.fields[0].ty),
                        _ => None,
                    }?;
                    let ExprKind::MethodCall(__mc) = &receiver.kind else {
                        return None;
                    };
                    let MethodCallExpr {
                        receiver: map_recv,
                        method: mm,
                        args: margs,
                        ..
                    } = __mc.as_ref();
                    if mm != "map" || margs.len() != 1 {
                        return None;
                    }
                    let raw_src = self.infer_for_iter_elem_ty(map_recv, false)?;
                    let src_ty = self.sema.types.deref_inner(raw_src).unwrap_or(raw_src);
                    let tf_tid = self.sema.core_trait_id("convert", "TryFrom")?;
                    let err_ty = self
                        .sema
                        .resolve_assoc_type_with_args(
                            ok_ty,
                            Some(tf_tid),
                            &[src_ty],
                            "Error",
                            &[],
                            self.mod_id,
                            self.self_ty,
                            span,
                        )
                        .or_else(|| {
                            self.sema.resolve_assoc_type_with_args(
                                ok_ty,
                                Some(tf_tid),
                                &[raw_src],
                                "Error",
                                &[],
                                self.mod_id,
                                self.self_ty,
                                span,
                            )
                        })?;
                    let res_gid = self.sema.core_result_gid()?;
                    self.sema
                        .instantiate_generic_type_mono(
                            res_gid,
                            vec![MonoArg::Type(ok_ty), MonoArg::Type(err_ty)],
                            span,
                        )
                        .ok()
                })
                .or_else(|| {
                    let exp_ty = eff_expected?;
                    let it_tid = self.sema.core_trait_id("iter", "Iterator")?;
                    self.sema.resolve_assoc_type(exp_ty, Some(it_tid), "Item")
                })
        {
            self.check_iter_expr_with_item_hint(receiver, other_item)?
        } else if recv_exp.is_none()
            && ty_args.is_empty()
            && {
                fn iter_chain_has_untyped_root(this: &mut BodyChecker<'_>, e: &Expr) -> bool {
                    match &e.kind {
                        ExprKind::Range { start, end, .. } => {
                            start.as_deref().is_some_and(is_untyped_int_expr)
                                || end.as_deref().is_some_and(is_untyped_int_expr)
                        }
                        ExprKind::Unary {
                            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                            expr: inner,
                        } => iter_chain_has_untyped_root(this, inner),
                        ExprKind::Array(es) => {
                            es.is_empty()
                                || es.iter().any(|el| {
                                    is_untyped_int_expr(el)
                                        || matches!(
                                            &el.kind,
                                            ExprKind::Tuple(ts)
                                                if ts.iter().any(is_untyped_int_expr)
                                        )
                                })
                        }
                        ExprKind::ArrayRepeat { value, .. } => is_untyped_int_expr(value),
                        ExprKind::Call { .. } => this.expr_has_unbound_generic_ret(e),
                        ExprKind::MethodCall(__mc2)
                            if let MethodCallExpr {
                                receiver: r,
                                method: m,
                                args: ma,
                                ty_args: mta,
                            } = __mc2.as_ref()
                                && m == "iter"
                                && ma.is_empty()
                                && mta.is_empty()
                                && matches!(
                                    &r.kind,
                                    ExprKind::Field {
                                        base,
                                        field: FieldName::Index(0),
                                    } if matches!(
                                        &base.kind,
                                        ExprKind::MethodCall(__mc)
                                            if { let MethodCallExpr { method: cm, ty_args: cta, args: cargs, .. } = __mc.as_ref(); cm == "as_chunks" && cta.is_empty() && cargs.is_empty() })
                                ) =>
                        {
                            true
                        }
                        ExprKind::MethodCall(__mc)
                            if let MethodCallExpr {
                                method: m,
                                ty_args: mta,
                                ..
                            } = __mc.as_ref()
                                && matches!(m.as_str(), "sample_iter" | "array_windows")
                                && mta.is_empty() =>
                        {
                            true
                        }
                        ExprKind::MethodCall(__mc)
                            if let MethodCallExpr {
                                receiver: r,
                                method: m,
                                ..
                            } = __mc.as_ref()
                                && matches!(
                                    m.as_str(),
                                    "filter"
                                        | "flat_map"
                                        | "inspect"
                                        | "take"
                                        | "take_while"
                                        | "skip"
                                        | "skip_while"
                                        | "rev"
                                        | "cycle"
                                        | "peekable"
                                        | "fuse"
                                        | "step_by"
                                        | "enumerate"
                                        | "iter"
                                        | "iter_mut"
                                        | "into_iter"
                                ) =>
                        {
                            iter_chain_has_untyped_root(this, r)
                        }
                        _ => false,
                    }
                }
                iter_chain_has_untyped_root(self, receiver)
            }
            && let Some(item_ty) = {
                let (c_arg, pidx, by_ref) = match method {
                    "map" | "flat_map" | "filter_map" | "map_while" | "for_each" | "any"
                    | "all" | "find_map" | "position" | "try_for_each" => {
                        (args.first(), 0usize, false)
                    }
                    "filter" | "find" | "inspect" | "take_while" | "skip_while" | "min_by_key"
                    | "max_by_key" => (args.first(), 0usize, true),
                    "fold" | "try_fold" => (args.get(1), 1usize, false),
                    _ => (None, 0usize, false),
                };
                c_arg.and_then(|ca| {
                    let ExprKind::Closure { params, body, .. } = &ca.kind else {
                        let fty = self.quick_infer_expr_ty(ca)?;
                        let raw_ty = if let Some(ci) = self.sema.closures.get(&fty) {
                            ci.params.get(pidx).copied()?
                        } else if let TypeKind::FnPtr(fp) = self.sema.types.get(fty) {
                            fp.params.get(pidx).copied()?
                        } else {
                            return None;
                        };
                        let it = if by_ref {
                            self.sema.types.deref_inner(raw_ty).unwrap_or(raw_ty)
                        } else {
                            raw_ty
                        };
                        return (!self.sema.types.is_unsized(it)).then_some(it);
                    };
                    let cp = params.get(pidx)?;
                    if let Some(te) = &cp.ty
                        && !super::super::type_expr_has_infer(te)
                        && let Ok(raw_ty) = self.sema.resolve_type(te, self.mod_id, self.self_ty)
                    {
                        let it = if by_ref {
                            self.sema.types.deref_inner(raw_ty).unwrap_or(raw_ty)
                        } else {
                            raw_ty
                        };
                        if !self.sema.types.is_unsized(it) {
                            return Some(it);
                        }
                    }
                    let tuple_pat_hint: Option<TypeId> = {
                        let inner_pat = match &cp.pat.kind {
                            PatKind::Ref { inner, .. } => inner.as_ref(),
                            _ => &cp.pat,
                        };
                        if let PatKind::Tuple {
                            elems,
                            rest_pos: None,
                        } = &inner_pat.kind
                            && elems.len() == 2
                            && let PatKind::Slice(__sl) = &elems[1].kind
                            && let SlicePat {
                                prefix: sl_elems,
                                rest: None,
                                suffix: sl_suffix,
                            } = __sl.as_ref()
                            && sl_suffix.is_empty()
                            && !sl_elems.is_empty()
                            && let ExprKind::MethodCall(__mc) = &receiver.kind
                            && let MethodCallExpr {
                                receiver: enum_recv,
                                method: em,
                                args: eargs,
                                ..
                            } = __mc.as_ref()
                            && em == "enumerate"
                            && eargs.is_empty()
                            && let ExprKind::MethodCall(__mc) = &enum_recv.kind
                            && let MethodCallExpr {
                                receiver: aw_recv,
                                method: awm,
                                ty_args: awta,
                                args: awargs,
                            } = __mc.as_ref()
                            && awm == "array_windows"
                            && awta.is_empty()
                            && awargs.is_empty()
                            && let Some(sty) = self.quick_infer_expr_ty(aw_recv)
                            && let inner_s = self.sema.types.deref_inner(sty).unwrap_or(sty)
                            && let Some(elem) = match self.sema.types.get(inner_s) {
                                TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                                _ => self.sema.vec_elem_ty(inner_s),
                            }
                        {
                            let arr_ty = self.sema.types.intern_array(elem, sl_elems.len() as u64);
                            let ref_arr = self.sema.types.intern_ref(false, arr_ty);
                            Some(self.sema.types.intern_tuple(vec![TY_USIZE, ref_arr]))
                        } else if let PatKind::Tuple { elems, .. } = &inner_pat.kind
                            && !elems.is_empty()
                        {
                            let root_iter_arr_tup: Option<(bool, &[Expr])> = {
                                let mut cur = receiver;
                                let mut via_iter_ref = false;
                                loop {
                                    match &cur.kind {
                                        ExprKind::MethodCall(__mc)
                                            if let MethodCallExpr {
                                                receiver: r,
                                                method: m,
                                                ..
                                            } = __mc.as_ref()
                                                && matches!(
                                                    m.as_str(),
                                                    "iter" | "iter_mut" | "into_iter"
                                                ) =>
                                        {
                                            if matches!(m.as_str(), "iter" | "iter_mut") {
                                                via_iter_ref = true;
                                            }
                                            cur = r;
                                        }
                                        ExprKind::Unary {
                                            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                            expr: inner,
                                        } => cur = inner,
                                        _ => break,
                                    }
                                }
                                if let ExprKind::Array(es) = &cur.kind
                                    && let Some(Expr {
                                        kind: ExprKind::Tuple(ts),
                                        ..
                                    }) = es.first()
                                    && ts.len() == elems.len()
                                {
                                    Some((via_iter_ref, ts.as_slice()))
                                } else {
                                    None
                                }
                            };
                            let mut etys = Vec::with_capacity(elems.len());
                            let mut ok = true;
                            for (eidx, el) in elems.iter().enumerate() {
                                let from_body = if let PatKind::Ident {
                                    name: ename,
                                    subpat: None,
                                    ..
                                } = &el.kind
                                {
                                    self.scan_expr_for_var_hint(ename, body)
                                        .filter(|&et| !self.sema.types.is_unsized(et))
                                } else {
                                    None
                                };
                                let resolved_slot = if let Some(et) = from_body {
                                    if root_iter_arr_tup.is_some_and(|(vr, _)| vr) {
                                        Some(self.sema.types.deref_inner(et).unwrap_or(et))
                                    } else {
                                        Some(et)
                                    }
                                } else if let Some((_, ts)) = root_iter_arr_tup
                                    && !is_untyped_int_expr(&ts[eidx])
                                    && let Some(qt) = self.quick_infer_expr_ty(&ts[eidx])
                                    && !self.sema.types.is_unsized(qt)
                                {
                                    Some(qt)
                                } else {
                                    None
                                };
                                if let Some(et) = resolved_slot {
                                    etys.push(et);
                                } else {
                                    ok = false;
                                    break;
                                }
                            }
                            if ok {
                                Some(self.sema.types.intern_tuple(etys))
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    };
                    if let Some(tt) = tuple_pat_hint {
                        return Some(tt);
                    }
                    let (pname, peeled_pat_ref) = match &cp.pat.kind {
                        PatKind::Ident {
                            name, subpat: None, ..
                        } => (name.as_str(), false),
                        PatKind::Ref { inner, .. } => match &inner.kind {
                            PatKind::Ident {
                                name, subpat: None, ..
                            } => (name.as_str(), true),
                            _ => return None,
                        },
                        _ => return None,
                    };
                    let raw = self.scan_expr_for_var_hint(pname, body).or_else(|| {
                        // `buf.as_chunks().0.iter().position(|c| *c == [0, 0])`: infer `[u8; 2]`
                        // from untyped array literal length combined with `buf`'s slice element type.
                        let arr_len = match &body.kind {
                            ExprKind::Binary {
                                op: BinOpKind::Eq | BinOpKind::Ne,
                                lhs,
                                rhs,
                            } => {
                                let other = if matches!(
                                    &lhs.kind,
                                    ExprKind::Unary { op: UnaryOp::Deref, expr }
                                        if super::super::ast_util::is_var_path(expr, pname)
                                ) || super::super::ast_util::is_var_path(lhs, pname)
                                {
                                    Some(rhs.as_ref())
                                } else if matches!(
                                    &rhs.kind,
                                    ExprKind::Unary { op: UnaryOp::Deref, expr }
                                        if super::super::ast_util::is_var_path(expr, pname)
                                ) || super::super::ast_util::is_var_path(rhs, pname)
                                {
                                    Some(lhs.as_ref())
                                } else {
                                    None
                                };
                                other.and_then(|o| match &o.kind {
                                    ExprKind::Array(es) if !es.is_empty() => Some(es.len() as u64),
                                    ExprKind::Unary {
                                        op: UnaryOp::AddrOf,
                                        expr: inner,
                                    } => match &inner.kind {
                                        ExprKind::Array(es) if !es.is_empty() => {
                                            Some(es.len() as u64)
                                        }
                                        _ => None,
                                    },
                                    _ => None,
                                })
                            }
                            _ => None,
                        }?;
                        if let ExprKind::MethodCall(__mc) = &receiver.kind
                            && let MethodCallExpr {
                                receiver: r_field,
                                method: rm,
                                ..
                            } = __mc.as_ref()
                            && rm == "iter"
                            && let ExprKind::Field {
                                base: chunks_call,
                                field: FieldName::Index(0),
                            } = &r_field.kind
                            && let ExprKind::MethodCall(__mc) = &chunks_call.kind
                            && let MethodCallExpr {
                                receiver: slice_e,
                                method: cm,
                                ..
                            } = __mc.as_ref()
                            && cm == "as_chunks"
                            && let Some(sty) = self.quick_infer_expr_ty(slice_e)
                        {
                            let inner_s = self.sema.types.deref_inner(sty).unwrap_or(sty);
                            let elem = match self.sema.types.get(inner_s) {
                                TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                                _ => self.sema.vec_elem_ty(inner_s),
                            }?;
                            Some(self.sema.types.intern_array(elem, arr_len))
                        } else {
                            None
                        }
                    })?;
                    let it = if by_ref && !peeled_pat_ref {
                        self.sema.types.deref_inner(raw).unwrap_or(raw)
                    } else {
                        raw
                    };
                    (!self.sema.types.is_unsized(it)).then_some(it)
                })
            }
        {
            let saved_rfo_recv = self.arg_future_output.take();
            let saved_tok_iter = self.try_ok_hint;
            if self.try_ok_hint.is_none()
                && matches!(method, "map" | "and_then")
                && args.len() == 1
                && let ExprKind::Closure {
                    params: cparams, ..
                } = &args[0].kind
                && cparams.len() == 1
                && cparams[0]
                    .ty
                    .as_ref()
                    .is_some_and(|t| !super::super::ast_util::type_expr_has_infer(t))
            {
                self.try_ok_hint = Some(item_ty);
            }
            let res = self.check_iter_expr_with_item_hint(receiver, item_ty);
            self.try_ok_hint = saved_tok_iter;
            self.arg_future_output = saved_rfo_recv;
            res?
        } else {
            let saved_rfo_recv = self.arg_future_output.take();
            let prev_prov_err_recv = self.provisional_result_err;
            if recv_exp.is_none()
                && matches!(method, "boxed" | "boxed_local")
                && args.is_empty()
                && let Some(exp_ty) = expected
                && let Some(fut_tid) = self.sema.core_future_trait_id()
                && let Some(out_ty) = self
                    .sema
                    .resolve_assoc_type(exp_ty, Some(fut_tid), "Output")
            {
                self.arg_future_output = Some(out_ty);
            }
            if recv_exp.is_none()
                && method == "map"
                && args.len() == 1
                && matches!(receiver.kind, ExprKind::Async(_))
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
                && let Some(out_ty) = self.scan_expr_for_var_hint(pname, cbody)
                && !self.sema.types.is_unsized(out_ty)
            {
                self.arg_future_output = Some(out_ty);
            }
            if recv_exp.is_none()
                && method == "map_err"
                && args.len() == 1
                && let ExprKind::Field {
                    base,
                    field: FieldName::Named(fnm),
                } = &receiver.kind
                && fnm == "await"
                && matches!(base.kind, ExprKind::Async(_))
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
                && let Some(err_ty) = self.scan_expr_for_var_hint(pname, cbody)
                && !self.sema.types.is_unsized(err_ty)
            {
                self.provisional_result_err = Some(err_ty);
            }
            let prev_try_err_recv = self.try_err_hint;
            let prev_try_ok_recv = self.try_ok_hint;
            let prev_rpit_iter_item_recv = self.rpit_iter_item;
            let keep_builder_csig = self.expected_closure_sig.is_some()
                && !args
                    .iter()
                    .any(|a| matches!(a.kind, ExprKind::Closure { .. }))
                && {
                    let mut cur = receiver;
                    for _ in 0..8 {
                        if let ExprKind::MethodCall(__mc) = &cur.kind
                            && let MethodCallExpr { receiver: r, .. } = __mc.as_ref()
                        {
                            cur = r;
                        } else {
                            break;
                        }
                    }
                    matches!(
                        &cur.kind,
                        ExprKind::Call { args: rargs, .. }
                            if rargs.iter().any(|a| matches!(
                                &a.kind,
                                ExprKind::Closure { params: cp, .. }
                                    if cp.iter().any(|p| p.ty.is_none())
                            ))
                    )
                };
            let prev_csig_recv = if keep_builder_csig {
                self.expected_closure_sig.clone()
            } else {
                self.expected_closure_sig.take()
            };
            if matches!(method, "map_err" | "or_else") {
                self.try_err_hint = None;
                self.provisional_result_err = None;
                if method == "map_err"
                    && self.try_ok_hint.is_none()
                    && let Some(exp_ty) = eff_expected
                    && let TypeKind::Enum(et) = self.sema.types.get(exp_ty)
                    && let Some(ov) = et
                        .variants
                        .iter()
                        .find(|v| v.name == "Ok" && v.fields.len() == 1)
                {
                    self.try_ok_hint = Some(ov.fields[0].ty);
                }
            }
            if matches!(method, "map" | "and_then")
                && let Some(exp_ty) = eff_expected
                && let TypeKind::Enum(et) = self.sema.types.get(exp_ty)
                && let Some(ev) = et
                    .variants
                    .iter()
                    .find(|v| v.name == "Err" && v.fields.len() == 1)
            {
                self.try_err_hint = Some(ev.fields[0].ty);
            }
            if recv_exp.is_none()
                && method == "choose_multiple"
                && let Some(exp_ty) = eff_expected
                && let Some(elem_ty) = self.sema.vec_elem_ty(exp_ty)
                && self.sema.types.is_int(elem_ty)
                && let ExprKind::Range {
                    start,
                    end,
                    inclusive,
                } = &receiver.kind
                && (start
                    .as_deref()
                    .is_some_and(super::super::ast_util::is_untyped_num_lit)
                    || end
                        .as_deref()
                        .is_some_and(super::super::ast_util::is_untyped_num_lit))
            {
                let rname = match (start.is_some(), end.is_some(), *inclusive) {
                    (true, true, true) => Some("RangeInclusive"),
                    (true, true, false) => Some("Range"),
                    (true, false, false) => Some("RangeFrom"),
                    _ => None,
                };
                if let Some(rname) = rname
                    && let Some(cm) = self.sema.core_mod_id
                    && let Some(&ops_mod) = self.sema.modules[cm].submodules.get("ops")
                    && let Some(&rgid) = self.sema.modules[ops_mod].generic_types.get(rname)
                    && let Ok(rty) = self.sema.instantiate_generic_type_mono(
                        rgid,
                        vec![MonoArg::Type(elem_ty)],
                        receiver.span,
                    )
                {
                    recv_exp = Some(rty);
                }
            }
            if recv_exp.is_none()
                && method == "allow_identifier_not_found"
                && args.is_empty()
                && let Some(exp_ty) = eff_expected
                && let TypeKind::Enum(res_et) = self.sema.types.get(exp_ty).clone()
                && let Some(ok_v) = res_et
                    .variants
                    .iter()
                    .find(|v| v.name == "Ok" && v.fields.len() == 1)
                && let Some(err_v) = res_et
                    .variants
                    .iter()
                    .find(|v| v.name == "Err" && v.fields.len() == 1)
                && let TypeKind::Enum(opt_et) = self.sema.types.get(ok_v.fields[0].ty).clone()
                && let Some(some_v) = opt_et
                    .variants
                    .iter()
                    .find(|v| v.name == "Some" && v.fields.len() == 1)
                && let Some(res_gid) = self.sema.core_result_gid()
                && let Ok(inner_res) = self.sema.instantiate_generic_type_mono(
                    res_gid,
                    vec![
                        MonoArg::Type(some_v.fields[0].ty),
                        MonoArg::Type(err_v.fields[0].ty),
                    ],
                    span,
                )
            {
                recv_exp = Some(inner_res);
            }
            if recv_exp.is_none()
                && method == "map"
                && args.len() == 1
                && let ExprKind::Closure {
                    params: cparams,
                    body: cbody,
                    ..
                } = &args[0].kind
                && cparams.len() == 1
                && cparams[0].ty.is_none()
                && let PatKind::Ident {
                    name: pname,
                    subpat: None,
                    ..
                } = &cparams[0].pat.kind
                && let Some(exp_ty) = eff_expected
            {
                // Propagate `Option<FieldTy>` backward through `.map(|r| r.field)` when
                // the receiver comes from a multi-impl generic trait call (e.g.
                // `provider.load(req).allow_identifier_not_found()?.map(|r| r.payload)`).
                if let ExprKind::Field {
                    base: fbase,
                    field: FieldName::Named(fname),
                } = &cbody.kind
                    && super::super::ast_util::is_var_path(fbase, pname)
                    && let Some(opt_gid) = self.sema.core_option_gid()
                    && self
                        .sema
                        .mono_type_origin
                        .get(&exp_ty)
                        .is_some_and(|(og, _)| *og == opt_gid)
                    && let TypeKind::Enum(et) = self.sema.types.get(exp_ty).clone()
                    && let Some(field_ty) = et
                        .variants
                        .iter()
                        .find(|v| v.name == "Some" && v.fields.len() == 1)
                        .map(|v| v.fields[0].ty)
                {
                    let mut inner_r = receiver;
                    loop {
                        match &inner_r.kind {
                            ExprKind::Try(ir) => inner_r = ir,
                            ExprKind::MethodCall(__mc5)
                                if let MethodCallExpr {
                                    receiver: r2,
                                    method: m2,
                                    args: a2,
                                    ..
                                } = __mc5.as_ref()
                                    && m2 == "allow_identifier_not_found"
                                    && a2.is_empty() =>
                            {
                                inner_r = r2;
                            }
                            _ => break,
                        }
                    }
                    if let ExprKind::MethodCall(__mc) = &inner_r.kind
                        && let MethodCallExpr {
                            receiver: r0,
                            method: m0,
                            ..
                        } = __mc.as_ref()
                        && let Some(r0_ty_raw) = self.quick_infer_expr_ty(r0)
                    {
                        let r0_ty = self.sema.types.deref_inner(r0_ty_raw).unwrap_or(r0_ty_raw);
                        if let Some((_, _, fdecl, _, fn_mod, _)) =
                            self.sema.find_trait_impl_method(r0_ty, m0, None)
                            && let Some(ret_te) = &fdecl.ret
                        {
                            let (umod, exp_rt) =
                                self.expand_type_alias_for_unify(fn_mod, ret_te.clone());
                            if let TypeExprKind::Path { args: rargs, .. } = &exp_rt.kind
                                && let Some(GenericArg::Type(TypeExpr {
                                    kind: TypeExprKind::Path { segs: ssegs, .. },
                                    ..
                                })) = rargs.first()
                                && let Some(raw_sgid) =
                                    self.sema.resolve_generic_type_path(ssegs, umod)
                                && let sgid = self.unwrap_generic_type_alias(raw_sgid)
                                && let crate::rust::sema::generics::GenericTypeKind::Struct(sd) =
                                    self.sema.generic_types[sgid.0 as usize].kind.clone()
                                && let crate::rust::ast::StructKind::Named(nfs) = &sd.kind
                                && let Some(nf) = nfs.iter().find(|f| f.name == *fname)
                            {
                                let s_gens =
                                    self.sema.generic_types[sgid.0 as usize].generics.clone();
                                let s_mod = self.sema.generic_types[sgid.0 as usize].mod_id;
                                let mut inf_t = BTreeMap::new();
                                let mut inf_c = BTreeMap::new();
                                self.sema.unify_type_expr(
                                    &nf.ty, field_ty, &s_gens, &mut inf_t, &mut inf_c, s_mod, None,
                                );
                                let mut margs = Vec::with_capacity(s_gens.len());
                                let mut all_b = true;
                                for gp in &s_gens {
                                    match gp {
                                        GenericParam::Type(__tp) => {
                                            let TypeGenericParam { name: gn, .. } = __tp.as_ref();
                                            if let Some(&ty) = inf_t.get(gn) {
                                                margs.push(MonoArg::Type(ty));
                                            } else {
                                                all_b = false;
                                                break;
                                            }
                                        }
                                        GenericParam::Const(__cp) => {
                                            let ConstGenericParam { name: gn, .. } = __cp.as_ref();
                                            if let Some(&(v, _)) = inf_c.get(gn) {
                                                margs.push(MonoArg::Const(v));
                                            } else {
                                                all_b = false;
                                                break;
                                            }
                                        }
                                    }
                                }
                                if all_b
                                    && let Ok(resp_ty) =
                                        self.sema.instantiate_generic_type_mono(sgid, margs, span)
                                    && let Ok(opt_resp) = self.sema.instantiate_generic_type_mono(
                                        opt_gid,
                                        vec![MonoArg::Type(resp_ty)],
                                        span,
                                    )
                                {
                                    recv_exp = Some(opt_resp);
                                }
                            }
                        }
                    }
                }
                // Propagate `Poll<Result<T, SrcErr>>` backward through `Poll::map(|r| r.map_err(|err| match err { SrcErr::... => ... }))`.
                if recv_exp.is_none()
                    && let Some((poll_gid, _)) = self.sema.mono_type_origin.get(&exp_ty).cloned()
                    && self.sema.generic_types[poll_gid.0 as usize].name == "Poll"
                    && let TypeKind::Enum(poll_et) = self.sema.types.get(exp_ty).clone()
                    && let Some(ready_ty) = poll_et
                        .variants
                        .iter()
                        .find(|v| v.name == "Ready" && v.fields.len() == 1)
                        .map(|v| v.fields[0].ty)
                    && let TypeKind::Enum(res_et) = self.sema.types.get(ready_ty).clone()
                    && let Some(ok_ty) = res_et
                        .variants
                        .iter()
                        .find(|v| v.name == "Ok" && v.fields.len() == 1)
                        .map(|v| v.fields[0].ty)
                    && let Some(res_gid) = self.sema.core_result_gid()
                    && let cbody_inner = {
                        let mut cur = cbody.as_ref();
                        while let ExprKind::Block { block, .. } = &cur.kind {
                            if block.stmts.is_empty()
                                && let Some(t) = block.tail.as_deref()
                            {
                                cur = t;
                            } else {
                                break;
                            }
                        }
                        cur
                    }
                    && let ExprKind::MethodCall(__mc) = &cbody_inner.kind
                    && let MethodCallExpr {
                        receiver: me_recv,
                        method: me_m,
                        args: me_args,
                        ..
                    } = __mc.as_ref()
                    && me_m == "map_err"
                    && me_args.len() == 1
                    && super::super::ast_util::is_var_path(me_recv, pname)
                    && let ExprKind::Closure {
                        params: eparams,
                        body: ebody,
                        ..
                    } = &me_args[0].kind
                    && eparams.len() == 1
                    && let ExprKind::Match { arms: earms, .. } = &ebody.kind
                {
                    let src_err_ty = earms.iter().find_map(|arm| match &arm.pat.kind {
                        PatKind::Path(segs) if segs.len() >= 2 => self
                            .sema
                            .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                            .map(|(et, _)| et),
                        PatKind::TupleStruct(__ts)
                            if let TupleStructPat { path: segs, .. } = __ts.as_ref()
                                && segs.len() >= 2 =>
                        {
                            self.sema
                                .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                                .map(|(et, _)| et)
                        }
                        _ => None,
                    });
                    if let Some(se) = src_err_ty
                        && let Ok(src_res) = self.sema.instantiate_generic_type_mono(
                            res_gid,
                            vec![MonoArg::Type(ok_ty), MonoArg::Type(se)],
                            span,
                        )
                        && let Ok(src_poll) = self.sema.instantiate_generic_type_mono(
                            poll_gid,
                            vec![MonoArg::Type(src_res)],
                            span,
                        )
                    {
                        recv_exp = Some(src_poll);
                    }
                }
            }
            if recv_exp.is_none()
                && method == "map"
                && args.len() == 1
                && let ExprKind::Closure {
                    params: cparams,
                    body: cbody,
                    ..
                } = &args[0].kind
                && cparams.len() == 1
            {
                if let Some(pty) = &cparams[0].ty
                    && !super::super::ast_util::type_expr_has_infer(pty)
                    && let Ok(p0) = self.sema.resolve_type(pty, self.mod_id, self.self_ty)
                {
                    self.try_ok_hint = Some(p0);
                } else if cparams[0].ty.is_none()
                    && let PatKind::Ident {
                        name: pname,
                        subpat: None,
                        ..
                    } = &cparams[0].pat.kind
                    && let Some(mapped_ok) = eff_expected
                        .and_then(|exp_ty| match self.sema.types.get(exp_ty) {
                            TypeKind::Enum(et) => et
                                .variants
                                .iter()
                                .find(|v| {
                                    matches!(v.name.as_str(), "Ok" | "Some") && v.fields.len() == 1
                                })
                                .map(|v| v.fields[0].ty),
                            _ => None,
                        })
                        .or(incoming_try_ok)
                    && let Some(p0) = self.unwrap_var_use(cbody, pname, mapped_ok)
                    && !self.sema.types.is_unsized(p0)
                {
                    self.try_ok_hint = Some(p0);
                }
            }
            if recv_exp.is_none()
                && method == "map"
                && args.len() == 1
                && (matches!(
                    &receiver.kind,
                    ExprKind::MethodCall(__mc)
                        if { let MethodCallExpr { method: rm, args: rargs, ty_args: rta, .. } = __mc.as_ref(); matches!(
                            rm.as_str(),
                            "parse"
                                | "try_into"
                                | "copied"
                                | "cloned"
                                | "first_chunk"
                                | "last_chunk"
                        ) && rargs.is_empty()
                            && rta.is_empty() })
                    || matches!(
                        &receiver.kind,
                        ExprKind::Call { callee, .. }
                            if matches!(
                                &callee.kind,
                                ExprKind::Path { segs, args: __pa }
                                    if segs.len() >= 2
                                        && __pa.parent_ty_args().is_empty()
                                        && __pa.ty_args().is_empty()
                                        && (self.sema.resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id).is_some()
                                            || self.sema.resolve_trait_path(&segs[..segs.len() - 1], self.mod_id).is_some())
                            )
                    ))
                && let ExprKind::Path {
                    segs: fsegs,
                    args: __pa,
                } = &args[0].kind
                && __pa.parent_ty_args().is_empty()
                && __pa.ty_args().is_empty()
            {
                let param0_ty: Option<TypeId> = self
                    .sema
                    .resolve_fn_path(fsegs, self.mod_id, self.self_ty)
                    .and_then(|fid| self.sema.fn_sigs[fid.0 as usize].params.first().copied())
                    .or_else(|| {
                        if fsegs.len() >= 2
                            && let Some(owner_ty) = self.sema.resolve_type_path_or_assoc(
                                &fsegs[..fsegs.len() - 1],
                                self.mod_id,
                                self.self_ty,
                            )
                        {
                            let mname = fsegs.last().unwrap();
                            if self.sema.types.is_int(owner_ty)
                                && matches!(
                                    mname.as_str(),
                                    "from_le_bytes" | "from_be_bytes" | "from_ne_bytes"
                                )
                            {
                                Some(
                                    self.sema
                                        .types
                                        .intern_array(TY_U8, self.sema.types.size_of(owner_ty)),
                                )
                            } else {
                                self.sema
                                    .get_inherent_method(owner_ty, mname)
                                    .and_then(|fid| {
                                        self.sema.fn_sigs[fid.0 as usize].params.first().copied()
                                    })
                                    .or_else(|| {
                                        self.sema
                                            .find_trait_impl_method(owner_ty, mname, None)
                                            .and_then(|(_, _, fdecl, _, fn_mod, _)| {
                                                match fdecl.params.first() {
                                                    Some(FnParam::SelfParam {
                                                        is_ref: false,
                                                        ..
                                                    }) => Some(owner_ty),
                                                    Some(FnParam::SelfParam {
                                                        is_ref: true,
                                                        is_mut,
                                                        ..
                                                    }) => Some(
                                                        self.sema
                                                            .types
                                                            .intern_ref(*is_mut, owner_ty),
                                                    ),
                                                    Some(FnParam::Typed { ty, .. }) => self
                                                        .sema
                                                        .resolve_type(ty, fn_mod, Some(owner_ty))
                                                        .ok(),
                                                    None => None,
                                                }
                                            })
                                    })
                            }
                        } else {
                            None
                        }
                    })
                    .or_else(|| {
                        if fsegs.len() >= 2
                            && let Some(wgid) = self
                                .sema
                                .resolve_generic_type_path(&fsegs[..fsegs.len() - 1], self.mod_id)
                                .map(|g| self.unwrap_generic_type_alias(g))
                            && let Some(exp_ty) = eff_expected
                            && let TypeKind::Enum(et) = self.sema.types.get(exp_ty).clone()
                            && let Some(ok_v) = et.variants.iter().find(|v| {
                                matches!(v.name.as_str(), "Ok" | "Some") && v.fields.len() == 1
                            })
                            && let ok_ty = ok_v.fields[0].ty
                            && let Some((_, imp, fdecl, _)) = self
                                .sema
                                .find_generic_impl_for_type_template(wgid, fsegs.last().unwrap())
                            && fdecl.params.len() == 1
                            && let Some(ret_te) = &fdecl.ret
                        {
                            let ret_rep = super::super::ast_util::replace_self_type_expr(
                                ret_te,
                                &imp.block.target,
                            );
                            let mut inf_t = BTreeMap::new();
                            let mut inf_c = BTreeMap::new();
                            let mut all_g = imp.block.generics.clone();
                            all_g.extend(fdecl.generics.iter().cloned());
                            self.sema.unify_type_expr(
                                &ret_rep, ok_ty, &all_g, &mut inf_t, &mut inf_c, imp.mod_id, None,
                            );
                            let p0_te = match fdecl.params.first() {
                                Some(FnParam::SelfParam { is_ref: false, .. }) => {
                                    Some(imp.block.target.clone())
                                }
                                Some(FnParam::SelfParam {
                                    is_ref: true,
                                    is_mut,
                                    span: psp,
                                }) => Some(TypeExpr {
                                    kind: TypeExprKind::Ref {
                                        mutable: *is_mut,
                                        inner: Box::new(imp.block.target.clone()),
                                    },
                                    span: *psp,
                                }),
                                Some(FnParam::Typed { ty: pte, .. }) => {
                                    Some(super::super::ast_util::replace_self_type_expr(
                                        pte,
                                        &imp.block.target,
                                    ))
                                }
                                None => None,
                            };
                            p0_te.and_then(|pte| {
                                self.try_resolve_under(&pte, imp.mod_id, None, None, &inf_t, &inf_c)
                            })
                        } else {
                            None
                        }
                    })
                    .or_else(|| {
                        if fsegs.last().map(String::as_str) == Some("into")
                            && fsegs.len() >= 2
                            && self
                                .sema
                                .resolve_trait_path(&fsegs[..fsegs.len() - 1], self.mod_id)
                                == self.sema.core_trait_id("convert", "Into")
                            && let ExprKind::Call { callee, .. } = &receiver.kind
                            && let ExprKind::Path { segs: csegs, .. } = &callee.kind
                            && csegs.len() >= 2
                            && let Some(bgid) = self.sema.core_box_gid()
                            && self
                                .sema
                                .resolve_generic_type_path(&csegs[..csegs.len() - 1], self.mod_id)
                                .map(|g| self.unwrap_generic_type_alias(g))
                                == Some(bgid)
                            && let Some(exp_ty) = eff_expected
                            && let TypeKind::Enum(et) = self.sema.types.get(exp_ty).clone()
                            && let Some(ok_v) = et.variants.iter().find(|v| {
                                matches!(v.name.as_str(), "Ok" | "Some") && v.fields.len() == 1
                            })
                            && let Some(inner) = self.sema.rc_inner_ty(ok_v.fields[0].ty)
                        {
                            self.sema
                                .instantiate_generic_type_mono(
                                    bgid,
                                    vec![MonoArg::Type(inner)],
                                    span,
                                )
                                .ok()
                        } else {
                            None
                        }
                    });
                if let Some(p0) = param0_ty {
                    self.try_ok_hint = Some(p0);
                }
            }
            let recv_exp = if recv_exp.is_none()
                && method == "assume_init"
                && args.is_empty()
                && let Some(exp_ty) = eff_expected
                && !self.sema.types.is_unsized(exp_ty)
                && let Some(mu_gid) = self.sema.resolve_generic_type_path(
                    &[
                        String::new(),
                        String::from("core"),
                        String::from("mem"),
                        String::from("MaybeUninit"),
                    ],
                    self.mod_id,
                )
                && let Ok(mu_ty) = self.sema.instantiate_generic_type_mono(
                    mu_gid,
                    vec![MonoArg::Type(exp_ty)],
                    span,
                ) {
                Some(mu_ty)
            } else {
                recv_exp
            };
            let recv_exp = if recv_exp.is_none()
                && method == "contains"
                && args.len() == 1
                && matches!(
                    receiver.kind,
                    ExprKind::Array(_) | ExprKind::ArrayRepeat { .. }
                )
                && let Some(aty) = self.quick_infer_expr_ty(&args[0])
                && let Some(inner) = self.sema.types.deref_inner(aty)
            {
                Some(self.sema.types.intern_slice(inner))
            } else {
                recv_exp
            };
            let saved_prok_recv = self.provisional_result_ok;
            let prev_nom_ie_recv = self.nom_parser_ie;
            let prev_split_tup_tok = self.split_tuple_try_ok;
            if matches!(method, "with_span" | "with_taken")
                && args.is_empty()
                && self.nom_parser_ie.is_some()
                && self.try_ok_hint.is_none()
                && let Some(ok_t) = incoming_try_ok
            {
                let inner_ok = match self.sema.types.get(ok_t) {
                    TypeKind::Tuple(tt) if tt.elems.len() == 2 => tt.elems[0],
                    _ => ok_t,
                };
                self.try_ok_hint = Some(inner_ok);
            }
            if method == "into_iter"
                && args.is_empty()
                && ty_args.is_empty()
                && self.try_ok_hint.is_none()
                && let Some(ok_t) = incoming_try_ok
                && matches!(
                    &receiver.kind,
                    ExprKind::Try(inner)
                        if matches!(
                            &inner.kind,
                            ExprKind::MethodCall(__mc)
                                if { let MethodCallExpr { method: pm, ty_args: pta, .. } = __mc.as_ref(); pm == "parse_terminated" && pta.is_empty() })
                )
            {
                self.try_ok_hint = Some(ok_t);
            }
            let prev_ep_recv = if matches!(method, "with_span" | "with_taken")
                && args.is_empty()
                && self.nom_parser_ie.is_some()
                && let Some((pm, pte, psub)) = self.expected_partial_ty.clone()
                && let TypeExprKind::Tuple(pts) = pte.kind
                && pts.len() == 2
            {
                Some(self.expected_partial_ty.replace((pm, pts[0].clone(), psub)))
            } else {
                None
            };
            let mut recv_exp = recv_exp;
            if recv_exp.is_none()
                && let Some(exp_ty) = eff_expected
                && matches!(
                    receiver.kind,
                    ExprKind::Call { .. } | ExprKind::MethodCall(_)
                )
            {
                recv_exp = crate::rust::sema::infer_cx::solve_expr::solve_method_recv_expected(
                    self, receiver, method, ty_args, args, exp_ty, span,
                );
            }
            if recv_exp.is_none()
                && let Some((nom_i, nom_e)) = self.nom_parser_ie
                && let ExprKind::Path { segs, args: __pa } = &receiver.kind
                && __pa.parent_ty_args().is_empty()
                && __pa.ty_args().is_empty()
                && let Some(last_seg) = segs.last().map(String::as_str)
                && matches!(last_seg, "any" | "fail")
                && let Some(gfn) = self.sema.resolve_generic_fn_path(segs, self.mod_id)
                && self.sema.generic_fns[gfn.0 as usize].decl.params.len() == 1
                && let Some(out_ty) = if last_seg == "any" {
                    self.sema.resolve_assoc_type(nom_i, None, "Token")
                } else {
                    self.try_ok_hint
                }
                && let Some(rgid) = self.sema.core_result_gid()
                && let Ok(res_ty) = self.sema.instantiate_generic_type_mono(
                    rgid,
                    vec![MonoArg::Type(out_ty), MonoArg::Type(nom_e)],
                    span,
                )
            {
                let mut_i = self.sema.types.intern_ref(true, nom_i);
                recv_exp = Some(self.sema.types.intern_fn_ptr(FnPtrType {
                    params: vec![mut_i],
                    ret: res_ty,
                    is_c_abi: false,
                    is_variadic: false,
                }));
            }
            if self.nom_parser_ie.is_some()
                && method == "map"
                && args.len() == 1
                && matches!(
                    &receiver.kind,
                    ExprKind::MethodCall(__mc)
                        if { let MethodCallExpr { method: rm, args: ra, .. } = __mc.as_ref(); matches!(rm.as_str(), "with_span" | "with_taken") && ra.is_empty() })
                && let ExprKind::Closure {
                    params: cparams,
                    body: cbody,
                    ..
                } = &args[0].kind
                && cparams.len() == 1
                && let PatKind::Tuple { elems: pel, .. } = &cparams[0].pat.kind
                && pel.len() == 2
                && let PatKind::Ident {
                    name: val_name,
                    subpat: None,
                    ..
                } = &pel[0].kind
            {
                let inner_ok = self.scan_expr_for_var_hint(val_name, cbody).or_else(|| {
                    let ok_t = incoming_try_ok?;
                    self.unwrap_var_use(cbody, val_name, ok_t)
                });
                if let Some(vt) = inner_ok
                    && !self.sema.types.is_unsized(vt)
                {
                    self.try_ok_hint = Some(vt);
                }
            } else if self.nom_parser_ie.is_some()
                && method == "verify"
                && args.len() == 1
                && let ExprKind::Closure {
                    params: cparams, ..
                } = &args[0].kind
                && cparams.len() == 1
                && let Some(pte) = &cparams[0].ty
                && let TypeExprKind::Ref { inner: p_in, .. } = &pte.kind
                && !super::super::ast_util::type_expr_has_infer(p_in)
                && let Ok(vt) = self.sema.resolve_type(p_in, self.mod_id, self.self_ty)
            {
                self.try_ok_hint = Some(vt);
            } else if self.nom_parser_ie.is_some()
                && matches!(method, "map" | "try_map")
                && args.len() == 1
                && let ExprKind::Closure {
                    params: cparams, ..
                } = &args[0].kind
                && cparams.len() == 1
                && let Some(pte) = &cparams[0].ty
                && !super::super::ast_util::type_expr_has_infer(pte)
                && let Ok(pt) = self.sema.resolve_type(pte, self.mod_id, self.self_ty)
            {
                self.try_ok_hint = Some(pt);
                if matches!(receiver.kind, ExprKind::Tuple(_)) {
                    self.split_tuple_try_ok = true;
                }
            } else if self.nom_parser_ie.is_some()
                && matches!(method, "map" | "try_map" | "and_then" | "take" | "value")
            {
                self.try_ok_hint = None;
            }
            if matches!(method, "map" | "try_map")
                && args.len() == 1
                && self.nom_parser_ie.is_some()
                && let ExprKind::Closure {
                    params: cparams, ..
                } = &args[0].kind
                && cparams.len() == 1
            {
                let mut unwrapped_recv = receiver;
                while let ExprKind::MethodCall(__mc) = &unwrapped_recv.kind
                    && let MethodCallExpr {
                        receiver: ur,
                        method: um,
                        ..
                    } = __mc.as_ref()
                    && matches!(um.as_str(), "context" | "with_span" | "with_recognized")
                {
                    unwrapped_recv = ur;
                }
                if let ExprKind::Call {
                    callee: rcallee,
                    args: rargs,
                } = &unwrapped_recv.kind
                    && rargs.len() >= 2
                    && let ExprKind::Path { segs: rsegs, .. } = &rcallee.kind
                    && let Some(parser_arg_idx) = match rsegs.last().map(String::as_str) {
                        Some("repeat" | "separated") => Some(1usize),
                        Some("separated1") => Some(0usize),
                        _ => None,
                    }
                {
                    if matches!(
                        &cparams[0].pat.kind,
                        PatKind::Tuple { elems, rest_pos: None } if elems.is_empty()
                    ) {
                        self.try_ok_hint = Some(TY_UNIT);
                    } else if let Some(TypeExpr {
                        kind:
                            TypeExprKind::Path {
                                segs: vsegs,
                                args: vargs,
                            },
                        ..
                    }) = &cparams[0].ty
                        && vsegs.last().map(String::as_str) == Some("Vec")
                        && vargs.len() == 1
                        && matches!(
                            vargs[0],
                            GenericArg::Type(TypeExpr {
                                kind: TypeExprKind::Infer,
                                ..
                            })
                        )
                    {
                        let saved_tok_inner = self.try_ok_hint.take();
                        let inner_p_ty =
                            self.quick_infer_expr_ty(&rargs[parser_arg_idx])
                                .or_else(|| {
                                    self.check_expr(&rargs[parser_arg_idx], None)
                                        .ok()
                                        .map(|h| h.ty)
                                });
                        self.try_ok_hint = saved_tok_inner;
                        if let Some(pty) = inner_p_ty {
                            let elem_out = match self.sema.types.get(pty) {
                                TypeKind::FnPtr(fp) => match self.sema.types.get(fp.ret) {
                                    TypeKind::Enum(et) => et
                                        .variants
                                        .iter()
                                        .find(|v| v.name == "Ok" && v.fields.len() == 1)
                                        .map(|v| v.fields[0].ty),
                                    _ => None,
                                },
                                _ => self
                                    .sema
                                    .closures
                                    .get(&pty)
                                    .and_then(|c| match self.sema.types.get(c.ret) {
                                        TypeKind::Enum(et) => et
                                            .variants
                                            .iter()
                                            .find(|v| v.name == "Ok" && v.fields.len() == 1)
                                            .map(|v| v.fields[0].ty),
                                        _ => None,
                                    })
                                    .or_else(|| {
                                        let (nom_i, nom_e) = self.nom_parser_ie?;
                                        self.resolve_winnow_parser_output(pty, nom_i, nom_e, 0)
                                    }),
                            };
                            if let Some(eo) = elem_out
                                && let Some(vgid) = self.sema.core_vec_gid()
                                && let Ok(vec_ty) = self.sema.instantiate_generic_type_mono(
                                    vgid,
                                    vec![MonoArg::Type(eo)],
                                    span,
                                )
                            {
                                self.try_ok_hint = Some(vec_ty);
                            }
                        }
                    }
                }
            }
            if matches!(method, "parse" | "parse_complete")
                && args.len() == 1
                && let Some(a0_ty) = self.quick_infer_expr_ty(&args[0])
            {
                let outer_e = eff_expected
                    .and_then(|exp_ty| match self.sema.types.get(exp_ty) {
                        TypeKind::Enum(et) => et
                            .variants
                            .iter()
                            .find(|v| v.name == "Err" && v.fields.len() == 1)
                            .map(|v| v.fields[0].ty),
                        _ => None,
                    })
                    .or_else(|| self.nom_parser_ie.map(|(_, e)| e))
                    .or_else(|| {
                        (!self.is_inferring_ret)
                            .then(|| match self.sema.types.get(self.ret_ty) {
                                TypeKind::Enum(et) => et
                                    .variants
                                    .iter()
                                    .find(|v| v.name == "Err" && v.fields.len() == 1)
                                    .map(|v| v.fields[0].ty),
                                _ => None,
                            })
                            .flatten()
                    });
                if let Some(pe_ty) = outer_e
                    && let Some((pe_gid, pe_margs)) =
                        self.sema.mono_type_origin.get(&pe_ty).cloned()
                {
                    let pe_name = self.sema.generic_types[pe_gid.0 as usize].name.clone();
                    if pe_name == "ParseError"
                        && pe_margs.len() == 2
                        && let MonoArg::Type(ctx_err_ty) = pe_margs[1]
                        && let pe_mod = self.sema.generic_types[pe_gid.0 as usize].mod_id
                        && let Some(&em_gid) =
                            self.sema.modules[pe_mod].generic_types.get("ErrMode")
                        && let Ok(em_ty) = self.sema.instantiate_generic_type_mono(
                            em_gid,
                            vec![MonoArg::Type(ctx_err_ty)],
                            span,
                        )
                    {
                        self.nom_parser_ie = Some((a0_ty, em_ty));
                    } else if pe_name == "Err"
                        && pe_margs.len() == 1
                        && let MonoArg::Type(inner_e) = pe_margs[0]
                    {
                        self.nom_parser_ie = Some((a0_ty, inner_e));
                    }
                }
                let parse_ok = eff_expected
                    .or_else(|| (!self.is_inferring_ret).then_some(self.ret_ty))
                    .and_then(|exp_ty| match self.sema.types.get(exp_ty) {
                        TypeKind::Enum(et) => et
                            .variants
                            .iter()
                            .find(|v| v.name == "Ok" && v.fields.len() == 1)
                            .map(|v| v.fields[0].ty),
                        _ => None,
                    })
                    .map(|ok_t| match self.sema.types.get(ok_t) {
                        TypeKind::Tuple(tt) if tt.elems.len() == 2 && tt.elems[0] == a0_ty => {
                            tt.elems[1]
                        }
                        _ => ok_t,
                    });
                if let Some(ok_t) = parse_ok
                    && let ExprKind::Call {
                        callee: rcallee,
                        args: rargs,
                    } = &receiver.kind
                    && let ExprKind::Path { segs: rsegs, .. } = &rcallee.kind
                    && (method == "parse_complete"
                        || (rargs.len() == 2
                            && matches!(rargs[1].kind, ExprKind::Closure { .. })
                            && rsegs.last().map(String::as_str) == Some("map"))
                        || matches!(
                            rsegs.last().map(String::as_str),
                            Some("alt" | "delimited" | "preceded" | "terminated")
                        ))
                {
                    self.try_ok_hint = Some(ok_t);
                }
            }
            if method == "parse_next"
                && args.len() == 1
                && let Some(a0_ty) = self.quick_infer_expr_ty(&args[0])
                && let TypeKind::Ref {
                    mutable: true,
                    inner: inp_ty,
                } = *self.sema.types.get(a0_ty)
            {
                let mut cur_e = self
                    .nom_parser_ie
                    .map(|(_, e)| e)
                    .or_else(|| {
                        (!self.is_inferring_ret)
                            .then(|| match self.sema.types.get(self.ret_ty) {
                                TypeKind::Enum(et) => et
                                    .variants
                                    .iter()
                                    .find(|v| v.name == "Err" && v.fields.len() == 1)
                                    .map(|v| v.fields[0].ty),
                                _ => None,
                            })
                            .flatten()
                    })
                    .unwrap_or(TY_UNIT);
                if let Some((pe_gid, pe_margs)) = self.sema.mono_type_origin.get(&cur_e).cloned()
                    && self.sema.generic_types[pe_gid.0 as usize].name == "ParseError"
                    && pe_margs.len() == 2
                    && let MonoArg::Type(ctx_err_ty) = pe_margs[1]
                {
                    if let Some(sub_e) = self.sema.lookup_subst_type("E")
                        && sub_e != cur_e
                    {
                        cur_e = sub_e;
                    } else {
                        let pe_mod = self.sema.generic_types[pe_gid.0 as usize].mod_id;
                        if let Some(&em_gid) =
                            self.sema.modules[pe_mod].generic_types.get("ErrMode")
                            && let Ok(em_ty) = self.sema.instantiate_generic_type_mono(
                                em_gid,
                                vec![MonoArg::Type(ctx_err_ty)],
                                span,
                            )
                        {
                            cur_e = em_ty;
                        }
                    }
                }
                self.nom_parser_ie = Some((inp_ty, cur_e));
                let parse_next_ok = eff_expected
                    .and_then(|exp_ty| match self.sema.types.get(exp_ty) {
                        TypeKind::Enum(et) => et
                            .variants
                            .iter()
                            .find(|v| v.name == "Ok" && v.fields.len() == 1)
                            .map(|v| v.fields[0].ty),
                        _ => None,
                    })
                    .or(self.try_ok_hint)
                    .or(prev_try_ok_recv)
                    .or(incoming_try_ok);
                if let Some(ok_t) = parse_next_ok {
                    let res_ty_opt = eff_expected
                        .filter(|&et| {
                            matches!(
                                self.sema.types.get(et),
                                TypeKind::Enum(e)
                                    if e.variants.iter().any(|v| v.name == "Ok" && v.fields.len() == 1)
                                        && e.variants.iter().any(|v| v.name == "Err" && v.fields.len() == 1)
                            )
                        })
                        .or_else(|| {
                            let rgid = self.sema.core_result_gid()?;
                            self.sema
                                .instantiate_generic_type_mono(
                                    rgid,
                                    vec![MonoArg::Type(ok_t), MonoArg::Type(cur_e)],
                                    span,
                                )
                                .ok()
                        });
                    if recv_exp.is_none()
                        && let ExprKind::Path { segs, args: __pa } = &receiver.kind
                        && __pa.parent_ty_args().is_empty()
                        && __pa.ty_args().is_empty()
                        && self
                            .sema
                            .resolve_generic_fn_path(segs, self.mod_id)
                            .is_some()
                        && let Some(res_ty) = res_ty_opt
                    {
                        recv_exp = Some(self.sema.types.intern_fn_ptr(FnPtrType {
                            params: vec![a0_ty],
                            ret: res_ty,
                            is_c_abi: false,
                            is_variadic: false,
                        }));
                    }
                    self.try_ok_hint = Some(ok_t);
                    if matches!(receiver.kind, ExprKind::Tuple(_)) {
                        self.split_tuple_try_ok = true;
                    }
                    if let ExprKind::Call {
                        callee: rcallee,
                        args: rargs,
                    } = &receiver.kind
                        && let ExprKind::Path { segs: rsegs, .. } = &rcallee.kind
                        && rsegs.last().map(String::as_str) == Some("trace")
                        && rargs.len() == 2
                        && matches!(rargs[1].kind, ExprKind::Closure { .. })
                        && let Some(res_ty) = res_ty_opt
                    {
                        self.expected_closure_sig = Some((vec![a0_ty], Some(res_ty)));
                    }
                }
            }
            if method == "collect" {
                self.provisional_result_ok = None;
                if self.rpit_iter_item.is_none()
                    && let Some(exp_ty) = eff_expected
                {
                    let elem_hint = self.sema.vec_elem_ty(exp_ty).or_else(|| {
                        let (og, margs) = self.sema.mono_type_origin.get(&exp_ty)?;
                        let eff_og = self.unwrap_generic_type_alias(*og);
                        let gname = self.sema.generic_types[eff_og.0 as usize].name.as_str();
                        if matches!(gname, "VecDeque" | "HashSet" | "BTreeSet" | "LinkedList")
                            && let Some(MonoArg::Type(et)) = margs.first()
                        {
                            Some(*et)
                        } else {
                            None
                        }
                    });
                    if let Some(et) = elem_hint {
                        self.rpit_iter_item = Some(et);
                    }
                }
            } else if method == "void" && args.is_empty() && self.nom_parser_ie.is_some() {
                self.try_ok_hint = Some(TY_UNIT);
            } else if method == "parse2"
                && args.len() == 1
                && recv_exp.is_none()
                && let ExprKind::Path { args: __pa, .. } = &receiver.kind
                && __pa.parent_ty_args().iter().any(|ga| {
                    matches!(ga, GenericArg::Type(t) if super::super::ast_util::type_expr_has_infer(t))
                })
                && let Some(exp_ty) = eff_expected
                && let TypeKind::Enum(et) = self.sema.types.get(exp_ty)
                && let Some(ok_v) = et
                    .variants
                    .iter()
                    .find(|v| v.name == "Ok" && v.fields.len() == 1)
            {
                self.try_ok_hint = Some(ok_v.fields[0].ty);
            } else if matches!(method, "ok" | "log_err") && args.is_empty() && recv_exp.is_none() {
                let ok_hint = self.try_ok_hint.or(prev_try_ok_recv).or_else(|| {
                    eff_expected.and_then(|exp_ty| match self.sema.types.get(exp_ty) {
                        TypeKind::Enum(et) => et
                            .variants
                            .iter()
                            .find(|v| {
                                matches!(v.name.as_str(), "Ok" | "Some") && v.fields.len() == 1
                            })
                            .map(|v| v.fields[0].ty),
                        _ => None,
                    })
                });
                if let Some(ok_t) = ok_hint {
                    self.try_ok_hint = Some(ok_t);
                }
            } else if method == "transpose"
                && args.is_empty()
                && recv_exp.is_none()
                && let Some(ok_t) = prev_try_ok_recv
            {
                // `recv_expected_try_iter` already unwrapped one `Option` layer
                // from `try_ok_hint`; do not peel a second `Option` (e.g. `.transpose()?.flatten()`).
                self.provisional_result_ok = Some(ok_t);
                self.try_ok_hint = Some(ok_t);
            }
            // Propagate closure parameter hints from trait/inherent impls of a generic
            // tuple-struct wrapper receiver, e.g. `VisitPlacesWith(|src, _| { ... }).visit_rvalue(...)`.
            if self.expected_closure_sig.is_none()
                && recv_exp.is_none()
                && let ExprKind::Call {
                    callee: rcallee,
                    args: rargs,
                } = &receiver.kind
                && rargs.len() == 1
                && let ExprKind::Closure {
                    params: rcparams, ..
                } = &rargs[0].kind
                && rcparams
                    .iter()
                    .any(|cp| cp.ty.as_ref().is_none_or(super::super::type_expr_has_infer))
                && let ExprKind::Path {
                    segs: rsegs,
                    args: __pa,
                } = &rcallee.kind
                && __pa.parent_ty_args().is_empty()
                && __pa.ty_args().is_empty()
                && let Some(raw_sgid) = self.sema.resolve_generic_type_path(rsegs, self.mod_id)
            {
                let sgid = self.unwrap_generic_type_alias(raw_sgid);
                let is_1param_tuple_struct = {
                    let tpl = &self.sema.generic_types[sgid.0 as usize];
                    tpl.generics.len() == 1
                        && matches!(
                            &tpl.kind,
                            crate::rust::sema::generics::GenericTypeKind::Struct(sd)
                                if matches!(&sd.kind, StructKind::Tuple(fs) if fs.len() == 1)
                        )
                };
                if is_1param_tuple_struct {
                    self.sema.sync_trait_impl_index();
                    let mut found_csig: Option<(Vec<TypeId>, Option<TypeId>)> = None;
                    for ti_idx in 0..self.sema.trait_impls.len() {
                        let (tid, ti_mod, fb_opt) = {
                            let ti = &self.sema.trait_impls[ti_idx];
                            let Some(tid) = ti.trait_id else {
                                continue;
                            };
                            let TypeExprKind::Path {
                                segs: tsegs,
                                args: targs,
                            } = &ti.block.target.kind
                            else {
                                continue;
                            };
                            if targs.len() != 1 {
                                continue;
                            }
                            if self
                                .sema
                                .resolve_generic_type_path(tsegs, ti.mod_id)
                                .map(|g| self.unwrap_generic_type_alias(g))
                                != Some(sgid)
                            {
                                continue;
                            }
                            let tr = &self.sema.traits[tid.0 as usize];
                            let has_method = tr
                                .decl
                                .items
                                .iter()
                                .any(|it| matches!(it, TraitItem::Fn(f) if f.name == method))
                                || ti.block.items.iter().any(
                                    |it| matches!(&it.kind, ItemKind::Fn(f) if f.name == method),
                                );
                            if !has_method {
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
                            let fb_opt = ti.block.generics.iter().find_map(|gp| match gp {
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
                            });
                            (tid, ti.mod_id, fb_opt)
                        };
                        let _ = tid;
                        let Some(fb) = fb_opt else {
                            continue;
                        };
                        if fb.params.len() != rcparams.len() {
                            continue;
                        }
                        let saved_subst = core::mem::take(&mut self.sema.subst_stack);
                        let mut ps = Vec::with_capacity(fb.params.len());
                        let mut ok = true;
                        for pte in &fb.params {
                            if let Ok(pt) = self.sema.resolve_type(pte, ti_mod, None) {
                                ps.push(pt);
                            } else {
                                ok = false;
                                break;
                            }
                        }
                        let ret_opt = if ok {
                            match &fb.ret {
                                Some(rte) => self.sema.resolve_type(rte, ti_mod, None).ok(),
                                None => Some(TY_UNIT),
                            }
                        } else {
                            None
                        };
                        self.sema.subst_stack = saved_subst;
                        if ok {
                            found_csig = Some((ps, ret_opt));
                            break;
                        }
                    }
                    if let Some(csig) = found_csig {
                        self.expected_closure_sig = Some(csig);
                        let harg_res = self.check_expr(&rargs[0], None);
                        self.expected_closure_sig = prev_csig_recv;
                        let direct_res = harg_res.and_then(|harg| {
                            let inst_ty = self.sema.instantiate_generic_type_mono(
                                sgid,
                                vec![MonoArg::Type(harg.ty)],
                                receiver.span,
                            )?;
                            Ok(HirExpr {
                                kind: HirExprKind::StructInit {
                                    fields: vec![(0, harg)],
                                },
                                ty: inst_ty,
                                span: receiver.span,
                            })
                        });
                        self.provisional_result_ok = saved_prok_recv;
                        self.provisional_result_err = prev_prov_err_recv;
                        self.try_ok_hint = prev_try_ok_recv;
                        self.try_err_hint = prev_try_err_recv;
                        self.rpit_iter_item = prev_rpit_iter_item_recv;
                        self.arg_future_output = saved_rfo_recv;
                        self.nom_parser_ie = prev_nom_ie_recv;
                        self.split_tuple_try_ok = prev_split_tup_tok;
                        if let Some(prev_ep) = prev_ep_recv {
                            self.expected_partial_ty = prev_ep;
                        }
                        direct_res?
                    } else {
                        let res = self.check_expr(receiver, recv_exp);
                        self.provisional_result_ok = saved_prok_recv;
                        self.provisional_result_err = prev_prov_err_recv;
                        self.expected_closure_sig = prev_csig_recv;
                        self.try_ok_hint = prev_try_ok_recv;
                        self.try_err_hint = prev_try_err_recv;
                        self.rpit_iter_item = prev_rpit_iter_item_recv;
                        self.arg_future_output = saved_rfo_recv;
                        self.nom_parser_ie = prev_nom_ie_recv;
                        self.split_tuple_try_ok = prev_split_tup_tok;
                        if let Some(prev_ep) = prev_ep_recv {
                            self.expected_partial_ty = prev_ep;
                        }
                        res?
                    }
                } else {
                    let res = self.check_expr(receiver, recv_exp);
                    self.provisional_result_ok = saved_prok_recv;
                    self.provisional_result_err = prev_prov_err_recv;
                    self.expected_closure_sig = prev_csig_recv;
                    self.try_ok_hint = prev_try_ok_recv;
                    self.try_err_hint = prev_try_err_recv;
                    self.rpit_iter_item = prev_rpit_iter_item_recv;
                    self.arg_future_output = saved_rfo_recv;
                    self.nom_parser_ie = prev_nom_ie_recv;
                    self.split_tuple_try_ok = prev_split_tup_tok;
                    if let Some(prev_ep) = prev_ep_recv {
                        self.expected_partial_ty = prev_ep;
                    }
                    res?
                }
            } else {
                let res = self.check_expr(receiver, recv_exp);
                self.provisional_result_ok = saved_prok_recv;
                self.provisional_result_err = prev_prov_err_recv;
                self.expected_closure_sig = prev_csig_recv;
                self.try_ok_hint = prev_try_ok_recv;
                self.try_err_hint = prev_try_err_recv;
                self.rpit_iter_item = prev_rpit_iter_item_recv;
                self.arg_future_output = saved_rfo_recv;
                self.nom_parser_ie = prev_nom_ie_recv;
                self.split_tuple_try_ok = prev_split_tup_tok;
                if let Some(prev_ep) = prev_ep_recv {
                    self.expected_partial_ty = prev_ep;
                }
                res?
            }
        };
        Ok(hrecv)
    }
}
