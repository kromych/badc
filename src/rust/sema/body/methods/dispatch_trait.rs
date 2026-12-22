//! Trait-method probing, disambiguation, and call emission for a receiver auto-deref candidate.

use super::*;

impl<'a> BodyChecker<'a> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_dispatch_trait_method_for_target(
        &mut self,
        hrecv: &HirExpr,
        stripped_recv: &HirExpr,
        recv_span: Span,
        target_self: TypeId,
        method: &str,
        ty_args: &[GenericArg],
        args: &[Expr],
        mut expected: Option<TypeId>,
        skip_inherent_for_type_param: bool,
        prefer_ref_trait_over_prim: bool,
        span: Span,
    ) -> Result<Option<HirExpr>, RustError> {
        if expected.is_none()
            && method == "as_ref"
            && args.is_empty()
            && ty_args.is_empty()
            && self.scopes.len() <= 2
            && let Some(target_ty) = self.rpit_deref_target
        {
            expected = Some(self.sema.types.intern_ref(false, target_ty));
        }
        let recv_var_name_for_clone: Option<String> = match &hrecv.kind {
            HirExprKind::Local(lid) => Some(self.locals[lid.0 as usize].name.clone()),
            HirExprKind::Field { field_idx, .. } => self.captured_env.as_ref().and_then(|ce| {
                ce.vars
                    .iter()
                    .find(|(_, cv)| cv.field_idx == *field_idx)
                    .map(|(n, _)| n.clone())
            }),
            HirExprKind::Unary {
                op: UnaryOp::Deref,
                expr: inner,
            } => match &inner.kind {
                HirExprKind::Field { field_idx, .. } => self.captured_env.as_ref().and_then(|ce| {
                    ce.vars
                        .iter()
                        .find(|(_, cv)| cv.field_idx == *field_idx)
                        .map(|(n, _)| n.clone())
                }),
                _ => None,
            },
            _ => None,
        };
        let clone_tid_opt = (method == "clone")
            .then(|| self.sema.core_trait_id("clone", "Clone"))
            .flatten();
        let recv_tp_has_clone = clone_tid_opt.is_some_and(|ctid| {
            recv_var_name_for_clone
                .as_ref()
                .is_some_and(|vn| self.type_param_vars.contains(vn))
                && self
                    .ty_trait_bound_hints
                    .get(&target_self)
                    .is_some_and(|hs| hs.iter().any(|(t, _)| *t == ctid))
        });
        let prefer_ref_clone = method == "clone"
            && matches!(
                self.sema.types.get(target_self),
                TypeKind::Ref { mutable: false, inner }
                    if expected == Some(target_self)
                        || (recv_tp_has_clone && expected != Some(*inner))
            );
        if method == "clone"
            && args.is_empty()
            && ty_args.is_empty()
            && !prefer_ref_clone
            && self
                .sema
                .opaque_alias_underlying
                .contains_key(&stripped_recv.ty)
            && !self.sema.type_needs_drop(stripped_recv.ty)
        {
            return Ok(Some(
                self.materialize_copy_clone(stripped_recv.clone(), span),
            ));
        }
        let prefer_ref_borrow = matches!(method, "borrow" | "borrow_mut")
            && args.is_empty()
            && matches!(self.sema.types.get(target_self), TypeKind::Ref { .. })
            && expected
                .and_then(|e| self.sema.types.deref_inner(e))
                .is_some_and(|ei| ei == target_self);
        let mut trait_probes: Vec<(TypeId, Option<bool>)> = vec![(target_self, Some(false))];
        if prefer_ref_clone || prefer_ref_borrow {
            trait_probes.push((target_self, Some(true)));
        }
        if let TypeKind::Ref {
            mutable: recv_mut,
            inner,
        } = self.sema.types.get(target_self).clone()
        {
            if recv_mut {
                let imm_ref = self.sema.types.intern_ref(false, inner);
                trait_probes.push((imm_ref, Some(false)));
            }
            if recv_mut
                && (method == "clone" || (method == "to_owned" && expected != Some(inner)))
                && let TypeKind::Ref {
                    mutable: false,
                    inner: inner2,
                } = *self.sema.types.get(inner)
                && !matches!(self.sema.types.get(inner2), TypeKind::DynTrait(_))
            {
                trait_probes.push((inner2, Some(true)));
            }
            let inner_has_inherent = !skip_inherent_for_type_param
                && !prefer_ref_trait_over_prim
                && (self
                    .sema
                    .get_inherent_method(inner, method)
                    .is_some_and(|fid| {
                        matches!(
                            self.sema.fn_sigs[fid.0 as usize].self_param,
                            Some((is_ref, is_mut)) if !(is_ref && is_mut && !recv_mut)
                        )
                    })
                    || self
                        .sema
                        .find_generic_impl_method(inner, method)
                        .is_some_and(|(impl_idx, _, fdecl, _, imp_mod, _)| {
                            let is_foreign_private = self.sema.modules[self.mod_id].crate_root
                                != self.sema.modules[imp_mod].crate_root
                                && self.sema.generic_impls[impl_idx]
                                    .block
                                    .items
                                    .iter()
                                    .any(|it| {
                                        matches!(&it.kind, ItemKind::Fn(fd) if fd.name == method)
                                            && matches!(it.vis, crate::rust::ast::Vis::Private)
                                    });
                            !is_foreign_private
                                && fdecl.params.len() == args.len() + 1
                                && matches!(
                                    fdecl.params.first(),
                                    Some(FnParam::SelfParam { is_ref, is_mut, .. })
                                        if !(*is_ref && *is_mut && !recv_mut)
                                )
                        }));
            if !inner_has_inherent && !(method == "clone" && self.sema.types.is_unsized(inner)) {
                trait_probes.push((inner, Some(true)));
            }
            if recv_mut && self.sema.types.is_unsized(inner) {
                let imm_ref = self.sema.types.intern_ref(false, inner);
                trait_probes.push((imm_ref, Some(true)));
            }
            if let TypeKind::Array { elem, .. } = self.sema.types.get(inner).clone() {
                let sl = self.sema.types.intern_slice(elem);
                trait_probes.push((sl, Some(true)));
                let sl_ref = self.sema.types.intern_ref(recv_mut, sl);
                trait_probes.push((sl_ref, Some(false)));
                trait_probes.push((sl_ref, Some(true)));
                if recv_mut {
                    let imm_sl_ref = self.sema.types.intern_ref(false, sl);
                    trait_probes.push((imm_sl_ref, Some(false)));
                    trait_probes.push((imm_sl_ref, Some(true)));
                }
            }
        }
        if !(prefer_ref_clone || prefer_ref_borrow) {
            trait_probes.push((target_self, Some(true)));
        }
        if !matches!(self.sema.types.get(target_self), TypeKind::Ref { .. }) {
            let imm_ref = self.sema.types.intern_ref(false, target_self);
            let mut_ref = self.sema.types.intern_ref(true, target_self);
            trait_probes.push((imm_ref, Some(false)));
            trait_probes.push((mut_ref, Some(false)));
            if let TypeKind::Array { elem, .. } = self.sema.types.get(target_self).clone() {
                let sl = self.sema.types.intern_slice(elem);
                trait_probes.push((sl, Some(true)));
                let imm_sl_ref = self.sema.types.intern_ref(false, sl);
                let mut_sl_ref = self.sema.types.intern_ref(true, sl);
                trait_probes.push((imm_sl_ref, Some(false)));
                trait_probes.push((mut_sl_ref, Some(false)));
            }
        }
        if let TypeKind::Ptr {
            mutable: true,
            inner,
        } = self.sema.types.get(target_self).clone()
        {
            let const_ptr = self.sema.types.intern_ptr(false, inner);
            trait_probes.push((const_ptr, Some(false)));
            trait_probes.push((const_ptr, Some(true)));
        }
        let (is_direct_param_bound, recv_is_concrete_local, param_bound_hints): (
            bool,
            bool,
            Vec<(TraitId, Vec<TypeId>)>,
        ) = {
            let recv_var_name: Option<String> = match &hrecv.kind {
                HirExprKind::Local(lid) => Some(self.locals[lid.0 as usize].name.clone()),
                HirExprKind::Field { field_idx, .. } => self.captured_env.as_ref().and_then(|ce| {
                    ce.vars
                        .iter()
                        .find(|(_, cv)| cv.field_idx == *field_idx)
                        .map(|(n, _)| n.clone())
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
                                .map(|(n, _)| n.clone())
                        })
                    }
                    _ => None,
                },
                _ => None,
            };
            let is_direct_param_bound = recv_var_name
                .as_ref()
                .is_some_and(|vn| self.param_trait_bound_hints.contains_key(vn));
            let recv_is_concrete_local = recv_var_name
                .as_ref()
                .is_some_and(|vn| !self.type_param_vars.contains(vn));
            let mut hints = if let Some(ref vname) = recv_var_name {
                self.param_trait_bound_hints
                    .get(vname)
                    .cloned()
                    .unwrap_or_default()
            } else {
                Vec::new()
            };
            if hints.is_empty()
                && let HirExprKind::CallDirect { callee, .. } = &hrecv.kind
                && let Some((owner_ty, owner_tids, ret_tids)) =
                    self.sema.fn_ret_assoc_bounds.get(callee)
                && self.type_param_trait_bounds.iter().any(|(gname, btids)| {
                    btids.iter().any(|bt| owner_tids.contains(bt))
                        && self
                            .sema
                            .subst_stack
                            .iter()
                            .rev()
                            .any(|s| s.types.get(gname) == Some(owner_ty))
                })
            {
                hints.extend(ret_tids.iter().map(|&tid| (tid, Vec::new())));
            }
            if hints.is_empty()
                && let HirExprKind::Field {
                    base, field_idx, ..
                } = &hrecv.kind
            {
                let mut bcur = base.ty;
                while let Some(inner) = self.sema.types.deref_inner(bcur) {
                    bcur = inner;
                }
                if let Some(bgid) = self.sema.mono_type_origin.get(&bcur).map(|(g, _)| *g) {
                    let tpl = self.sema.generic_types[bgid.0 as usize].clone();
                    let field_te_opt = match &tpl.kind {
                        GenericTypeKind::Struct(sd) => match &sd.kind {
                            StructKind::Named(fs) => fs.get(*field_idx).map(|f| f.ty.clone()),
                            StructKind::Tuple(fs) => fs.get(*field_idx).map(|f| f.ty.clone()),
                            StructKind::Unit => None,
                        },
                        _ => None,
                    };
                    if let Some(TypeExpr {
                        kind: TypeExprKind::Path { segs, args: fa },
                        ..
                    }) = field_te_opt
                        && fa.is_empty()
                        && segs.len() == 2 && let Some(GenericParam::Type(__tp)) = tpl.generics.iter().find(
                        |gp| matches!(gp, GenericParam::Type(__tp1) if { let TypeGenericParam { name, .. } = __tp1.as_ref(); name == &segs[0] }),
                    ) && let TypeGenericParam {
                        trait_bounds,
                        ..
                    } = __tp.as_ref() {
                        let aname = &segs[1];
                        let mut seen = Vec::new();
                        for bp in trait_bounds {
                            if let Some(tid) = self.sema.resolve_trait_path(bp, tpl.mod_id) {
                                for stid in self.sema.collect_supertraits(tid) {
                                    let tr = self.sema.traits[stid.0 as usize].clone();
                                    for it in &tr.decl.items {
                                        if let TraitItem::Type {
                                            name: tname,
                                            trait_bound_args,
                                            ..
                                        } = it
                                            && tname == aname
                                        {
                                            for (abp, _) in trait_bound_args {
                                                if let Some(ab_tid) =
                                                    self.sema.resolve_trait_path(abp, tr.mod_id)
                                                {
                                                    for sup in self.sema.collect_supertraits(ab_tid)
                                                    {
                                                        if !seen.contains(&sup) {
                                                            seen.push(sup);
                                                            hints.push((sup, Vec::new()));
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if hints.is_empty() {
                if let Some(v) = self.ty_trait_bound_hints.get(&target_self) {
                    hints.extend(v.iter().cloned());
                }
                let mut cur = target_self;
                while let Some(inner) = self.sema.types.deref_inner(cur) {
                    if let Some(v) = self.ty_trait_bound_hints.get(&inner) {
                        hints.extend(v.iter().cloned());
                    }
                    cur = inner;
                }
            } else {
                let mut extra: Vec<(TraitId, Vec<TypeId>)> = Vec::new();
                let mut extra_append: Vec<(TraitId, Vec<TypeId>)> = Vec::new();
                let mut cur_opt = Some(target_self);
                while let Some(cur) = cur_opt {
                    if let Some(v) = self.ty_trait_bound_hints.get(&cur) {
                        for h in v {
                            if !h.1.is_empty()
                                && hints.iter().any(|(t, a)| *t == h.0 && a.is_empty())
                            {
                                if !hints.contains(h) && !extra.contains(h) {
                                    extra.push(h.clone());
                                }
                            } else if !recv_is_concrete_local
                                && cur == target_self
                                && !hints.iter().any(|(t, _)| *t == h.0)
                                && !extra.contains(h)
                                && !extra_append.contains(h)
                            {
                                extra_append.push(h.clone());
                            }
                        }
                    }
                    cur_opt = self.sema.types.deref_inner(cur);
                }
                if !extra.is_empty() {
                    extra.extend(hints);
                    hints = extra;
                }
                if !extra_append.is_empty() {
                    hints.extend(extra_append);
                }
            }
            (is_direct_param_bound, recv_is_concrete_local, hints)
        };
        let deref_has_inherent_borrow =
            matches!(method, "borrow" | "borrow_mut") && args.is_empty() && {
                let base_ty = self
                    .sema
                    .types
                    .deref_inner(target_self)
                    .unwrap_or(target_self);
                let smart_inner = self
                    .sema
                    .box_inner_ty(base_ty)
                    .or_else(|| self.sema.rc_inner_ty(base_ty));
                expected.and_then(|e| self.sema.types.deref_inner(e)) != smart_inner
                    && smart_inner.is_some_and(|si| {
                        self.sema.get_inherent_method(si, method).is_some()
                            || self.sema.find_generic_impl_method(si, method).is_some()
                    })
            };
        for (probe_idx, &(tr_self, want_ref_opt)) in trait_probes.iter().enumerate() {
            if !is_direct_param_bound
                && recv_is_concrete_local
                && matches!(
                    method,
                    "len"
                        | "is_empty"
                        | "first"
                        | "last"
                        | "split_first"
                        | "split_last"
                        | "as_ptr"
                        | "as_mut_ptr"
                )
                && matches!(
                    self.sema.types.get(tr_self),
                    TypeKind::Ref { inner, .. }
                        if matches!(self.sema.types.get(*inner), TypeKind::Slice(_))
                )
            {
                continue;
            }
            let mut found_tr = None;
            for (btid, bargs) in &param_bound_hints {
                if method == "extend"
                    && args.len() == 1
                    && bargs.len() == 1
                    && Some(*btid) == self.sema.core_trait_id("iter", "Extend")
                    && let Some(ii_tid) = self.sema.core_trait_id("iter", "IntoIterator")
                    && let Some(aty) = self.quick_infer_expr_ty(&args[0])
                    && let Some(item_ty) = self.sema.resolve_assoc_type(aty, Some(ii_tid), "Item")
                    && item_ty != bargs[0]
                {
                    continue;
                }
                let tdecl = &self.sema.traits[btid.0 as usize].decl;
                if let Some(TraitItem::Fn(tf)) = tdecl.items.iter().find(|it| {
                    matches!(
                        it,
                        TraitItem::Fn(f)
                            if f.name == method
                                && f.params.len() == args.len() + 1
                                && f.generics.len() >= ty_args.len()
                    )
                }) {
                    enum RetArg0Kind {
                        Direct,
                        Ref,
                        WrapperArg0,
                    }
                    let ret_matches_arg0 = |ret_opt: Option<&TypeExpr>, g0: &str| {
                        let rt = ret_opt?;
                        match &rt.kind {
                            TypeExprKind::Path { segs, args }
                                if segs.len() == 1 && args.is_empty() && segs[0] == g0 =>
                            {
                                Some(RetArg0Kind::Direct)
                            }
                            TypeExprKind::Ref { inner, .. }
                                if matches!(
                                    &inner.kind,
                                    TypeExprKind::Path { segs, args }
                                        if segs.len() == 1 && args.is_empty() && segs[0] == g0
                                ) =>
                            {
                                Some(RetArg0Kind::Ref)
                            }
                            TypeExprKind::Path { args, .. }
                                if matches!(
                                    args.first(),
                                    Some(GenericArg::Type(TypeExpr {
                                        kind: TypeExprKind::Path { segs, args: ia },
                                        ..
                                    })) if segs.len() == 1 && ia.is_empty() && segs[0] == g0
                                ) =>
                            {
                                Some(RetArg0Kind::WrapperArg0)
                            }
                            _ => None,
                        }
                    };
                    let ret_arg0_kind = if bargs.len() <= 1
                        && let Some(GenericParam::Type(__tp)) = tdecl.generics.first()
                        && let TypeGenericParam { name: g0, .. } = __tp.as_ref()
                    {
                        ret_matches_arg0(tf.ret.as_ref(), g0)
                    } else {
                        None
                    };
                    let p1_is_ref_opt = if bargs.len() == 1
                        && args.len() == 1
                        && let Some(GenericParam::Type(__tp)) = tdecl.generics.first()
                        && let TypeGenericParam { name: g0, .. } = __tp.as_ref()
                        && let Some(FnParam::Typed { ty: p1_te, .. }) = tf.params.get(1)
                    {
                        match &p1_te.kind {
                            TypeExprKind::Path { segs, args: pa }
                                if segs.len() == 1 && pa.is_empty() && segs[0] == *g0 =>
                            {
                                Some(false)
                            }
                            TypeExprKind::Ref { inner, .. }
                                if matches!(
                                    &inner.kind,
                                    TypeExprKind::Path { segs, args: pa }
                                        if segs.len() == 1 && pa.is_empty() && segs[0] == *g0
                                ) =>
                            {
                                Some(true)
                            }
                            _ => None,
                        }
                    } else {
                        None
                    };
                    if ret_arg0_kind.is_none()
                        && bargs.len() >= 2
                        && let Some(exp) = expected
                        && let Some(TypeExpr {
                            kind:
                                TypeExprKind::Path {
                                    segs: rsegs,
                                    args: rargs,
                                },
                            ..
                        }) = &tf.ret
                        && rsegs.len() == 1
                        && rargs.is_empty()
                        && let Some(ret_gp_idx) = tdecl.generics.iter().position(
                            |gp| matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == &rsegs[0] }),
                        )
                        && let Some(&hint_ret_ty) = bargs.get(ret_gp_idx)
                        && hint_ret_ty != exp
                    {
                        let mut exp_bargs = bargs.clone();
                        exp_bargs[ret_gp_idx] = exp;
                        if let Some(exp_tr) = self.sema.find_trait_impl_method_ex(
                            tr_self,
                            method,
                            Some(*btid),
                            &exp_bargs,
                            true,
                        ) {
                            found_tr = Some(exp_tr);
                            break;
                        }
                        continue;
                    }
                    if let Some(kind) = ret_arg0_kind
                        && let Some(exp) = expected
                    {
                        let exp_arg = match kind {
                            RetArg0Kind::Direct => Some(exp),
                            RetArg0Kind::Ref => self.sema.types.deref_inner(exp),
                            RetArg0Kind::WrapperArg0 => {
                                self.sema.mono_type_origin.get(&exp).and_then(|(_, margs)| {
                                    match margs.first() {
                                        Some(MonoArg::Type(t)) => Some(*t),
                                        _ => None,
                                    }
                                })
                            }
                        };
                        if let Some(ea) = exp_arg
                            && bargs.first() != Some(&ea)
                            && (bargs.is_empty()
                                || !is_direct_param_bound
                                || matches!(kind, RetArg0Kind::Direct)
                                || param_bound_hints
                                    .iter()
                                    .any(|(tid, ba)| tid == btid && ba.as_slice() == [ea]))
                        {
                            if let Some(exp_tr) = self.sema.find_trait_impl_method_ex(
                                tr_self,
                                method,
                                Some(*btid),
                                &[ea],
                                true,
                            ) {
                                found_tr = Some(exp_tr);
                                break;
                            }
                            if matches!(kind, RetArg0Kind::WrapperArg0) {
                                continue;
                            }
                        }
                    }
                    if method == "try_into"
                        && bargs.len() == 1
                        && let Some(exp) = expected
                        && let TypeKind::Enum(et) = self.sema.types.get(exp).clone()
                        && let Some(ok_v) = et
                            .variants
                            .iter()
                            .find(|v| v.name == "Ok" && v.fields.len() == 1)
                        && bargs[0] != ok_v.fields[0].ty
                    {
                        continue;
                    }
                    if let Some(p1_is_ref) = p1_is_ref_opt
                        && let Some(raw_aty) = self.quick_infer_expr_ty(&args[0])
                    {
                        let eff_aty = if p1_is_ref {
                            self.sema.types.deref_inner(raw_aty).unwrap_or(raw_aty)
                        } else {
                            raw_aty
                        };
                        if eff_aty != bargs[0] {
                            if let Some(arg_tr) = self.sema.find_trait_impl_method_ex(
                                tr_self,
                                method,
                                Some(*btid),
                                &[eff_aty],
                                true,
                            ) {
                                found_tr = Some(arg_tr);
                                break;
                            }
                            continue;
                        }
                    }
                    found_tr = self.sema.find_trait_impl_method_ex(
                        tr_self,
                        method,
                        Some(*btid),
                        bargs,
                        true,
                    );
                    if found_tr.is_some() {
                        break;
                    }
                }
            }
            if found_tr.is_none()
                && !param_bound_hints.is_empty()
                && trait_probes[probe_idx + 1..]
                    .iter()
                    .any(|&(later_self, _)| {
                        param_bound_hints.iter().any(|(btid, bargs)| {
                            self.sema
                                .find_trait_impl_method_ex(
                                    later_self,
                                    method,
                                    Some(*btid),
                                    bargs,
                                    true,
                                )
                                .is_some()
                        })
                    })
            {
                continue;
            }
            if found_tr.is_none()
                && matches!(method, "borrow" | "borrow_mut")
                && args.is_empty()
                && let Some(exp) = expected
                && let Some(exp_inner) = self.sema.types.deref_inner(exp)
                && let Some(btid) = self.sema.core_trait_id(
                    "borrow",
                    if method == "borrow_mut" {
                        "BorrowMut"
                    } else {
                        "Borrow"
                    },
                )
            {
                found_tr = self.sema.find_trait_impl_method_ex(
                    tr_self,
                    method,
                    Some(btid),
                    &[exp_inner],
                    true,
                );
            }
            if found_tr.is_none()
                && method == "extend"
                && args.len() == 1
                && let Some(ext_tid) = self.sema.core_trait_id("iter", "Extend")
            {
                let slice_ref_hint = self
                    .sema
                    .vec_elem_ty(tr_self)
                    .filter(|&et| {
                        self.sema.types.is_numeric(et)
                            && super::super::ast_util::expr_has_untyped_num_lit(&args[0])
                    })
                    .and_then(|et| {
                        let is_ref_slice_expr = |e: &Expr| {
                            matches!(
                                &e.kind,
                                ExprKind::Unary {
                                    op: UnaryOp::AddrOf,
                                    expr: sub,
                                } if matches!(
                                    &sub.kind,
                                    ExprKind::Array(_)
                                        | ExprKind::ArrayRepeat { .. }
                                        | ExprKind::Index { .. }
                                )
                            )
                        };
                        let looks_slice_ref = is_ref_slice_expr(&args[0])
                            || matches!(
                                &args[0].kind,
                                ExprKind::Match { arms, .. }
                                    if arms.iter().any(|a| is_ref_slice_expr(&a.body))
                            );
                        looks_slice_ref.then(|| {
                            let sl = self.sema.types.intern_slice(et);
                            self.sema.types.intern_ref(false, sl)
                        })
                    });
                let ii_tid = self.sema.core_trait_id("iter", "IntoIterator");
                let resolve_item = |this: &mut Self, aty: TypeId| {
                    ii_tid.and_then(|tid| this.sema.resolve_assoc_type(aty, Some(tid), "Item"))
                };
                let item_ty_opt = slice_ref_hint
                    .and_then(|sh| self.check_expr(&args[0], Some(sh)).ok().map(|h| h.ty))
                    .and_then(|t| resolve_item(self, t))
                    .or_else(|| {
                        self.quick_infer_expr_ty(&args[0])
                            .and_then(|t| resolve_item(self, t))
                    })
                    .or_else(|| {
                        self.check_expr(&args[0], None)
                            .ok()
                            .map(|h| h.ty)
                            .and_then(|t| resolve_item(self, t))
                    })
                    .or_else(|| {
                        self.sema
                            .vec_elem_ty(tr_self)
                            .and_then(|et| {
                                self.check_iter_expr_with_item_hint(&args[0], et)
                                    .ok()
                                    .map(|h| h.ty)
                            })
                            .and_then(|t| resolve_item(self, t))
                    });
                if let Some(item_ty) = item_ty_opt {
                    found_tr = self.sema.find_trait_impl_method_ex(
                        tr_self,
                        method,
                        Some(ext_tid),
                        &[item_ty],
                        true,
                    );
                }
                if found_tr.is_none()
                    && let Some(et) = self.sema.vec_elem_ty(tr_self)
                {
                    if let Ok(h_hinted) = self.check_iter_expr_with_item_hint(&args[0], et)
                        && let Some(hint_item) = resolve_item(self, h_hinted.ty)
                    {
                        found_tr = self.sema.find_trait_impl_method_ex(
                            tr_self,
                            method,
                            Some(ext_tid),
                            &[hint_item],
                            true,
                        );
                    }
                    if found_tr.is_none() && item_ty_opt.is_none() {
                        found_tr = self.sema.find_trait_impl_method_ex(
                            tr_self,
                            method,
                            Some(ext_tid),
                            &[et],
                            true,
                        );
                    }
                }
            }
            if found_tr.is_none()
                && param_bound_hints.is_empty()
                && matches!(
                    method,
                    "len"
                        | "is_empty"
                        | "first"
                        | "last"
                        | "split_first"
                        | "split_last"
                        | "as_ptr"
                        | "as_mut_ptr"
                )
                && matches!(
                    self.sema.types.get(tr_self),
                    TypeKind::Ref { inner, .. }
                        if matches!(self.sema.types.get(*inner), TypeKind::Slice(_))
                )
            {
                continue;
            }
            if found_tr.is_none()
                && param_bound_hints.is_empty()
                && matches!(
                    method,
                    "get"
                        | "get_mut"
                        | "iter"
                        | "iter_mut"
                        | "first"
                        | "last"
                        | "len"
                        | "is_empty"
                        | "split_first"
                        | "split_last"
                        | "as_ptr"
                        | "as_mut_ptr"
                )
                && !matches!(
                    self.sema
                        .types
                        .get(self.sema.types.deref_inner(tr_self).unwrap_or(tr_self)),
                    TypeKind::Slice(_)
                )
            {
                let deref_tid = self.sema.core_trait_id("ops", "Deref");
                let mut dcur = tr_self;
                let mut deref_to_slice = false;
                for _ in 0..4 {
                    let next_ty = self
                        .sema
                        .types
                        .deref_inner(dcur)
                        .or_else(|| self.sema.box_inner_ty(dcur))
                        .or_else(|| self.sema.rc_inner_ty(dcur))
                        .or_else(|| {
                            deref_tid.and_then(|dtid| {
                                self.sema.resolve_assoc_type(dcur, Some(dtid), "Target")
                            })
                        });
                    let Some(nt) = next_ty else {
                        break;
                    };
                    if nt == dcur {
                        break;
                    }
                    dcur = nt;
                    if matches!(self.sema.types.get(dcur), TypeKind::Slice(_)) {
                        deref_to_slice = true;
                        break;
                    }
                }
                if deref_to_slice {
                    continue;
                }
            }
            let mut local_generic_tids: Vec<TraitId> = Vec::new();
            if found_tr.is_none() {
                let mut local_tids: Vec<TraitId> = Vec::new();
                for &tid in self.sema.modules[self.mod_id].traits.values() {
                    let tr = &self.sema.traits[tid.0 as usize];
                    if tr.decl.items.iter().any(|it| {
                        matches!(
                            it,
                            TraitItem::Fn(f)
                                if f.name == method && f.generics.len() >= ty_args.len()
                        )
                    }) {
                        if tr.decl.generics.is_empty() {
                            if !local_tids.contains(&tid) {
                                local_tids.push(tid);
                            }
                        } else if !local_generic_tids.contains(&tid) {
                            local_generic_tids.push(tid);
                        }
                    }
                }
                let has_local_generic = !local_generic_tids.is_empty();
                local_tids.sort_unstable();
                local_generic_tids.sort_unstable();
                if local_tids.is_empty()
                    && !has_local_generic
                    && !(matches!(method, "as_ref" | "as_mut")
                        && self.sema.box_inner_ty(tr_self).is_some())
                {
                    let deref_tid = self.sema.core_trait_id("ops", "Deref");
                    let mut dcur = tr_self;
                    let mut deref_has_inherent = false;
                    for _ in 0..4 {
                        let next_ty = self
                            .sema
                            .types
                            .deref_inner(dcur)
                            .or_else(|| self.sema.box_inner_ty(dcur))
                            .or_else(|| self.sema.rc_inner_ty(dcur))
                            .or_else(|| {
                                deref_tid.and_then(|dtid| {
                                    self.sema.resolve_assoc_type(dcur, Some(dtid), "Target")
                                })
                            });
                        let Some(nt) = next_ty else {
                            break;
                        };
                        if nt == dcur {
                            break;
                        }
                        dcur = nt;
                        if self
                            .sema
                            .get_inherent_method(dcur, method)
                            .is_some_and(|fid| {
                                self.sema.fn_sigs[fid.0 as usize].self_param.is_some()
                            })
                            || self
                                .sema
                                .find_generic_impl_method(dcur, method)
                                .is_some_and(|(impl_idx, _, fd, _, imp_mod, _)| {
                                    let is_foreign_private = self.sema.modules[self.mod_id]
                                        .crate_root
                                        != self.sema.modules[imp_mod].crate_root
                                        && self.sema.generic_impls[impl_idx]
                                            .block
                                            .items
                                            .iter()
                                            .any(|it| {
                                                matches!(
                                                    &it.kind,
                                                    ItemKind::Fn(f) if f.name == method
                                                ) && matches!(
                                                    it.vis,
                                                    crate::rust::ast::Vis::Private
                                                )
                                            });
                                    !is_foreign_private
                                        && matches!(
                                            fd.params.first(),
                                            Some(FnParam::SelfParam { .. })
                                        )
                                })
                        {
                            deref_has_inherent = true;
                            break;
                        }
                    }
                    if deref_has_inherent {
                        continue;
                    }
                }
                if !local_tids.is_empty() && !has_local_generic {
                    let mut matches_found = Vec::new();
                    for &tid in &local_tids {
                        if let Some(m) = self.sema.find_trait_impl_method_ex(
                            tr_self,
                            method,
                            Some(tid),
                            &[],
                            true,
                        ) {
                            let arb_self_mismatch = matches!(
                                m.2.params.first(),
                                Some(FnParam::Typed { pat, ty: ste, .. })
                                    if matches!(&pat.kind, PatKind::Ident { name, .. } if name == "self")
                                        && self
                                            .try_resolve_under(
                                                ste,
                                                m.4,
                                                Some(tr_self),
                                                Some(&m.1),
                                                &BTreeMap::new(),
                                                &BTreeMap::new(),
                                            )
                                            .is_some_and(|exp_self| {
                                                let is_double_wrap = (self.sema.rc_inner_ty(exp_self)
                                                    == Some(tr_self)
                                                    && self.sema.rc_inner_ty(tr_self).is_some())
                                                    || (self.sema.box_inner_ty(exp_self)
                                                        == Some(tr_self)
                                                        && self.sema.box_inner_ty(tr_self).is_some());
                                                is_double_wrap
                                                    && exp_self != hrecv.ty
                                                    && self.sema.types.deref_inner(hrecv.ty)
                                                        != Some(exp_self)
                                            })
                            );
                            if !arb_self_mismatch {
                                matches_found.push(m);
                            }
                        }
                    }
                    if matches_found.is_empty() {
                        let later_probe_has_local =
                            trait_probes[probe_idx + 1..]
                                .iter()
                                .any(|&(later_self, _)| {
                                    local_tids.iter().any(|&tid| {
                                        self.sema
                                            .find_trait_impl_method_ex(
                                                later_self,
                                                method,
                                                Some(tid),
                                                &[],
                                                true,
                                            )
                                            .is_some()
                                    })
                                });
                        let mut deref_has_local = false;
                        if !later_probe_has_local {
                            let deref_tid = self.sema.core_trait_id("ops", "Deref");
                            let mut dcur = tr_self;
                            for _ in 0..4 {
                                let next_ty = self
                                    .sema
                                    .types
                                    .deref_inner(dcur)
                                    .or_else(|| self.sema.box_inner_ty(dcur))
                                    .or_else(|| self.sema.rc_inner_ty(dcur))
                                    .or_else(|| {
                                        deref_tid.and_then(|dtid| {
                                            self.sema.resolve_assoc_type(dcur, Some(dtid), "Target")
                                        })
                                    });
                                let Some(nt) = next_ty else {
                                    break;
                                };
                                if nt == dcur {
                                    break;
                                }
                                dcur = nt;
                                if local_tids.iter().any(|&tid| {
                                    self.sema
                                        .find_trait_impl_method_ex(
                                            dcur,
                                            method,
                                            Some(tid),
                                            &[],
                                            true,
                                        )
                                        .is_some()
                                }) || self.sema.get_inherent_method(dcur, method).is_some_and(
                                    |fid| self.sema.fn_sigs[fid.0 as usize].self_param.is_some(),
                                ) || self
                                    .sema
                                    .find_generic_impl_method(dcur, method)
                                    .is_some_and(|(_, _, fd, ..)| {
                                        matches!(fd.params.first(), Some(FnParam::SelfParam { .. }))
                                    })
                                {
                                    deref_has_local = true;
                                    break;
                                }
                            }
                        }
                        let expected_matches_direct = expected.is_some_and(|exp_ty| {
                            matches_found.iter().any(|m| {
                                let (_, ref imp_subst, ref fdecl, _, fn_mod, _) = *m;
                                fdecl.generics.is_empty()
                                    && fdecl.ret.as_ref().is_some_and(|ret_te| {
                                        self.try_resolve_under(
                                            ret_te,
                                            fn_mod,
                                            Some(tr_self),
                                            Some(imp_subst),
                                            &BTreeMap::new(),
                                            &BTreeMap::new(),
                                        ) == Some(exp_ty)
                                    })
                            })
                        });
                        let expected_matches_ref_ret =
                            matches!(method, "borrow" | "borrow_mut" | "as_ref" | "as_mut")
                                && expected
                                    .and_then(|e| self.sema.types.deref_inner(e))
                                    .is_some_and(|ei| {
                                        self.sema
                                            .find_trait_impl_method_ex(
                                                tr_self,
                                                method,
                                                None,
                                                &[ei],
                                                true,
                                            )
                                            .is_some()
                                    });
                        if (later_probe_has_local || deref_has_local)
                            && !expected_matches_direct
                            && !expected_matches_ref_ret
                        {
                            continue;
                        }
                    }
                    if !ty_args.is_empty() {
                        matches_found.retain(|m| m.2.generics.len() >= ty_args.len());
                    }
                    if matches_found.len() == 1 {
                        if matches_found[0].2.params.len() == args.len() + 1 {
                            found_tr = matches_found.into_iter().next();
                        }
                    } else if matches_found.len() > 1 {
                        let arity_ok: Vec<_> = matches_found
                            .iter()
                            .filter(|m| m.2.params.len() == args.len() + 1)
                            .cloned()
                            .collect();
                        if !arity_ok.is_empty() {
                            matches_found = arity_ok;
                        }
                        if matches_found.len() == 1 {
                            found_tr = matches_found.first().cloned();
                        }
                        if found_tr.is_none() && matches_found.len() > 1 && !args.is_empty() {
                            let arg_tys: Vec<Option<TypeId>> =
                                args.iter().map(|a| self.quick_infer_expr_ty(a)).collect();
                            if arg_tys.iter().any(Option::is_some) {
                                let arg_matched: Vec<_> = matches_found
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
                                                    Some(tr_self),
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
                                                    ) if !rm || *am => {
                                                        ri == ai
                                                            || matches!(
                                                                (
                                                                    self.sema.types.get(*ri),
                                                                    self.sema.types.get(*ai)
                                                                ),
                                                                (
                                                                    TypeKind::Slice(e1),
                                                                    TypeKind::Array { elem: e2, .. }
                                                                ) if e1 == e2
                                                            )
                                                    }
                                                    _ => false,
                                                }
                                            },
                                        )
                                    })
                                    .cloned()
                                    .collect();
                                if arg_matched.len() == 1 {
                                    found_tr = arg_matched.into_iter().next();
                                } else if !arg_matched.is_empty()
                                    && arg_matched.len() < matches_found.len()
                                {
                                    matches_found = arg_matched;
                                }
                            }
                        }
                        if found_tr.is_none()
                            && let Some(exp_ty) = expected
                        {
                            for m in &matches_found {
                                let (_, ref imp_subst, ref fdecl, _, fn_mod, _) = *m;
                                if fdecl.generics.is_empty()
                                    && let Some(ref ret_te) = fdecl.ret
                                    && self.try_resolve_under(
                                        ret_te,
                                        fn_mod,
                                        Some(tr_self),
                                        Some(imp_subst),
                                        &BTreeMap::new(),
                                        &BTreeMap::new(),
                                    ) == Some(exp_ty)
                                {
                                    found_tr = Some(m.clone());
                                    break;
                                }
                            }
                        }
                        if found_tr.is_none()
                            && let Some(itid) = self.impl_trait_id
                        {
                            let it_mod = self.sema.traits[itid.0 as usize].mod_id;
                            let assoc_bound_tids: Vec<TraitId> = self.sema.traits[itid.0 as usize]
                                .decl
                                .items
                                .iter()
                                .filter_map(|it| match it {
                                    TraitItem::Type {
                                        trait_bound_args, ..
                                    } => Some(trait_bound_args.clone()),
                                    _ => None,
                                })
                                .flatten()
                                .filter_map(|(bp, _)| self.sema.resolve_trait_path(&bp, it_mod))
                                .collect();
                            if !assoc_bound_tids.is_empty() {
                                found_tr = matches_found
                                    .iter()
                                    .find(|(imp_idx, _, _, _, _, _)| {
                                        self.sema.trait_impls[*imp_idx]
                                            .trait_id
                                            .is_some_and(|tid| assoc_bound_tids.contains(&tid))
                                    })
                                    .cloned();
                            }
                        }
                        if found_tr.is_none() {
                            found_tr = matches_found
                                .iter()
                                .find(|(imp_idx, _, _, _, _, _)| {
                                    let imp = &self.sema.trait_impls[*imp_idx];
                                    imp.resolved_target.is_some()
                                        || !matches!(
                                            &imp.block.target.kind,
                                            TypeExprKind::Path { segs, args }
                                                if segs.len() == 1 && args.is_empty()
                                        )
                                })
                                .cloned()
                                .or_else(|| matches_found.into_iter().next());
                        }
                    }
                }
            }
            if found_tr.is_none() && !args.is_empty() && !matches!(method, "into" | "try_into") {
                let cand_sig =
                    self.find_trait_method_by_sig(tr_self, method, ty_args.len(), args, expected);
                if let Some((fidx, ..)) = cand_sig {
                    let out_of_scope = !local_generic_tids.is_empty()
                        && !matches!(
                            method,
                            "into"
                                | "try_into"
                                | "into_deserializer"
                                | "as_ref"
                                | "as_mut"
                                | "borrow"
                                | "borrow_mut"
                        )
                        && self.sema.trait_impls[fidx].trait_id.is_some_and(|ftid| {
                            self.impl_trait_id != Some(ftid)
                                && !self.sema.modules[self.mod_id]
                                    .traits
                                    .values()
                                    .any(|&t| t == ftid)
                        });
                    if !out_of_scope {
                        found_tr = cand_sig;
                    }
                }
            }
            if found_tr.is_none()
                && !local_generic_tids.is_empty()
                && args.len() == 1
                && let Some(a0_ty) = self.quick_infer_expr_ty(&args[0])
            {
                let a0_deref = self.sema.types.deref_inner(a0_ty);
                'local_arg: for &ltid in &local_generic_tids {
                    for cand_arg in [Some(a0_ty), a0_deref].into_iter().flatten() {
                        if let Some(m) = self.sema.find_trait_impl_method_ex(
                            tr_self,
                            method,
                            Some(ltid),
                            &[cand_arg],
                            true,
                        ) {
                            found_tr = Some(m);
                            break 'local_arg;
                        }
                    }
                }
            }
            let exp_ty_unbound_arg0 = |sema: &crate::rust::sema::Sema,
                                       fidx: usize,
                                       fdecl: &FnDecl|
             -> bool {
                let imp = &sema.trait_impls[fidx];
                let Some(GenericArg::Type(TypeExpr {
                    kind: TypeExprKind::Path { segs, args: pa },
                    ..
                })) = imp
                    .block
                    .trait_path
                    .as_ref()
                    .and_then(|(_, targs)| targs.first())
                else {
                    return false;
                };
                if segs.len() != 1
                        || !pa.is_empty()
                        || !imp.block.generics.iter().any(
                            |gp| matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == &segs[0] }),
                        )
                    {
                        return false;
                    }
                let pname = &segs[0];
                if super::super::ast_util::type_expr_mentions_ident(&imp.block.target, pname) {
                    return false;
                }
                if fdecl
                    .ret
                    .as_ref()
                    .is_some_and(|rt| super::super::ast_util::type_expr_mentions_ident(rt, pname))
                {
                    return false;
                }
                if let Some(tid) = imp.trait_id
                    && let Some(GenericParam::Type(__tp)) =
                        sema.traits[tid.0 as usize].decl.generics.first()
                    && let TypeGenericParam { name: tr_p0, .. } = __tp.as_ref()
                    && fdecl.ret.as_ref().is_some_and(|rt| {
                        super::super::ast_util::type_expr_mentions_ident(rt, tr_p0)
                    })
                {
                    return false;
                }
                true
            };
            if found_tr.is_none()
                && !local_generic_tids.is_empty()
                && let Some(ok_ty) = self.try_ok_hint.or_else(|| {
                    expected.map(|exp| {
                        if let Some((egid, emargs)) = self.sema.mono_type_origin.get(&exp)
                            && (Some(*egid) == self.sema.core_result_gid()
                                || Some(*egid) == self.sema.core_option_gid())
                            && let Some(&MonoArg::Type(inner_ok)) = emargs.first()
                        {
                            inner_ok
                        } else {
                            exp
                        }
                    })
                })
            {
                for &ltid in &local_generic_tids {
                    if let Some(m) = self.sema.find_trait_impl_method_ex(
                        tr_self,
                        method,
                        Some(ltid),
                        &[ok_ty],
                        true,
                    ) && !exp_ty_unbound_arg0(self.sema, m.0, &m.2)
                    {
                        found_tr = Some(m);
                        break;
                    }
                }
            }
            let check_out_of_scope = !local_generic_tids.is_empty()
                && !matches!(
                    method,
                    "into"
                        | "try_into"
                        | "into_deserializer"
                        | "as_ref"
                        | "as_mut"
                        | "borrow"
                        | "borrow_mut"
                );
            let is_out_of_scope_tr =
                |sema: &Sema, mod_id: usize, impl_tid: Option<TraitId>, fidx: usize| -> bool {
                    check_out_of_scope
                        && sema.trait_impls[fidx].trait_id.is_some_and(|ftid| {
                            impl_tid != Some(ftid)
                                && !sema.modules[mod_id].traits.values().any(|&t| t == ftid)
                        })
                };
            if found_tr.is_none()
                && !matches!(method, "into" | "try_into")
                && let Some(itid) = self.impl_trait_id
            {
                let it_mod = self.sema.traits[itid.0 as usize].mod_id;
                let mut assoc_bound_tids: Vec<TraitId> = Vec::new();
                for it in &self.sema.traits[itid.0 as usize].decl.items {
                    if let TraitItem::Type {
                        trait_bound_args, ..
                    } = it
                    {
                        for (bp, _) in trait_bound_args {
                            if let Some(tid) = self.sema.resolve_trait_path(bp, it_mod)
                                && !assoc_bound_tids.contains(&tid)
                            {
                                assoc_bound_tids.push(tid);
                            }
                        }
                    }
                }
                let mut ab_matches = Vec::new();
                for tid in assoc_bound_tids {
                    if let Some(m) =
                        self.sema
                            .find_trait_impl_method_ex(tr_self, method, Some(tid), &[], true)
                        && m.2.params.len() == args.len() + 1
                    {
                        ab_matches.push(m);
                    }
                }
                if ab_matches.len() == 1 {
                    found_tr = ab_matches.into_iter().next();
                }
            }
            if found_tr.is_none() && !matches!(method, "into" | "try_into") {
                found_tr =
                    self.find_trait_method_by_sig(tr_self, method, ty_args.len(), args, expected);
                if let Some((fidx, ..)) = found_tr
                    && is_out_of_scope_tr(self.sema, self.mod_id, self.impl_trait_id, fidx)
                {
                    found_tr = None;
                }
            }
            if found_tr.is_none()
                && args.len() == 1
                && let Some(aty) = self.quick_infer_expr_ty(&args[0])
            {
                found_tr = self.find_ref_aware_trait_method(tr_self, method, aty, true);
                if let Some((fidx, ..)) = found_tr
                    && is_out_of_scope_tr(self.sema, self.mod_id, self.impl_trait_id, fidx)
                {
                    found_tr = None;
                }
            }
            if found_tr.is_none()
                && let Some(exp_ty) = expected
            {
                let is_ref_ret_trait =
                    matches!(method, "borrow" | "borrow_mut" | "as_ref" | "as_mut");
                if is_ref_ret_trait && let Some(inner) = self.sema.types.deref_inner(exp_ty) {
                    found_tr =
                        self.sema
                            .find_trait_impl_method_ex(tr_self, method, None, &[inner], true);
                    // If `&T` doesn't implement `Borrow<U>` / `AsRef<U>` directly but
                    // auto-deref `T` does, skip `&T` so the deref chain reaches `T`.
                    if found_tr.is_none()
                        && let Some(derefed_self) = self.sema.types.deref_inner(tr_self)
                        && self
                            .sema
                            .find_trait_impl_method_ex(derefed_self, method, None, &[inner], true)
                            .is_some()
                    {
                        continue;
                    }
                }
                if found_tr.is_none() && method != "try_into" {
                    found_tr =
                        self.sema
                            .find_trait_impl_method_ex(tr_self, method, None, &[exp_ty], true);
                    if let Some((fidx, _, ref fdecl, ..)) = found_tr
                        && (is_out_of_scope_tr(self.sema, self.mod_id, self.impl_trait_id, fidx)
                            || exp_ty_unbound_arg0(self.sema, fidx, fdecl))
                    {
                        found_tr = None;
                    }
                }
                if found_tr.is_none()
                    && args.len() == 1
                    && let Some(aty) = self.quick_infer_expr_ty(&args[0])
                {
                    found_tr = self.sema.find_trait_impl_method_ex(
                        tr_self,
                        method,
                        None,
                        &[aty, exp_ty],
                        true,
                    );
                }
                if found_tr.is_none()
                    && !is_ref_ret_trait
                    && let Some(inner) = self.sema.types.deref_inner(exp_ty)
                {
                    found_tr =
                        self.sema
                            .find_trait_impl_method_ex(tr_self, method, None, &[inner], true);
                    if let Some((fidx, _, ref fdecl, ..)) = found_tr
                        && (is_out_of_scope_tr(self.sema, self.mod_id, self.impl_trait_id, fidx)
                            || exp_ty_unbound_arg0(self.sema, fidx, fdecl))
                    {
                        found_tr = None;
                    }
                }
                if found_tr.is_none()
                    && method == "try_into"
                    && args.is_empty()
                    && let Some(ti_tid) = self.sema.core_trait_id("convert", "TryInto")
                    && let TypeKind::Enum(et) = self.sema.types.get(exp_ty).clone()
                    && let Some(ok_v) = et
                        .variants
                        .iter()
                        .find(|v| v.name == "Ok" && v.fields.len() == 1)
                {
                    let target_ok = ok_v.fields[0].ty;
                    let has_try_from =
                        self.sema
                            .core_trait_id("convert", "TryFrom")
                            .is_some_and(|tf_tid| {
                                self.sema
                                    .find_trait_impl_method_with_trait_args(
                                        target_ok,
                                        "try_from",
                                        Some(tf_tid),
                                        &[tr_self],
                                    )
                                    .is_some()
                            });
                    if !has_try_from {
                        found_tr = self.sema.find_trait_impl_method_ex(
                            tr_self,
                            method,
                            Some(ti_tid),
                            &[target_ok],
                            true,
                        );
                    }
                }
                if found_tr.is_none()
                    && let Some((_, exp_margs)) = self.sema.mono_type_origin.get(&exp_ty).cloned()
                    && exp_margs.len() == 1
                    && let MonoArg::Type(inner_arg) = exp_margs[0]
                {
                    found_tr = self.sema.find_trait_impl_method_ex(
                        tr_self,
                        method,
                        None,
                        &[inner_arg],
                        true,
                    );
                }
                if found_tr.is_none()
                    && let Some((bgid, bmargs)) = self.sema.mono_type_origin.get(&exp_ty).cloned()
                    && self.sema.generic_types[bgid.0 as usize].name == "Bound"
                    && bmargs.len() == 1
                    && let MonoArg::Type(b_inner) = bmargs[0]
                {
                    let elem = self.sema.types.deref_inner(b_inner).unwrap_or(b_inner);
                    found_tr =
                        self.sema
                            .find_trait_impl_method_ex(tr_self, method, None, &[elem], true);
                }
            }
            if found_tr.is_none() && method != "try_into" && !local_generic_tids.is_empty() {
                self.sema.sync_trait_impl_index();
                let mut gen_matches = Vec::new();
                for &tid in &local_generic_tids {
                    let cands = self.sema.collect_trait_impl_candidates(tid, tr_self);
                    let mut matching_impls = 0usize;
                    for imp_idx in cands {
                        let (rt, imp_mod, blk) = {
                            let imp = &self.sema.trait_impls[imp_idx];
                            (
                                imp.resolved_target,
                                imp.mod_id,
                                alloc::rc::Rc::clone(&imp.block),
                            )
                        };
                        let matches_self = rt == Some(tr_self)
                            || (rt.is_none()
                                && self
                                    .sema
                                    .match_impl_target(&blk.generics, &blk.target, tr_self, imp_mod)
                                    .is_some());
                        if matches_self {
                            matching_impls += 1;
                            if matching_impls > 1 {
                                break;
                            }
                        }
                    }
                    if matching_impls == 1
                        && let Some(m) = self.sema.find_trait_impl_method_ex(
                            tr_self,
                            method,
                            Some(tid),
                            &[],
                            true,
                        )
                        && m.2.params.len() == args.len() + 1
                    {
                        gen_matches.push(m);
                    }
                }
                if gen_matches.len() == 1 {
                    found_tr = gen_matches.into_iter().next();
                }
            }
            if found_tr.is_none()
                && method == "try_into"
                && args.is_empty()
                && let Some(ti_tid) = self.sema.core_trait_id("convert", "TryInto")
                && let Some(target_ok) = expected
                    .and_then(|exp_ty| match self.sema.types.get(exp_ty) {
                        TypeKind::Enum(et) => et
                            .variants
                            .iter()
                            .find(|v| v.name == "Ok" && v.fields.len() == 1)
                            .map(|v| v.fields[0].ty),
                        _ => None,
                    })
                    .or(self.try_ok_hint)
            {
                let has_try_from =
                    self.sema
                        .core_trait_id("convert", "TryFrom")
                        .is_some_and(|tf_tid| {
                            self.sema
                                .find_trait_impl_method_with_trait_args(
                                    target_ok,
                                    "try_from",
                                    Some(tf_tid),
                                    &[tr_self],
                                )
                                .is_some()
                        });
                if has_try_from {
                    continue;
                }
                found_tr = self.sema.find_trait_impl_method_ex(
                    tr_self,
                    method,
                    Some(ti_tid),
                    &[target_ok],
                    true,
                );
            }
            if found_tr.is_none()
                && method == "into_deserializer"
                && args.is_empty()
                && let Some(err_ty) = self.try_err_hint.or_else(|| {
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
                })
            {
                found_tr =
                    self.sema
                        .find_trait_impl_method_ex(tr_self, method, None, &[err_ty], true);
            }
            if found_tr.is_none() {
                // Prefer non-generic traits explicitly in scope in the current module/block
                // over foreign traits (e.g. `use crate::util::primitives::IteratorIndexExt`).
                let mut local_tids: Vec<TraitId> = Vec::new();
                for &tid in self.sema.modules[self.mod_id].traits.values() {
                    let tr = &self.sema.traits[tid.0 as usize];
                    if tr.decl.generics.is_empty()
                        && tr.decl.items.iter().any(|it| {
                            matches!(
                                it,
                                TraitItem::Fn(f)
                                    if f.name == method && f.generics.len() >= ty_args.len()
                            )
                        })
                        && !local_tids.contains(&tid)
                    {
                        local_tids.push(tid);
                    }
                }
                if let Some(itid) = self.impl_trait_id {
                    for tid in self.sema.collect_supertraits(itid) {
                        let tr = &self.sema.traits[tid.0 as usize];
                        if tr.decl.generics.is_empty()
                            && tr.decl.items.iter().any(|it| {
                                matches!(
                                    it,
                                    TraitItem::Fn(f)
                                        if f.name == method
                                            && f.generics.len() >= ty_args.len()
                                )
                            })
                            && !local_tids.contains(&tid)
                        {
                            local_tids.push(tid);
                        }
                    }
                }
                local_tids.sort_unstable();
                let mut matches_found = Vec::new();
                for tid in local_tids {
                    if let Some(m) =
                        self.sema
                            .find_trait_impl_method_ex(tr_self, method, Some(tid), &[], true)
                    {
                        matches_found.push(m);
                    }
                }
                if matches_found.len() > 1 && !args.is_empty() {
                    let arg_is_non_callable: Vec<bool> = args
                        .iter()
                        .map(|a| {
                            if super::super::ast_util::expr_is_closure_like(a) {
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
                        .collect();
                    let filtered: Vec<_> = matches_found
                        .iter()
                        .filter(|(_, _, fdecl, _, _, _)| {
                            let typed_ps: Vec<&TypeExpr> = fdecl
                                .params
                                .iter()
                                .filter_map(|p| match p {
                                    FnParam::Typed { ty, .. } => Some(ty),
                                    _ => None,
                                })
                                .collect();
                            if typed_ps.len() != args.len() {
                                return false;
                            }
                            for (pte, &non_call) in typed_ps.iter().zip(arg_is_non_callable.iter())
                            {
                                if !non_call {
                                    continue;
                                }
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
                                if expects_fn {
                                    return false;
                                }
                            }
                            true
                        })
                        .cloned()
                        .collect();
                    if !filtered.is_empty() {
                        matches_found = filtered;
                    }
                }
                if matches_found.len() > 1 {
                    let arity_ok: Vec<_> = matches_found
                        .iter()
                        .filter(|m| m.2.params.len() == args.len() + 1)
                        .cloned()
                        .collect();
                    if !arity_ok.is_empty() {
                        matches_found = arity_ok;
                    }
                }
                if matches_found.len() == 1 {
                    if matches_found[0].2.params.len() == args.len() + 1 {
                        found_tr = matches_found.into_iter().next();
                    }
                } else if matches_found.len() > 1 {
                    let arg_tys: Vec<Option<TypeId>> =
                        args.iter().map(|a| self.quick_infer_expr_ty(a)).collect();
                    if arg_tys.iter().any(Option::is_some) {
                        let arg_matched: Vec<_> = matches_found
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
                                            Some(tr_self),
                                            Some(imp_subst),
                                            &BTreeMap::new(),
                                            &BTreeMap::new(),
                                        ) else {
                                            return true;
                                        };
                                        if rpty == aty {
                                            return true;
                                        }
                                        match (self.sema.types.get(rpty), self.sema.types.get(aty))
                                        {
                                            (
                                                TypeKind::Ref {
                                                    mutable: rm,
                                                    inner: ri,
                                                },
                                                TypeKind::Ref {
                                                    mutable: am,
                                                    inner: ai,
                                                },
                                            ) if !rm || *am => {
                                                ri == ai
                                                    || matches!(
                                                        (
                                                            self.sema.types.get(*ri),
                                                            self.sema.types.get(*ai)
                                                        ),
                                                        (
                                                            TypeKind::Slice(e1),
                                                            TypeKind::Array { elem: e2, .. }
                                                        ) if e1 == e2
                                                    )
                                            }
                                            _ => false,
                                        }
                                    },
                                )
                            })
                            .cloned()
                            .collect();
                        if arg_matched.len() == 1 {
                            found_tr = arg_matched.into_iter().next();
                        } else if !arg_matched.is_empty() && arg_matched.len() < matches_found.len()
                        {
                            matches_found = arg_matched;
                        }
                    }
                    if found_tr.is_none()
                        && let Some(exp_ty) = expected
                    {
                        for m in &matches_found {
                            let (_, ref imp_subst, ref fdecl, _, fn_mod, _) = *m;
                            if fdecl.generics.is_empty()
                                && let Some(ref ret_te) = fdecl.ret
                                && self.try_resolve_under(
                                    ret_te,
                                    fn_mod,
                                    Some(tr_self),
                                    Some(imp_subst),
                                    &BTreeMap::new(),
                                    &BTreeMap::new(),
                                ) == Some(exp_ty)
                            {
                                found_tr = Some(m.clone());
                                break;
                            }
                        }
                    }
                    if found_tr.is_none()
                        && let Some(itid) = self.impl_trait_id
                    {
                        let it_mod = self.sema.traits[itid.0 as usize].mod_id;
                        let assoc_bound_tids: Vec<TraitId> = self.sema.traits[itid.0 as usize]
                            .decl
                            .items
                            .iter()
                            .filter_map(|it| match it {
                                TraitItem::Type {
                                    trait_bound_args, ..
                                } => Some(trait_bound_args.clone()),
                                _ => None,
                            })
                            .flatten()
                            .filter_map(|(bp, _)| self.sema.resolve_trait_path(&bp, it_mod))
                            .collect();
                        if !assoc_bound_tids.is_empty() {
                            found_tr = matches_found
                                .iter()
                                .find(|(imp_idx, _, _, _, _, _)| {
                                    self.sema.trait_impls[*imp_idx]
                                        .trait_id
                                        .is_some_and(|tid| assoc_bound_tids.contains(&tid))
                                })
                                .cloned();
                        }
                    }
                    if found_tr.is_none() {
                        // Prefer concrete / non-blanket trait impl over blanket impl.
                        found_tr = matches_found
                            .iter()
                            .find(|(imp_idx, _, _, _, _, _)| {
                                let imp = &self.sema.trait_impls[*imp_idx];
                                imp.resolved_target.is_some()
                                    || !matches!(
                                        &imp.block.target.kind,
                                        TypeExprKind::Path { segs, args }
                                            if segs.len() == 1
                                                && args.is_empty()
                                                && imp.block.generics.iter().any(|gp| {
                                                    matches!(
                                                        gp,
                                                        GenericParam::Type(__tp)
                                                            if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == &segs[0] })
                                                })
                                    )
                            })
                            .cloned()
                            .or_else(|| matches_found.into_iter().next());
                    }
                }
            }
            if found_tr.is_none()
                && !local_generic_tids.is_empty()
                && !matches!(
                    method,
                    "into"
                        | "try_into"
                        | "into_deserializer"
                        | "as_ref"
                        | "as_mut"
                        | "borrow"
                        | "borrow_mut"
                )
            {
                self.sema.sync_trait_impl_index();
                let mut gen_matches = Vec::new();
                for &tid in &local_generic_tids {
                    let cands = self.sema.collect_trait_impl_candidates(tid, tr_self);
                    let mut matching_impls = 0usize;
                    let mut concrete_matching_impls = 0usize;
                    for imp_idx in cands {
                        let (rt, imp_mod, blk) = {
                            let imp = &self.sema.trait_impls[imp_idx];
                            (
                                imp.resolved_target,
                                imp.mod_id,
                                alloc::rc::Rc::clone(&imp.block),
                            )
                        };
                        let is_blanket_target = rt.is_none()
                            && matches!(
                                &blk.target.kind,
                                TypeExprKind::Path { segs, args }
                                    if segs.len() == 1
                                        && args.is_empty()
                                        && blk.generics.iter().any(|gp| {
                                            matches!(
                                                gp,
                                                GenericParam::Type(__tp)
                                                    if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == &segs[0] })
                                        })
                            );
                        let c_targs = blk
                            .trait_path
                            .as_ref()
                            .map_or(&[][..], |(_, a)| a.as_slice());
                        let matches_self = rt == Some(tr_self)
                            || (rt.is_none()
                                && self
                                    .sema
                                    .match_impl_target_with_trait_args_where(
                                        &blk.generics,
                                        &blk.target,
                                        tr_self,
                                        Some(tid),
                                        c_targs,
                                        &[],
                                        &blk.where_assoc_bounds,
                                        &blk.where_trait_bounds,
                                        imp_mod,
                                        true,
                                    )
                                    .is_some());
                        if matches_self {
                            matching_impls += 1;
                            if !is_blanket_target {
                                concrete_matching_impls += 1;
                                if concrete_matching_impls > 1 {
                                    break;
                                }
                            }
                        }
                    }
                    if (concrete_matching_impls == 1
                        || (concrete_matching_impls == 0 && matching_impls == 1))
                        && let Some(m) = self.sema.find_trait_impl_method_ex(
                            tr_self,
                            method,
                            Some(tid),
                            &[],
                            true,
                        )
                        && m.2.params.len() == args.len() + 1
                    {
                        gen_matches.push(m);
                    }
                }
                if gen_matches.len() == 1 {
                    found_tr = gen_matches.into_iter().next();
                }
            }
            if found_tr.is_none() {
                let deref_has_str_builtin = {
                    let base_ty = self.sema.types.deref_inner(tr_self).unwrap_or(tr_self);
                    self.sema.is_string_ty(base_ty)
                        && matches!(
                            method,
                            "find"
                                | "rfind"
                                | "contains"
                                | "starts_with"
                                | "ends_with"
                                | "strip_prefix"
                                | "strip_suffix"
                                | "trim_prefix"
                                | "trim_suffix"
                                | "split"
                                | "rsplit"
                                | "split_once"
                                | "rsplit_once"
                                | "splitn"
                                | "rsplitn"
                                | "split_terminator"
                                | "rsplit_terminator"
                                | "split_inclusive"
                                | "split_whitespace"
                                | "split_ascii_whitespace"
                                | "trim"
                                | "trim_start"
                                | "trim_end"
                                | "trim_matches"
                                | "trim_start_matches"
                                | "trim_end_matches"
                                | "matches"
                                | "rmatches"
                                | "match_indices"
                                | "rmatch_indices"
                                | "replace"
                                | "replacen"
                                | "chars"
                                | "char_indices"
                                | "bytes"
                                | "lines"
                                | "encode_utf16"
                                | "is_ascii"
                                | "is_char_boundary"
                                | "eq_ignore_ascii_case"
                                | "to_ascii_lowercase"
                                | "to_ascii_uppercase"
                                | "to_lowercase"
                                | "to_uppercase"
                                | "repeat"
                                | "parse"
                                | "escape_debug"
                                | "escape_default"
                                | "escape_unicode"
                        )
                };
                if !deref_has_str_builtin {
                    let op_arg_ty = if args.len() == 1
                        && matches!(
                            method,
                            "add"
                                | "sub"
                                | "mul"
                                | "div"
                                | "rem"
                                | "bitand"
                                | "bitor"
                                | "bitxor"
                                | "shl"
                                | "shr"
                                | "add_assign"
                                | "sub_assign"
                                | "mul_assign"
                                | "div_assign"
                                | "rem_assign"
                                | "bitand_assign"
                                | "bitor_assign"
                                | "bitxor_assign"
                                | "shl_assign"
                                | "shr_assign"
                                | "set"
                        ) {
                        self.quick_infer_expr_ty(&args[0])
                    } else {
                        None
                    };
                    found_tr = op_arg_ty
                        .and_then(|a0| {
                            self.sema
                                .find_trait_impl_method_ex(tr_self, method, None, &[a0], true)
                        })
                        .or_else(|| {
                            if method == "try_into"
                                || (matches!(method, "as_ref" | "as_mut")
                                    && matches!(
                                        self.sema.types.get(tr_self),
                                        TypeKind::Ref { inner, .. }
                                            if !self.sema.types.is_unsized(*inner)
                                    ))
                            {
                                return None;
                            }
                            if !local_generic_tids.is_empty()
                                && !matches!(
                                    method,
                                    "into"
                                        | "try_into"
                                        | "into_deserializer"
                                        | "as_ref"
                                        | "as_mut"
                                        | "borrow"
                                        | "borrow_mut"
                                )
                            {
                                for &ltid in &local_generic_tids {
                                    if !self.sema.traits[ltid.0 as usize].decl.items.iter().any(
                                        |it| matches!(it, TraitItem::Fn(fd) if fd.name == method),
                                    ) {
                                        continue;
                                    }
                                    if let Some(m) = self.sema.find_trait_impl_method_ex(
                                        tr_self,
                                        method,
                                        Some(ltid),
                                        &[],
                                        true,
                                    ) && m.2.params.len() == args.len() + 1
                                    {
                                        return Some(m);
                                    }
                                }
                            }
                            self.sema
                                .find_trait_impl_method_ex(tr_self, method, None, &[], true)
                        })
                        .or_else(|| {
                            for (_, bargs) in &param_bound_hints {
                                if bargs.is_empty() {
                                    continue;
                                }
                                if let Some(m) = self
                                    .sema
                                    .find_trait_impl_method_ex(tr_self, method, None, bargs, true)
                                {
                                    return Some(m);
                                }
                            }
                            None
                        });
                    if let Some((ref f_idx, _, ref fdecl, _, _, _)) = found_tr
                        && (fdecl.params.len() != args.len() + 1
                            || fdecl.generics.len() < ty_args.len())
                    {
                        let bad_tid = self.sema.trait_impls[*f_idx].trait_id;
                        let alt_tids: Vec<TraitId> = self
                            .sema
                            .traits
                            .iter()
                            .enumerate()
                            .filter_map(|(i, tr)| {
                                let tid = TraitId(i as u32);
                                (Some(tid) != bad_tid
                                    && tr.decl.items.iter().any(|it| {
                                        matches!(
                                            it,
                                            TraitItem::Fn(f)
                                                if f.name == method
                                                    && f.params.len() == args.len() + 1
                                                    && f.generics.len() >= ty_args.len()
                                        )
                                    }))
                                .then_some(tid)
                            })
                            .collect();
                        let mut alt_found = None;
                        for &alt_tid in &alt_tids {
                            if let Some(m) = self.sema.find_trait_impl_method_ex(
                                tr_self,
                                method,
                                Some(alt_tid),
                                &[],
                                true,
                            ) {
                                alt_found = Some(m);
                                break;
                            }
                        }
                        if alt_found.is_some() {
                            found_tr = alt_found;
                        } else {
                            let later_probe_has_alt =
                                trait_probes[probe_idx + 1..]
                                    .iter()
                                    .any(|&(later_self, _)| {
                                        alt_tids.iter().any(|&alt_tid| {
                                            self.sema
                                                .find_trait_impl_method_ex(
                                                    later_self,
                                                    method,
                                                    Some(alt_tid),
                                                    &[],
                                                    true,
                                                )
                                                .is_some()
                                        })
                                    });
                            let base_deref = self
                                .sema
                                .types
                                .deref_inner(target_self)
                                .unwrap_or(target_self);
                            if later_probe_has_alt
                                || self
                                    .sema
                                    .core_trait_id("ops", "Deref")
                                    .and_then(|dtid| {
                                        self.sema.resolve_assoc_type(
                                            base_deref,
                                            Some(dtid),
                                            "Target",
                                        )
                                    })
                                    .is_some()
                            {
                                found_tr = None;
                            }
                        }
                    }
                    if let Some((ref f_idx, _, ref fdecl, _, _, _)) = found_tr
                        && !args.is_empty()
                    {
                        let expects_fn_mismatch = {
                            let typed_ps: Vec<&TypeExpr> = fdecl
                                .params
                                .iter()
                                .filter_map(|p| match p {
                                    FnParam::Typed { ty, .. } => Some(ty),
                                    _ => None,
                                })
                                .collect();
                            typed_ps.len() == args.len()
                                && typed_ps.iter().zip(args.iter()).any(|(pte, a)| {
                                    let wants_fn = match &pte.kind {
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
                                    if !wants_fn || super::super::ast_util::expr_is_closure_like(a) {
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
                                        && self
                                            .sema
                                            .core_trait_id("ops", "FnOnce")
                                            .is_none_or(|ftid| {
                                                self.sema
                                                    .find_trait_impl_method(
                                                        inner,
                                                        "call_once",
                                                        Some(ftid),
                                                    )
                                                    .is_none()
                                            })
                                })
                        };
                        if expects_fn_mismatch {
                            let bad_tid = self.sema.trait_impls[*f_idx].trait_id;
                            let alt_tids: Vec<TraitId> = self
                                .sema
                                .traits
                                .iter()
                                .enumerate()
                                .filter_map(|(i, tr)| {
                                    let tid = TraitId(i as u32);
                                    (Some(tid) != bad_tid
                                        && tr.decl.items.iter().any(
                                            |it| matches!(it, TraitItem::Fn(f) if f.name == method),
                                        ))
                                    .then_some(tid)
                                })
                                .collect();
                            for alt_tid in alt_tids {
                                if let Some(m) = self.sema.find_trait_impl_method_ex(
                                    tr_self,
                                    method,
                                    Some(alt_tid),
                                    &[],
                                    true,
                                ) {
                                    found_tr = Some(m);
                                    break;
                                }
                            }
                        }
                    }
                }
            }
            // Disambiguate multiple impls of the same generic trait for `tr_self`
            // (e.g. `ArraySplitMap<I, O, 4, 4>` vs `ArraySplitMap<I, O, 8, 2>` for `[u8; 16]`)
            // using concrete callable argument parameter types or expected return array length.
            if let Some((cur_idx, ref cur_subst, ref cur_fdecl, _, cur_mod, _)) = found_tr
                && !args.is_empty()
                && let Some(cur_tid) = self.sema.trait_impls[cur_idx].trait_id
            {
                let cur_typed_ps: Vec<&TypeExpr> = cur_fdecl
                    .params
                    .iter()
                    .filter_map(|p| match p {
                        FnParam::Typed { ty, .. } => Some(ty),
                        _ => None,
                    })
                    .collect();
                let extract_fn_bound = |fdecl: &FnDecl, pte: &TypeExpr| -> Option<FnBound> {
                    match &pte.kind {
                        TypeExprKind::ImplFn(fb) => Some(fb.as_ref().clone()),
                        TypeExprKind::Path { segs, args: pargs }
                            if segs.len() == 1 && pargs.is_empty() =>
                        {
                            fdecl.generics.iter().find_map(|g| match g {
                                GenericParam::Type(__tp)
                                    if let TypeGenericParam {
                                        name,
                                        fn_bound: Some(fb),
                                        ..
                                    } = __tp.as_ref()
                                        && name == &segs[0] =>
                                {
                                    Some(fb.clone())
                                }
                                _ => None,
                            })
                        }
                        _ => None,
                    }
                };
                let impl_fn_slot =
                    cur_typed_ps
                        .iter()
                        .zip(args.iter())
                        .enumerate()
                        .find_map(|(pi, (pte, a))| {
                            let fb = extract_fn_bound(cur_fdecl, pte)?;
                            if !fb.params.is_empty()
                                && !super::super::ast_util::expr_is_closure_like(a)
                            {
                                Some((pi, fb))
                            } else {
                                None
                            }
                        });
                if let Some((pi, cur_fb)) = impl_fn_slot
                    && let Ok(ha) = self.check_expr(&args[pi], None)
                    && let Some(arg_fps) = match self.sema.types.get(ha.ty).clone() {
                        TypeKind::FnPtr(fp) => Some(fp.params),
                        TypeKind::DynTrait(dt) => dt.fn_sig.map(|(ps, _)| ps),
                        _ => self.sema.closures.get(&ha.ty).map(|c| c.params.clone()),
                    }
                    && arg_fps.len() == cur_fb.params.len()
                {
                    let fb_matches =
                        |this: &mut Self, fb: &FnBound, sub: &SubstEnv, fmod: usize| -> bool {
                            fb.params.iter().zip(arg_fps.iter()).all(|(pte, &ap)| {
                                this.try_resolve_under(
                                    pte,
                                    fmod,
                                    Some(tr_self),
                                    Some(sub),
                                    &BTreeMap::new(),
                                    &BTreeMap::new(),
                                )
                                .is_none_or(|rp| rp == ap)
                            })
                        };
                    if !fb_matches(self, &cur_fb, cur_subst, cur_mod) {
                        self.sema.sync_trait_impl_index();
                        let cands = self.sema.collect_trait_impl_candidates(cur_tid, tr_self);
                        for cidx in cands {
                            if cidx == cur_idx {
                                continue;
                            }
                            let cimp = self.sema.trait_impls[cidx].clone();
                            let c_targs = cimp
                                .block
                                .trait_path
                                .as_ref()
                                .map_or(&[][..], |(_, a)| a.as_slice());
                            let Some(csub) = self.sema.match_impl_target_with_trait_args_ex(
                                &cimp.block.generics,
                                &cimp.block.target,
                                tr_self,
                                cimp.trait_id,
                                c_targs,
                                &[],
                                cimp.mod_id,
                                true,
                            ) else {
                                continue;
                            };
                            let Some((cfdecl, cfattrs, cfmod, cffile)) =
                                self.sema.lookup_trait_impl_or_default_method(&cimp, method)
                            else {
                                continue;
                            };
                            let c_pte = cfdecl
                                .params
                                .iter()
                                .filter_map(|p| match p {
                                    FnParam::Typed { ty, .. } => Some(ty),
                                    _ => None,
                                })
                                .nth(pi);
                            if let Some(c_pte) = c_pte
                                && let Some(cfb) = extract_fn_bound(&cfdecl, c_pte)
                                && cfb.params.len() == arg_fps.len()
                                && fb_matches(self, &cfb, &csub, cfmod)
                            {
                                found_tr = Some((cidx, csub, cfdecl, cfattrs, cfmod, cffile));
                                break;
                            }
                        }
                    }
                }
            }
            // Disambiguate multiple impls of the same generic trait for `tr_self`
            // (e.g. `DataProvider<M1>` vs `DataProvider<M2>` for `Baked`) using `eff_expected`.
            if let Some((cur_idx, ref cur_subst, ref cur_fdecl, _, cur_mod, _)) = found_tr
                && let Some(exp_ty) = expected
                && let Some(cur_ret_te) = &cur_fdecl.ret
                && let Some(cur_tid) = self.sema.trait_impls[cur_idx].trait_id
                && !self.sema.traits[cur_tid.0 as usize]
                    .decl
                    .generics
                    .is_empty()
                && let Some(cur_ret) = self.try_resolve_under(
                    cur_ret_te,
                    cur_mod,
                    Some(tr_self),
                    Some(cur_subst),
                    &BTreeMap::new(),
                    &BTreeMap::new(),
                )
                && cur_ret != exp_ty
            {
                self.sema.sync_trait_impl_index();
                let cands = self.sema.collect_trait_impl_candidates(cur_tid, tr_self);
                for cidx in cands {
                    if cidx == cur_idx {
                        continue;
                    }
                    let cimp = self.sema.trait_impls[cidx].clone();
                    let c_targs = cimp
                        .block
                        .trait_path
                        .as_ref()
                        .map_or(&[][..], |(_, a)| a.as_slice());
                    let Some(csub) = self.sema.match_impl_target_with_trait_args_ex(
                        &cimp.block.generics,
                        &cimp.block.target,
                        tr_self,
                        cimp.trait_id,
                        c_targs,
                        &[],
                        cimp.mod_id,
                        true,
                    ) else {
                        continue;
                    };
                    let Some((cfdecl, cfattrs, cfmod, cffile)) =
                        self.sema.lookup_trait_impl_or_default_method(&cimp, method)
                    else {
                        continue;
                    };
                    if let Some(cret_te) = &cfdecl.ret
                        && self.try_resolve_under(
                            cret_te,
                            cfmod,
                            Some(tr_self),
                            Some(&csub),
                            &BTreeMap::new(),
                            &BTreeMap::new(),
                        ) == Some(exp_ty)
                    {
                        found_tr = Some((cidx, csub, cfdecl, cfattrs, cfmod, cffile));
                        break;
                    }
                }
            }
            if let Some((impl_idx, mut impl_subst, fdecl, fattrs, fn_mod, fn_file)) = found_tr
                && let Some(FnParam::SelfParam {
                    is_ref,
                    is_mut: want_mut,
                    ..
                }) = fdecl.params.first()
            {
                if deref_has_inherent_borrow
                    && self.sema.trait_impls[impl_idx].trait_id.is_some_and(|tid| {
                        Some(tid) == self.sema.core_trait_id("borrow", "Borrow")
                            || Some(tid) == self.sema.core_trait_id("borrow", "BorrowMut")
                    })
                {
                    continue;
                }
                if method == "to_owned"
                    && self.sema.trait_impls[impl_idx].trait_id
                        == self.sema.core_trait_id("borrow", "ToOwned")
                    && let Some(clone_tid) = self.sema.core_trait_id("clone", "Clone")
                {
                    let check_clone_ty = match &self.sema.trait_impls[impl_idx].block.target.kind
                    {
                        TypeExprKind::Path { segs, args: targs }
                            if segs.len() == 1
                                && targs.is_empty()
                                && self.sema.trait_impls[impl_idx].block.generics.iter().any(
                                    |gp| matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == &segs[0] }),
                                ) =>
                        {
                            Some(tr_self)
                        }
                        TypeExprKind::Slice(_) => {
                            let elem_opt = match *self.sema.types.get(tr_self) {
                                TypeKind::Slice(elem) => Some(elem),
                                _ => None,
                            };
                            elem_opt.filter(|&elem| self.sema.type_needs_drop(elem))
                        }
                        _ => None,
                    };
                    if let Some(cty) = check_clone_ty
                        && !self.sema.type_implements_trait(cty, clone_tid)
                    {
                        continue;
                    }
                }
                if let Some(wr) = want_ref_opt
                    && *is_ref != wr
                {
                    continue;
                }
                // If a trait method matched `&T` (e.g. blanket `impl<T: StableOrd> StableCompare for T`
                // on `&WorkProductId`), whose 2nd param expects `&Self` (`&&WorkProductId`), while the
                // argument has type `&T` (`&WorkProductId`) and `T` itself implements the trait, skip
                // `&T` so the next auto-deref step resolves on `T` cleanly.
                if let TypeKind::Ref {
                    inner: self_inner, ..
                } = self.sema.types.get(tr_self).clone()
                    && args.len() == 1
                    && fdecl.params.len() == 2
                    && let FnParam::Typed { ty: p1_te, .. } = &fdecl.params[1]
                    && let Some(p1_ty) = self.try_resolve_under(
                        p1_te,
                        fn_mod,
                        Some(tr_self),
                        Some(&impl_subst),
                        &BTreeMap::new(),
                        &BTreeMap::new(),
                    )
                    && let Some(arg0_ty) = self.quick_infer_expr_ty(&args[0])
                    && arg0_ty != p1_ty
                    && {
                        let mut d = p1_ty;
                        let mut matched = false;
                        while let Some(in_d) = self.sema.types.deref_inner(d) {
                            d = in_d;
                            if d == arg0_ty {
                                matched = true;
                                break;
                            }
                        }
                        matched
                    }
                    && self
                        .sema
                        .find_trait_impl_method_ex(
                            self_inner,
                            method,
                            self.sema.trait_impls[impl_idx].trait_id,
                            &[],
                            true,
                        )
                        .is_some()
                {
                    continue;
                }
                if tr_self != target_self
                    && *want_mut
                    && matches!(
                        self.sema.types.get(target_self),
                        TypeKind::Ref { mutable: false, .. }
                    )
                {
                    continue;
                }
                if tr_self != target_self
                    && !*is_ref
                    && matches!(self.sema.types.get(target_self), TypeKind::Ref { .. })
                    && !matches!(self.sema.types.get(tr_self), TypeKind::Ref { .. })
                    && self.sema.type_needs_drop(tr_self)
                {
                    continue;
                }
                let hrecv = hrecv.clone();
                let eff_hrecv = if tr_self != target_self {
                    match self.sema.types.get(tr_self).clone() {
                        TypeKind::Ref { mutable, inner } if !*is_ref && inner == target_self => {
                            self.make_ref_expr(hrecv, mutable, tr_self, recv_span)
                        }
                        TypeKind::Ptr { mutable: false, .. }
                            if matches!(
                                self.sema.types.get(target_self),
                                TypeKind::Ptr { mutable: true, .. }
                            ) =>
                        {
                            HirExpr {
                                kind: HirExprKind::Cast {
                                    expr: Box::new(hrecv),
                                },
                                ty: tr_self,
                                span: recv_span,
                            }
                        }
                        TypeKind::Ref {
                            mutable: false,
                            inner: tr_inner,
                        } if matches!(
                            self.sema.types.get(target_self),
                            TypeKind::Ref {
                                mutable: true,
                                inner: tgt_inner,
                            } if *tgt_inner == tr_inner
                        ) =>
                        {
                            HirExpr {
                                kind: HirExprKind::Cast {
                                    expr: Box::new(hrecv),
                                },
                                ty: tr_self,
                                span: recv_span,
                            }
                        }
                        TypeKind::Ref {
                            inner: tr_inner, ..
                        } if matches!(self.sema.types.get(tr_inner), TypeKind::Slice(_))
                            && matches!(
                                self.sema.types.get(target_self),
                                TypeKind::Ref { inner: tgt_inner, .. }
                                    if matches!(
                                        self.sema.types.get(*tgt_inner),
                                        TypeKind::Array { .. }
                                    )
                            ) =>
                        {
                            self.coerce_expr(hrecv.clone(), tr_self).unwrap_or(hrecv)
                        }
                        _ => hrecv,
                    }
                } else {
                    hrecv
                };
                let impl_generics = self.sema.trait_impls[impl_idx].block.generics.clone();
                if let Some(tid) = self.sema.trait_impls[impl_idx].trait_id {
                    let tr_gens = self.sema.traits[tid.0 as usize].decl.generics.clone();
                    let tr_name = self.sema.traits[tid.0 as usize].decl.name.clone();
                    let imp_targs = self.sema.trait_impls[impl_idx]
                        .block
                        .trait_path
                        .as_ref()
                        .map(|(_, a)| a.clone())
                        .unwrap_or_default();
                    let bind_slot = |sub: &mut SubstEnv, idx: usize, ty: TypeId| {
                        if let Some(GenericParam::Type(__tp)) = tr_gens.get(idx)
                            && let TypeGenericParam { name, .. } = __tp.as_ref()
                        {
                            sub.types.entry(name.clone()).or_insert(ty);
                        }
                        if let Some(GenericArg::Type(TypeExpr {
                            kind: TypeExprKind::Path { segs, args: pa },
                            ..
                        })) = imp_targs.get(idx)
                            && segs.len() == 1
                            && pa.is_empty()
                            && impl_generics.iter().any(|gp| {
                                matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == &segs[0] })
                            })
                        {
                            sub.types.entry(segs[0].clone()).or_insert(ty);
                        }
                    };
                    let mut cur_hir = &eff_hrecv;
                    while let HirExprKind::Unary {
                        op: UnaryOp::AddrOf | UnaryOp::AddrOfMut | UnaryOp::Deref,
                        expr: inner,
                    } = &cur_hir.kind
                    {
                        cur_hir = inner;
                    }
                    let recv_var = if let HirExprKind::Local(lid) = cur_hir.kind {
                        self.locals.get(lid.0 as usize).map(|l| l.name.as_str())
                    } else {
                        None
                    };
                    if let Some(bargs) = recv_var
                        .and_then(|vn| self.param_trait_bound_hints.get(vn))
                        .and_then(|hs| {
                            hs.iter()
                                .find(|(t, a)| *t == tid && !a.is_empty())
                                .map(|(_, a)| a.clone())
                        })
                        .or_else(|| {
                            self.ty_trait_bound_hints
                                .get(&tr_self)
                                .or_else(|| self.ty_trait_bound_hints.get(&target_self))
                                .and_then(|hs| {
                                    hs.iter()
                                        .find(|(t, a)| *t == tid && !a.is_empty())
                                        .map(|(_, a)| a.clone())
                                })
                        })
                    {
                        for (bi, &bty) in bargs.iter().enumerate() {
                            bind_slot(&mut impl_subst, bi, bty);
                        }
                    }
                    if tr_name == "Parser"
                        && method != "parse_next"
                        && tr_gens.len() >= 3
                        && self.sema.traits[tid.0 as usize]
                            .decl
                            .items
                            .iter()
                            .any(|it| matches!(it, TraitItem::Fn(fd) if fd.name == "parse_next"))
                        && let Some((nom_i, nom_e)) = self.nom_parser_ie
                    {
                        let imp_target = self.sema.trait_impls[impl_idx].block.target.clone();
                        let force_bind_slot = |sub: &mut SubstEnv, idx: usize, ty: TypeId| {
                            if let Some(GenericParam::Type(__tp)) = tr_gens.get(idx) && let TypeGenericParam { name, .. } = __tp.as_ref()
                                && !impl_generics.iter().any(|gp| {
                                    matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name: gn, .. } = __tp.as_ref(); gn == name })
                                })
                            {
                                sub.types.entry(name.clone()).or_insert(ty);
                            }
                            if let Some(GenericArg::Type(TypeExpr {
                                kind: TypeExprKind::Path { segs, args: pa },
                                ..
                            })) = imp_targs.get(idx)
                                && segs.len() == 1
                                && pa.is_empty()
                                && impl_generics.iter().any(|gp| {
                                    matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == &segs[0] })
                                })
                            {
                                if !super::super::ast_util::type_expr_mentions_ident(
                                    &imp_target,
                                    &segs[0],
                                ) {
                                    sub.types.insert(segs[0].clone(), ty);
                                } else {
                                    sub.types.entry(segs[0].clone()).or_insert(ty);
                                }
                            }
                        };
                        let eff_nom_e = self.unwrap_winnow_parser_err(tid, nom_e);
                        force_bind_slot(&mut impl_subst, 0, nom_i);
                        force_bind_slot(&mut impl_subst, 2, eff_nom_e);
                        if let Some(out_ty) =
                            self.resolve_winnow_parser_output(tr_self, nom_i, nom_e, 0)
                        {
                            force_bind_slot(&mut impl_subst, 1, out_ty);
                            if self.sema.trait_impl_uses_default_method(
                                &self.sema.trait_impls[impl_idx],
                                method,
                            ) {
                                for (idx, ty) in [(0, nom_i), (1, out_ty), (2, eff_nom_e)] {
                                    if let Some(GenericParam::Type(__tp)) = tr_gens.get(idx)
                                        && let TypeGenericParam { name, .. } = __tp.as_ref()
                                    {
                                        impl_subst.types.insert(name.clone(), ty);
                                    }
                                }
                                impl_subst.trait_header_bound = true;
                            }
                        }
                    }
                }
                return self
                    .call_generic_fn_or_method(
                        MonoFnKey::TraitMethod {
                            impl_idx,
                            method_name: String::from(method),
                        },
                        fn_mod,
                        fn_file,
                        Some(tr_self),
                        &impl_generics,
                        Some(&impl_subst),
                        &fdecl,
                        &fattrs,
                        ty_args,
                        Some((eff_hrecv, recv_span)),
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
