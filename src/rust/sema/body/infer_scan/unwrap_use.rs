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
            && let ExprKind::MethodCall(__mc) = &inner.kind
            && let MethodCallExpr {
                receiver: mrecv,
                method: mm,
                ..
            } = __mc.as_ref()
            && is_var_path(mrecv, name)
            && mm == "get_pixel"
            && let Some(tgid) = self.hint_target_gid
            && self.sema.generic_types[tgid.0 as usize].name == "ImageBuffer"
        {
            return Some(expected);
        }
        match &expr.kind {
            ExprKind::Path { segs, args: __pa }
                if segs.len() == 1
                    && segs[0] == name
                    && __pa.parent_ty_args().is_empty()
                    && __pa.ty_args().is_empty() =>
            {
                Some(expected)
            }
            ExprKind::Field {
                base,
                field: FieldName::Named(fname),
            } if is_var_path(base, name)
                && !self.sema.types.is_unsized(expected)
                && let Some(tgid) = self.hint_target_gid =>
            {
                let eff_gid = self.unwrap_generic_type_alias(tgid);
                let tpl = self.sema.generic_types[eff_gid.0 as usize].clone();
                if let crate::rust::sema::generics::GenericTypeKind::Struct(sd) = &tpl.kind
                    && let StructKind::Named(nfs) = &sd.kind
                    && let Some(fdecl) = nfs.iter().find(|f| f.name == *fname)
                {
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    self.sema.unify_type_expr(
                        &fdecl.ty,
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
                    ) && let Ok(st) = self
                        .sema
                        .instantiate_generic_type_mono(eff_gid, margs, expr.span)
                    {
                        return Some(st);
                    }
                }
                None
            }
            ExprKind::Block { block, .. }
                if block.stmts.is_empty()
                    && let Some(t) = block.tail.as_deref() =>
            {
                self.unwrap_var_use(t, name, expected)
            }
            ExprKind::Tuple(es) => {
                let TypeKind::Tuple(tt) = self.sema.types.get(expected).clone() else {
                    return None;
                };
                if tt.elems.len() != es.len() {
                    return None;
                }
                for (e, &et) in es.iter().zip(tt.elems.iter()) {
                    if let Some(found) = self.unwrap_var_use(e, name, et) {
                        return Some(found);
                    }
                }
                None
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
                                        ItemKind::TypeAlias(__ta)
                                            if let TypeAliasDecl { name, ty, .. } =
                                                __ta.as_ref()
                                                && name == "Target" =>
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
                                ItemKind::TypeAlias(__ta)
                                    if let TypeAliasDecl { name, ty, .. } = __ta.as_ref()
                                        && name == "Target" =>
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
            ExprKind::Array(es) => {
                let elem = match self.sema.types.get(expected) {
                    TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                    _ => None,
                }?;
                for e in es {
                    if expr_mentions_ident(e, name)
                        && let Some(t) = self.unwrap_var_use(e, name, elem)
                    {
                        return Some(t);
                    }
                }
                None
            }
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
                        ItemKind::TypeAlias(__ta)
                            if let TypeAliasDecl { name, ty, .. } = __ta.as_ref()
                                && name == "Output" =>
                        {
                            Some(ty)
                        }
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
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr {
                    receiver,
                    method,
                    args,
                    ..
                } = __mc.as_ref()
                    && ((method == "clone" && args.is_empty())
                        || (matches!(method.as_str(), "map_addr" | "with_addr")
                            && args.len() == 1)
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
                            ))) =>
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
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr { method, args, .. } = __mc.as_ref()
                    && method == "then"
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
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr {
                    receiver,
                    method,
                    args,
                    ..
                } = __mc.as_ref()
                    && matches!(method.as_str(), "boxed" | "boxed_local")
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
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr { method, args, .. } = __mc.as_ref()
                    && method == "spawn"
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
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr {
                    receiver,
                    method,
                    args,
                    ..
                } = __mc.as_ref()
                    && method == "instrument"
                    && args.len() == 1
                    && let Some((igid, imargs)) =
                        self.sema.mono_type_origin.get(&expected).cloned()
                    && self.sema.generic_types[igid.0 as usize].name == "Instrumented"
                    && let Some(&MonoArg::Type(inner_t)) = imargs.first() =>
            {
                self.unwrap_var_use(receiver, name, inner_t)
            }
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr {
                    receiver,
                    method,
                    args,
                    ..
                } = __mc.as_ref()
                    && method == "unbound"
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
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr {
                    receiver,
                    method,
                    args,
                    ..
                } = __mc.as_ref()
                    && ((method == "unwrap" && args.is_empty())
                        || (method == "expect" && args.len() == 1))
                    && !self.sema.types.is_unsized(expected)
                    && let Some(ogid) = self.sema.core_option_gid()
                    && ((is_var_path(receiver, name) && self.hint_target_gid == Some(ogid))
                        || matches!(
                        &receiver.kind,
                        ExprKind::MethodCall(__mc)
                            if { let MethodCallExpr { method: rm, .. } = __mc.as_ref(); matches!(
                                rm.as_str(),
                                "first"
                                    | "last"
                                    | "first_mut"
                                    | "last_mut"
                                    | "get"
                                    | "get_mut"
                                    | "pop"
                                    | "next"
                            ) }))
                    && let Ok(opt_ty) = self.sema.instantiate_generic_type_mono(
                        ogid,
                        vec![MonoArg::Type(expected)],
                        expr.span,
                    ) =>
            {
                if is_var_path(receiver, name) {
                    Some(opt_ty)
                } else {
                    self.unwrap_var_use(receiver, name, opt_ty)
                }
            }
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr { method, args, .. } = __mc.as_ref()
                    && method == "alloc"
                    && args.len() == 1
                    && let Some(inner_t) = self.sema.types.deref_inner(expected)
                    && !self.sema.types.is_unsized(inner_t) =>
            {
                self.unwrap_var_use(&args[0], name, inner_t)
            }
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr {
                    receiver,
                    method,
                    args,
                    ..
                } = __mc.as_ref()
                    && method == "map"
                    && args.len() == 1
                    && let TypeKind::Array {
                        elem: out_elem,
                        len,
                    } = *self.sema.types.get(expected)
                    && let ExprKind::Path {
                        segs,
                        args: path_args,
                    } = &args[0].kind
                    && path_args.is_empty() =>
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
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr {
                    receiver,
                    method,
                    args,
                    ..
                } = __mc.as_ref()
                    && method == "to_vec"
                    && args.is_empty()
                    && is_var_path(receiver, name)
                    && let Some(elem) = self.sema.vec_elem_ty(expected)
                    && !self.sema.types.is_unsized(elem) =>
            {
                Some(self.sema.types.intern_slice(elem))
            }
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr {
                    receiver,
                    method,
                    args,
                    ..
                } = __mc.as_ref()
                    && matches!(method.as_str(), "as_ref" | "as_mut")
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
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr {
                    receiver,
                    method,
                    args,
                    ..
                } = __mc.as_ref()
                    && matches!(
                        method.as_str(),
                        "assume_alignment" | "bikeshed_recall_aligned"
                    )
                    && args.is_empty() =>
            {
                self.unwrap_var_use(receiver, name, expected)
            }
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr {
                    receiver,
                    method,
                    args,
                    ..
                } = __mc.as_ref()
                    && method == "as_ref"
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
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr {
                    receiver,
                    method,
                    args,
                    ..
                } = __mc.as_ref()
                    && !is_var_path(receiver, name)
                    && expr_mentions_ident(receiver, name)
                    && let Some((exp_gid, _)) =
                        self.sema.mono_type_origin.get(&expected).cloned()
                    && {
                        let eff_egid = self.unwrap_generic_type_alias(exp_gid);
                        self.sema.sync_generic_impl_index();
                        self.sema
                            .generic_impl_by_gid_method
                            .get(&(eff_egid, method.clone()))
                            .is_some_and(|cands| {
                                cands.iter().any(|&(gi_idx, item_idx)| {
                                    let imp = &self.sema.generic_impls[gi_idx];
                                    let ItemKind::Fn(f) = &imp.block.items[item_idx].kind else {
                                        return false;
                                    };
                                    f.params.len() == args.len() + 1
                                        && matches!(
                                            f.params.first(),
                                            Some(FnParam::SelfParam { .. })
                                        )
                                        && f.ret.as_ref().is_some_and(|rt| {
                                            matches!(
                                                &rt.kind,
                                                TypeExprKind::Path { segs, args: ra }
                                                    if segs.as_slice() == ["Self"] && ra.is_empty()
                                            )
                                        })
                                })
                            })
                    } =>
            {
                self.unwrap_var_use(receiver, name, expected)
            }
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr {
                    receiver,
                    method,
                    args,
                    ..
                } = __mc.as_ref()
                    && is_var_path(receiver, name)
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
                            for (fp, a) in fdecl.params.iter().skip(1).zip(args.iter()) {
                                if let FnParam::Typed { ty: pte, .. } = fp
                                    && let Some(aty) = self.quick_infer_expr_ty(a)
                                {
                                    let eff_pte = super::super::ast_util::replace_self_type_expr(
                                        pte,
                                        &imp_target,
                                    );
                                    self.sema.unify_type_expr(
                                        &eff_pte, aty, &imp_gens, &mut inf_t, &mut inf_c, imp_mod,
                                        None,
                                    );
                                }
                            }
                            let has_invalid_unsized = inf_t.iter().any(|(pname, &pty)| {
                            self.sema.types.is_unsized(pty)
                                && !imp_gens.iter().any(|gp| {
                                    matches!(
                                        gp,
                                        GenericParam::Type(__tp)
                                            if { let TypeGenericParam { name, trait_bounds, .. } = __tp.as_ref(); name == pname
                                                && trait_bounds
                                                    .iter()
                                                    .any(|b| b.last().map(String::as_str) == Some("?Sized")) })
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
            ExprKind::MethodCall(__mc16)
                if let MethodCallExpr {
                    receiver,
                    method,
                    args,
                    ..
                } = __mc16.as_ref()
                    && method == "collect"
                    && args.is_empty()
                    && let Some(elem_ty) = self.sema.vec_elem_ty(expected)
                    && let ExprKind::MethodCall(__mc) = &receiver.kind
                    && let MethodCallExpr {
                        method: mm,
                        args: margs,
                        ..
                    } = __mc.as_ref()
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
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr {
                    receiver,
                    method,
                    args,
                    ..
                } = __mc.as_ref()
                    && (matches!(method.as_str(), "as_slice" | "as_mut_slice")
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
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr {
                    receiver,
                    method,
                    args,
                    ..
                } = __mc.as_ref()
                    && matches!(method.as_str(), "as_mut_ptr" | "as_ptr")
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
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr {
                    receiver,
                    method,
                    args,
                    ..
                } = __mc.as_ref()
                    && (matches!(method.as_str(), "as_slice" | "as_mut_slice")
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
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr {
                    receiver,
                    method,
                    args,
                    ..
                } = __mc.as_ref()
                    && method == "into"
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
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr {
                    receiver,
                    method,
                    args,
                    ..
                } = __mc.as_ref()
                    && method == "as_ptr"
                    && args.is_empty()
                    && is_var_path(receiver, name)
                    && self.hint_target_gid.is_some_and(|g| {
                        self.sema.generic_types[g.0 as usize].name == "NonNull"
                    })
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
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr {
                    receiver,
                    method,
                    args,
                    ..
                } = __mc.as_ref()
                    && matches!(method.as_str(), "as_mut_ptr" | "as_ptr")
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
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr {
                    receiver,
                    method,
                    args,
                    ..
                } = __mc.as_ref()
                    && matches!(method.as_str(), "as_mut_ptr" | "as_ptr")
                    && args.is_empty()
                    && is_var_path(receiver, name)
                    && self.hint_target_gid.is_none()
                    && let TypeKind::Ptr { inner, .. } = *self.sema.types.get(expected)
                    && !self.sema.types.is_unsized(inner) =>
            {
                Some(self.sema.types.intern_slice(inner))
            }
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr {
                    receiver,
                    method,
                    ty_args,
                    args,
                } = __mc.as_ref()
                    && method == "into"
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
                                        matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name: pn, .. } = __tp.as_ref(); pn == &segs[0] })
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
                                        if let GenericParam::Type(__tp) = gp
                                            && let TypeGenericParam {
                                                name: pn,
                                                trait_bound_args,
                                                ..
                                            } = __tp.as_ref()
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
                                            && self
                                                .sema
                                                .mono_type_origin
                                                .get(&resolved)
                                                .is_some_and(|&(og, _)| {
                                                    self.unwrap_generic_type_alias(og) == eff_gid
                                                })
                                        {
                                            src_ty = Some(resolved);
                                            break;
                                        }
                                    }
                                }
                                self.sema.pop_subst();
                                if let Some(sty) = src_ty
                                    && self.sema.mono_type_origin.get(&sty).is_some_and(
                                        |&(og, _)| self.unwrap_generic_type_alias(og) == eff_gid,
                                    )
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
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr {
                    receiver,
                    method,
                    ty_args,
                    args,
                } = __mc.as_ref()
                    && method == "into"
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
                                        matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name: pn, .. } = __tp.as_ref(); pn == &segs[0] })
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
                                        if let GenericParam::Type(__tp) = gp
                                            && let TypeGenericParam {
                                                name: pn,
                                                trait_bound_args,
                                                ..
                                            } = __tp.as_ref()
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
                                            && self
                                                .sema
                                                .mono_type_origin
                                                .get(&resolved)
                                                .is_some_and(|&(og, _)| {
                                                    self.unwrap_generic_type_alias(og) == eff_gid
                                                })
                                        {
                                            src_ty = Some(resolved);
                                            break;
                                        }
                                    }
                                }
                                self.sema.pop_subst();
                                if let Some(sty) = src_ty
                                    && self.sema.mono_type_origin.get(&sty).is_some_and(
                                        |&(og, _)| self.unwrap_generic_type_alias(og) == eff_gid,
                                    )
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
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr {
                    receiver,
                    method,
                    ty_args,
                    args,
                } = __mc.as_ref()
                    && method == "into"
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
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr {
                    receiver,
                    method,
                    ty_args,
                    args,
                } = __mc.as_ref()
                    && method == "into"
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
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr {
                    receiver,
                    method,
                    args,
                    ..
                } = __mc.as_ref()
                    && matches!(method.as_str(), "ok_or" | "ok_or_else")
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
                    args: path_args,
                } = &callee.kind
                    && segs.len() >= 2
                    && path_args.is_empty()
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
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr { method, args, .. } = __mc.as_ref()
                    && method == "then_some"
                    && args.len() == 1
                    && let Some((ogid, omargs)) =
                        self.sema.mono_type_origin.get(&expected).cloned()
                    && Some(self.unwrap_generic_type_alias(ogid))
                        == self.sema.core_option_gid()
                    && let Some(&MonoArg::Type(inner)) = omargs.first() =>
            {
                self.unwrap_var_use(&args[0], name, inner)
            }
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr {
                    receiver,
                    method,
                    args,
                    ..
                } = __mc.as_ref()
                    && matches!(method.as_str(), "first" | "last" | "first_mut" | "last_mut")
                    && args.is_empty()
                    && let Some((ogid, omargs)) =
                        self.sema.mono_type_origin.get(&expected).cloned()
                    && Some(self.unwrap_generic_type_alias(ogid))
                        == self.sema.core_option_gid()
                    && let Some(&MonoArg::Type(ref_ty)) = omargs.first()
                    && let Some(elem) = self.sema.types.deref_inner(ref_ty)
                    && !self.sema.types.is_unsized(elem) =>
            {
                if let Some(vgid) = self.sema.core_vec_gid()
                    && self.hint_target_gid == Some(vgid)
                    && let Ok(vty) = self.sema.instantiate_generic_type_mono(
                        vgid,
                        vec![MonoArg::Type(elem)],
                        expr.span,
                    )
                {
                    return self.unwrap_var_use(receiver, name, vty);
                }
                let sl = self.sema.types.intern_slice(elem);
                self.unwrap_var_use(receiver, name, sl)
            }
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr {
                    receiver,
                    method,
                    args,
                    ..
                } = __mc.as_ref()
                    && matches!(method.as_str(), "get" | "get_mut")
                    && args.len() == 1
                    && matches!(args[0].kind, ExprKind::Range { .. })
                    && let Some((ogid, omargs)) =
                        self.sema.mono_type_origin.get(&expected).cloned()
                    && Some(self.unwrap_generic_type_alias(ogid))
                        == self.sema.core_option_gid()
                    && let Some(&MonoArg::Type(ref_sl)) = omargs.first()
                    && let Some(sl_ty) = self.sema.types.deref_inner(ref_sl)
                    && matches!(self.sema.types.get(sl_ty), TypeKind::Slice(_)) =>
            {
                let sl_ref = self.sema.types.intern_ref(false, sl_ty);
                self.unwrap_var_use(receiver, name, sl_ref)
            }
            ExprKind::If {
                then_blk,
                else_expr,
                ..
            } => then_blk
                .tail
                .as_deref()
                .filter(|t| expr_mentions_ident(t, name))
                .and_then(|t| self.unwrap_var_use(t, name, expected))
                .or_else(|| {
                    else_expr
                        .as_deref()
                        .filter(|e| expr_mentions_ident(e, name))
                        .and_then(|e| self.unwrap_var_use(e, name, expected))
                }),
            ExprKind::IfLet(__il) => {
                let IfLetExpr {
                    pat: il_pat,
                    scrutinee: il_scrut,
                    then_blk,
                    else_expr,
                    ..
                } = __il.as_ref();
                if expr_mentions_ident(il_scrut, name)
                    && let PatKind::TupleStruct(__ts) = &il_pat.kind
                    && let TupleStructPat { path, elems, .. } = __ts.as_ref()
                    && elems.len() == 1
                    && path.last().map(String::as_str) == Some("Some")
                    && let PatKind::Ident {
                        name: bname,
                        subpat: None,
                        ..
                    } = &elems[0].kind
                    && let Some(ogid) = self.sema.core_option_gid()
                {
                    let inner_from_tail = then_blk
                        .tail
                        .as_deref()
                        .and_then(|t| self.unwrap_var_use(t, bname, expected))
                        .or_else(|| {
                            // `let lane = *next; *next += 1; lane`
                            let tname = match then_blk.tail.as_deref().map(|t| &t.kind) {
                                Some(ExprKind::Path { segs, args: __pa })
                                    if segs.len() == 1
                                        && __pa.parent_ty_args().is_empty()
                                        && __pa.ty_args().is_empty() =>
                                {
                                    segs[0].as_str()
                                }
                                _ => return None,
                            };
                            then_blk.stmts.iter().rev().find_map(|st| {
                                if let StmtKind::Let(__ls) = &st.kind
                                    && let LetStmt {
                                        pat: lp,
                                        init: Some(lie),
                                        ..
                                    } = __ls.as_ref()
                                    && pat_binds_name(lp, tname)
                                {
                                    self.unwrap_var_use(lie, bname, expected)
                                } else {
                                    None
                                }
                            })
                        });
                    if let Some(it) = inner_from_tail
                        && !self.sema.types.is_unsized(it)
                        && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                            ogid,
                            vec![MonoArg::Type(it)],
                            il_scrut.span,
                        )
                        && let Some(t) = self.unwrap_var_use(il_scrut, name, ot)
                    {
                        return Some(t);
                    }
                }
                then_blk
                    .tail
                    .as_deref()
                    .filter(|t| !pat_binds_name(il_pat, name) && expr_mentions_ident(t, name))
                    .and_then(|t| self.unwrap_var_use(t, name, expected))
                    .or_else(|| {
                        else_expr
                            .as_deref()
                            .filter(|e| expr_mentions_ident(e, name))
                            .and_then(|e| self.unwrap_var_use(e, name, expected))
                    })
            }
            ExprKind::Call { callee, args }
                if args.len() == 1
                    && let ExprKind::Path { segs, .. } = &callee.kind
                    && segs.len() >= 2
                    && segs.last().map(String::as_str) == Some("from")
                    && let Some((egid, emargs)) =
                        self.sema.mono_type_origin.get(&expected).cloned()
                    && matches!(
                        self.sema.generic_types[self.unwrap_generic_type_alias(egid).0 as usize]
                            .name
                            .as_str(),
                        "HashMap" | "BTreeMap" | "IndexMap" | "UnordMap"
                    )
                    && let (Some(&MonoArg::Type(kt)), Some(&MonoArg::Type(vt))) =
                        (emargs.first(), emargs.get(1)) =>
            {
                let pair = self.sema.types.intern_tuple(vec![kt, vt]);
                let sl = self.sema.types.intern_slice(pair);
                self.unwrap_var_use(&args[0], name, sl)
            }
            ExprKind::Call { callee, args }
                if !args.is_empty()
                    && let ExprKind::Path {
                        segs,
                        args: path_args,
                    } = &callee.kind
                    && path_args.is_empty()
                    && let Some(arg_idx) =
                        args.iter().position(|a| expr_mentions_ident(a, name))
                    && let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id) =>
            {
                let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
                if tpl.decl.params.len() == args.len()
                    && let Some(ref ret_te) = tpl.decl.ret
                    && let Some(FnParam::Typed { ty: pte, .. }) = tpl.decl.params.get(arg_idx)
                {
                    let (rmod, exp_ret) =
                        self.expand_type_alias_for_unify(tpl.mod_id, ret_te.clone());
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    self.sema.unify_type_expr(
                        &exp_ret,
                        expected,
                        &tpl.decl.generics,
                        &mut inf_t,
                        &mut inf_c,
                        rmod,
                        None,
                    );
                    if inf_t.is_empty()
                        && inf_c.is_empty()
                        && let Some(vgid) = self.sema.core_vec_gid()
                    {
                        let upgraded_exp = if let TypeKind::Slice(el) =
                            *self.sema.types.get(expected)
                            && !self.sema.types.is_unsized(el)
                        {
                            self.sema
                                .instantiate_generic_type_mono(
                                    vgid,
                                    vec![MonoArg::Type(el)],
                                    expr.span,
                                )
                                .ok()
                        } else if let Some((rgid, rmargs)) =
                            self.sema.mono_type_origin.get(&expected).cloned()
                            && Some(self.unwrap_generic_type_alias(rgid))
                                == self.sema.core_result_gid()
                            && rmargs.len() == 2
                            && let (MonoArg::Type(ok_t), MonoArg::Type(err_t)) =
                                (&rmargs[0], &rmargs[1])
                            && let TypeKind::Slice(el) = *self.sema.types.get(*ok_t)
                            && !self.sema.types.is_unsized(el)
                            && let Ok(vty) = self.sema.instantiate_generic_type_mono(
                                vgid,
                                vec![MonoArg::Type(el)],
                                expr.span,
                            )
                        {
                            self.sema
                                .instantiate_generic_type_mono(
                                    rgid,
                                    vec![MonoArg::Type(vty), MonoArg::Type(*err_t)],
                                    expr.span,
                                )
                                .ok()
                        } else {
                            None
                        };
                        if let Some(uexp) = upgraded_exp {
                            self.sema.unify_type_expr(
                                &exp_ret,
                                uexp,
                                &tpl.decl.generics,
                                &mut inf_t,
                                &mut inf_c,
                                rmod,
                                None,
                            );
                        }
                    }
                    if let Some(pt) =
                        self.try_resolve_under(pte, tpl.mod_id, None, None, &inf_t, &inf_c)
                    {
                        return self.unwrap_var_use(&args[arg_idx], name, pt);
                    }
                }
                None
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
            ExprKind::Call { callee, args }
                if !args.is_empty()
                    && let ExprKind::Path { segs, .. } = &callee.kind
                    && let Some(sname) = segs.last()
                    && sname.as_bytes().first().is_some_and(u8::is_ascii_uppercase)
                    && let TypeKind::Struct(st) = self.sema.types.get(expected).clone()
                    && st.is_tuple
                    && st.fields.len() == args.len()
                    && (segs.as_slice() == ["Self"]
                        || st.name.rsplit("::").next() == Some(sname.as_str())
                        || self.sema.resolve_type_path(segs, self.mod_id, self.self_ty)
                            == Some(expected))
                    && let Some(arg_idx) =
                        args.iter().position(|a| expr_mentions_ident(a, name)) =>
            {
                let fty = st.fields[arg_idx].ty;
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
            ExprKind::StructLit(__sl)
                if let StructLitExpr { fields, .. } = __sl.as_ref()
                    && let TypeKind::Struct(st) = self.sema.types.get(expected).clone() =>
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
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr {
                    receiver,
                    method,
                    ty_args: m_ty_args,
                    args,
                } = __mc.as_ref()
                    && args.is_empty()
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
                            if let GenericParam::Type(__tp) = gp
                                && let TypeGenericParam { name: gname, .. } = __tp.as_ref()
                            {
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
            _ => self.unwrap_var_use_tail(expr, name, expected),
        }
    }
}
