//! Applying inferred binding hints (literals, ranges, partial containers) to `let` bindings.

use super::*;

impl<'a> BodyChecker<'a> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn apply_let_binding_hint(
        &mut self,
        name: &str,
        ie: &Expr,
        rem: &[Stmt],
        block: &Block,
        partial_ann: Option<&TypeExpr>,
        hint: Option<TypeId>,
        mut closure_sig_hint: ClosureSigHint,
        mut hint_ty: Option<TypeId>,
    ) -> (ClosureSigHint, Option<TypeId>) {
        if is_untyped_int_expr(ie) {
            let fits_int_lit = |t: TypeId| {
                if let ExprKind::IntLit {
                    value,
                    suffix: None,
                } = &ie.kind
                {
                    let v = value.get();
                    match t {
                        TY_U8 => v <= u8::MAX as u128,
                        TY_I8 => v <= 128,
                        TY_U16 => v <= u16::MAX as u128,
                        TY_I16 => v <= 32768,
                        TY_U32 => v <= u32::MAX as u128,
                        TY_I32 => v <= (i32::MAX as u128) + 1,
                        _ => true,
                    }
                } else {
                    true
                }
            };
            hint_ty = hint.filter(|&t| self.sema.types.is_int(t) && fits_int_lit(t));
        } else if is_untyped_float_expr(ie) {
            hint_ty = hint.filter(|&t| self.sema.types.is_float(t));
        } else if matches!(&ie.kind, ExprKind::Range { .. })
            || matches!(
                &ie.kind,
                ExprKind::MethodCall(__mc)
                    if { let MethodCallExpr { method, args, .. } = __mc.as_ref(); matches!(method.as_str(), "map_or" | "unwrap_or")
                        && args.first().is_some_and(|a| matches!(a.kind, ExprKind::Range { .. })) })
        {
            hint_ty = hint.filter(|&t| !self.sema.types.is_int(t));
        } else if let Some(ht) = hint
            && let ExprKind::ArrayRepeat { count, .. } = &ie.kind
            && let sl_ty = self.sema.types.deref_inner(ht).unwrap_or(ht)
            && let TypeKind::Slice(elem) = self.sema.types.get(sl_ty).clone()
            && !self.sema.types.is_unsized(elem)
            && let Ok((cv, _)) =
                self.sema
                    .eval_const_expr(count, Some(TY_USIZE), self.mod_id, self.self_ty)
            && let Some(n) = cv.as_i128()
            && n >= 0
        {
            hint_ty = Some(self.sema.types.intern_array(elem, n as u64));
        } else if let Some(ht) = hint
            && let sl_ty = self.sema.types.deref_inner(ht).unwrap_or(ht)
            && let TypeKind::Slice(elem) = self.sema.types.get(sl_ty).clone()
            && !self.sema.types.is_unsized(elem)
            && {
                fn is_vec_init_expr(e: &Expr) -> bool {
                    match &e.kind {
                        ExprKind::Block { block: vb, .. } => vb.tail.as_deref().is_some_and(|t| {
                            is_var_path(t, "__v")
                                || is_var_path(t, "__vec_lit")
                                || is_var_path(t, "__vec_buf")
                                || is_vec_init_expr(t)
                        }),
                        ExprKind::Call { callee, .. } => matches!(
                            &callee.kind,
                            ExprKind::Path { segs, args: __pa } if __pa.parent_ty_args().is_empty()
                                && __pa.ty_args().is_empty()
                                && segs.len() >= 2
                                && segs[segs.len() - 2] == "Vec"
                                && matches!(
                                    segs.last().map(String::as_str),
                                    Some("new" | "with_capacity")
                                )
                        ),
                        ExprKind::If {
                            then_blk,
                            else_expr,
                            ..
                        } => {
                            then_blk.tail.as_deref().is_some_and(is_vec_init_expr)
                                || else_expr.as_deref().is_some_and(is_vec_init_expr)
                        }
                        _ => false,
                    }
                }
                is_vec_init_expr(ie)
            }
            && let Some(vgid) = self.sema.core_vec_gid()
            && let Ok(vty) =
                self.sema
                    .instantiate_generic_type_mono(vgid, vec![MonoArg::Type(elem)], ie.span)
        {
            hint_ty = Some(vty);
        } else if let Some(ht) = hint
            && let Some(elem) = match self.sema.types.get(ht) {
                TypeKind::Slice(e) => Some(*e),
                _ => self.sema.mono_type_origin.get(&ht).and_then(|(og, oma)| {
                    (Some(*og) == self.sema.core_vec_gid())
                        .then(|| match oma.first() {
                            Some(MonoArg::Type(e)) => Some(*e),
                            _ => None,
                        })
                        .flatten()
                }),
            }
            && !self.sema.types.is_unsized(elem)
            && let Some((pa_gid, pa)) = partial_ann
                .and_then(|pt| {
                    if let TypeExprKind::Path { segs, args } = &pt.kind {
                        let g = self
                            .sema
                            .resolve_generic_type_path(segs, self.mod_id)
                            .map(|g| self.unwrap_generic_type_alias(g))?;
                        Some((g, args.as_slice()))
                    } else {
                        None
                    }
                })
                .or_else(|| {
                    if let ExprKind::Call { callee, .. } = &ie.kind
                        && let ExprKind::Path { segs, args: __pa } = &callee.kind
                        && segs.len() >= 2
                        && !__pa.parent_ty_args().is_empty()
                    {
                        let parent_ty_args = __pa.parent_ty_args();
                        let g = self
                            .sema
                            .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                            .map(|g| self.unwrap_generic_type_alias(g))?;
                        Some((g, parent_ty_args))
                    } else {
                        None
                    }
                })
            && pa.len() >= 2
            && matches!(&pa[0], GenericArg::Type(te) if type_expr_has_infer(te))
            && {
                let gs = &self.sema.generic_types[pa_gid.0 as usize].generics;
                gs.len() >= pa.len() && matches!(gs[0], GenericParam::Type(_))
            }
            && let Some(margs) = {
                let gs = self.sema.generic_types[pa_gid.0 as usize].generics.clone();
                let mut margs = Vec::with_capacity(gs.len());
                margs.push(MonoArg::Type(elem));
                let mut ok = true;
                for (ga, gp) in pa[1..].iter().zip(gs[1..].iter()) {
                    match gp {
                        GenericParam::Const(_) => {
                            let cval = match ga {
                                GenericArg::Const(ce) => self
                                    .sema
                                    .eval_const_expr(ce, Some(TY_USIZE), self.mod_id, self.self_ty)
                                    .ok()
                                    .and_then(|(cv, _)| cv.as_i128()),
                                GenericArg::Type(TypeExpr {
                                    kind:
                                        TypeExprKind::Path {
                                            segs: csegs,
                                            args: cargs,
                                        },
                                    ..
                                }) if cargs.is_empty() => self
                                    .sema
                                    .resolve_const_path(csegs, self.mod_id, self.self_ty)
                                    .and_then(|(cv, _)| cv.as_i128()),
                                _ => None,
                            };
                            if let Some(v) = cval {
                                margs.push(MonoArg::Const(v));
                            } else {
                                ok = false;
                                break;
                            }
                        }
                        GenericParam::Type(_) => {
                            if let GenericArg::Type(te) = ga
                                && !type_expr_has_infer(te)
                                && let Ok(t) = self.sema.resolve_type(te, self.mod_id, self.self_ty)
                            {
                                margs.push(MonoArg::Type(t));
                            } else {
                                ok = false;
                                break;
                            }
                        }
                    }
                }
                ok.then_some(margs)
            }
            && let Ok(avty) = self
                .sema
                .instantiate_generic_type_mono(pa_gid, margs, ie.span)
        {
            hint_ty = Some(avty);
        } else if let Some(ht) = hint
            && let TypeKind::Slice(elem) = self.sema.types.get(ht).clone()
            && !self.sema.types.is_unsized(elem)
            && let Some(arr_len) = {
                let mut arr_expr_len = |ae: &Expr| -> Option<u64> {
                    match &ae.kind {
                        ExprKind::Array(es) => Some(es.len() as u64),
                        ExprKind::ArrayRepeat { count, .. } => self
                            .sema
                            .eval_const_expr(count, Some(TY_USIZE), self.mod_id, self.self_ty)
                            .ok()
                            .and_then(|(cv, _)| cv.as_i128())
                            .filter(|&n| n >= 0)
                            .map(|n| n as u64),
                        _ => None,
                    }
                };
                match &ie.kind {
                    ExprKind::Match { arms, .. } => arms.iter().find_map(|a| arr_expr_len(&a.body)),
                    ExprKind::If {
                        then_blk,
                        else_expr,
                        ..
                    } => then_blk
                        .tail
                        .as_deref()
                        .and_then(&mut arr_expr_len)
                        .or_else(|| else_expr.as_deref().and_then(&mut arr_expr_len)),
                    _ => arr_expr_len(ie),
                }
            }
        {
            hint_ty = Some(self.sema.types.intern_array(elem, arr_len));
        } else if let Some(ht) = hint
            && let TypeKind::Slice(elem) = self.sema.types.get(ht).clone()
            && !self.sema.types.is_unsized(elem)
            && let ExprKind::MethodCall(__mc) = &ie.kind
            && let MethodCallExpr {
                receiver: arr_recv,
                method: rm,
                args: rargs,
                ..
            } = __mc.as_ref()
            && rm == "map"
            && rargs.len() == 1
            && let Some(n) = match &arr_recv.kind {
                ExprKind::Array(es) => Some(es.len() as u64),
                ExprKind::ArrayRepeat { count, .. } => self
                    .sema
                    .eval_const_expr(count, Some(TY_USIZE), self.mod_id, self.self_ty)
                    .ok()
                    .and_then(|(cv, _)| cv.as_i128())
                    .filter(|&n| n >= 0)
                    .map(|n| n as u64),
                _ => None,
            }
        {
            hint_ty = Some(self.sema.types.intern_array(elem, n));
        } else if let Some(ht) = hint
            && let TypeKind::Slice(elem) = self.sema.types.get(ht).clone()
            && !self.sema.types.is_unsized(elem)
            && let Some(pt) = partial_ann
            && let TypeExprKind::Path { segs, args: pa } = &pt.kind
            && pa.len() == 1
            && matches!(&pa[0], GenericArg::Type(te) if type_expr_has_infer(te))
            && let Some(vgid) = self.sema.core_vec_gid()
            && self
                .sema
                .resolve_generic_type_path(segs, self.mod_id)
                .is_some_and(|g| self.unwrap_generic_type_alias(g) == vgid)
            && let Ok(vty) =
                self.sema
                    .instantiate_generic_type_mono(vgid, vec![MonoArg::Type(elem)], ie.span)
        {
            hint_ty = Some(vty);
        } else if let Some(ht) = hint
            && let Some(elem) = match self.sema.types.get(ht) {
                TypeKind::Slice(e) => Some(*e),
                _ => self.sema.mono_type_origin.get(&ht).and_then(|(og, oma)| {
                    (Some(*og) == self.sema.core_vec_gid())
                        .then(|| match oma.first() {
                            Some(MonoArg::Type(e)) => Some(*e),
                            _ => None,
                        })
                        .flatten()
                }),
            }
            && !self.sema.types.is_unsized(elem)
            && let Some((pa_gid, pa)) = partial_ann
                .and_then(|pt| {
                    if let TypeExprKind::Path { segs, args } = &pt.kind {
                        let g = self
                            .sema
                            .resolve_generic_type_path(segs, self.mod_id)
                            .map(|g| self.unwrap_generic_type_alias(g))?;
                        Some((g, args.as_slice()))
                    } else {
                        None
                    }
                })
                .or_else(|| {
                    if let ExprKind::Call { callee, .. } = &ie.kind
                        && let ExprKind::Path { segs, args: __pa } = &callee.kind
                        && segs.len() >= 2
                        && !__pa.parent_ty_args().is_empty()
                    {
                        let parent_ty_args = __pa.parent_ty_args();
                        let g = self
                            .sema
                            .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                            .map(|g| self.unwrap_generic_type_alias(g))?;
                        Some((g, parent_ty_args))
                    } else {
                        None
                    }
                })
            && pa.len() >= 2
            && matches!(&pa[0], GenericArg::Type(te) if type_expr_has_infer(te))
            && {
                let gs = &self.sema.generic_types[pa_gid.0 as usize].generics;
                gs.len() >= pa.len() && matches!(gs[0], GenericParam::Type(_))
            }
            && let Some(margs) = {
                let gs = self.sema.generic_types[pa_gid.0 as usize].generics.clone();
                let mut margs = Vec::with_capacity(gs.len());
                margs.push(MonoArg::Type(elem));
                let mut ok = true;
                for (ga, gp) in pa[1..].iter().zip(gs[1..].iter()) {
                    match gp {
                        GenericParam::Const(_) => {
                            let cval = match ga {
                                GenericArg::Const(ce) => self
                                    .sema
                                    .eval_const_expr(ce, Some(TY_USIZE), self.mod_id, self.self_ty)
                                    .ok()
                                    .and_then(|(cv, _)| cv.as_i128()),
                                GenericArg::Type(TypeExpr {
                                    kind:
                                        TypeExprKind::Path {
                                            segs: csegs,
                                            args: cargs,
                                        },
                                    ..
                                }) if cargs.is_empty() => self
                                    .sema
                                    .resolve_const_path(csegs, self.mod_id, self.self_ty)
                                    .and_then(|(cv, _)| cv.as_i128()),
                                _ => None,
                            };
                            if let Some(v) = cval {
                                margs.push(MonoArg::Const(v));
                            } else {
                                ok = false;
                                break;
                            }
                        }
                        GenericParam::Type(_) => {
                            if let GenericArg::Type(te) = ga
                                && !type_expr_has_infer(te)
                                && let Ok(t) = self.sema.resolve_type(te, self.mod_id, self.self_ty)
                            {
                                margs.push(MonoArg::Type(t));
                            } else {
                                ok = false;
                                break;
                            }
                        }
                    }
                }
                ok.then_some(margs)
            }
            && let Ok(avty) = self
                .sema
                .instantiate_generic_type_mono(pa_gid, margs, ie.span)
        {
            hint_ty = Some(avty);
        } else if let Some(ht) = hint
            && let TypeKind::Slice(elem) = self.sema.types.get(ht).clone()
            && !self.sema.types.is_unsized(elem)
            && let ExprKind::Call { callee, .. } = &ie.kind
            && let ExprKind::Path { segs, .. } = &callee.kind
            && let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id)
            && let Some(box_gid) = self.sema.core_box_gid()
            && let Some(ret_te) = self.sema.generic_fns[gfid.0 as usize].decl.ret.clone()
            && let tpl_mod = self.sema.generic_fns[gfid.0 as usize].mod_id
            && let TypeExprKind::Path {
                segs: rsegs,
                args: rargs,
            } = &ret_te.kind
            && rargs.len() == 1
            && matches!(
                &rargs[0],
                GenericArg::Type(TypeExpr {
                    kind: TypeExprKind::Slice(_),
                    ..
                })
            )
            && self
                .sema
                .resolve_generic_type_path(rsegs, tpl_mod)
                .is_some_and(|g| self.unwrap_generic_type_alias(g) == box_gid)
            && let Ok(bty) =
                self.sema
                    .instantiate_generic_type_mono(box_gid, vec![MonoArg::Type(ht)], ie.span)
        {
            hint_ty = Some(bty);
        } else if let Some(ht) = hint
            && let TypeKind::Slice(elem) = self.sema.types.get(ht).clone()
            && !self.sema.types.is_unsized(elem)
            && let ExprKind::MethodCall(__mc) = &ie.kind
            && let MethodCallExpr {
                receiver, method, ..
            } = __mc.as_ref()
            && let Some(rty_raw) = self.quick_infer_expr_ty(receiver)
            && let rty = self.sema.types.deref_inner(rty_raw).unwrap_or(rty_raw)
            && let Some((_, _, fdecl, _, _, _)) = self.sema.find_generic_impl_method(rty, method)
            && let Some(ret_te) = &fdecl.ret
            && let TypeExprKind::Ref { mutable, inner } = &ret_te.kind
            && matches!(inner.kind, TypeExprKind::Slice(_))
        {
            hint_ty = Some(self.sema.types.intern_ref(*mutable, ht));
        } else if let Some(ht) = hint
            && let TypeKind::Slice(elem) = self.sema.types.get(ht).clone()
            && !self.sema.types.is_unsized(elem)
            && let Some(is_mut) = {
                let mut cur = ie;
                while let ExprKind::Block { block, .. } = &cur.kind {
                    if let Some(t) = block.tail.as_deref() {
                        cur = t;
                    } else {
                        break;
                    }
                }
                if let ExprKind::Call { callee, .. } = &cur.kind
                    && let ExprKind::Path { segs, .. } = &callee.kind
                {
                    match segs.last().map(String::as_str) {
                        Some("from_raw_parts") => Some(false),
                        Some("from_raw_parts_mut") => Some(true),
                        _ => None,
                    }
                } else {
                    None
                }
            }
        {
            hint_ty = Some(self.sema.types.intern_ref(is_mut, ht));
        } else if let Some(ht) = hint
            && let TypeKind::DynTrait(dt) = self.sema.types.get(ht).clone()
            && dt.name == "Future"
            && let Some(&(_, out_ty)) = dt.assoc_bindings.iter().find(|(k, _)| k == "Output")
            && matches!(
                &ie.kind,
                ExprKind::MethodCall(__mc)
                    if { let MethodCallExpr { method, args, .. } = __mc.as_ref(); method == "map" && args.len() == 1 })
        {
            if closure_sig_hint.is_none() {
                closure_sig_hint = Some((Vec::new(), Some(out_ty)));
            }
        } else if hint_ty.is_none()
            && let ExprKind::MethodCall(__mc) = &ie.kind
            && let MethodCallExpr {
                receiver: inner_recv,
                ..
            } = __mc.as_ref()
            && self.expr_has_unbound_generic_ret(ie)
            && let Some(inner_ty) = self.quick_infer_expr_ty(inner_recv)
            && hint.is_none_or(|ht| {
                self.sema.types.is_unsized(ht)
                    || self.sema.mono_type_origin.get(&ht).map(|(g, _)| *g)
                        != self.sema.mono_type_origin.get(&inner_ty).map(|(g, _)| *g)
            })
            && let Some(ptr_hint) = {
                // Propagate `Invariants<Alignment = ..., Validity = ...>`
                // from a subsequent `ptr.as_ref()` / `ptr.as_mut()` call
                // back onto `let ptr = ptr.recall_validity();`.
                fn find_direct_method_on_var<'a>(
                    var: &str,
                    stmts: &'a [Stmt],
                    tail: Option<&'a Expr>,
                ) -> Option<&'a str> {
                    fn scan_e<'a>(var: &str, e: &'a Expr) -> Option<&'a str> {
                        match &e.kind {
                            ExprKind::MethodCall(__mc) => {
                                let MethodCallExpr {
                                    receiver,
                                    method,
                                    args,
                                    ..
                                } = __mc.as_ref();
                                if is_var_path(receiver, var) {
                                    return Some(method.as_str());
                                }
                                scan_e(var, receiver)
                                    .or_else(|| args.iter().find_map(|a| scan_e(var, a)))
                            }
                            ExprKind::Block { block, .. } => {
                                find_direct_method_on_var(var, &block.stmts, block.tail.as_deref())
                            }
                            ExprKind::Try(inner) | ExprKind::Unary { expr: inner, .. } => {
                                scan_e(var, inner)
                            }
                            ExprKind::Call { args, .. } => args.iter().find_map(|a| scan_e(var, a)),
                            _ => None,
                        }
                    }
                    for s in stmts {
                        match &s.kind {
                            StmtKind::Expr { expr, .. } => {
                                if let Some(m) = scan_e(var, expr) {
                                    return Some(m);
                                }
                            }
                            StmtKind::Let(__ls) => {
                                let LetStmt { pat, init, .. } = __ls.as_ref();
                                if let Some(ie) = init
                                    && let Some(m) = scan_e(var, ie)
                                {
                                    return Some(m);
                                }
                                if ast_util::pat_binds_name(pat, var) {
                                    return None;
                                }
                            }
                            StmtKind::Item(_) => {}
                        }
                    }
                    tail.and_then(|t| scan_e(var, t))
                }
                find_direct_method_on_var(name, rem, block.tail.as_deref())
                    .and_then(|m| self.infer_invariants_ptr_hint(inner_ty, m, ie.span))
            }
        {
            hint_ty = Some(ptr_hint);
        } else if hint_ty.is_none()
            && hint.is_none()
            && matches!(ie.kind, ExprKind::MethodCall(_))
            && self.expr_has_unbound_generic_ret(ie)
            && let Some(ok_for_hint) = {
                let scan_ok_iflet = |this: &mut Self, e: &Expr| {
                    let ExprKind::IfLet(__il) = &e.kind else {
                        return None;
                    };
                    let IfLetExpr {
                        pat: ipat,
                        scrutinee: isc,
                        then_blk,
                        ..
                    } = __il.as_ref();
                    if !ast_util::is_var_path(isc.as_ref(), name) {
                        return None;
                    }
                    let PatKind::TupleStruct(__ts) = &ipat.kind else {
                        return None;
                    };
                    let TupleStructPat {
                        path: ipath,
                        elems: ielems,
                        ..
                    } = __ts.as_ref();
                    if ipath.last().map(String::as_str) != Some("Ok") || ielems.len() != 1 {
                        return None;
                    }
                    let PatKind::Ident {
                        name: bname,
                        subpat: None,
                        ..
                    } = &ielems[0].kind
                    else {
                        return None;
                    };
                    this.infer_generic_slice_method_ret_from_for_body(
                        ie,
                        bname,
                        &then_blk.stmts,
                        then_blk.tail.as_deref(),
                    )
                };
                rem.iter()
                    .find_map(|st| {
                        let StmtKind::Expr { expr: e, .. } = &st.kind else {
                            return None;
                        };
                        scan_ok_iflet(self, e)
                    })
                    .or_else(|| block.tail.as_deref().and_then(|t| scan_ok_iflet(self, t)))
            }
        {
            hint_ty = Some(ok_for_hint);
        } else if let Some(ht) = hint
            && (!self.sema.types.is_unsized(ht)
                || (matches!(self.sema.types.get(ht), TypeKind::Slice(_))
                    && matches!(ie.kind, ExprKind::Array(_) | ExprKind::ArrayRepeat { .. })))
        {
            let is_fn_ptr_hint = matches!(self.sema.types.get(ht), TypeKind::FnPtr(_))
                || self.sema.mono_type_origin.get(&ht).is_some_and(|(og, ma)| {
                    Some(*og) == self.sema.core_option_gid()
                        && matches!(
                            ma.first(),
                            Some(MonoArg::Type(it))
                                if matches!(self.sema.types.get(*it), TypeKind::FnPtr(_))
                        )
                });
            let init_has_closure = {
                fn has_cl(e: &Expr) -> bool {
                    match &e.kind {
                        ExprKind::Closure { .. } => true,
                        ExprKind::Call { args, .. } => args.iter().any(has_cl),
                        ExprKind::Block { block, .. } => block.tail.as_deref().is_some_and(has_cl),
                        ExprKind::If {
                            then_blk,
                            else_expr,
                            ..
                        } => {
                            then_blk.tail.as_deref().is_some_and(has_cl)
                                || else_expr.as_deref().is_some_and(has_cl)
                        }
                        ExprKind::IfLet(__il) => {
                            let IfLetExpr {
                                then_blk,
                                else_expr,
                                ..
                            } = __il.as_ref();
                            then_blk.tail.as_deref().is_some_and(has_cl)
                                || else_expr.as_deref().is_some_and(has_cl)
                        }
                        ExprKind::Match { arms, .. } => arms.iter().any(|a| has_cl(&a.body)),
                        _ => false,
                    }
                }
                has_cl(ie)
            };
            if is_fn_ptr_hint && init_has_closure {
                // Do not force `fn(...)` / `Option<fn(...)>` onto a closure
                // initializer that may capture environment variables.
            } else {
                let mut ref_muts = Vec::new();
                let mut cur = ie;
                while let ExprKind::Unary {
                    op: op @ (UnaryOp::AddrOf | UnaryOp::AddrOfMut),
                    expr,
                } = &cur.kind
                {
                    ref_muts.push(*op == UnaryOp::AddrOfMut);
                    cur = expr;
                }
                if ref_muts.is_empty()
                    && !matches!(
                        self.sema.types.get(ht),
                        TypeKind::Ref { .. } | TypeKind::Ptr { .. }
                    )
                {
                    fn arm_addr_of_mut(e: &Expr) -> Option<bool> {
                        match &e.kind {
                            ExprKind::Unary {
                                op: op @ (UnaryOp::AddrOf | UnaryOp::AddrOfMut),
                                ..
                            } => Some(*op == UnaryOp::AddrOfMut),
                            ExprKind::Block { block, .. } => {
                                block.tail.as_deref().and_then(arm_addr_of_mut)
                            }
                            _ => None,
                        }
                    }
                    let branch_ref_mut = match &ie.kind {
                        ExprKind::Match { arms, .. } => {
                            arms.iter().find_map(|a| arm_addr_of_mut(&a.body))
                        }
                        ExprKind::If {
                            then_blk,
                            else_expr,
                            ..
                        } => then_blk
                            .tail
                            .as_deref()
                            .and_then(arm_addr_of_mut)
                            .or_else(|| else_expr.as_deref().and_then(arm_addr_of_mut)),
                        ExprKind::IfLet(__il) => {
                            let IfLetExpr {
                                then_blk,
                                else_expr,
                                ..
                            } = __il.as_ref();
                            then_blk
                                .tail
                                .as_deref()
                                .and_then(arm_addr_of_mut)
                                .or_else(|| else_expr.as_deref().and_then(arm_addr_of_mut))
                        }
                        _ => None,
                    };
                    if let Some(is_mut) = branch_ref_mut {
                        ref_muts.push(is_mut);
                    }
                }
                if !ref_muts.is_empty() {
                    let mut h_refs = 0usize;
                    let mut h_cur = ht;
                    while let TypeKind::Ref { inner, .. } = self.sema.types.get(h_cur).clone() {
                        h_refs += 1;
                        h_cur = inner;
                    }
                    if let Some(elem) = match self.sema.types.get(h_cur) {
                        TypeKind::Slice(e) => Some(*e),
                        _ => self.sema.vec_elem_ty(h_cur),
                    } && let ExprKind::Array(es) = &cur.kind
                    {
                        let mut wrapped = self.sema.types.intern_array(elem, es.len() as u64);
                        for &m in ref_muts.iter().rev() {
                            wrapped = self.sema.types.intern_ref(m, wrapped);
                        }
                        hint_ty = Some(wrapped);
                    } else if ref_muts.len() >= h_refs {
                        let mut wrapped = h_cur;
                        for &m in ref_muts.iter().rev() {
                            wrapped = self.sema.types.intern_ref(m, wrapped);
                        }
                        hint_ty = Some(wrapped);
                    } else {
                        let mut wrapped = ht;
                        for &m in ref_muts.iter().rev().skip(h_refs) {
                            wrapped = self.sema.types.intern_ref(m, wrapped);
                        }
                        hint_ty = Some(wrapped);
                    }
                } else if let ExprKind::Call { callee, args } = &ie.kind
                    && args.is_empty()
                    && let ExprKind::Path { segs, .. } = &callee.kind
                    && matches!(segs.last().map(String::as_str), Some("null" | "null_mut"))
                    && let TypeKind::Ref { inner, .. } = self.sema.types.get(ht).clone()
                {
                    let is_mut = segs.last().map(String::as_str) == Some("null_mut");
                    hint_ty = Some(self.sema.types.intern_ptr(is_mut, inner));
                } else if let ExprKind::Call { callee, args } = &ie.kind
                    && args.len() == 1
                    && let ExprKind::Path { segs, .. } = &callee.kind
                    && segs.len() >= 2
                    && segs[segs.len() - 2] == "ManuallyDrop"
                    && segs.last().map(String::as_str) == Some("new")
                {
                    if (expr_needs_inference_hint(&args[0])
                        || self.quick_infer_expr_ty(&args[0]).is_none())
                        && !self.sema.mono_type_origin.get(&ht).is_some_and(|(gid, _)| {
                            self.sema.generic_types[gid.0 as usize].name == "ManuallyDrop"
                        })
                        && let Some(md_gid) = self.sema.resolve_generic_type_path(
                            &[
                                String::new(),
                                String::from("core"),
                                String::from("mem"),
                                String::from("ManuallyDrop"),
                            ],
                            self.mod_id,
                        )
                        && let Ok(md_ty) = self.sema.instantiate_generic_type_mono(
                            md_gid,
                            vec![MonoArg::Type(ht)],
                            ie.span,
                        )
                    {
                        hint_ty = Some(md_ty);
                    } else if self.sema.mono_type_origin.get(&ht).is_some_and(|(gid, _)| {
                        self.sema.generic_types[gid.0 as usize].name == "ManuallyDrop"
                    }) {
                        hint_ty = Some(ht);
                    }
                } else if let TypeKind::Slice(_) = self.sema.types.get(ht)
                    && matches!(ie.kind, ExprKind::Array(_) | ExprKind::ArrayRepeat { .. })
                {
                    fn slice_to_nested_array(
                        this: &mut BodyChecker<'_>,
                        t: TypeId,
                        e: &Expr,
                    ) -> Option<TypeId> {
                        let TypeKind::Slice(elem) = this.sema.types.get(t).clone() else {
                            return (!this.sema.types.is_unsized(t)).then_some(t);
                        };
                        match &e.kind {
                            ExprKind::Array(es) => {
                                let inner =
                                    if matches!(this.sema.types.get(elem), TypeKind::Slice(_)) {
                                        slice_to_nested_array(this, elem, es.first()?)?
                                    } else if !this.sema.types.is_unsized(elem) {
                                        elem
                                    } else {
                                        return None;
                                    };
                                Some(this.sema.types.intern_array(inner, es.len() as u64))
                            }
                            ExprKind::ArrayRepeat { value, count } => {
                                let (cv, _) = this
                                    .sema
                                    .eval_const_expr(
                                        count,
                                        Some(TY_USIZE),
                                        this.mod_id,
                                        this.self_ty,
                                    )
                                    .ok()?;
                                let n = cv.as_i128()?;
                                if n < 0 {
                                    return None;
                                }
                                let inner =
                                    if matches!(this.sema.types.get(elem), TypeKind::Slice(_)) {
                                        slice_to_nested_array(this, elem, value)?
                                    } else if !this.sema.types.is_unsized(elem) {
                                        elem
                                    } else {
                                        return None;
                                    };
                                Some(this.sema.types.intern_array(inner, n as u64))
                            }
                            _ => None,
                        }
                    }
                    hint_ty = slice_to_nested_array(self, ht, ie);
                } else if !self.sema.types.is_unsized(ht) {
                    // Avoid propagating a loose `&unsized` hint (e.g. `&Path`
                    // from `AsRef<Path>`) into an `if` whose one branch is already
                    // concrete while the other uses `.into()` (like `"/".into()`).
                    let skip_loose_ref_if = matches!(
                        self.sema.types.get(ht),
                        TypeKind::Ref { mutable: false, inner }
                            if self.sema.types.is_unsized(*inner)
                    ) && match &ie.kind {
                        ExprKind::If {
                            then_blk,
                            else_expr: Some(ee),
                            ..
                        } => {
                            let then_concrete = then_blk.tail.as_deref().is_some_and(|t| {
                                !expr_needs_inference_hint(t)
                                    && !self.expr_has_unbound_generic_ret(t)
                                    && !ast_util::is_untyped_num_lit(t)
                                    && !ast_util::is_bare_none_path(t)
                            });
                            let else_concrete = !expr_needs_inference_hint(ee)
                                && !self.expr_has_unbound_generic_ret(ee)
                                && !ast_util::is_untyped_num_lit(ee)
                                && !ast_util::is_bare_none_path(ee);
                            then_concrete != else_concrete
                        }
                        _ => false,
                    };
                    if !skip_loose_ref_if {
                        hint_ty = Some(ht);
                    }
                }
            }
        }

        (closure_sig_hint, hint_ty)
    }
}
