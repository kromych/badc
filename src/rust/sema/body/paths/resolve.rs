//! Method-as-fn-ref, tuple constructor synthesis, qualified paths, and const-val HIR lowering.

use super::*;

impl<'a> BodyChecker<'a> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn resolve_type_method_as_fn_ref(
        &mut self,
        concrete: TypeId,
        mname: &str,
        ty_args: &[GenericArg],
        expected: Option<TypeId>,
        prefer_trait: bool,
        bound_traits: &[TraitId],
        span: Span,
    ) -> Result<Option<HirExpr>, RustError> {
        let fn_hint = self
            .expected_closure_sig
            .as_ref()
            .map(|(ps, r)| (ps.clone(), *r))
            .or_else(|| {
                expected.and_then(|et| match self.sema.types.get(et) {
                    TypeKind::FnPtr(fp) => Some((fp.params.clone(), Some(fp.ret))),
                    _ => None,
                })
            });
        let try_trait = |this: &mut Self| -> Result<Option<HirExpr>, RustError> {
            let trait_arg_hint: Vec<TypeId> = fn_hint
                .as_ref()
                .map(|(ps, _)| ps.clone())
                .unwrap_or_default();
            // When `fn_hint` specifies concrete param/return types (e.g. `Ident::parse_any`
            // across multi-version `syn 1.0 / 2.0 / 3.0`), match against all trait impls on
            // `concrete` and prefer the impl whose resolved signature matches `fn_hint`.
            let mut found = None;
            if let Some(thints) = this.ty_trait_bound_hints.get(&concrete).cloned() {
                for (btid, bargs) in &thints {
                    if !bargs.is_empty()
                        && this.sema.traits[btid.0 as usize]
                            .decl
                            .items
                            .iter()
                            .any(|it| matches!(it, TraitItem::Fn(f) if f.name == mname))
                        && let Some(m) = this.sema.find_trait_impl_method_with_trait_args(
                            concrete,
                            mname,
                            Some(*btid),
                            bargs,
                        )
                    {
                        found = Some(m);
                        break;
                    }
                }
            }
            if found.is_none() && !bound_traits.is_empty() {
                for &btid in bound_traits {
                    if this.sema.traits[btid.0 as usize]
                        .decl
                        .items
                        .iter()
                        .any(|it| matches!(it, TraitItem::Fn(f) if f.name == mname))
                        && let Some(m) =
                            this.sema
                                .find_trait_impl_method(concrete, mname, Some(btid))
                    {
                        found = Some(m);
                        break;
                    }
                }
            }
            if found.is_none()
                && let Some((ref hint_ps, hint_r)) = fn_hint
                && !hint_ps.is_empty()
            {
                this.sema.sync_trait_impl_index();
                let mut cand_idxs = this
                    .sema
                    .trait_impl_concrete_methods
                    .get(&(concrete, String::from(mname)))
                    .cloned()
                    .unwrap_or_default();
                let (p0, p1, p2) = this
                    .sema
                    .trait_impl_method_index
                    .get(mname)
                    .cloned()
                    .unwrap_or_default();
                cand_idxs.extend(p0);
                cand_idxs.extend(p1);
                cand_idxs.extend(p2);
                let cur_crate = this.sema.modules[this.mod_id].crate_root;
                let mut scope_tids: Vec<TraitId> = Vec::new();
                let mut cm = Some(this.mod_id);
                while let Some(mid) = cm {
                    for &tid in this.sema.modules[mid].traits.values() {
                        if !scope_tids.contains(&tid) {
                            scope_tids.push(tid);
                        }
                    }
                    cm = this.sema.modules[mid].parent;
                }
                cand_idxs.sort_by_key(|&idx| {
                    let imp = &this.sema.trait_impls[idx];
                    if let Some(tid) = imp.trait_id {
                        if scope_tids.contains(&tid) {
                            0u8
                        } else if this.sema.modules[this.sema.traits[tid.0 as usize].mod_id]
                            .crate_root
                            == cur_crate
                        {
                            1u8
                        } else {
                            2u8
                        }
                    } else {
                        2u8
                    }
                });
                for idx in cand_idxs {
                    let (imp_gens, imp_target, imp_tid, imp_targs, imp_mod, resolved_t) = {
                        let imp = &this.sema.trait_impls[idx];
                        (
                            imp.block.generics.clone(),
                            imp.block.target.clone(),
                            imp.trait_id,
                            imp.block
                                .trait_path
                                .as_ref()
                                .map_or_else(Vec::new, |(_, a)| a.clone()),
                            imp.mod_id,
                            imp.resolved_target,
                        )
                    };
                    if let Some(rt) = resolved_t
                        && rt != concrete
                    {
                        continue;
                    }
                    let Some(subst) = this
                        .sema
                        .match_impl_target_with_trait_args(
                            &imp_gens,
                            &imp_target,
                            concrete,
                            imp_tid,
                            &imp_targs,
                            &[],
                            imp_mod,
                        )
                        .or_else(|| {
                            let hr = hint_r?;
                            if imp_targs.len() != 1 {
                                return None;
                            }
                            this.sema.match_impl_target_with_trait_args(
                                &imp_gens,
                                &imp_target,
                                concrete,
                                imp_tid,
                                &imp_targs,
                                &[hr],
                                imp_mod,
                            )
                        })
                    else {
                        continue;
                    };
                    if !this
                        .sema
                        .satisfies_subst_bounds(&subst, &imp_gens, imp_mod, 1)
                    {
                        continue;
                    }
                    let Some((fdecl, fattrs, fn_mod, fn_file)) = this
                        .sema
                        .lookup_trait_impl_or_default_method(&this.sema.trait_impls[idx], mname)
                    else {
                        continue;
                    };
                    if !fdecl.generics.is_empty() || fdecl.params.len() != hint_ps.len() {
                        continue;
                    }
                    let saved_s = core::mem::take(&mut this.sema.subst_stack);
                    this.sema.push_subst(subst.clone());
                    let mut sig_ok = true;
                    for (p, &hp) in fdecl.params.iter().zip(hint_ps.iter()) {
                        let resolved_p = match p {
                            FnParam::SelfParam { is_ref, is_mut, .. } => {
                                if *is_ref {
                                    Some(this.sema.types.intern_ref(*is_mut, concrete))
                                } else {
                                    Some(concrete)
                                }
                            }
                            FnParam::Typed { ty, .. } => {
                                this.sema.resolve_type(ty, fn_mod, Some(concrete)).ok()
                            }
                        };
                        if resolved_p != Some(hp) {
                            sig_ok = false;
                            break;
                        }
                    }
                    if sig_ok
                        && let Some(hr) = hint_r
                        && let Some(ref rt) = fdecl.ret
                        && this.sema.resolve_type(rt, fn_mod, Some(concrete)).ok() != Some(hr)
                    {
                        sig_ok = false;
                    }
                    this.sema.subst_stack = saved_s;
                    if sig_ok {
                        found = Some((idx, subst, fdecl, fattrs, fn_mod, fn_file));
                        break;
                    }
                }
            }
            if found.is_none() && !bound_traits.is_empty() {
                for &btid in bound_traits {
                    if this.sema.traits[btid.0 as usize]
                        .decl
                        .items
                        .iter()
                        .any(|it| matches!(it, TraitItem::Fn(f) if f.name == mname))
                        && let Some(m) =
                            this.sema
                                .find_trait_impl_method(concrete, mname, Some(btid))
                    {
                        found = Some(m);
                        break;
                    }
                }
            }
            if found.is_none() {
                let in_scope: Vec<TraitId> = this.sema.modules[this.mod_id]
                    .traits
                    .values()
                    .copied()
                    .collect();
                for tid in in_scope {
                    let cand = if !trait_arg_hint.is_empty() {
                        this.sema
                            .find_trait_impl_method_with_trait_args(
                                concrete,
                                mname,
                                Some(tid),
                                &trait_arg_hint,
                            )
                            .or_else(|| {
                                this.sema.find_trait_impl_method(concrete, mname, Some(tid))
                            })
                    } else {
                        this.sema.find_trait_impl_method(concrete, mname, Some(tid))
                    };
                    if let Some(m) = cand {
                        found = Some(m);
                        break;
                    }
                }
            }
            if found.is_none() {
                let my_crate = this.sema.modules[this.mod_id].crate_root;
                let same_crate_traits: Vec<TraitId> = (0..this.sema.traits.len())
                    .filter(|&ti| {
                        let tr = &this.sema.traits[ti];
                        this.sema.modules[tr.mod_id].crate_root == my_crate
                            && tr
                                .decl
                                .items
                                .iter()
                                .any(|it| matches!(it, TraitItem::Fn(f) if f.name == mname))
                    })
                    .map(|ti| TraitId(ti as u32))
                    .collect();
                for tid in same_crate_traits {
                    let cand = if !trait_arg_hint.is_empty() {
                        this.sema
                            .find_trait_impl_method_with_trait_args(
                                concrete,
                                mname,
                                Some(tid),
                                &trait_arg_hint,
                            )
                            .or_else(|| {
                                this.sema.find_trait_impl_method(concrete, mname, Some(tid))
                            })
                    } else {
                        this.sema.find_trait_impl_method(concrete, mname, Some(tid))
                    };
                    if let Some(m) = cand {
                        found = Some(m);
                        break;
                    }
                }
            }
            if found.is_none() {
                found = if !trait_arg_hint.is_empty() {
                    this.sema
                        .find_trait_impl_method_with_trait_args(
                            concrete,
                            mname,
                            None,
                            &trait_arg_hint,
                        )
                        .or_else(|| this.sema.find_trait_impl_method(concrete, mname, None))
                } else {
                    this.sema.find_trait_impl_method(concrete, mname, None)
                };
            }
            if let Some((impl_idx, mut impl_subst, fdecl, fattrs, fn_mod, fn_file)) = found {
                let mut ready = fdecl.generics.is_empty();
                if !ready {
                    let mut inf_t: BTreeMap<String, TypeId> = BTreeMap::new();
                    let mut inf_c: BTreeMap<String, (i128, TypeId)> = BTreeMap::new();
                    if !ty_args.is_empty() {
                        let _ = this.bind_explicit_generic_args(
                            &fdecl.generics,
                            ty_args,
                            &mut inf_t,
                            &mut inf_c,
                            fn_mod,
                            span,
                        );
                    }
                    if let Some((ref hint_ps, hint_r)) = fn_hint {
                        this.sema.push_subst(impl_subst.clone());
                        for (p, &hp) in fdecl.params.iter().zip(hint_ps.iter()) {
                            if let FnParam::Typed { ty: pte, .. } = p {
                                this.sema.unify_type_expr(
                                    pte,
                                    hp,
                                    &fdecl.generics,
                                    &mut inf_t,
                                    &mut inf_c,
                                    fn_mod,
                                    Some(concrete),
                                );
                            }
                        }
                        if let (Some(ret_te), Some(hr)) = (&fdecl.ret, hint_r) {
                            this.sema.unify_type_expr(
                                ret_te,
                                hr,
                                &fdecl.generics,
                                &mut inf_t,
                                &mut inf_c,
                                fn_mod,
                                Some(concrete),
                            );
                        }
                        this.sema.pop_subst();
                    }
                    if let Ok((sub, _)) = this.finalize_generic_bindings(
                        &fdecl.name,
                        &fdecl.generics,
                        &inf_t,
                        &inf_c,
                        fn_mod,
                        span,
                    ) {
                        for (k, v) in sub.types {
                            impl_subst.types.insert(k, v);
                        }
                        for (k, v) in sub.consts {
                            impl_subst.consts.insert(k, v);
                        }
                        ready = true;
                    }
                }
                if ready {
                    let fid = this.instantiate_trait_method_direct(
                        impl_idx, impl_subst, &fdecl, &fattrs, fn_mod, fn_file, concrete, mname,
                        span,
                    )?;
                    this.sema.ensure_rpit_fn_checked(fid)?;
                    let f = &this.sema.fn_sigs[fid.0 as usize];
                    let fp_ty = this.sema.types.intern_fn_ptr(FnPtrType {
                        params: f.params.clone(),
                        ret: f.ret,
                        is_c_abi: f.is_c_abi,
                        is_variadic: false,
                    });
                    return Ok(Some(HirExpr {
                        kind: HirExprKind::FnRef(fid),
                        ty: fp_ty,
                        span,
                    }));
                }
            }
            Ok(None)
        };
        if prefer_trait && let Some(res) = try_trait(self)? {
            return Ok(Some(res));
        }
        if ty_args.is_empty() && self.sema.types.is_int(concrete) {
            let builtin_sig: Option<(Vec<TypeId>, TypeId)> = match mname {
                "wrapping_add" | "wrapping_sub" | "wrapping_mul" | "wrapping_div"
                | "wrapping_rem" | "saturating_add" | "saturating_sub" | "saturating_mul"
                | "saturating_div" | "min" | "max" => Some((vec![concrete, concrete], concrete)),
                "rotate_left" | "rotate_right" | "unbounded_shl" | "unbounded_shr" => {
                    Some((vec![concrete, TY_U32], concrete))
                }
                "wrapping_neg" | "abs" | "swap_bytes" => Some((vec![concrete], concrete)),
                "count_ones" | "leading_zeros" | "trailing_zeros" => Some((vec![concrete], TY_U32)),
                "overflowing_add"
                | "overflowing_sub"
                | "overflowing_mul"
                | "overflowing_div"
                | "overflowing_rem"
                | "overflowing_div_euclid"
                | "overflowing_rem_euclid" => Some((
                    vec![concrete, concrete],
                    self.sema.types.intern_tuple(vec![concrete, TY_BOOL]),
                )),
                "overflowing_shl" | "overflowing_shr" => Some((
                    vec![concrete, TY_U32],
                    self.sema.types.intern_tuple(vec![concrete, TY_BOOL]),
                )),
                "overflowing_neg" => Some((
                    vec![concrete],
                    self.sema.types.intern_tuple(vec![concrete, TY_BOOL]),
                )),
                "to_le_bytes" | "to_be_bytes" | "to_ne_bytes" => {
                    let nb = self.sema.types.size_of(concrete);
                    Some((vec![concrete], self.sema.types.intern_array(TY_U8, nb)))
                }
                "checked_add" | "checked_sub" | "checked_mul" | "checked_div" | "checked_rem" => {
                    self.sema
                        .core_option_gid()
                        .and_then(|og| {
                            self.sema
                                .instantiate_generic_type_mono(
                                    og,
                                    vec![MonoArg::Type(concrete)],
                                    span,
                                )
                                .ok()
                        })
                        .map(|ot| (vec![concrete, concrete], ot))
                }
                _ => None,
            };
            if let Some((ps, ret_ty)) = builtin_sig {
                let fid = FnId(self.sema.fn_sigs.len() as u32);
                let wname = format!("__prim_fn_{}_{mname}_{}", concrete.0, fid.0);
                self.sema.fn_sigs.push(crate::rust::sema::FnSig {
                    name: wname.clone(),
                    link_name: format!("__rs_{wname}"),
                    is_exported: false,
                    is_c_abi: false,
                    is_inline: true,
                    is_always_inline: false,
                    is_noinline: false,
                    is_cold: false,
                    self_param: None,
                    params: ps.clone(),
                    ret: ret_ty,
                    rpit_sig: None,
                    is_rpit: false,
                    needs_rpit_body: false,
                });
                let mut fn_params = Vec::with_capacity(ps.len());
                let mut call_args = Vec::new();
                for idx in 0..ps.len() {
                    let pn = format!("__a{idx}");
                    fn_params.push(FnParam::Typed {
                        pat: Pat {
                            kind: PatKind::Ident {
                                is_mut: false,
                                by_ref: false,
                                name: pn.clone(),
                                subpat: None,
                            },
                            span,
                        },
                        ty: TypeExpr {
                            kind: TypeExprKind::Infer,
                            span,
                        },
                        span,
                    });
                    if idx > 0 {
                        call_args.push(Expr {
                            kind: ExprKind::Path {
                                segs: vec![pn],
                                args: PathArgs::EMPTY,
                            },
                            span,
                        });
                    }
                }
                let body_expr = Expr {
                    kind: ExprKind::MethodCall(Box::new(MethodCallExpr {
                        receiver: Box::new(Expr {
                            kind: ExprKind::Path {
                                segs: vec![String::from("__a0")],
                                args: PathArgs::EMPTY,
                            },
                            span,
                        }),
                        method: String::from(mname),
                        ty_args: Vec::new(),
                        args: call_args,
                    })),
                    span,
                };
                self.sema
                    .mono_worklist
                    .push_back(crate::rust::sema::PendingFn {
                        mod_id: self.mod_id,
                        file: self.file,
                        origin_file: None,
                        self_ty: None,
                        impl_trait_id: self.impl_trait_id,
                        fn_id: fid,
                        decl: FnDecl {
                            name: wname,
                            generics: Vec::new(),
                            where_assoc_bounds: Vec::new(),
                            where_trait_bounds: Vec::new(),
                            is_unsafe: false,
                            is_const: false,
                            abi: None,
                            params: fn_params,
                            is_variadic: false,
                            ret: None,
                            body: Some(alloc::rc::Rc::new(Block {
                                stmts: Vec::new(),
                                tail: Some(Box::new(body_expr)),
                                span,
                            })),
                            span,
                        },
                        subst: None,
                        enclosing_generics: Vec::new(),
                    });
                let fp_ty = self.sema.types.intern_fn_ptr(FnPtrType {
                    params: ps,
                    ret: ret_ty,
                    is_c_abi: false,
                    is_variadic: false,
                });
                return Ok(Some(HirExpr {
                    kind: HirExprKind::FnRef(fid),
                    ty: fp_ty,
                    span,
                }));
            }
        }
        if ty_args.is_empty()
            && let Some(fid) = self.sema.get_inherent_method(concrete, mname)
        {
            self.sema.ensure_rpit_fn_checked(fid)?;
            let f = &self.sema.fn_sigs[fid.0 as usize];
            let hint_ok = fn_hint.as_ref().is_none_or(|(ps, _)| {
                ps.is_empty()
                    || (ps.len() == f.params.len()
                        && if f.self_param.is_none() {
                            ps.iter().zip(f.params.iter()).all(|(&hp, &fp)| {
                                hp == fp
                                    || self.sema.types.deref_inner(hp) == Some(fp)
                                    || self.sema.types.deref_inner(fp) == Some(hp)
                            })
                        } else {
                            ps[0] == f.params[0]
                                || self.sema.types.deref_inner(ps[0]) == Some(concrete)
                        })
            });
            if hint_ok {
                let fp_ty = self.sema.types.intern_fn_ptr(FnPtrType {
                    params: f.params.clone(),
                    ret: f.ret,
                    is_c_abi: f.is_c_abi,
                    is_variadic: false,
                });
                return Ok(Some(HirExpr {
                    kind: HirExprKind::FnRef(fid),
                    ty: fp_ty,
                    span,
                }));
            }
        }
        if let Some((impl_idx, impl_subst, fdecl, fattrs, imp_mod, imp_file)) =
            self.sema.find_generic_impl_method(concrete, mname)
        {
            let impl_generics = self.sema.generic_impls[impl_idx].block.generics.clone();
            let mut full_subst = impl_subst.clone();
            let mut mono_args = Vec::with_capacity(impl_generics.len() + fdecl.generics.len());
            for gp in &impl_generics {
                match gp {
                    GenericParam::Type(__tp) => {
                        let TypeGenericParam { name, .. } = __tp.as_ref();
                        if let Some(&tid) = impl_subst.types.get(name) {
                            mono_args.push(MonoArg::Type(tid));
                        }
                    }
                    GenericParam::Const(__cp) => {
                        let ConstGenericParam { name, .. } = __cp.as_ref();
                        if let Some(&(val, _)) = impl_subst.consts.get(name) {
                            mono_args.push(MonoArg::Const(val));
                        }
                    }
                }
            }
            let self_compat = fn_hint.as_ref().is_none_or(|(ps, _)| {
                if ps.is_empty() {
                    return true;
                }
                if ps.len() != fdecl.params.len() {
                    return false;
                }
                match fdecl.params.first() {
                    Some(FnParam::SelfParam { is_ref: true, .. }) => {
                        self.sema.types.deref_inner(ps[0]) == Some(concrete)
                    }
                    Some(FnParam::SelfParam { is_ref: false, .. }) => ps[0] == concrete,
                    Some(FnParam::Typed { .. }) => {
                        self.sema.push_subst(impl_subst.clone());
                        let ok = fdecl.params.iter().zip(ps.iter()).all(|(p, &hp)| {
                            let FnParam::Typed { ty, .. } = p else {
                                return true;
                            };
                            if !fdecl.generics.is_empty() {
                                return true;
                            }
                            self.sema
                                .resolve_type(ty, imp_mod, Some(concrete))
                                .ok()
                                .is_none_or(|fp| {
                                    hp == fp
                                        || self.sema.types.deref_inner(hp) == Some(fp)
                                        || self.sema.types.deref_inner(fp) == Some(hp)
                                })
                        });
                        self.sema.pop_subst();
                        ok
                    }
                    _ => true,
                }
            });
            let mut fn_ready = self_compat;
            if fn_ready && !fdecl.generics.is_empty() {
                let mut inf_types = BTreeMap::new();
                let mut inf_consts = BTreeMap::new();
                if !ty_args.is_empty() {
                    self.bind_explicit_generic_args(
                        &fdecl.generics,
                        ty_args,
                        &mut inf_types,
                        &mut inf_consts,
                        imp_mod,
                        span,
                    )?;
                } else if let Some((ps, r)) = &fn_hint {
                    let typed_params: Vec<&TypeExpr> = fdecl
                        .params
                        .iter()
                        .filter_map(|p| match p {
                            FnParam::Typed { ty, .. } => Some(ty),
                            _ => None,
                        })
                        .collect();
                    let skip_self = usize::from(matches!(
                        fdecl.params.first(),
                        Some(FnParam::SelfParam { .. })
                    ));
                    self.sema.push_subst(impl_subst.clone());
                    for (pte, &pt) in typed_params.iter().zip(ps.iter().skip(skip_self)) {
                        self.sema.unify_type_expr(
                            pte,
                            pt,
                            &fdecl.generics,
                            &mut inf_types,
                            &mut inf_consts,
                            imp_mod,
                            Some(concrete),
                        );
                    }
                    if let (Some(ret_te), Some(rt)) = (&fdecl.ret, *r) {
                        let (unify_mod, exp_rt) =
                            self.expand_type_alias_for_unify(imp_mod, ret_te.clone());
                        self.sema.unify_type_expr(
                            &exp_rt,
                            rt,
                            &fdecl.generics,
                            &mut inf_types,
                            &mut inf_consts,
                            unify_mod,
                            Some(concrete),
                        );
                    } else if r.is_none()
                        && let Some(ok_ty) = self.provisional_result_ok
                        && let Some(ret_te) = &fdecl.ret
                    {
                        let (unify_mod, exp_rt) =
                            self.expand_type_alias_for_unify(imp_mod, ret_te.clone());
                        if let TypeExprKind::Path { segs, args: rargs } = &exp_rt.kind
                            && rargs.len() == 2
                            && let GenericArg::Type(ok_te) = &rargs[0]
                            && self
                                .sema
                                .resolve_generic_type_path(segs, unify_mod)
                                .map(|g| self.unwrap_generic_type_alias(g))
                                == self.sema.core_result_gid()
                        {
                            self.sema.unify_type_expr(
                                ok_te,
                                ok_ty,
                                &fdecl.generics,
                                &mut inf_types,
                                &mut inf_consts,
                                unify_mod,
                                Some(concrete),
                            );
                        }
                    }
                    // Infer dependent generic type parameters from associated-type bounds
                    // (e.g. `CommandSet::new<I, T, S>(input: I) where I: IntoIterator<Item = T>, T: IntoIterator<Item = S>`).
                    for _ in 0..4 {
                        let before = inf_types.len() + inf_consts.len();
                        for gp in &fdecl.generics {
                            if let GenericParam::Type(__tp) = gp
                                && let TypeGenericParam {
                                    name: gname,
                                    assoc_bounds,
                                    ..
                                } = __tp.as_ref()
                                && let Some(&lhs_ty) = inf_types.get(gname)
                            {
                                for (tpath, aname, rhs_te) in assoc_bounds {
                                    let btid = self.sema.resolve_trait_path(tpath, imp_mod);
                                    if let Some(actual) =
                                        self.sema.resolve_assoc_type(lhs_ty, btid, aname)
                                    {
                                        self.sema.unify_type_expr(
                                            rhs_te,
                                            actual,
                                            &fdecl.generics,
                                            &mut inf_types,
                                            &mut inf_consts,
                                            imp_mod,
                                            Some(concrete),
                                        );
                                    }
                                }
                            }
                        }
                        for (lhs_te, tpath, aname, rhs_te) in &fdecl.where_assoc_bounds {
                            let mut partial = impl_subst.clone();
                            for (k, &v) in &inf_types {
                                partial.types.insert(k.clone(), v);
                            }
                            for (k, &v) in &inf_consts {
                                partial.consts.insert(k.clone(), v);
                            }
                            self.sema.push_subst(partial);
                            let lhs_opt =
                                self.sema.resolve_type(lhs_te, imp_mod, Some(concrete)).ok();
                            self.sema.pop_subst();
                            if let Some(lhs_ty) = lhs_opt {
                                let btid = self.sema.resolve_trait_path(tpath, imp_mod);
                                if let Some(actual) =
                                    self.sema.resolve_assoc_type(lhs_ty, btid, aname)
                                {
                                    self.sema.unify_type_expr(
                                        rhs_te,
                                        actual,
                                        &fdecl.generics,
                                        &mut inf_types,
                                        &mut inf_consts,
                                        imp_mod,
                                        Some(concrete),
                                    );
                                }
                            }
                        }
                        if inf_types.len() + inf_consts.len() == before {
                            break;
                        }
                    }
                    self.sema.pop_subst();
                }
                if let Some(from_tid) = self.sema.core_trait_id("convert", "From") {
                    for gp in &fdecl.generics {
                        if let GenericParam::Type(__tp) = gp
                            && let TypeGenericParam {
                                name,
                                trait_bound_args,
                                ..
                            } = __tp.as_ref()
                            && !inf_types.contains_key(name)
                        {
                            let src_te_opt = trait_bound_args
                                .iter()
                                .find_map(|(bp, ba)| {
                                    (bp.last().map(String::as_str) == Some("From"))
                                        .then(|| match ba.first() {
                                            Some(GenericArg::Type(t)) => Some(t.clone()),
                                            _ => None,
                                        })
                                        .flatten()
                                })
                                .or_else(|| {
                                    fdecl.where_trait_bounds.iter().find_map(|(lhs, bp, ba)| {
                                        (bp.last().map(String::as_str) == Some("From")
                                            && matches!(
                                                &lhs.kind,
                                                TypeExprKind::Path { segs, args }
                                                    if segs.len() == 1
                                                        && args.is_empty()
                                                        && &segs[0] == name
                                            ))
                                        .then(|| match ba.first() {
                                            Some(GenericArg::Type(t)) => Some(t.clone()),
                                            _ => None,
                                        })
                                        .flatten()
                                    })
                                });
                            if let Some(src_te) = src_te_opt {
                                self.sema.push_subst(impl_subst.clone());
                                let src_opt = self
                                    .sema
                                    .resolve_type(&src_te, imp_mod, Some(concrete))
                                    .ok();
                                self.sema.pop_subst();
                                if let Some(src_ty) = src_opt {
                                    self.sema.sync_trait_impl_index();
                                    let idxs = self
                                        .sema
                                        .trait_impls_by_trait
                                        .get(&from_tid)
                                        .cloned()
                                        .unwrap_or_default();
                                    let mut uniq: Option<TypeId> = None;
                                    let mut multi = false;
                                    for ti_idx in idxs {
                                        let (rt, timod, blk) = {
                                            let ti = &self.sema.trait_impls[ti_idx];
                                            (
                                                ti.resolved_target,
                                                ti.mod_id,
                                                alloc::rc::Rc::clone(&ti.block),
                                            )
                                        };
                                        let Some(target_ty) = rt else {
                                            continue;
                                        };
                                        if target_ty == src_ty {
                                            continue;
                                        }
                                        if let Some((_, ref targs)) = blk.trait_path
                                            && let Some(GenericArg::Type(ite)) = targs.first()
                                            && self
                                                .sema
                                                .resolve_type(ite, timod, Some(target_ty))
                                                .ok()
                                                == Some(src_ty)
                                        {
                                            if uniq.is_some_and(|p| p != target_ty) {
                                                multi = true;
                                                break;
                                            }
                                            uniq = Some(target_ty);
                                        }
                                    }
                                    if !multi && let Some(t) = uniq {
                                        inf_types.insert(name.clone(), t);
                                    }
                                }
                            }
                        }
                    }
                }
                fn_ready = fdecl.generics.iter().all(|gp| match gp {
                    GenericParam::Type(__tp) => {
                        let TypeGenericParam { name, default, .. } = __tp.as_ref();
                        inf_types.contains_key(name) || default.is_some()
                    }
                    GenericParam::Const(__cp) => {
                        let ConstGenericParam { name, default, .. } = __cp.as_ref();
                        inf_consts.contains_key(name) || default.is_some()
                    }
                });
                if fn_ready {
                    let (fn_subst, fn_mono_args) = self.finalize_generic_bindings(
                        &fdecl.name,
                        &fdecl.generics,
                        &inf_types,
                        &inf_consts,
                        imp_mod,
                        span,
                    )?;
                    for (k, v) in fn_subst.types {
                        full_subst.types.insert(k, v);
                    }
                    for (k, v) in fn_subst.consts {
                        full_subst.consts.insert(k, v);
                    }
                    mono_args.extend(fn_mono_args);
                }
            }
            if fn_ready {
                let fid = self.sema.instantiate_mono_fn(
                    MonoFnKey::ImplMethod {
                        impl_idx,
                        method_name: mname.to_string(),
                    },
                    mono_args,
                    imp_mod,
                    imp_file,
                    Some(concrete),
                    &fdecl,
                    &fattrs,
                    full_subst,
                    span,
                )?;
                self.sema.ensure_rpit_fn_checked(fid)?;
                let f = &self.sema.fn_sigs[fid.0 as usize];
                let fp_ty = self.sema.types.intern_fn_ptr(FnPtrType {
                    params: f.params.clone(),
                    ret: f.ret,
                    is_c_abi: f.is_c_abi,
                    is_variadic: false,
                });
                return Ok(Some(HirExpr {
                    kind: HirExprKind::FnRef(fid),
                    ty: fp_ty,
                    span,
                }));
            }
        }
        if !prefer_trait {
            return try_trait(self);
        }
        Ok(None)
    }

    pub(super) fn infer_generic_tuple_ctor_ty(
        &mut self,
        gid: GenericTypeId,
        variant_idx: Option<usize>,
        explicit_args: &[GenericArg],
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<Option<TypeId>, RustError> {
        let fn_hint: Option<(Vec<TypeId>, Option<TypeId>)> = expected
            .and_then(|exp_ty| match self.sema.types.get(exp_ty) {
                TypeKind::FnPtr(fp) => Some((fp.params.clone(), Some(fp.ret))),
                _ => None,
            })
            .or_else(|| self.expected_closure_sig.clone());
        let Some((exp_params, exp_ret)) = fn_hint else {
            return Ok(None);
        };
        let tpl = self.sema.generic_types[gid.0 as usize].clone();
        let field_tes: Vec<TypeExpr> = match (variant_idx, &tpl.kind) {
            (Some(v_idx), GenericTypeKind::Enum(ed)) => match &ed.variants[v_idx].kind {
                StructKind::Tuple(tfs) => tfs.iter().map(|f| f.ty.clone()).collect(),
                _ => return Ok(None),
            },
            (None, GenericTypeKind::Struct(sd)) => match &sd.kind {
                StructKind::Tuple(tfs) => tfs.iter().map(|f| f.ty.clone()).collect(),
                _ => return Ok(None),
            },
            _ => return Ok(None),
        };
        if field_tes.is_empty() {
            return Ok(None);
        }
        let mut inf_types = BTreeMap::new();
        let mut inf_consts = BTreeMap::new();
        if !explicit_args.is_empty() {
            self.bind_explicit_generic_args(
                &tpl.generics,
                explicit_args,
                &mut inf_types,
                &mut inf_consts,
                tpl.mod_id,
                span,
            )?;
        }
        if let Some(ret_ty) = exp_ret {
            self.seed_from_expected_generic(
                gid,
                &tpl.generics,
                Some(ret_ty),
                &mut inf_types,
                &mut inf_consts,
                tpl.mod_id,
            );
        }
        for (fte, &pt) in field_tes.iter().zip(exp_params.iter()) {
            self.sema.unify_type_expr(
                fte,
                pt,
                &tpl.generics,
                &mut inf_types,
                &mut inf_consts,
                tpl.mod_id,
                None,
            );
        }
        if inf_types.len() + inf_consts.len() < tpl.generics.len() {
            let err_cand = self.try_err_hint.or_else(|| {
                if self.is_inferring_ret {
                    return None;
                }
                if let TypeKind::Enum(ret_et) = self.sema.types.get(self.ret_ty) {
                    ret_et
                        .variants
                        .iter()
                        .find(|v| v.name == "Err" && v.fields.len() == 1)
                        .map(|v| v.fields[0].ty)
                } else {
                    None
                }
            });
            if let Some(ec) = err_cand {
                self.seed_from_expected_generic(
                    gid,
                    &tpl.generics,
                    Some(ec),
                    &mut inf_types,
                    &mut inf_consts,
                    tpl.mod_id,
                );
            }
        }
        if self.sema.core_result_gid() == Some(self.unwrap_generic_type_alias(gid))
            && tpl.generics.len() == 2
        {
            if let GenericParam::Type(__tp) = &tpl.generics[0]
                && let TypeGenericParam { name: t_name, .. } = __tp.as_ref()
                && !inf_types.contains_key(t_name)
                && let Some(ok_ty) = self.provisional_result_ok.or(self.try_ok_hint)
            {
                inf_types.insert(t_name.clone(), ok_ty);
            }
            if let GenericParam::Type(__tp) = &tpl.generics[1]
                && let TypeGenericParam { name: e_name, .. } = __tp.as_ref()
                && !inf_types.contains_key(e_name)
                && let Some(err_ty) = self.provisional_result_err.or(self.try_err_hint)
            {
                inf_types.insert(e_name.clone(), err_ty);
            }
        }
        let Ok((_, mono_args)) = self.finalize_generic_bindings(
            &tpl.name,
            &tpl.generics,
            &inf_types,
            &inf_consts,
            tpl.mod_id,
            span,
        ) else {
            return Ok(None);
        };
        let ty = self
            .sema
            .instantiate_generic_type_mono(gid, mono_args, span)?;
        Ok(Some(ty))
    }

    pub(super) fn synthesize_tuple_ctor_fn(
        &mut self,
        ty: TypeId,
        variant_idx: Option<usize>,
        span: Span,
    ) -> Option<HirExpr> {
        let (fid, fp_ty) =
            self.sema
                .synthesize_tuple_ctor_fn_id(ty, variant_idx, self.file, span)?;
        Some(HirExpr {
            kind: HirExprKind::FnRef(fid),
            ty: fp_ty,
            span,
        })
    }
}

