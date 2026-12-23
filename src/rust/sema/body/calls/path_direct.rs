//! Direct concrete/generic function calls and concrete/turbofished/projected associated-function calls.

use super::*;

impl<'a> BodyChecker<'a> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_check_direct_path_call(
        &mut self,
        segs: &[String],
        parent_ty_args: &[GenericArg],
        ty_args: &[GenericArg],
        callee_span: Span,
        args: &[Expr],
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<Option<HirExpr>, RustError> {
        // Associated function on a turbofished generic type: `Pair::<i32, f64>::new(1, 2.0)`.
        if segs.len() >= 2
            && !parent_ty_args.is_empty()
            && let Some(gid) = self
                .sema
                .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
        {
            let fn_name = segs.last().unwrap();
            let has_infer = parent_ty_args
                .iter()
                .any(|ga| matches!(ga, GenericArg::Type(t) if type_expr_has_infer(t)));
            if has_infer {
                let (eff_gid, prefilled) =
                    self.unwrap_generic_type_alias_with_args(gid, parent_ty_args, span)?;
                if let Some((imp_idx, imp, fdecl, fattrs)) = self
                    .sema
                    .find_generic_impl_for_type_template(eff_gid, fn_name)
                {
                    return self
                        .call_uninstantiated_assoc_fn(
                            imp_idx, &imp, &fdecl, &fattrs, &prefilled, ty_args, args, expected,
                            span,
                        )
                        .map(Some);
                }
                // Trait assoc fn on a turbofished generic type with `_`, e.g.
                // `ContextSpecific::<_>::decode(reader)?` where `expected` supplies
                // the concrete instantiation (possibly wrapped in `Result` / `Option`).
                let exp_target_ty = expected.and_then(|mut cur| {
                    for _ in 0..3 {
                        if self
                            .sema
                            .mono_type_origin
                            .get(&cur)
                            .is_some_and(|&(og, _)| og == eff_gid)
                        {
                            return Some(cur);
                        }
                        if let TypeKind::Enum(et) = self.sema.types.get(cur)
                            && let Some(v) = et.variants.iter().find(|v| {
                                matches!(v.name.as_str(), "Ok" | "Some") && v.fields.len() == 1
                            })
                        {
                            cur = v.fields[0].ty;
                            continue;
                        }
                        break;
                    }
                    None
                });
                if let Some(target_ty) = exp_target_ty
                    && let Some((impl_idx, imp_subst, fdecl, fattrs, imp_mod, imp_file)) =
                        self.sema.find_trait_impl_method(target_ty, fn_name, None)
                {
                    let impl_generics = self.sema.trait_impls[impl_idx].block.generics.clone();
                    return self
                        .call_generic_fn_or_method(
                            MonoFnKey::TraitMethod {
                                impl_idx,
                                method_name: fn_name.clone(),
                            },
                            imp_mod,
                            imp_file,
                            Some(target_ty),
                            &impl_generics,
                            Some(&imp_subst),
                            &fdecl,
                            &fattrs,
                            ty_args,
                            None,
                            args,
                            expected,
                            span,
                        )
                        .map(Some);
                }
                // Fallback for trait assoc calls on a turbofished type whose only `_`
                // appears under a raw pointer (e.g. `CFArray::<CFDictionary<CFString, *const _>>::wrap_under_create_rule`).
                fn fill_raw_ptr_infer(te: &TypeExpr) -> TypeExpr {
                    match &te.kind {
                        TypeExprKind::Ptr { mutable, inner }
                            if matches!(inner.kind, TypeExprKind::Infer) =>
                        {
                            TypeExpr {
                                kind: TypeExprKind::Ptr {
                                    mutable: *mutable,
                                    inner: Box::new(TypeExpr {
                                        kind: TypeExprKind::Path {
                                            segs: vec![String::from("u8")],
                                            args: ThinVec::new(),
                                        },
                                        span: inner.span,
                                    }),
                                },
                                span: te.span,
                            }
                        }
                        TypeExprKind::Path { segs, args } => TypeExpr {
                            kind: TypeExprKind::Path {
                                segs: segs.clone(),
                                args: args
                                    .iter()
                                    .map(|ga| match ga {
                                        GenericArg::Type(t) => {
                                            GenericArg::Type(fill_raw_ptr_infer(t))
                                        }
                                        other => other.clone(),
                                    })
                                    .collect(),
                            },
                            span: te.span,
                        },
                        TypeExprKind::Tuple(es) => TypeExpr {
                            kind: TypeExprKind::Tuple(es.iter().map(fill_raw_ptr_infer).collect()),
                            span: te.span,
                        },
                        TypeExprKind::Ref { mutable, inner } => TypeExpr {
                            kind: TypeExprKind::Ref {
                                mutable: *mutable,
                                inner: Box::new(fill_raw_ptr_infer(inner)),
                            },
                            span: te.span,
                        },
                        TypeExprKind::Ptr { mutable, inner } => TypeExpr {
                            kind: TypeExprKind::Ptr {
                                mutable: *mutable,
                                inner: Box::new(fill_raw_ptr_infer(inner)),
                            },
                            span: te.span,
                        },
                        _ => te.clone(),
                    }
                }
                let filled_args: Vec<GenericArg> = parent_ty_args
                    .iter()
                    .map(|ga| match ga {
                        GenericArg::Type(t) => GenericArg::Type(fill_raw_ptr_infer(t)),
                        other => other.clone(),
                    })
                    .collect();
                if !filled_args
                    .iter()
                    .any(|ga| matches!(ga, GenericArg::Type(t) if type_expr_has_infer(t)))
                    && let Ok(target_ty) = self.sema.instantiate_generic_type(
                        gid,
                        &filled_args,
                        self.mod_id,
                        self.self_ty,
                        callee_span,
                    )
                    && let Some((impl_idx, imp_subst, fdecl, fattrs, imp_mod, imp_file)) =
                        self.sema.find_trait_impl_method(target_ty, fn_name, None)
                {
                    let impl_generics = self.sema.trait_impls[impl_idx].block.generics.clone();
                    return self
                        .call_generic_fn_or_method(
                            MonoFnKey::TraitMethod {
                                impl_idx,
                                method_name: fn_name.clone(),
                            },
                            imp_mod,
                            imp_file,
                            Some(target_ty),
                            &impl_generics,
                            Some(&imp_subst),
                            &fdecl,
                            &fattrs,
                            ty_args,
                            None,
                            args,
                            expected,
                            span,
                        )
                        .map(Some);
                }
            } else {
                let target_ty = self.sema.instantiate_generic_type(
                    gid,
                    parent_ty_args,
                    self.mod_id,
                    self.self_ty,
                    callee_span,
                )?;
                if ty_args.is_empty()
                    && let Some(fid) = self.sema.get_inherent_method(target_ty, fn_name)
                {
                    return self.call_concrete_fn(fid, args, span).map(Some);
                }
                if let Some((impl_idx, impl_subst, fdecl, fattrs, imp_mod, imp_file)) =
                    self.sema.find_generic_impl_method(target_ty, fn_name)
                {
                    let impl_generics = self.sema.generic_impls[impl_idx].block.generics.clone();
                    return self
                        .call_generic_fn_or_method(
                            MonoFnKey::ImplMethod {
                                impl_idx,
                                method_name: fn_name.clone(),
                            },
                            imp_mod,
                            imp_file,
                            Some(target_ty),
                            &impl_generics,
                            Some(&impl_subst),
                            &fdecl,
                            &fattrs,
                            ty_args,
                            None,
                            args,
                            expected,
                            span,
                        )
                        .map(Some);
                }
                let mut found_turbo_trait = None;
                let has_untyped_closure_arg = args.iter().any(|a| {
                    matches!(
                        &a.kind,
                        ExprKind::Closure { params, .. }
                            if params
                                .iter()
                                .any(|p| p.ty.as_ref().is_none_or(type_expr_has_infer))
                    )
                });
                if !args.is_empty() && !has_untyped_closure_arg {
                    let mut arg_tys = Vec::with_capacity(args.len());
                    let mut all_ok = true;
                    for a in args {
                        if fn_name == "from"
                            && args.len() == 1
                            && matches!(&a.kind, ExprKind::Array(es) if es.is_empty())
                        {
                            all_ok = false;
                            break;
                        }
                        if let Ok(ha) = self.check_expr(a, None) {
                            arg_tys.push(ha.ty);
                        } else {
                            all_ok = false;
                            break;
                        }
                    }
                    if all_ok {
                        found_turbo_trait = self
                            .find_assoc_trait_method_by_args(target_ty, fn_name, &arg_tys, None)
                            .or_else(|| {
                                self.sema.find_trait_impl_method_with_trait_args(
                                    target_ty, fn_name, None, &arg_tys,
                                )
                            });
                    }
                }
                if found_turbo_trait.is_none() {
                    found_turbo_trait = self.sema.find_trait_impl_method(target_ty, fn_name, None);
                }
                if let Some((impl_idx, impl_subst, fdecl, fattrs, fn_mod, fn_file)) =
                    found_turbo_trait
                {
                    let impl_generics = self.sema.trait_impls[impl_idx].block.generics.clone();
                    return self
                        .call_generic_fn_or_method(
                            MonoFnKey::TraitMethod {
                                impl_idx,
                                method_name: fn_name.clone(),
                            },
                            fn_mod,
                            fn_file,
                            Some(target_ty),
                            &impl_generics,
                            Some(&impl_subst),
                            &fdecl,
                            &fattrs,
                            ty_args,
                            None,
                            args,
                            expected,
                            span,
                        )
                        .map(Some);
                }
            }
        }

        // Concrete free or associated function.
        if parent_ty_args.is_empty()
            && ty_args.is_empty()
            && let Some(fid) = self.sema.resolve_fn_path(segs, self.mod_id, self.self_ty)
        {
            let arity_ok = segs.len() < 2
                || self.sema.fn_sigs[fid.0 as usize].params.len() == args.len()
                || self
                    .sema
                    .resolve_type_path_or_assoc(&segs[..segs.len() - 1], self.mod_id, self.self_ty)
                    .and_then(|ct| {
                        self.sema
                            .find_trait_impl_method(ct, segs.last().unwrap(), None)
                    })
                    .is_none();
            if arity_ok {
                return self.call_concrete_fn(fid, args, span).map(Some);
            }
        }
        if parent_ty_args.is_empty()
            && ty_args.len() == 1
            && let Some(c_expr) = match &ty_args[0] {
                GenericArg::Const(e) => Some(e.clone()),
                GenericArg::Type(TypeExpr {
                    kind:
                        TypeExprKind::Path {
                            segs: csegs,
                            args: cargs,
                        },
                    span: csp,
                }) if cargs.is_empty() => Some(Expr {
                    kind: ExprKind::Path {
                        segs: csegs.clone(),
                        args: PathArgs::EMPTY,
                    },
                    span: *csp,
                }),
                _ => None,
            }
            && self
                .sema
                .resolve_generic_fn_path(segs, self.mod_id)
                .is_none()
            && let Some(fid) = self.sema.resolve_fn_path(segs, self.mod_id, self.self_ty)
            && self.sema.fn_sigs[fid.0 as usize].params.len() == args.len() + 1
        {
            let mut ext_args = args.to_vec();
            ext_args.push(c_expr);
            return self.call_concrete_fn(fid, &ext_args, span).map(Some);
        }

        // Generic free function: `foo::<i32>(x)` or `foo(x)`.
        if parent_ty_args.is_empty()
            && let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id)
        {
            let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
            if expected.is_none()
                && ty_args.is_empty()
                && args.is_empty()
                && tpl.decl.name == "empty"
                && tpl.decl.generics.len() == 1
                && let Some(item_ty) = self.rpit_iter_item
                && let Some(empty_gid) = self.sema.resolve_generic_type_path(
                    &[
                        String::new(),
                        String::from("core"),
                        String::from("iter"),
                        String::from("Empty"),
                    ],
                    self.mod_id,
                )
                && let Ok(empty_ty) = self.sema.instantiate_generic_type_mono(
                    empty_gid,
                    vec![MonoArg::Type(item_ty)],
                    span,
                )
            {
                return self
                    .call_generic_fn_or_method(
                        MonoFnKey::Free(gfid),
                        tpl.mod_id,
                        tpl.file,
                        None,
                        &[],
                        None,
                        &tpl.decl,
                        &tpl.attrs,
                        ty_args,
                        None,
                        args,
                        Some(empty_ty),
                        span,
                    )
                    .map(Some);
            }
            let eff_pending_targs;
            let pass_ty_args = if expected.is_none()
                && self.arg_future_output.is_none()
                && ty_args.is_empty()
                && args.is_empty()
                && tpl.decl.name == "pending"
                && tpl.decl.generics.len() == 1
            {
                eff_pending_targs = vec![GenericArg::Type(TypeExpr {
                    kind: TypeExprKind::Never,
                    span,
                })];
                &eff_pending_targs[..]
            } else {
                ty_args
            };
            let res = self.call_generic_fn_or_method(
                MonoFnKey::Free(gfid),
                tpl.mod_id,
                tpl.file,
                None,
                &[],
                None,
                &tpl.decl,
                &tpl.attrs,
                pass_ty_args,
                None,
                args,
                expected,
                span,
            );
            if res.is_err()
                && expected.is_none()
                && self.expected_closure_sig.is_none()
                && tpl.decl.name == "from_fn"
                && args.len() == 1
                && let Some(item_ty) = self.rpit_iter_item
                && let Some(opt_gid) = self.sema.core_option_gid()
                && let Ok(opt_ty) = self.sema.instantiate_generic_type_mono(
                    opt_gid,
                    vec![MonoArg::Type(item_ty)],
                    span,
                )
            {
                let saved_csig = self
                    .expected_closure_sig
                    .replace((Vec::new(), Some(opt_ty)));
                let retry = self.call_generic_fn_or_method(
                    MonoFnKey::Free(gfid),
                    tpl.mod_id,
                    tpl.file,
                    None,
                    &[],
                    None,
                    &tpl.decl,
                    &tpl.attrs,
                    pass_ty_args,
                    None,
                    args,
                    expected,
                    span,
                );
                self.expected_closure_sig = saved_csig;
                return retry.map(Some);
            }
            return res.map(Some);
        }

        // Associated function on a resolved concrete or projected associated type
        // (e.g. `Self::new(...)`, `Self::Bits::from_str_radix(...)`).
        // Skip prematurely locking a generic type whose parameters all have defaults
        // (e.g. `HeaderMap<T = HeaderValue>`) when `expected`/`try_ok_hint` requests a
        // different instantiation of the same generic type.
        let skip_defaulted_generic_parent = if segs.len() >= 2
            && parent_ty_args.is_empty()
            && let Some(raw_gid) = self
                .sema
                .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
            && !self.sema.generic_types[raw_gid.0 as usize]
                .generics
                .is_empty()
            && self.sema.generic_types[raw_gid.0 as usize]
                .generics
                .iter()
                .all(|gp| {
                    matches!(
                    gp,
                    GenericParam::Type(__tp) if matches!(__tp.as_ref(), TypeGenericParam {
                        default: Some(_),
                        ..
                    }))
                }) {
            let eff_g = self.unwrap_generic_type_alias(raw_gid);
            let hint_ty = expected.or(self.try_ok_hint);
            hint_ty.is_some_and(|ht| {
                let matches_g = |t: TypeId| {
                    self.sema
                        .mono_type_origin
                        .get(&t)
                        .is_some_and(|&(og, _)| self.unwrap_generic_type_alias(og) == eff_g)
                };
                if matches_g(ht) {
                    return true;
                }
                if let TypeKind::Enum(et) = self.sema.types.get(ht) {
                    return et.variants.iter().any(|v| {
                        matches!(v.name.as_str(), "Ok" | "Some")
                            && v.fields.len() == 1
                            && matches_g(v.fields[0].ty)
                    });
                }
                false
            })
        } else {
            false
        };
        if segs.len() >= 2
            && parent_ty_args.is_empty()
            && !skip_defaulted_generic_parent
            && let Some(parent_ty) = self.sema.resolve_type_path_or_assoc(
                &segs[..segs.len() - 1],
                self.mod_id,
                self.self_ty,
            )
        {
            let fn_name = segs.last().unwrap();
            if let TypeKind::DynTrait(dt) = self.sema.types.get(parent_ty).clone()
                && !args.is_empty()
            {
                let h0 = self.check_expr(&args[0], None)?;
                if let Some((dyn_recv, dyn_ty)) = self.peel_to_dyn_ref(h0.clone()) {
                    let mut dyn_res = self.try_emit_dyn_method_call(
                        &h0,
                        dyn_recv.clone(),
                        dyn_ty,
                        Some(TraitId(dt.trait_id as u32)),
                        fn_name,
                        &args[1..],
                        span,
                    )?;
                    if dyn_res.is_none() {
                        // Also allow supertrait methods (e.g. `T::is_terminal(self)` where
                        // `T = dyn StdinStream` and `StdinStream: IsTerminal`).
                        dyn_res = self.try_emit_dyn_method_call(
                            &h0,
                            dyn_recv,
                            dyn_ty,
                            None,
                            fn_name,
                            &args[1..],
                            span,
                        )?;
                    }
                    if let Some(res) = dyn_res {
                        return Ok(Some(res));
                    }
                }
            }
            // A generic type parameter `T` has no inherent methods; `T::method(...)`
            // must resolve exclusively against trait impls even after monomorphization.
            let is_type_param = segs.len() == 2 && self.sema.lookup_subst_type(&segs[0]).is_some();
            let is_str_trait_assoc = matches!(self.sema.types.get(parent_ty), TypeKind::Str)
                && self
                    .sema
                    .find_trait_impl_method(parent_ty, fn_name, None)
                    .is_some_and(|(_, _, fdecl, _, _, _)| {
                        !matches!(fdecl.params.first(), Some(FnParam::SelfParam { .. }))
                    });
            if !is_type_param
                && !is_str_trait_assoc
                && matches!(self.sema.types.get(parent_ty), TypeKind::Str)
                && !args.is_empty()
            {
                if matches!(
                    fn_name.as_str(),
                    "from_utf8"
                        | "from_utf8_mut"
                        | "from_utf8_unchecked"
                        | "from_utf8_unchecked_mut"
                ) && let Some(fid) = self.sema.resolve_fn_path(
                    &[
                        String::new(),
                        String::from("core"),
                        String::from("str"),
                        fn_name.clone(),
                    ],
                    self.mod_id,
                    self.self_ty,
                ) {
                    return self.call_concrete_fn(fid, args, span).map(Some);
                }
                let hrecv = self.check_expr(&args[0], None)?;
                let hrecv = if matches!(
                    fn_name.as_str(),
                    "eq" | "ne" | "partial_cmp" | "cmp" | "lt" | "le" | "gt" | "ge" | "hash"
                ) && let Ok(str_ref) = self.coerce_expr(hrecv.clone(), TY_STR_REF)
                {
                    HirExpr {
                        kind: HirExprKind::Unary {
                            op: UnaryOp::Deref,
                            expr: Box::new(str_ref),
                        },
                        ty: TY_STR,
                        span: args[0].span,
                    }
                } else {
                    hrecv
                };
                return self
                    .check_method_call_on_hir(
                        hrecv,
                        args[0].span,
                        fn_name,
                        ty_args,
                        &args[1..],
                        expected,
                        span,
                        0,
                    )
                    .map(Some);
            }
            if !is_type_param
                && (ty_args.is_empty() || fn_name == "to_int_unchecked")
                && !args.is_empty()
                && (self.sema.types.is_int(parent_ty) || self.sema.types.is_float(parent_ty))
                && Self::is_builtin_primitive_assoc_method(fn_name)
                && let Ok(hrecv) = self.check_expr(&args[0], Some(parent_ty))
                && let Ok(hrecv) = self.coerce_expr(hrecv, parent_ty)
                && let Some(res) = self.try_builtin_primitive_method(
                    &hrecv,
                    fn_name,
                    ty_args,
                    &args[1..],
                    expected,
                    span,
                )?
            {
                return Ok(Some(res));
            }
            if !is_type_param
                && ty_args.is_empty()
                && let Some(fid) = self.sema.get_inherent_method(parent_ty, fn_name)
                && (self.sema.fn_sigs[fid.0 as usize].params.len() == args.len()
                    || self
                        .sema
                        .find_trait_impl_method(parent_ty, fn_name, None)
                        .is_none())
            {
                return self.call_concrete_fn(fid, args, span).map(Some);
            }
            if !is_type_param
                && let Some((impl_idx, impl_subst, fdecl, fattrs, imp_mod, imp_file)) =
                    self.sema.find_generic_impl_method(parent_ty, fn_name)
                && (fdecl.params.len() == args.len()
                    || self
                        .sema
                        .find_trait_impl_method(parent_ty, fn_name, None)
                        .is_none())
            {
                let impl_generics = self.sema.generic_impls[impl_idx].block.generics.clone();
                return self
                    .call_generic_fn_or_method(
                        MonoFnKey::ImplMethod {
                            impl_idx,
                            method_name: fn_name.clone(),
                        },
                        imp_mod,
                        imp_file,
                        Some(parent_ty),
                        &impl_generics,
                        Some(&impl_subst),
                        &fdecl,
                        &fattrs,
                        ty_args,
                        None,
                        args,
                        expected,
                        span,
                    )
                    .map(Some);
            }
            let mut found_trait_m = None;
            let bound_tids: Vec<TraitId> = if is_type_param {
                self.type_param_trait_bounds
                    .get(&segs[0])
                    .cloned()
                    .unwrap_or_default()
            } else {
                Vec::new()
            };
            let has_untyped_closure_arg = args.iter().any(|a| {
                matches!(
                    &a.kind,
                    ExprKind::Closure { params, .. }
                        if params
                            .iter()
                            .any(|p| p.ty.as_ref().is_none_or(type_expr_has_infer))
                )
            });
            if !args.is_empty() && !has_untyped_closure_arg {
                let from_vec_hint = if fn_name == "from" && args.len() == 1 {
                    let is_vec_like = matches!(
                        &args[0].kind,
                        ExprKind::MethodCall(__mc)
                            if { let MethodCallExpr { method, args: ma, .. } = __mc.as_ref(); method == "to_vec" && ma.is_empty() })
                        || matches!(
                            &args[0].kind,
                            ExprKind::Block { block, .. }
                                if block.tail.as_deref().is_some_and(|t| {
                                    is_var_path(t, "__v")
                                        || is_var_path(t, "__vec_lit")
                                        || is_var_path(t, "__vec_buf")
                                })
                        )
                        || self.extract_unannotated_ctor_gid(&args[0]) == self.sema.core_vec_gid();
                    if is_vec_like
                        && let Some(from_tid) = self.sema.core_trait_id("convert", "From")
                        && let Some(vgid) = self.sema.core_vec_gid()
                    {
                        let mut uniq: Option<TypeId> = None;
                        let mut multi = false;
                        self.sema.sync_trait_impl_index();
                        let mut cand_idxs = Vec::new();
                        if let Some(v) = self.sema.trait_impls_by_trait_head.get(&(
                            from_tid,
                            crate::rust::sema::ImplTargetHead::Concrete(parent_ty),
                        )) {
                            cand_idxs.extend_from_slice(v);
                        }
                        if let Some(v) = self
                            .sema
                            .trait_impls_by_trait_head
                            .get(&(from_tid, crate::rust::sema::ImplTargetHead::Unresolved))
                        {
                            cand_idxs.extend_from_slice(v);
                        }
                        for imp_idx in cand_idxs {
                            let imp_ref = &self.sema.trait_impls[imp_idx];
                            let imp_rt = if let Some(rt) = imp_ref.resolved_target {
                                Some(rt)
                            } else if imp_ref.block.generics.is_empty() {
                                let te = imp_ref.block.target.clone();
                                let im = imp_ref.mod_id;
                                let saved = core::mem::take(&mut self.sema.subst_stack);
                                let r = self.sema.resolve_type(&te, im, None).ok();
                                self.sema.subst_stack = saved;
                                if let Some(rt) = r {
                                    self.sema.trait_impls[imp_idx].resolved_target = Some(rt);
                                }
                                r
                            } else {
                                None
                            };
                            if imp_rt != Some(parent_ty) {
                                continue;
                            }
                            let imp_mod = self.sema.trait_impls[imp_idx].mod_id;
                            let first_targ = self.sema.trait_impls[imp_idx]
                                .block
                                .trait_path
                                .as_ref()
                                .and_then(|(_, ta)| ta.first())
                                .cloned();
                            if let Some(GenericArg::Type(ate)) = first_targ
                                && let Ok(at) =
                                    self.sema.resolve_type(&ate, imp_mod, Some(parent_ty))
                                && self
                                    .sema
                                    .mono_type_origin
                                    .get(&at)
                                    .is_some_and(|(og, _)| *og == vgid)
                            {
                                if uniq.is_none() {
                                    uniq = Some(at);
                                } else if uniq != Some(at) {
                                    multi = true;
                                }
                            }
                        }
                        if !multi { uniq } else { None }
                    } else {
                        None
                    }
                } else {
                    None
                };
                let from_tuple_hint = if fn_name == "from"
                    && args.len() == 1
                    && let ExprKind::Tuple(es) = &args[0].kind
                    && !es.is_empty()
                    && es.iter().any(|e| {
                        is_untyped_int_expr(e)
                            || super::super::ast_util::is_untyped_float_expr(e)
                            || super::super::ast_util::expr_needs_inference_hint(e)
                            || self.expr_has_unbound_generic_ret(e)
                    })
                    && let Some(from_tid) = self.sema.core_trait_id("convert", "From")
                {
                    self.sema.sync_trait_impl_index();
                    let cands = self.sema.collect_trait_impl_candidates(from_tid, parent_ty);
                    let mut matched: Option<TypeId> = None;
                    let mut multi = false;
                    for imp_idx in cands {
                        let imp_mod = self.sema.trait_impls[imp_idx].mod_id;
                        let block = alloc::rc::Rc::clone(&self.sema.trait_impls[imp_idx].block);
                        let Some(GenericArg::Type(from_te)) = block
                            .trait_path
                            .as_ref()
                            .and_then(|(_, targs)| targs.first())
                        else {
                            continue;
                        };
                        if let Some(subst) = self.sema.match_impl_target(
                            &block.generics,
                            &block.target,
                            parent_ty,
                            imp_mod,
                        ) {
                            self.sema.push_subst(subst);
                            let resolved =
                                self.sema.resolve_type(from_te, imp_mod, Some(parent_ty));
                            self.sema.pop_subst();
                            if let Ok(from_ty) = resolved
                                && let TypeKind::Tuple(tt) = self.sema.types.get(from_ty).clone()
                                && tt.elems.len() == es.len()
                            {
                                let mut compat = true;
                                for (e, &et) in es.iter().zip(tt.elems.iter()) {
                                    if is_untyped_int_expr(e) {
                                        if !self.sema.types.is_int(et) {
                                            compat = false;
                                            break;
                                        }
                                    } else if super::super::ast_util::is_untyped_float_expr(e) {
                                        if !self.sema.types.is_float(et) {
                                            compat = false;
                                            break;
                                        }
                                    } else if let Some(qt) = self.quick_infer_expr_ty(e)
                                        && qt != et
                                    {
                                        compat = false;
                                        break;
                                    }
                                }
                                if compat {
                                    if matched.is_some_and(|m| m != from_ty) {
                                        multi = true;
                                        break;
                                    }
                                    matched = Some(from_ty);
                                }
                            }
                        }
                    }
                    if !multi { matched } else { None }
                } else {
                    None
                };
                let from_int_hint = if fn_name == "from"
                    && args.len() == 1
                    && is_untyped_int_expr(&args[0])
                    && !self.sema.types.is_int(parent_ty)
                    && let Some(from_tid) = self.sema.core_trait_id("convert", "From")
                {
                    self.sema.sync_trait_impl_index();
                    let cands = self.sema.collect_trait_impl_candidates(from_tid, parent_ty);
                    let mut matched: Option<TypeId> = None;
                    let mut multi = false;
                    for imp_idx in cands {
                        let imp_mod = self.sema.trait_impls[imp_idx].mod_id;
                        let block = alloc::rc::Rc::clone(&self.sema.trait_impls[imp_idx].block);
                        let Some(GenericArg::Type(from_te)) = block
                            .trait_path
                            .as_ref()
                            .and_then(|(_, targs)| targs.first())
                        else {
                            continue;
                        };
                        if let Some(subst) = self.sema.match_impl_target(
                            &block.generics,
                            &block.target,
                            parent_ty,
                            imp_mod,
                        ) {
                            self.sema.push_subst(subst);
                            let resolved =
                                self.sema.resolve_type(from_te, imp_mod, Some(parent_ty));
                            self.sema.pop_subst();
                            if let Ok(from_ty) = resolved
                                && self.sema.types.is_int(from_ty)
                            {
                                if matched.is_some_and(|m| m != from_ty) {
                                    multi = true;
                                    break;
                                }
                                matched = Some(from_ty);
                            }
                        }
                    }
                    if !multi { matched } else { None }
                } else {
                    None
                };
                let mut arg_tys = Vec::with_capacity(args.len());
                let mut all_ok = true;
                for a in args {
                    let arg_exp = if fn_name == "from"
                        && args.len() == 1
                        && is_untyped_int_expr(a)
                        && self.sema.types.is_int(parent_ty)
                    {
                        Some(parent_ty)
                    } else if from_int_hint.is_some() {
                        from_int_hint
                    } else if from_vec_hint.is_some() {
                        from_vec_hint
                    } else if from_tuple_hint.is_some() {
                        from_tuple_hint
                    } else {
                        None
                    };
                    if let Ok(ha) = self.check_expr(a, arg_exp) {
                        arg_tys.push(ha.ty);
                    } else {
                        all_ok = false;
                        break;
                    }
                }
                if all_ok {
                    if is_type_param
                        && let Some(bound_hints) = self
                            .sema
                            .subst_stack
                            .last()
                            .and_then(|s| s.trait_bound_args.get(&segs[0]))
                            .cloned()
                    {
                        if !arg_tys.is_empty() {
                            for (btid, btargs) in &bound_hints {
                                if found_trait_m.is_some() {
                                    break;
                                }
                                if btargs.as_slice() == arg_tys.as_slice() {
                                    found_trait_m =
                                        self.sema.find_trait_impl_method_with_trait_args(
                                            parent_ty,
                                            fn_name,
                                            Some(*btid),
                                            btargs,
                                        );
                                }
                            }
                            if found_trait_m.is_none() {
                                for (btid, _) in &bound_hints {
                                    if found_trait_m.is_some() {
                                        break;
                                    }
                                    found_trait_m = self.find_assoc_trait_method_by_args(
                                        parent_ty,
                                        fn_name,
                                        &arg_tys,
                                        Some(*btid),
                                    );
                                }
                            }
                        }
                        for (btid, btargs) in bound_hints {
                            if found_trait_m.is_some() {
                                break;
                            }
                            if !btargs.is_empty() {
                                found_trait_m = self.sema.find_trait_impl_method_with_trait_args(
                                    parent_ty,
                                    fn_name,
                                    Some(btid),
                                    &btargs,
                                );
                            }
                        }
                    }
                    for &btid in &bound_tids {
                        if found_trait_m.is_some() {
                            break;
                        }
                        found_trait_m = self.find_assoc_trait_method_by_args(
                            parent_ty,
                            fn_name,
                            &arg_tys,
                            Some(btid),
                        );
                    }
                    if found_trait_m.is_none()
                        && fn_name == "from_iter"
                        && arg_tys.len() == 1
                        && let Some(fi_tid) = self.sema.core_trait_id("iter", "FromIterator")
                        && let Some(ii_tid) = self.sema.core_trait_id("iter", "IntoIterator")
                        && let Some(item_ty) =
                            self.sema
                                .resolve_assoc_type(arg_tys[0], Some(ii_tid), "Item")
                    {
                        found_trait_m = self.sema.find_trait_impl_method_with_trait_args(
                            parent_ty,
                            fn_name,
                            Some(fi_tid),
                            &[item_ty],
                        );
                    }
                    if found_trait_m.is_none() && arg_tys.len() >= 2 {
                        let non_self_args = &arg_tys[1..];
                        found_trait_m = if non_self_args.len() == 1 {
                            self.find_ref_aware_trait_method(
                                parent_ty,
                                fn_name,
                                non_self_args[0],
                                false,
                                None,
                            )
                            .filter(|c| {
                                matches!(c.2.params.first(), Some(FnParam::SelfParam { .. }))
                            })
                        } else {
                            self.sema
                                .find_trait_impl_method_with_trait_args(
                                    parent_ty,
                                    fn_name,
                                    None,
                                    non_self_args,
                                )
                                .filter(|c| {
                                    matches!(c.2.params.first(), Some(FnParam::SelfParam { .. }))
                                })
                        };
                    }
                    if found_trait_m.is_none() {
                        let mut thints: Vec<(TraitId, Vec<TypeId>)> = self
                            .ty_trait_bound_hints
                            .get(&parent_ty)
                            .cloned()
                            .unwrap_or_default();
                        if let Some(shints) = self
                            .sema
                            .subst_stack
                            .last()
                            .and_then(|s| s.ty_trait_bound_args.get(&parent_ty))
                        {
                            for h in shints {
                                if !thints.contains(h) {
                                    thints.push(h.clone());
                                }
                            }
                        }
                        for (btid, bargs) in &thints {
                            if found_trait_m.is_some() {
                                break;
                            }
                            if !bargs.is_empty()
                                && let Some(m) = self.sema.find_trait_impl_method_with_trait_args(
                                    parent_ty,
                                    fn_name,
                                    Some(*btid),
                                    bargs,
                                )
                            {
                                let (m_subst, m_fdecl, m_mod) = (&m.1, &m.2, m.4);
                                let m_params: Vec<&TypeExpr> = m_fdecl
                                    .params
                                    .iter()
                                    .filter_map(|p| match p {
                                        FnParam::Typed { ty, .. } => Some(ty),
                                        FnParam::SelfParam { .. } => None,
                                    })
                                    .collect();
                                let params_ok = m_params.len() == arg_tys.len()
                                    && m_params.iter().zip(arg_tys.iter()).all(|(pte, &aty)| {
                                        self.try_resolve_under(
                                            pte,
                                            m_mod,
                                            Some(parent_ty),
                                            Some(m_subst),
                                            &BTreeMap::new(),
                                            &BTreeMap::new(),
                                        )
                                        .is_none_or(|pt| pt == aty)
                                    });
                                if params_ok {
                                    found_trait_m = Some(m);
                                    break;
                                }
                            }
                        }
                    }
                    let by_args_m = if found_trait_m.is_none() {
                        self.find_assoc_trait_method_by_args(parent_ty, fn_name, &arg_tys, None)
                    } else {
                        None
                    };
                    let by_args_complete =
                        by_args_m.as_ref().is_some_and(|(imp_idx, subst, ..)| {
                            self.sema.trait_impls[*imp_idx]
                                .block
                                .generics
                                .iter()
                                .all(|gp| match gp {
                                    GenericParam::Type(__tp) => {
                                        let TypeGenericParam { name, default, .. } = __tp.as_ref();
                                        subst.types.contains_key(name) || default.is_some()
                                    }
                                    GenericParam::Const(__cp) => {
                                        let ConstGenericParam { name, default, .. } = __cp.as_ref();
                                        subst.consts.contains_key(name) || default.is_some()
                                    }
                                })
                        });
                    if by_args_complete {
                        found_trait_m = by_args_m;
                    } else {
                        if found_trait_m.is_none()
                            && let Some(thints) = self.ty_trait_bound_hints.get(&parent_ty).cloned()
                        {
                            for (btid, bargs) in &thints {
                                if found_trait_m.is_some() {
                                    break;
                                }
                                if !bargs.is_empty() {
                                    if bargs.len() == 1
                                        && !arg_tys.is_empty()
                                        && bargs[0] != arg_tys[0]
                                        && let Some(m) =
                                            self.sema.find_trait_impl_method_with_trait_args(
                                                parent_ty,
                                                fn_name,
                                                Some(*btid),
                                                &[arg_tys[0]],
                                            )
                                    {
                                        found_trait_m = Some(m);
                                        break;
                                    }
                                    found_trait_m =
                                        self.sema.find_trait_impl_method_with_trait_args(
                                            parent_ty,
                                            fn_name,
                                            Some(*btid),
                                            bargs,
                                        );
                                }
                            }
                        }
                        if found_trait_m.is_none()
                            && segs.first().map(String::as_str) == Some("Self")
                            && let Some(self_hints) = self
                                .sema
                                .subst_stack
                                .last()
                                .and_then(|s| s.trait_bound_args.get("Self"))
                                .cloned()
                        {
                            for (btid, bargs) in &self_hints {
                                if !bargs.is_empty()
                                    && let Some(m) =
                                        self.sema.find_trait_impl_method_with_trait_args(
                                            parent_ty,
                                            fn_name,
                                            Some(*btid),
                                            bargs,
                                        )
                                {
                                    found_trait_m = Some(m);
                                    break;
                                }
                            }
                        }
                        if found_trait_m.is_none() {
                            found_trait_m = by_args_m;
                        }
                    }
                    if found_trait_m.is_none() {
                        found_trait_m = self.sema.find_trait_impl_method_with_trait_args(
                            parent_ty, fn_name, None, &arg_tys,
                        );
                    }
                }
            }
            if found_trait_m.is_none()
                && segs.first().map(String::as_str) == Some("Self")
                && let Some(self_hints) = self
                    .sema
                    .subst_stack
                    .last()
                    .and_then(|s| s.trait_bound_args.get("Self"))
                    .cloned()
            {
                for (btid, bargs) in &self_hints {
                    let found_m = if !bargs.is_empty() {
                        self.sema.find_trait_impl_method_with_trait_args(
                            parent_ty,
                            fn_name,
                            Some(*btid),
                            bargs,
                        )
                    } else {
                        self.sema
                            .find_trait_impl_method(parent_ty, fn_name, Some(*btid))
                    };
                    if let Some(m) = found_m {
                        found_trait_m = Some(m);
                        break;
                    }
                }
            }
            if found_trait_m.is_none()
                && let Some(thints) = self.ty_trait_bound_hints.get(&parent_ty).cloned()
            {
                for (btid, bargs) in &thints {
                    if !bargs.is_empty()
                        && let Some(m) = self.sema.find_trait_impl_method_with_trait_args(
                            parent_ty,
                            fn_name,
                            Some(*btid),
                            bargs,
                        )
                    {
                        found_trait_m = Some(m);
                        break;
                    }
                }
            }
            if found_trait_m.is_none() {
                let mut fallback_m = None;
                for &btid in &bound_tids {
                    if let Some(m) =
                        self.sema
                            .find_trait_impl_method(parent_ty, fn_name, Some(btid))
                    {
                        if m.2.params.len() == args.len() {
                            found_trait_m = Some(m);
                            break;
                        }
                        if fallback_m.is_none() {
                            fallback_m = Some(m);
                        }
                    }
                }
                if found_trait_m.is_none() {
                    found_trait_m = fallback_m;
                }
            }
            if found_trait_m.is_none() {
                let in_scope: Vec<TraitId> = self.sema.modules[self.mod_id]
                    .traits
                    .values()
                    .copied()
                    .collect();
                let mut fallback_m = None;
                for tid in in_scope {
                    if let Some(m) = self
                        .sema
                        .find_trait_impl_method(parent_ty, fn_name, Some(tid))
                    {
                        if m.2.params.len() == args.len() {
                            found_trait_m = Some(m);
                            break;
                        }
                        if fallback_m.is_none() {
                            fallback_m = Some(m);
                        }
                    }
                }
                if found_trait_m.is_none() {
                    found_trait_m = fallback_m;
                }
            }
            if found_trait_m.is_none() {
                found_trait_m = self.sema.find_trait_impl_method(parent_ty, fn_name, None);
            }
            if let Some((impl_idx, impl_subst, fdecl, fattrs, fn_mod, fn_file)) = found_trait_m {
                let impl_generics = self.sema.trait_impls[impl_idx].block.generics.clone();
                return self
                    .call_generic_fn_or_method(
                        MonoFnKey::TraitMethod {
                            impl_idx,
                            method_name: fn_name.clone(),
                        },
                        fn_mod,
                        fn_file,
                        Some(parent_ty),
                        &impl_generics,
                        Some(&impl_subst),
                        &fdecl,
                        &fattrs,
                        ty_args,
                        None,
                        args,
                        expected,
                        span,
                    )
                    .map(Some);
            }
        }
        Ok(None)
    }
}
