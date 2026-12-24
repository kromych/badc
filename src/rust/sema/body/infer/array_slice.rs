//! Untyped array table hints and generic slice-method return hints from `for` loops.

use super::*;

impl<'a> BodyChecker<'a> {
    /// Infer concrete element type for test-table arrays containing untyped integer literals
    /// (e.g. `let tests = [("100", 1, "101"), ...]; for (a, b, c) in tests { ... }`,
    /// nested `vec![(1, Range::new(0, 0), ...)]`, `(0, 1)` converted via `.into()`,
    /// or `let mut positions = [4, 2]; cs.update_positions(positions.iter_mut().map(...));`).
    pub(in super::super) fn infer_untyped_array_table_hint(
        &mut self,
        arr_var: &str,
        es: &[Expr],
        rem: &[Stmt],
        tail: Option<&Expr>,
    ) -> Option<TypeId> {
        let e0 = es.first()?;
        // Case 1: `[4, 2]` used in `cs.update_positions(positions.iter_mut().map(|pos| (pos, Assoc::After)))`.
        if super::super::is_untyped_int_expr(e0) {
            let prev_ps = core::mem::replace(&mut self.hint_prefer_slice, true);
            let h = self.infer_local_hint(arr_var, rem, tail, None);
            self.hint_prefer_slice = prev_ps;
            if let Some(ht) = h {
                let inner = self.sema.types.deref_inner(ht).unwrap_or(ht);
                let et_opt = match self.sema.types.get(inner) {
                    TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                    _ => None,
                };
                if let Some(et) = et_opt
                    && self.sema.types.is_int(et)
                {
                    return Some(self.sema.types.intern_array(et, es.len() as u64));
                }
            }
            for st in rem {
                let expr_opt = match &st.kind {
                    StmtKind::Expr { expr, .. } => Some(expr),
                    StmtKind::Let(__ls) if let LetStmt { init: Some(e), .. } = __ls.as_ref() => {
                        Some(e)
                    }
                    _ => None,
                };
                let Some(Expr {
                    kind: ExprKind::MethodCall(__mc),
                    ..
                }) = expr_opt
                else {
                    continue;
                };
                let MethodCallExpr {
                    receiver: call_recv,
                    method: call_m,
                    args: call_args,
                    ..
                } = __mc.as_ref();
                if call_args.len() != 1 {
                    continue;
                }
                let ExprKind::MethodCall(__mc) = &call_args[0].kind else {
                    continue;
                };
                let MethodCallExpr {
                    receiver: map_recv,
                    method: map_m,
                    args: map_args,
                    ..
                } = __mc.as_ref();
                if map_m != "map" || map_args.len() != 1 {
                    continue;
                }
                let ExprKind::MethodCall(__mc) = &map_recv.kind else {
                    continue;
                };
                let MethodCallExpr {
                    receiver: it_recv,
                    method: it_m,
                    args: it_args,
                    ..
                } = __mc.as_ref();
                if !matches!(it_m.as_str(), "iter" | "iter_mut" | "into_iter")
                    || !it_args.is_empty()
                    || !is_var_path(it_recv, arr_var)
                {
                    continue;
                }
                let ExprKind::Closure {
                    params: cparams,
                    body: cbody,
                    ..
                } = &map_args[0].kind
                else {
                    continue;
                };
                if cparams.len() != 1 {
                    continue;
                }
                let PatKind::Ident {
                    name: pname,
                    subpat: None,
                    ..
                } = &cparams[0].pat.kind
                else {
                    continue;
                };
                let Some(rty_raw) = self.quick_infer_expr_ty(call_recv) else {
                    continue;
                };
                let rty = self.sema.types.deref_inner(rty_raw).unwrap_or(rty_raw);
                let Some((_, _, fdecl, _, imp_mod, _)) =
                    self.sema.find_generic_impl_method(rty, call_m)
                else {
                    continue;
                };
                let Some(FnParam::Typed { ty: p0_te, .. }) = fdecl
                    .params
                    .iter()
                    .find(|p| matches!(p, FnParam::Typed { .. }))
                else {
                    continue;
                };
                let item_te_opt = if let TypeExprKind::Path { segs, args } = &p0_te.kind
                    && segs.len() == 1
                    && args.is_empty()
                {
                    fdecl.generics.iter().find_map(|gp| match gp {
                        GenericParam::Type(__tp)
                            if let TypeGenericParam {
                                name: gn,
                                assoc_bounds,
                                ..
                            } = __tp.as_ref()
                                && gn == &segs[0] =>
                        {
                            assoc_bounds.iter().find_map(|(tp, an, ate)| {
                                (matches!(
                                    tp.last().map(String::as_str),
                                    Some("Iterator" | "IntoIterator")
                                ) && an == "Item")
                                    .then_some(ate)
                            })
                        }
                        _ => None,
                    })
                } else {
                    None
                };
                if let Some(item_te) = item_te_opt
                    && let Ok(item_ty) = self.sema.resolve_type(item_te, imp_mod, Some(rty))
                    && let Some(raw_pt) = self.unwrap_var_use(cbody, pname, item_ty)
                {
                    let et = self.sema.types.deref_inner(raw_pt).unwrap_or(raw_pt);
                    if self.sema.types.is_int(et) {
                        return Some(self.sema.types.intern_array(et, es.len() as u64));
                    }
                }
            }
            return None;
        }

        // Case 2: Tuple-of-test-cases array iterated by `for pat in arr_var { ... }`.
        fn is_iter_of(iter: &Expr, var: &str) -> bool {
            if is_var_path(iter, var) {
                return true;
            }
            match &iter.kind {
                ExprKind::Unary {
                    op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                    expr: inner,
                } => is_var_path(inner, var),
                ExprKind::MethodCall(__mc)
                    if let MethodCallExpr {
                        receiver,
                        method,
                        args,
                        ..
                    } = __mc.as_ref()
                        && args.is_empty()
                        && matches!(method.as_str(), "iter" | "iter_mut" | "into_iter") =>
                {
                    is_var_path(receiver, var)
                }
                _ => false,
            }
        }
        fn find_for_over<'a>(
            stmts: &'a [Stmt],
            tail: Option<&'a Expr>,
            var: &str,
        ) -> Option<(&'a Pat, &'a Block)> {
            for e in stmts
                .iter()
                .filter_map(|s| match &s.kind {
                    StmtKind::Expr { expr, .. } => Some(expr),
                    _ => None,
                })
                .chain(tail)
            {
                if let ExprKind::For(__fe) = &e.kind
                    && let ForExpr {
                        pat, iter, body, ..
                    } = __fe.as_ref()
                    && is_iter_of(iter, var)
                {
                    return Some((pat, body));
                }
            }
            None
        }
        fn extract_vec_first_elem(e: &Expr) -> Option<&Expr> {
            let ExprKind::Block { block, .. } = &e.kind else {
                return None;
            };
            let is_vec_blk = block.tail.as_deref().is_some_and(|t| {
                is_var_path(t, "__v") || is_var_path(t, "__vec_lit") || is_var_path(t, "__vec_buf")
            });
            if !is_vec_blk {
                return None;
            }
            for st in &block.stmts {
                if let StmtKind::Expr {
                    expr:
                        Expr {
                            kind: ExprKind::MethodCall(__mc),
                            ..
                        },
                    ..
                } = &st.kind
                    && let MethodCallExpr { method, args, .. } = __mc.as_ref()
                    && method == "push"
                    && args.len() == 1
                {
                    return Some(&args[0]);
                }
                if let StmtKind::Let(__ls) = &st.kind
                    && let LetStmt {
                        init:
                            Some(Expr {
                                kind: ExprKind::Array(elems),
                                ..
                            }),
                        ..
                    } = __ls.as_ref()
                    && let Some(first) = elems.first()
                {
                    return Some(first);
                }
            }
            None
        }
        fn infer_tuple_into_from_assert(
            this: &mut BodyChecker<'_>,
            vname: &str,
            arity: usize,
            stmts: &[Stmt],
            tail: Option<&Expr>,
        ) -> Option<TypeId> {
            let mut target_ty: Option<TypeId> = None;
            for e in stmts
                .iter()
                .filter_map(|s| match &s.kind {
                    StmtKind::Expr { expr, .. } => Some(expr),
                    _ => None,
                })
                .chain(tail)
            {
                if let ExprKind::AssertEq(__aq) = &e.kind
                    && let AssertEqExpr { lhs, rhs, .. } = __aq.as_ref()
                {
                    let is_v_into = |x: &Expr| {
                        matches!(
                            &x.kind,
                            ExprKind::MethodCall(__mc)
                                if { let MethodCallExpr { receiver, method, ty_args, args, .. } = __mc.as_ref(); method == "into"
                                    && ty_args.is_empty()
                                    && args.is_empty()
                                    && is_var_path(receiver, vname) })
                    };
                    let resolve_other_side = |this: &mut BodyChecker<'_>, other: &Expr| {
                        if let Some(t) = this.quick_infer_expr_ty(other) {
                            return Some(t);
                        }
                        if let ExprKind::Path { segs, args: __pa } = &other.kind
                            && segs.len() == 1
                            && __pa.parent_ty_args().is_empty()
                            && __pa.ty_args().is_empty()
                        {
                            for st in stmts {
                                if let StmtKind::Let(__ls) = &st.kind
                                    && let LetStmt {
                                        pat: lpat,
                                        ty: lty,
                                        init: linit,
                                        ..
                                    } = __ls.as_ref()
                                    && matches!(
                                        &lpat.kind,
                                        PatKind::Ident { name: ln, subpat: None, .. } if ln == &segs[0]
                                    )
                                {
                                    if let Some(te) = lty
                                        && !super::super::ast_util::type_expr_has_infer(te)
                                        && let Ok(rt) =
                                            this.sema.resolve_type(te, this.mod_id, this.self_ty)
                                    {
                                        return Some(rt);
                                    }
                                    if let Some(ie) = linit
                                        && let Some(rt) = this.quick_infer_expr_ty(ie)
                                    {
                                        return Some(rt);
                                    }
                                }
                            }
                        }
                        None
                    };
                    if is_v_into(rhs) {
                        target_ty = resolve_other_side(this, lhs);
                    } else if is_v_into(lhs) {
                        target_ty = resolve_other_side(this, rhs);
                    }
                    if target_ty.is_some() {
                        break;
                    }
                }
            }
            let exp_ty = target_ty?;
            let from_tid = this.sema.core_trait_id("convert", "From")?;
            this.sema.sync_trait_impl_index();
            let cands = this.sema.collect_trait_impl_candidates(from_tid, exp_ty);
            let mut matched: Option<TypeId> = None;
            for imp_idx in cands {
                let imp_mod = this.sema.trait_impls[imp_idx].mod_id;
                let block = alloc::rc::Rc::clone(&this.sema.trait_impls[imp_idx].block);
                let Some(GenericArg::Type(from_te)) = block
                    .trait_path
                    .as_ref()
                    .and_then(|(_, targs)| targs.first())
                else {
                    continue;
                };
                if let Some(subst) =
                    this.sema
                        .match_impl_target(&block.generics, &block.target, exp_ty, imp_mod)
                {
                    this.sema.push_subst(subst);
                    let resolved = this.sema.resolve_type(from_te, imp_mod, Some(exp_ty));
                    this.sema.pop_subst();
                    if let Ok(from_ty) = resolved
                        && let TypeKind::Tuple(tt) = this.sema.types.get(from_ty).clone()
                        && tt.elems.len() == arity
                        && tt.elems.iter().all(|&et| this.sema.types.is_int(et))
                    {
                        if matched.is_some_and(|m| m != from_ty) {
                            return None;
                        }
                        matched = Some(from_ty);
                    }
                }
            }
            matched
        }
        fn resolve_slot_ty(
            this: &mut BodyChecker<'_>,
            expr: &Expr,
            alt_rows: &[Expr],
            pat: &Pat,
            body: &Block,
            depth: usize,
        ) -> Option<TypeId> {
            if depth > 4 {
                return None;
            }
            let pat = match &pat.kind {
                PatKind::Ref { inner, .. } => inner.as_ref(),
                _ => pat,
            };
            // Concrete slot with no untyped number literals.
            if !super::super::ast_util::expr_has_untyped_num_lit(expr)
                && let Some(t) = this.quick_infer_expr_ty(expr)
            {
                return Some(t);
            }
            // Bare untyped integer literal bound to an ident.
            if super::super::is_untyped_int_expr(expr) {
                if let PatKind::Ident {
                    name, subpat: None, ..
                } = &pat.kind
                {
                    let prev_pi = core::mem::replace(&mut this.hint_prefer_int, true);
                    let h =
                        this.scan_stmts_for_var_hint(name, &body.stmts, body.tail.as_deref(), None);
                    this.hint_prefer_int = prev_pi;
                    if let Some(ht) = h {
                        let base = this.sema.types.deref_inner(ht).unwrap_or(ht);
                        if this.sema.types.is_int(base) {
                            return Some(base);
                        }
                    }
                }
                return Some(TY_I32);
            }
            // Tuple expression matched against a tuple pattern OR a single ident (e.g. `coordinates.into()`).
            if let ExprKind::Tuple(tes) = &expr.kind {
                if let PatKind::Tuple {
                    elems: pes,
                    rest_pos: None,
                } = &pat.kind
                    && pes.len() == tes.len()
                {
                    let mark = this.hint_env.len();
                    let mut pre_slots: Vec<Option<TypeId>> = Vec::with_capacity(tes.len());
                    for (si, (te, pe)) in tes.iter().zip(pes.iter()).enumerate() {
                        let known = if !super::super::ast_util::expr_has_untyped_num_lit(te) {
                            this.quick_infer_expr_ty(te).or_else(|| {
                                alt_rows.iter().find_map(|row| {
                                    let ExprKind::Tuple(rtes) = &row.kind else {
                                        return None;
                                    };
                                    let rte = rtes.get(si)?;
                                    (!super::super::ast_util::expr_has_untyped_num_lit(rte))
                                        .then(|| this.quick_infer_expr_ty(rte))
                                        .flatten()
                                })
                            })
                        } else {
                            None
                        };
                        if let Some(kt) = known {
                            this.push_pat_hint_bindings(pe, kt, "");
                        }
                        pre_slots.push(known);
                    }
                    let mut resolved = Vec::with_capacity(tes.len());
                    let mut ok = true;
                    for ((te, pe), pre) in tes.iter().zip(pes.iter()).zip(pre_slots) {
                        let st = match pre {
                            Some(t) => Some(t),
                            None => resolve_slot_ty(this, te, &[], pe, body, depth + 1),
                        };
                        if let Some(t) = st {
                            resolved.push(t);
                        } else {
                            ok = false;
                            break;
                        }
                    }
                    this.hint_env.truncate(mark);
                    return ok.then(|| this.sema.types.intern_tuple(resolved));
                }
                if let PatKind::Ident {
                    name, subpat: None, ..
                } = &pat.kind
                {
                    // Check if `let (a, b, ...) = name;` destructures it inside `body`.
                    for (si, st) in body.stmts.iter().enumerate() {
                        if let StmtKind::Let(__ls) = &st.kind
                            && let LetStmt {
                                pat: dpat,
                                init: Some(die),
                                ..
                            } = __ls.as_ref()
                            && is_var_path(die, name)
                            && matches!(&dpat.kind, PatKind::Tuple { .. })
                        {
                            let sub_blk = Block {
                                stmts: body.stmts[si + 1..].to_vec(),
                                tail: body.tail.clone(),
                                items: body.items,
                                span: body.span,
                            };
                            return resolve_slot_ty(
                                this,
                                expr,
                                alt_rows,
                                dpat,
                                &sub_blk,
                                depth + 1,
                            );
                        }
                    }
                    if tes.iter().all(super::super::is_untyped_int_expr)
                        && let Some(tt) = infer_tuple_into_from_assert(
                            this,
                            name,
                            tes.len(),
                            &body.stmts,
                            body.tail.as_deref(),
                        )
                    {
                        return Some(tt);
                    }
                }
            }
            // `vec![elem0, ...]` bound to `scenario`, iterated by an inner `for inner_pat in scenario`.
            if let Some(vec_e0) = extract_vec_first_elem(expr)
                && let PatKind::Ident {
                    name: vname,
                    subpat: None,
                    ..
                } = &pat.kind
                && let Some((inner_pat, inner_body)) =
                    find_for_over(&body.stmts, body.tail.as_deref(), vname)
                && let Some(elem_ty) =
                    resolve_slot_ty(this, vec_e0, &[], inner_pat, inner_body, depth + 1)
                && let Some(vgid) = this.sema.core_vec_gid()
            {
                return this
                    .sema
                    .instantiate_generic_type_mono(vgid, vec![MonoArg::Type(elem_ty)], expr.span)
                    .ok();
            }
            this.quick_infer_expr_ty(expr)
        }

        let (fpat, fbody) = find_for_over(rem, tail, arr_var)?;
        let elem_ty = resolve_slot_ty(self, e0, &es[1..], fpat, fbody, 0)?;
        if self.sema.types.is_unsized(elem_ty) {
            return None;
        }
        Some(self.sema.types.intern_array(elem_ty, es.len() as u64))
    }

    /// Infer the concrete return type of a generic slice-returning method call
    /// (e.g. `self.segment_values(i)` -> `Result<&[BigEndian<T>], ReadError>` or
    /// `self.entries()` -> `Result<&[LookupSingle<T>], ReadError>`) by tracing how
    /// elements iterated from `slice_var` (and their fields / zero-arg methods) are
    /// passed to concretely-typed callables inside `for_stmts` / `for_tail`.
    pub(in super::super) fn infer_generic_slice_method_ret_from_for_body(
        &mut self,
        call: &Expr,
        slice_var: &str,
        for_stmts: &[Stmt],
        for_tail: Option<&Expr>,
    ) -> Option<TypeId> {
        let ExprKind::MethodCall(__mc) = &call.kind else {
            return None;
        };
        let MethodCallExpr {
            receiver,
            method,
            ty_args,
            ..
        } = __mc.as_ref();
        if !ty_args.is_empty() {
            return None;
        }
        let rty_raw = self.quick_infer_expr_ty(receiver)?;
        let rty = self.sema.types.deref_inner(rty_raw).unwrap_or(rty_raw);
        let (_, imp_subst, fdecl, _, fn_mod, _) =
            self.sema
                .find_generic_impl_method(rty, method)
                .or_else(|| self.sema.find_generic_impl_method(rty_raw, method))?;
        if fdecl.generics.is_empty() {
            return None;
        }
        let ret_te = fdecl.ret.clone()?;
        let inner_te = match &ret_te.kind {
            TypeExprKind::Path { segs, args }
                if matches!(segs.last().map(String::as_str), Some("Result" | "Option")) =>
            {
                match args.first() {
                    Some(GenericArg::Type(t)) => t,
                    _ => return None,
                }
            }
            _ => &ret_te,
        };
        let elem_te = match &inner_te.kind {
            TypeExprKind::Ref { inner, .. } => match &inner.kind {
                TypeExprKind::Slice(e) => e.as_ref().clone(),
                _ => return None,
            },
            TypeExprKind::Slice(e) => e.as_ref().clone(),
            _ => return None,
        };

        fn find_for_iterating<'b>(
            stmts: &'b [Stmt],
            tail: Option<&'b Expr>,
            var: &str,
        ) -> Option<(&'b str, &'b Block)> {
            fn match_iter_and_pat<'b>(iter: &'b Expr, pat: &'b Pat, var: &str) -> Option<&'b str> {
                let mut cur_iter = iter;
                let mut cur_pat = pat;
                for _ in 0..4 {
                    if let ExprKind::MethodCall(__mc) = &cur_iter.kind
                        && let MethodCallExpr {
                            receiver,
                            method,
                            args,
                            ..
                        } = __mc.as_ref()
                        && args.is_empty()
                    {
                        if method == "enumerate"
                            && let PatKind::Tuple { elems, .. } = &cur_pat.kind
                            && elems.len() == 2
                        {
                            cur_iter = receiver;
                            cur_pat = &elems[1];
                            continue;
                        }
                        if matches!(method.as_str(), "iter" | "iter_mut" | "into_iter") {
                            cur_iter = receiver;
                            continue;
                        }
                    }
                    break;
                }
                if !is_var_path(cur_iter, var) {
                    return None;
                }
                match &cur_pat.kind {
                    PatKind::Ident {
                        name, subpat: None, ..
                    } => Some(name.as_str()),
                    PatKind::Ref { inner, .. } => match &inner.kind {
                        PatKind::Ident {
                            name, subpat: None, ..
                        } => Some(name.as_str()),
                        _ => None,
                    },
                    _ => None,
                }
            }
            fn scan_e<'b>(e: &'b Expr, var: &str) -> Option<(&'b str, &'b Block)> {
                match &e.kind {
                    ExprKind::For(__fe) => {
                        let ForExpr {
                            pat, iter, body, ..
                        } = __fe.as_ref();
                        if let Some(ev) = match_iter_and_pat(iter, pat, var) {
                            return Some((ev, body));
                        }
                        find_for_iterating(&body.stmts, body.tail.as_deref(), var)
                    }
                    ExprKind::Block { block, .. } => {
                        find_for_iterating(&block.stmts, block.tail.as_deref(), var)
                    }
                    ExprKind::If {
                        then_blk,
                        else_expr,
                        ..
                    } => find_for_iterating(&then_blk.stmts, then_blk.tail.as_deref(), var)
                        .or_else(|| else_expr.as_deref().and_then(|ee| scan_e(ee, var))),
                    ExprKind::IfLet(__il) => {
                        let IfLetExpr {
                            then_blk,
                            else_expr,
                            ..
                        } = __il.as_ref();
                        find_for_iterating(&then_blk.stmts, then_blk.tail.as_deref(), var)
                            .or_else(|| else_expr.as_deref().and_then(|ee| scan_e(ee, var)))
                    }
                    _ => None,
                }
            }
            for st in stmts {
                if let StmtKind::Expr { expr: e, .. } = &st.kind
                    && let Some(hit) = scan_e(e, var)
                {
                    return Some(hit);
                }
            }
            tail.and_then(|t| scan_e(t, var))
        }

        let (elem_var, for_body) = find_for_iterating(for_stmts, for_tail, slice_var)?;

        fn subst_te(te: &TypeExpr, map: &BTreeMap<String, TypeExpr>) -> TypeExpr {
            let kind = match &te.kind {
                TypeExprKind::Path { segs, args } => {
                    if segs.len() == 1
                        && args.is_empty()
                        && let Some(rep) = map.get(&segs[0])
                    {
                        return rep.clone();
                    }
                    TypeExprKind::Path {
                        segs: segs.clone(),
                        args: args
                            .iter()
                            .map(|ga| match ga {
                                GenericArg::Type(t) => GenericArg::Type(subst_te(t, map)),
                                other => other.clone(),
                            })
                            .collect(),
                    }
                }
                TypeExprKind::Ref { mutable, inner } => TypeExprKind::Ref {
                    mutable: *mutable,
                    inner: alloc::boxed::Box::new(subst_te(inner, map)),
                },
                TypeExprKind::Slice(inner) => {
                    TypeExprKind::Slice(alloc::boxed::Box::new(subst_te(inner, map)))
                }
                TypeExprKind::Tuple(ts) => {
                    TypeExprKind::Tuple(ts.iter().map(|t| subst_te(t, map)).collect())
                }
                _ => return te.clone(),
            };
            TypeExpr {
                kind,
                span: te.span,
            }
        }

        fn peel_ref_te(te: &TypeExpr) -> &TypeExpr {
            match &te.kind {
                TypeExprKind::Ref { inner, .. } => inner,
                _ => te,
            }
        }

        fn resolve_field_te(
            this: &BodyChecker<'_>,
            cur_mod: usize,
            cur_te: &TypeExpr,
            field: &str,
        ) -> Option<(usize, TypeExpr)> {
            let TypeExprKind::Path { segs, args } = &peel_ref_te(cur_te).kind else {
                return None;
            };
            let gid = this
                .sema
                .resolve_generic_type_path(segs, cur_mod)
                .map(|g| this.unwrap_generic_type_alias(g))?;
            let gt = &this.sema.generic_types[gid.0 as usize];
            let GenericTypeKind::Struct(sd) = &gt.kind else {
                return None;
            };
            let StructKind::Named(fields) = &sd.kind else {
                return None;
            };
            let fty = &fields.iter().find(|f| f.name == field)?.ty;
            let mut map = BTreeMap::new();
            for (gp, ga) in gt.generics.iter().zip(args.iter()) {
                if let (GenericParam::Type(__tp), GenericArg::Type(ate)) = (gp, ga)
                    && let TypeGenericParam { name, .. } = __tp.as_ref()
                {
                    map.insert(name.clone(), ate.clone());
                }
            }
            Some((gt.mod_id, subst_te(fty, &map)))
        }

        fn resolve_method_ret_te(
            this: &mut BodyChecker<'_>,
            cur_mod: usize,
            cur_te: &TypeExpr,
            mname: &str,
        ) -> Option<(usize, TypeExpr)> {
            let TypeExprKind::Path { segs, args } = &peel_ref_te(cur_te).kind else {
                return None;
            };
            let gid = this
                .sema
                .resolve_generic_type_path(segs, cur_mod)
                .map(|g| this.unwrap_generic_type_alias(g))?;
            let (_, imp, mdecl, _) =
                this.sema
                    .find_generic_impl_for_type_template_prefilled(gid, mname, &[])?;
            if mdecl.params.len() != 1 {
                return None;
            }
            let mret = mdecl.ret.as_ref()?;
            let mut map = BTreeMap::new();
            if let TypeExprKind::Path { args: targs, .. } = &imp.block.target.kind {
                for (ta, ga) in targs.iter().zip(args.iter()) {
                    if let (
                        GenericArg::Type(TypeExpr {
                            kind:
                                TypeExprKind::Path {
                                    segs: ts,
                                    args: ta2,
                                },
                            ..
                        }),
                        GenericArg::Type(ate),
                    ) = (ta, ga)
                        && ts.len() == 1
                        && ta2.is_empty()
                    {
                        map.insert(ts[0].clone(), ate.clone());
                    }
                }
            }
            Some((imp.mod_id, subst_te(mret, &map)))
        }

        fn expr_sym_te(
            this: &mut BodyChecker<'_>,
            e: &Expr,
            sym_vars: &BTreeMap<String, (usize, TypeExpr)>,
        ) -> Option<(usize, TypeExpr)> {
            match &e.kind {
                ExprKind::Path { segs, args: __pa }
                    if segs.len() == 1
                        && __pa.parent_ty_args().is_empty()
                        && __pa.ty_args().is_empty() =>
                {
                    sym_vars.get(&segs[0]).cloned()
                }
                ExprKind::Field { base, field } => {
                    let FieldName::Named(fname) = field else {
                        return None;
                    };
                    let (bm, bte) = expr_sym_te(this, base, sym_vars)?;
                    resolve_field_te(this, bm, &bte, fname)
                }
                ExprKind::MethodCall(__mc)
                    if let MethodCallExpr {
                        receiver,
                        method,
                        ty_args,
                        args,
                        ..
                    } = __mc.as_ref()
                        && ty_args.is_empty()
                        && args.is_empty() =>
                {
                    let (rm, rte) = expr_sym_te(this, receiver, sym_vars)?;
                    resolve_method_ret_te(this, rm, &rte, method)
                }
                ExprKind::Unary {
                    op: UnaryOp::Deref | UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                    expr,
                } => expr_sym_te(this, expr, sym_vars),
                _ => None,
            }
        }

        #[allow(clippy::too_many_arguments)]
        fn scan_expr_for_call_unify(
            this: &mut BodyChecker<'_>,
            e: &Expr,
            sym_vars: &BTreeMap<String, (usize, TypeExpr)>,
            generics: &[GenericParam],
            inf_t: &mut BTreeMap<String, TypeId>,
            inf_c: &mut BTreeMap<String, (i128, TypeId)>,
            fn_mod: usize,
            rty: TypeId,
        ) {
            match &e.kind {
                ExprKind::Call { callee, args } => {
                    let param_tys: Option<Vec<TypeId>> = this
                        .quick_infer_expr_ty(callee)
                        .and_then(|cty| {
                            let cty = this.sema.types.deref_inner(cty).unwrap_or(cty);
                            this.sema
                                .closures
                                .get(&cty)
                                .map(|c| c.params.clone())
                                .or_else(|| match this.sema.types.get(cty) {
                                    TypeKind::FnPtr(fp) => Some(fp.params.clone()),
                                    TypeKind::DynTrait(dt) => {
                                        dt.fn_sig.as_ref().map(|(ps, _)| ps.clone())
                                    }
                                    _ => None,
                                })
                        })
                        .or_else(|| {
                            if let ExprKind::Path { segs, .. } = &callee.kind
                                && let Some(fid) =
                                    this.sema.resolve_fn_path(segs, this.mod_id, this.self_ty)
                            {
                                Some(this.sema.fn_sigs[fid.0 as usize].params.clone())
                            } else {
                                None
                            }
                        });
                    if let Some(ptys) = param_tys
                        && ptys.len() == args.len()
                    {
                        for (arg, &pty) in args.iter().zip(ptys.iter()) {
                            if let Some((_, sym_te)) = expr_sym_te(this, arg, sym_vars) {
                                this.sema.unify_type_expr(
                                    &sym_te,
                                    pty,
                                    generics,
                                    inf_t,
                                    inf_c,
                                    fn_mod,
                                    Some(rty),
                                );
                            }
                        }
                    }
                    for arg in args {
                        scan_expr_for_call_unify(
                            this, arg, sym_vars, generics, inf_t, inf_c, fn_mod, rty,
                        );
                    }
                }
                ExprKind::If {
                    cond,
                    then_blk,
                    else_expr,
                } => {
                    scan_expr_for_call_unify(
                        this, cond, sym_vars, generics, inf_t, inf_c, fn_mod, rty,
                    );
                    scan_block_for_call_unify(
                        this,
                        &then_blk.stmts,
                        then_blk.tail.as_deref(),
                        sym_vars,
                        generics,
                        inf_t,
                        inf_c,
                        fn_mod,
                        rty,
                    );
                    if let Some(ee) = else_expr.as_deref() {
                        scan_expr_for_call_unify(
                            this, ee, sym_vars, generics, inf_t, inf_c, fn_mod, rty,
                        );
                    }
                }
                ExprKind::IfLet(__il) => {
                    let IfLetExpr {
                        scrutinee,
                        then_blk,
                        else_expr,
                        ..
                    } = __il.as_ref();
                    scan_expr_for_call_unify(
                        this, scrutinee, sym_vars, generics, inf_t, inf_c, fn_mod, rty,
                    );
                    scan_block_for_call_unify(
                        this,
                        &then_blk.stmts,
                        then_blk.tail.as_deref(),
                        sym_vars,
                        generics,
                        inf_t,
                        inf_c,
                        fn_mod,
                        rty,
                    );
                    if let Some(ee) = else_expr.as_deref() {
                        scan_expr_for_call_unify(
                            this, ee, sym_vars, generics, inf_t, inf_c, fn_mod, rty,
                        );
                    }
                }
                ExprKind::Block { block, .. } => {
                    scan_block_for_call_unify(
                        this,
                        &block.stmts,
                        block.tail.as_deref(),
                        sym_vars,
                        generics,
                        inf_t,
                        inf_c,
                        fn_mod,
                        rty,
                    );
                }
                ExprKind::Unary { expr, .. } | ExprKind::Try(expr) => {
                    scan_expr_for_call_unify(
                        this, expr, sym_vars, generics, inf_t, inf_c, fn_mod, rty,
                    );
                }
                ExprKind::Binary { lhs, rhs, .. } => {
                    scan_expr_for_call_unify(
                        this, lhs, sym_vars, generics, inf_t, inf_c, fn_mod, rty,
                    );
                    scan_expr_for_call_unify(
                        this, rhs, sym_vars, generics, inf_t, inf_c, fn_mod, rty,
                    );
                }
                ExprKind::MethodCall(__mc) => {
                    let MethodCallExpr { receiver, args, .. } = __mc.as_ref();
                    scan_expr_for_call_unify(
                        this, receiver, sym_vars, generics, inf_t, inf_c, fn_mod, rty,
                    );
                    for a in args {
                        scan_expr_for_call_unify(
                            this, a, sym_vars, generics, inf_t, inf_c, fn_mod, rty,
                        );
                    }
                }
                _ => {}
            }
        }

        #[allow(clippy::too_many_arguments)]
        fn scan_block_for_call_unify(
            this: &mut BodyChecker<'_>,
            stmts: &[Stmt],
            tail: Option<&Expr>,
            base_sym_vars: &BTreeMap<String, (usize, TypeExpr)>,
            generics: &[GenericParam],
            inf_t: &mut BTreeMap<String, TypeId>,
            inf_c: &mut BTreeMap<String, (i128, TypeId)>,
            fn_mod: usize,
            rty: TypeId,
        ) {
            let mut sym_vars = base_sym_vars.clone();
            for st in stmts {
                match &st.kind {
                    StmtKind::Let(__ls) => {
                        let LetStmt { pat, init, .. } = __ls.as_ref();
                        if let Some(ie) = init {
                            if let PatKind::Ident {
                                name, subpat: None, ..
                            } = &pat.kind
                                && let Some(ste) = expr_sym_te(this, ie, &sym_vars)
                            {
                                sym_vars.insert(name.clone(), ste);
                            }
                            scan_expr_for_call_unify(
                                this, ie, &sym_vars, generics, inf_t, inf_c, fn_mod, rty,
                            );
                        }
                    }
                    StmtKind::Expr { expr: e, .. } => {
                        scan_expr_for_call_unify(
                            this, e, &sym_vars, generics, inf_t, inf_c, fn_mod, rty,
                        );
                    }
                }
            }
            if let Some(t) = tail {
                scan_expr_for_call_unify(this, t, &sym_vars, generics, inf_t, inf_c, fn_mod, rty);
            }
        }

        let mut sym_vars = BTreeMap::new();
        sym_vars.insert(String::from(elem_var), (fn_mod, elem_te));
        let mut inf_t = BTreeMap::new();
        let mut inf_c = BTreeMap::new();
        scan_block_for_call_unify(
            self,
            &for_body.stmts,
            for_body.tail.as_deref(),
            &sym_vars,
            &fdecl.generics,
            &mut inf_t,
            &mut inf_c,
            fn_mod,
            rty,
        );
        if inf_t.is_empty() && inf_c.is_empty() {
            return None;
        }
        self.try_resolve_under(&ret_te, fn_mod, Some(rty), Some(&imp_subst), &inf_t, &inf_c)
    }
}