impl crate::rust::sema::Sema {
    pub(crate) fn synthesize_tuple_ctor_fn_id(
        &mut self,
        ty: TypeId,
        variant_idx: Option<usize>,
        file: FileId,
        span: Span,
    ) -> Option<(FnId, TypeId)> {
        let (ctor_name, param_tys, body_expr) = match (variant_idx, self.types.get(ty).clone()) {
            (Some(v_idx), TypeKind::Enum(e)) => {
                let v = &e.variants[v_idx];
                if !v.is_tuple || v.fields.is_empty() {
                    return None;
                }
                let ptys: Vec<TypeId> = v.fields.iter().map(|f| f.ty).collect();
                let fields = (0..ptys.len())
                    .map(|i| {
                        (
                            i,
                            HirExpr {
                                kind: HirExprKind::Local(LocalId(i as u32)),
                                ty: ptys[i],
                                span,
                            },
                        )
                    })
                    .collect();
                (
                    format!("{}::{}", e.name, v.name),
                    ptys,
                    HirExpr {
                        kind: HirExprKind::EnumInit(Box::new(HirEnumInit {
                            variant_idx: v_idx,
                            discriminant: v.discriminant,
                            fields,
                        })),
                        ty,
                        span,
                    },
                )
            }
            (None, TypeKind::Struct(s)) => {
                if !s.is_tuple || s.fields.is_empty() {
                    return None;
                }
                let ptys: Vec<TypeId> = s.fields.iter().map(|f| f.ty).collect();
                let fields = (0..ptys.len())
                    .map(|i| {
                        (
                            i,
                            HirExpr {
                                kind: HirExprKind::Local(LocalId(i as u32)),
                                ty: ptys[i],
                                span,
                            },
                        )
                    })
                    .collect();
                (
                    s.name.clone(),
                    ptys,
                    HirExpr {
                        kind: HirExprKind::StructInit { fields },
                        ty,
                        span,
                    },
                )
            }
            _ => return None,
        };
        let fid = if let Some(&cached) = self.ctor_fn_cache.get(&(ty, variant_idx)) {
            cached
        } else {
            let fid = FnId(self.fn_sigs.len() as u32);
            let link_name = format!("__rs_ctor_fn_{}", fid.0);
            let mut locals = Vec::with_capacity(param_tys.len());
            let mut params = Vec::with_capacity(param_tys.len());
            for (i, &pt) in param_tys.iter().enumerate() {
                let lid = LocalId(i as u32);
                locals.push(HirLocal {
                    id: lid,
                    name: format!("__{i}"),
                    ty: pt,
                    is_mut: false,
                    is_param: true,
                    span,
                });
                params.push((lid, pt));
            }
            self.fn_sigs.push(crate::rust::sema::FnSig {
                name: ctor_name.clone(),
                link_name: link_name.clone(),
                is_exported: false,
                is_c_abi: false,
                is_inline: true,
                is_always_inline: false,
                is_noinline: false,
                is_cold: false,
                self_param: None,
                params: param_tys.clone(),
                ret: ty,
                rpit_sig: None,
                is_rpit: false,
                needs_rpit_body: false,
            });
            self.completed_hir_fns.push(HirFn {
                id: fid,
                name: ctor_name,
                link_name,
                is_exported: false,
                is_c_abi: false,
                is_inline: true,
                is_always_inline: false,
                is_noinline: false,
                is_cold: false,
                params,
                ret: ty,
                locals,
                body: HirBlock {
                    stmts: Vec::new(),
                    tail: Some(Box::new(body_expr)),
                    ty,
                    span,
                },
                async_meta: None,
                file,
                span,
            });
            self.ctor_fn_cache.insert((ty, variant_idx), fid);
            fid
        };
        let fp_ty = self.types.intern_fn_ptr(FnPtrType {
            params: param_tys,
            ret: ty,
            is_c_abi: false,
            is_variadic: false,
        });
        Some((fid, fp_ty))
    }
}

