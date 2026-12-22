//! Channel constructor hint inference.

use super::*;

impl<'a> BodyChecker<'a> {
    pub(in super::super) fn infer_channel_ctor_hint(
        &mut self,
        tx_name: &str,
        rx_name: Option<&str>,
        init: &Expr,
        rem_stmts: &[Stmt],
        tail: Option<&Expr>,
        block_expected: Option<TypeId>,
    ) -> Option<TypeId> {
        let ExprKind::Call { callee, .. } = &init.kind else {
            return None;
        };
        let ExprKind::Path { segs, args: __pa } = &callee.kind else {
            return None;
        };
        let ty_args = __pa.ty_args();
        if !ty_args.is_empty() {
            return None;
        }
        let fname = segs.last()?.as_str();
        if !matches!(
            fname,
            "channel" | "sync_channel" | "oneshot" | "unbounded" | "bounded"
        ) {
            return None;
        }
        let mut msg_ty = self
            .scan_stmts_for_method_args(
                tx_name,
                &["send", "try_send", "blocking_send", "unbounded_send"],
                1,
                rem_stmts,
                tail,
                false,
            )
            .and_then(|ts| ts.into_iter().next())
            .or_else(|| {
                self.infer_generic_enum_from_push_args(
                    tx_name,
                    &["send", "try_send", "blocking_send", "unbounded_send"],
                    rem_stmts,
                    false,
                    init.span,
                )
            });
        if msg_ty.is_none()
            && let Some(rx) = rx_name
        {
            // Trace `let rx_iter = rx.into_iter()...filter_map(|e| ...(e, ...));`
            // followed by `let f = |(entry, _): (DirEntry, _)| ...; ... rx_iter...for_each(f)`.
            fn rx_iter_slot(e: &Expr, rx: &str) -> Option<Option<usize>> {
                match &e.kind {
                    ExprKind::MethodCall(__mc) => {
                        let MethodCallExpr {
                            receiver,
                            method,
                            args,
                            ..
                        } = __mc.as_ref();
                        if method == "into_iter" && args.is_empty() && is_var_path(receiver, rx) {
                            return Some(None);
                        }
                        let base = rx_iter_slot(receiver, rx)?;
                        if matches!(method.as_str(), "par_bridge" | "filter" | "inspect") {
                            return Some(base);
                        }
                        if matches!(method.as_str(), "map" | "filter_map")
                            && args.len() == 1
                            && let ExprKind::Closure { params, body, .. } = &args[0].kind
                            && params.len() == 1
                            && let PatKind::Ident {
                                name: ename,
                                subpat: None,
                                ..
                            } = &params[0].pat.kind
                        {
                            fn find_tuple_slot(ex: &Expr, v: &str) -> Option<usize> {
                                match &ex.kind {
                                    ExprKind::Tuple(es) => {
                                        es.iter().position(|x| is_var_path(x, v))
                                    }
                                    ExprKind::MethodCall(__mc)
                                        if let MethodCallExpr { method, args, .. } =
                                            __mc.as_ref()
                                            && method == "map"
                                            && args.len() == 1
                                            && let ExprKind::Closure { body, .. } =
                                                &args[0].kind =>
                                    {
                                        find_tuple_slot(body, v)
                                    }
                                    ExprKind::Block { block, .. } => {
                                        block.tail.as_deref().and_then(|t| find_tuple_slot(t, v))
                                    }
                                    _ => None,
                                }
                            }
                            if let Some(slot) = find_tuple_slot(body, ename) {
                                return Some(Some(slot));
                            }
                        }
                        None
                    }
                    _ => None,
                }
            }
            let mut rx_vars: Vec<(String, Option<usize>)> = Vec::new();
            let mut typed_closures: Vec<(String, TypeId)> = Vec::new();
            for st in rem_stmts {
                if let StmtKind::Let(__ls) = &st.kind
                    && let LetStmt {
                        pat:
                            Pat {
                                kind:
                                    PatKind::Ident {
                                        name: vname,
                                        subpat: None,
                                        ..
                                    },
                                ..
                            },
                        init: Some(ie),
                        ..
                    } = __ls.as_ref()
                {
                    if let Some(slot) = rx_iter_slot(ie, rx) {
                        rx_vars.push((vname.clone(), slot));
                    } else if let ExprKind::Closure { params, .. } = &ie.kind
                        && params.len() == 1
                        && let Some(pte) = &params[0].ty
                        && !type_expr_has_infer(pte)
                        && let Ok(pty) = self.sema.resolve_type(pte, self.mod_id, self.self_ty)
                    {
                        typed_closures.push((vname.clone(), pty));
                    }
                }
            }
            fn find_for_each_arg<'a>(rx_v: &str, e: &'a Expr) -> Option<&'a Expr> {
                match &e.kind {
                    ExprKind::MethodCall(__mc) => {
                        let MethodCallExpr {
                            receiver,
                            method,
                            args,
                            ..
                        } = __mc.as_ref();
                        if method == "for_each" && args.len() == 1 {
                            let mut cur = receiver.as_ref();
                            while let ExprKind::MethodCall(__mc) = &cur.kind
                                && let MethodCallExpr {
                                    receiver: r2,
                                    method: m2,
                                    ..
                                } = __mc.as_ref()
                                && matches!(m2.as_str(), "filter" | "inspect" | "par_bridge")
                            {
                                cur = r2.as_ref();
                            }
                            if is_var_path(cur, rx_v) {
                                return Some(&args[0]);
                            }
                        }
                        find_for_each_arg(rx_v, receiver)
                            .or_else(|| args.iter().find_map(|a| find_for_each_arg(rx_v, a)))
                    }
                    ExprKind::If {
                        then_blk,
                        else_expr,
                        ..
                    } => then_blk
                        .tail
                        .as_deref()
                        .and_then(|t| find_for_each_arg(rx_v, t))
                        .or_else(|| {
                            then_blk.stmts.iter().find_map(|s| match &s.kind {
                                StmtKind::Expr { expr, .. } => find_for_each_arg(rx_v, expr),
                                _ => None,
                            })
                        })
                        .or_else(|| {
                            else_expr
                                .as_deref()
                                .and_then(|el| find_for_each_arg(rx_v, el))
                        }),
                    ExprKind::IfLet(__il) => {
                        let IfLetExpr {
                            then_blk,
                            else_expr,
                            ..
                        } = __il.as_ref();
                        then_blk
                            .tail
                            .as_deref()
                            .and_then(|t| find_for_each_arg(rx_v, t))
                            .or_else(|| {
                                then_blk.stmts.iter().find_map(|s| match &s.kind {
                                    StmtKind::Expr { expr, .. } => find_for_each_arg(rx_v, expr),
                                    _ => None,
                                })
                            })
                            .or_else(|| {
                                else_expr
                                    .as_deref()
                                    .and_then(|el| find_for_each_arg(rx_v, el))
                            })
                    }
                    ExprKind::Block { block, .. } => block
                        .stmts
                        .iter()
                        .find_map(|s| match &s.kind {
                            StmtKind::Expr { expr, .. } => find_for_each_arg(rx_v, expr),
                            _ => None,
                        })
                        .or_else(|| {
                            block
                                .tail
                                .as_deref()
                                .and_then(|t| find_for_each_arg(rx_v, t))
                        }),
                    _ => None,
                }
            }
            for (rv, slot_opt) in &rx_vars {
                let fe_arg = rem_stmts
                    .iter()
                    .find_map(|st| match &st.kind {
                        StmtKind::Expr { expr, .. } => find_for_each_arg(rv, expr),
                        _ => None,
                    })
                    .or_else(|| tail.and_then(|t| find_for_each_arg(rv, t)));
                if let Some(arg) = fe_arg
                    && let ExprKind::Path { segs: asegs, .. } = &arg.kind
                    && asegs.len() == 1
                    && let Some(&(_, pty)) = typed_closures.iter().find(|(n, _)| n == &asegs[0])
                {
                    let extracted = match (slot_opt, self.sema.types.get(pty)) {
                        (Some(slot), TypeKind::Tuple(tt)) => tt.elems.get(*slot).copied(),
                        (None, _) => Some(pty),
                        _ => None,
                    };
                    if extracted.is_some() {
                        msg_ty = extracted;
                        break;
                    }
                }
            }
        }
        if msg_ty.is_none()
            && let Some(rx) = rx_name
        {
            fn is_rx_await(e: &Expr, rx: &str) -> bool {
                matches!(
                    &e.kind,
                    ExprKind::Field { base, field: FieldName::Named(fnm) }
                        if fnm == "await" && is_var_path(base, rx)
                )
            }
            fn is_rx_select_init(e: &Expr, rx: &str) -> bool {
                if is_var_path(e, rx) {
                    return true;
                }
                if let ExprKind::MethodCall(__mc) = &e.kind
                    && let MethodCallExpr {
                        receiver,
                        method,
                        args,
                        ..
                    } = __mc.as_ref()
                    && args.is_empty()
                    && matches!(method.as_str(), "fuse" | "recv" | "next")
                {
                    return is_rx_select_init(receiver, rx);
                }
                false
            }
            fn find_var_expected_in_expr(
                e: &Expr,
                var_name: &str,
                exp: TypeId,
                this: &mut BodyChecker<'_>,
            ) -> Option<TypeId> {
                if is_var_path(e, var_name) {
                    return Some(exp);
                }
                match &e.kind {
                    ExprKind::Block { block, .. } => block
                        .tail
                        .as_deref()
                        .and_then(|t| find_var_expected_in_expr(t, var_name, exp, this)),
                    ExprKind::Call { callee, args } if args.len() == 1 => {
                        if let ExprKind::Path { segs, .. } = &callee.kind
                            && let Some(vname) = segs.last()
                            && let TypeKind::Enum(et) = this.sema.types.get(exp).clone()
                            && let Some(v) = et
                                .variants
                                .iter()
                                .find(|v| v.name == *vname && v.fields.len() == 1)
                        {
                            return find_var_expected_in_expr(
                                &args[0],
                                var_name,
                                v.fields[0].ty,
                                this,
                            );
                        }
                        None
                    }
                    ExprKind::MethodCall(__mc)
                        if let MethodCallExpr {
                            receiver, method, ..
                        } = __mc.as_ref()
                            && matches!(
                                method.as_str(),
                                "unwrap"
                                    | "expect"
                                    | "unwrap_or"
                                    | "unwrap_or_else"
                                    | "unwrap_or_default"
                            ) =>
                    {
                        if is_var_path(receiver, var_name) {
                            return Some(exp);
                        }
                        None
                    }
                    ExprKind::Try(inner) => {
                        if is_var_path(inner, var_name) {
                            return Some(exp);
                        }
                        None
                    }
                    _ => None,
                }
            }
            fn find_select_rx_expected(
                block: &Block,
                rx: &str,
                exp: TypeId,
                this: &mut BodyChecker<'_>,
            ) -> Option<TypeId> {
                let tail = block.tail.as_deref()?;
                let ExprKind::Match {
                    scrutinee: m_scrut,
                    arms: m_arms,
                } = &tail.kind
                else {
                    return None;
                };
                let ExprKind::Path { segs: msegs, .. } = &m_scrut.kind else {
                    return None;
                };
                if msegs.len() != 1 {
                    return None;
                }
                let sel_var = &msegs[0];
                let mut rx_variant: Option<String> = None;
                for st in &block.stmts {
                    if let StmtKind::Let(__ls) = &st.kind
                        && let LetStmt {
                            pat:
                                Pat {
                                    kind:
                                        PatKind::Ident {
                                            name, subpat: None, ..
                                        },
                                    ..
                                },
                            init:
                                Some(Expr {
                                    kind: ExprKind::Block { block: ib, .. },
                                    ..
                                }),
                            ..
                        } = __ls.as_ref()
                        && name == sel_var
                    {
                        for ist in &ib.stmts {
                            if let StmtKind::Let(__ls) = &ist.kind
                                && let LetStmt {
                                    pat:
                                        Pat {
                                            kind:
                                                PatKind::Ident {
                                                    name: vname,
                                                    subpat: None,
                                                    ..
                                                },
                                            ..
                                        },
                                    init: Some(vie),
                                    ..
                                } = __ls.as_ref()
                                && is_rx_select_init(vie, rx)
                            {
                                rx_variant = Some(vname.clone());
                                break;
                            }
                        }
                        if rx_variant.is_none() {
                            // `futures::select!` with bare `rx` (no `let mut _0 = ...`):
                            // find `let mut _0 = |__cx| { let mut rx = ...; ... }` inside `__poll_fn`.
                            for ist in &ib.stmts {
                                if let StmtKind::Let(__ls) = &ist.kind
                                    && let LetStmt {
                                        init:
                                            Some(Expr {
                                                kind: ExprKind::Closure { body: pf_body, .. },
                                                ..
                                            }),
                                        ..
                                    } = __ls.as_ref()
                                    && let ExprKind::Block { block: pfb, .. } = &pf_body.kind
                                {
                                    for pst in &pfb.stmts {
                                        if let StmtKind::Let(__ls) = &pst.kind && let LetStmt {
                                            pat:
                                                Pat {
                                                    kind:
                                                        PatKind::Ident {
                                                            name: vname,
                                                            subpat: None,
                                                            ..
                                                        },
                                                    ..
                                                },
                                            init:
                                                Some(Expr {
                                                    kind: ExprKind::Closure { body: cb_body, .. },
                                                    ..
                                                }),
                                            ..
                                        } = __ls.as_ref()
                                            && let ExprKind::Block { block: cbb, .. } =
                                                &cb_body.kind
                                            && cbb.stmts.iter().any(|cst| {
                                                matches!(
                                                    &cst.kind,
                                                    StmtKind::Let(__ls) if matches!(__ls.as_ref(), LetStmt {
                                                        pat: Pat {
                                                            kind: PatKind::Ident { name: bn, .. },
                                                            ..
                                                        },
                                                        ..
                                                    } if bn == rx))
                                            })
                                        {
                                            rx_variant = Some(vname.clone());
                                            break;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                let rx_var = rx_variant?;
                let inner_arms: &[MatchArm] = if let Some(ready_arm) = m_arms.iter().find(|a| {
                    matches!(
                        &a.pat.kind,
                        PatKind::TupleStruct(__ts)
                            if { let TupleStructPat { path, elems, .. } = __ts.as_ref(); path.last().map(String::as_str) == Some("Ready") && elems.len() == 1 })
                }) && let ExprKind::Match {
                    arms: sub_arms, ..
                } = &ready_arm.body.kind
                {
                    sub_arms
                } else {
                    m_arms
                };
                for arm in inner_arms {
                    if let PatKind::TupleStruct(__ts) = &arm.pat.kind
                        && let TupleStructPat { path, elems, .. } = __ts.as_ref()
                        && path.last().map(String::as_str) == Some(rx_var.as_str())
                        && elems.len() == 1
                        && let PatKind::Ident {
                            name: resp_name,
                            subpat: None,
                            ..
                        } = &elems[0].kind
                    {
                        let mut cur = &arm.body;
                        while let ExprKind::Block { block: ab, .. } = &cur.kind
                            && let Some(at) = ab.tail.as_deref()
                        {
                            cur = at;
                        }
                        if let ExprKind::Match {
                            scrutinee: r_scrut,
                            arms: r_arms,
                        } = &cur.kind
                            && is_var_path(r_scrut, resp_name)
                        {
                            for rarm in r_arms {
                                if let PatKind::TupleStruct(__ts) = &rarm.pat.kind
                                    && let TupleStructPat {
                                        path: rp,
                                        elems: re,
                                        ..
                                    } = __ts.as_ref()
                                    && matches!(rp.last().map(String::as_str), Some("Ok" | "Some"))
                                    && re.len() == 1
                                    && let PatKind::Ident {
                                        name: inner_v,
                                        subpat: None,
                                        ..
                                    } = &re[0].kind
                                    && let Some(t) =
                                        find_var_expected_in_expr(&rarm.body, inner_v, exp, this)
                                {
                                    return Some(t);
                                }
                            }
                        }
                        if let Some(t) = find_var_expected_in_expr(cur, resp_name, exp, this) {
                            return Some(t);
                        }
                    }
                }
                None
            }
            fn find_rx_await_expected(
                e: &Expr,
                rx: &str,
                exp: TypeId,
                this: &mut BodyChecker<'_>,
            ) -> Option<TypeId> {
                if is_rx_await(e, rx) {
                    return if let TypeKind::Enum(et) = this.sema.types.get(exp)
                        && let Some(ok_v) = et.variants.iter().find(|v| {
                            matches!(v.name.as_str(), "Ok" | "Some") && v.fields.len() == 1
                        }) {
                        Some(ok_v.fields[0].ty)
                    } else {
                        Some(exp)
                    };
                }
                match &e.kind {
                    ExprKind::Block { block, .. } => {
                        if let Some(t) = find_select_rx_expected(block, rx, exp, this) {
                            return Some(t);
                        }
                        block
                            .tail
                            .as_deref()
                            .and_then(|t| find_rx_await_expected(t, rx, exp, this))
                    }
                    ExprKind::Call { callee, args } if args.len() == 1 => {
                        if let ExprKind::Path { segs, .. } = &callee.kind
                            && let Some(vname) = segs.last()
                            && let TypeKind::Enum(et) = this.sema.types.get(exp).clone()
                            && let Some(v) = et
                                .variants
                                .iter()
                                .find(|v| v.name == *vname && v.fields.len() == 1)
                        {
                            return find_rx_await_expected(&args[0], rx, v.fields[0].ty, this);
                        }
                        None
                    }
                    ExprKind::MethodCall(__mc)
                        if let MethodCallExpr {
                            receiver, method, ..
                        } = __mc.as_ref()
                            && matches!(
                                method.as_str(),
                                "unwrap"
                                    | "expect"
                                    | "unwrap_or"
                                    | "unwrap_or_else"
                                    | "unwrap_or_default"
                            ) =>
                    {
                        if is_rx_await(receiver, rx) {
                            return Some(exp);
                        }
                        None
                    }
                    ExprKind::Try(inner) => {
                        if is_rx_await(inner, rx) {
                            return Some(exp);
                        }
                        None
                    }
                    _ => None,
                }
            }
            if let Some(te) = tail {
                let async_body_opt = match &te.kind {
                    ExprKind::Async(__ae) => {
                        let AsyncExpr { body, .. } = __ae.as_ref();
                        Some(body)
                    }
                    ExprKind::Call { args, .. } => args.iter().find_map(|a| match &a.kind {
                        ExprKind::Async(__ae) => {
                            let AsyncExpr { body, .. } = __ae.as_ref();
                            Some(body)
                        }
                        _ => None,
                    }),
                    ExprKind::MethodCall(__mc) => {
                        let MethodCallExpr { args, .. } = __mc.as_ref();
                        args.iter().find_map(|a| match &a.kind {
                            ExprKind::Async(__ae) => {
                                let AsyncExpr { body, .. } = __ae.as_ref();
                                Some(body)
                            }
                            _ => None,
                        })
                    }
                    _ => None,
                };
                if let Some(body) = async_body_opt
                    && let Some(async_tail) = body.tail.as_deref()
                    && let Some(exp) = self.rpit_future_output.or_else(|| {
                        let eff = block_expected
                            .or_else(|| (!self.is_inferring_ret).then_some(self.ret_ty))?;
                        let ftid = self.sema.core_future_trait_id()?;
                        self.sema.resolve_assoc_type(eff, Some(ftid), "Output")
                    })
                {
                    msg_ty = find_rx_await_expected(async_tail, rx, exp, self);
                } else if let Some(exp) =
                    block_expected.or_else(|| (!self.is_inferring_ret).then_some(self.ret_ty))
                {
                    msg_ty = find_rx_await_expected(te, rx, exp, self);
                }
            }
            if msg_ty.is_none() && !self.is_inferring_ret {
                for st in rem_stmts {
                    if let StmtKind::Expr {
                        expr:
                            Expr {
                                kind: ExprKind::Return { value: Some(v) },
                                ..
                            },
                        ..
                    } = &st.kind
                        && let Some(t) = find_rx_await_expected(v, rx, self.ret_ty, self)
                    {
                        msg_ty = Some(t);
                        break;
                    }
                }
            }
            if msg_ty.is_none() {
                fn find_rx_await_match_in_expr(
                    e: &Expr,
                    rx: &str,
                    this: &mut BodyChecker<'_>,
                ) -> Option<TypeId> {
                    match &e.kind {
                        ExprKind::Match { scrutinee, arms } => {
                            if is_rx_await(scrutinee, rx) {
                                for arm in arms {
                                    if let PatKind::TupleStruct(__ts) = &arm.pat.kind
                                        && let TupleStructPat { path, elems, .. } = __ts.as_ref()
                                        && matches!(
                                            path.last().map(String::as_str),
                                            Some("Ok" | "Some")
                                        )
                                        && elems.len() == 1
                                        && let PatKind::Ident {
                                            name: bname,
                                            subpat: None,
                                            ..
                                        } = &elems[0].kind
                                        && let Some(t) =
                                            this.scan_expr_for_var_hint(bname, &arm.body)
                                        && !this.sema.types.is_unsized(t)
                                    {
                                        return Some(t);
                                    }
                                }
                            }
                            if let Some(t) = find_rx_await_match_in_expr(scrutinee, rx, this) {
                                return Some(t);
                            }
                            for arm in arms {
                                if let Some(t) = find_rx_await_match_in_expr(&arm.body, rx, this) {
                                    return Some(t);
                                }
                            }
                            None
                        }
                        ExprKind::IfLet(__il) => {
                            let IfLetExpr {
                                pat,
                                scrutinee,
                                then_blk,
                                else_expr,
                            } = __il.as_ref();
                            if is_rx_await(scrutinee, rx)
                                && let PatKind::TupleStruct(__ts) = &pat.kind
                                && let TupleStructPat { path, elems, .. } = __ts.as_ref()
                                && matches!(path.last().map(String::as_str), Some("Ok" | "Some"))
                                && elems.len() == 1
                                && let PatKind::Ident {
                                    name: bname,
                                    subpat: None,
                                    ..
                                } = &elems[0].kind
                                && let Some(t) = this.scan_stmts_for_var_hint(
                                    bname,
                                    &then_blk.stmts,
                                    then_blk.tail.as_deref(),
                                    None,
                                )
                                && !this.sema.types.is_unsized(t)
                            {
                                return Some(t);
                            }
                            find_rx_await_match_in_expr(scrutinee, rx, this)
                                .or_else(|| {
                                    find_rx_await_match_in_stmts(
                                        &then_blk.stmts,
                                        then_blk.tail.as_deref(),
                                        rx,
                                        this,
                                    )
                                })
                                .or_else(|| {
                                    else_expr
                                        .as_deref()
                                        .and_then(|el| find_rx_await_match_in_expr(el, rx, this))
                                })
                        }
                        ExprKind::If {
                            cond,
                            then_blk,
                            else_expr,
                        } => find_rx_await_match_in_expr(cond, rx, this)
                            .or_else(|| {
                                find_rx_await_match_in_stmts(
                                    &then_blk.stmts,
                                    then_blk.tail.as_deref(),
                                    rx,
                                    this,
                                )
                            })
                            .or_else(|| {
                                else_expr
                                    .as_deref()
                                    .and_then(|el| find_rx_await_match_in_expr(el, rx, this))
                            }),
                        ExprKind::Block { block, .. } | ExprKind::Loop { body: block, .. } => {
                            find_rx_await_match_in_stmts(
                                &block.stmts,
                                block.tail.as_deref(),
                                rx,
                                this,
                            )
                        }
                        ExprKind::Async(__ae) => {
                            let AsyncExpr { body: block, .. } = __ae.as_ref();
                            find_rx_await_match_in_stmts(
                                &block.stmts,
                                block.tail.as_deref(),
                                rx,
                                this,
                            )
                        }
                        ExprKind::While(__wh) => {
                            let WhileExpr { cond, body, .. } = __wh.as_ref();
                            find_rx_await_match_in_expr(cond, rx, this).or_else(|| {
                                find_rx_await_match_in_stmts(
                                    &body.stmts,
                                    body.tail.as_deref(),
                                    rx,
                                    this,
                                )
                            })
                        }
                        ExprKind::WhileLet(__wl) => {
                            let WhileLetExpr {
                                scrutinee, body, ..
                            } = __wl.as_ref();
                            find_rx_await_match_in_expr(scrutinee, rx, this).or_else(|| {
                                find_rx_await_match_in_stmts(
                                    &body.stmts,
                                    body.tail.as_deref(),
                                    rx,
                                    this,
                                )
                            })
                        }
                        ExprKind::For(__fe) => {
                            let ForExpr { iter, body, .. } = __fe.as_ref();
                            find_rx_await_match_in_expr(iter, rx, this).or_else(|| {
                                find_rx_await_match_in_stmts(
                                    &body.stmts,
                                    body.tail.as_deref(),
                                    rx,
                                    this,
                                )
                            })
                        }
                        _ => None,
                    }
                }
                fn find_rx_await_match_in_stmts(
                    stmts: &[Stmt],
                    tail: Option<&Expr>,
                    rx: &str,
                    this: &mut BodyChecker<'_>,
                ) -> Option<TypeId> {
                    for st in stmts {
                        match &st.kind {
                            StmtKind::Expr { expr, .. } => {
                                if let Some(t) = find_rx_await_match_in_expr(expr, rx, this) {
                                    return Some(t);
                                }
                            }
                            StmtKind::Let(__ls)
                                if let LetStmt {
                                    init: Some(ie),
                                    else_blk,
                                    ..
                                } = __ls.as_ref() =>
                            {
                                if let Some(t) = find_rx_await_match_in_expr(ie, rx, this) {
                                    return Some(t);
                                }
                                if let Some(eb) = else_blk
                                    && let Some(t) = find_rx_await_match_in_stmts(
                                        &eb.stmts,
                                        eb.tail.as_deref(),
                                        rx,
                                        this,
                                    )
                                {
                                    return Some(t);
                                }
                            }
                            _ => {}
                        }
                    }
                    tail.and_then(|te| find_rx_await_match_in_expr(te, rx, this))
                }
                msg_ty = find_rx_await_match_in_stmts(rem_stmts, tail, rx, self);
            }
            if msg_ty.is_none()
                && let Some(item_ty) = self.rpit_iter_item
                && let Some(te) = tail
            {
                let rx_returned = is_var_path(te, rx)
                    || matches!(
                        &te.kind,
                        ExprKind::Call { callee, args }
                            if args.len() == 1
                                && is_var_path(&args[0], rx)
                                && matches!(
                                    &callee.kind,
                                    ExprKind::Path { segs, .. }
                                        if matches!(segs.last().map(String::as_str), Some("Ok" | "Some"))
                                )
                    );
                if rx_returned {
                    msg_ty = Some(item_ty);
                }
            }
            let eff_exp =
                block_expected.or_else(|| (!self.is_inferring_ret).then_some(self.ret_ty));
            if msg_ty.is_none()
                && let Some(rx_ty) = self.scan_stmts_for_var_hint(rx, rem_stmts, tail, eff_exp)
                && let Some((_, margs)) = self.sema.mono_type_origin.get(&rx_ty).cloned()
            {
                if let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id) {
                    let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
                    let tp_names: Vec<String> = tpl
                        .decl
                        .generics
                        .iter()
                        .filter_map(|gp| match gp {
                            GenericParam::Type(__tp) => {
                                let TypeGenericParam { name, .. } = __tp.as_ref();
                                Some(name.clone())
                            }
                            _ => None,
                        })
                        .collect();
                    let ty_margs: Vec<TypeId> = margs
                        .iter()
                        .filter_map(|ma| match ma {
                            MonoArg::Type(t) => Some(*t),
                            _ => None,
                        })
                        .collect();
                    if tp_names.len() == ty_margs.len()
                        && !tp_names.is_empty()
                        && let Some(ret_te) = &tpl.decl.ret
                    {
                        let mut inf_types = BTreeMap::new();
                        for (n, t) in tp_names.into_iter().zip(ty_margs) {
                            inf_types.insert(n, t);
                        }
                        if let Some(rt) = self.try_resolve_under(
                            ret_te,
                            tpl.mod_id,
                            None,
                            None,
                            &inf_types,
                            &BTreeMap::new(),
                        ) {
                            return Some(rt);
                        }
                    }
                }
                if margs.len() == 1
                    && let Some(&MonoArg::Type(m)) = margs.first()
                {
                    msg_ty = Some(m);
                }
            }
        }
        let eff_exp = block_expected.or_else(|| (!self.is_inferring_ret).then_some(self.ret_ty));
        if msg_ty.is_none()
            && let Some(tx_ty) = self.scan_stmts_for_var_hint(tx_name, rem_stmts, tail, eff_exp)
            && let Some((_, margs)) = self.sema.mono_type_origin.get(&tx_ty).cloned()
        {
            if let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id) {
                let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
                let tp_names: Vec<String> = tpl
                    .decl
                    .generics
                    .iter()
                    .filter_map(|gp| match gp {
                        GenericParam::Type(__tp) => {
                            let TypeGenericParam { name, .. } = __tp.as_ref();
                            Some(name.clone())
                        }
                        _ => None,
                    })
                    .collect();
                let ty_margs: Vec<TypeId> = margs
                    .iter()
                    .filter_map(|ma| match ma {
                        MonoArg::Type(t) => Some(*t),
                        _ => None,
                    })
                    .collect();
                if tp_names.len() == ty_margs.len()
                    && !tp_names.is_empty()
                    && let Some(ret_te) = &tpl.decl.ret
                {
                    let mut inf_types = BTreeMap::new();
                    for (n, t) in tp_names.into_iter().zip(ty_margs) {
                        inf_types.insert(n, t);
                    }
                    if let Some(rt) = self.try_resolve_under(
                        ret_te,
                        tpl.mod_id,
                        None,
                        None,
                        &inf_types,
                        &BTreeMap::new(),
                    ) {
                        return Some(rt);
                    }
                }
            }
            if margs.len() == 1
                && let Some(&MonoArg::Type(m)) = margs.first()
            {
                msg_ty = Some(m);
            }
        }
        if msg_ty.is_none()
            && let Some(rx) = rx_name
        {
            // Scan `for event in rx { let entry = match event { Event::Var(rec) => Entry::Var { ..., f: rec.f }, ... }; ... collector.visit_entry(entry); }`.
            fn find_rx_for_loop<'b>(
                rx: &str,
                stmts: &'b [Stmt],
                tail: Option<&'b Expr>,
            ) -> Vec<(&'b Pat, &'b Block)> {
                fn walk_expr<'b>(rx: &str, e: &'b Expr, out: &mut Vec<(&'b Pat, &'b Block)>) {
                    match &e.kind {
                        ExprKind::For(__fe) => {
                            let ForExpr {
                                pat, iter, body, ..
                            } = __fe.as_ref();
                            if is_var_path(iter, rx) {
                                out.push((pat, body));
                            }
                            walk_stmts(rx, &body.stmts, body.tail.as_deref(), out);
                        }
                        ExprKind::Match { scrutinee, arms } => {
                            walk_expr(rx, scrutinee, out);
                            for a in arms {
                                walk_expr(rx, &a.body, out);
                            }
                        }
                        ExprKind::If {
                            cond,
                            then_blk,
                            else_expr,
                        } => {
                            walk_expr(rx, cond, out);
                            walk_stmts(rx, &then_blk.stmts, then_blk.tail.as_deref(), out);
                            if let Some(el) = else_expr.as_deref() {
                                walk_expr(rx, el, out);
                            }
                        }
                        ExprKind::IfLet(__il) => {
                            let IfLetExpr {
                                scrutinee,
                                then_blk,
                                else_expr,
                                ..
                            } = __il.as_ref();
                            walk_expr(rx, scrutinee, out);
                            walk_stmts(rx, &then_blk.stmts, then_blk.tail.as_deref(), out);
                            if let Some(el) = else_expr.as_deref() {
                                walk_expr(rx, el, out);
                            }
                        }
                        ExprKind::Block { block, .. } | ExprKind::Loop { body: block, .. } => {
                            walk_stmts(rx, &block.stmts, block.tail.as_deref(), out);
                        }
                        ExprKind::While(__wh) => {
                            let WhileExpr { body: block, .. } = __wh.as_ref();
                            walk_stmts(rx, &block.stmts, block.tail.as_deref(), out);
                        }
                        ExprKind::WhileLet(__wl) => {
                            let WhileLetExpr { body: block, .. } = __wl.as_ref();
                            walk_stmts(rx, &block.stmts, block.tail.as_deref(), out);
                        }
                        _ => {}
                    }
                }
                fn walk_stmts<'b>(
                    rx: &str,
                    stmts: &'b [Stmt],
                    tail: Option<&'b Expr>,
                    out: &mut Vec<(&'b Pat, &'b Block)>,
                ) {
                    for st in stmts {
                        match &st.kind {
                            StmtKind::Expr { expr, .. } => walk_expr(rx, expr, out),
                            StmtKind::Let(__ls) => {
                                let LetStmt { init, else_blk, .. } = __ls.as_ref();
                                if let Some(ie) = init {
                                    walk_expr(rx, ie, out);
                                }
                                if let Some(eb) = else_blk {
                                    walk_stmts(rx, &eb.stmts, eb.tail.as_deref(), out);
                                }
                            }
                            StmtKind::Item(_) => {}
                        }
                    }
                    if let Some(t) = tail {
                        walk_expr(rx, t, out);
                    }
                }
                let mut out = Vec::new();
                walk_stmts(rx, stmts, tail, &mut out);
                out
            }
            for (fpat, fbody) in find_rx_for_loop(rx, rem_stmts, tail) {
                let PatKind::Ident {
                    name: ev_name,
                    subpat: None,
                    ..
                } = &fpat.kind
                else {
                    continue;
                };
                for (fi, fst) in fbody.stmts.iter().enumerate() {
                    let StmtKind::Let(__ls) = &fst.kind else {
                        continue;
                    };
                    let LetStmt {
                        pat:
                            Pat {
                                kind:
                                    PatKind::Ident {
                                        name: entry_var,
                                        subpat: None,
                                        ..
                                    },
                                ..
                            },
                        init:
                            Some(Expr {
                                kind: ExprKind::Match { scrutinee, arms },
                                ..
                            }),
                        ..
                    } = __ls.as_ref()
                    else {
                        continue;
                    };
                    if !is_var_path(scrutinee, ev_name) {
                        continue;
                    }
                    let Some(entry_ty) = self.scan_stmts_for_var_hint(
                        entry_var,
                        &fbody.stmts[fi + 1..],
                        fbody.tail.as_deref(),
                        None,
                    ) else {
                        continue;
                    };
                    let TypeKind::Enum(entry_et) = self.sema.types.get(entry_ty).clone() else {
                        continue;
                    };
                    for arm in arms {
                        if let PatKind::TupleStruct(__ts) = &arm.pat.kind
                            && let TupleStructPat {
                                path: epath,
                                elems: eelems,
                                ..
                            } = __ts.as_ref()
                            && eelems.len() == 1
                            && let PatKind::Ident {
                                name: rec_name,
                                subpat: None,
                                ..
                            } = &eelems[0].kind
                            && let Some((ev_gid, ev_vidx)) = self
                                .sema
                                .resolve_generic_enum_variant_path(epath, self.mod_id)
                            && let ExprKind::StructLit(__sl) = &arm.body.kind
                            && let StructLitExpr {
                                path: sl_path,
                                fields: sl_fields,
                                ..
                            } = __sl.as_ref()
                            && let Some(sl_vname) = sl_path.last()
                            && let Some(entry_var_def) =
                                entry_et.variants.iter().find(|v| v.name == *sl_vname)
                        {
                            let ev_tpl = self.sema.generic_types[ev_gid.0 as usize].clone();
                            let GenericTypeKind::Enum(ev_ed) = &ev_tpl.kind else {
                                continue;
                            };
                            let Some(ev_var) = ev_ed.variants.get(ev_vidx) else {
                                continue;
                            };
                            let StructKind::Tuple(ev_tfs) = &ev_var.kind else {
                                continue;
                            };
                            let Some(rec_te) = ev_tfs.first().map(|tf| &tf.ty) else {
                                continue;
                            };
                            let TypeExprKind::Path {
                                segs: rec_segs,
                                args: rec_args,
                            } = &rec_te.kind
                            else {
                                continue;
                            };
                            let Some(rec_gid) = self
                                .sema
                                .resolve_generic_type_path(rec_segs, ev_tpl.mod_id)
                                .map(|g| self.unwrap_generic_type_alias(g))
                            else {
                                continue;
                            };
                            let rec_tpl = self.sema.generic_types[rec_gid.0 as usize].clone();
                            let GenericTypeKind::Struct(rec_sd) = &rec_tpl.kind else {
                                continue;
                            };
                            let StructKind::Named(rec_nfs) = &rec_sd.kind else {
                                continue;
                            };
                            let mut rec_inf_t = BTreeMap::new();
                            let mut rec_inf_c = BTreeMap::new();
                            for (sl_fn, sl_fe) in sl_fields {
                                if let ExprKind::Field {
                                    base,
                                    field: FieldName::Named(rec_fn),
                                } = &sl_fe.kind
                                    && is_var_path(base, rec_name)
                                    && let Some(ev_fd) =
                                        entry_var_def.fields.iter().find(|f| f.name == *sl_fn)
                                    && let Some(rec_fd) = rec_nfs.iter().find(|f| f.name == *rec_fn)
                                {
                                    self.sema.unify_type_expr(
                                        &rec_fd.ty,
                                        ev_fd.ty,
                                        &rec_tpl.generics,
                                        &mut rec_inf_t,
                                        &mut rec_inf_c,
                                        rec_tpl.mod_id,
                                        None,
                                    );
                                }
                            }
                            if !rec_inf_t.is_empty() {
                                let mut ev_inf_t = BTreeMap::new();
                                let mut ev_inf_c = BTreeMap::new();
                                for (rgp, rga) in rec_tpl.generics.iter().zip(rec_args.iter()) {
                                    if let (GenericParam::Type(__tp), GenericArg::Type(ate)) =
                                        (rgp, rga)
                                        && let TypeGenericParam { name: rgn, .. } = __tp.as_ref()
                                        && let Some(&cty) = rec_inf_t.get(rgn)
                                    {
                                        self.sema.unify_type_expr(
                                            ate,
                                            cty,
                                            &ev_tpl.generics,
                                            &mut ev_inf_t,
                                            &mut ev_inf_c,
                                            ev_tpl.mod_id,
                                            None,
                                        );
                                    }
                                }
                                if let Ok((_, ev_margs)) = self.finalize_generic_bindings(
                                    &ev_tpl.name,
                                    &ev_tpl.generics,
                                    &ev_inf_t,
                                    &ev_inf_c,
                                    ev_tpl.mod_id,
                                    init.span,
                                ) && let Ok(ev_ty) = self
                                    .sema
                                    .instantiate_generic_type_mono(ev_gid, ev_margs, init.span)
                                {
                                    msg_ty = Some(ev_ty);
                                    break;
                                }
                            }
                        }
                    }
                    if msg_ty.is_some() {
                        break;
                    }
                }
                if msg_ty.is_some() {
                    break;
                }
            }
        }
        let msg_ty = msg_ty?;
        if let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id) {
            let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
            if let Some(ret_te) = &tpl.decl.ret
                && let Some(tp_name) = tpl.decl.generics.iter().find_map(|gp| match gp {
                    GenericParam::Type(__tp) => {
                        let TypeGenericParam { name, .. } = __tp.as_ref();
                        Some(name.clone())
                    }
                    _ => None,
                })
            {
                let mut inf_types = BTreeMap::new();
                inf_types.insert(tp_name, msg_ty);
                if let Some(rt) = self.try_resolve_under(
                    ret_te,
                    tpl.mod_id,
                    None,
                    None,
                    &inf_types,
                    &BTreeMap::new(),
                ) {
                    return Some(rt);
                }
            }
            return None;
        }
        let ts = [msg_ty];
        let sender_name = if fname == "sync_channel" {
            "SyncSender"
        } else {
            "Sender"
        };
        let tx_gid = self.sema.resolve_generic_type_path(
            &[
                String::new(),
                String::from("core"),
                String::from("sync"),
                String::from("mpsc"),
                String::from(sender_name),
            ],
            self.mod_id,
        )?;
        let rx_gid = self.sema.resolve_generic_type_path(
            &[
                String::new(),
                String::from("core"),
                String::from("sync"),
                String::from("mpsc"),
                String::from("Receiver"),
            ],
            self.mod_id,
        )?;
        let tx_ty = self
            .sema
            .instantiate_generic_type_mono(tx_gid, vec![MonoArg::Type(ts[0])], init.span)
            .ok()?;
        let rx_ty = self
            .sema
            .instantiate_generic_type_mono(rx_gid, vec![MonoArg::Type(ts[0])], init.span)
            .ok()?;
        Some(self.sema.types.intern_tuple(vec![tx_ty, rx_ty]))
    }
}
