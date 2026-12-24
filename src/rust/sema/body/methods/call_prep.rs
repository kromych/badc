//! Method-call entry point, pre-receiver special cases, and post-receiver setup.

use super::*;

impl<'a> BodyChecker<'a> {
    pub(in super::super) fn check_method_call(
        &mut self,
        receiver: &Expr,
        method: &str,
        ty_args: &[GenericArg],
        args: &[Expr],
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        // Track if a deferred container (`Vec::new()` / `FuturesUnordered::new()`) is used
        // before its first `.push(...)` call (e.g. `futs.next()` before `futs.push(async move {})`),
        // so the enclosing block re-checks statements once the real element type is discovered.
        if method != "push" {
            let mut r_base = receiver;
            while let ExprKind::Unary {
                op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                expr,
            } = &r_base.kind
            {
                r_base = expr;
            }
            if let ExprKind::Path { segs, args: __pa } = &r_base.kind
                && segs.len() == 1
                && __pa.parent_ty_args().is_empty()
                && __pa.ty_args().is_empty()
                && let Some((lid, _)) = self.lookup_local(&segs[0])
                && let Some(d) = self.deferred_empty_vecs.get_mut(&lid)
                && d.resolved_ty.is_none()
            {
                d.used_before_push = true;
            }
        }
        // Resolve deferred `let mut opt = None;` on `.unwrap_or_else(...)` / `.unwrap_or(...)`
        // when the call has a concrete expected return type (e.g. `moka` `maybe_new_bucket_array`).
        if matches!(
            method,
            "unwrap_or_else" | "unwrap_or" | "unwrap_or_default" | "unwrap" | "expect"
        ) && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && !self.sema.types.is_unsized(exp_ty)
            && exp_ty != TY_NEVER
            && exp_ty != TY_UNIT
            && let ExprKind::Path { segs, args: __pa } = &receiver.kind
            && segs.len() == 1
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
            && let Some((lid, _)) = self.lookup_local(&segs[0])
            && let Some(ogid) = self.sema.core_option_gid()
            && self
                .deferred_empty_vecs
                .get(&lid)
                .is_some_and(|d| d.resolved_ty.is_none() && d.container_gid == ogid)
            && let Ok(real_opt_ty) =
                self.sema
                    .instantiate_generic_type_mono(ogid, vec![MonoArg::Type(exp_ty)], span)
        {
            let init_ast = self.deferred_empty_vecs[&lid].init_expr.clone();
            if let Ok(real_init) = self.check_expr(&init_ast, Some(real_opt_ty)) {
                self.locals[lid.0 as usize].ty = real_opt_ty;
                if let Some(d) = self.deferred_empty_vecs.get_mut(&lid) {
                    d.resolved_ty = Some(real_opt_ty);
                    d.resolved_init = Some(real_init);
                }
            }
        }
        // Resolve deferred `let mut v = Vec::new();` / `FuturesUnordered::new()` on its first
        // `v.push(val)` call, enabling anonymous `async move` / closure element types.
        if matches!(method, "push" | "push_back" | "push_front")
            && ty_args.is_empty()
            && args.len() == 1
            && let ExprKind::Path { segs, args: __pa } = &receiver.kind
            && segs.len() == 1
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
            && let Some((lid, _)) = self.lookup_local(&segs[0])
            && let Some((cgid, dev_prok, dev_arr_len)) = self
                .deferred_empty_vecs
                .get(&lid)
                .filter(|d| d.resolved_ty.is_none())
                .map(|d| (d.container_gid, d.provisional_result_ok, d.array_len))
        {
            let saved_prok = self.provisional_result_ok;
            if dev_prok.is_some() {
                self.provisional_result_ok = dev_prok;
            }
            let hval_res = self.check_expr(&args[0], None);
            self.provisional_result_ok = saved_prok;
            let hval = hval_res?;
            let elem_ty = hval.ty;
            if !self.sema.types.is_unsized(elem_ty) && elem_ty != TY_NEVER {
                let container_arg = if let Some(alen) = dev_arr_len {
                    self.sema.types.intern_array(elem_ty, alen)
                } else {
                    elem_ty
                };
                let real_vec_ty = self.sema.instantiate_generic_type_mono(
                    cgid,
                    vec![MonoArg::Type(container_arg)],
                    span,
                )?;
                let init_ast = self.deferred_empty_vecs[&lid].init_expr.clone();
                let real_init = self.check_expr(&init_ast, Some(real_vec_ty))?;
                self.locals[lid.0 as usize].ty = real_vec_ty;
                if let Some(d) = self.deferred_empty_vecs.get_mut(&lid) {
                    d.resolved_ty = Some(real_vec_ty);
                    d.resolved_init = Some(real_init);
                }
                if let Some((impl_idx, impl_subst, fdecl, fattrs, imp_mod, imp_file)) =
                    self.sema.find_generic_impl_method(real_vec_ty, method)
                {
                    let margs = self
                        .sema
                        .mono_type_origin
                        .get(&real_vec_ty)
                        .map(|(_, a)| a.clone())
                        .unwrap_or_else(|| vec![MonoArg::Type(elem_ty)]);
                    let fid = self.sema.instantiate_mono_fn(
                        MonoFnKey::ImplMethod {
                            impl_idx,
                            method_name: String::from(method),
                        },
                        margs,
                        imp_mod,
                        imp_file,
                        Some(real_vec_ty),
                        &fdecl,
                        &fattrs,
                        impl_subst,
                        span,
                    )?;
                    let want_mut = matches!(
                        fdecl.params.first(),
                        Some(FnParam::SelfParam { is_mut: true, .. })
                    );
                    let hrecv_ref = HirExpr {
                        kind: HirExprKind::Unary {
                            op: if want_mut {
                                UnaryOp::AddrOfMut
                            } else {
                                UnaryOp::AddrOf
                            },
                            expr: Box::new(HirExpr {
                                kind: HirExprKind::Local(lid),
                                ty: real_vec_ty,
                                span: receiver.span,
                            }),
                        },
                        ty: self.sema.types.intern_ref(want_mut, real_vec_ty),
                        span: receiver.span,
                    };
                    return Ok(HirExpr {
                        kind: HirExprKind::CallDirect {
                            callee: fid,
                            args: vec![hrecv_ref, hval],
                        },
                        ty: TY_UNIT,
                        span,
                    });
                }
            }
        }
        // Resolve deferred `let mut v = Vec::new();` on `v.extend(iter)` when `iter`'s
        // `IntoIterator::Item` (or `Iterator::Item`) is concrete (e.g. `Option<Pin<Box<dyn Future>>>`).
        if method == "extend"
            && ty_args.is_empty()
            && args.len() == 1
            && let ExprKind::Path { segs, args: __pa } = &receiver.kind
            && segs.len() == 1
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
            && let Some((lid, _)) = self.lookup_local(&segs[0])
            && let Some((cgid, dev_arr_len)) = self
                .deferred_empty_vecs
                .get(&lid)
                .filter(|d| d.resolved_ty.is_none())
                .map(|d| (d.container_gid, d.array_len))
        {
            let iter_ty_opt = self
                .quick_infer_expr_ty(&args[0])
                .or_else(|| self.check_expr(&args[0], None).ok().map(|h| h.ty));
            if let Some(iter_ty) = iter_ty_opt {
                let elem_ty_opt = self
                    .sema
                    .core_trait_id("iter", "IntoIterator")
                    .and_then(|tid| self.sema.resolve_assoc_type(iter_ty, Some(tid), "Item"))
                    .or_else(|| {
                        self.sema.core_trait_id("iter", "Iterator").and_then(|tid| {
                            self.sema.resolve_assoc_type(iter_ty, Some(tid), "Item")
                        })
                    });
                if let Some(elem_ty) = elem_ty_opt
                    && !self.sema.types.is_unsized(elem_ty)
                    && elem_ty != TY_NEVER
                {
                    let container_arg = if let Some(alen) = dev_arr_len {
                        self.sema.types.intern_array(elem_ty, alen)
                    } else {
                        elem_ty
                    };
                    if let Ok(real_vec_ty) = self.sema.instantiate_generic_type_mono(
                        cgid,
                        vec![MonoArg::Type(container_arg)],
                        span,
                    ) {
                        let init_ast = self.deferred_empty_vecs[&lid].init_expr.clone();
                        if let Ok(real_init) = self.check_expr(&init_ast, Some(real_vec_ty)) {
                            self.locals[lid.0 as usize].ty = real_vec_ty;
                            if let Some(d) = self.deferred_empty_vecs.get_mut(&lid) {
                                d.resolved_ty = Some(real_vec_ty);
                                d.resolved_init = Some(real_init);
                            }
                        }
                    }
                }
            }
        }

        // 0. Built-in `(lo..hi).contains(&x)` / `(lo..=hi).contains(&x)` on primitive ranges.
        if method == "contains"
            && ty_args.is_empty()
            && args.len() == 1
            && let ExprKind::Range {
                start,
                end,
                inclusive,
            } = &receiver.kind
            && {
                let item_is_prim = self.quick_infer_expr_ty(&args[0]).is_none_or(|aty| {
                    let inner = self.sema.types.deref_inner(aty).unwrap_or(aty);
                    self.sema.types.is_numeric(inner) || inner == TY_CHAR || inner == TY_BOOL
                });
                let endpt_is_prim = start.as_deref().is_none_or(|e| {
                    is_untyped_int_expr(e)
                        || super::super::ast_util::is_untyped_float_expr(e)
                        || self.quick_infer_expr_ty(e).is_some_and(|t| {
                            self.sema.types.is_numeric(t) || t == TY_CHAR || t == TY_BOOL
                        })
                }) && end.as_deref().is_none_or(|e| {
                    is_untyped_int_expr(e)
                        || super::super::ast_util::is_untyped_float_expr(e)
                        || self.quick_infer_expr_ty(e).is_some_and(|t| {
                            self.sema.types.is_numeric(t) || t == TY_CHAR || t == TY_BOOL
                        })
                });
                item_is_prim && endpt_is_prim
            }
        {
            return self.check_range_contains(
                start.as_deref(),
                end.as_deref(),
                *inclusive,
                &args[0],
                span,
            );
        }

        // 0b. Calling a `&mut` method on `base[a..b]` (e.g. `v[i..].rotate_left(1)` or `self[i..].as_mut_ptr()`).
        if matches!(
            method,
            "iter_mut"
                | "as_mut_ptr"
                | "as_mut_bytes"
                | "reverse"
                | "swap"
                | "copy_from_slice"
                | "clone_from_slice"
                | "as_chunks_mut"
                | "as_rchunks_mut"
                | "as_flattened_mut"
                | "copy_within"
                | "fill"
                | "fill_with"
                | "sort"
                | "sort_by"
                | "sort_by_key"
                | "sort_by_cached_key"
                | "sort_unstable"
                | "sort_unstable_by"
                | "sort_unstable_by_key"
                | "select_nth_unstable"
                | "select_nth_unstable_by"
                | "select_nth_unstable_by_key"
                | "rotate_left"
                | "rotate_right"
                | "get_mut"
                | "get_unchecked_mut"
                | "first_mut"
                | "last_mut"
                | "split_first_mut"
                | "split_last_mut"
                | "split_at_mut"
                | "split_at_mut_checked"
                | "split_at_mut_unchecked"
                | "get_disjoint_mut"
                | "chunk_by_mut"
                | "split_mut"
                | "chunks_mut"
                | "chunks_exact_mut"
                | "rchunks_mut"
                | "rchunks_exact_mut"
                | "write_byte"
                | "write_copy_of_slice"
                | "write_clone_of_slice"
                | "assume_init_drop"
                | "make_ascii_lowercase"
                | "make_ascii_uppercase"
        ) && let ExprKind::Index { base, index } = &receiver.kind
        {
            let hrecv = if let ExprKind::Range {
                start,
                end,
                inclusive,
            } = &index.kind
            {
                self.check_slice_expr(
                    base,
                    start.as_deref(),
                    end.as_deref(),
                    *inclusive,
                    true,
                    None,
                    receiver.span,
                )?
            } else {
                self.check_mut_place_expr(receiver)?
            };
            return self.check_method_call_on_hir(
                hrecv,
                receiver.span,
                method,
                ty_args,
                args,
                expected,
                span,
                0,
            );
        }

        // Tuple `.race()` (e.g. `(self.recv.next(), poll_fn(|cx| { ...; Poll::Pending })).race()`):
        // check concrete futures first to learn their shared `Future::Output`, then pass
        // `dyn Future<Output = T>` into `poll_fn` / `pending` / unbound-generic sibling elements.
        if method == "race"
            && args.is_empty()
            && ty_args.is_empty()
            && let ExprKind::Tuple(es) = &receiver.kind
            && es.len() >= 2
        {
            let is_deferred_map = |this: &mut Self, e: &Expr| {
                let ExprKind::MethodCall(__mc) = &e.kind else {
                    return false;
                };
                let MethodCallExpr {
                    method: m,
                    args: ma,
                    ..
                } = __mc.as_ref();
                if m != "map" || ma.len() != 1 {
                    return false;
                }
                match &ma[0].kind {
                    ExprKind::Closure { body, .. } => {
                        expr_needs_inference_hint(body)
                            || is_bare_none_path(body)
                            || this.expr_has_unbound_generic_ret(body)
                    }
                    ExprKind::Path { segs, args: __pa }
                        if __pa.parent_ty_args().is_empty()
                            && __pa.ty_args().is_empty()
                            && let Some((gid, v_idx)) = this
                                .sema
                                .resolve_generic_enum_variant_path(segs, this.mod_id) =>
                    {
                        let tpl = &this.sema.generic_types[gid.0 as usize];
                        let GenericTypeKind::Enum(ed) = &tpl.kind else {
                            return false;
                        };
                        let field_tes: Vec<&TypeExpr> = match &ed.variants[v_idx].kind {
                            StructKind::Unit => Vec::new(),
                            StructKind::Tuple(tfs) => tfs.iter().map(|f| &f.ty).collect(),
                            StructKind::Named(nfs) => nfs.iter().map(|f| &f.ty).collect(),
                        };
                        fn te_mentions_param(te: &TypeExpr, param: &str) -> bool {
                            match &te.kind {
                                TypeExprKind::Path { segs, args } => {
                                    (segs.len() == 1 && args.is_empty() && segs[0] == param)
                                        || args.iter().any(|ga| match ga {
                                            GenericArg::Type(t) => te_mentions_param(t, param),
                                            _ => false,
                                        })
                                }
                                TypeExprKind::Ref { inner, .. }
                                | TypeExprKind::Ptr { inner, .. }
                                | TypeExprKind::Slice(inner)
                                | TypeExprKind::Array(inner, _) => te_mentions_param(inner, param),
                                TypeExprKind::Tuple(es) => {
                                    es.iter().any(|t| te_mentions_param(t, param))
                                }
                                TypeExprKind::Qualified(__qt) => {
                                    let QualifiedTypeExpr { self_ty, .. } = __qt.as_ref();
                                    te_mentions_param(self_ty, param)
                                }
                                _ => false,
                            }
                        }
                        tpl.generics.iter().any(|gp| {
                            matches!(
                                gp,
                                GenericParam::Type(__tp)
                                    if matches!(__tp.as_ref(), TypeGenericParam { name, default: None, .. } if !field_tes.iter().any(|fte| te_mentions_param(fte, name))))
                        })
                    }
                    _ => false,
                }
            };
            let is_deferred = |this: &mut Self, e: &Expr| {
                let is_map_call = matches!(
                    &e.kind,
                    ExprKind::MethodCall(__mc) if { let MethodCallExpr { method: m, args: ma, .. } = __mc.as_ref(); m == "map" && ma.len() == 1 });
                is_deferred_map(this, e)
                    || (!is_map_call && this.expr_has_unbound_generic_ret(e))
                    || matches!(
                        &e.kind,
                        ExprKind::Call { callee, .. }
                            if matches!(
                                &callee.kind,
                                ExprKind::Path { segs, .. }
                                    if matches!(segs.last().map(String::as_str), Some("poll_fn" | "pending"))
                            )
                    )
            };
            let deferred_flags: Vec<bool> = es.iter().map(|e| is_deferred(self, e)).collect();
            if deferred_flags.iter().any(|&d| d) && deferred_flags.iter().any(|&d| !d) {
                let mut h_elems: Vec<Option<HirExpr>> = vec![None; es.len()];
                let mut elem_tys: Vec<TypeId> = vec![TY_UNIT; es.len()];
                let mut shared_out: Option<TypeId> = None;
                let fut_tid = self.sema.core_future_trait_id();
                for (i, e) in es.iter().enumerate() {
                    if !deferred_flags[i] {
                        let he = self.check_expr(e, None)?;
                        if shared_out.is_none()
                            && let Some(ft) = fut_tid
                        {
                            shared_out = self
                                .sema
                                .resolve_assoc_type(he.ty, Some(ft), "Output")
                                .or_else(|| {
                                    let (mgid, margs) = self.sema.mono_type_origin.get(&he.ty)?;
                                    if self.sema.generic_types[mgid.0 as usize].name == "Map"
                                        && let Some(&MonoArg::Type(fn_ty)) = margs.get(1)
                                    {
                                        if let Some(ci) = self.sema.closures.get(&fn_ty) {
                                            return Some(ci.ret);
                                        }
                                        if let TypeKind::FnPtr(fp) = self.sema.types.get(fn_ty) {
                                            return Some(fp.ret);
                                        }
                                    }
                                    None
                                });
                        }
                        elem_tys[i] = he.ty;
                        h_elems[i] = Some(he);
                    }
                }
                let fut_hint = shared_out.and_then(|out_ty| {
                    let ft = fut_tid?;
                    Some(self.sema.types.intern_dyn_trait(DynTraitType {
                        trait_id: ft.0 as usize,
                        name: String::from("Future"),
                        type_args: Vec::new(),
                        assoc_bindings: vec![(String::from("Output"), out_ty)],
                        fn_sig: None,
                    }))
                });
                for (i, e) in es.iter().enumerate() {
                    if deferred_flags[i] {
                        let he = if is_deferred_map(self, e)
                            && let Some(out_ty) = shared_out
                            && let ExprKind::MethodCall(__mc) = &e.kind
                            && let MethodCallExpr {
                                receiver: mr,
                                method: mm,
                                ty_args: mta,
                                args: margs,
                                ..
                            } = __mc.as_ref()
                        {
                            let hmr = self.check_expr(mr, None)?;
                            let prev_csig = self.expected_closure_sig.take();
                            self.expected_closure_sig = Some((Vec::new(), Some(out_ty)));
                            let res = self.check_method_call_on_hir(
                                hmr, mr.span, mm, mta, margs, None, e.span, 0,
                            );
                            self.expected_closure_sig = prev_csig;
                            res?
                        } else {
                            self.check_expr(e, fut_hint)?
                        };
                        elem_tys[i] = he.ty;
                        h_elems[i] = Some(he);
                    }
                }
                let tup_ty = self.sema.types.intern_tuple(elem_tys);
                let hrecv = HirExpr {
                    kind: HirExprKind::TupleInit(h_elems.into_iter().map(Option::unwrap).collect()),
                    ty: tup_ty,
                    span: receiver.span,
                };
                return self.check_method_call_on_hir(
                    hrecv,
                    receiver.span,
                    method,
                    ty_args,
                    args,
                    expected,
                    span,
                    0,
                );
            } else if es.len() == 2
                && deferred_flags.iter().all(|&d| d)
                && let Some(ft) = self.sema.core_future_trait_id()
                && let (ExprKind::MethodCall(__mc), ExprKind::MethodCall(__mc1)) =
                    (&es[0].kind, &es[1].kind)
                && let MethodCallExpr {
                    receiver: r1,
                    method: m1,
                    ty_args: ta1,
                    args: a1,
                    ..
                } = __mc1.as_ref()
                && let MethodCallExpr {
                    receiver: r0,
                    method: m0,
                    ty_args: ta0,
                    args: a0,
                    ..
                } = __mc.as_ref()
                && m0 == "map"
                && m1 == "map"
                && a0.len() == 1
                && a1.len() == 1
                && let (
                    ExprKind::Path {
                        segs: s0,
                        args: __pa,
                    },
                    ExprKind::Path {
                        segs: s1,
                        args: __pa1,
                    },
                ) = (&a0[0].kind, &a1[0].kind)
                && __pa.parent_ty_args().is_empty()
                && __pa.ty_args().is_empty()
                && __pa1.parent_ty_args().is_empty()
                && __pa1.ty_args().is_empty()
                && let (Some((g0, vi0)), Some((g1, vi1))) = (
                    self.sema.resolve_generic_enum_variant_path(s0, self.mod_id),
                    self.sema.resolve_generic_enum_variant_path(s1, self.mod_id),
                )
                && g0 == g1
                && vi0 != vi1
                && vi0 < 2
                && vi1 < 2
                && self.sema.generic_types[g0.0 as usize].generics.len() == 2
            {
                let hr0 = self.check_expr(r0, None)?;
                let hr1 = self.check_expr(r1, None)?;
                if let (Some(o0), Some(o1)) = (
                    self.sema.resolve_assoc_type(hr0.ty, Some(ft), "Output"),
                    self.sema.resolve_assoc_type(hr1.ty, Some(ft), "Output"),
                ) && let Ok(shared) = self.sema.instantiate_generic_type_mono(
                    g0,
                    if vi0 == 0 {
                        vec![MonoArg::Type(o0), MonoArg::Type(o1)]
                    } else {
                        vec![MonoArg::Type(o1), MonoArg::Type(o0)]
                    },
                    receiver.span,
                ) {
                    let prev_csig = self.expected_closure_sig.take();
                    self.expected_closure_sig = Some((Vec::new(), Some(shared)));
                    let hm0 = self
                        .check_method_call_on_hir(hr0, r0.span, m0, ta0, a0, None, es[0].span, 0);
                    let hm1 = hm0.and_then(|he0| {
                        self.expected_closure_sig = Some((Vec::new(), Some(shared)));
                        self.check_method_call_on_hir(
                            hr1, r1.span, m1, ta1, a1, None, es[1].span, 0,
                        )
                        .map(|he1| (he0, he1))
                    });
                    self.expected_closure_sig = prev_csig;
                    let (he0, he1) = hm1?;
                    let tup_ty = self.sema.types.intern_tuple(vec![he0.ty, he1.ty]);
                    let hrecv = HirExpr {
                        kind: HirExprKind::TupleInit(vec![he0, he1]),
                        ty: tup_ty,
                        span: receiver.span,
                    };
                    return self.check_method_call_on_hir(
                        hrecv,
                        receiver.span,
                        method,
                        ty_args,
                        args,
                        expected,
                        span,
                        0,
                    );
                }
            }
        }

        // Tuple `.merge()` (e.g. `((&mut s1).map(Some), (&mut s2).map(|_| None)).merge()`):
        // check concrete stream elements first to learn their shared `Stream::Item`, then pass
        // that item type as closure return hint into sibling `.map(|_| None)` elements.
        if method == "merge"
            && args.is_empty()
            && ty_args.is_empty()
            && let ExprKind::Tuple(es) = &receiver.kind
            && es.len() >= 2
        {
            let is_deferred_stream_map = |e: &Expr| {
                matches!(
                    &e.kind,
                    ExprKind::MethodCall(__mc)
                        if { let MethodCallExpr { method: m, args: ma, .. } = __mc.as_ref(); m == "map"
                            && ma.len() == 1
                            && match &ma[0].kind {
                                ExprKind::Closure { body, .. } => {
                                    expr_needs_inference_hint(body) || is_bare_none_path(body)
                                }
                                ExprKind::Path { segs, args: __pa } if __pa.parent_ty_args().is_empty()
                                    && __pa.ty_args().is_empty()
                                    && segs.len() >= 2 =>
                                {
                                    if let Some((egid, v_idx)) = self
                                        .sema
                                        .resolve_generic_enum_variant_path(segs, self.mod_id)
                                        && let crate::rust::sema::generics::GenericTypeKind::Enum(ed) =
                                            &self.sema.generic_types[egid.0 as usize].kind
                                        && let Some(var) = ed.variants.get(v_idx)
                                    {
                                        let field_mentions = |gp_name: &str| match &var.kind {
                                            StructKind::Unit => false,
                                            StructKind::Tuple(tfs) => tfs.iter().any(|tf| {
                                                super::super::ast_util::type_expr_mentions_ident(
                                                    &tf.ty, gp_name,
                                                )
                                            }),
                                            StructKind::Named(nfs) => nfs.iter().any(|nf| {
                                                super::super::ast_util::type_expr_mentions_ident(
                                                    &nf.ty, gp_name,
                                                )
                                            }),
                                        };
                                        self.sema.generic_types[egid.0 as usize]
                                            .generics
                                            .iter()
                                            .any(|gp| match gp {
                                                GenericParam::Const(__cp) => { let ConstGenericParam { name, .. } = __cp.as_ref(); !field_mentions(name) }
                                                GenericParam::Type(__tp) => { let TypeGenericParam { name, .. } = __tp.as_ref(); !field_mentions(name) }
                                            })
                                    } else {
                                        false
                                    }
                                }
                                _ => false,
                            } })
            };
            let deferred_flags: Vec<bool> = es.iter().map(is_deferred_stream_map).collect();
            if deferred_flags.iter().any(|&d| d) && deferred_flags.iter().any(|&d| !d) {
                let mut h_elems: Vec<Option<HirExpr>> = vec![None; es.len()];
                let mut elem_tys: Vec<TypeId> = vec![TY_UNIT; es.len()];
                let mut shared_item: Option<TypeId> = None;
                for (i, e) in es.iter().enumerate() {
                    if !deferred_flags[i] {
                        let he = self.check_expr(e, None)?;
                        if shared_item.is_none() {
                            shared_item = self.sema.resolve_assoc_type(he.ty, None, "Item");
                        }
                        elem_tys[i] = he.ty;
                        h_elems[i] = Some(he);
                    }
                }
                for (i, e) in es.iter().enumerate() {
                    if deferred_flags[i] {
                        let he = if let Some(item_ty) = shared_item
                            && let ExprKind::MethodCall(__mc) = &e.kind
                            && let MethodCallExpr {
                                receiver: mr,
                                method: mm,
                                ty_args: mta,
                                args: margs,
                                ..
                            } = __mc.as_ref()
                        {
                            let hmr = self.check_expr(mr, None)?;
                            let prev_csig = self.expected_closure_sig.take();
                            self.expected_closure_sig = Some((Vec::new(), Some(item_ty)));
                            let res = self.check_method_call_on_hir(
                                hmr, mr.span, mm, mta, margs, None, e.span, 0,
                            );
                            self.expected_closure_sig = prev_csig;
                            res?
                        } else {
                            self.check_expr(e, None)?
                        };
                        elem_tys[i] = he.ty;
                        h_elems[i] = Some(he);
                    }
                }
                let tup_ty = self.sema.types.intern_tuple(elem_tys);
                let hrecv = HirExpr {
                    kind: HirExprKind::TupleInit(h_elems.into_iter().map(Option::unwrap).collect()),
                    ty: tup_ty,
                    span: receiver.span,
                };
                return self.check_method_call_on_hir(
                    hrecv,
                    receiver.span,
                    method,
                    ty_args,
                    args,
                    expected,
                    span,
                    0,
                );
            } else if es.len() == 2
                && deferred_flags.iter().all(|&d| d)
                && let (ExprKind::MethodCall(__mc), ExprKind::MethodCall(__mc3)) =
                    (&es[0].kind, &es[1].kind)
                && let MethodCallExpr {
                    receiver: r1,
                    method: m1,
                    ty_args: ta1,
                    args: a1,
                    ..
                } = __mc3.as_ref()
                && let MethodCallExpr {
                    receiver: r0,
                    method: m0,
                    ty_args: ta0,
                    args: a0,
                    ..
                } = __mc.as_ref()
                && m0 == "map"
                && m1 == "map"
                && a0.len() == 1
                && a1.len() == 1
                && let (
                    ExprKind::Path {
                        segs: s0,
                        args: __pa,
                    },
                    ExprKind::Path {
                        segs: s1,
                        args: __pa2,
                    },
                ) = (&a0[0].kind, &a1[0].kind)
                && __pa.parent_ty_args().is_empty()
                && __pa.ty_args().is_empty()
                && __pa2.parent_ty_args().is_empty()
                && __pa2.ty_args().is_empty()
                && let (Some((g0, vi0)), Some((g1, vi1))) = (
                    self.sema.resolve_generic_enum_variant_path(s0, self.mod_id),
                    self.sema.resolve_generic_enum_variant_path(s1, self.mod_id),
                )
                && g0 == g1
                && vi0 != vi1
            {
                let hr0 = self.check_expr(r0, None)?;
                let hr1 = self.check_expr(r1, None)?;
                let tpl = self.sema.generic_types[g0.0 as usize].clone();
                if let GenericTypeKind::Enum(ed) = &tpl.kind
                    && let (Some(i0), Some(i1)) = (
                        self.sema.resolve_assoc_type(hr0.ty, None, "Item"),
                        self.sema.resolve_assoc_type(hr1.ty, None, "Item"),
                    )
                {
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    for (vi, it) in [(vi0, i0), (vi1, i1)] {
                        if let StructKind::Tuple(tfs) = &ed.variants[vi].kind
                            && tfs.len() == 1
                        {
                            self.sema.unify_type_expr(
                                &tfs[0].ty,
                                it,
                                &tpl.generics,
                                &mut inf_t,
                                &mut inf_c,
                                tpl.mod_id,
                                None,
                            );
                        }
                    }
                    let peels_to_deferred_vec = |e: &Expr| -> bool {
                        let mut cur = e;
                        while let ExprKind::Unary {
                            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                            expr: inner,
                        } = &cur.kind
                        {
                            cur = inner;
                        }
                        if let ExprKind::Path { segs, args: __pa } = &cur.kind
                            && segs.len() == 1
                            && __pa.parent_ty_args().is_empty()
                            && __pa.ty_args().is_empty()
                            && let Some((lid, _)) = self.lookup_local(&segs[0])
                        {
                            self.deferred_empty_vecs.contains_key(&lid)
                        } else {
                            false
                        }
                    };
                    if peels_to_deferred_vec(r0) || peels_to_deferred_vec(r1) {
                        for gp in &tpl.generics {
                            if let GenericParam::Type(__tp) = gp
                                && let TypeGenericParam { name, .. } = __tp.as_ref()
                            {
                                inf_t.entry(name.clone()).or_insert(TY_UNIT);
                            }
                        }
                    }
                    if let Ok((_, margs)) = self.finalize_generic_bindings(
                        &tpl.name,
                        &tpl.generics,
                        &inf_t,
                        &inf_c,
                        tpl.mod_id,
                        receiver.span,
                    ) && let Ok(shared) =
                        self.sema
                            .instantiate_generic_type_mono(g0, margs, receiver.span)
                    {
                        let prev_csig = self.expected_closure_sig.take();
                        self.expected_closure_sig = Some((Vec::new(), Some(shared)));
                        let hm0 = self.check_method_call_on_hir(
                            hr0, r0.span, m0, ta0, a0, None, es[0].span, 0,
                        );
                        let hm1 = hm0.and_then(|he0| {
                            self.expected_closure_sig = Some((Vec::new(), Some(shared)));
                            self.check_method_call_on_hir(
                                hr1, r1.span, m1, ta1, a1, None, es[1].span, 0,
                            )
                            .map(|he1| (he0, he1))
                        });
                        self.expected_closure_sig = prev_csig;
                        let (he0, he1) = hm1?;
                        let tup_ty = self.sema.types.intern_tuple(vec![he0.ty, he1.ty]);
                        let hrecv = HirExpr {
                            kind: HirExprKind::TupleInit(vec![he0, he1]),
                            ty: tup_ty,
                            span: receiver.span,
                        };
                        return self.check_method_call_on_hir(
                            hrecv,
                            receiver.span,
                            method,
                            ty_args,
                            args,
                            expected,
                            span,
                            0,
                        );
                    }
                }
            }
        }

        // Builder chain `base.probe(|res| ...).enter(|ecx| ...)` where `probe<F, T>` has
        // `F: FnOnce(&Result<T, NoSolution>) -> ProbeKind<I>` and `T` is determined by
        // `.enter`'s expected return type, explicit closure return type, or closure body.
        if matches!(
            method,
            "enter"
                | "enter_single_candidate"
                | "enter_without_propagated_nested_goals"
                | "enter_inner"
        ) && !args.is_empty()
            && let ExprKind::MethodCall(__mc) = &receiver.kind
            && let MethodCallExpr {
                receiver: p_base,
                method: p_method,
                ty_args: p_ty_args,
                args: p_args,
                ..
            } = __mc.as_ref()
            && p_method == "probe"
            && p_ty_args.is_empty()
            && p_args.len() == 1
            && let ExprKind::Closure {
                params: pc_params, ..
            } = &p_args[0].kind
            && pc_params.len() == 1
            && pc_params[0].ty.is_none()
        {
            let h_base = self.check_expr(p_base, None)?;
            let base_self_ty = self.sema.types.deref_inner(h_base.ty).unwrap_or(h_base.ty);
            let probe_info = self
                .sema
                .find_generic_impl_method(base_self_ty, "probe")
                .and_then(|(_, imp_subst, fdecl, _, imp_mod, _)| {
                    if fdecl.generics.len() != 2 {
                        return None;
                    }
                    let mut fb_opt = None;
                    let mut t_name_opt = None;
                    for gp in &fdecl.generics {
                        if let GenericParam::Type(__tp) = gp
                            && let TypeGenericParam { name, fn_bound, .. } = __tp.as_ref()
                        {
                            if let Some(fb) = fn_bound {
                                fb_opt = Some(fb.clone());
                            } else {
                                t_name_opt = Some(name.clone());
                            }
                        }
                    }
                    let fb = fb_opt?;
                    let t_name = t_name_opt?;
                    if fb.params.len() != 1
                        || !super::super::ast_util::type_expr_mentions_ident(&fb.params[0], &t_name)
                    {
                        return None;
                    }
                    Some((imp_subst, imp_mod, fb, t_name))
                });
            if let Some((imp_subst, imp_mod, fb, t_name)) = probe_info {
                let extract_res_ok = |sema: &Sema, ty: TypeId| -> Option<TypeId> {
                    if let TypeKind::Enum(et) = sema.types.get(ty)
                        && (et.name == "Result" || et.name.starts_with("Result<"))
                    {
                        et.variants
                            .iter()
                            .find(|v| v.name == "Ok" && v.fields.len() == 1)
                            .map(|v| v.fields[0].ty)
                    } else {
                        None
                    }
                };
                let ecx_param_ty = if matches!(
                    self.sema.types.get(h_base.ty),
                    TypeKind::Ref { mutable: true, .. }
                ) {
                    h_base.ty
                } else {
                    self.sema.types.intern_ref(true, base_self_ty)
                };
                let mut ok_ty = expected.and_then(|exp| {
                    let res_ty = if method == "enter_single_candidate" {
                        if let TypeKind::Tuple(tt) = self.sema.types.get(exp) {
                            *tt.elems.first()?
                        } else {
                            return None;
                        }
                    } else {
                        exp
                    };
                    extract_res_ok(self.sema, res_ty)
                });
                if ok_ty.is_none()
                    && let ExprKind::Closure {
                        params: ec_params,
                        ret: ec_ret,
                        body: ec_body,
                        ..
                    } = &args[0].kind
                {
                    if let Some(rte) = ec_ret.as_deref()
                        && !super::super::type_expr_has_infer(rte)
                        && let Ok(rty) = self.sema.resolve_type(rte, self.mod_id, self.self_ty)
                    {
                        ok_ty = extract_res_ok(self.sema, rty);
                    }
                    if ok_ty.is_none() && ec_params.len() == 1 {
                        let mark = self.hint_env.len();
                        self.push_pat_hint_bindings(&ec_params[0].pat, ecx_param_ty, "");
                        fn infer_enter_ok(this: &mut BodyChecker<'_>, e: &Expr) -> Option<TypeId> {
                            match &e.kind {
                                ExprKind::Block { block, .. } => {
                                    let bmark = this.hint_env.len();
                                    for st in &block.stmts {
                                        if let StmtKind::Let(__ls) = &st.kind
                                            && let LetStmt { pat, ty, init, .. } = __ls.as_ref()
                                        {
                                            let bty = ty
                                                .as_ref()
                                                .filter(|te| !super::super::type_expr_has_infer(te))
                                                .and_then(|te| {
                                                    this.sema
                                                        .resolve_type(te, this.mod_id, this.self_ty)
                                                        .ok()
                                                })
                                                .or_else(|| {
                                                    init.as_ref()
                                                        .and_then(|ie| this.quick_infer_expr_ty(ie))
                                                });
                                            if let Some(bt) = bty {
                                                this.push_pat_hint_bindings(pat, bt, "");
                                            }
                                        }
                                    }
                                    let res =
                                        block.tail.as_deref().and_then(|t| infer_enter_ok(this, t));
                                    this.hint_env.truncate(bmark);
                                    res
                                }
                                ExprKind::MethodCall(__mc)
                                    if let MethodCallExpr {
                                        receiver, method, ..
                                    } = __mc.as_ref()
                                        && method == "map_err" =>
                                {
                                    infer_enter_ok(this, receiver)
                                }
                                ExprKind::Call { callee, args }
                                    if args.len() == 1
                                        && matches!(
                                            &callee.kind,
                                            ExprKind::Path { segs, .. }
                                                if segs.last().map(String::as_str) == Some("Ok")
                                        ) =>
                                {
                                    this.quick_infer_expr_ty(&args[0])
                                }
                                _ => {
                                    let ty = this.quick_infer_expr_ty(e)?;
                                    if let TypeKind::Enum(et) = this.sema.types.get(ty)
                                        && (et.name == "Result" || et.name.starts_with("Result<"))
                                    {
                                        et.variants
                                            .iter()
                                            .find(|v| v.name == "Ok" && v.fields.len() == 1)
                                            .map(|v| v.fields[0].ty)
                                    } else {
                                        None
                                    }
                                }
                            }
                        }
                        ok_ty = infer_enter_ok(self, ec_body);
                        self.hint_env.truncate(mark);
                    }
                }
                if let Some(ok_t) = ok_ty {
                    let mut inf_t = BTreeMap::new();
                    inf_t.insert(t_name, ok_t);
                    let empty_c = BTreeMap::new();
                    if let Some(p0_ty) = self.try_resolve_under(
                        &fb.params[0],
                        imp_mod,
                        Some(base_self_ty),
                        Some(&imp_subst),
                        &inf_t,
                        &empty_c,
                    ) {
                        let pret_ty = fb.ret.as_deref().and_then(|rte| {
                            self.try_resolve_under(
                                rte,
                                imp_mod,
                                Some(base_self_ty),
                                Some(&imp_subst),
                                &inf_t,
                                &empty_c,
                            )
                        });
                        let prev_csig = self.expected_closure_sig.take();
                        self.expected_closure_sig = Some((vec![p0_ty], pret_ty));
                        let h_probe_res = self.check_method_call_on_hir(
                            h_base,
                            p_base.span,
                            p_method,
                            p_ty_args,
                            p_args,
                            None,
                            receiver.span,
                            0,
                        );
                        self.expected_closure_sig = prev_csig;
                        let h_probe = h_probe_res?;
                        return self.check_method_call_on_hir(
                            h_probe,
                            receiver.span,
                            method,
                            ty_args,
                            args,
                            expected,
                            span,
                            0,
                        );
                    }
                }
            }
            let h_probe = self.check_method_call_on_hir(
                h_base,
                p_base.span,
                p_method,
                p_ty_args,
                p_args,
                None,
                receiver.span,
                0,
            )?;
            return self.check_method_call_on_hir(
                h_probe,
                receiver.span,
                method,
                ty_args,
                args,
                expected,
                span,
                0,
            );
        }

        // Builder chain rooted at `Type::new(..., |...| ...)` whose closure type parameter `F`
        // has a `Fn(...)` bound only on the final trait/inherent method's impl block (e.g.
        // `WasmparserTypeConverter::new(self, |_| ...).with_rec_group(...).convert_sub_type(ty)`).
        if method != "collect"
            && self.expected_closure_sig.is_none()
            && matches!(
                receiver.kind,
                ExprKind::MethodCall(_) | ExprKind::Call { .. }
            )
            && let Some(csig) = {
                let mut root = receiver;
                for _ in 0..8 {
                    if let ExprKind::MethodCall(__mc) = &root.kind
                        && let MethodCallExpr { receiver: r, .. } = __mc.as_ref()
                    {
                        root = r;
                    } else {
                        break;
                    }
                }
                if let ExprKind::Call {
                    callee,
                    args: rargs,
                } = &root.kind
                    && let Some(cidx) = rargs
                        .iter()
                        .position(|a| matches!(a.kind, ExprKind::Closure { .. }))
                    && let ExprKind::Closure {
                        params: cparams, ..
                    } = &rargs[cidx].kind
                    && cparams.iter().any(|cp| cp.ty.is_none())
                    && let ExprKind::Path { segs, args: __pa } = &callee.kind
                    && segs.len() >= 2
                    && __pa.parent_ty_args().is_empty()
                    && __pa.ty_args().is_empty()
                    && let Some(raw_gid) = self
                        .sema
                        .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                {
                    let eff_gid = self.unwrap_generic_type_alias(raw_gid);
                    let rfn = segs.last().unwrap();
                    let closure_gp_idx: Option<usize> = self
                        .sema
                        .find_generic_impl_for_type_template(eff_gid, rfn)
                        .and_then(|(_, imp, fdecl, _)| {
                            let FnParam::Typed { ty: arg_te, .. } = fdecl.params.get(cidx)? else {
                                return None;
                            };
                            let TypeExprKind::Path {
                                segs: asgs,
                                args: aas,
                            } = &arg_te.kind
                            else {
                                return None;
                            };
                            if asgs.len() != 1 || !aas.is_empty() {
                                return None;
                            }
                            let TypeExprKind::Path { args: targs, .. } = &imp.block.target.kind
                            else {
                                return None;
                            };
                            targs.iter().position(|ga| {
                                matches!(
                                    ga,
                                    GenericArg::Type(TypeExpr {
                                        kind: TypeExprKind::Path { segs: ts, args: ta },
                                        ..
                                    }) if ts.len() == 1 && ta.is_empty() && ts[0] == asgs[0]
                                )
                            })
                        });
                    closure_gp_idx.and_then(|gp_pos| {
                        self.sema.sync_trait_impl_index();
                        let mut found_sig = None;
                        if let Some(ti_idxs) = self
                            .sema
                            .trait_impl_method_by_head
                            .get(&crate::rust::sema::NameHeadRef(
                                method,
                                crate::rust::sema::ImplTargetHead::Generic(eff_gid),
                            ))
                            .cloned()
                        {
                            for ti_idx in ti_idxs {
                                let (imp_mod, imp_gens, imp_wtb, imp_targs) = {
                                    let imp = &self.sema.trait_impls[ti_idx];
                                    let TypeExprKind::Path { args: targs, .. } =
                                        &imp.block.target.kind
                                    else {
                                        continue;
                                    };
                                    (
                                        imp.mod_id,
                                        imp.block.generics.clone(),
                                        imp.block.where_trait_bounds.clone(),
                                        targs.clone(),
                                    )
                                };
                                let Some(GenericArg::Type(TypeExpr {
                                    kind: TypeExprKind::Path { segs: gs, args: ga },
                                    ..
                                })) = imp_targs.get(gp_pos)
                                else {
                                    continue;
                                };
                                if gs.len() != 1 || !ga.is_empty() {
                                    continue;
                                }
                                let gname = &gs[0];
                                let fb_opt = imp_gens
                                    .iter()
                                    .find_map(|gp| match gp {
                                        GenericParam::Type(__tp) if let TypeGenericParam {
                                            name,
                                            fn_bound: Some(fb),
                                            ..
                                        } = __tp.as_ref() && name == gname => Some(fb.clone()),
                                        _ => None,
                                    })
                                    .or_else(|| {
                                        imp_wtb.iter().find_map(|(lhs, tp, ta)| {
                                            if tp.len() == 1
                                                && tp[0] == "__fn_bound"
                                                && matches!(
                                                    &lhs.kind,
                                                    TypeExprKind::Path { segs: ls, args: la }
                                                        if ls.len() == 1 && la.is_empty() && ls[0] == *gname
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
                                if let Some(fb) = fb_opt
                                    && fb.params.len() == cparams.len()
                                {
                                    let mut ptys = Vec::with_capacity(fb.params.len());
                                    let mut all_ok = true;
                                    for fp in &fb.params {
                                        if let Ok(pt) = self.sema.resolve_type(fp, imp_mod, None) {
                                            ptys.push(pt);
                                        } else {
                                            all_ok = false;
                                            break;
                                        }
                                    }
                                    if all_ok {
                                        let rty = fb.ret.as_deref().and_then(|rt| {
                                            self.sema.resolve_type(rt, imp_mod, None).ok()
                                        });
                                        found_sig = Some((ptys, rty));
                                        break;
                                    }
                                }
                            }
                        }
                        found_sig
                    })
                } else {
                    None
                }
            }
        {
            let prev_csig = self.expected_closure_sig.replace(csig);
            let h_recv_res = self.check_expr(receiver, None);
            self.expected_closure_sig = prev_csig;
            let h_recv = h_recv_res?;
            return self.check_method_call_on_hir(
                h_recv,
                receiver.span,
                method,
                ty_args,
                args,
                expected,
                span,
                0,
            );
        }

        // Builder chain rooted at `Type::default()` / `Type::new()` whose single unbound
        // closure type parameter `F: Fn(...)` is determined by a later `.paint(|...| ...)`
        // method (e.g. `Canvas::default().background_color(...).paint(|ctx| ...)`).
        if method != "collect"
            && ty_args.is_empty()
            && args.len() == 1
            && matches!(args[0].kind, ExprKind::Closure { .. })
            && matches!(
                receiver.kind,
                ExprKind::MethodCall(_) | ExprKind::Call { .. }
            )
            && let Some((eff_gid, f_name, f_fn_bound, imp_mod)) = {
                let mut root = receiver;
                for _ in 0..12 {
                    if let ExprKind::MethodCall(__mc) = &root.kind
                        && let MethodCallExpr { receiver: r, .. } = __mc.as_ref()
                    {
                        root = r;
                    } else {
                        break;
                    }
                }
                if let ExprKind::Call {
                    callee,
                    args: rargs,
                } = &root.kind
                    && rargs.is_empty()
                    && let ExprKind::Path { segs, args: __pa } = &callee.kind
                    && segs.len() >= 2
                    && __pa.parent_ty_args().is_empty()
                    && __pa.ty_args().is_empty()
                    && let Some(raw_gid) = self
                        .sema
                        .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                {
                    let eff_gid = self.unwrap_generic_type_alias(raw_gid);
                    let tpl_gens = self.sema.generic_types[eff_gid.0 as usize].generics.clone();
                    if tpl_gens.len() == 1
                        && let GenericParam::Type(__tp) = &tpl_gens[0]
                        && let TypeGenericParam { name: gp_name, .. } = __tp.as_ref()
                        && let Some((_, m_imp, m_fdecl, _)) = self
                            .sema
                            .find_generic_impl_for_type_template(eff_gid, method)
                        && m_fdecl.params.len() == 2
                        && let FnParam::Typed { ty: arg_pte, .. } = &m_fdecl.params[1]
                        && let TypeExprKind::Path {
                            segs: psegs,
                            args: pargs,
                        } = &arg_pte.kind
                        && psegs.len() == 1
                        && pargs.is_empty()
                        && let Some(fb) =
                            m_imp
                                .block
                                .generics
                                .iter()
                                .find_map(|gp| match gp {
                                    GenericParam::Type(__tp)
                                        if let TypeGenericParam {
                                            name,
                                            fn_bound: Some(fb),
                                            ..
                                        } = __tp.as_ref()
                                            && name == &psegs[0] =>
                                    {
                                        Some(fb.clone())
                                    }
                                    _ => None,
                                })
                                .or_else(|| {
                                    m_imp.block.where_trait_bounds.iter().find_map(
                                        |(lhs, tp, ta)| {
                                            if tp.len() == 1
                                                && tp[0] == "__fn_bound"
                                                && matches!(
                                                    &lhs.kind,
                                                    TypeExprKind::Path { segs: ls, args: la }
                                                        if ls.len() == 1
                                                            && la.is_empty()
                                                            && ls[0] == psegs[0]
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
                                        },
                                    )
                                })
                    {
                        Some((eff_gid, gp_name.clone(), fb, m_imp.mod_id))
                    } else {
                        None
                    }
                } else {
                    None
                }
            }
        {
            let _ = f_name;
            let mut csig_params = Vec::with_capacity(f_fn_bound.params.len());
            let mut csig_ok = true;
            for pte in &f_fn_bound.params {
                if let Ok(pt) = self.sema.resolve_type(pte, imp_mod, None) {
                    csig_params.push(pt);
                } else {
                    csig_ok = false;
                    break;
                }
            }
            let csig_ret = match f_fn_bound.ret.as_deref() {
                None => Some(TY_UNIT),
                Some(rte) => self.sema.resolve_type(rte, imp_mod, None).ok(),
            };
            if csig_ok {
                let prev_csig = self.expected_closure_sig.take();
                self.expected_closure_sig = Some((csig_params, csig_ret));
                let h_cl_res = self.check_expr(&args[0], None);
                self.expected_closure_sig = prev_csig;
                let h_cl = h_cl_res?;
                if let Ok(cand_ty) = self.sema.instantiate_generic_type_mono(
                    eff_gid,
                    vec![MonoArg::Type(h_cl.ty)],
                    span,
                ) {
                    let hrecv = self.check_expr(receiver, Some(cand_ty))?;
                    let fid_opt = self.sema.get_inherent_method(hrecv.ty, method).or_else(|| {
                        let (gi_idx, imp_subst, fdecl, fattrs, fn_mod, fn_file) =
                            self.sema.find_generic_impl_method(hrecv.ty, method)?;
                        let mono_args: Vec<MonoArg> = self.sema.generic_impls[gi_idx]
                            .block
                            .generics
                            .iter()
                            .filter_map(|gp| match gp {
                                GenericParam::Type(__tp) => {
                                    let TypeGenericParam { name, .. } = __tp.as_ref();
                                    imp_subst.types.get(name).copied().map(MonoArg::Type)
                                }
                                GenericParam::Const(__cp) => {
                                    let ConstGenericParam { name, .. } = __cp.as_ref();
                                    imp_subst
                                        .consts
                                        .get(name)
                                        .copied()
                                        .map(|(v, _)| MonoArg::Const(v))
                                }
                            })
                            .collect();
                        self.sema
                            .instantiate_mono_fn(
                                MonoFnKey::ImplMethod {
                                    impl_idx: gi_idx,
                                    method_name: String::from(method),
                                },
                                mono_args,
                                fn_mod,
                                fn_file,
                                Some(hrecv.ty),
                                &fdecl,
                                &fattrs,
                                imp_subst,
                                span,
                            )
                            .ok()
                    });
                    if let Some(fid) = fid_opt {
                        self.sema.ensure_rpit_fn_checked(fid)?;
                        let sig = self.sema.fn_sigs[fid.0 as usize].clone();
                        if sig.params.len() == 2 {
                            let h_arg = self.coerce_expr(h_cl, sig.params[1])?;
                            let self_expr = if let Some((want_ref, want_mut)) = sig.self_param
                                && want_ref
                            {
                                self.make_ref_expr(hrecv, want_mut, sig.params[0], receiver.span)
                            } else {
                                hrecv
                            };
                            return Ok(HirExpr {
                                kind: HirExprKind::CallDirect {
                                    callee: fid,
                                    args: vec![self_expr, h_arg],
                                },
                                ty: sig.ret,
                                span,
                            });
                        }
                    }
                }
            }
        }
        // If `collect()` has no turbofish and no concrete `expected`, check partial type
        // annotation (`let v: Vec<_> = ...collect()` or `opt.map(|p| ...collect()).unwrap_or_default()`).
        if method == "collect"
            && ty_args.is_empty()
            && args.is_empty()
            && expected.is_none()
            && let Some((pr_mod, pr_te, _)) = self.expected_partial_ty.clone().or_else(|| {
                (self.scopes.len() <= 2)
                    .then(|| self.partial_rpit_ret.clone())
                    .flatten()
            })
            && pr_mod == self.mod_id
        {
            let prev_ep = self.expected_partial_ty.take();
            let hrecv = self.check_expr(receiver, None);
            self.expected_partial_ty = prev_ep;
            let hrecv = hrecv?;
            let synthetic_targs = vec![GenericArg::Type(pr_te)];
            return self.check_method_call_on_hir(
                hrecv,
                receiver.span,
                method,
                &synthetic_targs,
                args,
                None,
                span,
                0,
            );
        }
        if method == "into_dyn"
            && ty_args.is_empty()
            && args.is_empty()
            && self.expected_iter_elem_trait_bound.is_none()
            && let Some(exp_ty) = expected
            && let Some((egid, emargs)) = self.sema.mono_type_origin.get(&exp_ty).cloned()
            && let Some(&MonoArg::Type(db_ty)) = emargs.first()
            && let Some(draw_tid) = self.sema.trait_impls.iter().find_map(|ti| {
                let tid = ti.trait_id?;
                let TypeExprKind::Path { segs, args: targs } = &ti.block.target.kind else {
                    return None;
                };
                if self
                    .sema
                    .resolve_generic_type_path(segs, ti.mod_id)
                    .map(|g| self.unwrap_generic_type_alias(g))
                    != Some(egid)
                {
                    return None;
                }
                let (_, imp_targs) = ti.block.trait_path.as_ref()?;
                let (Some(GenericArg::Type(t0)), Some(GenericArg::Type(a0))) =
                    (targs.first(), imp_targs.first())
                else {
                    return None;
                };
                if let (
                    TypeExprKind::Path { segs: ts, args: ta },
                    TypeExprKind::Path {
                        segs: asg,
                        args: aa,
                    },
                ) = (&t0.kind, &a0.kind)
                    && ts.len() == 1
                    && ta.is_empty()
                    && asg.len() == 1
                    && aa.is_empty()
                    && ts[0] == asg[0]
                {
                    Some(tid)
                } else {
                    None
                }
            })
        {
            let prev_eb = self
                .expected_iter_elem_trait_bound
                .replace((draw_tid, vec![Some(db_ty)]));
            let hrecv_res = self.check_expr(receiver, None);
            self.expected_iter_elem_trait_bound = prev_eb;
            let hrecv = hrecv_res?;
            return self.check_method_call_on_hir(
                hrecv,
                receiver.span,
                method,
                ty_args,
                args,
                expected,
                span,
                0,
            );
        }

        let incoming_try_ok = self.try_ok_hint;
        let incoming_try_err = self.try_err_hint;
        let recv_exp =
            self.infer_method_recv_expected(receiver, method, ty_args, args, expected, span);
        let eff_expected = if expected.is_none()
            && method == "into"
            && args.is_empty()
            && ty_args.is_empty()
            && let ExprKind::Path { segs, args: __pa } = &receiver.kind
            && segs.len() == 1
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
        {
            self.param_into_hints.get(&segs[0]).copied()
        } else if expected.is_none()
            && method == "collect"
            && args.is_empty()
            && let Some(ok_ty) = incoming_try_ok
            && let Some(GenericArg::Type(te)) = ty_args.first()
            && super::super::ast_util::type_expr_has_infer(te)
            && let TypeExprKind::Path { segs, .. } = &te.kind
            && let Some(raw_gid) = self.sema.resolve_generic_type_path(segs, self.mod_id)
        {
            let gid = self.unwrap_generic_type_alias(raw_gid);
            if Some(gid) == self.sema.core_option_gid() {
                self.sema
                    .instantiate_generic_type_mono(gid, vec![MonoArg::Type(ok_ty)], span)
                    .ok()
            } else if Some(gid) == self.sema.core_result_gid() {
                let map_and_then_err = if let ExprKind::MethodCall(__mc) = &receiver.kind
                    && let MethodCallExpr {
                        receiver: map_recv,
                        method: rm,
                        args: rargs,
                        ..
                    } = __mc.as_ref()
                    && rm == "map"
                    && rargs.len() == 1
                    && let ExprKind::Closure {
                        params: cparams,
                        body: cbody,
                        ..
                    } = &rargs[0].kind
                    && cparams.len() == 1
                    && let PatKind::Ident {
                        name: pname,
                        subpat: None,
                        ..
                    } = &cparams[0].pat.kind
                    && let ExprKind::MethodCall(__mc) = &cbody.kind
                    && let MethodCallExpr {
                        receiver: at_recv,
                        method: at_m,
                        ..
                    } = __mc.as_ref()
                    && matches!(at_m.as_str(), "and_then" | "map")
                    && super::super::is_var_path(at_recv, pname)
                    && let Some(item_ty) = self
                        .quick_infer_expr_ty(map_recv)
                        .and_then(|mr_ty| {
                            let it_tid = self.sema.core_trait_id("iter", "Iterator")?;
                            self.sema.resolve_assoc_type(mr_ty, Some(it_tid), "Item")
                        })
                        .or_else(|| self.infer_for_iter_elem_ty(map_recv, false))
                    && let TypeKind::Enum(iet) = self.sema.types.get(item_ty)
                {
                    iet.variants
                        .iter()
                        .find(|v| v.name == "Err" && v.fields.len() == 1)
                        .map(|v| v.fields[0].ty)
                } else {
                    None
                };
                let iter_item_err = self
                    .quick_infer_expr_ty(receiver)
                    .and_then(|r_ty| {
                        let it_tid = self.sema.core_trait_id("iter", "Iterator")?;
                        self.sema.resolve_assoc_type(r_ty, Some(it_tid), "Item")
                    })
                    .or_else(|| self.infer_for_iter_elem_ty(receiver, false))
                    .and_then(|item_ty| match self.sema.types.get(item_ty) {
                        TypeKind::Enum(iet) => iet
                            .variants
                            .iter()
                            .find(|v| v.name == "Err" && v.fields.len() == 1)
                            .map(|v| v.fields[0].ty),
                        _ => None,
                    });
                let err_ty = map_and_then_err
                    .or(iter_item_err)
                    .or_else(|| self.infer_map_fn_path_err(receiver))
                    .or(self.try_err_hint)
                    .or_else(|| {
                        if !self.is_inferring_ret
                            && let TypeKind::Enum(et) = self.sema.types.get(self.ret_ty)
                        {
                            et.variants
                                .iter()
                                .find(|v| v.name == "Err" && v.fields.len() == 1)
                                .map(|v| v.fields[0].ty)
                        } else {
                            None
                        }
                    });
                err_ty.and_then(|et| {
                    self.sema
                        .instantiate_generic_type_mono(
                            gid,
                            vec![MonoArg::Type(ok_ty), MonoArg::Type(et)],
                            span,
                        )
                        .ok()
                })
            } else {
                None
            }
        } else {
            expected
        };
        let mut hrecv = self.check_method_receiver(
            receiver,
            method,
            ty_args,
            args,
            expected,
            eff_expected,
            incoming_try_ok,
            recv_exp,
            span,
        )?;
        if self.hir_place_has_immut_deref_or_index(&hrecv)
            && expr_is_pure_place_ast(receiver)
            && self.hir_place_is_mutable(&hrecv)
            && self.method_needs_mut_self(hrecv.ty, method)
        {
            hrecv = self.check_mut_place_expr(receiver)?;
        } else if let ExprKind::Index { base, index } = &receiver.kind
            && let ExprKind::Range {
                start,
                end,
                inclusive,
            } = &index.kind
            && let TypeKind::Ref {
                mutable: false,
                inner,
            } = self.sema.types.get(hrecv.ty).clone()
            && self.method_needs_mut_self(hrecv.ty, method)
        {
            if let HirExprKind::Slice { base: hbase, .. } = &hrecv.kind
                && matches!(
                    self.sema.types.get(hbase.ty),
                    TypeKind::Ref { mutable: true, .. }
                )
            {
                hrecv.ty = self.sema.types.intern_ref(true, inner);
            } else if !matches!(
                &hrecv.kind,
                HirExprKind::Slice { base: hbase, .. }
                    if matches!(
                        self.sema.types.get(hbase.ty),
                        TypeKind::Ref { mutable: false, .. }
                    ) && !self.hir_place_has_immut_deref_or_index(hbase)
            ) {
                hrecv = self.check_slice_expr(
                    base,
                    start.as_deref(),
                    end.as_deref(),
                    *inclusive,
                    true,
                    None,
                    receiver.span,
                )?;
            }
        }
        let prev_try_ok_after_recv = self.try_ok_hint;
        let prev_try_err_after_recv = self.try_err_hint;
        if matches!(
            method,
            "map"
                | "try_map"
                | "and_then"
                | "context"
                | "verify"
                | "then"
                | "try_into"
                | "parse"
                | "try_collect"
                | "value"
        ) || (incoming_try_ok.is_some() && eff_expected.is_none() && self.try_ok_hint.is_none())
        {
            self.try_ok_hint = incoming_try_ok;
        }
        self.try_err_hint = incoming_try_err;
        let eff_expected = if eff_expected.is_none()
            && method == "parse"
            && ty_args.is_empty()
            && let Some(ok_t) = incoming_try_ok
            && let Some(res_gid) = self.sema.core_result_gid()
        {
            self.sema
                .instantiate_generic_type_mono(
                    res_gid,
                    vec![MonoArg::Type(ok_t), MonoArg::Type(TY_UNIT)],
                    span,
                )
                .ok()
        } else if eff_expected.is_none()
            && matches!(
                method,
                "first_chunk"
                    | "last_chunk"
                    | "first_chunk_mut"
                    | "last_chunk_mut"
                    | "split_first_chunk"
                    | "split_first_chunk_mut"
                    | "split_last_chunk"
                    | "split_last_chunk_mut"
            )
            && ty_args.is_empty()
            && let Some(ok_t) = incoming_try_ok
            && let Some(opt_gid) = self.sema.core_option_gid()
        {
            self.sema
                .instantiate_generic_type_mono(opt_gid, vec![MonoArg::Type(ok_t)], span)
                .ok()
        } else if eff_expected.is_none()
            && method == "map_err"
            && args.len() == 1
            && let Some(err_t) = incoming_try_err
            && let ExprKind::Path { segs, args: __pa } = &args[0].kind
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
            && (if segs.len() >= 2 {
                self.sema
                    .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                    .is_some_and(|arg_gid| {
                        self.sema
                            .mono_type_origin
                            .get(&err_t)
                            .is_some_and(|(eg, _)| *eg == self.unwrap_generic_type_alias(arg_gid))
                    })
                    || (matches!(segs.last().map(String::as_str), Some("into" | "from"))
                        && self
                            .sema
                            .resolve_trait_path(&segs[..segs.len() - 1], self.mod_id)
                            .is_some())
            } else {
                segs.len() == 1
                    && self
                        .sema
                        .resolve_generic_enum_variant_path(segs, self.mod_id)
                        .is_some_and(|(arg_gid, _)| {
                            self.sema
                                .mono_type_origin
                                .get(&err_t)
                                .is_some_and(|(eg, _)| {
                                    *eg == self.unwrap_generic_type_alias(arg_gid)
                                })
                        })
            })
            && let TypeKind::Enum(et) = self.sema.types.get(hrecv.ty).clone()
            && let Some(ok_v) = et
                .variants
                .iter()
                .find(|v| v.name == "Ok" && v.fields.len() == 1)
            && let Some(res_gid) = self.sema.core_result_gid()
        {
            self.sema
                .instantiate_generic_type_mono(
                    res_gid,
                    vec![MonoArg::Type(ok_v.fields[0].ty), MonoArg::Type(err_t)],
                    span,
                )
                .ok()
        } else if eff_expected.is_none()
            && method == "map"
            && args.len() == 1
            && let Some(ok_t) = incoming_try_ok
            && let ExprKind::Closure { body: cbody, .. } = &args[0].kind
            && {
                let mut tail = cbody.as_ref();
                while let ExprKind::Block { block, .. } = &tail.kind {
                    if let Some(t) = block.tail.as_deref() {
                        tail = t;
                    } else {
                        break;
                    }
                }
                matches!(
                    &tail.kind,
                    ExprKind::MethodCall(__mc)
                        if { let MethodCallExpr { method: cm, args: ca, ty_args: cta, .. } = __mc.as_ref(); cm == "into" && ca.is_empty() && cta.is_empty() })
                    || expr_needs_inference_hint(tail)
                    || super::super::ast_util::expr_has_untyped_num_lit(tail)
            }
            && let TypeKind::Enum(et) = self.sema.types.get(hrecv.ty).clone()
            && let Some(err_v) = et
                .variants
                .iter()
                .find(|v| v.name == "Err" && v.fields.len() == 1)
            && let Some(res_gid) = self.sema.core_result_gid()
        {
            self.sema
                .instantiate_generic_type_mono(
                    res_gid,
                    vec![MonoArg::Type(ok_t), MonoArg::Type(err_v.fields[0].ty)],
                    span,
                )
                .ok()
        } else {
            eff_expected
        };
        let prev_csig_call = self.expected_closure_sig.clone();
        if self.expected_closure_sig.is_none()
            && method == "map"
            && args.len() == 1
            && let Some(exp_ty) = eff_expected
        {
            if let Some((egid, emargs)) = self.sema.mono_type_origin.get(&exp_ty).cloned()
                && self.sema.generic_types[egid.0 as usize].name == "Map"
                && let Some(MonoArg::Type(fn_ty)) = emargs.get(1)
                && let TypeKind::FnPtr(fp) = self.sema.types.get(*fn_ty).clone()
            {
                self.expected_closure_sig = Some((fp.params, Some(fp.ret)));
            } else if let TypeKind::DynTrait(dt) = self.sema.types.get(exp_ty).clone()
                && dt.name == "Future"
                && let Some(&(_, out_ty)) = dt.assoc_bindings.iter().find(|(k, _)| k == "Output")
            {
                self.expected_closure_sig = Some((Vec::new(), Some(out_ty)));
            }
        }
        let saved_prok_map_err = self.provisional_result_ok;
        if method == "map_err" {
            self.provisional_result_ok = None;
        }
        let call_res = self.check_method_call_on_hir(
            hrecv,
            receiver.span,
            method,
            ty_args,
            args,
            eff_expected,
            span,
            0,
        );
        self.provisional_result_ok = saved_prok_map_err;
        self.expected_closure_sig = prev_csig_call;
        self.try_ok_hint = incoming_try_ok;
        self.try_err_hint = prev_try_err_after_recv;
        let _ = prev_try_ok_after_recv;
        call_res
    }
}