impl<'a> BodyChecker<'a> {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn check_qualified_path_expr(
        &mut self,
        qself: &TypeExpr,
        trait_path: Option<&[String]>,
        trait_args: &[GenericArg],
        item: &str,
        _ty_args: &[GenericArg],
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let fn_hint = self
            .expected_closure_sig
            .as_ref()
            .map(|(ps, r)| (ps.clone(), *r))
            .or_else(|| {
                expected.and_then(|et| match self.sema.types.get(et) {
                    TypeKind::FnPtr(fp) => Some((fp.params.clone(), Some(fp.ret))),
                    _ => None,
                })
            });
        let concrete = if super::super::type_expr_has_infer(qself)
            && let Some((ref exp_ps, _)) = fn_hint
            && let Some(&p0) = exp_ps.first()
        {
            let p0_base = self.sema.types.deref_inner(p0).unwrap_or(p0);
            self.resolve_partial_type_expr(qself, p0_base)
                .or_else(|_| self.resolve_partial_type_expr(qself, p0))?
        } else {
            self.sema.resolve_type(qself, self.mod_id, self.self_ty)?
        };
        let req_trait = trait_path.and_then(|tp| self.sema.resolve_trait_path(tp, self.mod_id));
        let mut resolved_targs = Vec::new();
        for ga in trait_args {
            if let GenericArg::Type(te) = ga
                && let Ok(t) = self.sema.resolve_type(te, self.mod_id, self.self_ty)
            {
                resolved_targs.push(t);
            }
        }
        if let Some((cv, cty)) = self.sema.resolve_trait_assoc_const_with_args(
            concrete,
            req_trait,
            &resolved_targs,
            item,
            None,
        ) {
            return Ok(self.const_val_to_hir(&cv, cty, span));
        }
        if req_trait.is_none()
            && let TypeKind::Enum(e) = self.sema.types.get(concrete).clone()
            && let Some(v_idx) = e.variants.iter().position(|v| v.name == item)
        {
            let v = &e.variants[v_idx];
            if v.fields.is_empty() {
                return Ok(HirExpr {
                    kind: HirExprKind::EnumInit(Box::new(HirEnumInit {
                        variant_idx: v_idx,
                        discriminant: v.discriminant,
                        fields: Vec::new(),
                    })),
                    ty: concrete,
                    span,
                });
            }
        }
        if req_trait.is_none()
            && let TypeKind::Slice(elem) = self.sema.types.get(concrete).clone()
            && let Some(cm) = self.sema.core_mod_id
            && let Some(&smod) = self.sema.modules[cm].submodules.get("slice")
            && let Some(&gfid) = self.sema.modules[smod].generic_fns.get(item)
        {
            let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
            if tpl.decl.generics.len() == 1
                && let GenericParam::Type(__tp) = &tpl.decl.generics[0]
                && let TypeGenericParam { name: gname, .. } = __tp.as_ref()
            {
                let mut subst = SubstEnv::default();
                subst.types.insert(gname.clone(), elem);
                let fid = self.sema.instantiate_mono_fn(
                    MonoFnKey::Free(gfid),
                    vec![MonoArg::Type(elem)],
                    tpl.mod_id,
                    tpl.file,
                    None,
                    &tpl.decl,
                    &tpl.attrs,
                    subst,
                    span,
                )?;
                let f = &self.sema.fn_sigs[fid.0 as usize];
                let fp_ty = self.sema.types.intern_fn_ptr(FnPtrType {
                    params: f.params.clone(),
                    ret: f.ret,
                    is_c_abi: f.is_c_abi,
                    is_variadic: false,
                });
                return Ok(HirExpr {
                    kind: HirExprKind::FnRef(fid),
                    ty: fp_ty,
                    span,
                });
            }
        }
        let prefer_trait_over_inherent = matches!(qself.kind, TypeExprKind::Qualified(_));
        let bound_hint_match =
            self.ty_trait_bound_hints
                .get(&concrete)
                .cloned()
                .and_then(|thints| {
                    thints.into_iter().find_map(|(btid, bargs)| {
                        if !bargs.is_empty()
                            && req_trait.is_none_or(|rt| rt == btid)
                            && self.sema.traits[btid.0 as usize]
                                .decl
                                .items
                                .iter()
                                .any(|it| matches!(it, TraitItem::Fn(f) if f.name == item))
                        {
                            self.sema.find_trait_impl_method_with_trait_args(
                                concrete,
                                item,
                                Some(btid),
                                &bargs,
                            )
                        } else {
                            None
                        }
                    })
                });
        let trait_method_match = if prefer_trait_over_inherent {
            bound_hint_match.or_else(|| {
                if let Some(rt) = req_trait {
                    if !resolved_targs.is_empty() {
                        self.sema
                            .find_trait_impl_method_with_trait_args(
                                concrete,
                                item,
                                Some(rt),
                                &resolved_targs,
                            )
                            .or_else(|| self.sema.find_trait_impl_method(concrete, item, Some(rt)))
                    } else {
                        self.sema.find_trait_impl_method(concrete, item, Some(rt))
                    }
                } else {
                    let in_scope: Vec<TraitId> = self.sema.modules[self.mod_id]
                        .traits
                        .values()
                        .copied()
                        .collect();
                    let my_crate = self.sema.modules[self.mod_id].crate_root;
                    in_scope
                        .into_iter()
                        .find_map(|tid| {
                            self.sema
                                .find_trait_impl_method(concrete, item, Some(tid))
                                .filter(|(_, _, fdecl, _, _, _)| fdecl.generics.is_empty())
                        })
                        .or_else(|| {
                            let same_crate: Vec<TraitId> = (0..self.sema.traits.len())
                                .filter(|&ti| {
                                    let tr = &self.sema.traits[ti];
                                    self.sema.modules[tr.mod_id].crate_root == my_crate
                                        && tr.decl.items.iter().any(
                                            |it| matches!(it, TraitItem::Fn(f) if f.name == item),
                                        )
                                })
                                .map(|ti| TraitId(ti as u32))
                                .collect();
                            same_crate.into_iter().find_map(|tid| {
                                self.sema
                                    .find_trait_impl_method(concrete, item, Some(tid))
                                    .filter(|(_, _, fdecl, _, _, _)| fdecl.generics.is_empty())
                            })
                        })
                        .or_else(|| self.sema.find_trait_impl_method(concrete, item, None))
                }
            })
        } else {
            None
        };
        if let Some((impl_idx, impl_subst, fdecl, fattrs, fn_mod, fn_file)) = trait_method_match
            && fdecl.generics.is_empty()
        {
            let fid = self.instantiate_trait_method_direct(
                impl_idx, impl_subst, &fdecl, &fattrs, fn_mod, fn_file, concrete, item, span,
            )?;
            self.sema.ensure_rpit_fn_checked(fid)?;
            let f = &self.sema.fn_sigs[fid.0 as usize];
            let fp_ty = self.sema.types.intern_fn_ptr(FnPtrType {
                params: f.params.clone(),
                ret: f.ret,
                is_c_abi: f.is_c_abi,
                is_variadic: false,
            });
            return Ok(HirExpr {
                kind: HirExprKind::FnRef(fid),
                ty: fp_ty,
                span,
            });
        }
        if req_trait.is_none()
            && let Some(fid) = self.sema.get_inherent_method(concrete, item)
        {
            self.sema.ensure_rpit_fn_checked(fid)?;
            let f = &self.sema.fn_sigs[fid.0 as usize];
            let hint_ok = fn_hint.as_ref().is_none_or(|(ps, _)| {
                ps.is_empty()
                    || (ps.len() == f.params.len()
                        && if f.self_param.is_none() {
                            ps.iter().zip(f.params.iter()).all(|(&hp, &fp)| {
                                hp == fp
                                    || self.sema.types.deref_inner(hp) == Some(fp)
                                    || self.sema.types.deref_inner(fp) == Some(hp)
                            })
                        } else {
                            ps[0] == f.params[0]
                                || self.sema.types.deref_inner(ps[0]) == Some(concrete)
                        })
            });
            if hint_ok {
                let fp_ty = self.sema.types.intern_fn_ptr(FnPtrType {
                    params: f.params.clone(),
                    ret: f.ret,
                    is_c_abi: f.is_c_abi,
                    is_variadic: false,
                });
                return Ok(HirExpr {
                    kind: HirExprKind::FnRef(fid),
                    ty: fp_ty,
                    span,
                });
            }
        }
        if req_trait.is_none()
            && let Some((imp_idx, imp_subst, fdecl, fattrs, fn_mod, fn_file)) =
                self.sema.find_generic_impl_method(concrete, item)
            && fdecl.generics.is_empty()
        {
            let impl_generics = self.sema.generic_impls[imp_idx].block.generics.clone();
            let mut mono_args = Vec::with_capacity(impl_generics.len());
            for gp in &impl_generics {
                match gp {
                    GenericParam::Type(__tp) => {
                        let TypeGenericParam { name, .. } = __tp.as_ref();
                        if let Some(&tid) = imp_subst.types.get(name) {
                            mono_args.push(MonoArg::Type(tid));
                        }
                    }
                    GenericParam::Const(__cp) => {
                        let ConstGenericParam { name, .. } = __cp.as_ref();
                        if let Some(&(val, _)) = imp_subst.consts.get(name) {
                            mono_args.push(MonoArg::Const(val));
                        }
                    }
                }
            }
            if mono_args.len() == impl_generics.len()
                && let Ok(fid) = self.sema.instantiate_mono_fn(
                    MonoFnKey::ImplMethod {
                        impl_idx: imp_idx,
                        method_name: String::from(item),
                    },
                    mono_args,
                    fn_mod,
                    fn_file,
                    Some(concrete),
                    &fdecl,
                    &fattrs,
                    imp_subst,
                    span,
                )
            {
                self.sema.ensure_rpit_fn_checked(fid)?;
                let f = &self.sema.fn_sigs[fid.0 as usize];
                let fp_ty = self.sema.types.intern_fn_ptr(FnPtrType {
                    params: f.params.clone(),
                    ret: f.ret,
                    is_c_abi: f.is_c_abi,
                    is_variadic: false,
                });
                return Ok(HirExpr {
                    kind: HirExprKind::FnRef(fid),
                    ty: fp_ty,
                    span,
                });
            }
        }
        if let Some((impl_idx, mut impl_subst, fdecl, fattrs, fn_mod, fn_file)) = self
            .ty_trait_bound_hints
            .get(&concrete)
            .cloned()
            .and_then(|thints| {
                thints.into_iter().find_map(|(btid, bargs)| {
                    if !bargs.is_empty()
                        && req_trait.is_none_or(|rt| rt == btid)
                        && self.sema.traits[btid.0 as usize]
                            .decl
                            .items
                            .iter()
                            .any(|it| matches!(it, TraitItem::Fn(f) if f.name == item))
                    {
                        self.sema.find_trait_impl_method_with_trait_args(
                            concrete,
                            item,
                            Some(btid),
                            &bargs,
                        )
                    } else {
                        None
                    }
                })
            })
            .or_else(|| {
                if !resolved_targs.is_empty() {
                    self.sema.find_trait_impl_method_with_trait_args(
                        concrete,
                        item,
                        req_trait,
                        &resolved_targs,
                    )
                } else {
                    None
                }
            })
            .or_else(|| self.sema.find_trait_impl_method(concrete, item, req_trait))
        {
            if let Some((ref exp_ps, exp_ret)) = fn_hint {
                let impl_gens = self.sema.trait_impls[impl_idx].block.generics.clone();
                let has_unbound_impl_gp = impl_gens.iter().any(|gp| match gp {
                    GenericParam::Type(__tp) => {
                        let TypeGenericParam { name, .. } = __tp.as_ref();
                        !impl_subst.types.contains_key(name)
                    }
                    GenericParam::Const(__cp) => {
                        let ConstGenericParam { name, .. } = __cp.as_ref();
                        !impl_subst.consts.contains_key(name)
                    }
                });
                if has_unbound_impl_gp {
                    let mut inf_t = impl_subst.types.clone();
                    let mut inf_c = impl_subst.consts.clone();
                    for (fp, &ep) in fdecl.params.iter().zip(exp_ps.iter()) {
                        if let FnParam::Typed { ty: pte, .. } = fp {
                            self.sema.unify_type_expr(
                                pte,
                                ep,
                                &impl_gens,
                                &mut inf_t,
                                &mut inf_c,
                                fn_mod,
                                Some(concrete),
                            );
                        }
                    }
                    if let (Some(ret_te), Some(er)) = (&fdecl.ret, exp_ret) {
                        self.sema.unify_type_expr(
                            ret_te,
                            er,
                            &impl_gens,
                            &mut inf_t,
                            &mut inf_c,
                            fn_mod,
                            Some(concrete),
                        );
                    }
                    impl_subst.types = inf_t;
                    impl_subst.consts = inf_c;
                }
            }
            if fdecl.generics.is_empty() {
                let fid = self.instantiate_trait_method_direct(
                    impl_idx, impl_subst, &fdecl, &fattrs, fn_mod, fn_file, concrete, item, span,
                )?;
                self.sema.ensure_rpit_fn_checked(fid)?;
                let f = &self.sema.fn_sigs[fid.0 as usize];
                let fp_ty = self.sema.types.intern_fn_ptr(FnPtrType {
                    params: f.params.clone(),
                    ret: f.ret,
                    is_c_abi: f.is_c_abi,
                    is_variadic: false,
                });
                return Ok(HirExpr {
                    kind: HirExprKind::FnRef(fid),
                    ty: fp_ty,
                    span,
                });
            }
            if let Some((ref exp_ps, exp_ret)) = fn_hint {
                let mut inf_t: BTreeMap<String, TypeId> = BTreeMap::new();
                let mut inf_c: BTreeMap<String, (i128, TypeId)> = BTreeMap::new();
                self.sema.push_subst(impl_subst.clone());
                for (fp, &ep) in fdecl.params.iter().zip(exp_ps.iter()) {
                    if let FnParam::Typed { ty: pte, .. } = fp {
                        self.sema.unify_type_expr(
                            pte,
                            ep,
                            &fdecl.generics,
                            &mut inf_t,
                            &mut inf_c,
                            fn_mod,
                            Some(concrete),
                        );
                    }
                }
                if let (Some(ret_te), Some(er)) = (&fdecl.ret, exp_ret) {
                    self.sema.unify_type_expr(
                        ret_te,
                        er,
                        &fdecl.generics,
                        &mut inf_t,
                        &mut inf_c,
                        fn_mod,
                        Some(concrete),
                    );
                }
                self.sema.pop_subst();
                let impl_generics = self.sema.trait_impls[impl_idx].block.generics.clone();
                let mut merged = impl_subst.clone();
                let mut mono_args = Vec::with_capacity(impl_generics.len() + fdecl.generics.len());
                let mut all_bound = true;
                for gp in &impl_generics {
                    match gp {
                        GenericParam::Type(__tp) => {
                            let TypeGenericParam { name, .. } = __tp.as_ref();
                            if let Some(&t) = impl_subst.types.get(name) {
                                mono_args.push(MonoArg::Type(t));
                            } else {
                                all_bound = false;
                            }
                        }
                        GenericParam::Const(__cp) => {
                            let ConstGenericParam { name, .. } = __cp.as_ref();
                            if let Some(&(v, _)) = impl_subst.consts.get(name) {
                                mono_args.push(MonoArg::Const(v));
                            } else {
                                all_bound = false;
                            }
                        }
                    }
                }
                for gp in &fdecl.generics {
                    match gp {
                        GenericParam::Type(__tp) => {
                            let TypeGenericParam { name, .. } = __tp.as_ref();
                            if let Some(&t) = inf_t.get(name) {
                                merged.types.insert(name.clone(), t);
                                mono_args.push(MonoArg::Type(t));
                            } else {
                                all_bound = false;
                            }
                        }
                        GenericParam::Const(__cp) => {
                            let ConstGenericParam { name, .. } = __cp.as_ref();
                            if let Some(&(v, cty)) = inf_c.get(name) {
                                merged.consts.insert(name.clone(), (v, cty));
                                mono_args.push(MonoArg::Const(v));
                            } else {
                                all_bound = false;
                            }
                        }
                    }
                }
                if all_bound
                    && let Ok(fid) = self.sema.instantiate_mono_fn(
                        MonoFnKey::TraitMethod {
                            impl_idx,
                            method_name: String::from(item),
                        },
                        mono_args,
                        fn_mod,
                        fn_file,
                        Some(concrete),
                        &fdecl,
                        &fattrs,
                        merged,
                        span,
                    )
                {
                    self.sema.ensure_rpit_fn_checked(fid)?;
                    let f = &self.sema.fn_sigs[fid.0 as usize];
                    let fp_ty = self.sema.types.intern_fn_ptr(FnPtrType {
                        params: f.params.clone(),
                        ret: f.ret,
                        is_c_abi: f.is_c_abi,
                        is_variadic: false,
                    });
                    return Ok(HirExpr {
                        kind: HirExprKind::FnRef(fid),
                        ty: fp_ty,
                        span,
                    });
                }
            }
        }
        if trait_path.is_none()
            && matches!(
                self.sema.types.get(concrete),
                TypeKind::Slice(_) | TypeKind::Str
            )
            && matches!(item, "as_ptr" | "as_mut_ptr" | "len" | "is_empty")
        {
            let is_mut = item == "as_mut_ptr";
            let param_ty = self.sema.types.intern_ref(is_mut, concrete);
            let p_param = ClosureParam {
                pat: Pat {
                    kind: PatKind::Ident {
                        name: String::from("__sl_p0"),
                        is_mut: false,
                        by_ref: false,
                        subpat: None,
                    },
                    span,
                },
                ty: None,
                span,
            };
            let body_e = Expr {
                kind: ExprKind::MethodCall(Box::new(MethodCallExpr {
                    receiver: Box::new(Expr {
                        kind: ExprKind::Path {
                            segs: vec![String::from("__sl_p0")],
                            args: PathArgs::EMPTY,
                        },
                        span,
                    }),
                    method: String::from(item),
                    ty_args: Vec::new(),
                    args: Vec::new(),
                })),
                span,
            };
            let prev_csig = self.expected_closure_sig.take();
            self.expected_closure_sig = Some((vec![param_ty], None));
            let res = self.check_closure_expr(false, &[p_param], None, &body_e, None, span);
            self.expected_closure_sig = prev_csig;
            return res;
        }
        Err(RustError::new(
            Phase::Sema,
            span,
            format!(
                "unresolved qualified item `{}::{item}`",
                self.sema.types.type_name(concrete)
            ),
        ))
    }

