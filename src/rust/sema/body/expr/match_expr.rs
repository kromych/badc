//! `match` expression scrutinee inference and lowering dispatch.

use super::*;

impl<'a> BodyChecker<'a> {
    pub(super) fn check_match_expr(
        &mut self,
        scrutinee: &Expr,
        arms: &[MatchArm],
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        // Propagate `expected` into `match e { Ok(v) => v / Some(v), ... }`
        // only when the scrutinee actually needs an inference hint.
        let mut scrut_exp: Option<TypeId> = None;
        let scrut_needs_hint = (expr_needs_inference_hint(scrutinee)
            || self.expr_has_unbound_generic_ret(scrutinee))
            && self.quick_infer_expr_ty(scrutinee).is_none();
        if scrut_needs_hint
            && let Some(ok_ty) = {
                let prev_tgid = self.hint_target_gid;
                if prev_tgid.is_none()
                    && let Some(sg) = self.extract_scrutinee_unwrapped_gid(scrutinee)
                {
                    self.hint_target_gid = Some(sg);
                }
                let res_ok = arms.iter().find_map(|a| {
                    fn expr_returns_ok_var(e: &Expr, var: &str) -> bool {
                        match &e.kind {
                            ExprKind::MethodCall(__mc)
                                if let MethodCallExpr {
                                    receiver,
                                    method,
                                    args,
                                    ..
                                } = __mc.as_ref()
                                    && method == "into"
                                    && args.is_empty() =>
                            {
                                expr_returns_ok_var(receiver, var)
                            }
                            ExprKind::Call { callee, args } if args.len() == 1 => {
                                matches!(
                                    &callee.kind,
                                    ExprKind::Path { segs, args: __pa }
                                        if __pa.parent_ty_args().is_empty()
                                            && __pa.ty_args().is_empty()
                                            && segs.last().map(String::as_str) == Some("Ok")
                                ) && super::super::ast_util::is_var_path(&args[0], var)
                            }
                            ExprKind::Block { block, .. } => block
                                .tail
                                .as_deref()
                                .is_some_and(|t| expr_returns_ok_var(t, var)),
                            ExprKind::If {
                                then_blk,
                                else_expr,
                                ..
                            } => {
                                then_blk
                                    .tail
                                    .as_deref()
                                    .is_some_and(|t| expr_returns_ok_var(t, var))
                                    || else_expr
                                        .as_deref()
                                        .is_some_and(|el| expr_returns_ok_var(el, var))
                            }
                            _ => false,
                        }
                    }
                    if let PatKind::TupleStruct(__ts) = &a.pat.kind
                        && let TupleStructPat { path, elems, .. } = __ts.as_ref()
                        && path.last().map(String::as_str) == Some("Ok")
                        && elems.len() == 1
                    {
                        if let PatKind::Ident { name, .. } = &elems[0].kind {
                            let res = if let ExprKind::Return { value: Some(rv) } = &a.body.kind {
                                self.unwrap_var_use(rv, name, self.ret_ty)
                            } else if let Some(exp_ty) = expected {
                                self.unwrap_var_use(&a.body, name, exp_ty)
                            } else {
                                None
                            };
                            res.or_else(|| self.scan_expr_for_var_hint(name, &a.body))
                        } else if let PatKind::Tuple {
                            elems: tup_elems, ..
                        } = &elems[0].kind
                            && (tup_elems.len() == 1 || tup_elems.len() == 2)
                            && let PatKind::Ident { name, .. } = &tup_elems[0].kind
                            && let Some(ok_exp) = expected
                                .and_then(|mut et| {
                                    if let Some((pgid, pmargs)) =
                                        self.sema.mono_type_origin.get(&et)
                                        && Some(*pgid) == self.sema.core_poll_gid()
                                        && let Some(MonoArg::Type(inner_t)) = pmargs.first()
                                    {
                                        et = *inner_t;
                                    }
                                    let (gid, margs) = self.sema.mono_type_origin.get(&et)?;
                                    if Some(*gid) == self.sema.core_result_gid()
                                        && let Some(MonoArg::Type(t)) = margs.first()
                                    {
                                        Some(*t)
                                    } else {
                                        None
                                    }
                                })
                                .or(self.provisional_result_ok)
                            && expr_returns_ok_var(&a.body, name)
                        {
                            if tup_elems.len() == 1 {
                                Some(self.sema.types.intern_tuple(vec![ok_exp]))
                            } else {
                                Some(self.sema.types.intern_tuple(vec![ok_exp, TY_UNIT]))
                            }
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                });
                self.hint_target_gid = prev_tgid;
                res_ok
            }
            && let Some(res_gid) = self.sema.core_result_gid()
        {
            let err_hint_opt = arms
                .iter()
                .find_map(|a| {
                    if let PatKind::TupleStruct(__ts) = &a.pat.kind
                        && let TupleStructPat { path, elems, .. } = __ts.as_ref()
                        && path.last().map(String::as_str) == Some("Err")
                        && elems.len() == 1
                        && let PatKind::Ident { name, .. } = &elems[0].kind
                    {
                        let res = if let ExprKind::Return { value: Some(rv) } = &a.body.kind {
                            self.unwrap_var_use(rv, name, self.ret_ty)
                        } else if let Some(exp_ty) = expected {
                            self.unwrap_var_use(&a.body, name, exp_ty)
                        } else {
                            None
                        };
                        res.or_else(|| self.scan_expr_for_var_hint(name, &a.body))
                    } else {
                        None
                    }
                })
                .or_else(|| {
                    if let TypeKind::Enum(ret_et) = self.sema.types.get(self.ret_ty).clone()
                        && let Some(ev) = ret_et
                            .variants
                            .iter()
                            .find(|v| v.name == "Err" && v.fields.len() == 1)
                    {
                        Some(ev.fields[0].ty)
                    } else {
                        None
                    }
                });
            let err_is_empty_match = arms.iter().any(|a| {
                matches!(
                    &a.pat.kind,
                    PatKind::TupleStruct(__ts)
                        if { let TupleStructPat { path, elems, .. } = __ts.as_ref(); path.last().map(String::as_str) == Some("Err") && elems.len() == 1 }) && matches!(&a.body.kind, ExprKind::Match { arms: ia, .. } if ia.is_empty())
            });
            let scrut_has_closure_arg = {
                let inner = match &scrutinee.kind {
                    ExprKind::Field {
                        base,
                        field: FieldName::Named(fnm),
                    } if fnm == "await" => base.as_ref(),
                    _ => scrutinee,
                };
                matches!(
                    &inner.kind,
                    ExprKind::Call { args, .. }
                        if args.iter().any(|a| matches!(a.kind, ExprKind::Closure { .. }))
                ) || matches!(
                    &inner.kind,
                    ExprKind::MethodCall(mc)
                        if mc.args.iter().any(|a| matches!(a.kind, ExprKind::Closure { .. }))
                )
            };
            if let Some(err_hint) = err_hint_opt
                .or_else(|| (!err_is_empty_match && !scrut_has_closure_arg).then_some(TY_UNIT))
                && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                    res_gid,
                    vec![MonoArg::Type(ok_ty), MonoArg::Type(err_hint)],
                    span,
                )
            {
                scrut_exp = Some(rt);
            }
        }
        if scrut_exp.is_none()
            && scrut_needs_hint
            && let Some(ready_ty) = arms.iter().find_map(|a| {
                if let PatKind::TupleStruct(__ts) = &a.pat.kind
                    && let TupleStructPat { path, elems, .. } = __ts.as_ref()
                    && path.last().map(String::as_str) == Some("Ready")
                    && elems.len() == 1
                    && let PatKind::Ident { name, .. } = &elems[0].kind
                {
                    let res = if let ExprKind::Return { value: Some(rv) } = &a.body.kind {
                        self.unwrap_var_use(rv, name, self.ret_ty)
                    } else if let Some(exp_ty) = expected {
                        self.unwrap_var_use(&a.body, name, exp_ty)
                    } else {
                        None
                    };
                    res.or_else(|| self.scan_expr_for_var_hint(name, &a.body))
                } else {
                    None
                }
            })
            && let Some(poll_gid) = self.sema.resolve_generic_type_path(
                &[
                    String::new(),
                    String::from("core"),
                    String::from("task"),
                    String::from("Poll"),
                ],
                self.mod_id,
            )
            && let Ok(pt) = self.sema.instantiate_generic_type_mono(
                poll_gid,
                vec![MonoArg::Type(ready_ty)],
                span,
            )
        {
            scrut_exp = Some(pt);
        }
        if scrut_exp.is_none()
            && scrut_needs_hint
            && let Some(some_ty) = arms.iter().find_map(|a| {
                if let PatKind::TupleStruct(__ts) = &a.pat.kind
                    && let TupleStructPat { path, elems, .. } = __ts.as_ref()
                    && path.last().map(String::as_str) == Some("Some")
                    && elems.len() == 1
                    && let PatKind::Ident { name, .. } = &elems[0].kind
                {
                    let res = if let ExprKind::Return { value: Some(rv) } = &a.body.kind {
                        self.unwrap_var_use(rv, name, self.ret_ty)
                    } else if let Some(exp_ty) = expected {
                        self.unwrap_var_use(&a.body, name, exp_ty)
                    } else {
                        None
                    };
                    res.or_else(|| self.scan_expr_for_var_hint(name, &a.body))
                } else {
                    None
                }
            })
            && !self.sema.types.is_unsized(some_ty)
            && let Some(opt_gid) = self.sema.core_option_gid()
            && let Ok(ot) =
                self.sema
                    .instantiate_generic_type_mono(opt_gid, vec![MonoArg::Type(some_ty)], span)
        {
            scrut_exp = Some(ot);
        }
        if scrut_exp.is_none()
            && scrut_needs_hint
            && let Some(inner_ty) = arms.iter().find_map(|a| {
                if let PatKind::TupleStruct(__ts) = &a.pat.kind
                    && let TupleStructPat { path, elems, .. } = __ts.as_ref()
                    && path.last().map(String::as_str) == Some("Some")
                    && elems.len() == 1
                    && let PatKind::TupleStruct(__ts) = &elems[0].kind
                    && let TupleStructPat {
                        path: ip,
                        elems: ielems,
                        ..
                    } = __ts.as_ref()
                    && ip.last().map(String::as_str) == Some("Some")
                    && ielems.len() == 1
                    && let PatKind::Ident { name, .. } = &ielems[0].kind
                {
                    self.scan_expr_for_var_hint(name, &a.body)
                } else {
                    None
                }
            })
            && !self.sema.types.is_unsized(inner_ty)
            && let Some(opt_gid) = self.sema.core_option_gid()
            && let Ok(ot1) = self.sema.instantiate_generic_type_mono(
                opt_gid,
                vec![MonoArg::Type(inner_ty)],
                span,
            )
            && let Ok(ot2) =
                self.sema
                    .instantiate_generic_type_mono(opt_gid, vec![MonoArg::Type(ot1)], span)
        {
            scrut_exp = Some(ot2);
        }
        let mut deferred_assert_pair: Option<(bool, &Expr, &Expr, &Expr, &Expr)> = None;
        if scrut_exp.is_none()
            && let ExprKind::Tuple(es) = &scrutinee.kind
            && es.len() == 2
            && arms.len() == 1
            && let PatKind::Tuple {
                elems: pelems,
                rest_pos: None,
            } = &arms[0].pat.kind
            && pelems.len() == 2
            && let (
                PatKind::Ident {
                    name: lname,
                    subpat: None,
                    ..
                },
                PatKind::Ident {
                    name: rname,
                    subpat: None,
                    ..
                },
            ) = (&pelems[0].kind, &pelems[1].kind)
            && let (
                ExprKind::Unary {
                    op: UnaryOp::AddrOf,
                    expr: le,
                },
                ExprKind::Unary {
                    op: UnaryOp::AddrOf,
                    expr: re,
                },
            ) = (&es[0].kind, &es[1].kind)
        {
            fn body_compares_deref_pair(e: &Expr, l: &str, r: &str) -> bool {
                let is_deref_var = |x: &Expr, vn: &str| {
                    matches!(
                        &x.kind,
                        ExprKind::Unary { op: UnaryOp::Deref, expr: inner }
                            if super::super::ast_util::is_var_path(inner, vn)
                    )
                };
                match &e.kind {
                    ExprKind::Binary {
                        op: BinOpKind::Eq | BinOpKind::Ne,
                        lhs,
                        rhs,
                    } => {
                        (is_deref_var(lhs, l) && is_deref_var(rhs, r))
                            || (is_deref_var(lhs, r) && is_deref_var(rhs, l))
                    }
                    ExprKind::Unary { expr: inner, .. } => {
                        body_compares_deref_pair(inner, l, r)
                    }
                    ExprKind::Block { block, .. } => {
                        block.stmts.iter().any(|st| {
                            matches!(&st.kind, StmtKind::Expr { expr, .. } if body_compares_deref_pair(expr, l, r))
                        }) || block
                            .tail
                            .as_deref()
                            .is_some_and(|t| body_compares_deref_pair(t, l, r))
                    }
                    ExprKind::If {
                        cond,
                        then_blk,
                        else_expr,
                    } => {
                        body_compares_deref_pair(cond, l, r)
                            || then_blk.stmts.iter().any(|st| {
                                matches!(&st.kind, StmtKind::Expr { expr, .. } if body_compares_deref_pair(expr, l, r))
                            })
                            || then_blk
                                .tail
                                .as_deref()
                                .is_some_and(|t| body_compares_deref_pair(t, l, r))
                            || else_expr
                                .as_deref()
                                .is_some_and(|el| body_compares_deref_pair(el, l, r))
                    }
                    _ => false,
                }
            }
            fn is_assert_hint_target(this: &mut BodyChecker<'_>, e: &Expr) -> bool {
                fn has_from_call(e: &Expr) -> bool {
                    match &e.kind {
                        ExprKind::Call { callee, args } => {
                            if let ExprKind::Path { segs, args: __pa } = &callee.kind
                                && segs.len() >= 2
                                && __pa.parent_ty_args().is_empty()
                                && __pa.ty_args().is_empty()
                                && matches!(
                                    segs[segs.len() - 2].as_str(),
                                    "Arc" | "Rc" | "Box" | "Cow"
                                )
                                && segs.last().map(String::as_str) == Some("from")
                            {
                                return true;
                            }
                            args.iter().any(has_from_call)
                        }
                        ExprKind::Array(es) | ExprKind::Tuple(es) => es.iter().any(has_from_call),
                        ExprKind::Unary { expr, .. } => has_from_call(expr),
                        ExprKind::Block { block, .. } => {
                            block.stmts.iter().any(|st| match &st.kind {
                                StmtKind::Expr { expr, .. } => has_from_call(expr),
                                StmtKind::Let(__ls)
                                    if let LetStmt { init: Some(ie), .. } = __ls.as_ref() =>
                                {
                                    has_from_call(ie)
                                }
                                _ => false,
                            }) || block.tail.as_deref().is_some_and(has_from_call)
                        }
                        _ => false,
                    }
                }
                if super::super::ast_util::is_bare_none_path(e)
                    || super::super::ast_util::is_untyped_int_expr(e)
                {
                    return true;
                }
                match &e.kind {
                    ExprKind::Range { start, end, .. } => {
                        start
                            .as_deref()
                            .is_some_and(super::super::ast_util::is_untyped_int_expr)
                            || end
                                .as_deref()
                                .is_some_and(super::super::ast_util::is_untyped_int_expr)
                    }
                    ExprKind::Array(es) => {
                        es.is_empty()
                            || super::super::ast_util::expr_has_untyped_num_lit(e)
                            || has_from_call(e)
                            || es.iter().any(|el| is_assert_hint_target(this, el))
                    }
                    ExprKind::Unary {
                        op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                        expr: inner,
                    } => {
                        if let ExprKind::Array(es) = &inner.kind {
                            es.is_empty()
                                || super::super::ast_util::expr_has_untyped_num_lit(inner)
                                || has_from_call(inner)
                                || es.iter().any(|el| is_assert_hint_target(this, el))
                        } else {
                            false
                        }
                    }
                    ExprKind::Block { block, .. } => {
                        let is_vec_lit = block.tail.as_deref().is_some_and(|t| {
                            super::super::ast_util::is_var_path(t, "__v")
                                || super::super::ast_util::is_var_path(t, "__vec_lit")
                                || super::super::ast_util::is_var_path(t, "__vec_buf")
                        });
                        if !is_vec_lit {
                            return false;
                        }
                        let mut has_push = false;
                        let mut any_push_needs_hint = false;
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
                            {
                                has_push = true;
                                if args.iter().any(|a| {
                                    super::super::ast_util::expr_has_untyped_num_lit(a)
                                        || expr_needs_inference_hint(a)
                                        || has_from_call(a)
                                }) {
                                    any_push_needs_hint = true;
                                }
                            } else if let StmtKind::Let(__ls) = &st.kind
                                && let LetStmt {
                                    pat:
                                        Pat {
                                            kind: PatKind::Ident { name, .. },
                                            ..
                                        },
                                    init: Some(vi),
                                    ..
                                } = __ls.as_ref()
                                && name == "__vec_val"
                            {
                                has_push = true;
                                if super::super::ast_util::expr_has_untyped_num_lit(vi)
                                    || expr_needs_inference_hint(vi)
                                    || has_from_call(vi)
                                {
                                    any_push_needs_hint = true;
                                }
                            }
                        }
                        !has_push || any_push_needs_hint
                    }
                    ExprKind::Call { callee, args } => {
                        if let ExprKind::Path { segs, args: __pa } = &callee.kind
                            && __pa.parent_ty_args().is_empty()
                            && __pa.ty_args().is_empty()
                        {
                            let last = segs.last().map(String::as_str);
                            if args.is_empty()
                                && segs.len() >= 2
                                && matches!(last, Some("new" | "default"))
                            {
                                return true;
                            }
                            if !args.is_empty()
                                && segs.len() >= 2
                                && matches!(last, Some("from_iter" | "from" | "try_from"))
                                && args.iter().any(|a| {
                                    super::super::ast_util::expr_has_untyped_num_lit(a)
                                        || expr_needs_inference_hint(a)
                                })
                            {
                                return true;
                            }
                            if args.len() == 1
                                && matches!(last, Some("Some" | "Ok" | "Err"))
                                && (super::super::ast_util::is_bare_none_path(&args[0])
                                    || super::super::ast_util::is_untyped_int_expr(&args[0])
                                    || expr_needs_inference_hint(&args[0])
                                    || this.expr_has_unbound_generic_ret(&args[0]))
                            {
                                return true;
                            }
                        }
                        false
                    }
                    ExprKind::Tuple(ts) => ts.iter().any(|t| is_assert_hint_target(this, t)),
                    ExprKind::MethodCall(__mc) => {
                        let MethodCallExpr {
                            receiver,
                            method,
                            ty_args,
                            args,
                            ..
                        } = __mc.as_ref();
                        let is_collect_infer = args.is_empty()
                            && method == "collect"
                            && ty_args.iter().any(
                                |ga| matches!(ga, GenericArg::Type(te) if type_expr_has_infer(te)),
                            );
                        if is_collect_infer {
                            let mut r = receiver.as_ref();
                            while let ExprKind::MethodCall(rmc) = &r.kind {
                                r = &rmc.receiver;
                            }
                            (matches!(r.kind, ExprKind::Range { .. } | ExprKind::Array(_))
                                && super::super::ast_util::expr_has_untyped_num_lit(r))
                                || this.expr_has_unbound_generic_ret(r)
                        } else {
                            (args.is_empty()
                                && ty_args.is_empty()
                                && matches!(method.as_str(), "collect" | "into" | "try_into"))
                                || this.expr_has_unbound_generic_ret(e)
                        }
                    }
                    _ => false,
                }
            }
            let l_none = super::super::ast_util::is_bare_none_path(le);
            let r_none = super::super::ast_util::is_bare_none_path(re);
            let l_needs = is_assert_hint_target(self, le);
            let r_needs = is_assert_hint_target(self, re);
            let pair_side: Option<(bool, &Expr, &Expr)> = if (l_needs != r_needs
                || l_none != r_none)
                && body_compares_deref_pair(&arms[0].body, lname, rname)
            {
                if r_none && !l_none {
                    Some((true, le, re))
                } else if l_none && !r_none {
                    Some((false, re, le))
                } else if r_needs && !l_needs {
                    Some((true, le, re))
                } else if l_needs && !r_needs {
                    Some((false, re, le))
                } else {
                    None
                }
            } else {
                None
            };
            if let Some((known_is_left, known_expr, other_expr)) = pair_side {
                if let Some(kt) = self.quick_infer_expr_ty(known_expr) {
                    let seq_et = self.sema.vec_elem_ty(kt).or_else(|| {
                        let inner = self.sema.types.deref_inner(kt).unwrap_or(kt);
                        self.sema
                            .vec_elem_ty(inner)
                            .or_else(|| match self.sema.types.get(inner) {
                                TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                                _ => {
                                    let (ogid, margs) = self.sema.mono_type_origin.get(&inner)?;
                                    let tn = self.sema.generic_types[ogid.0 as usize].name.as_str();
                                    if tn == "Cow"
                                        && let Some(&MonoArg::Type(bt)) = margs.first()
                                        && let TypeKind::Slice(e) = *self.sema.types.get(bt)
                                    {
                                        Some(e)
                                    } else {
                                        None
                                    }
                                }
                            })
                    });
                    let adapted_other = match &other_expr.kind {
                        ExprKind::Array(aes)
                            if !matches!(
                                self.sema.types.get(kt),
                                TypeKind::Array { .. } | TypeKind::Slice(_)
                            ) && let Some(et) = seq_et =>
                        {
                            self.sema.types.intern_array(et, aes.len() as u64)
                        }
                        ExprKind::Unary {
                            op: op @ (UnaryOp::AddrOf | UnaryOp::AddrOfMut),
                            expr: inner,
                        } if let ExprKind::Array(aes) = &inner.kind
                            && !matches!(
                                self.sema.types.get(kt),
                                TypeKind::Ref { inner: ri, .. }
                                    if matches!(
                                        self.sema.types.get(*ri),
                                        TypeKind::Array { .. } | TypeKind::Slice(_)
                                    )
                            )
                            && let Some(et) = seq_et =>
                        {
                            let arr = self.sema.types.intern_array(et, aes.len() as u64);
                            self.sema.types.intern_ref(*op == UnaryOp::AddrOfMut, arr)
                        }
                        _ => kt,
                    };
                    let ref_kt = self.sema.types.intern_ref(false, kt);
                    let ref_other = self.sema.types.intern_ref(false, adapted_other);
                    scrut_exp = Some(if known_is_left {
                        self.sema.types.intern_tuple(vec![ref_kt, ref_other])
                    } else {
                        self.sema.types.intern_tuple(vec![ref_other, ref_kt])
                    });
                } else {
                    deferred_assert_pair =
                        Some((known_is_left, known_expr, other_expr, &es[0], &es[1]));
                }
            }
        }
        if scrut_exp.is_none()
            && let ExprKind::Tuple(es) = &scrutinee.kind
            && es.iter().any(super::super::ast_util::is_bare_none_path)
            && let Some(opt_gid) = self.sema.core_option_gid()
        {
            let mut slot_tys: Vec<Option<TypeId>> = es
                .iter()
                .map(|e| {
                    if super::super::ast_util::is_bare_none_path(e) {
                        None
                    } else {
                        self.quick_infer_expr_ty(e)
                    }
                })
                .collect();
            let mut all_ok = true;
            for (si, e) in es.iter().enumerate() {
                if slot_tys[si].is_some() {
                    continue;
                }
                if !super::super::ast_util::is_bare_none_path(e) {
                    all_ok = false;
                    break;
                }
                let inferred_inner = arms.iter().find_map(|a| {
                    let PatKind::Tuple {
                        elems: pelems,
                        rest_pos: None,
                    } = &a.pat.kind
                    else {
                        return None;
                    };
                    if pelems.len() != es.len() {
                        return None;
                    }
                    let PatKind::TupleStruct(__ts) = &pelems[si].kind else {
                        return None;
                    };
                    let TupleStructPat {
                        path: sp,
                        elems: se,
                        ..
                    } = __ts.as_ref();
                    if sp.last().map(String::as_str) != Some("Some") || se.len() != 1 {
                        return None;
                    }
                    let PatKind::Ident {
                        name: vname,
                        subpat: None,
                        ..
                    } = &se[0].kind
                    else {
                        return None;
                    };
                    let mark = self.hint_env.len();
                    for (oi, op) in pelems.iter().enumerate() {
                        if oi != si
                            && let Some(oty) = slot_tys[oi]
                        {
                            self.push_pat_hint_bindings(op, oty, "");
                        }
                    }
                    let res = self.scan_expr_for_var_hint(vname, &a.body);
                    self.hint_env.truncate(mark);
                    res
                });
                if let Some(in_ty) = inferred_inner
                    && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                        opt_gid,
                        vec![MonoArg::Type(in_ty)],
                        e.span,
                    )
                {
                    slot_tys[si] = Some(ot);
                } else {
                    all_ok = false;
                    break;
                }
            }
            if all_ok {
                let tys: Vec<TypeId> = slot_tys.into_iter().flatten().collect();
                if tys.len() == es.len() {
                    scrut_exp = Some(self.sema.types.intern_tuple(tys));
                }
            }
        }
        if scrut_exp.is_none()
            && scrut_needs_hint
            && let Some(some_ty) = arms.iter().find_map(|a| {
                if let PatKind::TupleStruct(__ts) = &a.pat.kind
                    && let TupleStructPat { path, elems, .. } = __ts.as_ref()
                    && path.last().map(String::as_str) == Some("Some")
                    && elems.len() == 1
                    && let PatKind::Ident { name, .. } = &elems[0].kind
                {
                    let res = if let ExprKind::Return { value: Some(rv) } = &a.body.kind {
                        self.unwrap_var_use(rv, name, self.ret_ty)
                    } else if let Some(exp_ty) = expected {
                        self.unwrap_var_use(&a.body, name, exp_ty)
                    } else {
                        None
                    };
                    res.or_else(|| self.scan_expr_for_var_hint(name, &a.body))
                } else {
                    None
                }
            })
            && let Some(opt_gid) = self.sema.core_option_gid()
            && let Ok(ot) =
                self.sema
                    .instantiate_generic_type_mono(opt_gid, vec![MonoArg::Type(some_ty)], span)
        {
            scrut_exp = Some(ot);
        }
        if scrut_exp.is_none()
            && scrut_needs_hint
            && let Some(exp_ty) = expected
            && let ExprKind::Call {
                callee,
                args: cargs,
            } = &scrutinee.kind
            && let ExprKind::Path { segs, args: __pa } = &callee.kind
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
            && let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id)
            && let tpl_mod = self.sema.generic_fns[gfid.0 as usize].mod_id
            && let decl = self.sema.generic_fns[gfid.0 as usize].decl.clone()
            && let Some(ret_te) = &decl.ret
            && let TypeExprKind::Tuple(ret_tup) = &ret_te.kind
            && let Some((elem_idx, elem_ty)) = arms.iter().find_map(|a| {
                if let PatKind::Tuple {
                    elems,
                    rest_pos: None,
                } = &a.pat.kind
                    && elems.len() == ret_tup.len()
                {
                    for (i, ep) in elems.iter().enumerate() {
                        if let PatKind::Ident {
                            name, subpat: None, ..
                        } = &ep.kind
                            && let Some(t) = self.unwrap_var_use(&a.body, name, exp_ty)
                        {
                            return Some((i, t));
                        }
                    }
                }
                None
            })
        {
            let mut inf_t = BTreeMap::new();
            let mut inf_c = BTreeMap::new();
            for (p, ca) in decl.params.iter().zip(cargs.iter()) {
                if let FnParam::Typed { ty: pte, .. } = p
                    && let Some(at) = self.quick_infer_expr_ty(ca)
                {
                    self.sema.unify_type_expr(
                        pte,
                        at,
                        &decl.generics,
                        &mut inf_t,
                        &mut inf_c,
                        tpl_mod,
                        None,
                    );
                }
            }
            self.sema.unify_type_expr(
                &ret_tup[elem_idx],
                elem_ty,
                &decl.generics,
                &mut inf_t,
                &mut inf_c,
                tpl_mod,
                None,
            );
            if let Some(rt) = self.try_resolve_under(ret_te, tpl_mod, None, None, &inf_t, &inf_c) {
                scrut_exp = Some(rt);
            }
        }
        if scrut_exp.is_none()
            && scrut_needs_hint
            && let Some(exp_ty) = expected
            && let TypeKind::Enum(exp_et) = self.sema.types.get(exp_ty).clone()
            && let Some(some_v) = exp_et
                .variants
                .iter()
                .find(|v| v.name == "Some" && v.fields.len() == 1)
            && arms.iter().any(|a| {
                matches!(&a.pat.kind, PatKind::Ident { name, subpat: None, .. }
                    if matches!(&a.body.kind, ExprKind::Call { callee, args }
                        if args.len() == 1
                            && super::super::ast_util::is_var_path(&args[0], name)
                            && matches!(&callee.kind, ExprKind::Path { segs, .. }
                                if segs.last().map(String::as_str) == Some("Some"))))
            })
        {
            scrut_exp = Some(some_v.fields[0].ty);
        }
        // Handle `let objs: Vec<T> = match generic_fn(...) { Ok((o, _)) => o, ... }`
        // by unifying the matched tuple element inside `decl.ret`'s `Result<(...), E>`.
        if scrut_exp.is_none()
            && scrut_needs_hint
            && let Some(exp_ty) = expected
            && let ExprKind::Call { callee, .. } = &scrutinee.kind
            && let ExprKind::Path { segs, .. } = &callee.kind
            && let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id)
        {
            let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
            if let Some(ret_te) = &tpl.decl.ret
                && let TypeExprKind::Path {
                    segs: rsegs,
                    args: rargs,
                } = &ret_te.kind
                && rsegs.last().map(String::as_str) == Some("Result")
                && matches!(rargs.len(), 1 | 2)
                && let GenericArg::Type(TypeExpr {
                    kind: TypeExprKind::Tuple(ret_tup),
                    ..
                }) = &rargs[0]
            {
                for a in arms {
                    if let PatKind::TupleStruct(__ts) = &a.pat.kind
                        && let TupleStructPat { path, elems, .. } = __ts.as_ref()
                        && path.last().map(String::as_str) == Some("Ok")
                        && elems.len() == 1
                        && let PatKind::Tuple {
                            elems: telems,
                            rest_pos: None,
                        } = &elems[0].kind
                        && telems.len() == ret_tup.len()
                    {
                        let mut inf_t = BTreeMap::new();
                        let mut inf_c = BTreeMap::new();
                        for (tp, rte) in telems.iter().zip(ret_tup.iter()) {
                            if let PatKind::Ident { name, .. } = &tp.kind
                                && let Some(ut) = self.unwrap_var_use(&a.body, name, exp_ty)
                            {
                                self.sema.unify_type_expr(
                                    rte,
                                    ut,
                                    &tpl.decl.generics,
                                    &mut inf_t,
                                    &mut inf_c,
                                    tpl.mod_id,
                                    None,
                                );
                            }
                        }
                        if !inf_t.is_empty()
                            && let Some(rt) = self
                                .try_resolve_under(ret_te, tpl.mod_id, None, None, &inf_t, &inf_c)
                        {
                            scrut_exp = Some(rt);
                            break;
                        }
                    }
                }
            }
        }
        if scrut_exp.is_none()
            && let Some(exp_ty) = expected
            && (self.expr_has_unbound_generic_ret(scrutinee)
                || expr_needs_inference_hint(scrutinee))
            && let Some(sty) = arms.iter().find_map(|a| {
                if let PatKind::Ident { name, .. } = &a.pat.kind
                    && name != "None"
                    && self
                        .sema
                        .resolve_enum_variant_path(
                            core::slice::from_ref(name),
                            self.mod_id,
                            self.self_ty,
                        )
                        .is_none()
                    && self
                        .sema
                        .resolve_generic_enum_variant_path(core::slice::from_ref(name), self.mod_id)
                        .is_none()
                {
                    self.unwrap_var_use(&a.body, name, exp_ty)
                } else {
                    None
                }
            })
        {
            scrut_exp = Some(sty);
        }
        let scrut_is_opt_combinator = matches!(
            &scrutinee.kind,
            ExprKind::MethodCall(__mc)
                if { let MethodCallExpr { method, .. } = __mc.as_ref(); matches!(method.as_str(), "and_then" | "map" | "filter") });
        if scrut_exp.is_none()
            && (self.expr_has_unbound_generic_ret(scrutinee)
                || (scrut_needs_hint && !scrut_is_opt_combinator))
        {
            fn infer_pat_concrete_ty(this: &mut BodyChecker<'_>, p: &Pat) -> Option<TypeId> {
                match &p.kind {
                    PatKind::Path(ip) => this
                        .sema
                        .resolve_enum_variant_path(ip, this.mod_id, this.self_ty)
                        .map(|(et, _)| et)
                        .or_else(|| this.sema.resolve_type_path(ip, this.mod_id, this.self_ty)),
                    PatKind::TupleStruct(__ts) => {
                        let TupleStructPat { path: ip, .. } = __ts.as_ref();
                        this.sema
                            .resolve_enum_variant_path(ip, this.mod_id, this.self_ty)
                            .map(|(et, _)| et)
                            .or_else(|| this.sema.resolve_type_path(ip, this.mod_id, this.self_ty))
                    }
                    PatKind::Struct(__sp) => {
                        let StructPat { path: ip, .. } = __sp.as_ref();
                        this.sema
                            .resolve_enum_variant_path(ip, this.mod_id, this.self_ty)
                            .map(|(et, _)| et)
                            .or_else(|| this.sema.resolve_type_path(ip, this.mod_id, this.self_ty))
                    }
                    PatKind::Tuple { elems, .. } if !elems.is_empty() => {
                        let mut tys = Vec::with_capacity(elems.len());
                        for el in elems {
                            tys.push(infer_pat_concrete_ty(this, el)?);
                        }
                        Some(this.sema.types.intern_tuple(tys))
                    }
                    _ => None,
                }
            }
            for a in arms {
                if let PatKind::TupleStruct(__ts) = &a.pat.kind
                    && let TupleStructPat { path, elems, .. } = __ts.as_ref()
                    && elems.len() == 1
                {
                    let outer = path.last().map(String::as_str);
                    let inner_ty = infer_pat_concrete_ty(self, &elems[0]);
                    if let Some(ity) = inner_ty {
                        if outer == Some("Ok")
                            && let Some(res_gid) = self.sema.core_result_gid()
                        {
                            let err_hint = if let TypeKind::Enum(ret_et) =
                                self.sema.types.get(self.ret_ty).clone()
                                && let Some(ev) = ret_et
                                    .variants
                                    .iter()
                                    .find(|v| v.name == "Err" && v.fields.len() == 1)
                            {
                                ev.fields[0].ty
                            } else {
                                TY_UNIT
                            };
                            if let Ok(rt) = self.sema.instantiate_generic_type_mono(
                                res_gid,
                                vec![MonoArg::Type(ity), MonoArg::Type(err_hint)],
                                span,
                            ) {
                                scrut_exp = Some(rt);
                                break;
                            }
                        } else if outer == Some("Some")
                            && let Some(opt_gid) = self.sema.core_option_gid()
                            && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                                opt_gid,
                                vec![MonoArg::Type(ity)],
                                span,
                            )
                        {
                            scrut_exp = Some(ot);
                            break;
                        }
                    }
                }
            }
            if scrut_exp.is_none()
                && let Some(opt_gid) = self.sema.core_option_gid()
            {
                let has_some_ident_arm = arms.iter().any(|a| {
                    matches!(
                        &a.pat.kind,
                        PatKind::TupleStruct(__ts)
                            if { let TupleStructPat { path, elems, .. } = __ts.as_ref(); path.last().map(String::as_str) == Some("Some")
                                && elems.len() == 1
                                && matches!(
                                    &elems[0].kind,
                                    PatKind::Ident { name, subpat: None, .. }
                                        if super::super::ast_util::is_var_path(&a.body, name)
                                ) })
                });
                if has_some_ident_arm {
                    let sibling_ty = arms.iter().find_map(|a| {
                        let is_unit_or_wild =
                            matches!(&a.pat.kind, PatKind::Wildcard | PatKind::Path(_))
                                || matches!(
                                    &a.pat.kind,
                                    PatKind::Ident {
                                        name,
                                        subpat: None,
                                        ..
                                    } if name == "None"
                                );
                        if !is_unit_or_wild {
                            return None;
                        }
                        self.quick_infer_expr_ty(&a.body)
                            .filter(|&t| t != TY_NEVER && !self.sema.types.is_unsized(t))
                    });
                    if let Some(st) = sibling_ty
                        && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                            opt_gid,
                            vec![MonoArg::Type(st)],
                            span,
                        )
                    {
                        scrut_exp = Some(ot);
                    }
                }
            }
        }
        if scrut_exp.is_none()
            && let ExprKind::Tuple(scrut_es) = &scrutinee.kind
            && scrut_es.len() >= 2
            && let Some(exp_ty) = expected
            && let TypeKind::Enum(exp_et) = self.sema.types.get(exp_ty).clone()
            && let Some(some_v) = exp_et
                .variants
                .iter()
                .find(|v| matches!(v.name.as_str(), "Some" | "Ok") && v.fields.len() == 1)
            && let TypeKind::Tuple(exp_tup) = self.sema.types.get(some_v.fields[0].ty).clone()
            && exp_tup.elems.len() == scrut_es.len()
            && let Some(opt_gid) = self.sema.core_option_gid()
        {
            for a in arms {
                if let PatKind::Tuple { elems: pat_es, .. } = &a.pat.kind
                    && pat_es.len() == scrut_es.len()
                    && let ExprKind::Call { callee, args } = &a.body.kind
                    && args.len() == 1
                    && let ExprKind::Path { segs, .. } = &callee.kind
                    && segs.last().map(String::as_str) == Some(some_v.name.as_str())
                    && let ExprKind::Tuple(body_es) = &args[0].kind
                    && body_es.len() == scrut_es.len()
                {
                    let mut elem_opts = Vec::with_capacity(scrut_es.len());
                    let mut ok = true;
                    for (pi, (pe, be)) in pat_es.iter().zip(body_es.iter()).enumerate() {
                        if let PatKind::TupleStruct(__ts) = &pe.kind
                            && let TupleStructPat { path, elems, .. } = __ts.as_ref()
                            && path.last().map(String::as_str) == Some("Some")
                            && elems.len() == 1
                            && let PatKind::Ident {
                                name, subpat: None, ..
                            } = &elems[0].kind
                            && super::super::ast_util::is_var_path(be, name)
                            && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                                opt_gid,
                                vec![MonoArg::Type(exp_tup.elems[pi])],
                                span,
                            )
                        {
                            elem_opts.push(ot);
                        } else {
                            ok = false;
                            break;
                        }
                    }
                    if ok {
                        scrut_exp = Some(self.sema.types.intern_tuple(elem_opts));
                        break;
                    }
                }
            }
        }
        if scrut_exp.is_none()
            && let ExprKind::Tuple(scrut_es) = &scrutinee.kind
            && scrut_es.len() >= 2
            && arms.len() == 1
            && let PatKind::Tuple {
                elems: pat_es,
                rest_pos: None,
            } = &arms[0].pat.kind
            && pat_es.len() == scrut_es.len()
            && scrut_es
                .iter()
                .any(|e| is_untyped_int_expr(e) || super::super::ast_util::is_untyped_float_expr(e))
        {
            let mut elem_tys: Vec<Option<TypeId>> = scrut_es
                .iter()
                .map(|e| {
                    if is_untyped_int_expr(e) || super::super::ast_util::is_untyped_float_expr(e) {
                        None
                    } else {
                        self.quick_infer_expr_ty(e)
                    }
                })
                .collect();
            let mark = self.hint_env.len();
            for (pe, ty_opt) in pat_es.iter().zip(elem_tys.iter()) {
                if let Some(t) = *ty_opt {
                    self.push_pat_hint_bindings(pe, t, "");
                }
            }
            let mut inferred_any = false;
            for (slot, (pe, ty_opt)) in pat_es.iter().zip(elem_tys.iter_mut()).enumerate() {
                if ty_opt.is_none()
                    && let PatKind::Ident {
                        name: bname,
                        subpat: None,
                        ..
                    } = &pe.kind
                    && let Some(ht) = self.scan_expr_for_var_hint(bname, &arms[0].body)
                {
                    let is_int = is_untyped_int_expr(&scrut_es[slot]);
                    let is_float = super::super::ast_util::is_untyped_float_expr(&scrut_es[slot]);
                    let ok = if is_int {
                        self.sema.types.is_int(ht)
                    } else if is_float {
                        self.sema.types.is_float(ht)
                    } else {
                        !self.sema.types.is_unsized(ht)
                    };
                    if ok {
                        *ty_opt = Some(ht);
                        self.hint_env.push((bname.clone(), Some(ht)));
                        inferred_any = true;
                    }
                }
            }
            self.hint_env.truncate(mark);
            if inferred_any && elem_tys.iter().all(Option::is_some) {
                let tys: Vec<TypeId> = elem_tys.into_iter().flatten().collect();
                scrut_exp = Some(self.sema.types.intern_tuple(tys));
            }
        }
        if scrut_exp.is_none()
            && let (is_try_variant, variant_expr) = {
                let mut s = scrutinee;
                while let ExprKind::Block { block, .. } = &s.kind {
                    if block.stmts.is_empty()
                        && let Some(t) = block.tail.as_deref()
                    {
                        s = t;
                    } else {
                        break;
                    }
                }
                match &s.kind {
                    ExprKind::Try(inner) => (true, inner.as_ref()),
                    ExprKind::Match {
                        scrutinee: inner,
                        arms: inner_arms,
                    } if inner_arms.iter().any(|ia| {
                        matches!(
                            &ia.pat.kind,
                            PatKind::TupleStruct(__ts)
                                if { let TupleStructPat { path, elems, .. } = __ts.as_ref(); path.last().map(String::as_str) == Some("Ok")
                                    && elems.len() == 1 })
                    }) =>
                    {
                        (true, inner.as_ref())
                    }
                    _ => (false, s),
                }
            }
            && let Some(data_expr) = match &variant_expr.kind {
                ExprKind::Call { callee, args } if args.len() == 1 => {
                    let is_variant = matches!(
                        &callee.kind,
                        ExprKind::Path { segs, args: __pa }
                            if __pa.ty_args().is_empty()
                                && segs.last().map(String::as_str) == Some("variant")
                    );
                    is_variant.then_some(&args[0])
                }
                ExprKind::MethodCall(__mc)
                    if let MethodCallExpr {
                        receiver,
                        method,
                        ty_args,
                        args,
                        ..
                    } = __mc.as_ref()
                        && method == "variant"
                        && ty_args.is_empty()
                        && args.is_empty() =>
                {
                    Some(receiver.as_ref())
                }
                _ => None,
            }
            && let Some(data_ty) = self.quick_infer_expr_ty(data_expr)
            && let Some(variant_ty) = self
                .sema
                .resolve_assoc_type(data_ty, None, "Variant")
                .or_else(|| {
                    self.sema
                        .types
                        .deref_inner(data_ty)
                        .and_then(|d| self.sema.resolve_assoc_type(d, None, "Variant"))
                })
        {
            for a in arms {
                let tuple_pat = if is_try_variant {
                    Some(&a.pat)
                } else if let PatKind::TupleStruct(__ts) = &a.pat.kind
                    && let TupleStructPat { path, elems, .. } = __ts.as_ref()
                    && path.last().map(String::as_str) == Some("Ok")
                    && elems.len() == 1
                {
                    Some(&elems[0])
                } else {
                    None
                };
                if let Some(tp) = tuple_pat
                    && let PatKind::Tuple { elems, .. } = &tp.kind
                    && elems.len() == 2
                {
                    let t0_opt = match &elems[0].kind {
                        PatKind::Path(ip) => self
                            .sema
                            .resolve_enum_variant_path(ip, self.mod_id, self.self_ty)
                            .map(|(et, _)| et)
                            .or_else(|| self.sema.resolve_type_path(ip, self.mod_id, self.self_ty)),
                        PatKind::Struct(__sp) => {
                            let StructPat { path: ip, .. } = __sp.as_ref();
                            self.sema
                                .resolve_enum_variant_path(ip, self.mod_id, self.self_ty)
                                .map(|(et, _)| et)
                                .or_else(|| {
                                    self.sema.resolve_type_path(ip, self.mod_id, self.self_ty)
                                })
                        }
                        PatKind::TupleStruct(__ts) => {
                            let TupleStructPat { path: ip, .. } = __ts.as_ref();
                            self.sema
                                .resolve_enum_variant_path(ip, self.mod_id, self.self_ty)
                                .map(|(et, _)| et)
                                .or_else(|| {
                                    self.sema.resolve_type_path(ip, self.mod_id, self.self_ty)
                                })
                        }
                        _ => None,
                    };
                    if let Some(t0) = t0_opt {
                        let tup_ty = self.sema.types.intern_tuple(vec![t0, variant_ty]);
                        if is_try_variant {
                            scrut_exp = Some(tup_ty);
                        } else if let Some(res_gid) = self.sema.core_result_gid() {
                            let err_ty = self
                                .sema
                                .resolve_assoc_type(data_ty, None, "Error")
                                .or_else(|| {
                                    self.sema.types.deref_inner(data_ty).and_then(|d| {
                                        self.sema.resolve_assoc_type(d, None, "Error")
                                    })
                                })
                                .or_else(|| {
                                    if let TypeKind::Enum(ret_et) = self.sema.types.get(self.ret_ty)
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
                            if let Ok(rt) = self.sema.instantiate_generic_type_mono(
                                res_gid,
                                vec![MonoArg::Type(tup_ty), MonoArg::Type(err_ty)],
                                span,
                            ) {
                                scrut_exp = Some(rt);
                            }
                        }
                        break;
                    }
                }
            }
        }
        if scrut_exp.is_none()
            && let ExprKind::MethodCall(__mc) = &scrutinee.kind
            && let MethodCallExpr {
                receiver,
                method,
                ty_args,
                args: margs,
                ..
            } = __mc.as_ref()
            && matches!(method.as_str(), "first_chunk" | "last_chunk")
            && ty_args.is_empty()
            && margs.is_empty()
            && let Some(rty) = self.quick_infer_expr_ty(receiver)
            && let Some(opt_gid) = self.sema.core_option_gid()
        {
            let elem_ty = self.sema.vec_elem_ty(rty).or_else(|| {
                let inner = self.sema.types.deref_inner(rty).unwrap_or(rty);
                match self.sema.types.get(inner) {
                    TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                    _ => None,
                }
            });
            let chunk_len = arms.iter().find_map(|a| {
                let PatKind::TupleStruct(__ts) = &a.pat.kind else {
                    return None;
                };
                let TupleStructPat { path, elems, .. } = __ts.as_ref();
                if path.last().map(String::as_str) != Some("Some") || elems.len() != 1 {
                    return None;
                }
                let inner_pat = match &elems[0].kind {
                    PatKind::Ref { inner, .. } => inner.as_ref(),
                    _ => &elems[0],
                };
                match &inner_pat.kind {
                    PatKind::Slice(__sl)
                        if let SlicePat {
                            prefix,
                            rest: None,
                            suffix,
                            ..
                        } = __sl.as_ref() =>
                    {
                        Some((prefix.len() + suffix.len()) as u64)
                    }
                    _ => None,
                }
            });
            if let (Some(et), Some(n)) = (elem_ty, chunk_len) {
                let arr_ty = self.sema.types.intern_array(et, n);
                let arr_ref = self.sema.types.intern_ref(false, arr_ty);
                if let Ok(ot) = self.sema.instantiate_generic_type_mono(
                    opt_gid,
                    vec![MonoArg::Type(arr_ref)],
                    span,
                ) {
                    scrut_exp = Some(ot);
                }
            }
        }
        if scrut_exp.is_none() && self.expr_has_unbound_generic_ret(scrutinee) {
            let mut ok_ty: Option<TypeId> = None;
            let mut err_ty: Option<TypeId> = None;
            let mut some_ty: Option<TypeId> = None;
            let mut has_ok_or_err = false;
            let mut has_some = false;
            let mut cow_borrowed_ty: Option<TypeId> = None;
            for arm in arms {
                let PatKind::TupleStruct(__ts) = &arm.pat.kind else {
                    continue;
                };
                let TupleStructPat {
                    path: ppath,
                    elems: pelems,
                    ..
                } = __ts.as_ref();
                if pelems.len() != 1 {
                    continue;
                }
                let Some(vname) = ppath.last().map(String::as_str) else {
                    continue;
                };
                let PatKind::Ident {
                    name: bname,
                    subpat: None,
                    ..
                } = &pelems[0].kind
                else {
                    continue;
                };
                let inferred = expected
                    .and_then(|exp_ty| self.unwrap_var_use(&arm.body, bname, exp_ty))
                    .or_else(|| self.scan_expr_for_var_hint(bname, &arm.body));
                match vname {
                    "Ok" => {
                        has_ok_or_err = true;
                        if ok_ty.is_none() {
                            ok_ty = inferred;
                        }
                    }
                    "Err" => {
                        has_ok_or_err = true;
                        if err_ty.is_none() {
                            err_ty = inferred;
                        }
                    }
                    "Some" => {
                        has_some = true;
                        if some_ty.is_none() {
                            some_ty = inferred;
                        }
                    }
                    "Borrowed" => {
                        if cow_borrowed_ty.is_none()
                            && let Some(bt) = inferred
                            && let Some(inner) = self.sema.types.deref_inner(bt)
                        {
                            cow_borrowed_ty = Some(inner);
                        }
                    }
                    _ => {}
                }
            }
            if has_ok_or_err
                && let (Some(ot), Some(et)) = (ok_ty, err_ty)
                && let Some(rgid) = self.sema.core_result_gid()
                && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                    rgid,
                    vec![MonoArg::Type(ot), MonoArg::Type(et)],
                    scrutinee.span,
                )
            {
                scrut_exp = Some(rt);
            } else if has_some
                && !has_ok_or_err
                && let Some(st) = some_ty
                && let Some(ogid) = self.sema.core_option_gid()
                && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                    ogid,
                    vec![MonoArg::Type(st)],
                    scrutinee.span,
                )
            {
                scrut_exp = Some(ot);
            } else if !has_ok_or_err
                && !has_some
                && let Some(bt) = cow_borrowed_ty
                && let Some(cgid) = self
                    .sema
                    .core_mod_id
                    .and_then(|cm| self.sema.modules[cm].submodules.get("borrow").copied())
                    .and_then(|bm| self.sema.modules[bm].generic_types.get("Cow").copied())
                && let Ok(ct) = self.sema.instantiate_generic_type_mono(
                    cgid,
                    vec![MonoArg::Type(bt)],
                    scrutinee.span,
                )
            {
                scrut_exp = Some(ct);
            }
        }
        if scrut_exp.is_none()
            && !scrut_is_opt_combinator
            && (scrut_needs_hint || self.expr_has_unbound_generic_ret(scrutinee))
            && let Some(exp) = expected
            && exp != TY_UNIT
            && arms.len() == 2
            && arms.iter().any(|a| {
                let PatKind::TupleStruct(__ts) = &a.pat.kind else {
                    return false;
                }; let TupleStructPat { path, elems, .. } = __ts.as_ref();
                if path.last().map(String::as_str) != Some("Ok") || elems.len() != 1 {
                    return false;
                }
                let PatKind::Ident {
                    name: bname,
                    subpat: None,
                    ..
                } = &elems[0].kind
                else {
                    return false;
                };
                let mut tail_e = &a.body;
                while let ExprKind::Block { block, .. } = &tail_e.kind {
                    if let Some(t) = block.tail.as_deref() {
                        tail_e = t;
                    } else {
                        break;
                    }
                }
                super::super::ast_util::expr_mentions_ident(tail_e, bname)
            })
            && arms.iter().any(|a| {
                matches!(
                    &a.pat.kind,
                    PatKind::TupleStruct(__ts)
                        if { let TupleStructPat { path, elems, .. } = __ts.as_ref(); path.last().map(String::as_str) == Some("Err")
                            && elems.len() == 1 })
            })
            && let Some(res_gid) = self.sema.core_result_gid()
            && let TypeKind::Enum(ret_et) = self.sema.types.get(self.ret_ty).clone()
            && let Some(ev) = ret_et
                .variants
                .iter()
                .find(|v| v.name == "Err" && v.fields.len() == 1)
            && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                res_gid,
                vec![MonoArg::Type(exp), MonoArg::Type(ev.fields[0].ty)],
                span,
            )
        {
            scrut_exp = Some(rt);
        }
        if scrut_exp.is_none()
            && !scrut_is_opt_combinator
            && (scrut_needs_hint || self.expr_has_unbound_generic_ret(scrutinee))
            && let Some(exp) = expected
            && exp != TY_UNIT
            && arms.len() == 2
            && !self.is_inferring_ret
            && self.ret_ty != TY_UNIT
        {
            let mut cf_prefix: Option<&[String]> = None;
            let mut has_continue = false;
            let mut has_break_ret = false;
            for a in arms {
                if let PatKind::TupleStruct(__ts) = &a.pat.kind
                    && let TupleStructPat { path, elems, .. } = __ts.as_ref()
                    && elems.len() == 1
                    && let PatKind::Ident {
                        name: bname,
                        subpat: None,
                        ..
                    } = &elems[0].kind
                {
                    match path.last().map(String::as_str) {
                        Some("Continue") => {
                            let mut tail_e = &a.body;
                            while let ExprKind::Block { block, .. } = &tail_e.kind {
                                if let Some(t) = block.tail.as_deref() {
                                    tail_e = t;
                                } else {
                                    break;
                                }
                            }
                            if super::super::ast_util::is_var_path(tail_e, bname) {
                                has_continue = true;
                                if path.len() >= 2 {
                                    cf_prefix = Some(&path[..path.len() - 1]);
                                }
                            }
                        }
                        Some("Break") => {
                            let mut tail_e = &a.body;
                            while let ExprKind::Block { block, .. } = &tail_e.kind {
                                if let Some(t) = block.tail.as_deref() {
                                    tail_e = t;
                                } else {
                                    break;
                                }
                            }
                            if let ExprKind::Return { value: Some(rv) } = &tail_e.kind
                                && super::super::ast_util::is_var_path(rv, bname)
                            {
                                has_break_ret = true;
                                if cf_prefix.is_none() && path.len() >= 2 {
                                    cf_prefix = Some(&path[..path.len() - 1]);
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
            if has_continue
                && has_break_ret
                && let Some(cf_gid) = cf_prefix
                    .and_then(|p| self.sema.resolve_generic_type_path(p, self.mod_id))
                    .or_else(|| {
                        self.sema.resolve_generic_type_path(
                            &[
                                String::from("core"),
                                String::from("ops"),
                                String::from("ControlFlow"),
                            ],
                            self.mod_id,
                        )
                    })
                && let Ok(cft) = self.sema.instantiate_generic_type_mono(
                    cf_gid,
                    vec![MonoArg::Type(self.ret_ty), MonoArg::Type(exp)],
                    span,
                )
            {
                scrut_exp = Some(cft);
            }
        }
        if scrut_exp.is_none()
            && scrut_needs_hint
            && !scrut_is_opt_combinator
            && self.quick_infer_expr_ty(scrutinee).is_none()
            && let Some(opt_gid) = self.sema.core_option_gid()
        {
            for arm in arms {
                if let PatKind::TupleStruct(__ts) = &arm.pat.kind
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
                    && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                        opt_gid,
                        vec![MonoArg::Type(inner_ty)],
                        span,
                    )
                {
                    scrut_exp = Some(ot);
                    break;
                }
            }
        }
        if scrut_exp.is_none()
            && (scrut_needs_hint
                || self.expr_has_unbound_generic_ret(scrutinee)
                || matches!(
                    &scrutinee.kind,
                    ExprKind::Try(inner) if self.expr_has_unbound_generic_ret(inner)
                ))
        {
            fn infer_direct_pat_ty(bc: &mut BodyChecker<'_>, pat: &Pat) -> Option<TypeId> {
                match &pat.kind {
                    PatKind::Path(segs) => bc
                        .sema
                        .resolve_enum_variant_path(segs, bc.mod_id, bc.self_ty)
                        .map(|(et, _)| et)
                        .or_else(|| bc.resolve_pat_const_path(segs).map(|(_, ty)| ty)),
                    PatKind::Struct(__sp) => {
                        let StructPat { path, .. } = __sp.as_ref();
                        bc.sema
                            .resolve_enum_variant_path(path, bc.mod_id, bc.self_ty)
                            .map(|(et, _)| et)
                            .or_else(|| bc.sema.resolve_type_path(path, bc.mod_id, bc.self_ty))
                    }
                    PatKind::TupleStruct(__ts) => {
                        let TupleStructPat { path, elems, .. } = __ts.as_ref();
                        if path.last().map(String::as_str) == Some("Some")
                            && elems.len() == 1
                            && let Some(inner_ty) = infer_direct_pat_ty(bc, &elems[0])
                            && !bc.sema.types.is_unsized(inner_ty)
                            && let Some(opt_gid) = bc.sema.core_option_gid()
                            && let Ok(ot) = bc.sema.instantiate_generic_type_mono(
                                opt_gid,
                                vec![MonoArg::Type(inner_ty)],
                                pat.span,
                            )
                        {
                            return Some(ot);
                        }
                        bc.sema
                            .resolve_enum_variant_path(path, bc.mod_id, bc.self_ty)
                            .map(|(et, _)| et)
                            .or_else(|| bc.sema.resolve_type_path(path, bc.mod_id, bc.self_ty))
                    }
                    PatKind::Lit(lp) => match lp.as_ref() {
                        LitPat::Byte(_) => Some(TY_U8),
                        LitPat::Char(_) => Some(TY_CHAR),
                        LitPat::Str(_) => Some(TY_STR_REF),
                        LitPat::Bool(_) => Some(TY_BOOL),
                        LitPat::Int {
                            suffix: Some(suf), ..
                        } => Some(bc.sema.int_suffix_to_type(*suf)),
                        LitPat::Float {
                            suffix: Some(FloatSuffix::F32),
                            ..
                        } => Some(TY_F32),
                        LitPat::Float {
                            suffix: Some(FloatSuffix::F64),
                            ..
                        } => Some(TY_F64),
                        _ => None,
                    },
                    PatKind::Or(alts) => alts.iter().find_map(|p| infer_direct_pat_ty(bc, p)),
                    PatKind::Ref { inner, mutable } => infer_direct_pat_ty(bc, inner)
                        .map(|it| bc.sema.types.intern_ref(*mutable, it)),
                    _ => None,
                }
            }
            for arm in arms {
                if let Some(pty) = infer_direct_pat_ty(self, &arm.pat) {
                    scrut_exp = Some(pty);
                    break;
                }
            }
        }
        if let Some(pty) = scrut_exp
            && let ExprKind::Unary {
                op: op @ (UnaryOp::AddrOf | UnaryOp::AddrOfMut),
                ..
            } = &scrutinee.kind
            && !matches!(self.sema.types.get(pty), TypeKind::Ref { .. })
        {
            scrut_exp = Some(self.sema.types.intern_ref(*op == UnaryOp::AddrOfMut, pty));
        }
        let hs = if scrut_exp.is_none()
            && deferred_assert_pair.is_none()
            && let ExprKind::Tuple(es) = &scrutinee.kind
            && es.len() == 2
            && let Some((n0, n1, arm_body)) = arms.iter().find_map(|a| {
                let PatKind::Tuple { elems, .. } = &a.pat.kind else {
                    return None;
                };
                if elems.len() != 2 {
                    return None;
                }
                let (
                    PatKind::Ident {
                        name: p0,
                        subpat: None,
                        ..
                    },
                    PatKind::Ident {
                        name: p1,
                        subpat: None,
                        ..
                    },
                ) = (&elems[0].kind, &elems[1].kind)
                else {
                    return None;
                };
                Some((p0.as_str(), p1.as_str(), &a.body))
            })
            && {
                let n0_need = expr_needs_inference_hint(&es[0]);
                let n1_need = expr_needs_inference_hint(&es[1]);
                n0_need || n1_need
            } {
            let e0_need =
                expr_needs_inference_hint(&es[0]) && self.quick_infer_expr_ty(&es[0]).is_none();
            let e1_need =
                expr_needs_inference_hint(&es[1]) && self.quick_infer_expr_ty(&es[1]).is_none();
            let (h0, h1) = if e0_need && !e1_need {
                let h1 = self.check_expr(&es[1], None)?;
                let mark = self.hint_env.len();
                self.hint_env.push((String::from(n1), Some(h1.ty)));
                let h0_exp = self.scan_expr_for_var_hint(n0, arm_body);
                self.hint_env.truncate(mark);
                let h0 = self.check_expr(&es[0], h0_exp)?;
                (h0, h1)
            } else {
                let h0 = self.check_expr(&es[0], None)?;
                let h1_exp = if e1_need {
                    let mark = self.hint_env.len();
                    self.hint_env.push((String::from(n0), Some(h0.ty)));
                    let res = self.scan_expr_for_var_hint(n1, arm_body);
                    self.hint_env.truncate(mark);
                    res
                } else {
                    None
                };
                let h1 = self.check_expr(&es[1], h1_exp)?;
                (h0, h1)
            };
            let tup_ty = self.sema.types.intern_tuple(vec![h0.ty, h1.ty]);
            HirExpr {
                kind: HirExprKind::TupleInit(vec![h0, h1]),
                ty: tup_ty,
                span: scrutinee.span,
            }
        } else {
            let scrut_exp = scrut_exp.or_else(|| {
                // Infer missing generic param of a 2-param enum variant scrutinee
                // (e.g. `match Right(1337u32) { Left(v) => v, Right(e) => return Right(e) }`).
                let ExprKind::Call { callee, args } = &scrutinee.kind else {
                    return None;
                };
                if args.len() != 1 {
                    return None;
                }
                let ExprKind::Path { segs, args: __pa } = &callee.kind else {
                    return None;
                };
                let parent_ty_args = __pa.parent_ty_args();
                let ty_args = __pa.ty_args();
                if !parent_ty_args.is_empty() || !ty_args.is_empty() {
                    return None;
                }
                let (egid, vidx) = self
                    .sema
                    .resolve_generic_enum_variant_path(segs, self.mod_id)?;
                let tpl = self.sema.generic_types[egid.0 as usize].clone();
                if tpl.generics.len() != 2 {
                    return None;
                }
                let GenericTypeKind::Enum(ed) = &tpl.kind else {
                    return None;
                };
                let StructKind::Tuple(fte_list) = &ed.variants[vidx].kind else {
                    return None;
                };
                if fte_list.len() != 1 {
                    return None;
                }
                let mut inf_types: BTreeMap<String, TypeId> = BTreeMap::new();
                let mut inf_consts: BTreeMap<String, (i128, TypeId)> = BTreeMap::new();
                if let Some(aty) = self.quick_infer_expr_ty(&args[0]) {
                    self.sema.unify_type_expr(
                        &fte_list[0].ty,
                        aty,
                        &tpl.generics,
                        &mut inf_types,
                        &mut inf_consts,
                        tpl.mod_id,
                        None,
                    );
                }
                for arm in arms {
                    let PatKind::TupleStruct(__ts) = &arm.pat.kind else {
                        continue;
                    };
                    let TupleStructPat {
                        path: ppath,
                        elems: pelems,
                        ..
                    } = __ts.as_ref();
                    if pelems.len() != 1 {
                        continue;
                    }
                    let PatKind::Ident {
                        name: bname,
                        subpat: None,
                        ..
                    } = &pelems[0].kind
                    else {
                        continue;
                    };
                    let Some(avname) = ppath.last() else {
                        continue;
                    };
                    let Some(avar) = ed.variants.iter().find(|v| v.name == *avname) else {
                        continue;
                    };
                    let StructKind::Tuple(aftes) = &avar.kind else {
                        continue;
                    };
                    if aftes.len() != 1 {
                        continue;
                    }
                    if let Some(exp_ty) = expected
                        && let Some(bt) = self.unwrap_var_use(&arm.body, bname, exp_ty)
                    {
                        self.sema.unify_type_expr(
                            &aftes[0].ty,
                            bt,
                            &tpl.generics,
                            &mut inf_types,
                            &mut inf_consts,
                            tpl.mod_id,
                            None,
                        );
                    }
                }
                if inf_types.len() == 2
                    && let (GenericParam::Type(__tp), GenericParam::Type(__tp2)) =
                        (&tpl.generics[0], &tpl.generics[1])
                    && let TypeGenericParam { name: g1, .. } = __tp2.as_ref()
                    && let TypeGenericParam { name: g0, .. } = __tp.as_ref()
                    && let (Some(&t0), Some(&t1)) =
                        (inf_types.get(g0.as_str()), inf_types.get(g1.as_str()))
                {
                    return self
                        .sema
                        .instantiate_generic_type_mono(
                            egid,
                            vec![MonoArg::Type(t0), MonoArg::Type(t1)],
                            scrutinee.span,
                        )
                        .ok();
                }
                None
            });
            let prev_try_err = self.try_err_hint;
            if scrut_exp.is_none()
                && arms.iter().any(|a| {
                    matches!(
                        &a.pat.kind,
                        PatKind::TupleStruct(__ts)
                            if { let TupleStructPat { path, elems, .. } = __ts.as_ref(); path.last().map(String::as_str) == Some("Err")
                                && elems.len() == 1 }) && matches!(&a.body.kind, ExprKind::Return { value: Some(_) })
                })
                && let TypeKind::Enum(ret_et) = self.sema.types.get(self.ret_ty).clone()
                && let Some(ev) = ret_et
                    .variants
                    .iter()
                    .find(|v| v.name == "Err" && v.fields.len() == 1)
            {
                self.try_err_hint = Some(ev.fields[0].ty);
            }
            let scrut_exp = if scrut_exp.is_none()
                && let Some(exp_ty) = expected
                && matches!(self.sema.types.get(exp_ty), TypeKind::Tuple(_))
                && arms.iter().any(|a| {
                    if let (
                        PatKind::Tuple {
                            elems: pe,
                            rest_pos: None,
                        },
                        ExprKind::Tuple(ee),
                    ) = (&a.pat.kind, &a.body.kind)
                        && pe.len() == ee.len()
                        && !pe.is_empty()
                    {
                        pe.iter().zip(ee.iter()).all(|(p, e)| {
                            matches!(
                                &p.kind,
                                PatKind::Ident { name, subpat: None, .. }
                                    if super::super::ast_util::is_var_path(e, name)
                            )
                        })
                    } else {
                        false
                    }
                }) {
                Some(exp_ty)
            } else {
                scrut_exp
            };
            let scrut_exp = if scrut_exp.is_none()
                && let Some(exp_ty) = expected
                && !self.sema.types.is_unsized(exp_ty)
                && arms.len() == 1
                && let PatKind::Or(alts) = &arms[0].pat.kind
                && alts.len() == 2
                && let (PatKind::TupleStruct(__ts), PatKind::TupleStruct(__ts3)) =
                    (&alts[0].kind, &alts[1].kind)
                && let TupleStructPat {
                    path: p1,
                    elems: e1,
                    ..
                } = __ts3.as_ref()
                && let TupleStructPat {
                    path: p0,
                    elems: e0,
                    ..
                } = __ts.as_ref()
                && e0.len() == 1
                && e1.len() == 1
                && let (
                    PatKind::Ident {
                        name: n0,
                        subpat: None,
                        ..
                    },
                    PatKind::Ident {
                        name: n1,
                        subpat: None,
                        ..
                    },
                ) = (&e0[0].kind, &e1[0].kind)
                && n0 == n1
                && super::super::ast_util::is_var_path(&arms[0].body, n0)
                && let Some(target_gid) =
                    match (p0.last().map(String::as_str), p1.last().map(String::as_str)) {
                        (Some("Ok"), Some("Err")) | (Some("Err"), Some("Ok")) => {
                            self.sema.core_result_gid()
                        }
                        (Some("Break"), Some("Continue")) | (Some("Continue"), Some("Break")) => {
                            self.sema
                                .core_mod_id
                                .and_then(|cm| self.sema.modules[cm].submodules.get("ops").copied())
                                .and_then(|om| {
                                    self.sema.modules[om]
                                        .generic_types
                                        .get("ControlFlow")
                                        .copied()
                                })
                        }
                        _ => None,
                    } {
                self.sema
                    .instantiate_generic_type_mono(
                        target_gid,
                        vec![MonoArg::Type(exp_ty), MonoArg::Type(exp_ty)],
                        scrutinee.span,
                    )
                    .ok()
            } else {
                scrut_exp
            };
            let prev_prov_err = self.provisional_result_err;
            if scrut_exp.is_none()
                && self.provisional_result_err.is_none()
                && {
                    let mut cur = scrutinee;
                    while let ExprKind::Block { block, .. } = &cur.kind {
                        if block.stmts.is_empty()
                            && let Some(t) = block.tail.as_deref()
                        {
                            cur = t;
                        } else {
                            break;
                        }
                    }
                    matches!(
                        &cur.kind,
                        ExprKind::Call { callee, args }
                            if args.is_empty()
                                && matches!(
                                    &callee.kind,
                                    ExprKind::Closure { params, ret: None, .. }
                                        if params.is_empty()
                                )
                    )
                }
                && let Some(outer_err) = expected
                    .or((!self.is_inferring_ret).then_some(self.ret_ty))
                    .and_then(|et| {
                        let TypeKind::Enum(en) = self.sema.types.get(et) else {
                            return None;
                        };
                        en.variants
                            .iter()
                            .find(|v| v.name == "Err" && v.fields.len() == 1)
                            .map(|v| v.fields[0].ty)
                    })
                && arms.iter().any(|a| {
                    if let PatKind::TupleStruct(__ts) = &a.pat.kind && let TupleStructPat { path, elems, .. } = __ts.as_ref()
                        && path.last().map(String::as_str) == Some("Err")
                        && elems.len() == 1
                        && let PatKind::Ident {
                            name: ename,
                            subpat: None,
                            ..
                        } = &elems[0].kind
                    {
                        fn tail_returns_err_var(e: &Expr, vname: &str) -> bool {
                            match &e.kind {
                                ExprKind::Block { block, .. } => block
                                    .tail
                                    .as_deref()
                                    .is_some_and(|t| tail_returns_err_var(t, vname)),
                                ExprKind::Return { value: Some(rv) } => {
                                    tail_returns_err_var(rv, vname)
                                }
                                ExprKind::Call { callee, args } if args.len() == 1 => {
                                    matches!(
                                        &callee.kind,
                                        ExprKind::Path { segs, .. }
                                            if segs.last().map(String::as_str) == Some("Err")
                                    ) && (super::super::ast_util::is_var_path(&args[0], vname)
                                        || matches!(
                                            &args[0].kind,
                                            ExprKind::MethodCall(__mc)
                                                if { let MethodCallExpr { receiver, method, args: ma, .. } = __mc.as_ref(); method == "into"
                                                    && ma.is_empty()
                                                    && super::super::ast_util::is_var_path(receiver, vname) }))
                                }
                                _ => false,
                            }
                        }
                        tail_returns_err_var(&a.body, ename)
                    } else {
                        false
                    }
                })
            {
                self.provisional_result_err = Some(outer_err);
                if self.try_err_hint.is_none() {
                    self.try_err_hint = Some(outer_err);
                }
            }
            let res = if scrut_exp.is_none()
                && let Some((known_is_left, known_expr, other_expr, ref_l, ref_r)) =
                    deferred_assert_pair
            {
                let hk_res = self.check_expr(known_expr, None);
                match hk_res {
                    Ok(hk) => {
                        let kt = hk.ty;
                        let seq_et = self.sema.vec_elem_ty(kt).or_else(|| {
                            let inner = self.sema.types.deref_inner(kt).unwrap_or(kt);
                            self.sema.vec_elem_ty(inner).or_else(|| {
                                match self.sema.types.get(inner) {
                                    TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => {
                                        Some(*e)
                                    }
                                    _ => {
                                        let (ogid, margs) =
                                            self.sema.mono_type_origin.get(&inner)?;
                                        let tn =
                                            self.sema.generic_types[ogid.0 as usize].name.as_str();
                                        if tn == "Cow"
                                            && let Some(&MonoArg::Type(bt)) = margs.first()
                                            && let TypeKind::Slice(e) = *self.sema.types.get(bt)
                                        {
                                            Some(e)
                                        } else {
                                            None
                                        }
                                    }
                                }
                            })
                        });
                        let adapted_other = match &other_expr.kind {
                            ExprKind::Array(aes)
                                if !matches!(
                                    self.sema.types.get(kt),
                                    TypeKind::Array { .. } | TypeKind::Slice(_)
                                ) && let Some(et) = seq_et =>
                            {
                                self.sema.types.intern_array(et, aes.len() as u64)
                            }
                            ExprKind::Unary {
                                op: op @ (UnaryOp::AddrOf | UnaryOp::AddrOfMut),
                                expr: inner,
                            } if let ExprKind::Array(aes) = &inner.kind
                                && !matches!(
                                    self.sema.types.get(kt),
                                    TypeKind::Ref { inner: ri, .. }
                                        if matches!(
                                            self.sema.types.get(*ri),
                                            TypeKind::Array { .. } | TypeKind::Slice(_)
                                        )
                                )
                                && let Some(et) = seq_et =>
                            {
                                let arr = self.sema.types.intern_array(et, aes.len() as u64);
                                self.sema.types.intern_ref(*op == UnaryOp::AddrOfMut, arr)
                            }
                            _ => kt,
                        };
                        match self.check_expr(other_expr, Some(adapted_other)) {
                            Ok(ho) => {
                                let rk_ty = self.sema.types.intern_ref(false, hk.ty);
                                let ro_ty = self.sema.types.intern_ref(false, ho.ty);
                                let (k_span, o_span) = if known_is_left {
                                    (ref_l.span, ref_r.span)
                                } else {
                                    (ref_r.span, ref_l.span)
                                };
                                let hrk = HirExpr {
                                    kind: HirExprKind::Unary {
                                        op: UnaryOp::AddrOf,
                                        expr: Box::new(hk),
                                    },
                                    ty: rk_ty,
                                    span: k_span,
                                };
                                let hro = HirExpr {
                                    kind: HirExprKind::Unary {
                                        op: UnaryOp::AddrOf,
                                        expr: Box::new(ho),
                                    },
                                    ty: ro_ty,
                                    span: o_span,
                                };
                                let (e0, e1, t0, t1) = if known_is_left {
                                    (hrk, hro, rk_ty, ro_ty)
                                } else {
                                    (hro, hrk, ro_ty, rk_ty)
                                };
                                let tup_ty = self.sema.types.intern_tuple(vec![t0, t1]);
                                Ok(HirExpr {
                                    kind: HirExprKind::TupleInit(vec![e0, e1]),
                                    ty: tup_ty,
                                    span: scrutinee.span,
                                })
                            }
                            Err(e) => Err(e),
                        }
                    }
                    Err(e) => Err(e),
                }
            } else if scrut_exp.is_none()
                && self
                    .solved_hint(crate::rust::sema::infer_cx::solve_expr::expr_key(scrutinee))
                    .is_none()
                && matches!(
                    &scrutinee.kind,
                    ExprKind::Call { .. }
                        | ExprKind::MethodCall(_)
                        | ExprKind::Try(_)
                        | ExprKind::Field { .. }
                )
                && let solved =
                    crate::rust::sema::infer_cx::solve_expr::solve_match_scrutinee_call_hints(
                        self, scrutinee, arms,
                    )
                && !solved.is_empty()
            {
                let prev_hints = core::mem::replace(&mut self.solved_call_hints, solved);
                let r = self.check_expr(scrutinee, None);
                self.solved_call_hints = prev_hints;
                r
            } else {
                self.check_expr(scrutinee, scrut_exp)
            };
            self.provisional_result_err = prev_prov_err;
            self.try_err_hint = prev_try_err;
            res?
        };
        let hs = self.maybe_deref_slice_scrutinee(scrutinee, hs);
        self.check_match_arms(hs, arms, expected, span)
    }
}
