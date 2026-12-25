//! Expression-level forward variable-hint scanning.

use super::*;

impl<'a> BodyChecker<'a> {
    fn scan_if_sibling_branch_hint(
        &mut self,
        name: &str,
        then_blk: &Block,
        else_expr: &Expr,
    ) -> Option<TypeId> {
        let match_branch_var = |e: &Expr| -> Option<usize> {
            let mut cur = e;
            let mut refs = 0usize;
            loop {
                match &cur.kind {
                    ExprKind::Block { block, .. } if block.tail.is_some() => {
                        cur = block.tail.as_deref().unwrap();
                    }
                    ExprKind::Unary {
                        op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                        expr: inner,
                    } => {
                        refs += 1;
                        cur = inner;
                    }
                    _ => break,
                }
            }
            if is_var_path(cur, name) {
                Some(refs)
            } else {
                None
            }
        };
        let peel = |this: &Self, mut ot: TypeId, refs: usize| -> Option<TypeId> {
            for _ in 0..refs {
                ot = this.sema.types.deref_inner(ot)?;
            }
            (!this.sema.types.is_unsized(ot)).then_some(ot)
        };
        let is_untyped_branch = |mut e: &Expr| -> bool {
            while let ExprKind::Block { block, .. } = &e.kind {
                if block.stmts.is_empty()
                    && let Some(t) = block.tail.as_deref()
                {
                    e = t;
                } else {
                    break;
                }
            }
            is_untyped_int_expr(e) || is_untyped_num_lit(e)
        };
        if let Some(tail) = then_blk.tail.as_deref()
            && let Some(refs) = match_branch_var(tail)
            && !is_untyped_branch(else_expr)
            && let Some(ot) = self.quick_infer_expr_ty(else_expr)
            && let Some(res) = peel(self, ot, refs)
        {
            return Some(res);
        }
        if let Some(refs) = match_branch_var(else_expr)
            && let Some(tail) = then_blk.tail.as_deref()
            && !is_untyped_branch(tail)
            && let Some(ot) = self.quick_infer_expr_ty(tail)
            && let Some(res) = peel(self, ot, refs)
        {
            return Some(res);
        }
        fn unwrap_tuple(mut e: &Expr) -> Option<&[Expr]> {
            loop {
                match &e.kind {
                    ExprKind::Block { block, .. } if block.tail.is_some() => {
                        e = block.tail.as_deref().unwrap();
                    }
                    ExprKind::Tuple(es) => return Some(es.as_slice()),
                    _ => return None,
                }
            }
        }
        if let Some(es) = unwrap_tuple(else_expr)
            && let Some((idx, refs)) = es
                .iter()
                .enumerate()
                .find_map(|(i, e)| match_branch_var(e).map(|r| (i, r)))
            && let Some(tail) = then_blk.tail.as_deref()
            && let Some(ot) = self.quick_infer_expr_ty(tail)
            && let TypeKind::Tuple(tt) = self.sema.types.get(ot).clone()
            && let Some(&slot_ty) = tt.elems.get(idx)
            && let Some(res) = peel(self, slot_ty, refs)
        {
            return Some(res);
        }
        if let Some(tail) = then_blk.tail.as_deref()
            && let Some(es) = unwrap_tuple(tail)
            && let Some((idx, refs)) = es
                .iter()
                .enumerate()
                .find_map(|(i, e)| match_branch_var(e).map(|r| (i, r)))
            && let Some(ot) = self.quick_infer_expr_ty(else_expr)
            && let TypeKind::Tuple(tt) = self.sema.types.get(ot).clone()
            && let Some(&slot_ty) = tt.elems.get(idx)
            && let Some(res) = peel(self, slot_ty, refs)
        {
            return Some(res);
        }
        None
    }

