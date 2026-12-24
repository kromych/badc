//! Qualified-path call-expression checking (`<T as Trait>::method(...)` and `<T>::method(...)`).

use super::*;

impl<'a> BodyChecker<'a> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn check_qualified_path_call(
        &mut self,
        qself: &TypeExpr,
        trait_path: Option<&[String]>,
        trait_args: &[GenericArg],
        item: &str,
        ty_args: &[GenericArg],
        callee_span: Span,
        args: &[Expr],
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let req_trait = trait_path.and_then(|tp| self.sema.resolve_trait_path(tp, self.mod_id));
        let req_tr_gens =
            req_trait.map(|tid| self.sema.traits[tid.0 as usize].decl.generics.clone());
        let mut resolved_trait_args = Vec::new();
        let mut trait_args_had_infer = false;
        for (gidx, ga) in trait_args.iter().enumerate() {
            if req_tr_gens
                .as_ref()
                .is_some_and(|gs| matches!(gs.get(gidx), Some(GenericParam::Const(_))))
            {
                continue;
            }
            if let GenericArg::Type(te) = ga {
                if type_expr_has_infer(te) {
                    trait_args_had_infer = true;
                    break;
                }
                if let Ok(t) = self.sema.resolve_type(te, self.mod_id, self.self_ty) {
                    resolved_trait_args.push(t);
                }
            }
        }
        let mut inferred_self_recv: Option<(HirExpr, Span)> = None;
        let is_slice_infer_qself = matches!(
            &qself.kind,
            TypeExprKind::Slice(inner) if matches!(inner.kind, TypeExprKind::Infer)
        );
        if trait_path.is_none()
            && type_expr_has_infer(qself)
            && let TypeExprKind::Path {
                segs: qsegs,
                args: qargs,
            } = &qself.kind
            && let Some(egid) = self.sema.resolve_generic_type_path(qsegs, self.mod_id)
        {
            let (eff_gid, prefilled) =
                self.unwrap_generic_type_alias_with_args(egid, qargs, span)?;
            let v_idx_opt = if let GenericTypeKind::Enum(ed) =
                &self.sema.generic_types[eff_gid.0 as usize].kind
            {
                ed.variants.iter().position(|v| v.name == item)
            } else {
                None
            };
            if let Some(v_idx) = v_idx_opt {
                let eff_explicit: &[GenericArg] = if eff_gid == egid { qargs } else { &[] };
                let alias_gid = (eff_gid != egid).then_some(egid);
                return self.check_generic_tuple_enum_init(
                    eff_gid,
                    alias_gid,
                    v_idx,
                    eff_explicit,
                    &prefilled,
                    args,
                    expected,
                    span,
                );
            }
            let mut synth_segs = qsegs.clone();
            synth_segs.push(String::from(item));
            let synth_callee = Expr {
                kind: ExprKind::Path {
                    segs: synth_segs,
                    args: PathArgs::new(qargs.to_vec(), ty_args.to_vec()),
                },
                span: callee_span,
            };
            return self.check_call_expr(&synth_callee, args, expected, span);
        }
        let ptr_infer_qself_mut = match &qself.kind {
            TypeExprKind::Ptr { mutable, inner } if matches!(inner.kind, TypeExprKind::Infer) => {
                Some(*mutable)
            }
            _ => None,
        };
        let array_infer_len_expr = match &qself.kind {
            TypeExprKind::Array(inner, len_e) if matches!(inner.kind, TypeExprKind::Infer) => {
                Some((None, len_e.as_ref()))
            }
            TypeExprKind::Ref { mutable, inner }
                if let TypeExprKind::Array(elem, len_e) = &inner.kind
                    && matches!(elem.kind, TypeExprKind::Infer) =>
            {
                Some((Some(*mutable), len_e.as_ref()))
            }
            _ => None,
        };
        let concrete = if let Some((ref_mut_opt, len_e)) = array_infer_len_expr
            && !args.is_empty()
            && let Ok((cv, _)) =
                self.sema
                    .eval_const_expr(len_e, Some(TY_USIZE), self.mod_id, self.self_ty)
            && let Some(n) = cv.as_i128()
            && n >= 0
            && let Some(arg0_ty) = self
                .quick_infer_expr_ty(&args[0])
                .or_else(|| self.check_expr(&args[0], None).ok().map(|h| h.ty))
            && let Some(elem_ty) = {
                let mut inner = self.sema.types.deref_inner(arg0_ty).unwrap_or(arg0_ty);
                let mut found = None;
                for _ in 0..4 {
                    match self.sema.types.get(inner).clone() {
                        TypeKind::Array { elem, .. } | TypeKind::Slice(elem) => {
                            found = Some(elem);
                            break;
                        }
                        _ => {}
                    }
                    if let Some(ve) = self.sema.vec_elem_ty(inner) {
                        found = Some(ve);
                        break;
                    }
                    if let Some(bi) = self.sema.box_inner_ty(inner) {
                        inner = bi;
                        continue;
                    }
                    if let Some(deref_tid) = self.sema.core_trait_id("ops", "Deref")
                        && let Some(dt) =
                            self.sema
                                .resolve_assoc_type(inner, Some(deref_tid), "Target")
                        && dt != inner
                    {
                        inner = dt;
                        continue;
                    }
                    break;
                }
                found
            } {
            let arr_ty = self.sema.types.intern_array(elem_ty, n as u64);
            match ref_mut_opt {
                Some(m) => self.sema.types.intern_ref(m, arr_ty),
                None => arr_ty,
            }
        } else if is_slice_infer_qself && !args.is_empty() {
            let mut h0 = self.check_expr(&args[0], None)?;
            let mut inner = self.sema.types.deref_inner(h0.ty).unwrap_or(h0.ty);
            let mut cty = inner;
            for _ in 0..4 {
                match self.sema.types.get(inner).clone() {
                    TypeKind::Array { elem, .. } | TypeKind::Slice(elem) => {
                        cty = self.sema.types.intern_slice(elem);
                        break;
                    }
                    _ => {}
                }
                if let Some(bi) = self.sema.box_inner_ty(inner) {
                    inner = bi;
                    cty = inner;
                    continue;
                }
                if let Some(ve) = self.sema.vec_elem_ty(inner) {
                    cty = self.sema.types.intern_slice(ve);
                    break;
                }
                if let Some(deref_tid) = self.sema.core_trait_id("ops", "Deref")
                    && let Some(dt) = self
                        .sema
                        .resolve_assoc_type(inner, Some(deref_tid), "Target")
                    && dt != inner
                {
                    inner = dt;
                    cty = inner;
                    continue;
                }
                break;
            }
            if matches!(self.sema.types.get(cty), TypeKind::Slice(_))
                && let TypeKind::Ref { mutable, .. } = *self.sema.types.get(h0.ty)
            {
                let target_ref = self.sema.types.intern_ref(mutable, cty);
                if h0.ty != target_ref
                    && let Ok(coerced) = self.coerce_expr(h0.clone(), target_ref)
                {
                    h0 = coerced;
                }
            }
            inferred_self_recv = Some((h0, args[0].span));
            cty
        } else if let Some(ptr_mut) = ptr_infer_qself_mut
            && !args.is_empty()
        {
            let h0 = self.check_expr(&args[0], None)?;
            let pointee = self.sema.types.deref_inner(h0.ty).unwrap_or(h0.ty);
            let ptr_ty = self.sema.types.intern_ptr(ptr_mut, pointee);
            let h0_c = self.coerce_expr(h0, ptr_ty)?;
            inferred_self_recv = Some((h0_c, args[0].span));
            ptr_ty
        } else if matches!(qself.kind, TypeExprKind::Infer) {
            let mut trait_has_pin_self = false;
            let trait_has_self_param = req_trait.is_some_and(|tid| {
                    self.sema.traits[tid.0 as usize].decl.items.iter().any(|ti| {
                        let TraitItem::Fn(decl) = ti else {
                            return false;
                        };
                        if decl.name != item {
                            return false;
                        }
                        match decl.params.first() {
                            Some(FnParam::SelfParam { .. }) => true,
                            Some(FnParam::Typed { pat, ty, .. }) => {
                                if matches!(&pat.kind, PatKind::Ident { name, .. } if name == "self")
                                {
                                    if matches!(
                                        &ty.kind,
                                        TypeExprKind::Path { segs, .. }
                                            if segs.last().map(String::as_str) == Some("Pin")
                                    ) {
                                        trait_has_pin_self = true;
                                    }
                                    true
                                } else {
                                    false
                                }
                            }
                            _ => false,
                        }
                    })
                });
            if trait_has_self_param && !args.is_empty() {
                let h0 = self.check_expr(&args[0], None)?;
                let pin_target = self
                    .sema
                    .pin_inner_ty(h0.ty)
                    .and_then(|p| self.sema.types.deref_inner(p).or(Some(p)));
                let has_local_impl = |this: &Sema, cand: TypeId| {
                    req_trait.is_some_and(|tid| {
                        this.local_trait_impl_methods
                            .contains_key(&(cand, tid, String::from(item)))
                    })
                };
                let cty = if trait_has_pin_self
                    && let Some(pt) = pin_target
                    && (has_local_impl(self.sema, pt)
                        || matches!(self.sema.types.get(pt), TypeKind::DynTrait(_))
                        || self
                            .sema
                            .find_trait_impl_method_with_trait_args(
                                pt,
                                item,
                                req_trait,
                                &resolved_trait_args,
                            )
                            .is_some())
                {
                    pt
                } else if has_local_impl(self.sema, h0.ty)
                    || self
                        .sema
                        .find_trait_impl_method_with_trait_args(
                            h0.ty,
                            item,
                            req_trait,
                            &resolved_trait_args,
                        )
                        .is_some()
                {
                    h0.ty
                } else if let Some(pt) = pin_target
                    && (has_local_impl(self.sema, pt)
                        || matches!(self.sema.types.get(pt), TypeKind::DynTrait(_))
                        || self
                            .sema
                            .find_trait_impl_method_with_trait_args(
                                pt,
                                item,
                                req_trait,
                                &resolved_trait_args,
                            )
                            .is_some())
                {
                    pt
                } else if let Some(inner) = self.sema.types.deref_inner(h0.ty)
                    && (has_local_impl(self.sema, inner)
                        || self
                            .sema
                            .find_trait_impl_method_with_trait_args(
                                inner,
                                item,
                                req_trait,
                                &resolved_trait_args,
                            )
                            .is_some())
                {
                    inner
                } else {
                    h0.ty
                };
                inferred_self_recv = Some((h0, args[0].span));
                cty
            } else if let Some(exp) = expected {
                exp
            } else {
                self.sema.resolve_type(qself, self.mod_id, self.self_ty)?
            }
        } else {
            self.sema.resolve_type(qself, self.mod_id, self.self_ty)?
        };
        if trait_args_had_infer && let Some(tid) = req_trait {
            let tdecl = self.sema.traits[tid.0 as usize].decl.clone();
            let tmod = self.sema.traits[tid.0 as usize].mod_id;
            if let Some(tm) = tdecl.items.iter().find_map(|ti| match ti {
                TraitItem::Fn(f) if f.name == item => Some(f.clone()),
                _ => None,
            }) {
                let mut inf_t = BTreeMap::new();
                let mut inf_c = BTreeMap::new();
                let mut gens = tdecl.generics.clone();
                gens.extend(tm.generics.iter().cloned());
                for (p, a) in tm.params.iter().zip(args.iter()) {
                    if let FnParam::Typed { ty: pte, .. } = p
                        && let Some(aty) = self.quick_infer_expr_ty(a).or_else(|| {
                            (!super::super::ast_util::expr_needs_inference_hint(a)
                                && !self.expr_has_unbound_generic_ret(a))
                            .then(|| self.check_expr(a, None).ok().map(|h| h.ty))
                            .flatten()
                        })
                    {
                        self.sema.unify_type_expr(
                            pte,
                            aty,
                            &gens,
                            &mut inf_t,
                            &mut inf_c,
                            tmod,
                            Some(concrete),
                        );
                    }
                }
                if let (Some(ret_te), Some(exp_ty)) = (&tm.ret, expected) {
                    self.sema.unify_type_expr(
                        ret_te,
                        exp_ty,
                        &gens,
                        &mut inf_t,
                        &mut inf_c,
                        tmod,
                        Some(concrete),
                    );
                }
                resolved_trait_args.clear();
                let mut complete = true;
                for (gp, ga) in tdecl.generics.iter().zip(trait_args.iter()) {
                    let GenericArg::Type(te) = ga else {
                        continue;
                    };
                    if !type_expr_has_infer(te)
                        && let Ok(t) = self.sema.resolve_type(te, self.mod_id, self.self_ty)
                    {
                        resolved_trait_args.push(t);
                    } else if let GenericParam::Type(__tp) = gp
                        && let TypeGenericParam { name: gname, .. } = __tp.as_ref()
                        && let Some(&raw_t) = inf_t.get(gname)
                    {
                        let adapted = if matches!(
                            &te.kind,
                            TypeExprKind::Slice(inner) if matches!(inner.kind, TypeExprKind::Infer)
                        ) {
                            match self.sema.types.get(raw_t).clone() {
                                TypeKind::Array { elem, .. } | TypeKind::Slice(elem) => {
                                    self.sema.types.intern_slice(elem)
                                }
                                _ => raw_t,
                            }
                        } else {
                            raw_t
                        };
                        resolved_trait_args.push(adapted);
                    } else {
                        complete = false;
                        break;
                    }
                }
                if !complete {
                    resolved_trait_args.clear();
                }
            }
        }
        if let Some(tid) = req_trait {
            let t_gens = self.sema.traits[tid.0 as usize].decl.generics.clone();
            let t_mod = self.sema.traits[tid.0 as usize].mod_id;
            for gp in t_gens.iter().skip(resolved_trait_args.len()) {
                if let GenericParam::Type(__tp) = gp
                    && let TypeGenericParam {
                        default: Some(def_te),
                        ..
                    } = __tp.as_ref()
                    && let Ok(def_ty) = self.sema.resolve_type(def_te, t_mod, Some(concrete))
                {
                    resolved_trait_args.push(def_ty);
                }
            }
        }
        let call_args = if inferred_self_recv.is_some() {
            &args[1..]
        } else {
            args
        };
        if req_trait.is_none() {
            if ty_args.is_empty()
                && args.len() == 1
                && item == "from_bits"
                && (concrete == TY_F32 || concrete == TY_F64)
            {
                let int_ty = if concrete == TY_F32 { TY_U32 } else { TY_U64 };
                let ha = self.check_expr(&args[0], Some(int_ty))?;
                let ha = self.coerce_expr(ha, int_ty)?;
                return Ok(HirExpr {
                    kind: HirExprKind::BuiltinFloat {
                        op: BuiltinFloatOp::FromBits,
                        lhs: Box::new(ha),
                        rhs: None,
                    },
                    ty: concrete,
                    span,
                });
            }
            if ty_args.is_empty()
                && args.len() == 1
                && item == "to_bits"
                && (concrete == TY_F32 || concrete == TY_F64)
            {
                let int_ty = if concrete == TY_F32 { TY_U32 } else { TY_U64 };
                let ha = self.check_expr(&args[0], Some(concrete))?;
                let ha = self.coerce_expr(ha, concrete)?;
                return Ok(HirExpr {
                    kind: HirExprKind::BuiltinFloat {
                        op: BuiltinFloatOp::ToBits,
                        lhs: Box::new(ha),
                        rhs: None,
                    },
                    ty: int_ty,
                    span,
                });
            }
            if (ty_args.is_empty() || item == "to_int_unchecked")
                && !args.is_empty()
                && (self.sema.types.is_int(concrete) || self.sema.types.is_float(concrete))
                && Self::is_builtin_primitive_assoc_method(item)
                && let Ok(hrecv) = self.check_expr(&args[0], Some(concrete))
                && let Ok(hrecv) = self.coerce_expr(hrecv, concrete)
                && let Some(res) = self.try_builtin_primitive_method(
                    &hrecv,
                    item,
                    ty_args,
                    &args[1..],
                    expected,
                    span,
                )?
            {
                return Ok(res);
            }
            if matches!(self.sema.types.get(concrete), TypeKind::Ptr { .. }) && !args.is_empty() {
                let (hrecv, rspan) = if let Some((h, sp)) = inferred_self_recv.take() {
                    (h, sp)
                } else {
                    let h = self.check_expr(&args[0], Some(concrete))?;
                    (self.coerce_expr(h, concrete)?, args[0].span)
                };
                return self.check_method_call_on_hir(
                    hrecv,
                    rspan,
                    item,
                    ty_args,
                    &args[1..],
                    expected,
                    span,
                    0,
                );
            }
            if matches!(
                self.sema.types.get(concrete),
                TypeKind::Slice(_) | TypeKind::Str | TypeKind::Array { .. }
            ) && !args.is_empty()
                && !matches!(item, "from" | "try_from")
            {
                let mut hrecv = if let Some((h, _)) = inferred_self_recv.clone() {
                    h
                } else {
                    self.check_expr(&args[0], None)?
                };
                while let TypeKind::Ref { inner, .. } = *self.sema.types.get(hrecv.ty)
                    && matches!(self.sema.types.get(inner), TypeKind::Ref { .. })
                {
                    let rspan = hrecv.span;
                    hrecv = HirExpr {
                        kind: HirExprKind::Unary {
                            op: UnaryOp::Deref,
                            expr: Box::new(hrecv),
                        },
                        ty: inner,
                        span: rspan,
                    };
                }
                if let Some(res) = self.try_builtin_slice_or_array_method(
                    hrecv,
                    item,
                    ty_args,
                    &args[1..],
                    expected,
                    span,
                )? {
                    return Ok(res);
                }
            }
            if ty_args.is_empty()
                && let Some(fid) = self.sema.get_inherent_method(concrete, item)
            {
                let skip_inherent_for_trait = !self.sema.subst_stack.is_empty()
                    && matches!(qself.kind, TypeExprKind::Qualified(_))
                    && args.len() == 1
                    && self.sema.fn_sigs[fid.0 as usize].params.len() == 1
                    && self
                        .quick_infer_expr_ty(&args[0])
                        .is_some_and(|a0_ty| a0_ty != self.sema.fn_sigs[fid.0 as usize].params[0])
                    && self
                        .sema
                        .find_trait_impl_method(concrete, item, None)
                        .is_some();
                if !skip_inherent_for_trait {
                    return self.call_concrete_fn(fid, args, span);
                }
            }
            if let Some((impl_idx, impl_subst, fdecl, fattrs, imp_mod, imp_file)) =
                self.sema.find_generic_impl_method(concrete, item)
            {
                let impl_generics = self.sema.generic_impls[impl_idx].block.generics.clone();
                return self.call_generic_fn_or_method(
                    MonoFnKey::ImplMethod {
                        impl_idx,
                        method_name: String::from(item),
                    },
                    imp_mod,
                    imp_file,
                    Some(concrete),
                    &impl_generics,
                    Some(&impl_subst),
                    &fdecl,
                    &fattrs,
                    ty_args,
                    None,
                    args,
                    expected,
                    span,
                );
            }
        }
        if matches!(self.sema.types.get(concrete), TypeKind::DynTrait(_))
            && req_trait.is_some()
            && !args.is_empty()
        {
            let h0 = if let Some((h, _)) = inferred_self_recv.clone() {
                h
            } else {
                self.check_expr(&args[0], None)?
            };
            if let Some((dyn_recv, dyn_ty)) = self.peel_to_dyn_ref(h0.clone())
                && let Some(res) = self.try_emit_dyn_method_call(
                    &h0,
                    dyn_recv,
                    dyn_ty,
                    req_trait,
                    item,
                    &args[1..],
                    span,
                )?
            {
                return Ok(res);
            }
        }
        if let Some(tid) = req_trait
            && let Some(&fid) =
                self.sema
                    .local_trait_impl_methods
                    .get(&(concrete, tid, String::from(item)))
        {
            if let Some((h0, _)) = inferred_self_recv.clone() {
                self.sema.ensure_rpit_fn_checked(fid)?;
                let sig = self.sema.fn_sigs[fid.0 as usize].clone();
                if sig.params.len() == 1 + call_args.len() {
                    let mut hargs = Vec::with_capacity(sig.params.len());
                    hargs.push(self.coerce_expr(h0, sig.params[0])?);
                    for (a, &pt) in call_args.iter().zip(sig.params.iter().skip(1)) {
                        let ha = self.check_expr(a, Some(pt))?;
                        hargs.push(self.coerce_expr(ha, pt)?);
                    }
                    return Ok(HirExpr {
                        kind: HirExprKind::CallDirect {
                            callee: fid,
                            args: hargs,
                        },
                        ty: sig.ret,
                        span,
                    });
                }
            } else {
                return self.call_concrete_fn(fid, args, span);
            }
        }
        let mut found_qtrait = None;
        if req_trait.is_none()
            && resolved_trait_args.is_empty()
            && let TypeExprKind::Qualified(__qt) = &qself.kind
            && let QualifiedTypeExpr {
                self_ty: q_self_te,
                trait_path: Some(q_tp),
                trait_args: q_ta,
                assoc: q_assoc,
                ..
            } = __qt.as_ref()
            && let Some(q_tid) = self.sema.resolve_trait_path(q_tp, self.mod_id)
            && let Ok(q_self_ty) = self.sema.resolve_type(q_self_te, self.mod_id, self.self_ty)
        {
            let tr = &self.sema.traits[q_tid.0 as usize];
            let tr_mod = tr.mod_id;
            let tr_gens = tr.decl.generics.clone();
            let assoc_bounds = tr.decl.items.iter().find_map(|ti| match ti {
                TraitItem::Type {
                    name,
                    trait_bound_args,
                    ..
                } if name == q_assoc => Some(trait_bound_args.clone()),
                _ => None,
            });
            if let Some(bounds) = assoc_bounds {
                let mut tr_subst = SubstEnv::default();
                let mut ti = 0usize;
                for ga in q_ta {
                    if let GenericArg::Type(ate) = ga {
                        while ti < tr_gens.len() && !matches!(tr_gens[ti], GenericParam::Type(_)) {
                            ti += 1;
                        }
                        if let Some(GenericParam::Type(__tp)) = tr_gens.get(ti)
                            && let TypeGenericParam { name, .. } = __tp.as_ref()
                            && let Ok(at) = self.sema.resolve_type(ate, self.mod_id, self.self_ty)
                        {
                            tr_subst.types.insert(name.clone(), at);
                        }
                        ti += 1;
                    }
                }
                let pushed = !tr_subst.types.is_empty();
                if pushed {
                    self.sema.subst_stack.push(tr_subst);
                }
                for (bpath, bargs) in &bounds {
                    let Some(btid) = self.sema.resolve_trait_path(bpath, tr_mod) else {
                        continue;
                    };
                    let mut rbargs = Vec::with_capacity(bargs.len());
                    let mut ok_b = true;
                    for ba in bargs {
                        if let GenericArg::Type(bte) = ba {
                            if let Ok(bt) = self.sema.resolve_type(bte, tr_mod, Some(q_self_ty)) {
                                rbargs.push(bt);
                            } else {
                                ok_b = false;
                                break;
                            }
                        }
                    }
                    if ok_b
                        && !rbargs.is_empty()
                        && let Some(m) = self.sema.find_trait_impl_method_with_trait_args(
                            concrete,
                            item,
                            Some(btid),
                            &rbargs,
                        )
                    {
                        found_qtrait = Some(m);
                        break;
                    }
                }
                if pushed {
                    self.sema.subst_stack.pop();
                }
            }
        }
        if found_qtrait.is_none() && resolved_trait_args.is_empty() && !call_args.is_empty() {
            let mut arg_tys = Vec::with_capacity(call_args.len());
            let mut all_ok = true;
            for a in call_args {
                if let Some(at) = self.quick_infer_expr_ty(a) {
                    arg_tys.push(at);
                } else if item == "try_from"
                    && call_args.len() == 1
                    && let TypeKind::Array { elem, .. } = *self.sema.types.get(concrete)
                    && matches!(
                        &a.kind,
                        ExprKind::Block { block: vb, .. }
                            if vb.tail.as_deref().is_some_and(|t| {
                                is_var_path(t, "__vec_buf") || is_var_path(t, "__vec_lit")
                            })
                    )
                    && let Some(vgid) = self.sema.core_vec_gid()
                    && let Ok(vty) = self.sema.instantiate_generic_type_mono(
                        vgid,
                        vec![MonoArg::Type(elem)],
                        a.span,
                    )
                {
                    arg_tys.push(vty);
                } else if let Ok(ha) = self.check_expr(a, None) {
                    arg_tys.push(ha.ty);
                } else {
                    all_ok = false;
                    break;
                }
            }
            if all_ok {
                if item == "extend"
                    && arg_tys.len() == 2
                    && let Some(ii_tid) = self.sema.core_trait_id("iter", "IntoIterator")
                    && let Some(item_ty) =
                        self.sema
                            .resolve_assoc_type(arg_tys[1], Some(ii_tid), "Item")
                {
                    found_qtrait = self.sema.find_trait_impl_method_with_trait_args(
                        concrete,
                        item,
                        req_trait,
                        &[item_ty],
                    );
                }
                if found_qtrait.is_none() {
                    found_qtrait = self
                        .find_assoc_trait_method_by_args(concrete, item, &arg_tys, req_trait)
                        .or_else(|| {
                            self.sema.find_trait_impl_method_with_trait_args(
                                concrete, item, req_trait, &arg_tys,
                            )
                        });
                }
            }
        }
        if found_qtrait.is_none() {
            found_qtrait = self.sema.find_trait_impl_method_with_trait_args(
                concrete,
                item,
                req_trait,
                &resolved_trait_args,
            );
        }
        if let Some((impl_idx, impl_subst, fdecl, fattrs, fn_mod, fn_file)) = found_qtrait {
            let impl_generics = self.sema.trait_impls[impl_idx].block.generics.clone();
            return self.call_generic_fn_or_method(
                MonoFnKey::TraitMethod {
                    impl_idx,
                    method_name: String::from(item),
                },
                fn_mod,
                fn_file,
                Some(concrete),
                &impl_generics,
                Some(&impl_subst),
                &fdecl,
                &fattrs,
                ty_args,
                inferred_self_recv,
                call_args,
                expected,
                span,
            );
        }
        // Fallback for `<T as Clone>::clone(&x)` on closures, fn pointers, Copy types, or
        // structural-clone values without an explicit `impl Clone`.
        if item == "clone"
            && ty_args.is_empty()
            && (req_trait.is_none() || req_trait == self.sema.core_trait_id("clone", "Clone"))
        {
            let harg = if let Some((h0, _)) = inferred_self_recv {
                Some(h0)
            } else if call_args.len() == 1 {
                let ref_ty = self.sema.types.intern_ref(false, concrete);
                Some(self.check_expr(&call_args[0], Some(ref_ty))?)
            } else {
                None
            };
            if let Some(harg) = harg {
                let derefed = if self.sema.types.deref_inner(harg.ty) == Some(concrete) {
                    HirExpr {
                        kind: HirExprKind::Unary {
                            op: UnaryOp::Deref,
                            expr: Box::new(harg.clone()),
                        },
                        ty: concrete,
                        span,
                    }
                } else if harg.ty == concrete {
                    harg.clone()
                } else {
                    let ref_ty = self.sema.types.intern_ref(false, concrete);
                    let coerced = self.coerce_expr(harg.clone(), ref_ty)?;
                    HirExpr {
                        kind: HirExprKind::Unary {
                            op: UnaryOp::Deref,
                            expr: Box::new(coerced),
                        },
                        ty: concrete,
                        span,
                    }
                };
                if !self.sema.type_needs_drop(concrete) {
                    return Ok(self.materialize_copy_clone(derefed, span));
                }
                return self.emit_structural_clone(harg, derefed, span);
            }
        }
        let targs_desc = if resolved_trait_args.is_empty() {
            String::new()
        } else {
            let ts: Vec<String> = resolved_trait_args
                .iter()
                .map(|&t| self.sema.types.type_name(t))
                .collect();
            alloc::format!("<{}>", ts.join(", "))
        };
        Err(RustError::new(
            Phase::Sema,
            span,
            format!(
                "no method `{item}{targs_desc}` found for `{}`",
                self.sema.types.type_name(concrete)
            ),
        ))
    }
}
