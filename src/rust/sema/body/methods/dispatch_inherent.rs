//! Method dispatch on checked HIR receivers: builtins, inherent methods, dyn dispatch, and fallbacks.

use super::*;

impl<'a> BodyChecker<'a> {
    #[allow(clippy::too_many_arguments)]
    pub(in super::super) fn check_method_call_on_hir(
        &mut self,
        hrecv: HirExpr,
        recv_span: Span,
        method: &str,
        ty_args: &[GenericArg],
        args: &[Expr],
        expected: Option<TypeId>,
        span: Span,
        deref_depth: usize,
    ) -> Result<HirExpr, RustError> {
        let rty = hrecv.ty;
        if method == "chain"
            && args.len() == 1
            && self.pending_arg0_hint.is_none()
            && matches!(
                &args[0].kind,
                ExprKind::MethodCall(__mc)
                    if { let MethodCallExpr { method: am, .. } = __mc.as_ref(); matches!(
                        am.as_str(),
                        "map" | "filter_map" | "flat_map" | "chain" | "into_iter" | "iter"
                            | "cloned" | "copied" | "rev" | "flatten"
                    ) })
            && let Some(iter_tid) = self.sema.core_trait_id("iter", "Iterator")
            && let Some(item_ty) = self
                .sema
                .resolve_assoc_type(rty, Some(iter_tid), "Item")
                .or(self.rpit_iter_item)
                .or(match self.pending_arg0_hint {
                    Some(super::super::PendingArgHint::IterItem(t)) => Some(t),
                    _ => None,
                })
            && !self.sema.types.is_unsized(item_ty)
        {
            let prev = self
                .pending_arg0_hint
                .replace(super::super::PendingArgHint::IterItem(item_ty));
            let res = self.check_method_call_on_hir(
                hrecv,
                recv_span,
                method,
                ty_args,
                args,
                expected,
                span,
                deref_depth,
            );
            self.pending_arg0_hint = prev;
            return res;
        }
        if method == "chain"
            && args.len() == 1
            && is_bare_none_path(&args[0])
            && matches!(
                self.pending_arg0_hint,
                None | Some(super::super::PendingArgHint::IterItem(_))
            )
            && let Some(iter_tid) = self.sema.core_trait_id("iter", "Iterator")
            && let Some(item_ty) = self
                .sema
                .resolve_assoc_type(rty, Some(iter_tid), "Item")
                .or(self.rpit_iter_item)
                .or(match self.pending_arg0_hint {
                    Some(super::super::PendingArgHint::IterItem(t)) => Some(t),
                    _ => None,
                })
            && !self.sema.types.is_unsized(item_ty)
            && let Some(ogid) = self.sema.core_option_gid()
            && let Ok(opt_ty) = self.sema.instantiate_generic_type_mono(
                ogid,
                vec![MonoArg::Type(item_ty)],
                args[0].span,
            )
        {
            let prev = self
                .pending_arg0_hint
                .replace(super::super::PendingArgHint::Type(opt_ty));
            let res = self.check_method_call_on_hir(
                hrecv,
                recv_span,
                method,
                ty_args,
                args,
                expected,
                span,
                deref_depth,
            );
            self.pending_arg0_hint = prev;
            return res;
        }
        if method == "chain"
            && args.len() == 1
            && matches!(
                self.pending_arg0_hint,
                None | Some(super::super::PendingArgHint::IterItem(_))
            )
            && let ExprKind::Call {
                callee,
                args: cargs,
            } = &args[0].kind
            && cargs.len() <= 1
            && let ExprKind::Path { segs, args: __pa } = &callee.kind
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
            && let Some(iter_fn) = segs.last().map(String::as_str)
            && matches!(iter_fn, "once" | "repeat" | "empty")
            && let Some(iter_tid) = self.sema.core_trait_id("iter", "Iterator")
            && let Some(item_ty) = self
                .sema
                .resolve_assoc_type(rty, Some(iter_tid), "Item")
                .or(self.rpit_iter_item)
                .or(match self.pending_arg0_hint {
                    Some(super::super::PendingArgHint::IterItem(t)) => Some(t),
                    _ => None,
                })
            && !self.sema.types.is_unsized(item_ty)
            && let Some(core_mod) = self.sema.core_mod_id
            && let Some(&iter_mod) = self.sema.modules[core_mod].submodules.get("iter")
            && let Some(ty_name) = match iter_fn {
                "once" => Some("Once"),
                "repeat" => Some("Repeat"),
                "empty" => Some("Empty"),
                _ => None,
            }
            && let Some(&igid) = self.sema.modules[iter_mod].generic_types.get(ty_name)
            && let Ok(iter_arg_ty) = self.sema.instantiate_generic_type_mono(
                igid,
                vec![MonoArg::Type(item_ty)],
                args[0].span,
            )
        {
            let prev = self
                .pending_arg0_hint
                .replace(super::super::PendingArgHint::Type(iter_arg_ty));
            let res = self.check_method_call_on_hir(
                hrecv,
                recv_span,
                method,
                ty_args,
                args,
                expected,
                span,
                deref_depth,
            );
            self.pending_arg0_hint = prev;
            return res;
        }

        let skip_inherent_for_type_param = {
            let vname_opt: Option<&str> = match &hrecv.kind {
                HirExprKind::Local(lid) => Some(self.locals[lid.0 as usize].name.as_str()),
                HirExprKind::Field { field_idx, .. } => self.captured_env.as_ref().and_then(|ce| {
                    ce.vars
                        .iter()
                        .find(|(_, cv)| cv.field_idx == *field_idx)
                        .map(|(n, _)| n.as_str())
                }),
                HirExprKind::Unary {
                    op: UnaryOp::Deref,
                    expr: inner,
                } => match &inner.kind {
                    HirExprKind::Field { field_idx, .. } => {
                        self.captured_env.as_ref().and_then(|ce| {
                            ce.vars
                                .iter()
                                .find(|(_, cv)| cv.field_idx == *field_idx)
                                .map(|(n, _)| n.as_str())
                        })
                    }
                    _ => None,
                },
                _ => None,
            };
            let base_rty = self.sema.types.deref_inner(rty).unwrap_or(rty);
            let callee_ret_assoc_matches = if let HirExprKind::CallDirect { callee, .. } =
                &hrecv.kind
                && let Some((owner_ty, owner_tids, ret_tids)) =
                    self.sema.fn_ret_assoc_bounds.get(callee).cloned()
                && self.type_param_trait_bounds.iter().any(|(gname, btids)| {
                    btids.iter().any(|bt| owner_tids.contains(bt))
                        && self
                            .sema
                            .subst_stack
                            .iter()
                            .rev()
                            .any(|s| s.types.get(gname) == Some(&owner_ty))
                }) {
                ret_tids.iter().any(|btid| {
                    self.sema.traits[btid.0 as usize]
                        .decl
                        .items
                        .iter()
                        .any(|it| matches!(it, TraitItem::Fn(f) if f.name == method))
                        && (self.sema.type_implements_trait(rty, *btid)
                            || self.sema.type_implements_trait(base_rty, *btid))
                })
            } else {
                false
            };
            let callee_ret_ty_param_matches =
                if let HirExprKind::CallDirect { args: cargs, .. } = &hrecv.kind
                    && let Some(arg0) = cargs.first()
                {
                    let mut a0 = arg0;
                    while let HirExprKind::Unary {
                        op: UnaryOp::AddrOf | UnaryOp::AddrOfMut | UnaryOp::Deref,
                        expr: inner,
                    } = &a0.kind
                    {
                        a0 = inner;
                    }
                    let a0_is_tp = match &a0.kind {
                        HirExprKind::Local(lid) => self
                            .type_param_vars
                            .contains(&self.locals[lid.0 as usize].name),
                        HirExprKind::Field { field_idx, .. } => {
                            self.captured_env.as_ref().is_some_and(|ce| {
                                ce.vars
                                    .iter()
                                    .find(|(_, cv)| cv.field_idx == *field_idx)
                                    .is_some_and(|(n, _)| self.type_param_vars.contains(n))
                            })
                        }
                        _ => false,
                    };
                    a0_is_tp
                        && (self.type_param_trait_bounds.iter().any(|(gname, btids)| {
                            self.sema.subst_stack.iter().rev().any(|s| {
                                s.types.get(gname) == Some(&rty)
                                    || s.types.get(gname) == Some(&base_rty)
                            }) && btids.iter().any(|btid| {
                                self.sema.traits[btid.0 as usize]
                                    .decl
                                    .items
                                    .iter()
                                    .any(|it| {
                                        matches!(
                                            it,
                                            TraitItem::Fn(f)
                                                if f.name == method
                                                    && matches!(
                                                        f.params.first(),
                                                        Some(FnParam::SelfParam { .. })
                                                    )
                                        )
                                    })
                                    && (self.sema.type_implements_trait(rty, *btid)
                                        || self.sema.type_implements_trait(base_rty, *btid))
                            })
                        }) || [rty, base_rty].into_iter().any(|cand_ty| {
                            self.ty_trait_bound_hints
                                .get(&cand_ty)
                                .cloned()
                                .is_some_and(|hs| {
                                    hs.iter().any(|(btid, bargs)| {
                                        self.sema.traits[btid.0 as usize].decl.items.iter().any(
                                            |it| {
                                                matches!(
                                                    it,
                                                    TraitItem::Fn(f)
                                                        if f.name == method
                                                            && matches!(
                                                                f.params.first(),
                                                                Some(FnParam::SelfParam { .. })
                                                            )
                                                )
                                            },
                                        ) && (self.sema.type_implements_trait(cand_ty, *btid)
                                            || (!bargs.is_empty()
                                                && self
                                                    .sema
                                                    .find_trait_impl_method_ex(
                                                        cand_ty,
                                                        method,
                                                        Some(*btid),
                                                        bargs,
                                                        true,
                                                    )
                                                    .is_some()))
                                    })
                                })
                        }))
                } else {
                    false
                };
            let field_ty_param_matches = {
                let mut cur_recv = &hrecv;
                let mut deref_count = 0usize;
                while let HirExprKind::Unary {
                    op: UnaryOp::Deref,
                    expr: inner,
                } = &cur_recv.kind
                {
                    cur_recv = inner;
                    deref_count += 1;
                }
                let captured_non_tp_local = matches!(
                    &cur_recv.kind,
                    HirExprKind::Field { field_idx, .. }
                        if self.captured_env.as_ref().is_some_and(|ce| {
                            ce.vars
                                .iter()
                                .find(|(_, cv)| cv.field_idx == *field_idx)
                                .is_some_and(|(vn, _)| !self.type_param_vars.contains(vn))
                        })
                );
                let recv_is_tp = (!captured_non_tp_local
                    && matches!(&cur_recv.kind, HirExprKind::Field { .. }))
                    || (deref_count > 0 && matches!(&cur_recv.kind, HirExprKind::Local(_)));
                let field_fty_te: Option<TypeExpr> =
                    if let HirExprKind::Field {
                        base, field_idx, ..
                    } = &cur_recv.kind
                    {
                        let base_ty = self.sema.types.deref_inner(base.ty).unwrap_or(base.ty);
                        self.sema
                            .mono_type_origin
                            .get(&base_ty)
                            .map(|(bgid, _)| *bgid)
                            .and_then(|bgid| {
                                let eff_bgid = self.unwrap_generic_type_alias(bgid);
                                let crate::rust::sema::generics::GenericTypeKind::Struct(sdecl) =
                                    &self.sema.generic_types[eff_bgid.0 as usize].kind
                                else {
                                    return None;
                                };
                                match &sdecl.kind {
                                    crate::rust::ast::StructKind::Named(fs) => {
                                        fs.get(*field_idx).map(|f| f.ty.clone())
                                    }
                                    crate::rust::ast::StructKind::Tuple(fs) => {
                                        fs.get(*field_idx).map(|f| f.ty.clone())
                                    }
                                    crate::rust::ast::StructKind::Unit => None,
                                }
                            })
                    } else {
                        None
                    };
                recv_is_tp
                    && self.type_param_trait_bounds.iter().any(|(gname, btids)| {
                        field_fty_te.as_ref().is_none_or(|te| {
                            super::super::ast_util::type_expr_mentions_ident(te, gname)
                        }) && self.sema.subst_stack.last().is_some_and(|s| {
                            s.types.get(gname) == Some(&rty)
                                || s.types.get(gname) == Some(&base_rty)
                        }) && btids.iter().any(|btid| {
                            self.sema.traits[btid.0 as usize]
                                .decl
                                .items
                                .iter()
                                .any(|it| {
                                    matches!(
                                        it,
                                        TraitItem::Fn(f)
                                            if f.name == method
                                                && matches!(
                                                    f.params.first(),
                                                    Some(FnParam::SelfParam { .. })
                                                )
                                    )
                                })
                                && (self.sema.type_implements_trait(rty, *btid)
                                    || self.sema.type_implements_trait(base_rty, *btid))
                        })
                    })
            };
            callee_ret_assoc_matches
                || callee_ret_ty_param_matches
                || field_ty_param_matches
                || vname_opt.is_some_and(|vname| {
                    self.type_param_vars.contains(vname)
                        && self
                            .param_trait_bound_hints
                            .get(vname)
                            .cloned()
                            .is_some_and(|hints| {
                                hints.iter().any(|(btid, bargs)| {
                                    self.sema.traits[btid.0 as usize]
                                        .decl
                                        .items
                                        .iter()
                                        .any(|it| {
                                            matches!(
                                                it,
                                                TraitItem::Fn(f)
                                                    if f.name == method
                                                        && matches!(
                                                            f.params.first(),
                                                            Some(FnParam::SelfParam { .. })
                                                        )
                                            )
                                        })
                                        && (self.sema.type_implements_trait(rty, *btid)
                                            || self.sema.type_implements_trait(base_rty, *btid)
                                            || (!bargs.is_empty()
                                                && (self
                                                    .sema
                                                    .find_trait_impl_method_ex(
                                                        rty,
                                                        method,
                                                        Some(*btid),
                                                        bargs,
                                                        true,
                                                    )
                                                    .is_some()
                                                    || self
                                                        .sema
                                                        .find_trait_impl_method_ex(
                                                            base_rty,
                                                            method,
                                                            Some(*btid),
                                                            bargs,
                                                            true,
                                                        )
                                                        .is_some())))
                                })
                            })
                })
        };

        // 1. Built-in methods on slices, `&str`, fixed arrays, and raw pointers.
        // Peel multi-level references (e.g. `&&str`, `&&[T]`) down to a single ref.
        let mut slice_recv = hrecv.clone();
        while let TypeKind::Ref { inner, .. } = self.sema.types.get(slice_recv.ty).clone()
            && matches!(self.sema.types.get(inner), TypeKind::Ref { .. })
        {
            slice_recv = HirExpr {
                kind: HirExprKind::Unary {
                    op: UnaryOp::Deref,
                    expr: Box::new(slice_recv),
                },
                ty: inner,
                span: recv_span,
            };
        }
        let skip_slice_builtin_for_by_val_trait = {
            let recv_local_name: Option<&str> = match &hrecv.kind {
                HirExprKind::Local(lid) => Some(self.locals[lid.0 as usize].name.as_str()),
                HirExprKind::Field { field_idx, .. } => self.captured_env.as_ref().and_then(|ce| {
                    ce.vars
                        .iter()
                        .find(|(_, cv)| cv.field_idx == *field_idx)
                        .map(|(n, _)| n.as_str())
                }),
                HirExprKind::Unary {
                    op: UnaryOp::Deref,
                    expr: inner,
                } => match &inner.kind {
                    HirExprKind::Field { field_idx, .. } => {
                        self.captured_env.as_ref().and_then(|ce| {
                            ce.vars
                                .iter()
                                .find(|(_, cv)| cv.field_idx == *field_idx)
                                .map(|(n, _)| n.as_str())
                        })
                    }
                    _ => None,
                },
                _ => None,
            };
            let is_concrete_non_tp_local = recv_local_name
                .is_some_and(|vn| !self.type_param_vars.contains(vn))
                && (recv_local_name == Some("self")
                    || matches!(
                        method,
                        "len"
                            | "is_empty"
                            | "first"
                            | "last"
                            | "split_first"
                            | "split_last"
                            | "as_ptr"
                            | "as_mut_ptr"
                    ));
            matches!(
                &hrecv.kind,
                HirExprKind::Local(_) | HirExprKind::Field { .. }
            ) && !is_concrete_non_tp_local
        } && matches!(
            self.sema.types.get(hrecv.ty),
            TypeKind::Ref { inner, .. } if matches!(self.sema.types.get(*inner), TypeKind::Slice(_))
        ) && self
            .sema
            .find_trait_impl_method_ex(hrecv.ty, method, None, &[], true)
            .is_some_and(|(imp_idx, _, fdecl, ..)| {
                matches!(
                    fdecl.params.first(),
                    Some(FnParam::SelfParam { is_ref: false, .. })
                ) && self.sema.trait_impls[imp_idx].trait_id.is_some_and(|tid| {
                    let in_scope = self.sema.modules[self.mod_id]
                        .traits
                        .values()
                        .any(|&t| t == tid)
                        || self.sema.traits[tid.0 as usize].mod_id == self.mod_id
                        || self
                            .impl_trait_id
                            .is_some_and(|itid| self.sema.collect_supertraits(itid).contains(&tid));
                    let bound_on_ty_param = self
                        .ty_trait_bound_hints
                        .get(&hrecv.ty)
                        .is_some_and(|hs| hs.iter().any(|(bt, _)| *bt == tid))
                        || self.type_param_trait_bounds.iter().any(|(gname, btids)| {
                            btids.contains(&tid)
                                && self
                                    .sema
                                    .subst_stack
                                    .iter()
                                    .rev()
                                    .any(|s| s.types.get(gname) == Some(&hrecv.ty))
                        })
                        || (matches!(
                            &hrecv.kind,
                            HirExprKind::Local(lid) if self.locals[lid.0 as usize].name == "self"
                        ) && self
                            .param_trait_bound_hints
                            .get("self")
                            .is_some_and(|hs| hs.iter().any(|(bt, _)| *bt == tid)))
                        || self.sema.subst_stack.last().is_some_and(|s| {
                            s.trait_bound_args.iter().any(|(pname, hs)| {
                                pname != "Self"
                                    && hs.iter().any(|(bt, _)| *bt == tid)
                                    && s.types.get(pname) == Some(&hrecv.ty)
                            })
                        });
                    in_scope && bound_on_ty_param
                })
            });
        let skip_str_parse_for_option_trait = method == "parse"
            && args.is_empty()
            && expected.is_some_and(|e| {
                self.sema
                    .mono_type_origin
                    .get(&e)
                    .is_some_and(|(g, _)| Some(*g) == self.sema.core_option_gid())
            })
            && self
                .sema
                .find_trait_impl_method(
                    self.sema.types.deref_inner(hrecv.ty).unwrap_or(hrecv.ty),
                    "parse",
                    None,
                )
                .is_some();
        if !skip_inherent_for_type_param
            && !skip_slice_builtin_for_by_val_trait
            && !skip_str_parse_for_option_trait
            && !(matches!(method, "get_unchecked" | "get_unchecked_mut") && args.is_empty())
            && !(method == "parse" && !args.is_empty())
            && (ty_args.is_empty()
                || matches!(
                    method,
                    "parse"
                        | "cast"
                        | "as_chunks"
                        | "as_chunks_mut"
                        | "as_rchunks"
                        | "as_rchunks_mut"
                        | "as_flattened_mut"
                        | "as_array"
                        | "as_array_mut"
                        | "as_mut_array"
                        | "align_to"
                        | "align_to_mut"
                        | "array_windows"
                        | "first_chunk"
                        | "first_chunk_mut"
                        | "last_chunk"
                        | "last_chunk_mut"
                        | "split_first_chunk"
                        | "split_first_chunk_mut"
                        | "split_last_chunk"
                        | "split_last_chunk_mut"
                        | "binary_search_by"
                        | "binary_search_by_key"
                        | "try_into"
                ))
            && let Some(res) = self.try_builtin_slice_or_array_method(
                slice_recv.clone(),
                method,
                ty_args,
                args,
                expected,
                span,
            )?
        {
            return Ok(res);
        }

        // Intercept `Vec::get(range)` / `Vec::get_mut(range)` before `Vec`'s inherent `usize` methods.
        if !skip_inherent_for_type_param
            && ty_args.is_empty()
            && args.len() == 1
            && matches!(
                method,
                "get" | "get_mut" | "get_unchecked" | "get_unchecked_mut"
            )
        {
            let vec_base = if let TypeKind::Ref { inner, .. } =
                self.sema.types.get(slice_recv.ty).clone()
                && self.sema.vec_elem_ty(inner).is_some()
            {
                Some((
                    HirExpr {
                        kind: HirExprKind::Unary {
                            op: UnaryOp::Deref,
                            expr: Box::new(slice_recv.clone()),
                        },
                        ty: inner,
                        span: recv_span,
                    },
                    self.sema.vec_elem_ty(inner).unwrap(),
                ))
            } else {
                self.sema
                    .vec_elem_ty(slice_recv.ty)
                    .map(|elem| (slice_recv.clone(), elem))
            };
            if let Some((vb, elem)) = vec_base {
                let want_mut = matches!(method, "get_mut" | "get_unchecked_mut");
                let sl_expr = self.make_vec_slice_expr(vb, elem, want_mut, span);
                if let Some(ranged) = self.try_slice_range_get(
                    sl_expr,
                    elem,
                    &args[0],
                    want_mut,
                    matches!(method, "get_unchecked" | "get_unchecked_mut"),
                    span,
                )? {
                    return Ok(ranged);
                }
            }
        }

        // 2. Built-in methods on integers and floats.
        let stripped_recv = self.auto_deref_all(hrecv.clone());
        let prefer_ref_trait_over_prim = if matches!(method, "min" | "max" | "clamp")
            && matches!(self.sema.types.get(hrecv.ty), TypeKind::Ref { .. })
            && self.sema.types.is_int(stripped_recv.ty)
            && args.first().is_some_and(|a| {
                matches!(
                    a.kind,
                    ExprKind::Unary {
                        op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                        ..
                    }
                ) || self
                    .quick_infer_expr_ty(a)
                    .is_some_and(|t| matches!(self.sema.types.get(t), TypeKind::Ref { .. }))
            }) {
            true
        } else if !self.sema.subst_stack.is_empty()
            && args.len() == 1
            && (self.sema.types.is_int(stripped_recv.ty)
                || self.sema.types.is_float(stripped_recv.ty))
            && let Some(a0_ty) = self.quick_infer_expr_ty(&args[0])
            && self.sema.types.deref_inner(a0_ty) == Some(stripped_recv.ty)
            && !self
                .sema
                .get_inherent_method(stripped_recv.ty, method)
                .is_some_and(|fid| {
                    self.sema.fn_sigs[fid.0 as usize]
                        .params
                        .get(1)
                        .is_some_and(|&p1| matches!(self.sema.types.get(p1), TypeKind::Ref { .. }))
                })
            && {
                let in_scope = self.traits_in_scope_for_method(method);
                self.find_ref_aware_trait_method(stripped_recv.ty, method, a0_ty, true, None)
                    .is_some()
                    || self
                        .ty_trait_bound_hints
                        .get(&stripped_recv.ty)
                        .cloned()
                        .is_some_and(|hs| {
                            hs.iter().any(|(btid, bargs)| {
                                self.sema
                                    .find_trait_impl_method_ex(
                                        stripped_recv.ty,
                                        method,
                                        Some(*btid),
                                        bargs,
                                        true,
                                    )
                                    .is_some_and(|(_, _, fd, ..)| {
                                        matches!(
                                            fd.params.get(1),
                                            Some(FnParam::Typed { ty, .. })
                                                if matches!(ty.kind, TypeExprKind::Ref { .. })
                                        )
                                    })
                            })
                        })
                    || self
                        .find_in_scope_trait_method_ex(
                            stripped_recv.ty,
                            method,
                            &in_scope,
                            &[],
                            true,
                            None,
                        )
                        .is_some_and(|(_, _, fd, ..)| {
                            matches!(
                                fd.params.get(1),
                                Some(FnParam::Typed { ty, .. })
                                    if matches!(ty.kind, TypeExprKind::Ref { .. })
                            )
                        })
            }
        {
            true
        } else {
            false
        };
        if !skip_inherent_for_type_param
            && !prefer_ref_trait_over_prim
            && (ty_args.is_empty() || method == "to_int_unchecked")
            && let Some(res) = self.try_builtin_primitive_method(
                &stripped_recv,
                method,
                ty_args,
                args,
                expected,
                span,
            )?
        {
            return Ok(res);
        }

        // 3. Probe inherent, generic impl, and trait impl methods one auto-deref step at a time
        // so e.g. `impl Trait for &&&Foo` takes precedence over `impl Foo` on `&&&Foo`.
        let mut deref_candidates = vec![rty];
        let mut cur_ty = rty;
        while let TypeKind::Ref { inner, .. } | TypeKind::Ptr { inner, .. } =
            self.sema.types.get(cur_ty).clone()
        {
            if self.sema.types.is_unsized(inner) {
                break;
            }
            deref_candidates.push(inner);
            cur_ty = inner;
        }

        for &target_self in &deref_candidates {
            let skip_inh_for_target =
                skip_inherent_for_type_param || {
                    let target_base = self
                        .sema
                        .types
                        .deref_inner(target_self)
                        .unwrap_or(target_self);
                    [target_self, target_base].into_iter().any(|cand| {
                        self.assoc_ty_param_bounds.get(&cand).is_some_and(|btids| {
                            btids.iter().any(|btid| {
                                let trait_in_scope = self.sema.modules[self.mod_id]
                                    .traits
                                    .values()
                                    .any(|&t| t == *btid)
                                    || self.sema.traits[btid.0 as usize].mod_id == self.mod_id
                                    || self.sema.core_mod_id.is_some_and(|cm| {
                                        self.sema.traits[btid.0 as usize].mod_id == cm
                                    })
                                    || self.impl_trait_id.is_some_and(|itid| {
                                        self.sema.collect_supertraits(itid).contains(btid)
                                    });
                                trait_in_scope
                                    && self.sema.traits[btid.0 as usize].decl.items.iter().any(
                                        |it| {
                                            matches!(
                                                it,
                                                TraitItem::Fn(f)
                                                    if f.name == method
                                                        && matches!(
                                                            f.params.first(),
                                                            Some(FnParam::SelfParam { .. })
                                                        )
                                            )
                                        },
                                    )
                                    && (self.sema.type_implements_trait(target_self, *btid)
                                        || self.sema.type_implements_trait(target_base, *btid))
                            })
                        })
                    })
                };
            // Check inherent methods on `target_self`, and also `&self`/`&mut self` inherent
            // methods on `*target_self` (exact receiver match without extra auto-ref/auto-deref).
            let mut inh_targets = if skip_inh_for_target || prefer_ref_trait_over_prim {
                Vec::new()
            } else {
                vec![(target_self, false)]
            };
            if !skip_inh_for_target
                && !prefer_ref_trait_over_prim
                && let TypeKind::Ref { inner, .. } = self.sema.types.get(target_self).clone()
                && !matches!(self.sema.types.get(inner), TypeKind::DynTrait(_))
            {
                inh_targets.push((inner, true));
            }
            for &(inh_self, require_ref_self) in &inh_targets {
                if ty_args.is_empty()
                    && let Some(fid) = self.sema.get_inherent_method(inh_self, method)
                    && self.sema.is_inherent_method_visible(fid, self.mod_id)
                    && self.sema.fn_sigs[fid.0 as usize].self_param.is_some()
                {
                    let want_ref_ok = !require_ref_self
                        || self.sema.fn_sigs[fid.0 as usize]
                            .self_param
                            .is_some_and(|(wr, _)| wr);
                    if want_ref_ok {
                        self.sema.ensure_rpit_fn_checked(fid)?;
                        let sig = self.sema.fn_sigs[fid.0 as usize].clone();
                        // Inside a monomorphized generic function (`subst_stack` non-empty),
                        // a primitive integer inherent method like `u16::checked_mul(self, u16)`
                        // must not shadow an in-scope trait method like `ReadNumberHelper::checked_mul(&self, u32)`
                        // when the argument has a different concrete integer type.
                        if !self.sema.subst_stack.is_empty()
                            && self.sema.types.is_int(inh_self)
                            && args.len() == 1
                            && sig.params.len() == 2
                            && sig.params[1] == inh_self
                            && self.quick_infer_expr_ty(&args[0]).is_some_and(|a0_ty| {
                                a0_ty != inh_self
                                    && self.sema.types.is_int(a0_ty)
                                    && self
                                        .sema
                                        .find_trait_impl_method(inh_self, method, None)
                                        .is_some()
                            })
                        {
                            continue;
                        }
                        let env_cap_var_name = |e: &HirExpr| -> Option<&str> {
                            let mut cur = e;
                            while let HirExprKind::Unary {
                                op: UnaryOp::Deref,
                                expr: inner,
                            } = &cur.kind
                            {
                                cur = inner;
                            }
                            if let HirExprKind::Field {
                                base, field_idx, ..
                            } = &cur.kind
                                && let Some(ce) = self.captured_env.as_ref()
                            {
                                let mut b = base.as_ref();
                                while let HirExprKind::Unary {
                                    op: UnaryOp::Deref,
                                    expr: inner,
                                } = &b.kind
                                {
                                    b = inner;
                                }
                                if matches!(b.kind, HirExprKind::Local(blid) if blid == ce.env_local)
                                {
                                    return ce
                                        .vars
                                        .iter()
                                        .find(|(_, cv)| cv.field_idx == *field_idx)
                                        .map(|(n, _)| n.as_str());
                                }
                            }
                            None
                        };
                        let recv_cap_name = env_cap_var_name(&hrecv);
                        let recv_tp_var = match &hrecv.kind {
                            HirExprKind::Local(lid) => self
                                .type_param_vars
                                .contains(&self.locals[lid.0 as usize].name),
                            _ => recv_cap_name.is_some_and(|n| self.type_param_vars.contains(n)),
                        };
                        let recv_is_concrete_non_tp_local =
                            (matches!(&hrecv.kind, HirExprKind::Local(_))
                                || recv_cap_name.is_some())
                                && !recv_tp_var;
                        let inh_self_is_tp = !recv_is_concrete_non_tp_local
                            && !self.sema.subst_stack.is_empty()
                            && (recv_tp_var
                                || self.sema.subst_stack.iter().any(|s| {
                                    s.types.iter().any(|(k, &v)| {
                                        k != "Self"
                                            && (v == inh_self
                                                || self.sema.types.deref_inner(v) == Some(inh_self))
                                    })
                                }));
                        let non_prim_tp_recv = recv_tp_var
                            || (!self.sema.types.is_numeric(inh_self)
                                && !matches!(
                                    self.sema.types.get(inh_self),
                                    TypeKind::Bool
                                        | TypeKind::Char
                                        | TypeKind::Unit
                                        | TypeKind::Str
                                        | TypeKind::Slice(_)
                                )
                                && !self.sema.is_string_ty(inh_self)
                                && self.sema.vec_elem_ty(inh_self).is_none());
                        if inh_self_is_tp
                            && non_prim_tp_recv
                            && self.ty_trait_bound_hints.get(&inh_self).is_some_and(|hs| {
                                hs.iter().any(|(btid, _)| {
                                    self.sema.traits[btid.0 as usize]
                                        .decl
                                        .items
                                        .iter()
                                        .any(|it| {
                                            matches!(
                                                it,
                                                TraitItem::Fn(f)
                                                    if f.name == method
                                                        && f.params.len() == args.len() + 1
                                                        && matches!(
                                                            f.params.first(),
                                                            Some(FnParam::SelfParam { .. })
                                                        )
                                            )
                                        })
                                        && self.sema.type_implements_trait(inh_self, *btid)
                                })
                            })
                        {
                            continue;
                        }
                        if inh_self_is_tp
                            && let Some(exp) = expected
                            && sig.ret != exp
                            && sig.ret != TY_NEVER
                            && let Some((_, impl_subst, fdecl, _, fn_mod, _)) =
                                self.sema.find_trait_impl_method(inh_self, method, None)
                        {
                            self.sema.push_subst(impl_subst);
                            let tret = match &fdecl.ret {
                                Some(rt) => self.sema.resolve_type(rt, fn_mod, Some(inh_self)).ok(),
                                None => Some(TY_UNIT),
                            };
                            self.sema.pop_subst();
                            if tret == Some(exp) {
                                continue;
                            }
                        }
                        if matches!(method, "as_ref" | "as_mut")
                            && args.is_empty()
                            && !self.sema.subst_stack.is_empty()
                            && let Some(exp) = expected
                            && sig.ret != exp
                            && sig.ret != TY_NEVER
                            && let TypeKind::Ref {
                                inner: exp_inner, ..
                            } = *self.sema.types.get(exp)
                            && self.sema.subst_stack.iter().any(|s| {
                                s.types.iter().any(|(k, &v)| {
                                    k != "Self"
                                        && (v == target_self
                                            || v == inh_self
                                            || self.sema.types.deref_inner(v) == Some(inh_self))
                                })
                            })
                            && let Some(ar_tid) = self.sema.core_trait_id(
                                "convert",
                                if method == "as_mut" { "AsMut" } else { "AsRef" },
                            )
                            && (self
                                .sema
                                .find_trait_impl_method_with_trait_args(
                                    target_self,
                                    method,
                                    Some(ar_tid),
                                    &[exp_inner],
                                )
                                .is_some()
                                || self
                                    .sema
                                    .find_trait_impl_method_with_trait_args(
                                        inh_self,
                                        method,
                                        Some(ar_tid),
                                        &[exp_inner],
                                    )
                                    .is_some())
                        {
                            continue;
                        }
                        if inh_self_is_tp && args.len() + 1 == sig.params.len() && !args.is_empty()
                        {
                            let mut skip_for_trait = false;
                            if args.len() == 1
                                && let Some(a0_ty) = self.quick_infer_expr_ty(&args[0])
                                && a0_ty != sig.params[1]
                                && self.sema.types.deref_inner(a0_ty) == Some(sig.params[1])
                                && self
                                    .find_ref_aware_trait_method(
                                        inh_self, method, a0_ty, true, None,
                                    )
                                    .is_some()
                            {
                                skip_for_trait = true;
                            }
                            if !skip_for_trait {
                                for (ai, arg) in args.iter().enumerate() {
                                    let Some(aty) = self.quick_infer_expr_ty(arg) else {
                                        continue;
                                    };
                                    let pty = sig.params[ai + 1];
                                    let same_deref = self.sema.types.deref_inner(aty).is_some()
                                        && self.sema.types.deref_inner(aty)
                                            == self.sema.types.deref_inner(pty);
                                    if aty != pty
                                        && !same_deref
                                        && self.sema.types.deref_inner(aty) != Some(pty)
                                    {
                                        let trait_matches = self
                                            .sema
                                            .find_trait_impl_method(inh_self, method, None)
                                            .is_some_and(|(_, impl_subst, fdecl, _, fn_mod, _)| {
                                                fdecl.params.len() == args.len() + 1
                                                    && match fdecl.params.get(ai + 1) {
                                                        Some(FnParam::Typed {
                                                            ty: pte, ..
                                                        }) => {
                                                            self.sema.push_subst(impl_subst);
                                                            let tpty = self
                                                                .sema
                                                                .resolve_type(
                                                                    pte,
                                                                    fn_mod,
                                                                    Some(inh_self),
                                                                )
                                                                .ok();
                                                            self.sema.pop_subst();
                                                            tpty == Some(aty)
                                                        }
                                                        _ => false,
                                                    }
                                            });
                                        if trait_matches {
                                            skip_for_trait = true;
                                            break;
                                        }
                                    }
                                }
                            }
                            if skip_for_trait {
                                continue;
                            }
                        }
                        let (want_ref, want_mut) = sig.self_param.unwrap();
                        if args.len() + 1 != sig.params.len() {
                            if inh_self_is_tp
                                && let Some((_, _, fdecl, ..)) =
                                    self.sema.find_trait_impl_method(inh_self, method, None)
                                && fdecl.params.len() == args.len() + 1
                            {
                                continue;
                            }
                            return Err(RustError::new(
                                Phase::Sema,
                                span,
                                format!(
                                    "method `{method}` expects {} arguments, found {}",
                                    sig.params.len() - 1,
                                    args.len()
                                ),
                            ));
                        }
                        let self_arg = self.coerce_self_receiver(
                            hrecv,
                            recv_span,
                            inh_self,
                            want_ref,
                            want_mut,
                            sig.params[0],
                        )?;
                        let saved_rfo = self.arg_future_output.take();
                        let saved_tok = self.try_ok_hint.take();
                        let saved_terr = self.try_err_hint.take();
                        let saved_csig = self.expected_closure_sig.take();
                        let hargs_res: Result<Vec<HirExpr>, RustError> = (|| {
                            let mut hargs = Vec::with_capacity(args.len() + 1);
                            hargs.push(self_arg);
                            for (a, &pt) in args.iter().zip(sig.params[1..].iter()) {
                                let ha = self.check_expr(a, Some(pt))?;
                                hargs.push(self.coerce_expr(ha, pt)?);
                            }
                            Ok(hargs)
                        })(
                        );
                        self.arg_future_output = saved_rfo;
                        self.try_ok_hint = saved_tok;
                        self.try_err_hint = saved_terr;
                        self.expected_closure_sig = saved_csig;
                        let hargs = hargs_res?;
                        return Ok(HirExpr {
                            kind: HirExprKind::CallDirect {
                                callee: fid,
                                args: hargs,
                            },
                            ty: sig.ret,
                            span,
                        });
                    }
                }

                if let Some((impl_idx, impl_subst, fdecl, fattrs, imp_mod, imp_file)) =
                    self.sema.find_generic_impl_method(inh_self, method)
                    && let Some(self_is_ref) = match fdecl.params.first() {
                        Some(FnParam::SelfParam { is_ref, .. }) => Some(*is_ref),
                        Some(FnParam::Typed {
                            pat:
                                Pat {
                                    kind: PatKind::Ident { name, .. },
                                    ..
                                },
                            ty: ste,
                            ..
                        }) if name == "self" => {
                            let resolved_self = self.try_resolve_under(
                                ste,
                                imp_mod,
                                Some(inh_self),
                                Some(&impl_subst),
                                &BTreeMap::new(),
                                &BTreeMap::new(),
                            );
                            match resolved_self {
                                Some(t) if t == inh_self => Some(false),
                                Some(t)
                                    if matches!(
                                        self.sema.types.get(t),
                                        TypeKind::Ref { inner, .. } if *inner == inh_self
                                    ) =>
                                {
                                    Some(true)
                                }
                                _ => None,
                            }
                        }
                        _ => None,
                    }
                {
                    let is_inaccessible = self.sema.generic_impls[impl_idx]
                        .block
                        .items
                        .iter()
                        .find(|it| matches!(&it.kind, ItemKind::Fn(fd) if fd.name == method))
                        .is_some_and(|it| {
                            !self.sema.is_vis_accessible(&it.vis, imp_mod, self.mod_id)
                        });
                    if is_inaccessible {
                        continue;
                    }
                    let want_ref_ok = !require_ref_self || self_is_ref;
                    if want_ref_ok
                        && matches!(method, "as_ref" | "as_mut")
                        && args.is_empty()
                        && !self.sema.subst_stack.is_empty()
                        && let Some(exp) = expected
                        && let TypeKind::Ref {
                            inner: exp_inner, ..
                        } = *self.sema.types.get(exp)
                        && self.sema.subst_stack.iter().any(|s| {
                            s.types.iter().any(|(k, &v)| {
                                k != "Self"
                                    && (v == target_self
                                        || v == inh_self
                                        || self.sema.types.deref_inner(v) == Some(inh_self))
                            })
                        })
                        && fdecl.ret.as_ref().is_none_or(|ret_te| {
                            self.try_resolve_under(
                                ret_te,
                                imp_mod,
                                Some(inh_self),
                                Some(&impl_subst),
                                &BTreeMap::new(),
                                &BTreeMap::new(),
                            ) != Some(exp)
                        })
                        && let Some(ar_tid) = self.sema.core_trait_id(
                            "convert",
                            if method == "as_mut" { "AsMut" } else { "AsRef" },
                        )
                        && (self
                            .sema
                            .find_trait_impl_method_with_trait_args(
                                target_self,
                                method,
                                Some(ar_tid),
                                &[exp_inner],
                            )
                            .is_some()
                            || self
                                .sema
                                .find_trait_impl_method_with_trait_args(
                                    inh_self,
                                    method,
                                    Some(ar_tid),
                                    &[exp_inner],
                                )
                                .is_some())
                    {
                        continue;
                    }
                    if want_ref_ok && fdecl.params.len() != args.len() + 1 && {
                        let mut has_matching_trait = false;
                        let mut probe = hrecv.ty;
                        for _ in 0..4 {
                            if self
                                .sema
                                .find_trait_impl_method(probe, method, None)
                                .is_some_and(|(_, _, tfdecl, ..)| {
                                    tfdecl.params.len() == args.len() + 1
                                })
                                || (!args.is_empty()
                                    && self.quick_infer_expr_ty(&args[0]).is_some_and(|a0| {
                                        self.sema
                                            .find_trait_impl_method_with_trait_args(
                                                probe,
                                                method,
                                                None,
                                                &[a0],
                                            )
                                            .is_some_and(|(_, _, tfdecl, ..)| {
                                                tfdecl.params.len() == args.len() + 1
                                            })
                                    }))
                            {
                                has_matching_trait = true;
                                break;
                            }
                            if let Some(inner) = self.sema.types.deref_inner(probe) {
                                probe = inner;
                            } else {
                                break;
                            }
                        }
                        if !has_matching_trait && probe != inh_self {
                            has_matching_trait = self
                                .sema
                                .find_trait_impl_method(inh_self, method, None)
                                .is_some_and(|(_, _, tfdecl, ..)| {
                                    tfdecl.params.len() == args.len() + 1
                                });
                        }
                        has_matching_trait
                    } {
                        continue;
                    }
                    let inh_expects_fn_mismatch = want_ref_ok
                        && !args.is_empty()
                        && fdecl.params.len() == args.len() + 1
                        && fdecl.params.iter().skip(1).zip(args.iter()).any(|(p, a)| {
                            let FnParam::Typed { ty: pte, .. } = p else {
                                return false;
                            };
                            let expects_fn = match &pte.kind {
                                TypeExprKind::ImplFn(_) => true,
                                TypeExprKind::Path { segs, args: pa }
                                    if segs.len() == 1 && pa.is_empty() =>
                                {
                                    fdecl.generics.iter().any(|gp| {
                                        matches!(
                                            gp,
                                            GenericParam::Type(__tp)
                                                if matches!(__tp.as_ref(), TypeGenericParam { name, fn_bound: Some(_), .. } if name == &segs[0]))
                                    })
                                }
                                _ => false,
                            };
                            if !expects_fn || super::super::ast_util::expr_is_closure_like(a) {
                                return false;
                            }
                            let Some(aty) = self.quick_infer_expr_ty(a) else {
                                return false;
                            };
                            let inner = self.sema.types.deref_inner(aty).unwrap_or(aty);
                            !matches!(
                                self.sema.types.get(inner),
                                TypeKind::FnPtr(_) | TypeKind::DynTrait(_)
                            ) && !self.sema.closures.contains_key(&inner)
                                && self.sema.core_trait_id("ops", "FnOnce").is_none_or(|ftid| {
                                    self.sema
                                        .find_trait_impl_method(inner, "call_once", Some(ftid))
                                        .is_none()
                                })
                        })
                        && self
                            .sema
                            .find_trait_impl_method(inh_self, method, None)
                            .is_some();
                    let tp_prefers_bound_trait = !self.sema.subst_stack.is_empty()
                        && {
                            let recv_cap_name = {
                                let mut cur = &hrecv;
                                while let HirExprKind::Unary {
                                    op: UnaryOp::Deref,
                                    expr: inner,
                                } = &cur.kind
                                {
                                    cur = inner;
                                }
                                if let HirExprKind::Field {
                                    base, field_idx, ..
                                } = &cur.kind
                                    && let Some(ce) = self.captured_env.as_ref()
                                {
                                    let mut b = base.as_ref();
                                    while let HirExprKind::Unary {
                                        op: UnaryOp::Deref,
                                        expr: inner,
                                    } = &b.kind
                                    {
                                        b = inner;
                                    }
                                    if matches!(b.kind, HirExprKind::Local(blid) if blid == ce.env_local)
                                    {
                                        ce.vars
                                            .iter()
                                            .find(|(_, cv)| cv.field_idx == *field_idx)
                                            .map(|(n, _)| n.as_str())
                                    } else {
                                        None
                                    }
                                } else {
                                    None
                                }
                            };
                            let recv_tp_var = match &hrecv.kind {
                                HirExprKind::Local(lid) => self
                                    .type_param_vars
                                    .contains(&self.locals[lid.0 as usize].name),
                                _ => {
                                    recv_cap_name.is_some_and(|n| self.type_param_vars.contains(n))
                                }
                            };
                            let recv_is_concrete_non_tp_local =
                                (matches!(&hrecv.kind, HirExprKind::Local(_))
                                    || recv_cap_name.is_some())
                                    && !recv_tp_var;
                            let inh_is_tp = !recv_is_concrete_non_tp_local
                                && (recv_tp_var
                                    || self.sema.subst_stack.iter().any(|s| {
                                        s.types.iter().any(|(k, &v)| {
                                            k != "Self"
                                                && (v == inh_self
                                                    || self.sema.types.deref_inner(v)
                                                        == Some(inh_self))
                                        })
                                    }));
                            let non_prim_ok = recv_tp_var
                                || (!self.sema.types.is_numeric(inh_self)
                                    && !matches!(
                                        self.sema.types.get(inh_self),
                                        TypeKind::Bool
                                            | TypeKind::Char
                                            | TypeKind::Unit
                                            | TypeKind::Str
                                            | TypeKind::Slice(_)
                                    )
                                    && !self.sema.is_string_ty(inh_self)
                                    && self.sema.vec_elem_ty(inh_self).is_none());
                            inh_is_tp
                                && non_prim_ok
                                && self.ty_trait_bound_hints.get(&inh_self).is_some_and(|hs| {
                                    hs.iter().any(|(btid, _)| {
                                        self.sema.traits[btid.0 as usize].decl.items.iter().any(
                                            |it| {
                                                matches!(
                                                    it,
                                                    TraitItem::Fn(f)
                                                        if f.name == method
                                                            && f.params.len() == args.len() + 1
                                                            && matches!(
                                                                f.params.first(),
                                                                Some(FnParam::SelfParam { .. })
                                                            )
                                                )
                                            },
                                        ) && self.sema.type_implements_trait(inh_self, *btid)
                                    })
                                })
                        };
                    if want_ref_ok && !inh_expects_fn_mismatch && !tp_prefers_bound_trait {
                        let impl_generics =
                            self.sema.generic_impls[impl_idx].block.generics.clone();
                        return self.call_generic_fn_or_method(
                            MonoFnKey::ImplMethod {
                                impl_idx,
                                method_name: String::from(method),
                            },
                            imp_mod,
                            imp_file,
                            Some(inh_self),
                            &impl_generics,
                            Some(&impl_subst),
                            &fdecl,
                            &fattrs,
                            ty_args,
                            Some((hrecv, recv_span)),
                            args,
                            expected,
                            span,
                        );
                    }
                }
            }

            // Arbitrary `self: Pin<&mut Self>` / `self: Pin<&Self>` / `self: Arc<Self>` /
            // `self: Rc<Self>` / `self: Box<Self>` / `self: &Arc<Self>` inherent or trait methods
            // (e.g. `pin-project-lite`'s `project`, `Future::poll`, `Semaphore::acquire_many_owned`).
            let arb_self_inner: Option<TypeId> = {
                let base_ty = self
                    .sema
                    .types
                    .deref_inner(target_self)
                    .unwrap_or(target_self);
                if let TypeKind::Struct(pin_st) = self.sema.types.get(base_ty).clone()
                    && pin_st.name.starts_with("Pin<")
                    && pin_st.fields.len() == 1
                {
                    self.sema.types.deref_inner(pin_st.fields[0].ty)
                } else if let Some(bi) = self.sema.box_inner_ty(base_ty) {
                    Some(bi)
                } else if let Some(ri) = self.sema.rc_inner_ty(base_ty) {
                    Some(ri)
                } else if let Some((gid, margs)) = self.sema.mono_type_origin.get(&base_ty)
                    && self.sema.generic_types[gid.0 as usize].name == "Arc"
                    && let Some(MonoArg::Type(ai)) = margs.first()
                {
                    Some(*ai)
                } else if !matches!(
                    self.sema.types.get(base_ty),
                    TypeKind::Ref { .. } | TypeKind::Ptr { .. }
                ) {
                    self.sema
                        .core_trait_id("ops", "Deref")
                        .and_then(|dtid| {
                            self.sema.resolve_assoc_type(base_ty, Some(dtid), "Target")
                        })
                        .filter(|&dt| dt != base_ty && !self.sema.types.is_unsized(dt))
                } else {
                    None
                }
            };
            if let Some(pin_inner) = arb_self_inner {
                if ty_args.is_empty()
                    && let Some(fid) =
                        self.sema
                            .get_inherent_method(pin_inner, method)
                            .or_else(|| {
                                let ftid = self.sema.core_future_trait_id()?;
                                self.sema
                                    .local_trait_impl_methods
                                    .get(&crate::rust::sema::LocalTraitMethodRef(
                                        pin_inner, ftid, method,
                                    ))
                                    .copied()
                            })
                {
                    self.sema.ensure_rpit_fn_checked(fid)?;
                    let sig = self.sema.fn_sigs[fid.0 as usize].clone();
                    let self_matches = sig.self_param.is_none()
                        && sig.params.len() == args.len() + 1
                        && (sig.params[0] == target_self
                            || self.sema.types.deref_inner(sig.params[0]) == Some(target_self)
                            || self.sema.types.deref_inner(target_self) == Some(sig.params[0]));
                    if self_matches {
                        let self_arg = if sig.params[0] == target_self {
                            hrecv
                        } else if let TypeKind::Ref { mutable, inner } =
                            self.sema.types.get(sig.params[0]).clone()
                            && inner == target_self
                        {
                            self.make_ref_expr(hrecv, mutable, sig.params[0], recv_span)
                        } else {
                            self.coerce_expr(hrecv, sig.params[0])?
                        };
                        let saved_rfo = self.arg_future_output.take();
                        let saved_tok = self.try_ok_hint.take();
                        let saved_terr = self.try_err_hint.take();
                        let saved_csig = self.expected_closure_sig.take();
                        let hargs_res: Result<Vec<HirExpr>, RustError> = (|| {
                            let mut hargs = Vec::with_capacity(args.len() + 1);
                            hargs.push(self_arg);
                            for (a, &pt) in args.iter().zip(sig.params[1..].iter()) {
                                let ha = self.check_expr(a, Some(pt))?;
                                hargs.push(self.coerce_expr(ha, pt)?);
                            }
                            Ok(hargs)
                        })(
                        );
                        self.arg_future_output = saved_rfo;
                        self.try_ok_hint = saved_tok;
                        self.try_err_hint = saved_terr;
                        self.expected_closure_sig = saved_csig;
                        let hargs = hargs_res?;
                        return Ok(HirExpr {
                            kind: HirExprKind::CallDirect {
                                callee: fid,
                                args: hargs,
                            },
                            ty: sig.ret,
                            span,
                        });
                    }
                }
                if let Some((impl_idx, impl_subst, fdecl, fattrs, imp_mod, imp_file)) =
                    self.sema.find_generic_impl_method(pin_inner, method)
                    && matches!(
                        fdecl.params.first(),
                        Some(FnParam::Typed { pat: Pat { kind: PatKind::Ident { name, .. }, .. }, .. })
                            if name == "self"
                    )
                {
                    let impl_generics = self.sema.generic_impls[impl_idx].block.generics.clone();
                    let self_arg = if let Some(FnParam::Typed { ty, .. }) = fdecl.params.first()
                        && let TypeExprKind::Ref { mutable, .. } = &ty.kind
                        && !matches!(self.sema.types.get(hrecv.ty), TypeKind::Ref { .. })
                    {
                        let rty = self.sema.types.intern_ref(*mutable, hrecv.ty);
                        self.make_ref_expr(hrecv, *mutable, rty, recv_span)
                    } else {
                        hrecv
                    };
                    return self.call_generic_fn_or_method(
                        MonoFnKey::ImplMethod {
                            impl_idx,
                            method_name: String::from(method),
                        },
                        imp_mod,
                        imp_file,
                        Some(pin_inner),
                        &impl_generics,
                        Some(&impl_subst),
                        &fdecl,
                        &fattrs,
                        ty_args,
                        Some((self_arg, recv_span)),
                        args,
                        expected,
                        span,
                    );
                }
                let local_arb_tr = {
                    let mut ltids: Vec<TraitId> = self.sema.local_scope_traits(self.mod_id);
                    if let Some(itid) = self.impl_trait_id {
                        for tid in self.sema.collect_supertraits(itid) {
                            if !ltids.contains(&tid) {
                                ltids.push(tid);
                            }
                        }
                    }
                    let mut local_cands = Vec::new();
                    for tid in ltids {
                        if let Some(m) = self.sema.find_trait_impl_method_ex(
                            pin_inner,
                            method,
                            Some(tid),
                            &[],
                            false,
                        ) && m.2.params.len() == args.len() + 1
                            && matches!(
                                m.2.params.first(),
                                Some(FnParam::Typed { pat: Pat { kind: PatKind::Ident { name, .. }, .. }, .. })
                                    if name == "self"
                            )
                        {
                            local_cands.push(m);
                        }
                    }
                    if local_cands.len() > 1 && !args.is_empty() {
                        let arg_tys: Vec<Option<TypeId>> =
                            args.iter().map(|a| self.quick_infer_expr_ty(a)).collect();
                        if arg_tys.iter().any(Option::is_some) {
                            let arg_matched: Vec<_> = local_cands
                                .iter()
                                .filter(|(_, imp_subst, fdecl, _, fn_mod, _)| {
                                    fdecl.params.iter().skip(1).zip(arg_tys.iter()).all(
                                        |(fp, aty_opt)| {
                                            let (FnParam::Typed { ty: pte, .. }, Some(aty)) =
                                                (fp, *aty_opt)
                                            else {
                                                return true;
                                            };
                                            let Some(rpty) = self.try_resolve_under(
                                                pte,
                                                *fn_mod,
                                                Some(pin_inner),
                                                Some(imp_subst),
                                                &BTreeMap::new(),
                                                &BTreeMap::new(),
                                            ) else {
                                                return true;
                                            };
                                            if rpty == aty {
                                                return true;
                                            }
                                            match (
                                                self.sema.types.get(rpty),
                                                self.sema.types.get(aty),
                                            ) {
                                                (
                                                    TypeKind::Ref {
                                                        mutable: rm,
                                                        inner: ri,
                                                    },
                                                    TypeKind::Ref {
                                                        mutable: am,
                                                        inner: ai,
                                                    },
                                                ) if !rm || *am => ri == ai,
                                                _ => false,
                                            }
                                        },
                                    )
                                })
                                .cloned()
                                .collect();
                            if !arg_matched.is_empty() {
                                local_cands = arg_matched;
                            }
                        }
                    }
                    if local_cands.len() > 1
                        && let Some(exp_ty) = expected
                    {
                        let ret_matched: Vec<_> = local_cands
                            .iter()
                            .filter(|(_, imp_subst, fdecl, _, fn_mod, _)| {
                                fdecl.ret.as_ref().is_some_and(|ret_te| {
                                    self.try_resolve_under(
                                        ret_te,
                                        *fn_mod,
                                        Some(pin_inner),
                                        Some(imp_subst),
                                        &BTreeMap::new(),
                                        &BTreeMap::new(),
                                    ) == Some(exp_ty)
                                })
                            })
                            .cloned()
                            .collect();
                        if !ret_matched.is_empty() {
                            local_cands = ret_matched;
                        }
                    }
                    if local_cands.len() > 1 {
                        let non_blanket: Vec<_> = local_cands
                            .iter()
                            .filter(|(imp_idx, ..)| {
                                let imp = &self.sema.trait_impls[*imp_idx];
                                imp.resolved_target.is_some()
                                    || !matches!(
                                        &imp.block.target.kind,
                                        TypeExprKind::Path { segs, args: pa }
                                            if segs.len() == 1 && pa.is_empty()
                                    )
                            })
                            .cloned()
                            .collect();
                        if !non_blanket.is_empty() {
                            local_cands = non_blanket;
                        }
                    }
                    local_cands.into_iter().next()
                };
                if let Some((impl_idx, impl_subst, fdecl, fattrs, fn_mod, fn_file)) = local_arb_tr
                    .or_else(|| {
                        self.sema
                            .find_trait_impl_method_ex(pin_inner, method, None, &[], false)
                    })
                    && matches!(
                        fdecl.params.first(),
                        Some(FnParam::Typed { pat: Pat { kind: PatKind::Ident { name, .. }, .. }, .. })
                            if name == "self"
                    )
                {
                    let impl_generics = self.sema.trait_impls[impl_idx].block.generics.clone();
                    let self_arg = if let Some(FnParam::Typed { ty, .. }) = fdecl.params.first()
                        && let TypeExprKind::Ref { mutable, .. } = &ty.kind
                        && !matches!(self.sema.types.get(hrecv.ty), TypeKind::Ref { .. })
                    {
                        let rty = self.sema.types.intern_ref(*mutable, hrecv.ty);
                        self.make_ref_expr(hrecv, *mutable, rty, recv_span)
                    } else {
                        hrecv
                    };
                    return self.call_generic_fn_or_method(
                        MonoFnKey::TraitMethod {
                            impl_idx,
                            method_name: String::from(method),
                        },
                        fn_mod,
                        fn_file,
                        Some(pin_inner),
                        &impl_generics,
                        Some(&impl_subst),
                        &fdecl,
                        &fattrs,
                        ty_args,
                        Some((self_arg, recv_span)),
                        args,
                        expected,
                        span,
                    );
                }
            }

            // Dynamic method dispatch on `&dyn Trait` / `&mut dyn Trait` (and inherent
            // `impl dyn Trait`) BEFORE general trait-impl search on `&mut dyn Trait`, so
            // `self.deref_mut().method()` dispatches through the vtable instead of re-entering
            // blanket `impl<R: DerefMut> Trait for R` infinitely.
            if let Some((dyn_recv, dyn_ty)) = self.peel_to_dyn_ref(hrecv.clone()) {
                if let Some(fid) = self.sema.get_inherent_method(dyn_ty, method) {
                    self.sema.ensure_rpit_fn_checked(fid)?;
                    let sig = self.sema.fn_sigs[fid.0 as usize].clone();
                    if sig.params.len() == args.len() + 1 {
                        let dyn_self_recv = if let TypeKind::Ptr { mutable, inner } =
                            *self.sema.types.get(dyn_recv.ty)
                            && inner == dyn_ty
                        {
                            let rspan = dyn_recv.span;
                            let ref_ty = self.sema.types.intern_ref(mutable, dyn_ty);
                            HirExpr {
                                kind: HirExprKind::Cast {
                                    expr: Box::new(dyn_recv),
                                },
                                ty: ref_ty,
                                span: rspan,
                            }
                        } else {
                            dyn_recv
                        };
                        let self_arg = self.coerce_expr(dyn_self_recv, sig.params[0])?;
                        let saved_rfo = self.arg_future_output.take();
                        let saved_tok = self.try_ok_hint.take();
                        let saved_terr = self.try_err_hint.take();
                        let saved_csig = self.expected_closure_sig.take();
                        let hargs_res: Result<Vec<HirExpr>, RustError> = (|| {
                            let mut hargs = Vec::with_capacity(args.len() + 1);
                            hargs.push(self_arg);
                            for (a, &pt) in args.iter().zip(sig.params[1..].iter()) {
                                let ha = self.check_expr(a, Some(pt))?;
                                hargs.push(self.coerce_expr(ha, pt)?);
                            }
                            Ok(hargs)
                        })(
                        );
                        self.arg_future_output = saved_rfo;
                        self.try_ok_hint = saved_tok;
                        self.try_err_hint = saved_terr;
                        self.expected_closure_sig = saved_csig;
                        let hargs = hargs_res?;
                        return Ok(HirExpr {
                            kind: HirExprKind::CallDirect {
                                callee: fid,
                                args: hargs,
                            },
                            ty: sig.ret,
                            span,
                        });
                    }
                }
                if let Some((imp_idx, imp_subst, fdecl, fattrs, fn_mod, fn_file)) =
                    self.sema.find_generic_impl_method(dyn_ty, method)
                    && matches!(fdecl.params.first(), Some(FnParam::SelfParam { .. }))
                {
                    let dyn_self_recv = if let TypeKind::Ptr { mutable, inner } =
                        *self.sema.types.get(dyn_recv.ty)
                        && inner == dyn_ty
                    {
                        let rspan = dyn_recv.span;
                        let ref_ty = self.sema.types.intern_ref(mutable, dyn_ty);
                        HirExpr {
                            kind: HirExprKind::Cast {
                                expr: Box::new(dyn_recv),
                            },
                            ty: ref_ty,
                            span: rspan,
                        }
                    } else {
                        dyn_recv
                    };
                    let impl_generics = self.sema.generic_impls[imp_idx].block.generics.clone();
                    return self.call_generic_fn_or_method(
                        MonoFnKey::ImplMethod {
                            impl_idx: imp_idx,
                            method_name: String::from(method),
                        },
                        fn_mod,
                        fn_file,
                        Some(dyn_ty),
                        &impl_generics,
                        Some(&imp_subst),
                        &fdecl,
                        &fattrs,
                        ty_args,
                        Some((dyn_self_recv, recv_span)),
                        args,
                        expected,
                        span,
                    );
                }
                let skip_dyn_for_outer_trait = {
                    let dyn_tid = match self.sema.types.get(dyn_ty) {
                        TypeKind::DynTrait(dt) => Some(TraitId(dt.trait_id as u32)),
                        _ => None,
                    };
                    let outer_cand = self
                        .sema
                        .types
                        .deref_inner(hrecv.ty)
                        .filter(|&inner| {
                            matches!(
                                self.sema.types.get(inner),
                                TypeKind::Ref { inner: d, .. } if *d == dyn_ty
                            )
                        })
                        .unwrap_or(hrecv.ty);
                    let cand_tids: Vec<TraitId> = self
                        .sema
                        .local_scope_traits(self.mod_id)
                        .into_iter()
                        .chain(
                            self.impl_trait_id
                                .into_iter()
                                .flat_map(|itid| self.sema.collect_supertraits(itid)),
                        )
                        .collect();
                    outer_cand != dyn_ty
                        && cand_tids.into_iter().any(|tid| {
                            Some(tid) != dyn_tid
                                && self
                                    .sema
                                    .find_trait_impl_method_ex(
                                        outer_cand,
                                        method,
                                        Some(tid),
                                        &[],
                                        true,
                                    )
                                    .is_some_and(|(idx, _, fdecl, ..)| {
                                        fdecl.params.len() == args.len() + 1
                                            && !matches!(
                                                &self.sema.trait_impls[idx].block.target.kind,
                                                TypeExprKind::Path { segs, args: pa }
                                                    if segs.len() == 1 && pa.is_empty()
                                            )
                                    })
                        })
                };
                if !skip_dyn_for_outer_trait
                    && let Some(res) = self.try_emit_dyn_method_call(
                        &hrecv, dyn_recv, dyn_ty, None, method, args, span,
                    )?
                {
                    return Ok(res);
                }
            }

            if let Some(res) = self.try_dispatch_trait_method_for_target(
                &hrecv,
                &stripped_recv,
                recv_span,
                target_self,
                method,
                ty_args,
                args,
                expected,
                skip_inherent_for_type_param,
                prefer_ref_trait_over_prim,
                span,
            )? {
                return Ok(res);
            }
        }

        // 5a. Built-in `.into()` via `From<Self>` before `Deref` auto-forwarding so
        // container conversions like `OsString::into() -> PathBuf` match the outer type first.
        if method == "into" && args.is_empty() && ty_args.is_empty() {
            let mut stripped_for_into = hrecv.clone();
            while let TypeKind::Ref { inner, .. } =
                self.sema.types.get(stripped_for_into.ty).clone()
            {
                if self.sema.types.is_unsized(inner) {
                    break;
                }
                stripped_for_into = HirExpr {
                    kind: HirExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: Box::new(stripped_for_into),
                    },
                    ty: inner,
                    span: recv_span,
                };
            }
            let into_expected = expected.or_else(|| {
                self.solved_hint(self.current_expr_key)
                    .filter(|h| h.span == span)
                    .and_then(|h| h.expected_ty.or_else(|| h.generic_types.get("U").copied()))
            });
            if let Some(res) =
                self.try_emit_into_expr(&hrecv, &stripped_for_into, into_expected, span)?
            {
                return Ok(res);
            }
            if expected.is_none()
                && let Some((ep_mod, ep_te, _)) = self.expected_partial_ty.clone().or_else(|| {
                    self.is_inferring_ret
                        .then(|| self.partial_rpit_ret.clone())
                        .flatten()
                })
                && let TypeExprKind::Path { segs, .. } = &ep_te.kind
                && let Some(raw_gid) = self.sema.resolve_generic_type_path(segs, ep_mod)
                && let Some(from_tid) = self.sema.core_trait_id("convert", "From")
            {
                let eff_gid = self.unwrap_generic_type_alias(raw_gid);
                self.sema.sync_trait_impl_index();
                let from_idxs = self
                    .sema
                    .trait_impls_by_trait
                    .get(&from_tid)
                    .cloned()
                    .unwrap_or_default();
                let mut inferred_target: Option<TypeId> = None;
                for &cand_src in &[hrecv.ty, stripped_for_into.ty] {
                    if inferred_target.is_some() {
                        break;
                    }
                    for &idx in &from_idxs {
                        let (imp_mod, imp_gens, imp_target, imp_targs) = {
                            let imp = &self.sema.trait_impls[idx];
                            (
                                imp.mod_id,
                                imp.block.generics.clone(),
                                imp.block.target.clone(),
                                imp.block
                                    .trait_path
                                    .as_ref()
                                    .map_or_else(Vec::new, |(_, a)| a.clone()),
                            )
                        };
                        let TypeExprKind::Path { segs: tsegs, .. } = &imp_target.kind else {
                            continue;
                        };
                        if !self
                            .sema
                            .resolve_generic_type_path(tsegs, imp_mod)
                            .is_some_and(|g| self.unwrap_generic_type_alias(g) == eff_gid)
                        {
                            continue;
                        }
                        let Some(GenericArg::Type(arg_te)) = imp_targs.first() else {
                            continue;
                        };
                        let mut inf_t = BTreeMap::new();
                        let mut inf_c = BTreeMap::new();
                        self.sema.unify_type_expr(
                            arg_te, cand_src, &imp_gens, &mut inf_t, &mut inf_c, imp_mod, None,
                        );
                        if let Some(resolved_arg) =
                            self.try_resolve_under(arg_te, imp_mod, None, None, &inf_t, &inf_c)
                            && resolved_arg == cand_src
                            && let Some(resolved_target) = self.try_resolve_under(
                                &imp_target,
                                imp_mod,
                                None,
                                None,
                                &inf_t,
                                &inf_c,
                            )
                        {
                            inferred_target = Some(resolved_target);
                            break;
                        }
                    }
                }
                if let Some(target_ty) = inferred_target
                    && let Some(res) =
                        self.try_emit_into_expr(&hrecv, &stripped_for_into, Some(target_ty), span)?
                {
                    return Ok(res);
                }
            }
            if expected.is_none()
                && let Some(into_tid) = self.sema.core_trait_id("convert", "Into")
            {
                let mut bound_target: Option<TypeId> = None;
                for &cand in &[hrecv.ty, stripped_for_into.ty] {
                    if let Some(v) = self.ty_trait_bound_hints.get(&cand)
                        && let Some((_, bargs)) =
                            v.iter().find(|(t, a)| *t == into_tid && a.len() == 1)
                    {
                        bound_target = Some(bargs[0]);
                        break;
                    }
                }
                if let Some(target_ty) = bound_target
                    && let Some(res) =
                        self.try_emit_into_expr(&hrecv, &stripped_for_into, Some(target_ty), span)?
                {
                    return Ok(res);
                }
            }
            if expected.is_none()
                && matches!(
                    self.sema.types.get(stripped_for_into.ty),
                    TypeKind::Enum(et) if et.variants.is_empty()
                )
            {
                return Ok(stripped_for_into);
            }
        }
        // 5a2. Built-in `.try_into()` via `TryFrom<Self>::try_from` (e.g. `usize::try_into()`
        // or `TryInto::<i32>::try_into(self)`).
        if method == "try_into"
            && args.is_empty()
            && ty_args.len() <= 1
            && let Some(target_ok) = ty_args
                .first()
                .and_then(|ga| match ga {
                    GenericArg::Type(te) if !super::super::type_expr_has_infer(te) => {
                        self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                    }
                    _ => None,
                })
                .or_else(|| {
                    expected.and_then(|exp_ty| match self.sema.types.get(exp_ty) {
                        TypeKind::Enum(et) => et
                            .variants
                            .iter()
                            .find(|v| v.name == "Ok" && v.fields.len() == 1)
                            .map(|v| v.fields[0].ty),
                        _ => None,
                    })
                })
                .or(self.try_ok_hint)
                .or_else(|| {
                    self.solved_hint(self.current_expr_key)
                        .filter(|h| h.span == span)
                        .and_then(|h| {
                            h.generic_types
                                .get("U")
                                .or_else(|| h.generic_types.get("T"))
                                .copied()
                                .or_else(|| {
                                    h.expected_ty.and_then(|exp_ty| {
                                        match self.sema.types.get(exp_ty) {
                                            TypeKind::Enum(et) => et
                                                .variants
                                                .iter()
                                                .find(|v| v.name == "Ok" && v.fields.len() == 1)
                                                .map(|v| v.fields[0].ty),
                                            _ => None,
                                        }
                                    })
                                })
                        })
                })
        {
            let mut stripped_for_ti = hrecv.clone();
            while let TypeKind::Ref { inner, .. } = self.sema.types.get(stripped_for_ti.ty).clone()
            {
                if self.sema.types.is_unsized(inner) {
                    break;
                }
                stripped_for_ti = HirExpr {
                    kind: HirExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: Box::new(stripped_for_ti),
                    },
                    ty: inner,
                    span: recv_span,
                };
            }
            if let Some(tf_tid) = self.sema.core_trait_id("convert", "TryFrom")
                && let Some((autoref_mut, (impl_idx, impl_subst, fdecl, fattrs, fn_mod, fn_file))) =
                    self.sema
                        .find_trait_impl_method_with_trait_args(
                            target_ok,
                            "try_from",
                            Some(tf_tid),
                            &[hrecv.ty],
                        )
                        .map(|m| (None, m))
                        .or_else(|| {
                            if self.sema.type_needs_drop(stripped_for_ti.ty)
                                && stripped_for_ti.ty != hrecv.ty
                            {
                                None
                            } else {
                                self.sema
                                    .find_trait_impl_method_with_trait_args(
                                        target_ok,
                                        "try_from",
                                        Some(tf_tid),
                                        &[stripped_for_ti.ty],
                                    )
                                    .map(|m| (None, m))
                            }
                        })
                        .or_else(|| {
                            if matches!(self.sema.types.get(hrecv.ty), TypeKind::Ref { .. }) {
                                return None;
                            }
                            let imm = self.sema.types.intern_ref(false, hrecv.ty);
                            self.sema
                                .find_trait_impl_method_with_trait_args(
                                    target_ok,
                                    "try_from",
                                    Some(tf_tid),
                                    &[imm],
                                )
                                .map(|m| (Some(false), m))
                                .or_else(|| {
                                    let mutr = self.sema.types.intern_ref(true, hrecv.ty);
                                    self.sema
                                        .find_trait_impl_method_with_trait_args(
                                            target_ok,
                                            "try_from",
                                            Some(tf_tid),
                                            &[mutr],
                                        )
                                        .map(|m| (Some(true), m))
                                })
                        })
                && fdecl.params.len() == 1
                && let Ok(fid) = self.instantiate_trait_method_direct(
                    impl_idx, impl_subst, &fdecl, &fattrs, fn_mod, fn_file, target_ok, "try_from",
                    span,
                )
            {
                let sig = self.sema.fn_sigs[fid.0 as usize].clone();
                let arg_val = if let Some(is_mut) = autoref_mut {
                    let ref_ty = self.sema.types.intern_ref(is_mut, hrecv.ty);
                    let r_expr = HirExpr {
                        kind: HirExprKind::Unary {
                            op: if is_mut {
                                UnaryOp::AddrOfMut
                            } else {
                                UnaryOp::AddrOf
                            },
                            expr: Box::new(hrecv.clone()),
                        },
                        ty: ref_ty,
                        span: recv_span,
                    };
                    self.coerce_expr(r_expr, sig.params[0])?
                } else if sig.params[0] == hrecv.ty {
                    hrecv.clone()
                } else {
                    self.coerce_expr(stripped_for_ti, sig.params[0])?
                };
                return Ok(HirExpr {
                    kind: HirExprKind::CallDirect {
                        callee: fid,
                        args: vec![arg_val],
                    },
                    ty: sig.ret,
                    span,
                });
            }
        }

        // Try `.into()` before Deref auto-forwarding so owned types like `String` / `Vec<T>`
        // convert via `From<String>` / `From<Vec<T>>` instead of borrowing `&str` / `&[T]`.
        if method == "into"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(res) = self.try_emit_into_expr(&hrecv, &stripped_recv, expected, span)?
        {
            return Ok(res);
        }

        if method == "to_string"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(res) = self.emit_to_string_expr(stripped_recv.clone(), span)?
        {
            return Ok(res);
        }

        // 5b. Smart-pointer / container Deref auto-forwarding (`Box<T>`, `Rc<T>`, `Arc<T>`, `Vec<T>`, `String`).
        if deref_depth < 12 {
            let mut base_recv = hrecv.clone();
            let mut is_mut_ref = self.hir_place_is_mutable(&base_recv);
            while let TypeKind::Ref { mutable, inner } = self.sema.types.get(base_recv.ty).clone() {
                if self.sema.types.is_unsized(inner) {
                    break;
                }
                is_mut_ref &= mutable;
                base_recv = HirExpr {
                    kind: HirExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: Box::new(base_recv),
                    },
                    ty: inner,
                    span: recv_span,
                };
            }
            if let Some(box_in) = self.sema.box_inner_ty(base_recv.ty) {
                let ptr_ty = self.sema.types.intern_ptr(true, box_in);
                let ptr_expr = HirExpr {
                    kind: HirExprKind::Field {
                        base: Box::new(base_recv),
                        field_idx: 0,
                        offset: 0,
                        is_packed: false,
                    },
                    ty: ptr_ty,
                    span: recv_span,
                };
                let derefed = if self.sema.types.is_unsized(box_in) {
                    let rref_ty = self.sema.types.intern_ref(is_mut_ref, box_in);
                    HirExpr {
                        kind: HirExprKind::Cast {
                            expr: Box::new(ptr_expr),
                        },
                        ty: rref_ty,
                        span: recv_span,
                    }
                } else {
                    HirExpr {
                        kind: HirExprKind::Unary {
                            op: UnaryOp::Deref,
                            expr: Box::new(ptr_expr),
                        },
                        ty: box_in,
                        span: recv_span,
                    }
                };
                return self.check_method_call_on_hir(
                    derefed,
                    recv_span,
                    method,
                    ty_args,
                    args,
                    expected,
                    span,
                    deref_depth + 1,
                );
            }
            if let Some(rc_in) = self.sema.rc_inner_ty(base_recv.ty)
                && let TypeKind::Struct(st) = self.sema.types.get(base_recv.ty).clone()
                && let Some(rc_ptr_f) = st.fields.first()
                && let Some(inner_box_ty) = self.sema.types.deref_inner(rc_ptr_f.ty)
                && let TypeKind::Struct(ib) = self.sema.types.get(inner_box_ty).clone()
                && let Some((val_idx, val_field)) = ib
                    .fields
                    .iter()
                    .enumerate()
                    .find(|(_, f)| f.name == "value")
            {
                let ptr_expr = HirExpr {
                    kind: HirExprKind::Field {
                        base: Box::new(base_recv),
                        field_idx: 0,
                        offset: 0,
                        is_packed: false,
                    },
                    ty: rc_ptr_f.ty,
                    span: recv_span,
                };
                let deref_box = HirExpr {
                    kind: HirExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: Box::new(ptr_expr),
                    },
                    ty: inner_box_ty,
                    span: recv_span,
                };
                let val_expr = HirExpr {
                    kind: HirExprKind::Field {
                        base: Box::new(deref_box),
                        field_idx: val_idx,
                        offset: val_field.offset,
                        is_packed: false,
                    },
                    ty: rc_in,
                    span: recv_span,
                };
                return self.check_method_call_on_hir(
                    val_expr,
                    recv_span,
                    method,
                    ty_args,
                    args,
                    expected,
                    span,
                    deref_depth + 1,
                );
            }
            if let Some(elem) = self.sema.vec_elem_ty(base_recv.ty) {
                let sl = self.make_vec_slice_expr(base_recv, elem, is_mut_ref, recv_span);
                return self.check_method_call_on_hir(
                    sl,
                    recv_span,
                    method,
                    ty_args,
                    args,
                    expected,
                    span,
                    deref_depth + 1,
                );
            }
            if self.sema.is_string_ty(base_recv.ty) {
                let sref = if is_mut_ref && self.method_needs_mut_self(TY_STR, method) {
                    self.make_string_mut_str_expr(base_recv, recv_span)
                } else {
                    self.make_string_str_expr(base_recv, recv_span)
                };
                return self.check_method_call_on_hir(
                    sref,
                    recv_span,
                    method,
                    ty_args,
                    args,
                    expected,
                    span,
                    deref_depth + 1,
                );
            }
            let want_mut_deref =
                if is_mut_ref && let Some(deref_target) = self.peek_deref_target_ty(base_recv.ty) {
                    self.method_needs_mut_self(deref_target, method)
                } else {
                    false
                };
            if let Some((dref_call, target_ty)) =
                self.try_call_deref_trait(base_recv, want_mut_deref, recv_span)?
            {
                let derefed = if self.sema.types.is_unsized(target_ty) {
                    dref_call
                } else {
                    HirExpr {
                        kind: HirExprKind::Unary {
                            op: UnaryOp::Deref,
                            expr: Box::new(dref_call),
                        },
                        ty: target_ty,
                        span: recv_span,
                    }
                };
                return self.check_method_call_on_hir(
                    derefed,
                    recv_span,
                    method,
                    ty_args,
                    args,
                    expected,
                    span,
                    deref_depth + 1,
                );
            }
        }

        // 5c. Built-in `.to_string()`, `.to_owned()`, `.to_vec()`, `.into()`.
        if method == "to_string"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(res) = self.emit_to_string_expr(stripped_recv.clone(), span)?
        {
            return Ok(res);
        }
        if method == "to_owned" && args.is_empty() && ty_args.is_empty() {
            if self.sema.types.is_str_ref(stripped_recv.ty)
                && let Some(res) = self.emit_to_string_expr(stripped_recv.clone(), span)?
            {
                return Ok(res);
            }
            if let TypeKind::Ref {
                mutable: false,
                inner,
            } = *self.sema.types.get(hrecv.ty)
                && let TypeKind::Slice(elem) = *self.sema.types.get(inner)
                && self.sema.type_needs_drop(elem)
                && !self
                    .sema
                    .core_trait_id("clone", "Clone")
                    .is_some_and(|ctid| self.sema.type_implements_trait(elem, ctid))
            {
                return Ok(hrecv);
            }
            if let Some(res) = self.try_emit_slice_to_vec(hrecv.clone(), span)? {
                return Ok(res);
            }
            return self.check_method_call_on_hir(
                hrecv,
                recv_span,
                "clone",
                ty_args,
                args,
                expected,
                span,
                deref_depth + 1,
            );
        }
        if method == "to_vec"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(res) = self.try_emit_slice_to_vec(hrecv.clone(), span)?
        {
            return Ok(res);
        }
        if method == "into"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(res) = self.try_emit_into_expr(&hrecv, &stripped_recv, expected, span)?
        {
            return Ok(res);
        }

        // 6. Built-in `.clone()` fallback for Copy / `#[derive(Clone)]` value types.
        if method == "clone" && args.is_empty() && ty_args.is_empty() {
            if !self.sema.type_needs_drop(stripped_recv.ty) {
                return Ok(self.materialize_copy_clone(stripped_recv, span));
            }
            return self.emit_structural_clone(hrecv, stripped_recv, span);
        }

        Err(RustError::new(
            Phase::Sema,
            span,
            format!(
                "no method named `{method}` found for type `{}`",
                self.sema.types.type_name(rty)
            ),
        ))
    }
}
