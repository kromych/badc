//! Match-expression forward variable-hint scanning.

use super::*;

impl<'a> BodyChecker<'a> {
    pub(super) fn scan_match_var_hint(
        &mut self,
        name: &str,
        expr: &Expr,
        scrutinee: &Expr,
        arms: &[MatchArm],
    ) -> Option<TypeId> {
        fn infer_pat_lit_ty(
            sema: &mut crate::rust::sema::Sema,
            mod_id: usize,
            self_ty: Option<TypeId>,
            pat: &Pat,
        ) -> Option<TypeId> {
            match &pat.kind {
                PatKind::Path(p, _) => sema
                    .resolve_enum_variant_path(p, mod_id, self_ty)
                    .map(|(et, _)| et)
                    .or_else(|| sema.resolve_type_path(p, mod_id, self_ty))
                    .or_else(|| sema.resolve_const_path(p, mod_id, self_ty).map(|(_, t)| t)),
                PatKind::TupleStruct(__ts) => {
                    let TupleStructPat { path: p, elems, .. } = __ts.as_ref();
                    if p.last().map(String::as_str) == Some("Some")
                        && elems.len() == 1
                        && let Some(inner_ty) = infer_pat_lit_ty(sema, mod_id, self_ty, &elems[0])
                        && let Some(opt_gid) = sema.core_option_gid()
                        && let Ok(ot) = sema.instantiate_generic_type_mono(
                            opt_gid,
                            vec![MonoArg::Type(inner_ty)],
                            pat.span,
                        )
                    {
                        Some(ot)
                    } else {
                        sema.resolve_enum_variant_path(p, mod_id, self_ty)
                            .map(|(et, _)| et)
                            .or_else(|| sema.resolve_type_path(p, mod_id, self_ty))
                    }
                }
                PatKind::Struct(__sp) => {
                    let StructPat { path: p, .. } = __sp.as_ref();
                    sema.resolve_enum_variant_path(p, mod_id, self_ty)
                        .map(|(et, _)| et)
                        .or_else(|| sema.resolve_type_path(p, mod_id, self_ty))
                }
                PatKind::Lit(lp) => match lp.as_ref() {
                    LitPat::Byte(_) => Some(TY_U8),
                    LitPat::Char(_) => Some(TY_CHAR),
                    LitPat::Str(_) => Some(TY_STR_REF),
                    LitPat::Bool(_) => Some(TY_BOOL),
                    LitPat::Int {
                        suffix: Some(suf), ..
                    } => Some(sema.int_suffix_to_type(*suf)),
                    _ => None,
                },
                PatKind::Range { lo, hi, .. } => {
                    let from_e = |e: &Expr| match &e.kind {
                        ExprKind::ByteLit(_) => Some(TY_U8),
                        ExprKind::CharLit(_) => Some(TY_CHAR),
                        ExprKind::IntLit {
                            suffix: Some(suf), ..
                        } => Some(sema.int_suffix_to_type(*suf)),
                        _ => None,
                    };
                    lo.as_deref()
                        .and_then(from_e)
                        .or_else(|| hi.as_deref().and_then(from_e))
                }
                PatKind::Or(ps) => ps
                    .iter()
                    .find_map(|p| infer_pat_lit_ty(sema, mod_id, self_ty, p)),
                PatKind::Ref { inner, mutable } => {
                    let it = infer_pat_lit_ty(sema, mod_id, self_ty, inner)?;
                    Some(sema.types.intern_ref(*mutable, it))
                }
                _ => None,
            }
        }
        if let ExprKind::Unary {
            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
            expr: ref_inner,
        } = &scrutinee.kind
            && is_var_path(ref_inner, name)
        {
            for arm in arms {
                if let PatKind::Ident {
                    name: bname,
                    subpat: Some(_),
                    ..
                } = &arm.pat.kind
                    && let Some(t) = self.scan_expr_for_var_hint(bname, &arm.body)
                {
                    return Some(t);
                }
            }
        }
        if is_var_path(scrutinee, name) {
            fn expr_derefs_var(e: &Expr, v: &str) -> bool {
                match &e.kind {
                    ExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: inner,
                    } if is_var_path(inner, v) => true,
                    ExprKind::Unary { expr: inner, .. }
                    | ExprKind::Cast { expr: inner, .. }
                    | ExprKind::Field { base: inner, .. }
                    | ExprKind::Try(inner)
                    | ExprKind::Let {
                        scrutinee: inner, ..
                    } => expr_derefs_var(inner, v),
                    ExprKind::Binary { lhs, rhs, .. }
                    | ExprKind::Assign { lhs, rhs }
                    | ExprKind::CompoundAssign { lhs, rhs, .. }
                    | ExprKind::Index {
                        base: lhs,
                        index: rhs,
                    } => expr_derefs_var(lhs, v) || expr_derefs_var(rhs, v),
                    ExprKind::Call { callee, args } => {
                        expr_derefs_var(callee, v) || args.iter().any(|a| expr_derefs_var(a, v))
                    }
                    ExprKind::MethodCall(__mc) => {
                        let MethodCallExpr { receiver, args, .. } = __mc.as_ref();
                        expr_derefs_var(receiver, v) || args.iter().any(|a| expr_derefs_var(a, v))
                    }
                    ExprKind::Tuple(es) | ExprKind::Array(es) => {
                        es.iter().any(|x| expr_derefs_var(x, v))
                    }
                    ExprKind::StructLit(__sl) => {
                        let StructLitExpr { fields, base, .. } = __sl.as_ref();
                        fields.iter().any(|(_, fv)| expr_derefs_var(fv, v))
                            || base.as_deref().is_some_and(|b| expr_derefs_var(b, v))
                    }
                    ExprKind::Block { block, .. } | ExprKind::Loop { body: block, .. } => {
                        block.stmts.iter().any(|s| match &s.kind {
                            StmtKind::Let(__ls)
                                if let LetStmt { init: Some(ie), .. } = __ls.as_ref() =>
                            {
                                expr_derefs_var(ie, v)
                            }
                            StmtKind::Expr { expr, .. } => expr_derefs_var(expr, v),
                            _ => false,
                        }) || block.tail.as_deref().is_some_and(|t| expr_derefs_var(t, v))
                    }
                    ExprKind::If {
                        cond,
                        then_blk,
                        else_expr,
                    } => {
                        expr_derefs_var(cond, v)
                            || then_blk.stmts.iter().any(|s| match &s.kind {
                                StmtKind::Let(__ls)
                                    if let LetStmt { init: Some(ie), .. } = __ls.as_ref() =>
                                {
                                    expr_derefs_var(ie, v)
                                }
                                StmtKind::Expr { expr, .. } => expr_derefs_var(expr, v),
                                _ => false,
                            })
                            || then_blk
                                .tail
                                .as_deref()
                                .is_some_and(|t| expr_derefs_var(t, v))
                            || else_expr
                                .as_deref()
                                .is_some_and(|ee| expr_derefs_var(ee, v))
                    }
                    ExprKind::Match { scrutinee, arms } => {
                        expr_derefs_var(scrutinee, v)
                            || arms.iter().any(|a| expr_derefs_var(&a.body, v))
                    }
                    _ => false,
                }
            }
            for arm in arms {
                if let Some(ty) = infer_pat_lit_ty(self.sema, self.mod_id, self.self_ty, &arm.pat) {
                    if let TypeKind::Enum(et) = self.sema.types.get(ty).clone() {
                        let matched_by_ref = arms.iter().any(|a| match &a.pat.kind {
                            PatKind::Struct(__sp) => {
                                let StructPat { path, fields, .. } = __sp.as_ref();
                                let Some(vname) = path.last() else {
                                    return false;
                                };
                                let Some(v) = et.variants.iter().find(|v| v.name == *vname) else {
                                    return false;
                                };
                                fields.iter().any(|fp| {
                                    let Some(vf) = v.fields.iter().find(|f| f.name == fp.name)
                                    else {
                                        return false;
                                    };
                                    !matches!(
                                        self.sema.types.get(vf.ty),
                                        TypeKind::Ref { .. } | TypeKind::Ptr { .. }
                                    ) && matches!(
                                        &fp.pat.kind,
                                        PatKind::Ident {
                                            name: bn,
                                            by_ref: false,
                                            subpat: None,
                                            ..
                                        } if expr_derefs_var(&a.body, bn)
                                    )
                                })
                            }
                            PatKind::TupleStruct(__ts) => {
                                let TupleStructPat { path, elems, .. } = __ts.as_ref();
                                let Some(vname) = path.last() else {
                                    return false;
                                };
                                let Some(v) = et.variants.iter().find(|v| v.name == *vname) else {
                                    return false;
                                };
                                elems.iter().zip(v.fields.iter()).any(|(ep, vf)| {
                                    !matches!(
                                        self.sema.types.get(vf.ty),
                                        TypeKind::Ref { .. } | TypeKind::Ptr { .. }
                                    ) && matches!(
                                        &ep.kind,
                                        PatKind::Ident {
                                            name: bn,
                                            by_ref: false,
                                            subpat: None,
                                            ..
                                        } if expr_derefs_var(&a.body, bn)
                                    )
                                })
                            }
                            _ => false,
                        });
                        if matched_by_ref {
                            return Some(self.sema.types.intern_ref(false, ty));
                        }
                    }
                    return Some(ty);
                }
                if let PatKind::TupleStruct(__ts) = &arm.pat.kind
                    && let TupleStructPat { path, elems, .. } = __ts.as_ref()
                    && path.last().map(String::as_str) == Some("Some")
                    && elems.len() == 1
                    && let PatKind::Ident {
                        name: bname,
                        by_ref,
                        subpat: None,
                        ..
                    } = &elems[0].kind
                    && let Some(raw_ty) = {
                        let saved_tgid = if self.hint_target_gid == self.sema.core_option_gid()
                            || self.hint_target_gid == self.sema.core_result_gid()
                        {
                            let prev = self.hint_target_gid.take();
                            self.hint_target_gid = self.hint_inner_target_gid.take();
                            Some(prev)
                        } else {
                            None
                        };
                        let r = self.scan_expr_for_var_hint(bname, &arm.body);
                        if let Some(prev) = saved_tgid {
                            self.hint_inner_target_gid = self.hint_target_gid;
                            self.hint_target_gid = prev;
                        }
                        r
                    }
                    && let inner_ty = if *by_ref {
                        self.sema.types.deref_inner(raw_ty).unwrap_or(raw_ty)
                    } else {
                        raw_ty
                    }
                    && !self.sema.types.is_unsized(inner_ty)
                    && let Some(opt_gid) = self.sema.core_option_gid()
                    && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                        opt_gid,
                        vec![MonoArg::Type(inner_ty)],
                        scrutinee.span,
                    )
                {
                    return Some(ot);
                }
                if let PatKind::Ident {
                    name: bname,
                    subpat: Some(_),
                    ..
                } = &arm.pat.kind
                    && let Some(t) = self.scan_expr_for_var_hint(bname, &arm.body)
                {
                    return Some(t);
                }
                if let PatKind::TupleStruct(__ts) = &arm.pat.kind
                    && let TupleStructPat { path, elems, .. } = __ts.as_ref()
                    && path.last().map(String::as_str) == Some("Some")
                    && elems.len() == 1
                    && let PatKind::Tuple {
                        elems: telems,
                        rest_pos: None,
                    } = &elems[0].kind
                    && !telems.is_empty()
                    && let Some(opt_gid) = self.sema.core_option_gid()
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
                    let mut etys = Vec::with_capacity(telems.len());
                    let mut all_ok = true;
                    for ep in telems {
                        if let PatKind::Ident {
                            name: bname,
                            by_ref,
                            subpat: None,
                            ..
                        } = &ep.kind
                            && let Some(raw_ty) = self.scan_expr_for_var_hint(bname, &arm.body)
                            && let et = if *by_ref {
                                self.sema.types.deref_inner(raw_ty).unwrap_or(raw_ty)
                            } else {
                                raw_ty
                            }
                            && !self.sema.types.is_unsized(et)
                        {
                            etys.push(et);
                        } else {
                            all_ok = false;
                            break;
                        }
                    }
                    if let Some(prev) = saved_tgid {
                        self.hint_inner_target_gid = self.hint_target_gid;
                        self.hint_target_gid = prev;
                    }
                    if all_ok
                        && let tup_ty = self.sema.types.intern_tuple(etys)
                        && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                            opt_gid,
                            vec![MonoArg::Type(tup_ty)],
                            scrutinee.span,
                        )
                    {
                        return Some(ot);
                    }
                }
            }
            // Infer `Result<T, E>` (including `Result<T, Option<E>>`) from
            // `match var { Ok(x) => Ok(x), Err(Some(e)) => Err(e), Err(None) => on_null() }`.
            if let Some(res_gid) = self.sema.core_result_gid() {
                let match_out_ty = {
                    let mut out = if matches!(self.sema.types.get(self.ret_ty), TypeKind::Enum(_))
                        && self
                            .sema
                            .mono_type_origin
                            .get(&self.ret_ty)
                            .is_some_and(|(g, _)| *g == res_gid)
                    {
                        Some(self.ret_ty)
                    } else {
                        None
                    };
                    if out.is_none() {
                        for a in arms {
                            if let Some(at) = self.quick_infer_expr_ty(&a.body)
                                && self
                                    .sema
                                    .mono_type_origin
                                    .get(&at)
                                    .is_some_and(|(g, _)| *g == res_gid)
                            {
                                out = Some(at);
                                break;
                            }
                        }
                    }
                    out
                };
                let mut ok_ty: Option<TypeId> = None;
                let mut err_ty: Option<TypeId> = None;
                for arm in arms {
                    let PatKind::TupleStruct(__ts) = &arm.pat.kind else {
                        continue;
                    };
                    let TupleStructPat { path, elems, .. } = __ts.as_ref();
                    if elems.len() != 1 {
                        continue;
                    }
                    match path.last().map(String::as_str) {
                        Some("Ok") if ok_ty.is_none() => {
                            if let PatKind::Ident {
                                name: bname,
                                subpat: None,
                                ..
                            } = &elems[0].kind
                            {
                                ok_ty = match_out_ty
                                    .and_then(|ot| self.unwrap_var_use(&arm.body, bname, ot))
                                    .or_else(|| self.scan_expr_for_var_hint(bname, &arm.body));
                            }
                        }
                        Some("Err") if err_ty.is_none() => {
                            if let PatKind::Ident {
                                name: bname,
                                subpat: None,
                                ..
                            } = &elems[0].kind
                            {
                                err_ty = match_out_ty
                                    .and_then(|ot| self.unwrap_var_use(&arm.body, bname, ot))
                                    .or_else(|| self.scan_expr_for_var_hint(bname, &arm.body));
                            } else if let PatKind::TupleStruct(__ts) = &elems[0].kind
                                && let TupleStructPat {
                                    path: ip,
                                    elems: ie,
                                    ..
                                } = __ts.as_ref()
                                && ip.last().map(String::as_str) == Some("Some")
                                && ie.len() == 1
                                && let PatKind::Ident {
                                    name: bname,
                                    subpat: None,
                                    ..
                                } = &ie[0].kind
                                && let Some(opt_gid) = self.sema.core_option_gid()
                                && let Some(inner_e) = match_out_ty
                                    .and_then(|ot| self.unwrap_var_use(&arm.body, bname, ot))
                                    .or_else(|| self.scan_expr_for_var_hint(bname, &arm.body))
                                && let Ok(opt_e) = self.sema.instantiate_generic_type_mono(
                                    opt_gid,
                                    vec![MonoArg::Type(inner_e)],
                                    scrutinee.span,
                                )
                            {
                                err_ty = Some(opt_e);
                            }
                        }
                        _ => {}
                    }
                }
                if let (Some(ot), Some(et)) = (ok_ty, err_ty)
                    && !self.sema.types.is_unsized(ot)
                    && !self.sema.types.is_unsized(et)
                    && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                        res_gid,
                        vec![MonoArg::Type(ot), MonoArg::Type(et)],
                        scrutinee.span,
                    )
                {
                    return Some(rt);
                }
            }
            // Infer any generic enum `E<T0, T1, ...>` from `match var { E::V0(a) => ..., E::V1(b) => ... }`
            // (e.g. `OneOf::Left(value) => Simple(value), OneOf::Right(caps) => caps`).
            if let Some(egid) = arms.iter().find_map(|arm| {
                let PatKind::TupleStruct(__ts) = &arm.pat.kind else {
                    return None;
                };
                let TupleStructPat { path, .. } = __ts.as_ref();
                let (gid, _) = self
                    .sema
                    .resolve_generic_enum_variant_path(path, self.mod_id)?;
                let eff = self.unwrap_generic_type_alias(gid);
                (Some(eff) != self.sema.core_option_gid()
                    && Some(eff) != self.sema.core_result_gid())
                .then_some(eff)
            }) {
                let (emod, edecl) = {
                    let gt = &self.sema.generic_types[egid.0 as usize];
                    match &gt.kind {
                        crate::rust::sema::generics::GenericTypeKind::Enum(ed) => {
                            (gt.mod_id, Some(ed.clone()))
                        }
                        _ => (gt.mod_id, None),
                    }
                };
                if let Some(edecl) = edecl {
                    let match_out_ty = arms.iter().find_map(|a| {
                        self.quick_infer_expr_ty(&a.body)
                            .filter(|&t| t != TY_NEVER && !self.sema.types.is_unsized(t))
                    });
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    for arm in arms {
                        let PatKind::TupleStruct(__ts) = &arm.pat.kind else {
                            continue;
                        };
                        let TupleStructPat { path, elems, .. } = __ts.as_ref();
                        let Some((agid, vidx)) = self
                            .sema
                            .resolve_generic_enum_variant_path(path, self.mod_id)
                        else {
                            continue;
                        };
                        if self.unwrap_generic_type_alias(agid) != egid {
                            continue;
                        }
                        let Some(var) = edecl.variants.get(vidx) else {
                            continue;
                        };
                        let StructKind::Tuple(tfs) = &var.kind else {
                            continue;
                        };
                        if tfs.len() != elems.len() {
                            continue;
                        }
                        for (ep, tf) in elems.iter().zip(tfs.iter()) {
                            let PatKind::Ident {
                                name: bname,
                                by_ref,
                                subpat: None,
                                ..
                            } = &ep.kind
                            else {
                                continue;
                            };
                            let bty_opt = match_out_ty
                                .and_then(|ot| self.unwrap_var_use(&arm.body, bname, ot))
                                .or_else(|| self.scan_expr_for_var_hint(bname, &arm.body))
                                .map(|raw| {
                                    if *by_ref {
                                        self.sema.types.deref_inner(raw).unwrap_or(raw)
                                    } else {
                                        raw
                                    }
                                })
                                .filter(|&t| !self.sema.types.is_unsized(t));
                            if let Some(bty) = bty_opt {
                                self.sema.unify_type_expr(
                                    &tf.ty,
                                    bty,
                                    &edecl.generics,
                                    &mut inf_t,
                                    &mut inf_c,
                                    emod,
                                    None,
                                );
                            }
                        }
                    }
                    if !inf_t.is_empty()
                        && let Ok((_, margs)) = self.finalize_generic_bindings(
                            &edecl.name,
                            &edecl.generics,
                            &inf_t,
                            &inf_c,
                            emod,
                            scrutinee.span,
                        )
                        && let Ok(ety) =
                            self.sema
                                .instantiate_generic_type_mono(egid, margs, scrutinee.span)
                    {
                        return Some(ety);
                    }
                }
            }
        }
        if let ExprKind::Tuple(selems) = &scrutinee.kind
            && let Some(slot_idx) = selems.iter().position(|e| is_var_path(e, name))
        {
            for arm in arms {
                if let PatKind::Tuple {
                    elems: pelems,
                    rest_pos: None,
                } = &arm.pat.kind
                    && let Some(slot_pat) = pelems.get(slot_idx)
                {
                    if let Some(t) =
                        infer_pat_lit_ty(self.sema, self.mod_id, self.self_ty, slot_pat)
                    {
                        return Some(t);
                    }
                    if let PatKind::TupleStruct(__ts) = &slot_pat.kind
                        && let TupleStructPat { path, elems, .. } = __ts.as_ref()
                        && path.last().map(String::as_str) == Some("Some")
                        && elems.len() == 1
                        && let PatKind::Ident {
                            name: bname,
                            subpat: None,
                            ..
                        } = &elems[0].kind
                        && let Some(inner_ty) = self.scan_expr_for_var_hint(bname, &arm.body)
                        && !self.sema.types.is_unsized(inner_ty)
                        && let Some(opt_gid) = self.sema.core_option_gid()
                        && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                            opt_gid,
                            vec![MonoArg::Type(inner_ty)],
                            scrutinee.span,
                        )
                    {
                        return Some(ot);
                    }
                }
            }
        }
        if let ExprKind::Field {
            base,
            field: FieldName::Named(field),
        } = &scrutinee.kind
            && is_var_path(base, name)
            && let Some(tgid) = self.hint_target_gid
            && let Some(fty) = arms
                .iter()
                .find_map(|arm| infer_pat_lit_ty(self.sema, self.mod_id, self.self_ty, &arm.pat))
        {
            let tpl = self.sema.generic_types[tgid.0 as usize].clone();
            if let crate::rust::sema::generics::GenericTypeKind::Struct(sd) = &tpl.kind
                && let StructKind::Named(nfs) = &sd.kind
                && let Some(fdecl) = nfs.iter().find(|f| f.name == *field)
            {
                let mut inf_t = BTreeMap::new();
                let mut inf_c = BTreeMap::new();
                self.sema.unify_type_expr(
                    &fdecl.ty,
                    fty,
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
                    .instantiate_generic_type_mono(tgid, margs, expr.span)
                {
                    return Some(st);
                }
            }
        }
        if is_var_path(scrutinee, name)
            && let Some(mty) = arms.iter().find_map(|a| {
                (!pat_binds_any_var(&a.pat) && !is_untyped_int_expr(&a.body))
                    .then(|| self.quick_infer_expr_ty(&a.body))
                    .flatten()
            })
        {
            for arm in arms {
                if let PatKind::TupleStruct(__ts) = &arm.pat.kind
                    && let TupleStructPat { path, elems, .. } = __ts.as_ref()
                    && elems.len() == 1
                    && let PatKind::Ident {
                        name: bname,
                        subpat: None,
                        ..
                    } = &elems[0].kind
                    && let Some(inner_ty) = self.unwrap_var_use(&arm.body, bname, mty)
                {
                    if path.last().map(String::as_str) == Some("Some")
                        && let Some(opt_gid) = self.sema.core_option_gid()
                        && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                            opt_gid,
                            vec![MonoArg::Type(inner_ty)],
                            scrutinee.span,
                        )
                    {
                        return Some(ot);
                    }
                    if path.last().map(String::as_str) == Some("Ok")
                        && let Some(res_gid) = self.sema.core_result_gid()
                        && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                            res_gid,
                            vec![MonoArg::Type(inner_ty), MonoArg::Type(TY_UNIT)],
                            scrutinee.span,
                        )
                    {
                        return Some(rt);
                    }
                }
            }
        }
        if let ExprKind::Unary {
            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
            expr: ref_inner,
        } = &scrutinee.kind
            && is_var_path(ref_inner, name)
        {
            for arm in arms {
                if let PatKind::Ident {
                    name: bname,
                    subpat: Some(_),
                    ..
                } = &arm.pat.kind
                    && let Some(t) = self.scan_expr_for_var_hint(bname, &arm.body)
                {
                    return Some(t);
                }
            }
        }
        if is_var_path(scrutinee, name) {
            let mut match_res_ok: Option<TypeId> = None;
            let mut match_res_err: Option<TypeId> = None;
            for arm in arms {
                if let PatKind::TupleStruct(__ts) = &arm.pat.kind
                    && let TupleStructPat { path, elems, .. } = __ts.as_ref()
                    && elems.len() == 1
                    && let PatKind::Ident {
                        name: bname,
                        subpat: None,
                        ..
                    } = &elems[0].kind
                {
                    let last = path.last().map(String::as_str);
                    if last == Some("Some")
                        && let Some(inner_ty) = self.scan_expr_for_var_hint(bname, &arm.body)
                        && !self.sema.types.is_unsized(inner_ty)
                        && let Some(opt_gid) = self.sema.core_option_gid()
                        && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                            opt_gid,
                            vec![MonoArg::Type(inner_ty)],
                            scrutinee.span,
                        )
                    {
                        return Some(ot);
                    }
                    if last == Some("Ok") && match_res_ok.is_none() {
                        match_res_ok = if !self.is_inferring_ret
                            && self.ret_ty != TY_UNIT
                            && let ExprKind::Call { callee, args } = &arm.body.kind
                            && args.len() == 1
                            && is_var_path(&args[0], bname)
                            && let ExprKind::Path { segs, .. } = &callee.kind
                            && segs.last().map(String::as_str) == Some("Ok")
                            && let TypeKind::Enum(ret_et) = self.sema.types.get(self.ret_ty)
                        {
                            ret_et
                                .variants
                                .iter()
                                .find(|v| v.name == "Ok" && v.fields.len() == 1)
                                .map(|v| v.fields[0].ty)
                        } else {
                            None
                        };
                    }
                    if last == Some("Err") && match_res_err.is_none() {
                        match_res_err = self.scan_expr_for_var_hint(bname, &arm.body);
                    }
                }
                if let Some(path) = match &arm.pat.kind {
                    PatKind::TupleStruct(ts) => Some(&ts.path),
                    PatKind::Struct(sp) => Some(&sp.path),
                    PatKind::Path(path, _) => Some(path),
                    _ => None,
                } && let Some((enum_ty, _)) =
                    self.sema
                        .resolve_enum_variant_path(path, self.mod_id, self.self_ty)
                {
                    return Some(enum_ty);
                }
                if let PatKind::Path(path, _) = &arm.pat.kind
                    && let Some((_, cty)) =
                        self.sema
                            .resolve_const_path(path, self.mod_id, self.self_ty)
                {
                    return Some(cty);
                }
                if let PatKind::Ident {
                    name: cname,
                    subpat: None,
                    ..
                } = &arm.pat.kind
                    && let Some((_, cty)) = self.sema.resolve_const_path(
                        core::slice::from_ref(cname),
                        self.mod_id,
                        self.self_ty,
                    )
                {
                    return Some(cty);
                }
                if let PatKind::Or(subs) = &arm.pat.kind {
                    for sp in subs {
                        match &sp.kind {
                            PatKind::Path(path, _) => {
                                if let Some((enum_ty, _)) = self.sema.resolve_enum_variant_path(
                                    path,
                                    self.mod_id,
                                    self.self_ty,
                                ) {
                                    return Some(enum_ty);
                                }
                                if let Some((_, cty)) =
                                    self.sema
                                        .resolve_const_path(path, self.mod_id, self.self_ty)
                                {
                                    return Some(cty);
                                }
                            }
                            PatKind::Ident {
                                name: cname,
                                subpat: None,
                                ..
                            } => {
                                if let Some((_, cty)) = self.sema.resolve_const_path(
                                    core::slice::from_ref(cname),
                                    self.mod_id,
                                    self.self_ty,
                                ) {
                                    return Some(cty);
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
            if let (Some(ok_ty), Some(err_ty)) = (match_res_ok, match_res_err)
                && !self.sema.types.is_unsized(ok_ty)
                && !self.sema.types.is_unsized(err_ty)
                && let Some(res_gid) = self.sema.core_result_gid()
                && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                    res_gid,
                    vec![MonoArg::Type(ok_ty), MonoArg::Type(err_ty)],
                    scrutinee.span,
                )
            {
                return Some(rt);
            }
        }
        // `pretty_assertions::assert_eq!(lhs, rhs)` expands to
        // `match (&lhs, &rhs) { (left_val, right_val) => { if !(*left_val == *right_val) { ... } } }`.
        if arms.len() == 1
            && let ExprKind::Tuple(es) = &scrutinee.kind
            && es.len() == 2
            && let ExprKind::Unary {
                op: UnaryOp::AddrOf,
                expr: lhs,
            } = &es[0].kind
            && let ExprKind::Unary {
                op: UnaryOp::AddrOf,
                expr: rhs,
            } = &es[1].kind
            && let PatKind::Tuple {
                elems: pelems,
                rest_pos: None,
            } = &arms[0].pat.kind
            && pelems.len() == 2
            && let PatKind::Ident {
                name: lname,
                subpat: None,
                ..
            } = &pelems[0].kind
            && let PatKind::Ident {
                name: rname,
                subpat: None,
                ..
            } = &pelems[1].kind
            && expr_mentions_ident(&arms[0].body, lname)
            && expr_mentions_ident(&arms[0].body, rname)
        {
            let lhs_has = expr_mentions_ident(lhs, name);
            let rhs_has = expr_mentions_ident(rhs, name);
            let is_untyped_vec = |e: &Expr| -> bool {
                matches!(
                    &e.kind,
                    ExprKind::Block { block, .. }
                        if block.tail.as_deref().is_some_and(|t| {
                            is_var_path(t, "__v")
                                || is_var_path(t, "__vec_lit")
                                || is_var_path(t, "__vec_buf")
                        })
                ) && super::super::ast_util::expr_has_untyped_num_lit(e)
            };
            if lhs_has
                && !rhs_has
                && !is_untyped_int_expr(rhs)
                && !is_untyped_vec(rhs)
                && let Some(rt) = self.quick_infer_expr_ty(rhs)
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
                && !lhs_has
                && !is_untyped_int_expr(lhs)
                && !is_untyped_vec(lhs)
                && let Some(lt) = self.quick_infer_expr_ty(lhs)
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
        }
        if let Some(t) = self.scan_expr_for_var_hint(name, scrutinee) {
            return Some(t);
        }
        let sty = self.quick_infer_expr_ty(scrutinee).or_else(|| {
            if is_untyped_int_expr(scrutinee) {
                Some(TY_I32)
            } else if is_untyped_float_expr(scrutinee) {
                Some(TY_F64)
            } else {
                None
            }
        });
        for arm in arms {
            if pat_binds_name(&arm.pat, name) {
                continue;
            }
            let mark = self.hint_env.len();
            if let Some(st) = sty {
                self.push_pat_hint_bindings(&arm.pat, st, name);
            } else {
                fn push_nested_concrete_pat_hints(
                    this: &mut BodyChecker<'_>,
                    pat: &Pat,
                    is_scrut_ref: Option<bool>,
                    skip: &str,
                ) {
                    match &pat.kind {
                        PatKind::TupleStruct(__ts) => {
                            let TupleStructPat { path, elems, .. } = __ts.as_ref();
                            if let Some((enum_ty, _)) =
                                this.sema
                                    .resolve_enum_variant_path(path, this.mod_id, this.self_ty)
                            {
                                let pat_ty = match is_scrut_ref {
                                    Some(m) => this.sema.types.intern_ref(m, enum_ty),
                                    None => enum_ty,
                                };
                                this.push_pat_hint_bindings(pat, pat_ty, skip);
                                return;
                            }
                            for el in elems {
                                push_nested_concrete_pat_hints(this, el, None, skip);
                            }
                        }
                        PatKind::Struct(__sp) => {
                            let StructPat { path, fields, .. } = __sp.as_ref();
                            if let Some((enum_ty, _)) =
                                this.sema
                                    .resolve_enum_variant_path(path, this.mod_id, this.self_ty)
                            {
                                let pat_ty = match is_scrut_ref {
                                    Some(m) => this.sema.types.intern_ref(m, enum_ty),
                                    None => enum_ty,
                                };
                                this.push_pat_hint_bindings(pat, pat_ty, skip);
                                return;
                            }
                            for f in fields {
                                push_nested_concrete_pat_hints(this, &f.pat, None, skip);
                            }
                        }
                        PatKind::Tuple { elems, .. } => {
                            for el in elems {
                                push_nested_concrete_pat_hints(this, el, None, skip);
                            }
                        }
                        PatKind::Ref { inner, .. } => {
                            push_nested_concrete_pat_hints(this, inner, None, skip);
                        }
                        PatKind::Or(ps) => {
                            if let Some(first) = ps.first() {
                                push_nested_concrete_pat_hints(this, first, is_scrut_ref, skip);
                            }
                        }
                        _ => {}
                    }
                }
                let scrut_ref = match &scrutinee.kind {
                    ExprKind::Unary {
                        op: UnaryOp::AddrOf,
                        ..
                    } => Some(false),
                    ExprKind::Unary {
                        op: UnaryOp::AddrOfMut,
                        ..
                    } => Some(true),
                    _ => None,
                };
                push_nested_concrete_pat_hints(self, &arm.pat, scrut_ref, name);
            }
            let mut res = None;
            if let Some(g) = &arm.guard {
                res = self.scan_expr_for_var_hint(name, g);
            }
            if res.is_none() {
                if let Some(g) = &arm.guard {
                    self.push_cond_let_bindings(g, name);
                }
                res = self.scan_expr_for_var_hint(name, &arm.body);
            }
            self.hint_env.truncate(mark);
            if res.is_some() {
                return res;
            }
        }
        // Sibling-arm propagation: e.g. `match (a, b) { (true, false) => (nan, y), _ => (x, y) }`.
        let peer_ty = arms
            .iter()
            .find_map(|a| {
                if pat_binds_name(&a.pat, name) || expr_mentions_ident(&a.body, name) {
                    return None;
                }
                let mark = self.hint_env.len();
                if let Some(st) = sty {
                    self.push_pat_hint_bindings(&a.pat, st, name);
                }
                let t = self.quick_infer_expr_ty(&a.body);
                self.hint_env.truncate(mark);
                t
            })
            .or_else(|| {
                let res_gid = self.sema.core_result_gid()?;
                let mut ok_ty: Option<TypeId> = None;
                let mut err_ty: Option<TypeId> = None;
                for a in arms {
                    if pat_binds_name(&a.pat, name) || expr_mentions_ident(&a.body, name) {
                        continue;
                    }
                    let mut tail = &a.body;
                    while let ExprKind::Block { block, .. } = &tail.kind {
                        if let Some(bt) = block.tail.as_deref() {
                            tail = bt;
                        } else {
                            break;
                        }
                    }
                    let ExprKind::Call { callee, args: ca } = &tail.kind else {
                        continue;
                    };
                    if ca.len() != 1 {
                        continue;
                    }
                    let ExprKind::Path { segs, .. } = &callee.kind else {
                        continue;
                    };
                    let last = segs.last().map(String::as_str);
                    if !matches!(last, Some("Ok" | "Err")) {
                        continue;
                    }
                    let mark = self.hint_env.len();
                    if let Some(st) = sty {
                        self.push_pat_hint_bindings(&a.pat, st, name);
                    }
                    let it = self.quick_infer_expr_ty(&ca[0]);
                    self.hint_env.truncate(mark);
                    if let Some(t) = it {
                        if last == Some("Ok") && ok_ty.is_none() {
                            ok_ty = Some(t);
                        } else if last == Some("Err") && err_ty.is_none() {
                            err_ty = Some(t);
                        }
                    }
                }
                if let (Some(ot), Some(et)) = (ok_ty, err_ty) {
                    self.sema
                        .instantiate_generic_type_mono(
                            res_gid,
                            vec![MonoArg::Type(ot), MonoArg::Type(et)],
                            expr.span,
                        )
                        .ok()
                } else {
                    None
                }
            });
        if let Some(pty) = peer_ty {
            for arm in arms {
                if pat_binds_name(&arm.pat, name) {
                    continue;
                }
                if let Some(t) = self.unwrap_var_use(&arm.body, name, pty) {
                    return Some(t);
                }
            }
        }
        None
    }
}