    pub(crate) fn const_val_to_hir(&self, cv: &ConstVal, ty: TypeId, span: Span) -> HirExpr {
        match cv {
            ConstVal::Unit | ConstVal::UntypedNone | ConstVal::LocalRef { .. } => HirExpr {
                kind: HirExprKind::Unit,
                ty,
                span,
            },
            ConstVal::Int(v) => HirExpr {
                kind: HirExprKind::IntLit(*v),
                ty,
                span,
            },
            ConstVal::Float(f) => HirExpr {
                kind: HirExprKind::FloatLit(*f),
                ty,
                span,
            },
            ConstVal::Bool(b) => HirExpr {
                kind: HirExprKind::BoolLit(*b),
                ty,
                span,
            },
            ConstVal::Char(c) => HirExpr {
                kind: HirExprKind::CharLit(*c),
                ty,
                span,
            },
            ConstVal::Str(s) => HirExpr {
                kind: HirExprKind::StrLit(s.clone()),
                ty,
                span,
            },
            ConstVal::Bytes(b) => HirExpr {
                kind: HirExprKind::ByteStrLit(b.clone()),
                ty,
                span,
            },
            ConstVal::CStr(b) => HirExpr {
                kind: HirExprKind::CStrLit(b.clone()),
                ty,
                span,
            },
            ConstVal::FnRef(fid) => HirExpr {
                kind: HirExprKind::FnRef(*fid),
                ty,
                span,
            },
            ConstVal::ExternFnRef(eid) => HirExpr {
                kind: HirExprKind::ExternFnRef(*eid),
                ty,
                span,
            },
            ConstVal::DeferredGlobal(gid) => HirExpr {
                kind: HirExprKind::Global(*gid),
                ty,
                span,
            },
            ConstVal::GlobalRef(gid) => HirExpr {
                kind: HirExprKind::Global(*gid),
                ty,
                span,
            },
            ConstVal::Aggregate { bytes, relocs, .. } => HirExpr {
                kind: HirExprKind::ConstBytes(Box::new(HirConstBytes {
                    bytes: bytes.clone(),
                    align: self.sema.types.align_of(ty).max(1) as usize,
                    relocs: relocs.clone(),
                })),
                ty,
                span,
            },
        }
    }
}