    pub(in crate::rust::sema) fn scan_expr_for_var_hint(
        &mut self,
        name: &str,
        expr: &Expr,
    ) -> Option<TypeId> {
        match &expr.kind {
            ExprKind::Assign { lhs, rhs } => {
                if is_var_path(lhs, name)
                    && !is_untyped_int_expr(rhs)
                    && !is_some_untyped_num(rhs)
                    && !expr_needs_inference_hint(rhs)
                    && let Some(t) = self.quick_infer_expr_ty(rhs)
                {
                    return Some(t);
                }
                if is_var_path(lhs, name)
                    && self.hint_target_gid == self.sema.core_option_gid()
                    && let Some(opt_gid) = self.sema.core_option_gid()
                    && let ExprKind::MethodCall(__mc) = &rhs.kind
                    && let MethodCallExpr {
                        receiver,
                        method,
                        ty_args,
                        args,
                        ..
                    } = __mc.as_ref()
                    && method == "into"
                    && ty_args.is_empty()
                    && args.is_empty()
                    && let Some(rt) = self.quick_infer_expr_ty(receiver)
                    && !self.sema.types.is_unsized(rt)
                    && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                        opt_gid,
                        vec![MonoArg::Type(rt)],
                        rhs.span,
                    )
                {
                    return Some(ot);
                }
                if let ExprKind::Unary {
                    op: UnaryOp::Deref,
                    expr: inner,
                } = &lhs.kind
                    && is_var_path(inner, name)
                    && !is_untyped_int_expr(rhs)
                    && !is_some_untyped_num(rhs)
                    && (!expr_needs_inference_hint(rhs)
                        || matches!(
                            &rhs.kind,
                            ExprKind::Call { callee, .. }
                                if matches!(
                                    &callee.kind,
                                    ExprKind::Path { segs, args: __pa }
                                        if segs.len() == 2
                                            && __pa.parent_ty_args().is_empty()
                                            && __pa.ty_args().is_empty()
                                            && crate::rust::sema::resolve::primitive_type(&segs[0])
                                                .is_some()
                                            && matches!(
                                                segs[1].as_str(),
                                                "from_be_bytes" | "from_le_bytes" | "from_ne_bytes"
                                            )
                                )
                        ))
                    && let Some(t) = self.quick_infer_expr_ty(rhs)
                {
                    return Some(self.sema.types.intern_ref(true, t));
                }
                if let ExprKind::Field {
                    base,
                    field: FieldName::Named(fname),
                } = &lhs.kind
                    && is_var_path(base, name)
                    && let Some(tgid) = self.hint_target_gid
                    && !is_untyped_int_expr(rhs)
                    && !is_some_untyped_num(rhs)
                    && !expr_needs_inference_hint(rhs)
                    && let Some(rt) = self.quick_infer_expr_ty(rhs)
                {
                    let tpl = self.sema.generic_types[tgid.0 as usize].clone();
                    if let GenericTypeKind::Struct(sd) = &tpl.kind
                        && let StructKind::Named(fds) = &sd.kind
                        && let Some(fd) = fds.iter().find(|f| f.name == *fname)
                    {
                        let mut inf_t = BTreeMap::new();
                        let mut inf_c = BTreeMap::new();
                        self.sema.unify_type_expr(
                            &fd.ty,
                            rt,
                            &tpl.generics,
                            &mut inf_t,
                            &mut inf_c,
                            tpl.mod_id,
                            None,
                        );
                        let mut margs = Vec::with_capacity(tpl.generics.len());
                        let mut ok = !tpl.generics.is_empty();
                        for gp in &tpl.generics {
                            match gp {
                                GenericParam::Type(__tp) => {
                                    let TypeGenericParam { name: gn, .. } = __tp.as_ref();
                                    if let Some(&ty) = inf_t.get(gn) {
                                        margs.push(MonoArg::Type(ty));
                                    } else {
                                        ok = false;
                                        break;
                                    }
                                }
                                GenericParam::Const(__cp) => {
                                    let ConstGenericParam { name: gn, .. } = __cp.as_ref();
                                    if let Some(&(v, _)) = inf_c.get(gn) {
                                        margs.push(MonoArg::Const(v));
                                    } else {
                                        ok = false;
                                        break;
                                    }
                                }
                            }
                        }
                        if ok
                            && let Ok(inst) = self
                                .sema
                                .instantiate_generic_type_mono(tgid, margs, expr.span)
                        {
                            return Some(inst);
                        }
                    }
                }
                if expr_mentions_ident(rhs, name)
                    && let Some(lhs_ty) = self.quick_infer_expr_ty(lhs)
                    && let Some(u) = self.unwrap_var_use(rhs, name, lhs_ty)
                {
                    return Some(u);
                }
                if is_var_path(lhs, name)
                    && let Some(cgid) = self.hint_target_gid
                    && let ExprKind::MethodCall(__mc) = &rhs.kind
                    && let MethodCallExpr {
                        receiver: crecv,
                        method: cm,
                        ty_args: cta,
                        args: cargs,
                        ..
                    } = __mc.as_ref()
                    && cm == "collect"
                    && cta.is_empty()
                    && cargs.is_empty()
                    && let Some(elem_ty) = self.infer_for_iter_elem_ty(crecv, false)
                    && let Ok(cty) = self.sema.instantiate_generic_type_mono(
                        cgid,
                        vec![MonoArg::Type(elem_ty)],
                        rhs.span,
                    )
                {
                    return Some(cty);
                }
                if is_var_path(lhs, name)
                    && self.try_err_hint.is_none()
                    && self
                        .hint_target_gid
                        .is_none_or(|g| Some(g) == self.sema.core_result_gid())
                    && let ExprKind::Call { callee, args } = &rhs.kind
                    && args.len() == 1
                    && let ExprKind::Path { segs, args: __pa } = &callee.kind
                    && __pa.parent_ty_args().is_empty()
                    && __pa.ty_args().is_empty()
                    && segs.last().map(String::as_str) == Some("Err")
                    && let Some(err_ty) = self.quick_infer_expr_ty(&args[0])
                    && let Some(rgid) = self.sema.core_result_gid()
                    && let ok_ty = self
                        .try_ok_hint
                        .or(self.provisional_result_ok)
                        .unwrap_or(TY_UNIT)
                    && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                        rgid,
                        vec![MonoArg::Type(ok_ty), MonoArg::Type(err_ty)],
                        rhs.span,
                    )
                {
                    return Some(rt);
                }
                if is_var_path(lhs, name)
                    && self
                        .hint_target_gid
                        .is_none_or(|g| Some(g) == self.sema.core_result_gid())
                    && let Some(err_ty) = self.try_err_hint.or(self.provisional_result_err)
                    && let ExprKind::Call { callee, args } = &rhs.kind
                    && args.len() == 1
                    && let ExprKind::Path { segs, args: __pa } = &callee.kind
                    && __pa.parent_ty_args().is_empty()
                    && __pa.ty_args().is_empty()
                    && segs.last().map(String::as_str) == Some("Ok")
                    && !is_untyped_int_expr(&args[0])
                    && !is_some_untyped_num(&args[0])
                    && let Some(ok_ty) = self.quick_infer_expr_ty(&args[0])
                    && !self.sema.types.is_unsized(ok_ty)
                    && let Some(rgid) = self.sema.core_result_gid()
                    && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                        rgid,
                        vec![MonoArg::Type(ok_ty), MonoArg::Type(err_ty)],
                        rhs.span,
                    )
                {
                    return Some(rt);
                }
                if let ExprKind::Index { base, .. } = &lhs.kind
                    && is_var_path(base, name)
                    && !is_untyped_int_expr(rhs)
                {
                    let et_opt = self.quick_infer_expr_ty(rhs).or_else(|| {
                        if let ExprKind::Call { callee, args } = &rhs.kind
                            && args.len() == 1
                            && let ExprKind::Path { segs, args: __pa } = &callee.kind
                            && __pa.parent_ty_args().is_empty()
                            && __pa.ty_args().is_empty()
                            && segs.last().map(String::as_str) == Some("Some")
                            && let Some(inner_t) = self.quick_infer_expr_ty(&args[0])
                            && let Some(ogid) = self.sema.core_option_gid()
                        {
                            self.sema
                                .instantiate_generic_type_mono(
                                    ogid,
                                    vec![MonoArg::Type(inner_t)],
                                    rhs.span,
                                )
                                .ok()
                        } else {
                            None
                        }
                    });
                    if let Some(et) = et_opt {
                        if let Some(hgid) = self.hint_target_gid {
                            let eff_gid = self.unwrap_generic_type_alias(hgid);
                            let gs = &self.sema.generic_types[eff_gid.0 as usize].generics;
                            if gs.len() == 1
                                && matches!(gs[0], GenericParam::Type(_))
                                && let Ok(vt) = self.sema.instantiate_generic_type_mono(
                                    eff_gid,
                                    vec![MonoArg::Type(et)],
                                    expr.span,
                                )
                            {
                                return Some(vt);
                            }
                        }
                        return Some(self.sema.types.intern_slice(et));
                    }
                }
                if let Some(t) = self.scan_destr_assign_hint(lhs, rhs, name, false) {
                    return Some(t);
                }
                if expr_mentions_ident(rhs, name)
                    && let Some(lt) = self.quick_infer_expr_ty(lhs)
                    && let Some(t) = self.unwrap_var_use(rhs, name, lt)
                {
                    return Some(t);
                }
                self.scan_expr_for_var_hint(name, lhs)
                    .or_else(|| self.scan_expr_for_var_hint(name, rhs))
            }
            ExprKind::CompoundAssign { op, lhs, rhs } => {
                if !matches!(op, BinOpKind::Shl | BinOpKind::Shr) {
                    let lhs_is_deref_var = matches!(
                        &lhs.kind,
                        ExprKind::Unary {
                            op: UnaryOp::Deref,
                            expr,
                        } if is_var_path(expr, name)
                    );
                    let lhs_is_var = is_var_path(lhs, name) || lhs_is_deref_var;
                    if lhs_is_var
                        && !is_untyped_int_expr(rhs)
                        && let Some(t) = self.quick_infer_expr_ty(rhs)
                        && (self.sema.types.is_numeric(t)
                            || self.sema.mono_type_origin.get(&t).is_some_and(|&(g, _)| {
                                matches!(
                                    self.sema.generic_types[g.0 as usize].name.as_str(),
                                    "Wrapping" | "Saturating"
                                )
                            }))
                    {
                        if lhs_is_deref_var && self.hint_target_gid.is_none() {
                            return Some(self.sema.types.intern_ref(true, t));
                        }
                        return Some(t);
                    }
                    if expr_mentions_ident(rhs, name)
                        && let Some(lt) = self.quick_infer_expr_ty(lhs)
                        && self.sema.types.is_numeric(lt)
                        && let Some(t) = self.unwrap_var_use(rhs, name, lt)
                    {
                        return Some(t);
                    }
                }
                self.scan_expr_for_var_hint(name, lhs)
                    .or_else(|| self.scan_expr_for_var_hint(name, rhs))
            }
            ExprKind::Binary { op, lhs, rhs } => {
                if matches!(op, BinOpKind::LogAnd | BinOpKind::LogOr) {
                    if let Some(t) = self.unwrap_var_use(lhs, name, TY_BOOL) {
                        return Some(t);
                    }
                    if let Some(t) = self.scan_expr_for_var_hint(name, lhs) {
                        return Some(t);
                    }
                    if matches!(op, BinOpKind::LogAnd) && cond_let_binds_name(lhs, name) {
                        return None;
                    }
                    let mark = self.hint_env.len();
                    if matches!(op, BinOpKind::LogAnd) {
                        self.push_cond_let_bindings(lhs, name);
                    }
                    let res = self
                        .unwrap_var_use(rhs, name, TY_BOOL)
                        .or_else(|| self.scan_expr_for_var_hint(name, rhs));
                    self.hint_env.truncate(mark);
                    return res;
                }
                let lhs_has = expr_mentions_ident(lhs, name);
                let rhs_has = expr_mentions_ident(rhs, name);
                if !lhs_has && !rhs_has {
                    return None;
                }
                if !matches!(
                    op,
                    BinOpKind::Shl | BinOpKind::Shr | BinOpKind::LogAnd | BinOpKind::LogOr
                ) {
                    let is_arith_or_bit = matches!(
                        op,
                        BinOpKind::Add
                            | BinOpKind::Sub
                            | BinOpKind::Mul
                            | BinOpKind::Div
                            | BinOpKind::Rem
                            | BinOpKind::BitAnd
                            | BinOpKind::BitOr
                            | BinOpKind::BitXor
                    );
                    let is_eq_ne = matches!(op, BinOpKind::Eq | BinOpKind::Ne);
                    let has_hetero_peq = |this: &mut Self, ty: TypeId| -> bool {
                        if !is_eq_ne {
                            return false;
                        }
                        let mut base = ty;
                        while let Some(inner) = this.sema.types.deref_inner(base) {
                            base = inner;
                        }
                        if matches!(
                            this.sema.types.get(base),
                            TypeKind::Str | TypeKind::Slice(_)
                        ) {
                            return true;
                        }
                        if !matches!(
                            this.sema.types.get(base),
                            TypeKind::Struct(_) | TypeKind::Enum(_)
                        ) {
                            return false;
                        }
                        let Some(peq_tid) = this.sema.core_trait_id("cmp", "PartialEq") else {
                            return false;
                        };
                        this.sema.sync_trait_impl_index();
                        let cands = this.sema.collect_trait_impl_candidates(peq_tid, base);
                        cands.into_iter().any(|idx| {
                            let imp = &this.sema.trait_impls[idx];
                            imp.block
                                .trait_path
                                .as_ref()
                                .is_some_and(|(_, ta)| !ta.is_empty())
                        })
                    };
                    if lhs_has
                        && !is_untyped_int_expr(rhs)
                        && !is_some_untyped_num(rhs)
                        && let Some(mut rt) = self.quick_infer_expr_ty(rhs)
                        && !has_hetero_peq(self, rt)
                    {
                        if is_arith_or_bit {
                            if let Some(inner) = self.sema.types.deref_inner(rt)
                                && self.sema.types.is_numeric(inner)
                            {
                                rt = inner;
                            }
                            if !self.sema.types.is_numeric(rt) {
                                rt = TY_UNIT;
                            }
                        }
                        if (!is_arith_or_bit || rt != TY_UNIT)
                            && let Some(t) = self.unwrap_var_use(lhs, name, rt)
                        {
                            return Some(t);
                        }
                    }
                    if rhs_has
                        && !is_untyped_int_expr(lhs)
                        && !is_some_untyped_num(lhs)
                        && let Some(mut lt) = self.quick_infer_expr_ty(lhs)
                        && !has_hetero_peq(self, lt)
                    {
                        if is_arith_or_bit {
                            if let Some(inner) = self.sema.types.deref_inner(lt)
                                && self.sema.types.is_numeric(inner)
                            {
                                lt = inner;
                            }
                            if !self.sema.types.is_numeric(lt) {
                                let op_trait = match op {
                                    BinOpKind::Add => Some("Add"),
                                    BinOpKind::Sub => Some("Sub"),
                                    BinOpKind::Mul => Some("Mul"),
                                    BinOpKind::Div => Some("Div"),
                                    BinOpKind::Rem => Some("Rem"),
                                    BinOpKind::BitAnd => Some("BitAnd"),
                                    BinOpKind::BitOr => Some("BitOr"),
                                    BinOpKind::BitXor => Some("BitXor"),
                                    _ => None,
                                };
                                let mut unique_num: Option<TypeId> = None;
                                let mut ambiguous_num = false;
                                let mut unique_any: Option<TypeId> = None;
                                let mut ambiguous_any = false;
                                if let Some(tname) = op_trait
                                    && let Some(tid) = self.sema.core_trait_id("ops", tname)
                                {
                                    let base = self.sema.types.deref_inner(lt).unwrap_or(lt);
                                    self.sema.sync_trait_impl_index();
                                    let cands = self.sema.collect_trait_impl_candidates(tid, base);
                                    for idx in cands {
                                        let imp_mod = self.sema.trait_impls[idx].mod_id;
                                        let imp_tid = self.sema.trait_impls[idx].trait_id;
                                        let imp_resolved =
                                            self.sema.trait_impls[idx].resolved_target;
                                        let block =
                                            alloc::rc::Rc::clone(&self.sema.trait_impls[idx].block);
                                        let subst_opt = if block.generics.is_empty() {
                                            if imp_resolved.is_none_or(|rt| rt == base) {
                                                Some(SubstEnv::default())
                                            } else {
                                                None
                                            }
                                        } else {
                                            let trait_args = block
                                                .trait_path
                                                .as_ref()
                                                .map_or(&[][..], |(_, a)| a.as_slice());
                                            self.sema
                                                .match_impl_target_with_trait_args_where(
                                                    &block.generics,
                                                    &block.target,
                                                    base,
                                                    imp_tid,
                                                    trait_args,
                                                    &[],
                                                    &block.where_assoc_bounds,
                                                    &block.where_trait_bounds,
                                                    imp_mod,
                                                    false,
                                                )
                                                .filter(|s| {
                                                    self.sema.satisfies_subst_bounds(
                                                        s,
                                                        &block.generics,
                                                        imp_mod,
                                                        1,
                                                    ) && self.sema.satisfies_where_trait_bounds(
                                                        s,
                                                        &block.generics,
                                                        &block.where_trait_bounds,
                                                        imp_mod,
                                                        Some(base),
                                                        1,
                                                    )
                                                })
                                        };
                                        let Some(subst) = subst_opt else {
                                            continue;
                                        };
                                        let rty_opt = match block
                                            .trait_path
                                            .as_ref()
                                            .and_then(|(_, ta)| ta.first())
                                        {
                                            Some(GenericArg::Type(rhs_te)) => {
                                                let pushed = !subst.types.is_empty()
                                                    || !subst.consts.is_empty();
                                                if pushed {
                                                    self.sema.push_subst(subst);
                                                }
                                                let res = self
                                                    .sema
                                                    .resolve_type(rhs_te, imp_mod, Some(base))
                                                    .ok();
                                                if pushed {
                                                    self.sema.pop_subst();
                                                }
                                                res
                                            }
                                            None => Some(base),
                                            _ => None,
                                        };
                                        if let Some(rty) = rty_opt
                                            && rty != TY_UNIT
                                        {
                                            let gid_match = !is_var_path(rhs, name)
                                                || self.hint_target_gid.is_none_or(|tg| {
                                                    self.sema.mono_type_origin.get(&rty).map(
                                                        |(g, _)| self.unwrap_generic_type_alias(*g),
                                                    ) == Some(tg)
                                                });
                                            if gid_match {
                                                if unique_any.is_some_and(|prev| prev != rty) {
                                                    ambiguous_any = true;
                                                } else {
                                                    unique_any = Some(rty);
                                                }
                                            }
                                            if self.sema.types.is_numeric(rty) {
                                                if unique_num.is_some_and(|prev| prev != rty) {
                                                    ambiguous_num = true;
                                                } else {
                                                    unique_num = Some(rty);
                                                }
                                            }
                                        }
                                    }
                                }
                                lt = if !ambiguous_any {
                                    unique_any.unwrap_or(TY_UNIT)
                                } else if !ambiguous_num {
                                    unique_num.unwrap_or(TY_UNIT)
                                } else {
                                    TY_UNIT
                                };
                            }
                        }
                        if (!is_arith_or_bit || lt != TY_UNIT)
                            && let Some(t) = self.unwrap_var_use(rhs, name, lt)
                        {
                            return Some(t);
                        }
                    }
                }
                if lhs_has && let Some(t) = self.scan_expr_for_var_hint(name, lhs) {
                    return Some(t);
                }
                if rhs_has {
                    self.scan_expr_for_var_hint(name, rhs)
                } else {
                    None
                }
            }
            ExprKind::AssertEq(__aq) => {
                let AssertEqExpr { lhs, rhs, .. } = __aq.as_ref();
                let lhs_has = expr_mentions_ident(lhs, name);
                let rhs_has = expr_mentions_ident(rhs, name);
                if !lhs_has && !rhs_has {
                    return None;
                }
                let is_untyped_vec = |e: &Expr| -> bool {
                    matches!(
                        &e.kind,
                        ExprKind::Block { block, .. }
                            if block.tail.as_deref().is_some_and(|t| {
                                is_var_path(t, "$v")
                                    || is_var_path(t, "$vec_lit")
                                    || is_var_path(t, "$vec_buf")
                            })
                    ) && super::super::ast_util::expr_has_untyped_num_lit(e)
                };
                let has_hetero_peq = |this: &mut Self, ty: TypeId| -> bool {
                    let mut base = ty;
                    while let Some(inner) = this.sema.types.deref_inner(base) {
                        base = inner;
                    }
                    if matches!(
                        this.sema.types.get(base),
                        TypeKind::Str | TypeKind::Slice(_)
                    ) {
                        return true;
                    }
                    if !matches!(
                        this.sema.types.get(base),
                        TypeKind::Struct(_) | TypeKind::Enum(_)
                    ) {
                        return false;
                    }
                    let Some(peq_tid) = this.sema.core_trait_id("cmp", "PartialEq") else {
                        return false;
                    };
                    this.sema.sync_trait_impl_index();
                    let cands = this.sema.collect_trait_impl_candidates(peq_tid, base);
                    cands.into_iter().any(|idx| {
                        let imp = &this.sema.trait_impls[idx];
                        imp.block
                            .trait_path
                            .as_ref()
                            .is_some_and(|(_, ta)| !ta.is_empty())
                    })
                };
                let is_range_slice = |e: &Expr| -> bool {
                    matches!(
                        &e.kind,
                        ExprKind::Unary {
                            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                            expr: inner,
                        } if matches!(
                            &inner.kind,
                            ExprKind::Index { index, .. } if matches!(index.kind, ExprKind::Range { .. })
                        )
                    )
                };
                if lhs_has
                    && !is_untyped_int_expr(rhs)
                    && !is_untyped_vec(rhs)
                    && let Some(rt) = self.quick_infer_expr_ty(rhs)
                    && (!has_hetero_peq(self, rt) || is_range_slice(lhs))
                {
                    if let Some(t) = self.unwrap_var_use(lhs, name, rt) {
                        return Some(t);
                    }
                    if let Some(elem) = self.sema.vec_elem_ty(rt) {
                        let sl = self.sema.types.intern_slice(elem);
                        let sl_ref = self.sema.types.intern_ref(false, sl);
                        if let Some(t) = self.unwrap_var_use(lhs, name, sl_ref) {
                            return Some(t);
                        }
                    }
                }
                if rhs_has
                    && !is_untyped_int_expr(lhs)
                    && !is_untyped_vec(lhs)
                    && let Some(lt) = self.quick_infer_expr_ty(lhs)
                    && (!has_hetero_peq(self, lt) || is_range_slice(rhs))
                {
                    if let Some(t) = self.unwrap_var_use(rhs, name, lt) {
                        return Some(t);
                    }
                    if let Some(elem) = self.sema.vec_elem_ty(lt) {
                        let sl = self.sema.types.intern_slice(elem);
                        let sl_ref = self.sema.types.intern_ref(false, sl);
                        if let Some(t) = self.unwrap_var_use(rhs, name, sl_ref) {
                            return Some(t);
                        }
                    }
                }
                if lhs_has && let Some(t) = self.scan_expr_for_var_hint(name, lhs) {
                    return Some(t);
                }
                if rhs_has {
                    self.scan_expr_for_var_hint(name, rhs)
                } else {
                    None
                }
            }
            ExprKind::Cast { expr: inner, ty } => {
                if let ExprKind::Unary {
                    op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                    expr: sub,
                } = &inner.kind
                    && !type_expr_has_infer(ty)
                    && let Ok(ct) = self.sema.resolve_type(ty, self.mod_id, self.self_ty)
                    && let TypeKind::Ptr { inner: pointee, .. } = *self.sema.types.get(ct)
                    && !self.sema.types.is_unsized(pointee)
                    && !matches!(self.sema.types.get(pointee), TypeKind::Unit)
                    && !matches!(
                        self.sema.types.get(pointee),
                        TypeKind::Enum(e) if e.name == "c_void"
                    )
                    && let Some(t) = self.unwrap_var_use(sub, name, pointee)
                {
                    return Some(t);
                }
                if let ExprKind::MethodCall(__mc) = &inner.kind
                    && let MethodCallExpr {
                        receiver,
                        method,
                        ty_args,
                        args,
                        ..
                    } = __mc.as_ref()
                    && matches!(method.as_str(), "as_mut_ptr" | "as_ptr")
                    && ty_args.is_empty()
                    && args.is_empty()
                    && is_var_path(receiver, name)
                    && !type_expr_has_infer(ty)
                    && let Ok(ct) = self.sema.resolve_type(ty, self.mod_id, self.self_ty)
                    && let TypeKind::Ptr { inner: pointee, .. } = *self.sema.types.get(ct)
                    && !self.sema.types.is_unsized(pointee)
                    && !matches!(self.sema.types.get(pointee), TypeKind::Unit)
                    && !matches!(
                        self.sema.types.get(pointee),
                        TypeKind::Enum(e) if e.name == "c_void"
                    )
                {
                    if self.hint_target_gid == self.sema.core_vec_gid()
                        && let Some(vgid) = self.sema.core_vec_gid()
                        && let Ok(vt) = self.sema.instantiate_generic_type_mono(
                            vgid,
                            vec![MonoArg::Type(pointee)],
                            inner.span,
                        )
                    {
                        return Some(vt);
                    }
                    if self.hint_target_gid.is_none() {
                        return Some(self.sema.types.intern_slice(pointee));
                    }
                }
                self.scan_expr_for_var_hint(name, inner)
            }
            ExprKind::Unary { expr: inner, .. }
            | ExprKind::Field { base: inner, .. }
            | ExprKind::Try(inner) => self.scan_expr_for_var_hint(name, inner),
            ExprKind::Return { value: Some(v) } => {
                if !self.is_inferring_ret
                    && let Some(t) = self.unwrap_var_use(v, name, self.ret_ty)
                {
                    return Some(t);
                }
                self.scan_expr_for_var_hint(name, v)
            }
            ExprKind::StructLit(__sl) => {
                let StructLitExpr {
                    path, fields, base, ..
                } = __sl.as_ref();
                let resolved_fields = self
                    .sema
                    .resolve_type_path(path, self.mod_id, self.self_ty)
                    .and_then(|st_ty| match self.sema.types.get(st_ty).clone() {
                        TypeKind::Struct(st) => Some(st.fields.clone()),
                        TypeKind::Union(ut) => Some(ut.fields.clone()),
                        _ => None,
                    });
                if let Some(sfields) = resolved_fields {
                    for (fname, fval) in fields {
                        if let Some(fi) = sfields.iter().find(|sf| sf.name == *fname)
                            && let Some(t) = self.unwrap_var_use(fval, name, fi.ty)
                        {
                            return Some(t);
                        }
                    }
                } else if let Some((et_ty, vidx)) =
                    self.sema
                        .resolve_enum_variant_path(path, self.mod_id, self.self_ty)
                    && let TypeKind::Enum(et) = self.sema.types.get(et_ty).clone()
                    && let Some(v) = et.variants.get(vidx)
                {
                    for (fname, fval) in fields {
                        if let Some(fi) = v.fields.iter().find(|sf| sf.name == *fname)
                            && let Some(t) = self.unwrap_var_use(fval, name, fi.ty)
                        {
                            return Some(t);
                        }
                    }
                } else if let Some((gid, sfields)) = self
                    .sema
                    .resolve_generic_type_path(path, self.mod_id)
                    .map(|g| {
                        let g = self.unwrap_generic_type_alias(g);
                        let sf = match &self.sema.generic_types[g.0 as usize].kind {
                            GenericTypeKind::Struct(sd) => match &sd.kind {
                                StructKind::Named(fs) => Some(fs.clone()),
                                _ => None,
                            },
                            GenericTypeKind::Union(ud) => Some(ud.fields.clone()),
                            _ => None,
                        };
                        (g, sf)
                    })
                    .or_else(|| {
                        if path.len() < 2 {
                            return None;
                        }
                        let vname = path.last()?.as_str();
                        let g = self
                            .sema
                            .resolve_generic_type_path(&path[..path.len() - 1], self.mod_id)?;
                        let g = self.unwrap_generic_type_alias(g);
                        let sf = match &self.sema.generic_types[g.0 as usize].kind {
                            GenericTypeKind::Enum(ed) => ed.variants.iter().find_map(|v| {
                                if v.name == vname
                                    && let StructKind::Named(fs) = &v.kind
                                {
                                    Some(fs.clone())
                                } else {
                                    None
                                }
                            }),
                            _ => None,
                        };
                        Some((g, sf))
                    })
                {
                    let tpl_mod = self.sema.generic_types[gid.0 as usize].mod_id;
                    let tpl_gens = self.sema.generic_types[gid.0 as usize].generics.clone();
                    if let Some(sfields) = sfields {
                        let mut inf_t = BTreeMap::new();
                        let mut inf_c = BTreeMap::new();
                        if !tpl_gens.is_empty() {
                            for (fname, fval) in fields {
                                if !expr_mentions_ident(fval, name)
                                    && let Some(sf) = sfields.iter().find(|sf| sf.name == *fname)
                                    && let Some(aty) = self.quick_infer_expr_ty(fval)
                                {
                                    self.sema.unify_type_expr(
                                        &sf.ty, aty, &tpl_gens, &mut inf_t, &mut inf_c, tpl_mod,
                                        None,
                                    );
                                } else if is_var_path(fval, name)
                                    && let (Some(htg), Some(hidx)) =
                                        (self.hint_target_gid, self.hint_partial_idx_ty)
                                    && let Some(sf) = sfields.iter().find(|sf| sf.name == *fname)
                                    && let TypeExprKind::Path {
                                        segs: sf_segs,
                                        args: sf_args,
                                    } = &sf.ty.kind
                                    && let Some(sf_gid) = self
                                        .sema
                                        .resolve_generic_type_path(sf_segs, tpl_mod)
                                        .map(|g| self.unwrap_generic_type_alias(g))
                                    && sf_gid == self.unwrap_generic_type_alias(htg)
                                    && let Some(GenericArg::Type(a0)) = sf_args.first()
                                {
                                    self.sema.unify_type_expr(
                                        a0, hidx, &tpl_gens, &mut inf_t, &mut inf_c, tpl_mod, None,
                                    );
                                }
                            }
                            if !inf_t.is_empty() {
                                self.sema.deduce_assoc_bounds(
                                    &tpl_gens, tpl_mod, &mut inf_t, &mut inf_c,
                                );
                            }
                        }
                        let mut subst = SubstEnv {
                            types: inf_t,
                            consts: inf_c,
                            ..SubstEnv::default()
                        };
                        if !tpl_gens.is_empty() && !subst.types.is_empty() {
                            self.sema.bind_generic_trait_bound_args(
                                &tpl_gens, tpl_mod, None, &mut subst,
                            );
                        }
                        let saved_subst = core::mem::take(&mut self.sema.subst_stack);
                        if !subst.types.is_empty() || !subst.consts.is_empty() {
                            self.sema.subst_stack.push(subst.clone());
                        }
                        for (fname, fval) in fields {
                            if let Some(sf) = sfields.iter().find(|sf| sf.name == *fname)
                                && !type_expr_has_infer(&sf.ty)
                                && let Ok(fty) = self.sema.resolve_type(&sf.ty, tpl_mod, None)
                            {
                                self.sema.subst_stack = saved_subst.clone();
                                if let Some(t) = self.unwrap_var_use(fval, name, fty) {
                                    return Some(t);
                                }
                                self.sema.subst_stack.clear();
                                if !subst.types.is_empty() || !subst.consts.is_empty() {
                                    self.sema.subst_stack.push(subst.clone());
                                }
                            }
                        }
                        self.sema.subst_stack = saved_subst;
                    }
                }
                for (_, fval) in fields {
                    if let Some(t) = self.scan_expr_for_var_hint(name, fval) {
                        return Some(t);
                    }
                }
                base.as_deref()
                    .and_then(|b| self.scan_expr_for_var_hint(name, b))
            }
            ExprKind::Block { block, .. } | ExprKind::Loop { body: block, .. } => {
                self.scan_stmts_for_var_hint(name, &block.stmts, block.tail.as_deref(), None)
            }
            ExprKind::TryBlock(__tb) => {
                let TryBlockExpr { body: block, .. } = __tb.as_ref();
                self.scan_stmts_for_var_hint(name, &block.stmts, block.tail.as_deref(), None)
            }
            ExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => {
                if is_var_path(cond, name) {
                    return Some(TY_BOOL);
                }
                {
                    fn flatten_log_and<'a>(e: &'a Expr, out: &mut Vec<&'a Expr>) {
                        if let ExprKind::Binary {
                            op: BinOpKind::LogAnd,
                            lhs,
                            rhs,
                        } = &e.kind
                        {
                            flatten_log_and(lhs, out);
                            flatten_log_and(rhs, out);
                        } else {
                            out.push(e);
                        }
                    }
                    let mut conjuncts = Vec::new();
                    flatten_log_and(cond, &mut conjuncts);
                    let chain_mark = self.hint_env.len();
                    let mut chain_hint: Option<TypeId> = None;
                    for (ci, &conj) in conjuncts.iter().enumerate() {
                        if let ExprKind::Let { pat, scrutinee } = &conj.kind
                            && is_var_path(scrutinee, name)
                            && let PatKind::TupleStruct(__ts) = &pat.kind
                            && let TupleStructPat { path, elems, .. } = __ts.as_ref()
                            && elems.len() == 1
                            && matches!(
                                path.last().map(String::as_str),
                                Some("Some" | "Ok" | "Err")
                            )
                            && let PatKind::Ident {
                                name: bname,
                                by_ref,
                                subpat: None,
                                ..
                            } = &elems[0].kind
                        {
                            let mut inner_ty = None;
                            let sub_mark = self.hint_env.len();
                            for &next_c in &conjuncts[ci + 1..] {
                                if let Some(t) = self.scan_expr_for_var_hint(bname, next_c) {
                                    inner_ty = Some(t);
                                    break;
                                }
                                if cond_let_binds_name(next_c, bname) {
                                    break;
                                }
                                self.push_cond_let_bindings(next_c, bname);
                            }
                            if inner_ty.is_none()
                                && !conjuncts[ci + 1..]
                                    .iter()
                                    .any(|c| cond_let_binds_name(c, bname))
                            {
                                inner_ty = self.scan_stmts_for_var_hint(
                                    bname,
                                    &then_blk.stmts,
                                    then_blk.tail.as_deref(),
                                    None,
                                );
                            }
                            self.hint_env.truncate(sub_mark);
                            let inner_ty = inner_ty.map(|t| {
                                if *by_ref {
                                    self.sema.types.deref_inner(t).unwrap_or(t)
                                } else {
                                    t
                                }
                            });
                            if let Some(inner_ty) = inner_ty
                                && !self.sema.types.is_unsized(inner_ty)
                            {
                                match path.last().map(String::as_str) {
                                    Some("Some") => {
                                        if let Some(ogid) = self.sema.core_option_gid()
                                            && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                                                ogid,
                                                vec![MonoArg::Type(inner_ty)],
                                                scrutinee.span,
                                            )
                                        {
                                            chain_hint = Some(ot);
                                            break;
                                        }
                                    }
                                    Some("Ok") => {
                                        if let Some(rgid) = self.sema.core_result_gid() {
                                            let err_ty = if let TypeKind::Enum(ret_et) =
                                                self.sema.types.get(self.ret_ty).clone()
                                                && let Some(ev) = ret_et.variants.iter().find(|v| {
                                                    v.name == "Err" && v.fields.len() == 1
                                                }) {
                                                ev.fields[0].ty
                                            } else {
                                                TY_UNIT
                                            };
                                            if let Ok(rt) = self.sema.instantiate_generic_type_mono(
                                                rgid,
                                                vec![
                                                    MonoArg::Type(inner_ty),
                                                    MonoArg::Type(err_ty),
                                                ],
                                                scrutinee.span,
                                            ) {
                                                chain_hint = Some(rt);
                                                break;
                                            }
                                        }
                                    }
                                    Some("Err") => {
                                        if let Some(rgid) = self.sema.core_result_gid()
                                            && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                                                rgid,
                                                vec![
                                                    MonoArg::Type(TY_UNIT),
                                                    MonoArg::Type(inner_ty),
                                                ],
                                                scrutinee.span,
                                            )
                                        {
                                            chain_hint = Some(rt);
                                            break;
                                        }
                                    }
                                    _ => {}
                                }
                            }
                        }
                        if cond_let_binds_name(conj, name) {
                            break;
                        }
                        self.push_cond_let_bindings(conj, name);
                    }
                    self.hint_env.truncate(chain_mark);
                    if let Some(ch) = chain_hint {
                        return Some(ch);
                    }
                }
                if let Some(t) = self.scan_expr_for_var_hint(name, cond) {
                    return Some(t);
                }
                let res = if cond_let_binds_name(cond, name) {
                    None
                } else {
                    let mark = self.hint_env.len();
                    self.push_cond_let_bindings(cond, name);
                    let r = self.scan_stmts_for_var_hint(
                        name,
                        &then_blk.stmts,
                        then_blk.tail.as_deref(),
                        None,
                    );
                    self.hint_env.truncate(mark);
                    r
                };
                let res = res.or_else(|| {
                    else_expr
                        .as_deref()
                        .and_then(|e| self.scan_expr_for_var_hint(name, e))
                });
                if let Some(rt) = res
                    && !self.sema.types.is_unsized(rt)
                {
                    return Some(rt);
                }
                if let Some(ee) = else_expr.as_deref()
                    && let Some(sib) = self.scan_if_sibling_branch_hint(name, then_blk, ee)
                {
                    return Some(sib);
                }
                res
            }
            ExprKind::IfLet(__il) => {
                let IfLetExpr {
                    pat,
                    scrutinee,
                    then_blk,
                    else_expr,
                } = __il.as_ref();
                if is_var_path(scrutinee, name)
                    && let PatKind::TupleStruct(__ts) = &pat.kind
                    && let TupleStructPat {
                        path,
                        elems: pelems,
                        ..
                    } = __ts.as_ref()
                    && pelems.len() == 1
                    && matches!(path.last().map(String::as_str), Some("Some" | "Ok"))
                    && let PatKind::Ident {
                        name: bname,
                        by_ref,
                        subpat: None,
                        ..
                    } = &pelems[0].kind
                {
                    let saved_tgid = if self.hint_target_gid == self.sema.core_option_gid()
                        || self.hint_target_gid == self.sema.core_result_gid()
                    {
                        let prev = self.hint_target_gid.take();
                        self.hint_target_gid = self.hint_inner_target_gid.take();
                        Some(prev)
                    } else {
                        None
                    };
                    let inner_ty = self
                        .scan_stmts_for_var_hint(
                            bname,
                            &then_blk.stmts,
                            then_blk.tail.as_deref(),
                            None,
                        )
                        .map(|t| {
                            if *by_ref {
                                self.sema.types.deref_inner(t).unwrap_or(t)
                            } else {
                                t
                            }
                        });
                    if let Some(prev) = saved_tgid {
                        self.hint_inner_target_gid = self.hint_target_gid;
                        self.hint_target_gid = prev;
                    }
                    if let Some(inner_ty) = inner_ty
                        && !self.sema.types.is_unsized(inner_ty)
                        && path.last().map(String::as_str) == Some("Some")
                        && let Some(ogid) = self.sema.core_option_gid()
                        && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                            ogid,
                            vec![MonoArg::Type(inner_ty)],
                            scrutinee.span,
                        )
                    {
                        return Some(ot);
                    }
                }
                if let ExprKind::Tuple(scrut_es) = &scrutinee.kind
                    && let PatKind::Tuple {
                        elems: pat_es,
                        rest_pos: None,
                    } = &pat.kind
                    && scrut_es.len() == pat_es.len()
                    && let Some((slot_idx, slot_is_as_ref)) =
                        scrut_es.iter().enumerate().find_map(|(si, se)| {
                            if is_var_path(se, name) {
                                Some((si, false))
                            } else if let ExprKind::MethodCall(__mc) = &se.kind
                                && let MethodCallExpr {
                                    receiver: sr,
                                    method: sm,
                                    args: sa,
                                    ..
                                } = __mc.as_ref()
                                && sa.is_empty()
                                && matches!(sm.as_str(), "as_ref" | "as_mut")
                                && is_var_path(sr, name)
                            {
                                Some((si, true))
                            } else {
                                None
                            }
                        })
                    && let PatKind::TupleStruct(__ts) = &pat_es[slot_idx].kind
                    && let TupleStructPat {
                        path,
                        elems: pelems,
                        ..
                    } = __ts.as_ref()
                    && pelems.len() == 1
                    && matches!(path.last().map(String::as_str), Some("Some" | "Ok" | "Err"))
                    && let PatKind::Ident {
                        name: bname,
                        by_ref,
                        subpat: None,
                        ..
                    } = &pelems[0].kind
                {
                    let saved_tgid = if self.hint_target_gid == self.sema.core_option_gid()
                        || self.hint_target_gid == self.sema.core_result_gid()
                    {
                        let prev = self.hint_target_gid.take();
                        self.hint_target_gid = self.hint_inner_target_gid.take();
                        Some(prev)
                    } else {
                        None
                    };
                    let sib_mark = self.hint_env.len();
                    for (ki, (se, pe)) in scrut_es.iter().zip(pat_es.iter()).enumerate() {
                        if ki != slot_idx
                            && let Some(sty) = self.quick_infer_expr_ty(se)
                        {
                            self.push_pat_hint_bindings(pe, sty, bname);
                        }
                    }
                    let inner_ty = self
                        .scan_stmts_for_var_hint(
                            bname,
                            &then_blk.stmts,
                            then_blk.tail.as_deref(),
                            None,
                        )
                        .map(|t| {
                            if *by_ref || slot_is_as_ref {
                                self.sema.types.deref_inner(t).unwrap_or(t)
                            } else {
                                t
                            }
                        });
                    self.hint_env.truncate(sib_mark);
                    if let Some(prev) = saved_tgid {
                        self.hint_inner_target_gid = self.hint_target_gid;
                        self.hint_target_gid = prev;
                    }
                    if let Some(inner_ty) = inner_ty
                        && !self.sema.types.is_unsized(inner_ty)
                    {
                        if path.last().map(String::as_str) == Some("Some")
                            && let Some(ogid) = self.sema.core_option_gid()
                            && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                                ogid,
                                vec![MonoArg::Type(inner_ty)],
                                scrutinee.span,
                            )
                        {
                            return Some(ot);
                        }
                        if path.last().map(String::as_str) == Some("Ok")
                            && let Some(rgid) = self.sema.core_result_gid()
                            && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                                rgid,
                                vec![MonoArg::Type(inner_ty), MonoArg::Type(TY_UNIT)],
                                scrutinee.span,
                            )
                        {
                            return Some(rt);
                        }
                    }
                }
                if let ExprKind::MethodCall(__mc) = &scrutinee.kind
                    && let MethodCallExpr {
                        receiver: gm_recv,
                        method: gm_m,
                        args: gm_args,
                        ..
                    } = __mc.as_ref()
                    && matches!(gm_m.as_str(), "get" | "get_mut")
                    && gm_args.len() == 1
                    && is_var_path(gm_recv, name)
                    && let PatKind::TupleStruct(__ts) = &pat.kind
                    && let TupleStructPat { path, elems, .. } = __ts.as_ref()
                    && elems.len() == 1
                    && path.last().map(String::as_str) == Some("Some")
                    && let PatKind::Ident {
                        name: bname,
                        by_ref,
                        subpat: None,
                        ..
                    } = &elems[0].kind
                    && bname != name
                {
                    let saved_tg = self.hint_target_gid.take();
                    let raw_bt = self.scan_stmts_for_var_hint(
                        bname,
                        &then_blk.stmts,
                        then_blk.tail.as_deref(),
                        None,
                    );
                    self.hint_target_gid = saved_tg;
                    if let Some(bt) = raw_bt {
                        let mut elem = self.sema.types.deref_inner(bt).unwrap_or(bt);
                        if *by_ref {
                            elem = self.sema.types.deref_inner(elem).unwrap_or(elem);
                        }
                        if !self.sema.types.is_unsized(elem) {
                            if let Some(hgid) = self.hint_target_gid
                                && Some(self.unwrap_generic_type_alias(hgid))
                                    == self.sema.core_vec_gid()
                                && let Some(vgid) = self.sema.core_vec_gid()
                                && let Ok(vt) = self.sema.instantiate_generic_type_mono(
                                    vgid,
                                    vec![MonoArg::Type(elem)],
                                    scrutinee.span,
                                )
                            {
                                return Some(vt);
                            }
                            return Some(self.sema.types.intern_slice(elem));
                        }
                    }
                }
                let mut scrut_is_indexed_ref = false;
                let (scrut_matches, scrut_is_ref_method) = if is_var_path(scrutinee, name) {
                    (true, false)
                } else if let ExprKind::Unary {
                    op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                    expr: ref_inner,
                } = &scrutinee.kind
                {
                    if is_var_path(ref_inner, name) {
                        (true, true)
                    } else if let ExprKind::Index { base, index } = &ref_inner.kind
                        && !matches!(index.kind, ExprKind::Range { .. })
                        && is_var_path(base, name)
                    {
                        scrut_is_indexed_ref = true;
                        (true, true)
                    } else {
                        (false, false)
                    }
                } else if let ExprKind::MethodCall(__mc) = &scrutinee.kind
                    && let MethodCallExpr {
                        receiver,
                        method,
                        args,
                        ..
                    } = __mc.as_ref()
                    && matches!(method.as_str(), "as_mut" | "as_ref")
                    && args.is_empty()
                    && is_var_path(receiver, name)
                {
                    (true, true)
                } else {
                    (false, false)
                };
                if scrut_matches {
                    if let PatKind::TupleStruct(__ts) = &pat.kind
                        && let TupleStructPat { path, elems, .. } = __ts.as_ref()
                        && elems.len() == 1
                        && matches!(path.last().map(String::as_str), Some("Some" | "Ok" | "Err"))
                    {
                        let inner_ty = match &elems[0].kind {
                            PatKind::Ident {
                                name: bname,
                                by_ref,
                                subpat: None,
                                ..
                            } => {
                                let saved_tg = self.hint_target_gid.take();
                                let mut res = self.scan_stmts_for_var_hint(
                                    bname,
                                    &then_blk.stmts,
                                    then_blk.tail.as_deref(),
                                    None,
                                );
                                self.hint_target_gid = saved_tg;
                                if res.is_none()
                                    && then_blk.stmts.is_empty()
                                    && then_blk
                                        .tail
                                        .as_deref()
                                        .is_some_and(|t| is_var_path(t, bname))
                                    && let Some(ee) = else_expr.as_deref()
                                {
                                    fn infer_else_chain_ty(
                                        this: &mut BodyChecker<'_>,
                                        e: &Expr,
                                    ) -> Option<TypeId> {
                                        if let Some(t) = this.quick_infer_expr_ty(e) {
                                            return Some(t);
                                        }
                                        match &e.kind {
                                            ExprKind::Block { block, .. } => {
                                                let mark = this.hint_env.len();
                                                for st in &block.stmts {
                                                    if let StmtKind::Let(__ls) = &st.kind
                                                        && let LetStmt { pat, ty, init, .. } =
                                                            __ls.as_ref()
                                                    {
                                                        let bty = ty
                                                            .as_ref()
                                                            .filter(|te| !type_expr_has_infer(te))
                                                            .and_then(|te| {
                                                                this.sema
                                                                    .resolve_type(
                                                                        te,
                                                                        this.mod_id,
                                                                        this.self_ty,
                                                                    )
                                                                    .ok()
                                                            })
                                                            .or_else(|| {
                                                                init.as_ref().and_then(|ie| {
                                                                    this.quick_infer_expr_ty(ie)
                                                                })
                                                            });
                                                        if let Some(bt) = bty {
                                                            this.push_pat_hint_bindings(
                                                                pat, bt, "",
                                                            );
                                                        }
                                                    }
                                                }
                                                let r = block
                                                    .tail
                                                    .as_deref()
                                                    .and_then(|t| infer_else_chain_ty(this, t));
                                                this.hint_env.truncate(mark);
                                                r
                                            }
                                            ExprKind::If { .. } | ExprKind::IfLet(_) => {
                                                let (then_blk, else_expr) = match &e.kind {
                                                    ExprKind::If {
                                                        then_blk,
                                                        else_expr,
                                                        ..
                                                    } => (then_blk.as_ref(), else_expr),
                                                    ExprKind::IfLet(il) => {
                                                        (&il.then_blk, &il.else_expr)
                                                    }
                                                    _ => unreachable!(),
                                                };
                                                let mark = this.hint_env.len();
                                                if let ExprKind::IfLet(__il) = &e.kind
                                                    && let IfLetExpr { pat, scrutinee, .. } =
                                                        __il.as_ref()
                                                    && let Some(sty) =
                                                        this.quick_infer_expr_ty(scrutinee)
                                                {
                                                    this.push_pat_hint_bindings(pat, sty, "");
                                                }
                                                then_blk.stmts.iter().for_each(|st| {
                                                    if let StmtKind::Let(__ls) = &st.kind
                                                        && let LetStmt { pat, ty, init, .. } =
                                                            __ls.as_ref()
                                                    {
                                                        let bty = ty
                                                            .as_ref()
                                                            .filter(|te| !type_expr_has_infer(te))
                                                            .and_then(|te| {
                                                                this.sema
                                                                    .resolve_type(
                                                                        te,
                                                                        this.mod_id,
                                                                        this.self_ty,
                                                                    )
                                                                    .ok()
                                                            })
                                                            .or_else(|| {
                                                                init.as_ref().and_then(|ie| {
                                                                    this.quick_infer_expr_ty(ie)
                                                                })
                                                            });
                                                        if let Some(bt) = bty {
                                                            this.push_pat_hint_bindings(
                                                                pat, bt, "",
                                                            );
                                                        }
                                                    }
                                                });
                                                let r = then_blk
                                                    .tail
                                                    .as_deref()
                                                    .and_then(|t| {
                                                        if let ExprKind::Call { callee, args } =
                                                            &t.kind
                                                            && args.len() == 1
                                                            && let ExprKind::Path { segs, .. } =
                                                                &callee.kind
                                                            && segs.last().map(String::as_str)
                                                                == Some("Some")
                                                            && let Some(inner_t) =
                                                                this.quick_infer_expr_ty(&args[0])
                                                            && let Some(ogid) =
                                                                this.sema.core_option_gid()
                                                        {
                                                            this.sema
                                                                .instantiate_generic_type_mono(
                                                                    ogid,
                                                                    vec![MonoArg::Type(inner_t)],
                                                                    t.span,
                                                                )
                                                                .ok()
                                                        } else {
                                                            infer_else_chain_ty(this, t)
                                                        }
                                                    })
                                                    .or_else(|| {
                                                        else_expr.as_deref().and_then(|el| {
                                                            infer_else_chain_ty(this, el)
                                                        })
                                                    });
                                                this.hint_env.truncate(mark);
                                                r
                                            }
                                            _ => None,
                                        }
                                    }
                                    res = infer_else_chain_ty(self, ee);
                                }
                                res.map(|t| {
                                    if *by_ref || scrut_is_ref_method {
                                        self.sema.types.deref_inner(t).unwrap_or(t)
                                    } else {
                                        t
                                    }
                                })
                            }
                            PatKind::Tuple {
                                elems: telems,
                                rest_pos: None,
                            } if !telems.is_empty() => {
                                let saved_tg = self.hint_target_gid.take();
                                let mut slot_tys = Vec::with_capacity(telems.len());
                                let mut all_ok = true;
                                for (si, tp) in telems.iter().enumerate() {
                                    let known_slot =
                                        self.hint_partial_tuple_slots.get(si).copied().flatten();
                                    let st = if let Some(ks) = known_slot {
                                        Some(ks)
                                    } else if let PatKind::Ident {
                                        name: bname,
                                        by_ref,
                                        subpat: None,
                                        ..
                                    } = &tp.kind
                                    {
                                        self.scan_stmts_for_var_hint(
                                            bname,
                                            &then_blk.stmts,
                                            then_blk.tail.as_deref(),
                                            None,
                                        )
                                        .map(|t| {
                                            if *by_ref || scrut_is_ref_method {
                                                self.sema.types.deref_inner(t).unwrap_or(t)
                                            } else {
                                                t
                                            }
                                        })
                                    } else {
                                        None
                                    };
                                    if let Some(st) = st {
                                        slot_tys.push(st);
                                    } else {
                                        all_ok = false;
                                        break;
                                    }
                                }
                                self.hint_target_gid = saved_tg;
                                all_ok.then(|| self.sema.types.intern_tuple(slot_tys))
                            }
                            PatKind::TupleStruct(__ts) => {
                                let TupleStructPat {
                                    path: ipath,
                                    elems: ielems,
                                    ..
                                } = __ts.as_ref();
                                let base_ty = self
                                    .sema
                                    .resolve_enum_variant_path(ipath, self.mod_id, self.self_ty)
                                    .map(|(ety, _)| ety)
                                    .or_else(|| {
                                        self.sema.resolve_type_path(
                                            ipath,
                                            self.mod_id,
                                            self.self_ty,
                                        )
                                    });
                                base_ty.map(|ty| {
                                    let v_fields: Option<Vec<TypeId>> =
                                        match self.sema.types.get(ty).clone() {
                                            TypeKind::Enum(et) => ipath.last().and_then(|vn| {
                                                et.variants.iter().find(|v| v.name == *vn).map(
                                                    |v| v.fields.iter().map(|f| f.ty).collect(),
                                                )
                                            }),
                                            TypeKind::Struct(st) if st.is_tuple => {
                                                Some(st.fields.iter().map(|f| f.ty).collect())
                                            }
                                            _ => None,
                                        };
                                    if let Some(vfs) = v_fields {
                                        for (ep, &fty) in ielems.iter().zip(vfs.iter()) {
                                            if let PatKind::Ident {
                                                name: bname,
                                                subpat: None,
                                                ..
                                            } = &ep.kind
                                                && !matches!(
                                                    self.sema.types.get(fty),
                                                    TypeKind::Ref { .. }
                                                )
                                                && let Some(bt) = self.scan_stmts_for_var_hint(
                                                    bname,
                                                    &then_blk.stmts,
                                                    then_blk.tail.as_deref(),
                                                    None,
                                                )
                                                && let TypeKind::Ref { mutable, inner } =
                                                    self.sema.types.get(bt).clone()
                                                && inner == fty
                                            {
                                                return self.sema.types.intern_ref(mutable, ty);
                                            }
                                        }
                                    }
                                    ty
                                })
                            }
                            PatKind::Struct(__sp) => {
                                let StructPat { path: ipath, .. } = __sp.as_ref();
                                self.sema
                                    .resolve_enum_variant_path(ipath, self.mod_id, self.self_ty)
                                    .map(|(ety, _)| ety)
                                    .or_else(|| {
                                        self.sema.resolve_type_path(
                                            ipath,
                                            self.mod_id,
                                            self.self_ty,
                                        )
                                    })
                            }
                            PatKind::Path(ipath, _) => self
                                .sema
                                .resolve_enum_variant_path(ipath, self.mod_id, self.self_ty)
                                .map(|(ety, _)| ety),
                            _ => None,
                        };
                        let inner_ty = inner_ty.map(|it| {
                            if let Some(arr_len) = self.hint_option_array_len
                                && let TypeKind::Slice(elem) = self.sema.types.get(it).clone()
                                && !self.sema.types.is_unsized(elem)
                            {
                                self.sema.types.intern_array(elem, arr_len)
                            } else {
                                it
                            }
                        });
                        if let Some(inner_ty) = inner_ty
                            && !self.sema.types.is_unsized(inner_ty)
                        {
                            if path.last().map(String::as_str) == Some("Some")
                                && let Some(ogid) = self.sema.core_option_gid()
                                && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                                    ogid,
                                    vec![MonoArg::Type(inner_ty)],
                                    scrutinee.span,
                                )
                            {
                                if scrut_is_indexed_ref {
                                    if let Some(vgid) = self.sema.core_vec_gid()
                                        && self.hint_target_gid == Some(vgid)
                                        && let Ok(vt) = self.sema.instantiate_generic_type_mono(
                                            vgid,
                                            vec![MonoArg::Type(ot)],
                                            scrutinee.span,
                                        )
                                    {
                                        return Some(vt);
                                    }
                                    return Some(self.sema.types.intern_slice(ot));
                                }
                                return Some(ot);
                            }
                            if path.last().map(String::as_str) == Some("Ok")
                                && let Some(rgid) = self.sema.core_result_gid()
                            {
                                let err_ty =
                                    self.try_err_hint
                                        .or(self.provisional_result_err)
                                        .unwrap_or_else(|| {
                                            if let TypeKind::Enum(ret_et) =
                                                self.sema.types.get(self.ret_ty).clone()
                                                && let Some(ev) = ret_et.variants.iter().find(|v| {
                                                    v.name == "Err" && v.fields.len() == 1
                                                })
                                            {
                                                ev.fields[0].ty
                                            } else {
                                                TY_UNIT
                                            }
                                        });
                                if let Ok(rt) = self.sema.instantiate_generic_type_mono(
                                    rgid,
                                    vec![MonoArg::Type(inner_ty), MonoArg::Type(err_ty)],
                                    scrutinee.span,
                                ) {
                                    return Some(rt);
                                }
                            }
                            if path.last().map(String::as_str) == Some("Err")
                                && let Some(rgid) = self.sema.core_result_gid()
                                && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                                    rgid,
                                    vec![MonoArg::Type(TY_UNIT), MonoArg::Type(inner_ty)],
                                    scrutinee.span,
                                )
                            {
                                return Some(rt);
                            }
                        }
                    }
                    match &pat.kind {
                        PatKind::TupleStruct(__ts)
                            if let TupleStructPat { path, elems, .. } = __ts.as_ref()
                                && path.len() >= 2 =>
                        {
                            if let Some(ty) = self.sema.resolve_type_path(
                                &path[..path.len() - 1],
                                self.mod_id,
                                self.self_ty,
                            ) {
                                let v_fields: Option<Vec<TypeId>> =
                                    match self.sema.types.get(ty).clone() {
                                        TypeKind::Enum(et) => et
                                            .variants
                                            .iter()
                                            .find(|v| v.name == *path.last().unwrap())
                                            .map(|v| v.fields.iter().map(|f| f.ty).collect()),
                                        _ => None,
                                    };
                                if let Some(vfs) = v_fields {
                                    for (ep, &fty) in elems.iter().zip(vfs.iter()) {
                                        if let PatKind::Ident {
                                            name: bname,
                                            subpat: None,
                                            ..
                                        } = &ep.kind
                                            && !matches!(
                                                self.sema.types.get(fty),
                                                TypeKind::Ref { .. }
                                            )
                                            && let Some(bt) = self.scan_stmts_for_var_hint(
                                                bname,
                                                &then_blk.stmts,
                                                then_blk.tail.as_deref(),
                                                None,
                                            )
                                            && let TypeKind::Ref { mutable, inner } =
                                                self.sema.types.get(bt).clone()
                                            && inner == fty
                                        {
                                            return Some(self.sema.types.intern_ref(mutable, ty));
                                        }
                                    }
                                }
                                return Some(ty);
                            }
                        }
                        PatKind::Path(path, _) if path.len() >= 2 => {
                            if let Some(ty) = self.sema.resolve_type_path(
                                &path[..path.len() - 1],
                                self.mod_id,
                                self.self_ty,
                            ) {
                                return Some(ty);
                            }
                        }
                        PatKind::Struct(__sp) => {
                            let StructPat { path, .. } = __sp.as_ref();
                            if let Some(ty) =
                                self.sema.resolve_type_path(path, self.mod_id, self.self_ty)
                            {
                                return Some(ty);
                            }
                            if path.len() >= 2
                                && let Some(ty) = self.sema.resolve_type_path(
                                    &path[..path.len() - 1],
                                    self.mod_id,
                                    self.self_ty,
                                )
                            {
                                return Some(ty);
                            }
                        }
                        _ => {}
                    }
                }
                if let Some(t) = self.scan_expr_for_var_hint(name, scrutinee) {
                    return Some(t);
                }
                let res = if pat_binds_name(pat, name) {
                    None
                } else {
                    let mark = self.hint_env.len();
                    if let Some(sty) = self.quick_infer_expr_ty(scrutinee) {
                        self.push_pat_hint_bindings(pat, sty, name);
                    }
                    let r = self.scan_stmts_for_var_hint(
                        name,
                        &then_blk.stmts,
                        then_blk.tail.as_deref(),
                        None,
                    );
                    self.hint_env.truncate(mark);
                    r
                };
                let res = res.or_else(|| {
                    else_expr
                        .as_deref()
                        .and_then(|e| self.scan_expr_for_var_hint(name, e))
                });
                if let Some(rt) = res
                    && !self.sema.types.is_unsized(rt)
                {
                    return Some(rt);
                }
                if let Some(ee) = else_expr.as_deref() {
                    let mark = self.hint_env.len();
                    if let Some(sty) = self.quick_infer_expr_ty(scrutinee) {
                        self.push_pat_hint_bindings(pat, sty, name);
                    }
                    let sib = self.scan_if_sibling_branch_hint(name, then_blk, ee);
                    self.hint_env.truncate(mark);
                    if let Some(sib) = sib {
                        return Some(sib);
                    }
                }
                res
            }
            ExprKind::While(__wh) => {
                let WhileExpr { cond, body, .. } = __wh.as_ref();
                if let Some(t) = self.scan_expr_for_var_hint(name, cond) {
                    return Some(t);
                }
                if cond_let_binds_name(cond, name) {
                    return None;
                }
                let mark = self.hint_env.len();
                self.push_cond_let_bindings(cond, name);
                let res =
                    self.scan_stmts_for_var_hint(name, &body.stmts, body.tail.as_deref(), None);
                self.hint_env.truncate(mark);
                res
            }
            ExprKind::WhileLet(__wl) => {
                let WhileLetExpr {
                    pat,
                    scrutinee,
                    body,
                    ..
                } = __wl.as_ref();
                if let ExprKind::MethodCall(__mc) = &scrutinee.kind
                    && let MethodCallExpr {
                        receiver,
                        method,
                        ty_args,
                        args,
                        ..
                    } = __mc.as_ref()
                    && is_var_path(receiver, name)
                    && matches!(method.as_str(), "pop" | "pop_front" | "pop_back")
                    && ty_args.is_empty()
                    && args.is_empty()
                    && let PatKind::TupleStruct(__ts) = &pat.kind
                    && let TupleStructPat { path, elems, .. } = __ts.as_ref()
                    && elems.len() == 1
                    && path.last().map(String::as_str) == Some("Some")
                    && let Some(elem_ty) = {
                        let saved_tgid_wl = self.hint_target_gid.take();
                        let res_wl = match &elems[0].kind {
                            PatKind::Tuple {
                                elems: ps,
                                rest_pos: None,
                            } if !ps.is_empty() => {
                                let mut ts = Vec::with_capacity(ps.len());
                                let mut all_ok = true;
                                for (pi, p) in ps.iter().enumerate() {
                                    if let Some(ht) = self
                                        .infer_pat_hint_from_block(
                                            p,
                                            &body.stmts,
                                            body.tail.as_deref(),
                                        )
                                        .or_else(|| {
                                            self.hint_partial_tuple_slots.get(pi).copied().flatten()
                                        })
                                    {
                                        ts.push(ht);
                                    } else {
                                        all_ok = false;
                                        break;
                                    }
                                }
                                all_ok.then(|| self.sema.types.intern_tuple(ts))
                            }
                            _ => self.infer_pat_hint_from_block(
                                &elems[0],
                                &body.stmts,
                                body.tail.as_deref(),
                            ),
                        };
                        self.hint_target_gid = saved_tgid_wl;
                        res_wl
                    }
                    && !self.sema.types.is_unsized(elem_ty)
                    && let Some(cgid) = self.hint_target_gid.or_else(|| self.sema.core_vec_gid())
                    && self.sema.generic_types[cgid.0 as usize].generics.len() == 1
                    && let Ok(cty) = self.sema.instantiate_generic_type_mono(
                        cgid,
                        vec![MonoArg::Type(elem_ty)],
                        scrutinee.span,
                    )
                {
                    return Some(cty);
                }
                if let Some(t) = self.scan_expr_for_var_hint(name, scrutinee) {
                    return Some(t);
                }
                if pat_binds_name(pat, name) {
                    return None;
                }
                let mark = self.hint_env.len();
                if let Some(sty) = self.quick_infer_expr_ty(scrutinee) {
                    self.push_pat_hint_bindings(pat, sty, name);
                } else {
                    self.push_pat_shadow_none(pat, name);
                }
                let res =
                    self.scan_stmts_for_var_hint(name, &body.stmts, body.tail.as_deref(), None);
                self.hint_env.truncate(mark);
                res
            }
            ExprKind::For(__fe) => {
                let ForExpr {
                    pat, iter, body, ..
                } = __fe.as_ref();
                if let ExprKind::Range { start, end, .. } = &iter.kind
                    && let PatKind::Ident {
                        name: bname,
                        subpat: None,
                        ..
                    } = &pat.kind
                    && bname != name
                {
                    fn expr_uses_var_arith(e: &Expr, name: &str) -> bool {
                        if is_var_path(e, name) {
                            return true;
                        }
                        match &e.kind {
                            ExprKind::Unary {
                                op: UnaryOp::Deref | UnaryOp::Neg | UnaryOp::Not,
                                expr: inner,
                            } => expr_uses_var_arith(inner, name),
                            ExprKind::Binary { lhs, rhs, .. } => {
                                expr_uses_var_arith(lhs, name) || expr_uses_var_arith(rhs, name)
                            }
                            _ => false,
                        }
                    }
                    let endpoint_uses_var = |opt_e: &Option<alloc::boxed::Box<Expr>>| -> bool {
                        opt_e
                            .as_deref()
                            .is_some_and(|e| expr_uses_var_arith(e, name))
                    };
                    if (endpoint_uses_var(start) || endpoint_uses_var(end))
                        && let Some(elem_ty) = self.scan_stmts_for_var_hint(
                            bname,
                            &body.stmts,
                            body.tail.as_deref(),
                            None,
                        )
                        && self.sema.types.is_int(elem_ty)
                        && let Some(t) = start
                            .as_deref()
                            .and_then(|s| self.unwrap_var_use(s, name, elem_ty))
                            .or_else(|| {
                                end.as_deref()
                                    .and_then(|e| self.unwrap_var_use(e, name, elem_ty))
                            })
                    {
                        return Some(t);
                    }
                }
                // Peel `.enumerate()` and `.zip(...)` iterator adaptors while unwrapping the
                // matching tuple slots of `pat` so `for (i, (elem, _)) in v.iter_mut().zip(o).enumerate()`
                // resolves `v` from `elem`'s uses in `body`.
                let mut eff_iter = iter.as_ref();
                let mut eff_pat = pat;
                let mut zip_siblings: Vec<(&Pat, &Expr)> = Vec::new();
                for _ in 0..4 {
                    match &eff_iter.kind {
                        ExprKind::MethodCall(__mc)
                            if let MethodCallExpr {
                                receiver: r,
                                method: m,
                                args: ma,
                                ..
                            } = __mc.as_ref()
                                && m == "enumerate"
                                && ma.is_empty() =>
                        {
                            if let PatKind::Tuple { elems, .. } = &eff_pat.kind
                                && elems.len() == 2
                            {
                                eff_iter = r.as_ref();
                                eff_pat = &elems[1];
                                continue;
                            }
                        }
                        ExprKind::MethodCall(__mc)
                            if let MethodCallExpr {
                                receiver: r,
                                method: m,
                                args: ma,
                                ..
                            } = __mc.as_ref()
                                && m == "zip"
                                && ma.len() == 1 =>
                        {
                            if let PatKind::Tuple { elems, .. } = &eff_pat.kind
                                && elems.len() == 2
                            {
                                if expr_mentions_ident(r, name) {
                                    zip_siblings.push((&elems[1], &ma[0]));
                                    eff_iter = r.as_ref();
                                    eff_pat = &elems[0];
                                    continue;
                                } else if expr_mentions_ident(&ma[0], name) {
                                    zip_siblings.push((&elems[0], r.as_ref()));
                                    eff_iter = &ma[0];
                                    eff_pat = &elems[1];
                                    continue;
                                }
                            }
                        }
                        _ => {}
                    }
                    break;
                }
                // Handle `for (word, (value, allowed)) in [(lo, lo_mask), (hi, hi_mask), ...].into_iter().enumerate()`
                // where `name` appears in a tuple element of an array literal iterated by the `for` loop.
                let arr_iter_base = match &eff_iter.kind {
                    ExprKind::MethodCall(__mc)
                        if let MethodCallExpr {
                            receiver,
                            method,
                            args,
                            ..
                        } = __mc.as_ref()
                            && args.is_empty()
                            && matches!(method.as_str(), "into_iter" | "iter" | "iter_mut") =>
                    {
                        receiver.as_ref()
                    }
                    _ => eff_iter,
                };
                if let ExprKind::Array(arr_elems) = &arr_iter_base.kind
                    && let PatKind::Tuple {
                        elems: pat_elems, ..
                    } = &eff_pat.kind
                    && !pat_elems.is_empty()
                {
                    for ael in arr_elems {
                        if let ExprKind::Tuple(tup_es) = &ael.kind
                            && tup_es.len() == pat_elems.len()
                            && let Some(slot_k) = tup_es.iter().position(|e| is_var_path(e, name))
                            && let PatKind::Ident {
                                name: bname,
                                subpat: None,
                                ..
                            } = &pat_elems[slot_k].kind
                            && bname != name
                        {
                            let mark = self.hint_env.len();
                            for (j, (ej, pj)) in tup_es.iter().zip(pat_elems.iter()).enumerate() {
                                if j != slot_k
                                    && let Some(jt) = self.quick_infer_expr_ty(ej)
                                {
                                    self.push_pat_hint_bindings(pj, jt, bname);
                                }
                            }
                            let res = self.scan_stmts_for_var_hint(
                                bname,
                                &body.stmts,
                                body.tail.as_deref(),
                                None,
                            );
                            self.hint_env.truncate(mark);
                            if let Some(t) = res {
                                return Some(t);
                            }
                        }
                    }
                }
                let iter_is_var = is_var_path(eff_iter, name);
                let iter_is_method = !iter_is_var
                    && matches!(
                        &eff_iter.kind,
                        ExprKind::MethodCall(__mc) if { let MethodCallExpr {
                            receiver,
                            method,
                            args,
                            ..
                        } = __mc.as_ref(); args.is_empty()
                            && matches!(method.as_str(), "iter" | "iter_mut" | "into_iter")
                            && (is_var_path(receiver, name)
                                || matches!(
                                    &receiver.kind,
                                    ExprKind::Index { base, index }
                                        if is_var_path(base, name)
                                            && matches!(index.kind, ExprKind::Range { .. })
                                )) });
                let iter_is_same_type_chunks = !iter_is_var
                    && !iter_is_method
                    && matches!(
                        &eff_iter.kind,
                        ExprKind::MethodCall(__mc) if { let MethodCallExpr {
                            receiver,
                            method,
                            args,
                            ..
                        } = __mc.as_ref(); args.is_empty()
                            && matches!(method.as_str(), "chunks" | "chunks_mut")
                            && is_var_path(receiver, name) });
                let iter_is_ref_var = !iter_is_var
                    && !iter_is_method
                    && !iter_is_same_type_chunks
                    && matches!(
                        &eff_iter.kind,
                        ExprKind::Unary {
                            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                            expr,
                        } if is_var_path(expr, name)
                            || matches!(
                                &expr.kind,
                                ExprKind::Index { base, index }
                                    if is_var_path(base, name)
                                        && matches!(index.kind, ExprKind::Range { .. })
                            )
                    );
                if iter_is_var
                    && let PatKind::Slice(__sl) = &eff_pat.kind
                    && let SlicePat {
                        prefix,
                        rest: None,
                        suffix,
                        ..
                    } = __sl.as_ref()
                    && !prefix.is_empty()
                    && suffix.is_empty()
                {
                    let mut elem_ty_opt: Option<TypeId> = None;
                    let mut elem_is_mut_ref = false;
                    for p in prefix {
                        if let PatKind::Ident {
                            name: bname,
                            subpat: None,
                            ..
                        } = &p.kind
                            && let Some(raw_ty) = {
                                let prev_tgid = self.hint_target_gid.take();
                                let prev_ps =
                                    core::mem::replace(&mut self.hint_prefer_slice, false);
                                let res = self.scan_stmts_for_var_hint(
                                    bname,
                                    &body.stmts,
                                    body.tail.as_deref(),
                                    None,
                                );
                                self.hint_target_gid = prev_tgid;
                                self.hint_prefer_slice = prev_ps;
                                res
                            }
                        {
                            let (et, is_mr) = match *self.sema.types.get(raw_ty) {
                                TypeKind::Ref { mutable, inner } => (inner, mutable),
                                _ => (raw_ty, false),
                            };
                            if !self.sema.types.is_unsized(et) {
                                elem_ty_opt = Some(et);
                                elem_is_mut_ref = is_mr;
                                break;
                            }
                        }
                    }
                    if let Some(et) = elem_ty_opt {
                        let arr_ty = self.sema.types.intern_array(et, prefix.len() as u64);
                        let sl_ty = self.sema.types.intern_slice(arr_ty);
                        return Some(self.sema.types.intern_ref(elem_is_mut_ref, sl_ty));
                    }
                }
                if iter_is_var || iter_is_method || iter_is_same_type_chunks || iter_is_ref_var {
                    let (bname_opt, pat_strips_ref) = match &eff_pat.kind {
                        PatKind::Ident {
                            name: bname,
                            subpat: None,
                            ..
                        } => (Some(bname.as_str()), false),
                        PatKind::Ref { inner, .. } => match &inner.kind {
                            PatKind::Ident {
                                name: bname,
                                subpat: None,
                                ..
                            } => (Some(bname.as_str()), true),
                            _ => (None, false),
                        },
                        _ => (None, false),
                    };
                    if let Some(bname) = bname_opt
                        && let Some(raw_ty) = {
                            let zip_mark = self.hint_env.len();
                            for &(sib_pat, sib_iter) in &zip_siblings {
                                if let Some(sib_ty) = self.infer_for_iter_elem_ty(sib_iter, false) {
                                    self.push_pat_hint_bindings(sib_pat, sib_ty, bname);
                                }
                            }
                            let prev_tgid = self.hint_target_gid.take();
                            let prev_ps = core::mem::replace(&mut self.hint_prefer_slice, false);
                            let res = self.scan_stmts_for_var_hint(
                                bname,
                                &body.stmts,
                                body.tail.as_deref(),
                                None,
                            );
                            self.hint_target_gid = prev_tgid;
                            self.hint_prefer_slice = prev_ps;
                            self.hint_env.truncate(zip_mark);
                            res
                        }
                    {
                        if iter_is_same_type_chunks {
                            return Some(raw_ty);
                        }
                        let elem_ty = if (iter_is_method || iter_is_ref_var) && !pat_strips_ref {
                            self.sema.types.deref_inner(raw_ty).unwrap_or(raw_ty)
                        } else {
                            raw_ty
                        };
                        if iter_is_var && pat_strips_ref {
                            let slice_ty = self.sema.types.intern_slice(elem_ty);
                            return Some(self.sema.types.intern_ref(false, slice_ty));
                        }
                        if !self.sema.types.is_unsized(elem_ty)
                            && self
                                .hint_target_gid
                                .is_some_and(|g| Some(g) == self.sema.core_vec_gid())
                            && let Some(vgid) = self.sema.core_vec_gid()
                            && let Ok(vt) = self.sema.instantiate_generic_type_mono(
                                vgid,
                                vec![MonoArg::Type(elem_ty)],
                                iter.span,
                            )
                        {
                            return Some(vt);
                        }
                        if iter_is_var
                            && !self.sema.types.is_unsized(elem_ty)
                            && let Some(rgid) = self.hint_target_gid
                            && matches!(
                                self.sema.generic_types[rgid.0 as usize].name.as_str(),
                                "Range" | "RangeInclusive" | "RangeFrom"
                            )
                            && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                                rgid,
                                vec![MonoArg::Type(elem_ty)],
                                iter.span,
                            )
                        {
                            return Some(rt);
                        }
                        if !self.sema.types.is_unsized(elem_ty)
                            && self.hint_target_gid.is_none()
                            && self.hint_prefer_slice
                        {
                            if iter_is_var
                                && let TypeKind::Ref { mutable, inner } =
                                    *self.sema.types.get(elem_ty)
                                && !self.sema.types.is_unsized(inner)
                            {
                                let sl = self.sema.types.intern_slice(inner);
                                return Some(self.sema.types.intern_ref(mutable, sl));
                            }
                            return Some(self.sema.types.intern_slice(elem_ty));
                        }
                    }
                }
                if let Some(t) = self.scan_expr_for_var_hint(name, iter) {
                    return Some(t);
                }
                if pat_binds_name(pat, name) {
                    return None;
                }
                let mark = self.hint_env.len();
                if let Some(et) = self.infer_for_iter_elem_ty(iter, false) {
                    self.push_pat_hint_bindings(pat, et, name);
                } else {
                    self.push_pat_shadow_none(pat, name);
                    if let PatKind::Tuple { elems, .. } = &pat.kind {
                        for ep in elems {
                            if let PatKind::Ident {
                                name: pname,
                                subpat: None,
                                ..
                            } = &ep.kind
                                && pname != name
                                && let Some(pt) = {
                                    let saved_tg = self.hint_target_gid.take();
                                    let r = self.scan_stmts_for_var_hint(
                                        pname,
                                        &body.stmts,
                                        body.tail.as_deref(),
                                        None,
                                    );
                                    self.hint_target_gid = saved_tg;
                                    r
                                }
                            {
                                self.hint_env.push((pname.clone(), Some(pt)));
                            }
                        }
                    }
                }
                let res =
                    self.scan_stmts_for_var_hint(name, &body.stmts, body.tail.as_deref(), None);
                self.hint_env.truncate(mark);
                res
            }
            ExprKind::Match { scrutinee, arms } => {
                self.scan_match_var_hint(name, expr, scrutinee, arms)
            }
            ExprKind::Call { callee, args } => self.scan_call_var_hint(name, callee, args),
            ExprKind::MethodCall(__mc) => {
                let MethodCallExpr {
                    receiver,
                    method,
                    ty_args,
                    args,
                    ..
                } = __mc.as_ref();
                self.scan_method_call_var_hint(name, expr, receiver, method, ty_args, args)
            }
            ExprKind::Tuple(es) => {
                for e in es {
                    if let Some(t) = self.scan_expr_for_var_hint(name, e) {
                        return Some(t);
                    }
                }
                None
            }
            ExprKind::Array(es) => {
                for e in es {
                    if let Some(t) = self.scan_expr_for_var_hint(name, e) {
                        return Some(t);
                    }
                }
                let peer_ty = es.iter().find_map(|e| {
                    if expr_mentions_ident(e, name) {
                        return None;
                    }
                    self.quick_infer_expr_ty(e).filter(|&pty| {
                        let inner = self.sema.types.deref_inner(pty).unwrap_or(pty);
                        inner != TY_UNIT
                            && !matches!(
                                self.sema.types.get(inner),
                                TypeKind::FnPtr(_) | TypeKind::DynTrait(_)
                            )
                    })
                });
                if let Some(pty) = peer_ty {
                    for e in es {
                        if let Some(t) = self.unwrap_var_use(e, name, pty) {
                            return Some(t);
                        }
                    }
                }
                None
            }
            ExprKind::FormatPrint(__fp) => {
                let FormatPrintExpr { args, .. } = __fp.as_ref();
                for a in args {
                    if let Some(t) = self.scan_expr_for_var_hint(name, a) {
                        return Some(t);
                    }
                }
                None
            }
            ExprKind::Panic(__pe) => {
                let PanicExpr { args, .. } = __pe.as_ref();
                for a in args {
                    if let Some(t) = self.scan_expr_for_var_hint(name, a) {
                        return Some(t);
                    }
                }
                None
            }
            ExprKind::FormatWrite(__fw) => {
                let FormatWriteExpr { target, args, .. } = __fw.as_ref();
                if let Some(t) = self.scan_expr_for_var_hint(name, target) {
                    return Some(t);
                }
                for a in args {
                    if let Some(t) = self.scan_expr_for_var_hint(name, a) {
                        return Some(t);
                    }
                }
                None
            }
            ExprKind::Let { scrutinee, .. } => self.scan_expr_for_var_hint(name, scrutinee),
            ExprKind::InlineAsm(__ia) => {
                let InlineAsmExpr { operands, .. } = __ia.as_ref();
                for op in operands {
                    match &op.kind {
                        AsmOperandKind::InOut {
                            in_expr,
                            output: output @ (AsmOutput::Place(_) | AsmOutput::Discarded),
                            ..
                        } => {
                            if let AsmOutput::Place(oe) = output
                                && is_var_path(oe, name)
                                && let Some(t) = self.quick_infer_expr_ty(in_expr)
                            {
                                return Some(t);
                            }
                            if let Some(t) = self.scan_expr_for_var_hint(name, in_expr) {
                                return Some(t);
                            }
                        }
                        AsmOperandKind::In { expr, .. }
                        | AsmOperandKind::InOut {
                            in_expr: expr,
                            output: AsmOutput::Same,
                            ..
                        } => {
                            if let Some(t) = self.scan_expr_for_var_hint(name, expr) {
                                return Some(t);
                            }
                        }
                        _ => {}
                    }
                }
                None
            }
            ExprKind::Break { value: Some(v), .. } => self.scan_expr_for_var_hint(name, v),
            ExprKind::Closure { params, body, .. } => {
                if params.iter().any(|p| pat_binds_name(&p.pat, name)) {
                    None
                } else {
                    let mark = self.hint_env.len();
                    let inner_sig = self.rpit_inner_fn_sig.take();
                    for (pi, cp) in params.iter().enumerate() {
                        if let Some(te) = &cp.ty
                            && !type_expr_has_infer(te)
                            && let Ok(pty) = self.sema.resolve_type(te, self.mod_id, self.self_ty)
                        {
                            self.push_pat_hint_bindings(&cp.pat, pty, name);
                        } else if let Some((ref ips, _)) = inner_sig
                            && ips.len() == params.len()
                        {
                            self.push_pat_hint_bindings(&cp.pat, ips[pi], name);
                        }
                    }
                    let saved_inf_ret = self.is_inferring_ret;
                    self.is_inferring_ret = true;
                    let res = self.scan_expr_for_var_hint(name, body);
                    self.is_inferring_ret = saved_inf_ret;
                    self.rpit_inner_fn_sig = inner_sig;
                    self.hint_env.truncate(mark);
                    res
                }
            }
            ExprKind::Range { start, end, .. } => {
                if let (Some(s), Some(e)) = (start, end) {
                    if let Some(et) = self.quick_infer_expr_ty(e)
                        && let Some(t) = self.unwrap_var_use(s, name, et)
                    {
                        return Some(t);
                    }
                    if let Some(st) = self.quick_infer_expr_ty(s)
                        && let Some(t) = self.unwrap_var_use(e, name, st)
                    {
                        return Some(t);
                    }
                }
                start
                    .as_deref()
                    .and_then(|s| self.scan_expr_for_var_hint(name, s))
                    .or_else(|| {
                        end.as_deref()
                            .and_then(|e| self.scan_expr_for_var_hint(name, e))
                    })
            }
            ExprKind::Index { base, index } => {
                if let ExprKind::Range { start, end, .. } = &index.kind {
                    if let Some(s) = start
                        && let Some(t) = self.unwrap_var_use(s, name, TY_USIZE)
                    {
                        return Some(t);
                    }
                    if let Some(e) = end
                        && let Some(t) = self.unwrap_var_use(e, name, TY_USIZE)
                    {
                        return Some(t);
                    }
                }
                let base_uses_usize_index = match self.quick_infer_expr_ty(base) {
                    None => true,
                    Some(bty) => {
                        let mut cur = bty;
                        for _ in 0..4 {
                            if let Some(inner) = self.sema.types.deref_inner(cur) {
                                cur = inner;
                            } else if let Some(bi) = self.sema.box_inner_ty(cur) {
                                cur = bi;
                            } else if let Some(ri) = self.sema.rc_inner_ty(cur) {
                                cur = ri;
                            } else if let Some(dt) = self.peek_deref_target_ty(cur)
                                && dt != cur
                            {
                                cur = dt;
                            } else {
                                break;
                            }
                        }
                        if matches!(
                            self.sema.types.get(cur),
                            TypeKind::Slice(_) | TypeKind::Array { .. }
                        ) || self.sema.vec_elem_ty(cur).is_some()
                        {
                            true
                        } else if let Some(idx_tid) = self.sema.core_trait_id("ops", "Index") {
                            if let ExprKind::Tuple(es) = &index.kind
                                && !es.is_empty()
                            {
                                let cands =
                                    self.infer_index_into_tuple_candidates(idx_tid, cur, es.len());
                                if cands.len() == 1
                                    && let TypeKind::Tuple(ftup) =
                                        self.sema.types.get(cands[0]).clone()
                                {
                                    for (e, &elem_ty) in es.iter().zip(ftup.elems.iter()) {
                                        if let Some(t) = self.unwrap_var_use(e, name, elem_ty) {
                                            return Some(t);
                                        }
                                    }
                                }
                            }
                            if let Some(key_ty) = self.infer_unique_index_key_ty(idx_tid, cur)
                                && let Some(t) = self.unwrap_var_use(index, name, key_ty)
                            {
                                return Some(t);
                            }
                            self.sema
                                .find_trait_impl_method_with_trait_args(
                                    cur,
                                    "index",
                                    Some(idx_tid),
                                    &[TY_USIZE],
                                )
                                .is_some()
                        } else {
                            false
                        }
                    }
                };
                if base_uses_usize_index && let Some(t) = self.unwrap_var_use(index, name, TY_USIZE)
                {
                    return Some(t);
                }
                self.scan_expr_for_var_hint(name, base)
                    .or_else(|| self.scan_expr_for_var_hint(name, index))
            }
            ExprKind::Async(__ae) => {
                let AsyncExpr { body, .. } = __ae.as_ref();
                self.scan_stmts_for_var_hint(name, &body.stmts, body.tail.as_deref(), None)
            }
            _ => None,
        }
    }
}
