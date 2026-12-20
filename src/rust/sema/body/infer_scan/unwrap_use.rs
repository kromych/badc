//! Unwrapping variable uses under expected types (direct expressions and container/iterator methods).

use super::*;

impl<'a> BodyChecker<'a> {
    pub(in super::super) fn unwrap_var_use(
        &mut self,
        expr: &Expr,
        name: &str,
        expected: TypeId,
    ) -> Option<TypeId> {
        if let ExprKind::Unary {
            op: UnaryOp::Deref,
            expr: inner,
        } = &expr.kind
            && let ExprKind::MethodCall {
                receiver: mrecv,
                method: mm,
                ..
            } = &inner.kind
            && is_var_path(mrecv, name)
            && mm == "get_pixel"
            && let Some(tgid) = self.hint_target_gid
            && self.sema.generic_types[tgid.0 as usize].name == "ImageBuffer"
        {
            return Some(expected);
        }
        match &expr.kind {
            ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args,
            } if segs.len() == 1
                && segs[0] == name
                && parent_ty_args.is_empty()
                && ty_args.is_empty() =>
            {
                Some(expected)
            }
            ExprKind::Block { block, .. }
                if block.stmts.is_empty()
                    && let Some(t) = block.tail.as_deref() =>
            {
                self.unwrap_var_use(t, name, expected)
            }
            ExprKind::Unary {
                op: UnaryOp::Neg | UnaryOp::Not,
                expr: inner,
            } => self.unwrap_var_use(inner, name, expected),
            ExprKind::Unary {
                op: UnaryOp::Deref,
                expr: inner,
            } if !self.sema.type_is_non_copy_for_capture(expected)
                || self.sema.types.is_unsized(expected) =>
            {
                let ref_ty = self.sema.types.intern_ref(false, expected);
                self.unwrap_var_use(inner, name, ref_ty)
            }
            ExprKind::Unary {
                op: UnaryOp::Deref,
                expr: inner,
            } if !self.sema.types.is_unsized(expected)
                && is_var_path(inner, name)
                && let Some(tgid) = self.hint_target_gid
                && self.sema.generic_types[tgid.0 as usize].name == "ManuallyDrop"
                && let Ok(md_ty) = self.sema.instantiate_generic_type_mono(
                    tgid,
                    vec![MonoArg::Type(expected)],
                    expr.span,
                ) =>
            {
                Some(md_ty)
            }
            ExprKind::Unary {
                op: UnaryOp::Deref,
                expr: inner,
            } if !self.sema.types.is_unsized(expected)
                && let Some(bgid) = self.sema.core_box_gid()
                && let Ok(box_ty) = self.sema.instantiate_generic_type_mono(
                    bgid,
                    vec![MonoArg::Type(expected)],
                    expr.span,
                ) =>
            {
                self.unwrap_var_use(inner, name, box_ty)
            }
            ExprKind::Unary {
                op:
                    op @ (UnaryOp::AddrOf
                    | UnaryOp::AddrOfMut
                    | UnaryOp::RawAddrOfConst
                    | UnaryOp::RawAddrOfMut),
                expr: inner,
            } => {
                if *op == UnaryOp::AddrOf
                    && matches!(
                        &inner.kind,
                        ExprKind::Unary {
                            op: UnaryOp::AddrOf,
                            ..
                        }
                    )
                {
                    return self.unwrap_var_use(inner, name, expected);
                }
                let pointee = self.sema.types.deref_inner(expected)?;
                if let TypeKind::DynTrait(dt) = self.sema.types.get(pointee).clone() {
                    if is_var_path(inner, name)
                        && self.hint_target_gid == self.sema.core_vec_gid()
                        && let Some(vgid) = self.sema.core_vec_gid()
                        && let Ok(cand_u8) = self.sema.instantiate_generic_type_mono(
                            vgid,
                            vec![MonoArg::Type(TY_U8)],
                            expr.span,
                        )
                        && let Ok(cand_i32) = self.sema.instantiate_generic_type_mono(
                            vgid,
                            vec![MonoArg::Type(TY_I32)],
                            expr.span,
                        )
                        && self.sema.type_implements_trait(
                            cand_u8,
                            crate::rust::sema::TraitId(dt.trait_id as u32),
                        )
                        && !self.sema.type_implements_trait(
                            cand_i32,
                            crate::rust::sema::TraitId(dt.trait_id as u32),
                        )
                    {
                        return Some(cand_u8);
                    }
                    if is_var_path(inner, name)
                        && let Some(tgid) = self.hint_target_gid
                        && self.sema.generic_types[tgid.0 as usize].name == "Cursor"
                        && self.sema.generic_types[tgid.0 as usize].generics.len() == 1
                        && let Some(vgid) = self.sema.core_vec_gid()
                        && let Ok(vu8) = self.sema.instantiate_generic_type_mono(
                            vgid,
                            vec![MonoArg::Type(TY_U8)],
                            expr.span,
                        )
                        && let Ok(vi32) = self.sema.instantiate_generic_type_mono(
                            vgid,
                            vec![MonoArg::Type(TY_I32)],
                            expr.span,
                        )
                        && let Ok(cand_u8) = self.sema.instantiate_generic_type_mono(
                            tgid,
                            vec![MonoArg::Type(vu8)],
                            expr.span,
                        )
                        && let Ok(cand_i32) = self.sema.instantiate_generic_type_mono(
                            tgid,
                            vec![MonoArg::Type(vi32)],
                            expr.span,
                        )
                        && self.sema.type_implements_trait(
                            cand_u8,
                            crate::rust::sema::TraitId(dt.trait_id as u32),
                        )
                        && !self.sema.type_implements_trait(
                            cand_i32,
                            crate::rust::sema::TraitId(dt.trait_id as u32),
                        )
                    {
                        return Some(cand_u8);
                    }
                    return None;
                }
                let is_double_deref_var = matches!(
                    &inner.kind,
                    ExprKind::Unary { op: UnaryOp::Deref, expr: d1 }
                        if matches!(
                            &d1.kind,
                            ExprKind::Unary { op: UnaryOp::Deref, expr: d2 }
                                if is_var_path(d2, name)
                        )
                );
                let is_single_autoderef_var = is_var_path(inner, name)
                    && self.hint_inner_target_gid.is_some_and(|ig| {
                        self.sema
                            .mono_type_origin
                            .get(&pointee)
                            .map(|(g, _)| self.unwrap_generic_type_alias(*g))
                            != Some(ig)
                    });
                if (is_double_deref_var || is_single_autoderef_var)
                    && let (Some(outer_gid), Some(inner_gid)) =
                        (self.hint_target_gid, self.hint_inner_target_gid)
                    && let Some(deref_tid) = self.sema.core_trait_id("ops", "Deref")
                {
                    let lift_deref_step =
                        |this: &mut Self, target_gid: GenericTypeId, target_ty: TypeId| {
                            this.sema.sync_trait_impl_index();
                            let mut cands = Vec::new();
                            for head in [
                                crate::rust::sema::ImplTargetHead::Generic(target_gid),
                                crate::rust::sema::ImplTargetHead::Unresolved,
                            ] {
                                if let Some(v) =
                                    this.sema.trait_impls_by_trait_head.get(&(deref_tid, head))
                                {
                                    cands.extend_from_slice(v);
                                }
                            }
                            for idx in cands {
                                let imp_mod = this.sema.trait_impls[idx].mod_id;
                                let imp_block =
                                    alloc::rc::Rc::clone(&this.sema.trait_impls[idx].block);
                                let TypeExprKind::Path { segs: tsegs, .. } = &imp_block.target.kind
                                else {
                                    continue;
                                };
                                let Some(imp_gid) =
                                    this.sema.resolve_generic_type_path(tsegs, imp_mod)
                                else {
                                    continue;
                                };
                                if this.unwrap_generic_type_alias(imp_gid) != target_gid {
                                    continue;
                                }
                                let Some(target_te) =
                                    imp_block.items.iter().find_map(|it| match &it.kind {
                                        ItemKind::TypeAlias { name, ty, .. }
                                            if name == "Target" =>
                                        {
                                            Some(ty)
                                        }
                                        _ => None,
                                    })
                                else {
                                    continue;
                                };
                                let mut inf_t = BTreeMap::new();
                                let mut inf_c = BTreeMap::new();
                                this.sema.unify_type_expr(
                                    target_te,
                                    target_ty,
                                    &imp_block.generics,
                                    &mut inf_t,
                                    &mut inf_c,
                                    imp_mod,
                                    None,
                                );
                                if (!inf_t.is_empty() || !inf_c.is_empty())
                                    && let Some(owner_ty) = this.try_resolve_under(
                                        &imp_block.target,
                                        imp_mod,
                                        None,
                                        None,
                                        &inf_t,
                                        &inf_c,
                                    )
                                {
                                    return Some(owner_ty);
                                }
                            }
                            None
                        };
                    if let Some(mid_ty) = lift_deref_step(self, inner_gid, pointee)
                        && let Some(outer_ty) = lift_deref_step(self, outer_gid, mid_ty)
                    {
                        return Some(outer_ty);
                    }
                }
                if is_var_path(inner, name)
                    && let Some(tgid) = self.hint_target_gid
                    && self.sema.mono_type_origin.get(&pointee).map(|(g, _)| *g) != Some(tgid)
                    && let Some(deref_tid) = self.sema.core_trait_id("ops", "Deref")
                {
                    self.sema.sync_trait_impl_index();
                    let mut cand_idxs = Vec::new();
                    for head in [
                        crate::rust::sema::ImplTargetHead::Generic(tgid),
                        crate::rust::sema::ImplTargetHead::Unresolved,
                    ] {
                        if let Some(v) = self.sema.trait_impls_by_trait_head.get(&(deref_tid, head))
                        {
                            cand_idxs.extend_from_slice(v);
                        }
                    }
                    for idx in cand_idxs {
                        let imp_mod = self.sema.trait_impls[idx].mod_id;
                        let imp_block = alloc::rc::Rc::clone(&self.sema.trait_impls[idx].block);
                        let TypeExprKind::Path { segs: tsegs, .. } = &imp_block.target.kind else {
                            continue;
                        };
                        let Some(imp_gid) = self.sema.resolve_generic_type_path(tsegs, imp_mod)
                        else {
                            continue;
                        };
                        if self.unwrap_generic_type_alias(imp_gid) != tgid {
                            continue;
                        }
                        let Some(target_te) =
                            imp_block.items.iter().find_map(|it| match &it.kind {
                                ItemKind::TypeAlias { name, ty, .. } if name == "Target" => {
                                    Some(ty)
                                }
                                _ => None,
                            })
                        else {
                            continue;
                        };
                        let mut inf_t = BTreeMap::new();
                        let mut inf_c = BTreeMap::new();
                        self.sema.unify_type_expr(
                            target_te,
                            pointee,
                            &imp_block.generics,
                            &mut inf_t,
                            &mut inf_c,
                            imp_mod,
                            None,
                        );
                        if (!inf_t.is_empty() || !inf_c.is_empty())
                            && let Some(owner_ty) = self.try_resolve_under(
                                &imp_block.target,
                                imp_mod,
                                None,
                                None,
                                &inf_t,
                                &inf_c,
                            )
                        {
                            return Some(owner_ty);
                        }
                    }
                }
                self.unwrap_var_use(inner, name, pointee)
            }
            ExprKind::Cast { expr: inner, ty }
                if matches!(ty.kind, TypeExprKind::Infer)
                    && !self.sema.types.is_numeric(expected)
                    && !matches!(
                        self.sema.types.get(expected),
                        TypeKind::Bool | TypeKind::Char
                    ) =>
            {
                self.unwrap_var_use(inner, name, expected)
            }
            ExprKind::Binary { op, lhs, rhs } => match op {
                BinOpKind::Add
                | BinOpKind::Sub
                | BinOpKind::Mul
                | BinOpKind::Div
                | BinOpKind::Rem
                | BinOpKind::BitAnd
                | BinOpKind::BitOr
                | BinOpKind::BitXor
                    if self.sema.types.is_numeric(expected) =>
                {
                    let lhs_mentions = expr_mentions_ident(lhs, name);
                    let rhs_mentions = expr_mentions_ident(rhs, name);
                    let eff_exp = if !lhs_mentions
                        && rhs_mentions
                        && !is_untyped_num_lit(lhs)
                        && !is_untyped_int_expr(lhs)
                        && let Some(raw_lt) = self.quick_infer_expr_ty(lhs)
                        && let lt = self
                            .sema
                            .types
                            .deref_inner(raw_lt)
                            .filter(|&i| self.sema.types.is_numeric(i))
                            .unwrap_or(raw_lt)
                        && self.sema.types.is_numeric(lt)
                    {
                        lt
                    } else if !rhs_mentions
                        && lhs_mentions
                        && !is_untyped_num_lit(rhs)
                        && !is_untyped_int_expr(rhs)
                        && let Some(raw_rt) = self.quick_infer_expr_ty(rhs)
                        && let rt = self
                            .sema
                            .types
                            .deref_inner(raw_rt)
                            .filter(|&i| self.sema.types.is_numeric(i))
                            .unwrap_or(raw_rt)
                        && self.sema.types.is_numeric(rt)
                    {
                        rt
                    } else {
                        expected
                    };
                    self.unwrap_var_use(lhs, name, eff_exp)
                        .or_else(|| self.unwrap_var_use(rhs, name, eff_exp))
                }
                BinOpKind::Shl | BinOpKind::Shr if self.sema.types.is_numeric(expected) => {
                    self.unwrap_var_use(lhs, name, expected)
                }
                _ => None,
            },
            ExprKind::ArrayRepeat { value, .. } => {
                let elem = match self.sema.types.get(expected) {
                    TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                    _ => None,
                }?;
                self.unwrap_var_use(value, name, elem)
            }
            ExprKind::Index { base, index }
                if is_var_path(base, name)
                    && !matches!(index.kind, ExprKind::Range { .. })
                    && self.hint_target_gid.is_none()
                    && !self.sema.types.is_unsized(expected) =>
            {
                let sl = self.sema.types.intern_slice(expected);
                Some(self.sema.types.intern_ref(false, sl))
            }
            ExprKind::Index { base, index }
                if is_var_path(base, name)
                    && !matches!(index.kind, ExprKind::Range { .. })
                    && let Some(tgid) = self.hint_target_gid
                    && !self.sema.types.is_unsized(expected)
                    && let Some(index_tid) = self.sema.core_trait_id("ops", "Index") =>
            {
                let eff_tgid = self.unwrap_generic_type_alias(tgid);
                self.sema.sync_trait_impl_index();
                let mut cand_idxs = Vec::new();
                for head in [
                    crate::rust::sema::ImplTargetHead::Generic(eff_tgid),
                    crate::rust::sema::ImplTargetHead::Unresolved,
                ] {
                    if let Some(v) = self.sema.trait_impls_by_trait_head.get(&(index_tid, head)) {
                        cand_idxs.extend_from_slice(v);
                    }
                }
                let mut matched = None;
                for idx in cand_idxs {
                    let imp_mod = self.sema.trait_impls[idx].mod_id;
                    let imp_block = alloc::rc::Rc::clone(&self.sema.trait_impls[idx].block);
                    let TypeExprKind::Path { segs: tsegs, .. } = &imp_block.target.kind else {
                        continue;
                    };
                    let Some(imp_gid) = self.sema.resolve_generic_type_path(tsegs, imp_mod) else {
                        continue;
                    };
                    if self.unwrap_generic_type_alias(imp_gid) != eff_tgid {
                        continue;
                    }
                    let Some(out_te) = imp_block.items.iter().find_map(|it| match &it.kind {
                        ItemKind::TypeAlias { name, ty, .. } if name == "Output" => Some(ty),
                        _ => None,
                    }) else {
                        continue;
                    };
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    self.sema.unify_type_expr(
                        out_te,
                        expected,
                        &imp_block.generics,
                        &mut inf_t,
                        &mut inf_c,
                        imp_mod,
                        None,
                    );
                    if (!inf_t.is_empty() || !inf_c.is_empty())
                        && let Some(owner_ty) = self.try_resolve_under(
                            &imp_block.target,
                            imp_mod,
                            None,
                            None,
                            &inf_t,
                            &inf_c,
                        )
                    {
                        matched = Some(owner_ty);
                        break;
                    }
                }
                matched
            }
            ExprKind::Index { base, index }
                if is_var_path(base, name)
                    && matches!(self.sema.types.get(expected), TypeKind::Slice(_))
                    && (matches!(index.kind, ExprKind::Range { .. })
                        || self.quick_infer_expr_ty(index).is_some_and(|ity| {
                            self.sema.mono_type_origin.get(&ity).is_some_and(|(g, _)| {
                                matches!(
                                    self.sema.generic_types[g.0 as usize].name.as_str(),
                                    "Range"
                                        | "RangeFrom"
                                        | "RangeTo"
                                        | "RangeInclusive"
                                        | "RangeToInclusive"
                                )
                            }) || matches!(
                                self.sema.types.get(ity),
                                TypeKind::Struct(st) if st.name == "RangeFull"
                            )
                        })) =>
            {
                Some(expected)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if (method == "clone" && args.is_empty())
                || (matches!(method.as_str(), "map_addr" | "with_addr") && args.len() == 1)
                || (method == "or"
                    && args.len() == 1
                    && self
                        .sema
                        .mono_type_origin
                        .get(&expected)
                        .is_none_or(|(g, _)| Some(*g) != self.sema.core_result_gid()))
                || (self.sema.types.is_numeric(expected)
                    && matches!(
                        method.as_str(),
                        "min"
                            | "max"
                            | "clamp"
                            | "abs"
                            | "saturating_add"
                            | "saturating_sub"
                            | "saturating_mul"
                            | "wrapping_add"
                            | "wrapping_sub"
                            | "wrapping_mul"
                            | "wrapping_neg"
                    )) =>
            {
                self.unwrap_var_use(receiver, name, expected).or_else(|| {
                    if (method == "or" && args.len() == 1)
                        || (self.sema.types.is_numeric(expected)
                            && matches!(method.as_str(), "min" | "max" | "clamp"))
                    {
                        args.iter()
                            .find_map(|a| self.unwrap_var_use(a, name, expected))
                    } else {
                        None
                    }
                })
            }
            ExprKind::MethodCall { method, args, .. }
                if method == "then"
                    && args.len() == 1
                    && let ExprKind::Closure { params, body, .. } = &args[0].kind
                    && params.is_empty()
                    && let Some((ogid, omargs)) =
                        self.sema.mono_type_origin.get(&expected).cloned()
                    && Some(ogid) == self.sema.core_option_gid()
                    && let Some(&MonoArg::Type(inner_t)) = omargs.first() =>
            {
                self.unwrap_var_use(body, name, inner_t)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if matches!(method.as_str(), "boxed" | "boxed_local")
                && args.is_empty()
                && is_var_path(receiver, name)
                && let Some(fut_tid) = self.sema.core_future_trait_id()
                && let Some(out_ty) = {
                    let mut cur = expected;
                    for _ in 0..3 {
                        if let Some(bi) = self
                            .sema
                            .box_inner_ty(cur)
                            .or_else(|| self.sema.pin_inner_ty(cur))
                        {
                            cur = bi;
                        } else {
                            break;
                        }
                    }
                    match self.sema.types.get(cur) {
                        TypeKind::DynTrait(dt) if dt.trait_id == fut_tid.0 as usize => dt
                            .assoc_bindings
                            .iter()
                            .find(|(n, _)| n == "Output")
                            .map(|(_, t)| *t),
                        _ => None,
                    }
                } =>
            {
                Some(self.sema.types.intern_dyn_trait(DynTraitType {
                    trait_id: fut_tid.0 as usize,
                    name: String::from("Future"),
                    type_args: Vec::new(),
                    assoc_bindings: vec![(String::from("Output"), out_ty)],
                    fn_sig: None,
                }))
            }
            ExprKind::Call { callee, args }
                if args.len() == 1
                    && let ExprKind::Path { segs, .. } = &callee.kind
                    && segs.len() >= 2
                    && segs[segs.len() - 2] == "NonNull"
                    && segs.last().map(String::as_str) == Some("from")
                    && let Some((nn_gid, nn_margs)) =
                        self.sema.mono_type_origin.get(&expected).cloned()
                    && self.sema.generic_types[nn_gid.0 as usize].name == "NonNull"
                    && let Some(&MonoArg::Type(inner_t)) = nn_margs.first() =>
            {
                let mut_ref = self.sema.types.intern_ref(true, inner_t);
                self.unwrap_var_use(&args[0], name, mut_ref)
            }
            ExprKind::MethodCall { method, args, .. }
                if method == "spawn"
                    && args.len() == 2
                    && is_var_path(&args[1], name)
                    && let Some((tgid, tmargs)) =
                        self.sema.mono_type_origin.get(&expected).cloned()
                    && self.sema.generic_types[tgid.0 as usize].name == "Task"
                    && let Some(&MonoArg::Type(out_ty)) = tmargs.first()
                    && let Some(fut_tid) = self.sema.core_future_trait_id() =>
            {
                Some(self.sema.types.intern_dyn_trait(DynTraitType {
                    trait_id: fut_tid.0 as usize,
                    name: String::from("Future"),
                    type_args: Vec::new(),
                    assoc_bindings: vec![(String::from("Output"), out_ty)],
                    fn_sig: None,
                }))
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if method == "instrument"
                && args.len() == 1
                && let Some((igid, imargs)) =
                    self.sema.mono_type_origin.get(&expected).cloned()
                && self.sema.generic_types[igid.0 as usize].name == "Instrumented"
                && let Some(&MonoArg::Type(inner_t)) = imargs.first() =>
            {
                self.unwrap_var_use(receiver, name, inner_t)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if method == "unbound"
                && args.is_empty()
                && let Some((ugid, umargs)) =
                    self.sema.mono_type_origin.get(&expected).cloned()
                && self.sema.generic_types[ugid.0 as usize].name == "UnboundedSender"
                && let Some(&sgid) = self.sema.modules
                    [self.sema.generic_types[ugid.0 as usize].mod_id]
                    .generic_types
                    .get("Sender")
                && let Ok(sender_ty) = self
                    .sema
                    .instantiate_generic_type_mono(sgid, umargs, expr.span) =>
            {
                self.unwrap_var_use(receiver, name, sender_ty)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if ((method == "unwrap" && args.is_empty())
                || (method == "expect" && args.len() == 1))
                && is_var_path(receiver, name)
                && !self.sema.types.is_unsized(expected)
                && let Some(ogid) = self.sema.core_option_gid()
                && self.hint_target_gid == Some(ogid)
                && let Ok(opt_ty) = self.sema.instantiate_generic_type_mono(
                    ogid,
                    vec![MonoArg::Type(expected)],
                    expr.span,
                ) =>
            {
                Some(opt_ty)
            }
            ExprKind::MethodCall { method, args, .. }
                if method == "alloc"
                    && args.len() == 1
                    && let Some(inner_t) = self.sema.types.deref_inner(expected)
                    && !self.sema.types.is_unsized(inner_t) =>
            {
                self.unwrap_var_use(&args[0], name, inner_t)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if method == "map"
                && args.len() == 1
                && let TypeKind::Array {
                    elem: out_elem,
                    len,
                } = *self.sema.types.get(expected)
                && let ExprKind::Path {
                    segs,
                    parent_ty_args,
                    ty_args,
                } = &args[0].kind
                && parent_ty_args.is_empty()
                && ty_args.is_empty() =>
            {
                let mut in_elem: Option<TypeId> = None;
                if segs.len() >= 2 {
                    let mname = segs.last().unwrap().as_str();
                    if let Some((_, imp_subst, fdecl, _, fn_mod, _)) =
                        self.sema.find_generic_impl_method(out_elem, mname)
                        && fdecl.params.len() == 1
                        && let FnParam::Typed { ty: pte, .. } = &fdecl.params[0]
                    {
                        self.sema.push_subst(imp_subst);
                        in_elem = self.sema.resolve_type(pte, fn_mod, Some(out_elem)).ok();
                        self.sema.pop_subst();
                    }
                }
                if in_elem.is_none()
                    && let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id)
                {
                    let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
                    if tpl.decl.params.len() == 1
                        && let FnParam::Typed { ty: pte, .. } = &tpl.decl.params[0]
                        && let Some(ret_te) = &tpl.decl.ret
                    {
                        let mut inf_t = BTreeMap::new();
                        let mut inf_c = BTreeMap::new();
                        self.sema.unify_type_expr(
                            ret_te,
                            out_elem,
                            &tpl.decl.generics,
                            &mut inf_t,
                            &mut inf_c,
                            tpl.mod_id,
                            None,
                        );
                        in_elem =
                            self.try_resolve_under(pte, tpl.mod_id, None, None, &inf_t, &inf_c);
                    }
                }
                if let Some(ie) = in_elem {
                    let in_arr = self.sema.types.intern_array(ie, len);
                    self.unwrap_var_use(receiver, name, in_arr)
                } else {
                    None
                }
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if method == "to_vec"
                && args.is_empty()
                && is_var_path(receiver, name)
                && let Some(elem) = self.sema.vec_elem_ty(expected)
                && !self.sema.types.is_unsized(elem) =>
            {
                Some(self.sema.types.intern_slice(elem))
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if matches!(method.as_str(), "as_ref" | "as_mut")
                && args.is_empty()
                && let Some((ogid, omargs)) =
                    self.sema.mono_type_origin.get(&expected).cloned()
                && Some(ogid) == self.sema.core_option_gid()
                && let Some(&MonoArg::Type(ref_ty)) = omargs.first()
                && let Some(inner_t) = self.sema.types.deref_inner(ref_ty)
                && !self.sema.types.is_unsized(inner_t)
                && let Ok(opt_t) = self.sema.instantiate_generic_type_mono(
                    ogid,
                    vec![MonoArg::Type(inner_t)],
                    expr.span,
                ) =>
            {
                self.unwrap_var_use(receiver, name, opt_t)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if matches!(
                method.as_str(),
                "assume_alignment" | "bikeshed_recall_aligned"
            ) && args.is_empty() =>
            {
                self.unwrap_var_use(receiver, name, expected)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if method == "as_ref"
                && args.is_empty()
                && is_var_path(receiver, name)
                && self.sema.mono_type_origin.contains_key(&expected) =>
            {
                // Reverse-infer inherent `as_ref(&self) -> GenericRet<T, N>` (e.g. `ring`'s
                // `AsChunksMut<T, N>::as_ref(&self) -> AsChunks<T, N>`).
                self.sema.sync_generic_impl_index();
                let cands = self
                    .sema
                    .generic_impl_method_index
                    .get("as_ref")
                    .cloned()
                    .unwrap_or_default();
                let mut uniq: Option<TypeId> = None;
                let mut multi = false;
                for (gi, ii) in cands {
                    let (imp_mod, imp_gens, imp_target, fdecl_opt) = {
                        let imp = &self.sema.generic_impls[gi];
                        let fd = match &imp.block.items[ii].kind {
                            ItemKind::Fn(f) if f.params.len() == 1 && !f.is_unsafe => {
                                Some(f.clone())
                            }
                            _ => None,
                        };
                        (
                            imp.mod_id,
                            imp.block.generics.clone(),
                            imp.block.target.clone(),
                            fd,
                        )
                    };
                    let Some(fdecl) = fdecl_opt else {
                        continue;
                    };
                    let Some(ref ret_te) = fdecl.ret else {
                        continue;
                    };
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    self.sema.unify_type_expr(
                        ret_te, expected, &imp_gens, &mut inf_t, &mut inf_c, imp_mod, None,
                    );
                    if (!inf_t.is_empty() || !inf_c.is_empty())
                        && let Some(recv_ty) =
                            self.try_resolve_under(&imp_target, imp_mod, None, None, &inf_t, &inf_c)
                    {
                        if uniq.is_some_and(|prev| prev != recv_ty) {
                            multi = true;
                            break;
                        }
                        uniq = Some(recv_ty);
                    }
                }
                if !multi { uniq } else { None }
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if is_var_path(receiver, name)
                && let Some(tgid) = self.hint_target_gid
                && let Some(found_recv) = {
                    let eff_gid = self.unwrap_generic_type_alias(tgid);
                    self.sema.sync_generic_impl_index();
                    let cands = self
                        .sema
                        .generic_impl_by_gid_method
                        .get(&(eff_gid, method.clone()))
                        .cloned()
                        .unwrap_or_default();
                    let mut found_recv = None;
                    for (gi_idx, item_idx) in cands {
                        let (imp_mod, imp_gens, imp_target, fdecl) = {
                            let imp = &self.sema.generic_impls[gi_idx];
                            let ItemKind::Fn(f) = &imp.block.items[item_idx].kind else {
                                continue;
                            };
                            (
                                imp.mod_id,
                                imp.block.generics.clone(),
                                imp.block.target.clone(),
                                f.clone(),
                            )
                        };
                        if fdecl.params.len() != args.len() + 1
                            || !matches!(fdecl.params.first(), Some(FnParam::SelfParam { .. }))
                        {
                            continue;
                        }
                        let Some(ref ret_te) = fdecl.ret else {
                            continue;
                        };
                        let eff_ret_te =
                            super::super::ast_util::replace_self_type_expr(ret_te, &imp_target);
                        let mut inf_t = BTreeMap::new();
                        let mut inf_c = BTreeMap::new();
                        self.sema.unify_type_expr(
                            &eff_ret_te,
                            expected,
                            &imp_gens,
                            &mut inf_t,
                            &mut inf_c,
                            imp_mod,
                            None,
                        );
                        let has_invalid_unsized = inf_t.iter().any(|(pname, &pty)| {
                            self.sema.types.is_unsized(pty)
                                && !imp_gens.iter().any(|gp| {
                                    matches!(
                                        gp,
                                        GenericParam::Type { name, trait_bounds, .. }
                                            if name == pname
                                                && trait_bounds
                                                    .iter()
                                                    .any(|b| b.last().map(String::as_str) == Some("?Sized"))
                                    )
                                })
                        });
                        if !has_invalid_unsized
                            && (!inf_t.is_empty() || !inf_c.is_empty())
                            && let Some(rty) = self.try_resolve_under(
                                &imp_target,
                                imp_mod,
                                None,
                                None,
                                &inf_t,
                                &inf_c,
                            )
                        {
                            found_recv = Some(rty);
                            break;
                        }
                    }
                    found_recv
                } =>
            {
                Some(found_recv)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if method == "collect"
                && args.is_empty()
                && let Some(elem_ty) = self.sema.vec_elem_ty(expected)
                && let ExprKind::MethodCall {
                    method: mm,
                    args: margs,
                    ..
                } = &receiver.kind
                && mm == "map"
                && margs.len() == 1
                && let ExprKind::Closure {
                    params: cparams,
                    body: cbody,
                    ..
                } = &margs[0].kind
                && !cparams.iter().any(|cp| pat_binds_name(&cp.pat, name))
                && expr_mentions_ident(cbody, name) =>
            {
                let tail_e = match &cbody.kind {
                    ExprKind::Block { block, .. } => block.tail.as_deref(),
                    _ => Some(cbody.as_ref()),
                };
                tail_e.and_then(|te| self.unwrap_var_use(te, name, elem_ty))
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if (matches!(method.as_str(), "as_slice" | "as_mut_slice")
                || (matches!(method.as_str(), "as_ref" | "as_mut")
                    && self.hint_target_gid == self.sema.core_vec_gid()))
                && args.is_empty()
                && let Some(inner) = self.sema.types.deref_inner(expected)
                && let TypeKind::Slice(elem) = *self.sema.types.get(inner)
                && !self.sema.types.is_unsized(elem)
                && let Some(vgid) = self.sema.core_vec_gid()
                && let Ok(vty) = self.sema.instantiate_generic_type_mono(
                    vgid,
                    vec![MonoArg::Type(elem)],
                    expr.span,
                ) =>
            {
                self.unwrap_var_use(receiver, name, vty)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if matches!(method.as_str(), "as_mut_ptr" | "as_ptr")
                && args.is_empty()
                && is_var_path(receiver, name)
                && let Some(mgid) = self.hint_target_gid
                && matches!(
                    self.sema.generic_types[mgid.0 as usize].name.as_str(),
                    "MaybeUninit" | "Vec"
                )
                && let Some(pointee) = match self.sema.types.get(expected) {
                    TypeKind::Ptr { inner, .. } => Some(*inner),
                    _ => None,
                }
                && !self.sema.types.is_unsized(pointee)
                && let Ok(mu_ty) = self.sema.instantiate_generic_type_mono(
                    mgid,
                    vec![MonoArg::Type(pointee)],
                    expr.span,
                ) =>
            {
                Some(mu_ty)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if (matches!(method.as_str(), "as_slice" | "as_mut_slice")
                || (matches!(method.as_str(), "as_ref" | "as_mut")
                    && self.hint_target_gid == self.sema.core_vec_gid()))
                && args.is_empty()
                && is_var_path(receiver, name)
                && let Some(vgid) = self.sema.core_vec_gid()
                && self.hint_target_gid.is_none_or(|g| g == vgid)
                && let Some(inner) = self.sema.types.deref_inner(expected)
                && let TypeKind::Slice(elem) | TypeKind::Array { elem, .. } =
                    self.sema.types.get(inner).clone()
                && !self.sema.types.is_unsized(elem)
                && let Ok(vt) = self.sema.instantiate_generic_type_mono(
                    vgid,
                    vec![MonoArg::Type(elem)],
                    expr.span,
                ) =>
            {
                Some(vt)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if method == "into"
                && args.is_empty()
                && is_var_path(receiver, name)
                && self
                    .hint_target_gid
                    .is_some_and(|g| Some(g) == self.sema.core_vec_gid())
                && let Some(vgid) = self.sema.core_vec_gid()
                && let Some(inner) = self
                    .sema
                    .box_inner_ty(expected)
                    .or_else(|| self.sema.rc_inner_ty(expected))
                && let TypeKind::Slice(elem) = self.sema.types.get(inner).clone()
                && let Ok(vt) = self.sema.instantiate_generic_type_mono(
                    vgid,
                    vec![MonoArg::Type(elem)],
                    expr.span,
                ) =>
            {
                Some(vt)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if method == "as_ptr"
                && args.is_empty()
                && is_var_path(receiver, name)
                && self
                    .hint_target_gid
                    .is_some_and(|g| self.sema.generic_types[g.0 as usize].name == "NonNull")
                && let TypeKind::Ptr {
                    mutable: true,
                    inner: pointee,
                } = *self.sema.types.get(expected)
                && let Some(nn_gid) = self.sema.resolve_generic_type_path(
                    &[
                        String::new(),
                        String::from("core"),
                        String::from("ptr"),
                        String::from("NonNull"),
                    ],
                    self.mod_id,
                )
                && let Ok(nn_ty) = self.sema.instantiate_generic_type_mono(
                    nn_gid,
                    vec![MonoArg::Type(pointee)],
                    expr.span,
                ) =>
            {
                Some(nn_ty)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if matches!(method.as_str(), "as_mut_ptr" | "as_ptr")
                && args.is_empty()
                && !is_var_path(receiver, name)
                && expr_mentions_ident(receiver, name)
                && let TypeKind::Ptr { inner, .. } = *self.sema.types.get(expected)
                && !self.sema.types.is_unsized(inner) =>
            {
                let sl = self.sema.types.intern_slice(inner);
                let ref_sl = self.sema.types.intern_ref(method == "as_mut_ptr", sl);
                self.unwrap_var_use(receiver, name, ref_sl)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if matches!(method.as_str(), "as_mut_ptr" | "as_ptr")
                && args.is_empty()
                && is_var_path(receiver, name)
                && self.hint_target_gid.is_none()
                && let TypeKind::Ptr { inner, .. } = *self.sema.types.get(expected)
                && !self.sema.types.is_unsized(inner) =>
            {
                Some(self.sema.types.intern_slice(inner))
            }
            ExprKind::MethodCall {
                receiver,
                method,
                ty_args,
                args,
            } if method == "into"
                && ty_args.is_empty()
                && args.is_empty()
                && !is_var_path(receiver, name)
                && expr_mentions_ident(receiver, name)
                && let ExprKind::Call { callee, .. } = &receiver.kind
                && let ExprKind::Path { segs, .. } = &callee.kind
                && segs.len() >= 2
                && let Some(raw_cgid) = self
                    .sema
                    .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                && let Some(from_src_ty) = {
                    let eff_gid = self.unwrap_generic_type_alias(raw_cgid);
                    let mut uniq: Option<TypeId> = None;
                    let mut multi = false;
                    if let Some(from_tid) = self.sema.core_trait_id("convert", "From") {
                        self.sema.sync_trait_impl_index();
                        let cands = self.sema.collect_trait_impl_candidates(from_tid, expected);
                        for idx in cands {
                            let (imp_mod, imp_gens, imp_wtb, imp_target, imp_targs) = {
                                let imp = &self.sema.trait_impls[idx];
                                (
                                    imp.mod_id,
                                    imp.block.generics.clone(),
                                    imp.block.where_trait_bounds.clone(),
                                    imp.block.target.clone(),
                                    imp.block
                                        .trait_path
                                        .as_ref()
                                        .map_or_else(Vec::new, |(_, a)| a.clone()),
                                )
                            };
                            let Some(GenericArg::Type(src_te)) = imp_targs.first() else {
                                continue;
                            };
                            let subst = if let Some(s) = self.sema.match_impl_target(
                                    &imp_gens,
                                    &imp_target,
                                    expected,
                                    imp_mod,
                                ) {
                                    s
                                } else if let TypeExprKind::Path { segs, args: sa } = &src_te.kind
                                    && segs.len() == 1
                                    && sa.is_empty()
                                    && imp_gens.iter().any(|gp| {
                                        matches!(gp, GenericParam::Type { name: pn, .. } if pn == &segs[0])
                                    })
                                {
                                    let mut inf_t = BTreeMap::new();
                                    let mut inf_c = BTreeMap::new();
                                    self.sema.unify_type_expr(
                                        &imp_target,
                                        expected,
                                        &imp_gens,
                                        &mut inf_t,
                                        &mut inf_c,
                                        imp_mod,
                                        None,
                                    );
                                    let cand = SubstEnv {
                                        types: inf_t,
                                        consts: inf_c,
                                        ..Default::default()
                                    };
                                    self.sema.push_subst(cand.clone());
                                    let ok = self
                                        .sema
                                        .resolve_type(&imp_target, imp_mod, Some(expected))
                                        .ok()
                                        == Some(expected);
                                    self.sema.pop_subst();
                                    if !ok {
                                        continue;
                                    }
                                    cand
                                } else {
                                    continue;
                                };
                            self.sema.push_subst(subst);
                            let mut src_ty =
                                self.sema.resolve_type(src_te, imp_mod, Some(expected)).ok();
                            if src_ty.is_none()
                                && let TypeExprKind::Path { segs, args: sa } = &src_te.kind
                                && segs.len() == 1
                                && sa.is_empty()
                            {
                                let gname = &segs[0];
                                let mut into_targets: Vec<&TypeExpr> = Vec::new();
                                for gp in &imp_gens {
                                    if let GenericParam::Type {
                                        name: pn,
                                        trait_bound_args,
                                        ..
                                    } = gp
                                        && pn == gname
                                    {
                                        for (bp, ba) in trait_bound_args {
                                            if bp.last().map(String::as_str) == Some("Into")
                                                && let Some(GenericArg::Type(t_te)) = ba.first()
                                            {
                                                into_targets.push(t_te);
                                            }
                                        }
                                    }
                                }
                                for (lhs, bp, ba) in &imp_wtb {
                                    if matches!(
                                        &lhs.kind,
                                        TypeExprKind::Path { segs: ls, args: la }
                                            if ls.len() == 1 && la.is_empty() && ls[0] == *gname
                                    ) && bp.last().map(String::as_str) == Some("Into")
                                        && let Some(GenericArg::Type(t_te)) = ba.first()
                                    {
                                        into_targets.push(t_te);
                                    }
                                }
                                for t_te in into_targets {
                                    if let Ok(resolved) =
                                        self.sema.resolve_type(t_te, imp_mod, Some(expected))
                                        && self.sema.mono_type_origin.get(&resolved).is_some_and(
                                            |&(og, _)| {
                                                self.unwrap_generic_type_alias(og) == eff_gid
                                            },
                                        )
                                    {
                                        src_ty = Some(resolved);
                                        break;
                                    }
                                }
                            }
                            self.sema.pop_subst();
                            if let Some(sty) = src_ty
                                && self
                                    .sema
                                    .mono_type_origin
                                    .get(&sty)
                                    .is_some_and(|&(og, _)| {
                                        self.unwrap_generic_type_alias(og) == eff_gid
                                    })
                            {
                                if uniq.is_some_and(|u| u != sty) {
                                    multi = true;
                                    break;
                                }
                                uniq = Some(sty);
                            }
                        }
                    }
                    if !multi { uniq } else { None }
                } =>
            {
                self.unwrap_var_use(receiver, name, from_src_ty)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                ty_args,
                args,
            } if method == "into"
                && ty_args.is_empty()
                && args.is_empty()
                && is_var_path(receiver, name)
                && let Some(tgid) = self.hint_target_gid
                && let Some(from_src_ty) = {
                    let eff_gid = self.unwrap_generic_type_alias(tgid);
                    let mut uniq: Option<TypeId> = None;
                    let mut multi = false;
                    if let Some(from_tid) = self.sema.core_trait_id("convert", "From") {
                        self.sema.sync_trait_impl_index();
                        let cands = self.sema.collect_trait_impl_candidates(from_tid, expected);
                        for idx in cands {
                            let (imp_mod, imp_gens, imp_wtb, imp_target, imp_targs) = {
                                let imp = &self.sema.trait_impls[idx];
                                (
                                    imp.mod_id,
                                    imp.block.generics.clone(),
                                    imp.block.where_trait_bounds.clone(),
                                    imp.block.target.clone(),
                                    imp.block
                                        .trait_path
                                        .as_ref()
                                        .map_or_else(Vec::new, |(_, a)| a.clone()),
                                )
                            };
                            let Some(GenericArg::Type(src_te)) = imp_targs.first() else {
                                continue;
                            };
                            let subst = if let Some(s) = self.sema.match_impl_target(
                                    &imp_gens,
                                    &imp_target,
                                    expected,
                                    imp_mod,
                                ) {
                                    s
                                } else if let TypeExprKind::Path { segs, args: sa } = &src_te.kind
                                    && segs.len() == 1
                                    && sa.is_empty()
                                    && imp_gens.iter().any(|gp| {
                                        matches!(gp, GenericParam::Type { name: pn, .. } if pn == &segs[0])
                                    })
                                {
                                    let mut inf_t = BTreeMap::new();
                                    let mut inf_c = BTreeMap::new();
                                    self.sema.unify_type_expr(
                                        &imp_target,
                                        expected,
                                        &imp_gens,
                                        &mut inf_t,
                                        &mut inf_c,
                                        imp_mod,
                                        None,
                                    );
                                    let cand = SubstEnv {
                                        types: inf_t,
                                        consts: inf_c,
                                        ..Default::default()
                                    };
                                    self.sema.push_subst(cand.clone());
                                    let ok = self
                                        .sema
                                        .resolve_type(&imp_target, imp_mod, Some(expected))
                                        .ok()
                                        == Some(expected);
                                    self.sema.pop_subst();
                                    if !ok {
                                        continue;
                                    }
                                    cand
                                } else {
                                    continue;
                                };
                            self.sema.push_subst(subst);
                            let mut src_ty =
                                self.sema.resolve_type(src_te, imp_mod, Some(expected)).ok();
                            if src_ty.is_none()
                                && let TypeExprKind::Path { segs, args: sa } = &src_te.kind
                                && segs.len() == 1
                                && sa.is_empty()
                            {
                                let gname = &segs[0];
                                let mut into_targets: Vec<&TypeExpr> = Vec::new();
                                for gp in &imp_gens {
                                    if let GenericParam::Type {
                                        name: pn,
                                        trait_bound_args,
                                        ..
                                    } = gp
                                        && pn == gname
                                    {
                                        for (bp, ba) in trait_bound_args {
                                            if bp.last().map(String::as_str) == Some("Into")
                                                && let Some(GenericArg::Type(t_te)) = ba.first()
                                            {
                                                into_targets.push(t_te);
                                            }
                                        }
                                    }
                                }
                                for (lhs, bp, ba) in &imp_wtb {
                                    if matches!(
                                        &lhs.kind,
                                        TypeExprKind::Path { segs: ls, args: la }
                                            if ls.len() == 1 && la.is_empty() && ls[0] == *gname
                                    ) && bp.last().map(String::as_str) == Some("Into")
                                        && let Some(GenericArg::Type(t_te)) = ba.first()
                                    {
                                        into_targets.push(t_te);
                                    }
                                }
                                for t_te in into_targets {
                                    if let Ok(resolved) =
                                        self.sema.resolve_type(t_te, imp_mod, Some(expected))
                                        && self.sema.mono_type_origin.get(&resolved).is_some_and(
                                            |&(og, _)| {
                                                self.unwrap_generic_type_alias(og) == eff_gid
                                            },
                                        )
                                    {
                                        src_ty = Some(resolved);
                                        break;
                                    }
                                }
                            }
                            self.sema.pop_subst();
                            if let Some(sty) = src_ty
                                && self
                                    .sema
                                    .mono_type_origin
                                    .get(&sty)
                                    .is_some_and(|&(og, _)| {
                                        self.unwrap_generic_type_alias(og) == eff_gid
                                    })
                            {
                                if uniq.is_some_and(|u| u != sty) {
                                    multi = true;
                                    break;
                                }
                                uniq = Some(sty);
                            }
                        }
                    }
                    if !multi { uniq } else { None }
                } =>
            {
                Some(from_src_ty)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                ty_args,
                args,
            } if method == "into"
                && ty_args.is_empty()
                && args.is_empty()
                && is_var_path(receiver, name)
                && self.hint_prefer_slice
                && let Some(slice_ref_ty) = {
                    if let Some((og, margs)) = self.sema.mono_type_origin.get(&expected)
                        && self.sema.generic_types[og.0 as usize].name == "Cow"
                        && let Some(&MonoArg::Type(inner_sl)) = margs.first()
                        && matches!(self.sema.types.get(inner_sl), TypeKind::Slice(_))
                    {
                        Some(self.sema.types.intern_ref(false, inner_sl))
                    } else {
                        None
                    }
                } =>
            {
                Some(slice_ref_ty)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                ty_args,
                args,
            } if method == "into"
                && ty_args.is_empty()
                && args.is_empty()
                && is_var_path(receiver, name)
                && !self.hint_prefer_slice
                && !self.hint_prefer_int
                && !self.sema.types.is_unsized(expected)
                && !self.sema.types.is_int(expected)
                && self.hint_target_gid.is_none_or(|tgid| {
                    self.sema
                        .mono_type_origin
                        .get(&expected)
                        .is_some_and(|(og, _)| *og == tgid)
                })
                && !self
                    .sema
                    .mono_type_origin
                    .get(&expected)
                    .is_some_and(|(og, _)| Some(*og) == self.sema.core_option_gid()) =>
            {
                // Identity `From<T> for T`: when `x.into()` is passed where concrete `expected`
                // is required (e.g. `rustix` `syscall!(..., buf_addr_mut, buf_len)` where
                // `let (buf_addr_mut, buf_len) = slice_mut(buf);`), `x` can have type `expected`.
                // For non-generic concrete types with explicit `From<U>` impls (e.g. error enums
                // like `WorkerError` implementing `From<Cancelled>`), `x` may have source type
                // `U` instead of `expected`, so avoid guessing `expected`.
                let has_explicit_from =
                    self.sema
                        .core_trait_id("convert", "From")
                        .is_some_and(|from_tid| {
                            self.sema.sync_trait_impl_index();
                            let concrete_hit = self
                                .sema
                                .trait_impls_by_trait_head
                                .get(&(
                                    from_tid,
                                    crate::rust::sema::ImplTargetHead::Concrete(expected),
                                ))
                                .is_some_and(|v| !v.is_empty());
                            let generic_hit = self
                                .sema
                                .mono_type_origin
                                .get(&expected)
                                .and_then(|(gid, _)| {
                                    let eff = self.unwrap_generic_type_alias(*gid);
                                    self.sema.trait_impls_by_trait_head.get(&(
                                        from_tid,
                                        crate::rust::sema::ImplTargetHead::Generic(eff),
                                    ))
                                })
                                .is_some_and(|v| !v.is_empty());
                            let secondary_hit = self
                                .sema
                                .secondary_head_for_ty(expected)
                                .and_then(|sh| {
                                    self.sema.trait_impls_by_trait_head.get(&(from_tid, sh))
                                })
                                .is_some_and(|v| !v.is_empty());
                            if concrete_hit || generic_hit || secondary_hit {
                                return true;
                            }
                            self.sema
                                .trait_impls_by_trait_head
                                .get(&(from_tid, crate::rust::sema::ImplTargetHead::Unresolved))
                                .cloned()
                                .is_some_and(|v| {
                                    v.into_iter().any(|idx| {
                                        let imp_mod = self.sema.trait_impls[idx].mod_id;
                                        let imp_gens =
                                            self.sema.trait_impls[idx].block.generics.clone();
                                        let imp_target =
                                            self.sema.trait_impls[idx].block.target.clone();
                                        self.sema
                                            .match_impl_target(
                                                &imp_gens,
                                                &imp_target,
                                                expected,
                                                imp_mod,
                                            )
                                            .is_some()
                                    })
                                })
                        });
                if has_explicit_from {
                    None
                } else {
                    Some(expected)
                }
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if matches!(method.as_str(), "ok_or" | "ok_or_else")
                && args.len() == 1
                && let TypeKind::Enum(et) = self.sema.types.get(expected).clone()
                && let Some(ok_v) = et
                    .variants
                    .iter()
                    .find(|v| v.name == "Ok" && v.fields.len() == 1)
                && let Some(ogid) = self.sema.core_option_gid()
                && let Ok(opt_ty) = self.sema.instantiate_generic_type_mono(
                    ogid,
                    vec![MonoArg::Type(ok_v.fields[0].ty)],
                    expr.span,
                ) =>
            {
                self.unwrap_var_use(receiver, name, opt_ty)
            }
            ExprKind::Try(inner) => {
                let ret_is_option = !self.is_inferring_ret
                    && matches!(
                        self.sema.types.get(self.ret_ty),
                        TypeKind::Enum(ret_et)
                            if ret_et.variants.iter().any(|v| v.name == "Some" && v.fields.len() == 1)
                                && ret_et.variants.iter().any(|v| v.name == "None" && v.fields.is_empty())
                                && !ret_et.variants.iter().any(|v| v.name == "Err")
                    );
                if ret_is_option
                    && let Some(ogid) = self.sema.core_option_gid()
                    && (!is_var_path(inner, name) || self.hint_target_gid.is_none_or(|g| g == ogid))
                {
                    if let Ok(opt_ty) = self.sema.instantiate_generic_type_mono(
                        ogid,
                        vec![MonoArg::Type(expected)],
                        expr.span,
                    ) {
                        return self.unwrap_var_use(inner, name, opt_ty);
                    }
                    return None;
                }
                if let Some(rgid) = self.sema.core_result_gid()
                    && (!is_var_path(inner, name) || self.hint_target_gid.is_none_or(|g| g == rgid))
                {
                    let err_ty = self
                        .try_err_hint
                        .or_else(|| {
                            if !self.is_inferring_ret
                                && let TypeKind::Enum(ret_et) = self.sema.types.get(self.ret_ty)
                            {
                                ret_et
                                    .variants
                                    .iter()
                                    .find(|v| v.name == "Err" && v.fields.len() == 1)
                                    .map(|v| v.fields[0].ty)
                            } else {
                                None
                            }
                        })
                        .unwrap_or(TY_UNIT);
                    if let Ok(res_ty) = self.sema.instantiate_generic_type_mono(
                        rgid,
                        vec![MonoArg::Type(expected), MonoArg::Type(err_ty)],
                        expr.span,
                    ) {
                        self.unwrap_var_use(inner, name, res_ty)
                    } else {
                        None
                    }
                } else {
                    None
                }
            }
            ExprKind::Call { callee, args }
                if let ExprKind::Path {
                    segs,
                    parent_ty_args,
                    ty_args,
                } = &callee.kind
                    && segs.len() >= 2
                    && parent_ty_args.is_empty()
                    && ty_args.is_empty()
                    && let Some(trait_id) = self
                        .sema
                        .resolve_trait_path(&segs[..segs.len() - 1], self.mod_id)
                    && let Some(arg_idx) =
                        args.iter().position(|a| expr_mentions_ident(a, name)) =>
            {
                let mname = segs.last().unwrap().as_str();
                let cand_self = self.sema.types.deref_inner(expected).unwrap_or(expected);
                let mut res_ty = None;
                for try_self in [expected, cand_self] {
                    if let Some((_, imp_subst, fdecl, _, fn_mod, _)) = self
                        .sema
                        .find_trait_impl_method(try_self, mname, Some(trait_id))
                        && !matches!(fdecl.params.first(), Some(FnParam::SelfParam { .. }))
                        && fdecl.params.len() == args.len()
                        && let Some(FnParam::Typed { ty: pte, .. }) = fdecl.params.get(arg_idx)
                    {
                        self.sema.push_subst(imp_subst);
                        let pty = self.sema.resolve_type(pte, fn_mod, Some(try_self)).ok();
                        self.sema.pop_subst();
                        if let Some(pt) = pty
                            && let Some(u) = self.unwrap_var_use(&args[arg_idx], name, pt)
                        {
                            res_ty = Some(u);
                            break;
                        }
                    }
                }
                res_ty
            }
            ExprKind::Call { callee, args }
                if !args.is_empty()
                    && let ExprKind::Path { segs, .. } = &callee.kind
                    && let Some(vname) = segs.last()
                    && vname.as_bytes().first().is_some_and(u8::is_ascii_uppercase)
                    && let TypeKind::Enum(et) = self.sema.types.get(expected).clone()
                    && let Some(v) = et
                        .variants
                        .iter()
                        .find(|v| v.name == *vname && v.fields.len() == args.len())
                    && let Some(arg_idx) =
                        args.iter().position(|a| expr_mentions_ident(a, name)) =>
            {
                let fty = v.fields[arg_idx].ty;
                self.unwrap_var_use(&args[arg_idx], name, fty)
            }
            ExprKind::Field { base, field }
                if !matches!(field, FieldName::Named(fnm) if fnm == "await")
                    && is_var_path(base, name)
                    && let Some(tgid) = self.hint_target_gid =>
            {
                let tpl = self.sema.generic_types[tgid.0 as usize].clone();
                let field_ty_expr = match (&tpl.kind, field) {
                    (
                        crate::rust::sema::generics::GenericTypeKind::Struct(sd),
                        FieldName::Named(fname),
                    ) => {
                        if let StructKind::Named(nfs) = &sd.kind {
                            nfs.iter().find(|f| f.name == *fname).map(|f| f.ty.clone())
                        } else {
                            None
                        }
                    }
                    (
                        crate::rust::sema::generics::GenericTypeKind::Struct(sd),
                        FieldName::Index(fidx),
                    ) => {
                        if let StructKind::Tuple(tfs) = &sd.kind {
                            tfs.get(*fidx as usize).map(|f| f.ty.clone())
                        } else {
                            None
                        }
                    }
                    _ => None,
                };
                if let Some(fty_te) = field_ty_expr {
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    self.sema.unify_type_expr(
                        &fty_te,
                        expected,
                        &tpl.generics,
                        &mut inf_t,
                        &mut inf_c,
                        tpl.mod_id,
                        None,
                    );
                    if let Ok((_, margs)) = self.finalize_generic_bindings(
                        &tpl.name,
                        &tpl.generics,
                        &inf_t,
                        &inf_c,
                        tpl.mod_id,
                        expr.span,
                    ) {
                        self.sema
                            .instantiate_generic_type_mono(tgid, margs, expr.span)
                            .ok()
                    } else {
                        None
                    }
                } else {
                    None
                }
            }
            ExprKind::StructLit { fields, .. }
                if let TypeKind::Struct(st) = self.sema.types.get(expected).clone() =>
            {
                for (fname, fval) in fields {
                    if expr_mentions_ident(fval, name)
                        && let Some(fd) = st.fields.iter().find(|f| f.name == *fname)
                        && let Some(u) = self.unwrap_var_use(fval, name, fd.ty)
                    {
                        return Some(u);
                    }
                }
                None
            }
            ExprKind::MethodCall {
                receiver,
                method,
                ty_args: m_ty_args,
                args,
            } if args.is_empty()
                && is_var_path(receiver, name)
                && let Some(tgid) = self.hint_target_gid.or_else(|| {
                    self.sema
                        .mono_type_origin
                        .get(&expected)
                        .map(|&(g, _)| g)
                        .filter(|&g| {
                            self.sema.generic_types[g.0 as usize].name == "Ptr"
                                || matches!(
                                    method.as_str(),
                                    "as_context_mut" | "as_context" | "as_ctx"
                                )
                        })
                })
                && !matches!(
                    method.as_str(),
                    "into"
                        | "unwrap"
                        | "expect"
                        | "collect"
                        | "into_iter"
                        | "iter"
                        | "iter_mut"
                        | "into_pairs"
                        | "pairs"
                ) =>
            {
                let is_ptr_gid = self.sema.generic_types[tgid.0 as usize].name == "Ptr";
                let mut matched_ty: Option<TypeId> = None;
                let mut ambiguous = false;
                self.sema.sync_generic_impl_index();
                let cand_gis = self
                    .sema
                    .generic_impls_by_gid
                    .get(&tgid)
                    .cloned()
                    .unwrap_or_default();
                for gi in cand_gis {
                    let (imp_mod, imp_gens, f_gens, imp_target, ret_te) = {
                        let imp = &self.sema.generic_impls[gi];
                        let Some(fdecl) = imp.block.items.iter().find_map(|it| match &it.kind {
                            ItemKind::Fn(f)
                                if f.name == *method
                                    && (f.generics.is_empty()
                                        || (is_ptr_gid && !m_ty_args.is_empty()))
                                    && f.params.len() == 1
                                    && matches!(
                                        f.params.first(),
                                        Some(FnParam::SelfParam { .. })
                                    ) =>
                            {
                                Some(f)
                            }
                            _ => None,
                        }) else {
                            continue;
                        };
                        let Some(rt) = fdecl.ret.clone() else {
                            continue;
                        };
                        (
                            imp.mod_id,
                            imp.block.generics.clone(),
                            fdecl.generics.clone(),
                            imp.block.target.clone(),
                            rt,
                        )
                    };
                    let mut all_gens = imp_gens.clone();
                    all_gens.extend(f_gens.iter().cloned());
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    self.sema.unify_type_expr(
                        &ret_te, expected, &all_gens, &mut inf_t, &mut inf_c, imp_mod, None,
                    );
                    if is_ptr_gid && !inf_t.is_empty() && imp_gens.len() >= 2 {
                        for gp in &imp_gens {
                            if let GenericParam::Type { name: gname, .. } = gp {
                                inf_t.entry(gname.clone()).or_insert(TY_UNIT);
                            }
                        }
                    }
                    let mut subst = SubstEnv {
                        types: inf_t,
                        consts: inf_c,
                        ..SubstEnv::default()
                    };
                    self.sema
                        .bind_generic_trait_bound_args(&imp_gens, imp_mod, None, &mut subst);
                    self.sema.push_subst(subst);
                    let target_res = self.sema.resolve_type(&imp_target, imp_mod, None).ok();
                    self.sema.pop_subst();
                    if let Some(tty) = target_res {
                        if matched_ty.is_some_and(|prev| prev != tty) {
                            ambiguous = true;
                            break;
                        }
                        matched_ty = Some(tty);
                    }
                }
                if matched_ty.is_none()
                    && !ambiguous
                    && matches!(method.as_str(), "as_context_mut" | "as_context")
                    && self
                        .sema
                        .find_trait_impl_method(expected, method, None)
                        .is_some()
                {
                    return Some(expected);
                }
                if !ambiguous { matched_ty } else { None }
            }
            ExprKind::Index { base, index }
                if is_var_path(base, name) && !matches!(index.kind, ExprKind::Range { .. }) =>
            {
                Some(self.sema.types.intern_slice(expected))
            }
            ExprKind::MethodCall {
                receiver, method, ..
            } if matches!(method.as_str(), "or_else" | "or")
                && expr_mentions_ident(receiver, name) =>
            {
                self.unwrap_var_use(receiver, name, expected)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if method == "map_err" && args.len() == 1 && expr_mentions_ident(receiver, name) => {
                let err_in = match &args[0].kind {
                    ExprKind::Closure {
                        params,
                        body: cbody,
                        ..
                    } if params.len() == 1 => {
                        let p0 = &params[0];
                        p0.ty
                            .as_ref()
                            .filter(|te| !super::super::ast_util::type_expr_has_infer(te))
                            .and_then(|te| {
                                self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                            })
                            .or_else(|| match &p0.pat.kind {
                                PatKind::Path(segs)
                                | PatKind::Struct { path: segs, .. }
                                | PatKind::TupleStruct { path: segs, .. } => self
                                    .sema
                                    .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                                    .map(|(ety, _)| ety)
                                    .or_else(|| {
                                        self.sema.resolve_type_path(segs, self.mod_id, self.self_ty)
                                    }),
                                PatKind::Ident {
                                    name: pname,
                                    subpat: None,
                                    ..
                                } => self.scan_expr_for_var_hint(pname, cbody),
                                _ => None,
                            })
                    }
                    ExprKind::Path { segs, .. } => self
                        .sema
                        .resolve_fn_path(segs, self.mod_id, self.self_ty)
                        .and_then(|fid| {
                            let ps = &self.sema.fn_sigs[fid.0 as usize].params;
                            (ps.len() == 1).then(|| ps[0])
                        }),
                    _ => None,
                };
                let et_in = err_in?;
                if let Some(res_gid) = self.sema.core_result_gid()
                    && let TypeKind::Enum(exp_et) = self.sema.types.get(expected).clone()
                    && let Some(ok_v) = exp_et
                        .variants
                        .iter()
                        .find(|v| v.name == "Ok" && v.fields.len() == 1)
                    && let Ok(in_res) = self.sema.instantiate_generic_type_mono(
                        res_gid,
                        vec![MonoArg::Type(ok_v.fields[0].ty), MonoArg::Type(et_in)],
                        expr.span,
                    )
                {
                    self.unwrap_var_use(receiver, name, in_res)
                } else {
                    None
                }
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if method == "try_into"
                && args.is_empty()
                && expr_mentions_ident(receiver, name)
                && let Some((rgid, rargs)) = self.sema.mono_type_origin.get(&expected).cloned()
                && self.sema.generic_types[rgid.0 as usize].name == "Result"
                && let Some(&MonoArg::Type(ok_ty)) = rargs.first()
                && let TypeKind::Array { elem, .. } = *self.sema.types.get(ok_ty)
                && let Some(vgid) = self.sema.core_vec_gid()
                && let Ok(vec_ty) = self.sema.instantiate_generic_type_mono(
                    vgid,
                    vec![MonoArg::Type(elem)],
                    expr.span,
                ) =>
            {
                self.unwrap_var_use(receiver, name, vec_ty)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if matches!(
                method.as_str(),
                "unwrap" | "expect" | "unwrap_or" | "unwrap_or_else" | "unwrap_or_default"
            ) && is_var_path(receiver, name)
                && let Some(rgid) = self.sema.core_result_gid()
                && self.hint_target_gid == Some(rgid)
                && let Some(err_ty) = self.try_err_hint
                && !self.sema.types.is_unsized(expected)
                && let Ok(res_ty) = self.sema.instantiate_generic_type_mono(
                    rgid,
                    vec![MonoArg::Type(expected), MonoArg::Type(err_ty)],
                    expr.span,
                ) =>
            {
                Some(res_ty)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if matches!(
                method.as_str(),
                "unwrap" | "expect" | "unwrap_or" | "unwrap_or_else" | "unwrap_or_default"
            ) && !(method == "unwrap_or_else"
                && args.first().is_some_and(
                    |a| matches!(&a.kind, ExprKind::Closure { params, .. } if !params.is_empty()),
                ))
                && expr_mentions_ident(receiver, name)
                && let Some(ogid) = self.sema.core_option_gid()
                && (!is_var_path(receiver, name)
                    || self.hint_target_gid.is_none_or(|g| g == ogid))
                && let Ok(opt_ty) = self.sema.instantiate_generic_type_mono(
                    ogid,
                    vec![MonoArg::Type(expected)],
                    expr.span,
                ) =>
            {
                self.unwrap_var_use(receiver, name, opt_ty)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if method == "collect" && args.is_empty() => {
                let elem_ty = self
                    .sema
                    .vec_elem_ty(expected)
                    .or_else(|| {
                        let (gid, margs) = self.sema.mono_type_origin.get(&expected).cloned()?;
                        match self.sema.generic_types[gid.0 as usize].name.as_str() {
                            "HashMap" | "BTreeMap" | "IndexMap" => {
                                if let (Some(MonoArg::Type(k)), Some(MonoArg::Type(v))) =
                                    (margs.first(), margs.get(1))
                                {
                                    Some(self.sema.types.intern_tuple(vec![*k, *v]))
                                } else {
                                    None
                                }
                            }
                            "HashSet" | "BTreeSet" | "VecDeque" | "BinaryHeap" | "IndexSet"
                            | "UnordSet" => match margs.first() {
                                Some(MonoArg::Type(e)) => Some(*e),
                                _ => None,
                            },
                            _ => None,
                        }
                    })
                    .or_else(|| {
                        let inner = self
                            .sema
                            .box_inner_ty(expected)
                            .or_else(|| self.sema.types.deref_inner(expected))
                            .unwrap_or(expected);
                        match self.sema.types.get(inner) {
                            TypeKind::Slice(e) => Some(*e),
                            _ => None,
                        }
                    })?;
                self.unwrap_var_use(receiver, name, elem_ty)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if method == "chain" && args.len() == 1 => {
                let target_wrap = |this: &mut Self, elem: TypeId, sp: Span| -> Option<TypeId> {
                    if this.sema.types.is_unsized(elem) {
                        return None;
                    }
                    let tgid = this.hint_target_gid?;
                    let base_gid = this.unwrap_generic_type_alias(tgid);
                    if matches!(
                        this.sema.generic_types[base_gid.0 as usize].name.as_str(),
                        "Option"
                            | "Vec"
                            | "HashSet"
                            | "BTreeSet"
                            | "VecDeque"
                            | "IndexSet"
                            | "UnordSet"
                    ) {
                        this.sema
                            .instantiate_generic_type_mono(tgid, vec![MonoArg::Type(elem)], sp)
                            .ok()
                    } else {
                        None
                    }
                };
                if is_var_path(&args[0], name)
                    && let Some(ct) = target_wrap(self, expected, expr.span)
                {
                    return Some(ct);
                }
                if let ExprKind::Unary {
                    op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                    expr: inner,
                } = &args[0].kind
                    && is_var_path(inner, name)
                    && let Some(inner_elem) = self.sema.types.deref_inner(expected)
                    && let Some(ct) = target_wrap(self, inner_elem, expr.span)
                {
                    return Some(ct);
                }
                if is_var_path(receiver, name)
                    && let Some(ct) = target_wrap(self, expected, expr.span)
                {
                    return Some(ct);
                }
                self.unwrap_var_use(&args[0], name, expected)
                    .or_else(|| self.unwrap_var_use(receiver, name, expected))
            }
            ExprKind::MethodCall { method, args, .. }
                if method == "try_fold" && args.len() == 2 =>
            {
                let inner_exp = match self.sema.types.get(expected) {
                    TypeKind::Enum(en) => en
                        .variants
                        .iter()
                        .find(|v| matches!(v.name.as_str(), "Ok" | "Some") && v.fields.len() == 1)
                        .map(|v| v.fields[0].ty),
                    _ => None,
                };
                if let Some(ie) = inner_exp
                    && let Some(t) = self.unwrap_var_use(&args[0], name, ie)
                {
                    return Some(t);
                }
                None
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if method == "fold" && args.len() == 2 => {
                if let Some(t) = self.unwrap_var_use(&args[0], name, expected) {
                    return Some(t);
                }
                // `ms.iter().filter(|(g, _)| ...).fold(0, |a, (_, v)| a | v)` with expected `i64`:
                // combine tuple-element slot hints from `fold` (with `a: expected`) and upstream `filter`!
                if let ExprKind::Closure {
                    params: fparams,
                    body: fbody,
                    ..
                } = &args[1].kind
                    && fparams.len() == 2
                {
                    let mut root = receiver.as_ref();
                    let mut filter_closures: Vec<(&[ClosureParam], &Expr)> = Vec::new();
                    let mut saw_iter = false;
                    loop {
                        match &root.kind {
                            ExprKind::MethodCall {
                                receiver: r2,
                                method: m2,
                                args: a2,
                                ..
                            } if m2 == "filter" && a2.len() == 1 => {
                                if let ExprKind::Closure {
                                    params: fp,
                                    body: fb,
                                    ..
                                } = &a2[0].kind
                                {
                                    filter_closures.push((fp.as_slice(), fb.as_ref()));
                                }
                                root = r2;
                            }
                            ExprKind::MethodCall {
                                receiver: r2,
                                method: m2,
                                args: a2,
                                ..
                            } if matches!(m2.as_str(), "iter" | "into_iter" | "iter_mut")
                                && a2.is_empty() =>
                            {
                                saw_iter = true;
                                root = r2;
                                break;
                            }
                            _ => break,
                        }
                    }
                    if saw_iter && is_var_path(root, name) {
                        fn peel_ref_pat(p: &Pat) -> &Pat {
                            match &p.kind {
                                PatKind::Ref { inner, .. } => inner.as_ref(),
                                _ => p,
                            }
                        }
                        let item_pat = peel_ref_pat(&fparams[1].pat);
                        if let PatKind::Tuple {
                            elems: telems,
                            rest_pos: None,
                        } = &item_pat.kind
                            && !telems.is_empty()
                        {
                            let mut slots: Vec<Option<TypeId>> = vec![None; telems.len()];
                            let mark = self.hint_env.len();
                            self.push_pat_hint_bindings(&fparams[0].pat, expected, "");
                            for (j, tp) in telems.iter().enumerate() {
                                if let PatKind::Ident {
                                    name: pn,
                                    subpat: None,
                                    ..
                                } = &peel_ref_pat(tp).kind
                                    && let Some(raw) = self.scan_expr_for_var_hint(pn, fbody)
                                {
                                    slots[j] =
                                        Some(self.sema.types.deref_inner(raw).unwrap_or(raw));
                                }
                            }
                            self.hint_env.truncate(mark);
                            for (fcp, fcb) in filter_closures {
                                if fcp.len() == 1
                                    && let PatKind::Tuple {
                                        elems: felems,
                                        rest_pos: None,
                                    } = &peel_ref_pat(&fcp[0].pat).kind
                                    && felems.len() == slots.len()
                                {
                                    for (j, fp) in felems.iter().enumerate() {
                                        if slots[j].is_none()
                                            && let PatKind::Ident {
                                                name: pn,
                                                subpat: None,
                                                ..
                                            } = &peel_ref_pat(fp).kind
                                            && let Some(raw) = self.scan_expr_for_var_hint(pn, fcb)
                                        {
                                            slots[j] = Some(
                                                self.sema.types.deref_inner(raw).unwrap_or(raw),
                                            );
                                        }
                                    }
                                }
                            }
                            if slots.iter().all(Option::is_some) {
                                let tup = self
                                    .sema
                                    .types
                                    .intern_tuple(slots.into_iter().flatten().collect());
                                return Some(self.sema.types.intern_slice(tup));
                            }
                        }
                    }
                }
                None
            }
            ExprKind::MethodCall { method, args, .. }
                if method == "map"
                    && args.len() == 1
                    && let ExprKind::Closure {
                        params: cparams,
                        body: cbody,
                        ..
                    } = &args[0].kind
                    && !cparams.iter().any(|cp| pat_binds_name(&cp.pat, name))
                    && expr_mentions_ident(cbody, name)
                    && let Some((gid, margs)) =
                        self.sema.mono_type_origin.get(&expected).cloned()
                    && (Some(gid) == self.sema.core_option_gid()
                        || Some(gid) == self.sema.core_result_gid())
                    && let Some(&MonoArg::Type(mapped_ty)) = margs.first() =>
            {
                self.unwrap_var_use(cbody, name, mapped_ty)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if method == "map"
                && args.len() == 1
                && is_var_path(&args[0], name)
                && let Some((gid, margs)) = self.sema.mono_type_origin.get(&expected).cloned()
                && (Some(gid) == self.sema.core_option_gid()
                    || Some(gid) == self.sema.core_result_gid())
                && let Some(&MonoArg::Type(mapped_ty)) = margs.first() =>
            {
                let in_ty = self
                    .quick_infer_expr_ty(receiver)
                    .and_then(|rty| {
                        let inner_r = self.sema.types.deref_inner(rty).unwrap_or(rty);
                        let (rgid, rmargs) = self.sema.mono_type_origin.get(&inner_r)?;
                        if Some(*rgid) == self.sema.core_option_gid()
                            || Some(*rgid) == self.sema.core_result_gid()
                        {
                            match rmargs.first() {
                                Some(MonoArg::Type(t)) => Some(*t),
                                _ => None,
                            }
                        } else {
                            None
                        }
                    })
                    .or_else(|| self.closure_known_param_hints.first().copied().flatten())?;
                Some(self.sema.types.intern_fn_ptr(FnPtrType {
                    params: vec![in_ty],
                    ret: mapped_ty,
                    is_c_abi: false,
                    is_variadic: false,
                }))
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if method == "map"
                && args.len() == 1
                && let Some((ogid, omargs)) =
                    self.sema.mono_type_origin.get(&expected).cloned()
                && Some(ogid) == self.sema.core_option_gid()
                && let Some(&MonoArg::Type(out_ty)) = omargs.first()
                && let TypeKind::Tuple(out_tup) = self.sema.types.get(out_ty).clone()
                && let ExprKind::Closure { params, body, .. } = &args[0].kind
                && params.len() == 1
                && let PatKind::Tuple {
                    elems: pat_elems, ..
                } = &params[0].pat.kind
                && let ExprKind::Tuple(body_elems) = &body.kind
                && pat_elems.len() == out_tup.elems.len()
                && body_elems.len() == out_tup.elems.len() =>
            {
                let mut in_elems = Vec::with_capacity(pat_elems.len());
                let mut all_ok = true;
                let mut any_by_ref = false;
                for ((pe, be), &et) in pat_elems
                    .iter()
                    .zip(body_elems.iter())
                    .zip(out_tup.elems.iter())
                {
                    if let PatKind::Ident {
                        name: pname,
                        subpat: None,
                        ..
                    } = &pe.kind
                        && let Some(pt) = self.unwrap_var_use(be, pname, et).or_else(|| {
                            let saved_tgid = self.hint_target_gid.take();
                            let r = self.scan_expr_for_var_hint(pname, be);
                            self.hint_target_gid = saved_tgid;
                            r
                        })
                    {
                        if let Some(derefed) = self.sema.types.deref_inner(pt)
                            && !self.sema.types.is_unsized(derefed)
                        {
                            any_by_ref = true;
                            in_elems.push(derefed);
                        } else {
                            in_elems.push(pt);
                        }
                    } else {
                        all_ok = false;
                        break;
                    }
                }
                if all_ok {
                    let in_tup = self.sema.types.intern_tuple(in_elems);
                    let wrapped = if any_by_ref {
                        self.sema.types.intern_ref(false, in_tup)
                    } else {
                        in_tup
                    };
                    if let Ok(opt_in) = self.sema.instantiate_generic_type_mono(
                        ogid,
                        vec![MonoArg::Type(wrapped)],
                        expr.span,
                    ) {
                        self.unwrap_var_use(receiver, name, opt_in)
                    } else {
                        None
                    }
                } else {
                    None
                }
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if method == "map"
                && args.len() == 1
                && expr_mentions_ident(receiver, name)
                && let ExprKind::Closure {
                    params: cparams,
                    body: cbody,
                    ..
                } = &args[0].kind
                && cparams.len() == 1 =>
            {
                let monad_wrap: Option<(GenericTypeId, TypeId, Option<TypeId>)> =
                    if is_var_path(receiver, name)
                        && let Some((gid, margs)) =
                            self.sema.mono_type_origin.get(&expected).cloned()
                        && (Some(gid) == self.sema.core_option_gid()
                            || Some(gid) == self.sema.core_result_gid())
                        && let Some(&MonoArg::Type(out_ty)) = margs.first()
                        && self.hint_target_gid.is_none_or(|tg| tg == gid)
                    {
                        let body_is_monad = {
                            let mut t = cbody.as_ref();
                            while let ExprKind::Block { block, .. } = &t.kind {
                                if let Some(bt) = block.tail.as_deref() {
                                    t = bt;
                                } else {
                                    break;
                                }
                            }
                            matches!(
                                &t.kind,
                                ExprKind::Path { segs, .. }
                                    if segs.last().map(String::as_str) == Some("None")
                            ) || matches!(
                                &t.kind,
                                ExprKind::Call { callee, args: ca }
                                    if ca.len() == 1
                                        && matches!(
                                            &callee.kind,
                                            ExprKind::Path { segs, .. }
                                                if matches!(
                                                    segs.last().map(String::as_str),
                                                    Some("Some" | "Ok" | "Err")
                                                )
                                        )
                            )
                        };
                        if body_is_monad {
                            None
                        } else {
                            let err_ty = if Some(gid) == self.sema.core_result_gid() {
                                match margs.get(1) {
                                    Some(&MonoArg::Type(et)) => Some(et),
                                    _ => None,
                                }
                            } else {
                                None
                            };
                            Some((gid, out_ty, err_ty))
                        }
                    } else {
                        None
                    };
                let body_expected = monad_wrap.map_or(expected, |(_, out_ty, _)| out_ty);
                let in_item_opt = {
                    let saved_tgid = self.hint_target_gid.take();
                    let res = match &cparams[0].pat.kind {
                        PatKind::Ident {
                            name: pname,
                            subpat: None,
                            ..
                        } => self.unwrap_var_use(cbody, pname, body_expected),
                        PatKind::Tuple {
                            elems: pats,
                            rest_pos: None,
                        } if !pats.is_empty() => {
                            let mut slot_tys = Vec::with_capacity(pats.len());
                            let mut all_ok = true;
                            for p in pats {
                                if let PatKind::Ident {
                                    name: pname,
                                    subpat: None,
                                    ..
                                } = &p.kind
                                    && let Some(st) =
                                        self.unwrap_var_use(cbody, pname, body_expected)
                                {
                                    slot_tys.push(st);
                                } else {
                                    all_ok = false;
                                    break;
                                }
                            }
                            all_ok.then(|| self.sema.types.intern_tuple(slot_tys))
                        }
                        _ => None,
                    };
                    self.hint_target_gid = saved_tgid;
                    res
                };
                in_item_opt.and_then(|in_item| {
                    let recv_exp = if let Some((gid, _, err_ty)) = monad_wrap {
                        if self.sema.types.is_unsized(in_item) {
                            return None;
                        }
                        let margs = if let Some(et) = err_ty {
                            vec![MonoArg::Type(in_item), MonoArg::Type(et)]
                        } else {
                            vec![MonoArg::Type(in_item)]
                        };
                        self.sema
                            .instantiate_generic_type_mono(gid, margs, expr.span)
                            .ok()?
                    } else {
                        in_item
                    };
                    self.unwrap_var_use(receiver, name, recv_exp)
                })
            }
            ExprKind::Index { base, index } => {
                if matches!(index.kind, ExprKind::Range { .. }) {
                    if let TypeKind::Slice(elem) = self.sema.types.get(expected).clone() {
                        if let Some(t) = self.unwrap_var_use(base, name, expected) {
                            return Some(t);
                        }
                        if let Some(vgid) = self.sema.core_vec_gid()
                            && let Ok(vty) = self.sema.instantiate_generic_type_mono(
                                vgid,
                                vec![MonoArg::Type(elem)],
                                expr.span,
                            )
                        {
                            if let Some(t) = self.unwrap_var_use(base, name, vty) {
                                return Some(t);
                            }
                            let ref_vty = self.sema.types.intern_ref(false, vty);
                            if let Some(t) = self.unwrap_var_use(base, name, ref_vty) {
                                return Some(t);
                            }
                        }
                    }
                } else if !self.sema.types.is_unsized(expected) {
                    let sl = self.sema.types.intern_slice(expected);
                    if let Some(t) = self.unwrap_var_use(base, name, sl) {
                        return Some(t);
                    }
                }
                None
            }
            ExprKind::Field {
                base,
                field: FieldName::Named(fnm),
            } if fnm == "await"
                && is_var_path(base, name)
                && let Some(raw_tgid) = self.hint_target_gid
                && let Some(fut_tid) = self.sema.core_future_trait_id() =>
            {
                let tgid = self.unwrap_generic_type_alias(raw_tgid);
                let unwrapped_opt = self
                    .sema
                    .mono_type_origin
                    .get(&expected)
                    .and_then(|(g, ma)| {
                        (Some(*g) == self.sema.core_option_gid()).then(|| match ma.first() {
                            Some(MonoArg::Type(t)) => Some(*t),
                            _ => None,
                        })
                    })
                    .flatten();
                self.sema.sync_trait_impl_index();
                let mut cand_idxs = Vec::new();
                for head in [
                    crate::rust::sema::ImplTargetHead::Generic(tgid),
                    crate::rust::sema::ImplTargetHead::Unresolved,
                ] {
                    if let Some(v) = self.sema.trait_impls_by_trait_head.get(&(fut_tid, head)) {
                        cand_idxs.extend_from_slice(v);
                    }
                }
                for idx in cand_idxs {
                    let imp_mod = self.sema.trait_impls[idx].mod_id;
                    let imp_target = self.sema.trait_impls[idx].block.target.clone();
                    let imp_gens = self.sema.trait_impls[idx].block.generics.clone();
                    let TypeExprKind::Path { segs: tsegs, .. } = &imp_target.kind else {
                        continue;
                    };
                    if self
                        .sema
                        .resolve_generic_type_path(tsegs, imp_mod)
                        .map(|g| self.unwrap_generic_type_alias(g))
                        != Some(tgid)
                    {
                        continue;
                    }
                    let Some(out_te) =
                        self.sema.trait_impls[idx]
                            .block
                            .items
                            .iter()
                            .find_map(|it| match &it.kind {
                                ItemKind::TypeAlias { name: an, ty, .. } if an == "Output" => {
                                    Some(ty.clone())
                                }
                                _ => None,
                            })
                    else {
                        continue;
                    };
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    self.sema.unify_type_expr(
                        &out_te, expected, &imp_gens, &mut inf_t, &mut inf_c, imp_mod, None,
                    );
                    if inf_t.is_empty()
                        && inf_c.is_empty()
                        && let Some(inner_ok) = unwrapped_opt
                    {
                        let (umod, exp_out) =
                            self.expand_type_alias_for_unify(imp_mod, out_te.clone());
                        if let TypeExprKind::Path {
                            segs: osegs,
                            args: oargs,
                        } = &exp_out.kind
                            && matches!(osegs.last().map(String::as_str), Some("Result" | "Option"))
                            && let Some(GenericArg::Type(ok_te)) = oargs.first()
                        {
                            self.sema.unify_type_expr(
                                ok_te, inner_ok, &imp_gens, &mut inf_t, &mut inf_c, umod, None,
                            );
                        }
                    }
                    if (!inf_t.is_empty() || !inf_c.is_empty())
                        && let Some(recv_ty) =
                            self.try_resolve_under(&imp_target, imp_mod, None, None, &inf_t, &inf_c)
                    {
                        return Some(recv_ty);
                    }
                }
                None
            }
            ExprKind::Range { start, end, .. } => {
                let elem_ty = self
                    .sema
                    .mono_type_origin
                    .get(&expected)
                    .and_then(|(gid, margs)| {
                        matches!(
                            self.sema.generic_types[gid.0 as usize].name.as_str(),
                            "Range"
                                | "RangeInclusive"
                                | "RangeFrom"
                                | "RangeTo"
                                | "RangeToInclusive"
                        )
                        .then(|| match margs.first() {
                            Some(MonoArg::Type(t)) => Some(*t),
                            _ => None,
                        })
                        .flatten()
                    })
                    .unwrap_or(expected);
                start
                    .as_deref()
                    .and_then(|s| self.unwrap_var_use(s, name, elem_ty))
                    .or_else(|| {
                        end.as_deref()
                            .and_then(|e| self.unwrap_var_use(e, name, elem_ty))
                    })
            }
            ExprKind::MethodCall { method, args, .. }
                if matches!(method.as_str(), "random_range" | "gen_range")
                    && args.len() == 1
                    && (self.sema.types.is_int(expected) || self.sema.types.is_float(expected)) =>
            {
                self.unwrap_var_use(&args[0], name, expected)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if method == "map"
                && args.len() == 1
                && let ExprKind::Path { segs, .. } = &args[0].kind
                && segs.len() >= 2
                && segs[segs.len() - 2] == "Option"
                && segs.last().map(String::as_str) == Some("unwrap")
                && let TypeKind::Array { elem, len } = self.sema.types.get(expected).clone()
                && let Some(opt_gid) = self.sema.core_option_gid()
                && let Ok(opt_elem) = self.sema.instantiate_generic_type_mono(
                    opt_gid,
                    vec![MonoArg::Type(elem)],
                    expr.span,
                ) =>
            {
                let arr_opt = self.sema.types.intern_array(opt_elem, len);
                self.unwrap_var_use(receiver, name, arr_opt)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if method == "take"
                && args.is_empty()
                && self.hint_target_gid == self.sema.core_option_gid()
                && self
                    .sema
                    .mono_type_origin
                    .get(&expected)
                    .is_some_and(|(og, _)| Some(*og) == self.sema.core_option_gid()) =>
            {
                self.unwrap_var_use(receiver, name, expected)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if args.is_empty()
                && !matches!(
                    method.as_str(),
                    "as_deref" | "as_deref_mut" | "as_ref" | "as_mut" | "take"
                )
                && (method == "clone"
                    || (self.sema.is_string_ty(expected)
                        && matches!(
                            method.as_str(),
                            "to_lowercase"
                                | "to_uppercase"
                                | "to_ascii_lowercase"
                                | "to_ascii_uppercase"
                        ))
                    || self
                        .sema
                        .get_inherent_method(expected, method)
                        .is_some_and(|fid| {
                            let sig = &self.sema.fn_sigs[fid.0 as usize];
                            sig.self_param.is_some() && sig.params.len() == 1 && sig.ret == expected
                        })
                    || self
                        .sema
                        .find_generic_impl_method(expected, method)
                        .is_some_and(|(_, imp_subst, fdecl, _, imp_mod, _)| {
                            fdecl.generics.is_empty()
                                && fdecl.params.len() == 1
                                && matches!(fdecl.params.first(), Some(FnParam::SelfParam { .. }))
                                && fdecl.ret.as_ref().is_some_and(|rt| {
                                    self.try_resolve_under(
                                        rt,
                                        imp_mod,
                                        Some(expected),
                                        Some(&imp_subst),
                                        &BTreeMap::new(),
                                        &BTreeMap::new(),
                                    ) == Some(expected)
                                })
                        })) =>
            {
                self.unwrap_var_use(receiver, name, expected)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if matches!(method.as_str(), "copied" | "cloned") && args.is_empty() => {
                if let Some((gid, margs)) = self.sema.mono_type_origin.get(&expected).cloned()
                    && Some(self.unwrap_generic_type_alias(gid)) == self.sema.core_option_gid()
                    && let Some(&MonoArg::Type(val_ty)) = margs.first()
                    && !matches!(self.sema.types.get(val_ty), TypeKind::Ref { .. })
                    && let ref_val_ty = self.sema.types.intern_ref(false, val_ty)
                    && let Ok(opt_ref_ty) = self.sema.instantiate_generic_type_mono(
                        gid,
                        vec![MonoArg::Type(ref_val_ty)],
                        expr.span,
                    )
                    && let Some(t) = self.unwrap_var_use(receiver, name, opt_ref_ty)
                {
                    return Some(t);
                }
                let inner_exp = if let Some((gid, margs)) =
                    self.sema.mono_type_origin.get(&expected).cloned()
                    && matches!(
                        self.sema.generic_types[gid.0 as usize].name.as_str(),
                        "Copied" | "Cloned"
                    )
                    && let Some(&MonoArg::Type(it)) = margs.first()
                {
                    it
                } else {
                    expected
                };
                self.unwrap_var_use(receiver, name, inner_exp)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if method == "clone" && args.is_empty() && !self.sema.types.is_unsized(expected) => {
                self.unwrap_var_use(receiver, name, expected)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if matches!(method.as_str(), "as_slice" | "as_mut_slice") && args.is_empty() => {
                let inner = self.sema.types.deref_inner(expected).unwrap_or(expected);
                if let TypeKind::Slice(elem) = self.sema.types.get(inner).clone()
                    && !self.sema.types.is_unsized(elem)
                    && let Some(vgid) = self.sema.core_vec_gid()
                    && let Ok(vty) = self.sema.instantiate_generic_type_mono(
                        vgid,
                        vec![MonoArg::Type(elem)],
                        expr.span,
                    )
                    && let Some(t) = self.unwrap_var_use(receiver, name, vty)
                {
                    return Some(t);
                }
                self.unwrap_var_use(receiver, name, inner)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if matches!(method.as_str(), "as_deref" | "as_deref_mut")
                && args.is_empty()
                && let Some((ogid, omargs)) =
                    self.sema.mono_type_origin.get(&expected).cloned()
                && Some(ogid) == self.sema.core_option_gid()
                && let Some(&MonoArg::Type(ref_ty)) = omargs.first()
                && let Some(deref_target) = self.sema.types.deref_inner(ref_ty)
                && let TypeKind::Slice(elem) = self.sema.types.get(deref_target).clone()
                && !self.sema.types.is_unsized(elem)
                && let Some(vgid) = self.sema.core_vec_gid()
                && let Ok(vty) = self.sema.instantiate_generic_type_mono(
                    vgid,
                    vec![MonoArg::Type(elem)],
                    expr.span,
                )
                && let Ok(opt_vty) = self.sema.instantiate_generic_type_mono(
                    ogid,
                    vec![MonoArg::Type(vty)],
                    expr.span,
                ) =>
            {
                self.unwrap_var_use(receiver, name, opt_vty)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if matches!(method.as_str(), "iter" | "iter_mut") && args.is_empty() => {
                if let Some((gid, margs)) = self.sema.mono_type_origin.get(&expected).cloned()
                    && matches!(
                        self.sema.generic_types[self.unwrap_generic_type_alias(gid).0 as usize]
                            .name
                            .as_str(),
                        "SliceIter" | "SliceIterMut"
                    )
                    && let Some(&MonoArg::Type(elem)) = margs.first()
                {
                    let sl = self.sema.types.intern_slice(elem);
                    let sl_ref = self.sema.types.intern_ref(method == "iter_mut", sl);
                    return self.unwrap_var_use(receiver, name, sl_ref);
                }
                let exp_is_iter = self
                    .sema
                    .core_trait_id("iter", "Iterator")
                    .is_some_and(|it| self.sema.type_implements_trait(expected, it));
                if !exp_is_iter && !self.sema.types.is_unsized(expected) {
                    let elem = self.sema.types.deref_inner(expected).unwrap_or(expected);
                    if !self.sema.types.is_unsized(elem) {
                        if self.hint_prefer_slice {
                            let sl = self.sema.types.intern_slice(elem);
                            let sl_ref = self.sema.types.intern_ref(method == "iter_mut", sl);
                            if let Some(t) = self.unwrap_var_use(receiver, name, sl_ref) {
                                return Some(t);
                            }
                        } else if let Some(vgid) = self.sema.core_vec_gid()
                            && let Ok(vty) = self.sema.instantiate_generic_type_mono(
                                vgid,
                                vec![MonoArg::Type(elem)],
                                expr.span,
                            )
                            && let Some(t) = self.unwrap_var_use(receiver, name, vty)
                        {
                            return Some(t);
                        }
                    }
                }
                None
            }
            ExprKind::MethodCall { method, args, .. }
                if method == "unwrap_or_else"
                    && args.len() == 1
                    && let ExprKind::Closure { body, .. } = &args[0].kind =>
            {
                self.unwrap_var_use(body, name, expected)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if matches!(
                method.as_str(),
                "filter"
                    | "take"
                    | "skip"
                    | "rev"
                    | "cycle"
                    | "peekable"
                    | "fuse"
                    | "step_by"
                    | "inspect"
                    | "take_while"
                    | "skip_while"
            ) && !(method == "take" && args.is_empty()) =>
            {
                self.unwrap_var_use(receiver, name, expected)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if method == "into_iter" && args.is_empty() => {
                if let Some((gid, margs)) = self.sema.mono_type_origin.get(&expected).cloned()
                    && self.sema.generic_types[gid.0 as usize].name == "VecIntoIter"
                    && let Some(&MonoArg::Type(elem)) = margs.first()
                    && let Some(vgid) = self.sema.core_vec_gid()
                    && let Ok(vty) = self.sema.instantiate_generic_type_mono(
                        vgid,
                        vec![MonoArg::Type(elem)],
                        expr.span,
                    )
                {
                    return self.unwrap_var_use(receiver, name, vty);
                }
                if let Some(tgid) = self.hint_target_gid
                    && {
                        let base_gid = self.unwrap_generic_type_alias(tgid);
                        matches!(
                            self.sema.generic_types[base_gid.0 as usize].name.as_str(),
                            "Option"
                                | "HashMap"
                                | "BTreeMap"
                                | "IndexMap"
                                | "HashSet"
                                | "BTreeSet"
                                | "VecDeque"
                                | "BinaryHeap"
                                | "IndexSet"
                                | "UnordSet"
                        )
                    }
                    && let Some(cty) = self.instantiate_collect_container(tgid, expected, expr.span)
                    && let Some(t) = self.unwrap_var_use(receiver, name, cty)
                {
                    return Some(t);
                }
                let exp_is_iter = self
                    .sema
                    .core_trait_id("iter", "Iterator")
                    .is_some_and(|it| self.sema.type_implements_trait(expected, it));
                if exp_is_iter && self.hint_target_gid != self.sema.core_vec_gid() {
                    return None;
                }
                if let Some(vgid) = self.sema.core_vec_gid()
                    && !self.sema.types.is_unsized(expected)
                    && let Ok(vty) = self.sema.instantiate_generic_type_mono(
                        vgid,
                        vec![MonoArg::Type(expected)],
                        expr.span,
                    )
                    && let Some(t) = self.unwrap_var_use(receiver, name, vty)
                {
                    return Some(t);
                }
                self.unwrap_var_use(receiver, name, expected)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if method == "map"
                && args.len() == 1
                && expr_mentions_ident(receiver, name)
                && matches!(
                    &args[0].kind,
                    ExprKind::Path { segs, .. }
                        if matches!(
                            segs.last().map(String::as_str),
                            Some("into_value" | "value")
                        )
                ) =>
            {
                self.unwrap_var_use(receiver, name, expected)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if matches!(method.as_str(), "into_value" | "value") && args.is_empty() => {
                let inner_exp = if method == "value" {
                    self.sema.types.deref_inner(expected).unwrap_or(expected)
                } else {
                    expected
                };
                self.unwrap_var_use(receiver, name, inner_exp)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if matches!(method.as_str(), "into_pairs" | "pairs") && args.is_empty() => {
                let elem_ty = if method == "pairs" {
                    self.sema.types.deref_inner(expected).unwrap_or(expected)
                } else {
                    expected
                };
                if is_var_path(receiver, name)
                    && let Some(tgid) = self.hint_target_gid
                    && !self.sema.types.is_unsized(elem_ty)
                {
                    let gparams = self.sema.generic_types[tgid.0 as usize].generics.len();
                    if gparams >= 1 {
                        let mut margs = vec![MonoArg::Type(elem_ty)];
                        for _ in 1..gparams {
                            margs.push(MonoArg::Type(TY_UNIT));
                        }
                        if let Ok(cty) = self
                            .sema
                            .instantiate_generic_type_mono(tgid, margs, expr.span)
                        {
                            return Some(cty);
                        }
                    }
                }
                self.unwrap_var_use(receiver, name, elem_ty)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if matches!(method.as_str(), "get" | "get_mut" | "remove")
                && args.len() == 1
                && is_var_path(receiver, name)
                && let Some(tgid) = self.hint_target_gid
                && let Some((exp_gid, exp_margs)) =
                    self.sema.mono_type_origin.get(&expected).cloned()
                && Some(self.unwrap_generic_type_alias(exp_gid)) == self.sema.core_option_gid()
                && let Some(MonoArg::Type(val_ref_ty)) = exp_margs.first()
                && let Some(val_ty) = if method == "remove" {
                    Some(*val_ref_ty)
                } else {
                    self.sema.types.deref_inner(*val_ref_ty)
                }
                && !self.sema.types.is_unsized(val_ty)
                && let Some(raw_key_ty) = self.quick_infer_expr_ty(&args[0]) =>
            {
                let key_ty = self
                    .sema
                    .types
                    .deref_inner(raw_key_ty)
                    .unwrap_or(raw_key_ty);
                let eff_gid = self.unwrap_generic_type_alias(tgid);
                let map_name = self.sema.generic_types[eff_gid.0 as usize].name.as_str();
                if matches!(map_name, "HashMap" | "BTreeMap" | "IndexMap" | "UnordMap")
                    && !self.sema.types.is_unsized(key_ty)
                {
                    let (tmod, tgens) = {
                        let tpl = &self.sema.generic_types[tgid.0 as usize];
                        (tpl.mod_id, tpl.generics.clone())
                    };
                    let mut margs = vec![MonoArg::Type(key_ty), MonoArg::Type(val_ty)];
                    let mut ok = tgens.len() >= 2;
                    for gp in tgens.iter().skip(2) {
                        if let GenericParam::Type {
                            default: Some(def_te),
                            ..
                        } = gp
                            && let Ok(dt) = self.sema.resolve_type(def_te, tmod, None)
                        {
                            margs.push(MonoArg::Type(dt));
                        } else {
                            ok = false;
                            break;
                        }
                    }
                    if ok
                        && let Ok(mt) = self
                            .sema
                            .instantiate_generic_type_mono(tgid, margs, expr.span)
                    {
                        return Some(mt);
                    }
                }
                None
            }
            _ => self.unwrap_var_use_from(expr, name, expected),
        }
    }
}
