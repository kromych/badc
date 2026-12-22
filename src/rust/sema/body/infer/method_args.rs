//! Statement and expression scanning for method arguments, `extend`, `into_iter`, `entry`/`index`, and `iter::find` element hints.

use super::*;

impl<'a> BodyChecker<'a> {
    fn is_var_or_guard_path(mut e: &Expr, var: &str) -> bool {
        loop {
            if is_var_path(e, var) {
                return true;
            }
            match &e.kind {
                ExprKind::Unary {
                    op: UnaryOp::Deref | UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                    expr: inner,
                } => e = inner,
                ExprKind::MethodCall(__mc)
                    if let MethodCallExpr {
                        receiver,
                        method,
                        args,
                        ..
                    } = __mc.as_ref()
                        && args.is_empty()
                        && matches!(
                            method.as_str(),
                            "lock"
                                | "try_lock"
                                | "read"
                                | "write"
                                | "borrow"
                                | "borrow_mut"
                                | "get_mut"
                                | "as_mut"
                                | "as_ref"
                                | "unwrap"
                                | "deref"
                                | "deref_mut"
                                | "clone"
                        ) =>
                {
                    e = receiver;
                }
                ExprKind::MethodCall(__mc)
                    if let MethodCallExpr {
                        receiver,
                        method,
                        args,
                        ..
                    } = __mc.as_ref()
                        && args.len() == 1
                        && method == "expect" =>
                {
                    e = receiver;
                }
                _ => return false,
            }
        }
    }

    pub(super) fn scan_stmts_for_iter_find_elem_ty(
        &mut self,
        var: &str,
        stmts: &[Stmt],
        tail: Option<&Expr>,
    ) -> Option<TypeId> {
        let mut check_expr = |e: &Expr| -> Option<TypeId> {
            let ExprKind::IfLet(__il) = &e.kind else {
                return None;
            };
            let IfLetExpr {
                pat,
                scrutinee: scrut,
                then_blk,
                ..
            } = __il.as_ref();
            let PatKind::TupleStruct(__ts) = &pat.kind else {
                return None;
            };
            let TupleStructPat { path, elems, .. } = __ts.as_ref();
            if path.last().map(String::as_str) != Some("Some") || elems.len() != 1 {
                return None;
            }
            let PatKind::Ident {
                name: elem_name,
                subpat: None,
                ..
            } = &elems[0].kind
            else {
                return None;
            };
            let is_ref_iter = match &scrut.kind {
                ExprKind::MethodCall(__mc)
                    if let MethodCallExpr {
                        receiver, method, ..
                    } = __mc.as_ref()
                        && matches!(method.as_str(), "find" | "next" | "last" | "min" | "max") =>
                {
                    if let ExprKind::MethodCall(__mc) = &receiver.kind
                        && let MethodCallExpr {
                            receiver: inner,
                            method: im,
                            args: iargs,
                            ..
                        } = __mc.as_ref()
                        && iargs.is_empty()
                        && Self::is_var_or_guard_path(inner, var)
                    {
                        match im.as_str() {
                            "iter" | "iter_mut" => Some(true),
                            "into_iter" => Some(false),
                            _ => None,
                        }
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
                        && args.is_empty()
                        && matches!(
                            method.as_str(),
                            "first" | "last" | "first_mut" | "last_mut"
                        )
                        && Self::is_var_or_guard_path(receiver.as_ref(), var) =>
                {
                    Some(true)
                }
                _ => None,
            }?;
            let raw =
                self.infer_local_hint(elem_name, &then_blk.stmts, then_blk.tail.as_deref(), None)?;
            if is_ref_iter {
                Some(self.sema.types.deref_inner(raw).unwrap_or(raw))
            } else {
                Some(raw)
            }
        };
        for st in stmts {
            if let StmtKind::Expr { expr, .. } = &st.kind
                && let Some(t) = check_expr(expr)
            {
                return Some(t);
            }
        }
        tail.and_then(check_expr)
    }

    pub(in super::super) fn scan_stmts_for_method_args(
        &mut self,
        var: &str,
        methods: &[&str],
        arity: usize,
        stmts: &[Stmt],
        tail: Option<&Expr>,
        default_nums: bool,
    ) -> Option<Vec<TypeId>> {
        if !stmts_have_var_and_method(stmts, tail, var, methods) {
            return None;
        }
        self.scan_stmts_for_method_args_inner(var, methods, arity, None, stmts, tail, default_nums)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn scan_stmts_for_single_method_arg(
        &mut self,
        var: &str,
        method: &str,
        arity: usize,
        arg_idx: usize,
        stmts: &[Stmt],
        tail: Option<&Expr>,
        default_nums: bool,
    ) -> Option<TypeId> {
        let methods = [method];
        if !stmts_have_var_and_method(stmts, tail, var, &methods) {
            return None;
        }
        self.scan_stmts_for_method_args_inner(
            var,
            &methods,
            arity,
            Some(arg_idx),
            stmts,
            tail,
            default_nums,
        )
        .and_then(|v| v.into_iter().next())
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn scan_stmts_for_method_args_inner(
        &mut self,
        var: &str,
        methods: &[&str],
        arity: usize,
        only_arg: Option<usize>,
        stmts: &[Stmt],
        tail: Option<&Expr>,
        default_nums: bool,
    ) -> Option<Vec<TypeId>> {
        let env_mark = self.hint_env.len();
        let mut found = None;
        for (si, st) in stmts.iter().enumerate() {
            match &st.kind {
                StmtKind::Let(__ls) => {
                    let LetStmt {
                        pat,
                        ty,
                        init,
                        else_blk,
                    } = __ls.as_ref();
                    if let Some(ie) = init
                        && let Some(ts) = self.scan_expr_for_method_args(
                            var,
                            methods,
                            arity,
                            only_arg,
                            ie,
                            default_nums,
                        )
                    {
                        found = Some(ts);
                        break;
                    }
                    if methods.contains(&"insert")
                        && arity == 2
                        && only_arg.is_none()
                        && self.ctor_hint_depth < 4
                        && let Some(ie) = init
                        && let ExprKind::MethodCall(__mc) = &ie.kind
                        && let MethodCallExpr {
                            receiver: entry_recv,
                            method: entry_m,
                            args: entry_args,
                            ..
                        } = __mc.as_ref()
                        && entry_m == "entry"
                        && entry_args.len() == 1
                        && is_var_path(entry_recv, var)
                        && let PatKind::TupleStruct(__ts) = &pat.kind
                        && let TupleStructPat { path, elems, .. } = __ts.as_ref()
                        && path.last().map(String::as_str) == Some("Vacant")
                        && elems.len() == 1
                        && let PatKind::Ident {
                            name: vac_name,
                            subpat: None,
                            ..
                        } = &elems[0].kind
                        && let Some(kt) = self
                            .quick_infer_expr_ty_ex(&entry_args[0], default_nums)
                            .filter(|&t| !self.sema.types.is_unsized(t))
                        && let Some(vt) = {
                            self.ctor_hint_depth += 1;
                            let r = self.scan_stmts_for_single_method_arg(
                                vac_name,
                                "insert",
                                1,
                                0,
                                &stmts[si + 1..],
                                tail,
                                default_nums,
                            );
                            self.ctor_hint_depth -= 1;
                            r.filter(|&t| !self.sema.types.is_unsized(t))
                        }
                    {
                        found = Some(vec![kt, vt]);
                        break;
                    }
                    if methods.contains(&"insert")
                        && arity == 2
                        && only_arg.is_none()
                        && self.ctor_hint_depth < 4
                        && let Some(ie) = init
                        && let ExprKind::MethodCall(__mc) = &ie.kind
                        && let MethodCallExpr {
                            receiver: or_recv,
                            method: or_m,
                            args: or_args,
                            ..
                        } = __mc.as_ref()
                        && or_m == "or_insert_with"
                        && or_args.len() == 1
                        && let ExprKind::MethodCall(__mc) = &or_recv.kind
                        && let MethodCallExpr {
                            receiver: entry_recv,
                            method: entry_m,
                            args: entry_args,
                            ..
                        } = __mc.as_ref()
                        && entry_m == "entry"
                        && entry_args.len() == 1
                        && is_var_path(entry_recv, var)
                        && let ExprKind::Closure {
                            params: cparams,
                            body: cbody,
                            ..
                        } = &or_args[0].kind
                        && cparams.is_empty()
                        && let Some(kt) = self.quick_infer_expr_ty_ex(&entry_args[0], default_nums)
                    {
                        let inner_pat = match &pat.kind {
                            PatKind::Ref { inner, .. } => inner.as_ref(),
                            _ => pat,
                        };
                        let (c_stmts, c_tail) = match &cbody.kind {
                            ExprKind::Block { block, .. } => {
                                (block.stmts.as_slice(), block.tail.as_deref())
                            }
                            _ => (&[][..], Some(cbody.as_ref())),
                        };
                        if let PatKind::Tuple {
                            elems: pat_elems, ..
                        } = &inner_pat.kind
                            && let Some(Expr {
                                kind: ExprKind::Tuple(val_elems),
                                ..
                            }) = c_tail
                            && pat_elems.len() == val_elems.len()
                            && !pat_elems.is_empty()
                        {
                            let cmark = self.hint_env.len();
                            for cst in c_stmts {
                                if let StmtKind::Let(__ls) = &cst.kind
                                    && let LetStmt {
                                        pat: cpat,
                                        ty: cty,
                                        init: cinit,
                                        ..
                                    } = __ls.as_ref()
                                {
                                    let bt = cty
                                        .as_ref()
                                        .filter(|te| !type_expr_has_infer(te))
                                        .and_then(|te| {
                                            self.sema
                                                .resolve_type(te, self.mod_id, self.self_ty)
                                                .ok()
                                        })
                                        .or_else(|| {
                                            cinit.as_ref().and_then(|cie| {
                                                self.quick_infer_expr_ty_ex(cie, default_nums)
                                            })
                                        });
                                    if let Some(bt) = bt {
                                        self.push_pat_hint_bindings(cpat, bt, var);
                                    }
                                }
                            }
                            let mut vt_elems = Vec::with_capacity(val_elems.len());
                            let mut all_ok = true;
                            for (pel, vel) in pat_elems.iter().zip(val_elems.iter()) {
                                let et =
                                    self.quick_infer_expr_ty_ex(vel, default_nums).or_else(|| {
                                        let PatKind::Ident {
                                            name: bname,
                                            subpat: None,
                                            ..
                                        } = &pel.kind
                                        else {
                                            return None;
                                        };
                                        self.ctor_hint_depth += 1;
                                        let h = self.infer_collection_ctor_hint(
                                            bname,
                                            vel,
                                            &stmts[si + 1..],
                                            tail,
                                            None,
                                            default_nums,
                                        );
                                        self.ctor_hint_depth -= 1;
                                        h
                                    });
                                if let Some(et) = et {
                                    vt_elems.push(et);
                                } else {
                                    all_ok = false;
                                    break;
                                }
                            }
                            self.hint_env.truncate(cmark);
                            if all_ok {
                                found = Some(vec![kt, self.sema.types.intern_tuple(vt_elems)]);
                                break;
                            }
                        }
                    }
                    if let Some(eb) = else_blk
                        && let Some(ts) = self.scan_stmts_for_method_args_inner(
                            var,
                            methods,
                            arity,
                            only_arg,
                            &eb.stmts,
                            eb.tail.as_deref(),
                            default_nums,
                        )
                    {
                        found = Some(ts);
                        break;
                    }
                    let is_var_clone_init = |ie: &Expr| -> bool {
                        if Self::is_var_or_guard_path(ie, var) {
                            return true;
                        }
                        match &ie.kind {
                            ExprKind::Call { callee, args } if args.len() == 1 => {
                                matches!(
                                    &callee.kind,
                                    ExprKind::Path { segs, .. }
                                        if segs.last().map(String::as_str) == Some("clone")
                                ) && Self::is_var_or_guard_path(&args[0], var)
                            }
                            _ => false,
                        }
                    };
                    if pat_binds_name(pat, var) {
                        if init.as_ref().is_some_and(is_var_clone_init) {
                            continue;
                        }
                        break;
                    }
                    if let PatKind::Ident {
                        name: bname,
                        subpat: None,
                        ..
                    } = &pat.kind
                        && bname != var
                        && init.as_ref().is_some_and(is_var_clone_init)
                        && let Some(ts) = self.scan_stmts_for_method_args_inner(
                            bname,
                            methods,
                            arity,
                            only_arg,
                            &stmts[si + 1..],
                            tail,
                            default_nums,
                        )
                    {
                        found = Some(ts);
                        break;
                    }
                    // Tuple-destructuring alias forwarding:
                    // `let (..., alias) = match ... { A => (..., &mut var), B => ... };`
                    if let PatKind::Tuple {
                        elems: pat_elems, ..
                    } = &pat.kind
                        && let Some(ie) = init
                    {
                        fn collect_branch_tuples<'a>(
                            e: &'a Expr,
                            arity: usize,
                            out: &mut Vec<&'a [Expr]>,
                        ) {
                            match &e.kind {
                                ExprKind::Tuple(es) if es.len() == arity => {
                                    out.push(es.as_slice());
                                }
                                ExprKind::Block { block: b, .. } => {
                                    if let Some(t) = b.tail.as_deref() {
                                        collect_branch_tuples(t, arity, out);
                                    }
                                }
                                ExprKind::Match { arms, .. } => {
                                    for a in arms {
                                        collect_branch_tuples(&a.body, arity, out);
                                    }
                                }
                                ExprKind::If {
                                    then_blk,
                                    else_expr,
                                    ..
                                } => {
                                    if let Some(t) = then_blk.tail.as_deref() {
                                        collect_branch_tuples(t, arity, out);
                                    }
                                    if let Some(el) = else_expr {
                                        collect_branch_tuples(el, arity, out);
                                    }
                                }
                                ExprKind::IfLet(__il) => {
                                    let IfLetExpr {
                                        then_blk,
                                        else_expr,
                                        ..
                                    } = __il.as_ref();
                                    if let Some(t) = then_blk.tail.as_deref() {
                                        collect_branch_tuples(t, arity, out);
                                    }
                                    if let Some(el) = else_expr {
                                        collect_branch_tuples(el, arity, out);
                                    }
                                }
                                _ => {}
                            }
                        }
                        let mut branch_tups = Vec::new();
                        collect_branch_tuples(ie, pat_elems.len(), &mut branch_tups);
                        let mut alias_found = None;
                        for (j, pel) in pat_elems.iter().enumerate() {
                            if let PatKind::Ident {
                                name: bname,
                                subpat: None,
                                ..
                            } = &pel.kind
                                && bname != var
                                && branch_tups.iter().any(|t| is_var_clone_init(&t[j]))
                                && let Some(ts) = self.scan_stmts_for_method_args_inner(
                                    bname,
                                    methods,
                                    arity,
                                    only_arg,
                                    &stmts[si + 1..],
                                    tail,
                                    default_nums,
                                )
                            {
                                alias_found = Some(ts);
                                break;
                            }
                        }
                        if let Some(ts) = alias_found {
                            found = Some(ts);
                            break;
                        }
                    }
                    if methods.contains(&"insert")
                        && arity == 2
                        && only_arg.is_none()
                        && let Some(Expr {
                            kind: ExprKind::MethodCall(__mc),
                            ..
                        }) = init
                        && let MethodCallExpr {
                            receiver: or_recv,
                            method: or_m,
                            args: or_args,
                            ..
                        } = __mc.as_ref()
                        && or_m == "or_default"
                        && or_args.is_empty()
                        && let ExprKind::MethodCall(__mc) = &or_recv.kind
                        && let MethodCallExpr {
                            receiver: entry_recv,
                            method: entry_m,
                            args: entry_args,
                            ..
                        } = __mc.as_ref()
                        && entry_m == "entry"
                        && entry_args.len() == 1
                        && Self::is_var_or_guard_path(entry_recv, var)
                        && let Some(kt) = self.quick_infer_expr_ty_ex(&entry_args[0], default_nums)
                    {
                        if let Some(ann_resolved) = ty
                            .as_ref()
                            .filter(|te| !type_expr_has_infer(te))
                            .and_then(|te| {
                                self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                            })
                        {
                            let vt = self
                                .sema
                                .types
                                .deref_inner(ann_resolved)
                                .unwrap_or(ann_resolved);
                            found = Some(vec![kt, vt]);
                            break;
                        }
                        if self.ctor_hint_depth < 4
                            && let PatKind::Ident {
                                name: entry_var,
                                subpat: None,
                                ..
                            } = &pat.kind
                            && let Some(vgid) = self.sema.core_vec_gid()
                        {
                            self.ctor_hint_depth += 1;
                            let pushed = self.scan_stmts_for_method_args_inner(
                                entry_var,
                                &["push", "push_back", "push_front"],
                                1,
                                None,
                                &stmts[si + 1..],
                                tail,
                                default_nums,
                            );
                            self.ctor_hint_depth -= 1;
                            if let Some(pargs) = pushed
                                && pargs.len() == 1
                                && !self.sema.types.is_unsized(pargs[0])
                                && let Ok(vt) = self.sema.instantiate_generic_type_mono(
                                    vgid,
                                    vec![MonoArg::Type(pargs[0])],
                                    st.span,
                                )
                            {
                                found = Some(vec![kt, vt]);
                                break;
                            }
                        }
                    }
                    // `let v = map.entry(k).or_insert(0); if *v >= LIMIT { ... }` where `0` is untyped
                    // and `v`'s dereferenced use determines the map value integer type.
                    if methods.contains(&"insert")
                        && arity == 2
                        && only_arg.is_none()
                        && let PatKind::Ident {
                            name: entry_var,
                            subpat: None,
                            ..
                        } = &pat.kind
                        && let Some(Expr {
                            kind: ExprKind::MethodCall(__mc),
                            ..
                        }) = init
                        && let MethodCallExpr {
                            receiver: or_recv,
                            method: or_m,
                            args: or_args,
                            ..
                        } = __mc.as_ref()
                        && or_m == "or_insert"
                        && or_args.len() == 1
                        && (is_untyped_int_expr(&or_args[0]) || is_untyped_float_expr(&or_args[0]))
                        && let ExprKind::MethodCall(__mc) = &or_recv.kind
                        && let MethodCallExpr {
                            receiver: entry_recv,
                            method: entry_m,
                            args: entry_args,
                            ..
                        } = __mc.as_ref()
                        && entry_m == "entry"
                        && entry_args.len() == 1
                        && Self::is_var_or_guard_path(entry_recv, var)
                        && let Some(kt) = self.quick_infer_expr_ty_ex(&entry_args[0], default_nums)
                        && let Some(raw_vt) =
                            self.infer_local_hint(entry_var, &stmts[si + 1..], tail, None)
                    {
                        let vt = self.sema.types.deref_inner(raw_vt).unwrap_or(raw_vt);
                        if (is_untyped_int_expr(&or_args[0]) && self.sema.types.is_int(vt))
                            || (is_untyped_float_expr(&or_args[0]) && self.sema.types.is_float(vt))
                        {
                            found = Some(vec![kt, vt]);
                            break;
                        }
                    }
                    // `let entry = map.entry(k).or_insert((a, vec![])); entry.1.push(x);`
                    if methods.contains(&"insert")
                        && arity == 2
                        && only_arg.is_none()
                        && let PatKind::Ident {
                            name: entry_var,
                            subpat: None,
                            ..
                        } = &pat.kind
                        && let Some(Expr {
                            kind: ExprKind::MethodCall(__mc),
                            ..
                        }) = init
                        && let MethodCallExpr {
                            receiver: or_recv,
                            method: or_m,
                            args: or_args,
                            ..
                        } = __mc.as_ref()
                        && or_m == "or_insert"
                        && or_args.len() == 1
                        && let ExprKind::Tuple(tup_es) = &or_args[0].kind
                        && !tup_es.is_empty()
                        && let ExprKind::MethodCall(__mc) = &or_recv.kind
                        && let MethodCallExpr {
                            receiver: entry_recv,
                            method: entry_m,
                            args: entry_args,
                            ..
                        } = __mc.as_ref()
                        && entry_m == "entry"
                        && entry_args.len() == 1
                        && Self::is_var_or_guard_path(entry_recv, var)
                        && let Some(kt) = self.quick_infer_expr_ty_ex(&entry_args[0], default_nums)
                    {
                        let mut vt_elems = Vec::with_capacity(tup_es.len());
                        let mut all_ok = true;
                        for (ti, te) in tup_es.iter().enumerate() {
                            if let Some(t) = self.quick_infer_expr_ty_ex(te, default_nums) {
                                vt_elems.push(t);
                                continue;
                            }
                            let is_empty_vec = self.extract_unannotated_ctor_gid(te)
                                == self.sema.core_vec_gid()
                                || matches!(
                                    &te.kind,
                                    ExprKind::Block { block, .. }
                                        if block.tail.as_deref().is_some_and(|t| {
                                            is_var_path(t, "__v")
                                                || is_var_path(t, "__vec_lit")
                                                || is_var_path(t, "__vec_buf")
                                        })
                                );
                            let mut pushed_ty = None;
                            if is_empty_vec {
                                for rst in &stmts[si + 1..] {
                                    if let StmtKind::Expr { expr: re, .. } = &rst.kind
                                        && let ExprKind::MethodCall(__mc) = &re.kind
                                        && let MethodCallExpr {
                                            receiver: push_r,
                                            method: push_m,
                                            args: push_args,
                                            ..
                                        } = __mc.as_ref()
                                        && push_m == "push"
                                        && push_args.len() == 1
                                        && let ExprKind::Field {
                                            base: fb,
                                            field: FieldName::Index(fi),
                                        } = &push_r.kind
                                        && *fi as usize == ti
                                        && is_var_path(fb, entry_var)
                                        && let Some(et) =
                                            self.quick_infer_expr_ty_ex(&push_args[0], default_nums)
                                        && !self.sema.types.is_unsized(et)
                                        && let Some(vgid) = self.sema.core_vec_gid()
                                        && let Ok(vt) = self.sema.instantiate_generic_type_mono(
                                            vgid,
                                            vec![MonoArg::Type(et)],
                                            te.span,
                                        )
                                    {
                                        pushed_ty = Some(vt);
                                        break;
                                    }
                                }
                            }
                            if let Some(vt) = pushed_ty {
                                vt_elems.push(vt);
                            } else {
                                all_ok = false;
                                break;
                            }
                        }
                        if all_ok {
                            let vt = self.sema.types.intern_tuple(vt_elems);
                            found = Some(vec![kt, vt]);
                            break;
                        }
                    }
                    let ann = ty
                        .as_ref()
                        .filter(|te| !type_expr_has_infer(te))
                        .and_then(|te| self.sema.resolve_type(te, self.mod_id, self.self_ty).ok());
                    let inferred = ann
                        .or_else(|| {
                            init.as_ref()
                                .and_then(|ie| self.quick_infer_expr_ty_ex(ie, default_nums))
                        })
                        .or_else(|| {
                            if !default_nums
                                && let PatKind::Ident {
                                    name: bname,
                                    subpat: None,
                                    ..
                                } = &pat.kind
                                && bname != var
                                && let Some(ie) = init
                                && is_untyped_int_expr(ie)
                            {
                                self.infer_local_hint(bname, &stmts[si + 1..], tail, None)
                                    .filter(|&t| self.sema.types.is_int(t))
                            } else {
                                None
                            }
                        })
                        .or_else(|| {
                            if self.ctor_hint_depth < 3
                                && let PatKind::Tuple {
                                    elems: p_elems,
                                    rest_pos: None,
                                } = &pat.kind
                                && p_elems.len() == 2
                                && let PatKind::Ident {
                                    name: tx_n,
                                    subpat: None,
                                    ..
                                } = &p_elems[0].kind
                                && let PatKind::Ident {
                                    name: rx_n,
                                    subpat: None,
                                    ..
                                } = &p_elems[1].kind
                                && tx_n != var
                                && rx_n != var
                                && let Some(ie) = init
                            {
                                self.ctor_hint_depth += 1;
                                let h = self.infer_channel_ctor_hint(
                                    tx_n,
                                    Some(rx_n),
                                    ie,
                                    &stmts[si + 1..],
                                    tail,
                                    None,
                                );
                                self.ctor_hint_depth -= 1;
                                h
                            } else {
                                None
                            }
                        })
                        .or_else(|| {
                            // Local closure binding `let f = { let ...; move |...| body };`
                            // whose return type can be quick-inferred for downstream calls
                            // like `map.entry(k).or_insert_with(|| f(k, cx))`.
                            let ie = init.as_ref()?;
                            let PatKind::Ident {
                                name: bname,
                                subpat: None,
                                ..
                            } = &pat.kind
                            else {
                                return None;
                            };
                            if bname == var {
                                return None;
                            }
                            let mut cur = ie;
                            let bmark = self.hint_env.len();
                            let mut pushed = false;
                            while let ExprKind::Block { block: b, .. } = &cur.kind {
                                for bst in &b.stmts {
                                    if let StmtKind::Let(__ls) = &bst.kind
                                        && let LetStmt {
                                            pat: bp,
                                            ty: bty,
                                            init: binit,
                                            ..
                                        } = __ls.as_ref()
                                    {
                                        let bt = bty
                                            .as_ref()
                                            .filter(|te| !type_expr_has_infer(te))
                                            .and_then(|te| {
                                                self.sema
                                                    .resolve_type(te, self.mod_id, self.self_ty)
                                                    .ok()
                                            })
                                            .or_else(|| {
                                                binit.as_ref().and_then(|bie| {
                                                    self.quick_infer_expr_ty_ex(bie, default_nums)
                                                })
                                            });
                                        if let Some(bt) = bt {
                                            self.push_pat_hint_bindings(bp, bt, var);
                                            pushed = true;
                                        }
                                    }
                                }
                                let Some(bt) = b.tail.as_deref() else {
                                    break;
                                };
                                cur = bt;
                            }
                            let fn_ty = if let ExprKind::Closure {
                                params: cparams,
                                body: cbody,
                                ..
                            } = &cur.kind
                            {
                                let cmark = self.hint_env.len();
                                let mut ptys = Vec::with_capacity(cparams.len());
                                for cp in cparams {
                                    let pt = cp
                                        .ty
                                        .as_ref()
                                        .filter(|te| !type_expr_has_infer(te))
                                        .and_then(|te| {
                                            self.sema
                                                .resolve_type(te, self.mod_id, self.self_ty)
                                                .ok()
                                        });
                                    if let Some(t) = pt {
                                        self.push_pat_hint_bindings(&cp.pat, t, var);
                                        ptys.push(t);
                                    } else {
                                        ptys.push(TY_UNIT);
                                    }
                                }
                                let ret_opt = self.quick_infer_expr_ty_ex(cbody, default_nums);
                                self.hint_env.truncate(cmark);
                                ret_opt.map(|rt| {
                                    self.sema.types.intern_fn_ptr(FnPtrType {
                                        params: ptys,
                                        ret: rt,
                                        is_c_abi: false,
                                        is_variadic: false,
                                    })
                                })
                            } else {
                                None
                            };
                            if pushed {
                                self.hint_env.truncate(bmark);
                            }
                            fn_ty
                        })
                        .or_else(|| {
                            if self.ctor_hint_depth < 3
                                && let PatKind::Ident {
                                    name: bname,
                                    subpat: None,
                                    ..
                                } = &pat.kind
                                && bname != var
                                && let Some(ie) = init
                            {
                                self.ctor_hint_depth += 1;
                                let h = self
                                    .infer_collection_ctor_hint(
                                        bname,
                                        ie,
                                        &stmts[si + 1..],
                                        tail,
                                        None,
                                        default_nums,
                                    )
                                    .or_else(|| {
                                        if self.ctor_hint_depth == 1 {
                                            let prev_tgid = self.hint_target_gid;
                                            let mut inner_ie = ie;
                                            while let ExprKind::Block { block: b, .. } =
                                                &inner_ie.kind
                                            {
                                                if b.stmts.is_empty()
                                                    && let Some(t) = b.tail.as_deref()
                                                {
                                                    inner_ie = t;
                                                } else {
                                                    break;
                                                }
                                            }
                                            self.hint_target_gid = match &inner_ie.kind {
                                                ExprKind::Call { callee, .. } => {
                                                    if let ExprKind::Path { segs, .. } =
                                                        &callee.kind
                                                        && segs.len() >= 2
                                                    {
                                                        self.sema
                                                            .resolve_generic_type_path(
                                                                &segs[..segs.len() - 1],
                                                                self.mod_id,
                                                            )
                                                            .map(|g| {
                                                                self.unwrap_generic_type_alias(g)
                                                            })
                                                    } else {
                                                        None
                                                    }
                                                }
                                                _ => None,
                                            };
                                            let r = self.infer_local_hint(
                                                bname,
                                                &stmts[si + 1..],
                                                tail,
                                                None,
                                            );
                                            self.hint_target_gid = prev_tgid;
                                            r
                                        } else {
                                            None
                                        }
                                    });
                                self.ctor_hint_depth -= 1;
                                h
                            } else {
                                None
                            }
                        })
                        .or_else(|| {
                            let ie = init.as_ref()?;
                            let ExprKind::Block { block: vb, .. } = &ie.kind else {
                                return None;
                            };
                            let vname = match vb.tail.as_deref().map(|t| &t.kind) {
                                Some(ExprKind::Path { segs, .. })
                                    if segs.len() == 1
                                        && matches!(
                                            segs[0].as_str(),
                                            "__v" | "__vec_lit" | "__vec_buf"
                                        ) =>
                                {
                                    segs[0].as_str()
                                }
                                _ => return None,
                            };
                            let tup_es = vb.stmts.iter().find_map(|vst| {
                                if let StmtKind::Expr {
                                    expr:
                                        Expr {
                                            kind: ExprKind::MethodCall(__mc),
                                            ..
                                        },
                                    ..
                                } = &vst.kind
                                    && let MethodCallExpr {
                                        receiver,
                                        method,
                                        args: margs,
                                        ..
                                    } = __mc.as_ref()
                                    && method == "push"
                                    && margs.len() == 1
                                    && is_var_path(receiver, vname)
                                    && let ExprKind::Tuple(es) = &margs[0].kind
                                    && !es.is_empty()
                                {
                                    Some(es)
                                } else {
                                    None
                                }
                            })?;
                            let mut slots = Vec::with_capacity(tup_es.len());
                            let mut any_concrete = false;
                            for e in tup_es {
                                if let Some(t) = self.quick_infer_expr_ty_ex(e, default_nums) {
                                    slots.push(t);
                                    any_concrete = true;
                                } else {
                                    slots.push(TY_NEVER);
                                }
                            }
                            if !any_concrete {
                                return None;
                            }
                            let tup_ty = self.sema.types.intern_tuple(slots);
                            let vgid = self.sema.core_vec_gid()?;
                            self.sema
                                .instantiate_generic_type_mono(
                                    vgid,
                                    vec![MonoArg::Type(tup_ty)],
                                    ie.span,
                                )
                                .ok()
                        })
                        .or_else(|| {
                            let ie = init.as_ref()?;
                            let is_iter_adapter = match &ie.kind {
                                ExprKind::MethodCall(__mc) => {
                                    let MethodCallExpr { method, .. } = __mc.as_ref();
                                    matches!(
                                        method.as_str(),
                                        "filter"
                                            | "map"
                                            | "flat_map"
                                            | "filter_map"
                                            | "skip"
                                            | "take"
                                            | "step_by"
                                            | "peekable"
                                            | "fuse"
                                            | "inspect"
                                            | "rev"
                                            | "enumerate"
                                            | "zip"
                                            | "chain"
                                            | "cloned"
                                            | "copied"
                                    )
                                }
                                ExprKind::Call { callee, .. } => matches!(
                                    &callee.kind,
                                    ExprKind::Path { segs, .. }
                                        if matches!(
                                            segs.last().map(String::as_str),
                                            Some("zip" | "once" | "repeat")
                                        )
                                ),
                                _ => false,
                            };
                            if !is_iter_adapter {
                                return None;
                            }
                            let elem_ty = self.infer_for_iter_elem_ty(ie, false)?;
                            if self.sema.types.is_unsized(elem_ty) {
                                return None;
                            }
                            let empty_gid = self.sema.resolve_generic_type_path(
                                &[
                                    String::new(),
                                    String::from("core"),
                                    String::from("iter"),
                                    String::from("Empty"),
                                ],
                                self.mod_id,
                            )?;
                            self.sema
                                .instantiate_generic_type_mono(
                                    empty_gid,
                                    vec![MonoArg::Type(elem_ty)],
                                    ie.span,
                                )
                                .ok()
                        });
                    if let Some(bty) = inferred {
                        self.push_pat_hint_bindings(pat, bty, var);
                    } else {
                        fn shadow_pat(p: &Pat, skip: &str, out: &mut super::super::HintEnv) {
                            match &p.kind {
                                PatKind::Ident {
                                    name: bn, subpat, ..
                                } => {
                                    if bn != skip {
                                        out.push((bn.clone(), None));
                                    }
                                    if let Some(sp) = subpat {
                                        shadow_pat(sp, skip, out);
                                    }
                                }
                                PatKind::Tuple { elems, .. } => {
                                    for e in elems {
                                        shadow_pat(e, skip, out);
                                    }
                                }
                                PatKind::TupleStruct(__ts) => {
                                    let TupleStructPat { elems, .. } = __ts.as_ref();
                                    for e in elems {
                                        shadow_pat(e, skip, out);
                                    }
                                }
                                PatKind::Struct(__sp) => {
                                    let StructPat { fields, .. } = __sp.as_ref();
                                    for f in fields {
                                        shadow_pat(&f.pat, skip, out);
                                    }
                                }
                                PatKind::Ref { inner, .. } => shadow_pat(inner, skip, out),
                                PatKind::Or(ps) => {
                                    if let Some(first) = ps.first() {
                                        shadow_pat(first, skip, out);
                                    }
                                }
                                _ => {}
                            }
                        }
                        shadow_pat(pat, var, &mut self.hint_env);
                    }
                }
                StmtKind::Expr { expr, .. } => {
                    if let ExprKind::Assign { lhs, rhs } = &expr.kind
                        && let ExprKind::Path { segs, args: __pa } = &lhs.kind
                        && segs.len() == 1
                        && __pa.parent_ty_args().is_empty()
                        && __pa.ty_args().is_empty()
                        && segs[0] != var
                        && let Some(rty) = self.quick_infer_expr_ty_ex(rhs, default_nums)
                    {
                        self.hint_env.push((segs[0].clone(), Some(rty)));
                    }
                    if let Some(ts) = self.scan_expr_for_method_args(
                        var,
                        methods,
                        arity,
                        only_arg,
                        expr,
                        default_nums,
                    ) {
                        found = Some(ts);
                        break;
                    }
                }
                _ => {}
            }
        }
        if found.is_none()
            && let Some(te) = tail
        {
            found = self.scan_expr_for_method_args(var, methods, arity, only_arg, te, default_nums);
        }
        self.hint_env.truncate(env_mark);
        found
    }

    #[allow(clippy::too_many_arguments)]
    fn scan_expr_for_method_args(
        &mut self,
        var: &str,
        methods: &[&str],
        arity: usize,
        only_arg: Option<usize>,
        expr: &Expr,
        default_nums: bool,
    ) -> Option<Vec<TypeId>> {
        match &expr.kind {
            ExprKind::MethodCall(__mc) => {
                let MethodCallExpr {
                    receiver,
                    method,
                    args,
                    ..
                } = __mc.as_ref();
                if methods.contains(&"insert")
                    && arity == 2
                    && only_arg.is_none()
                    && method == "push"
                    && args.len() == 1
                    && let ExprKind::MethodCall(__mc) = &receiver.kind
                    && let MethodCallExpr {
                        receiver: or_recv,
                        method: or_m,
                        args: or_args,
                        ..
                    } = __mc.as_ref()
                    && matches!(or_m.as_str(), "or_insert" | "or_insert_with" | "or_default")
                    && let ExprKind::MethodCall(__mc) = &or_recv.kind
                    && let MethodCallExpr {
                        receiver: entry_recv,
                        method: entry_m,
                        args: entry_args,
                        ..
                    } = __mc.as_ref()
                    && entry_m == "entry"
                    && entry_args.len() == 1
                    && Self::is_var_or_guard_path(entry_recv, var)
                {
                    let is_vec_init = or_m == "or_default"
                        || (or_m == "or_insert"
                            && or_args.len() == 1
                            && (self.extract_unannotated_ctor_gid(&or_args[0])
                                == self.sema.core_vec_gid()
                                || matches!(
                                    &or_args[0].kind,
                                    ExprKind::Block { block, .. }
                                        if block.tail.as_deref().is_some_and(|t| {
                                            is_var_path(t, "__v")
                                                || is_var_path(t, "__vec_lit")
                                                || is_var_path(t, "__vec_buf")
                                        })
                                )))
                        || (or_m == "or_insert_with"
                            && or_args.len() == 1
                            && match &or_args[0].kind {
                                ExprKind::Path { segs, .. } => {
                                    segs.len() >= 2
                                        && segs[segs.len() - 2] == "Vec"
                                        && matches!(
                                            segs.last().map(String::as_str),
                                            Some("new" | "default")
                                        )
                                }
                                ExprKind::Closure { params, body, .. } if params.is_empty() => {
                                    self.extract_unannotated_ctor_gid(body)
                                        == self.sema.core_vec_gid()
                                }
                                _ => false,
                            });
                    if is_vec_init
                        && let Some(kt) = self.quick_infer_expr_ty_ex(&entry_args[0], default_nums)
                        && let Some(et) = self.quick_infer_expr_ty_ex(&args[0], default_nums)
                        && !self.sema.types.is_unsized(et)
                        && let Some(vgid) = self.sema.core_vec_gid()
                        && let Ok(vt) = self.sema.instantiate_generic_type_mono(
                            vgid,
                            vec![MonoArg::Type(et)],
                            args[0].span,
                        )
                    {
                        return Some(vec![kt, vt]);
                    }
                }
                if methods.contains(&"insert")
                    && arity == 2
                    && only_arg.is_none()
                    && matches!(method.as_str(), "or_insert" | "or_insert_with")
                    && args.len() == 1
                    && let ExprKind::MethodCall(__mc) = &receiver.kind
                    && let MethodCallExpr {
                        receiver: entry_recv,
                        method: entry_m,
                        args: entry_args,
                        ..
                    } = __mc.as_ref()
                    && entry_m == "entry"
                    && entry_args.len() == 1
                    && Self::is_var_or_guard_path(entry_recv, var)
                {
                    let val_expr = if method == "or_insert_with" {
                        if let ExprKind::Closure {
                            params,
                            body: cbody,
                            ..
                        } = &args[0].kind
                            && params.is_empty()
                        {
                            Some(cbody.as_ref())
                        } else {
                            None
                        }
                    } else {
                        Some(&args[0])
                    };
                    if let Some(ve) = val_expr
                        && let Some(kt) = self.quick_infer_expr_ty_ex(&entry_args[0], default_nums)
                        && let Some(vt) = self.quick_infer_expr_ty_ex(ve, default_nums)
                    {
                        return Some(vec![kt, vt]);
                    }
                }
                if methods.contains(&method.as_str())
                    && args.len() == arity
                    && Self::is_var_or_guard_path(receiver, var)
                {
                    if let Some(idx) = only_arg {
                        if let Some(t) = self.quick_infer_expr_ty_ex(&args[idx], default_nums) {
                            return Some(vec![t]);
                        }
                    } else {
                        let mut out = Vec::with_capacity(arity);
                        let mut ok = true;
                        for a in args {
                            if let Some(t) = self.quick_infer_expr_ty_ex(a, default_nums) {
                                out.push(t);
                            } else {
                                ok = false;
                                break;
                            }
                        }
                        if ok {
                            return Some(out);
                        }
                    }
                }
                if let Some(ts) = self.scan_expr_for_method_args(
                    var,
                    methods,
                    arity,
                    only_arg,
                    receiver,
                    default_nums,
                ) {
                    return Some(ts);
                }
                for (arg_i, a) in args.iter().enumerate() {
                    let inner_closure = match &a.kind {
                        ExprKind::Closure { params, body, .. } => Some((params, body)),
                        ExprKind::Unary {
                            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                            expr,
                        } => match &expr.kind {
                            ExprKind::Closure { params, body, .. } => Some((params, body)),
                            _ => None,
                        },
                        _ => None,
                    };
                    if let Some((cparams, cbody)) = inner_closure
                        && !cparams.is_empty()
                    {
                        if !expr_mentions_ident(cbody, var) {
                            continue;
                        }
                        let mut param_tys: Vec<Option<TypeId>> = vec![None; cparams.len()];
                        if let Some(rty) = self.quick_infer_expr_ty_ex(receiver, default_nums) {
                            let mut rinner = self.sema.types.deref_inner(rty).unwrap_or(rty);
                            let mut found_gm = self.sema.find_generic_impl_method(rinner, method);
                            if found_gm.is_none() {
                                found_gm = self
                                    .sema
                                    .find_trait_impl_method(rinner, method, None)
                                    .or_else(|| {
                                        self.sema.find_trait_impl_method(rty, method, None)
                                    });
                            }
                            if found_gm.is_none()
                                && let Some(deref_tid) = self.sema.core_trait_id("ops", "Deref")
                            {
                                for _ in 0..3 {
                                    let Some(dt) = self.sema.resolve_assoc_type(
                                        rinner,
                                        Some(deref_tid),
                                        "Target",
                                    ) else {
                                        break;
                                    };
                                    if dt == rinner {
                                        break;
                                    }
                                    rinner = dt;
                                    found_gm = self
                                        .sema
                                        .find_generic_impl_method(rinner, method)
                                        .or_else(|| {
                                            self.sema.find_trait_impl_method(rinner, method, None)
                                        });
                                    if found_gm.is_some() {
                                        break;
                                    }
                                }
                            }
                            if let Some((_, impl_subst, fdecl, _, imp_mod, _)) = found_gm
                                && let Some(FnParam::Typed { ty: fpte, .. }) =
                                    fdecl.params.get(arg_i + 1)
                            {
                                let fb_opt: Option<Vec<TypeExpr>> = match &fpte.kind {
                                    TypeExprKind::ImplFn(fb) => Some(fb.params.clone()),
                                    TypeExprKind::Path {
                                        segs: fsegs,
                                        args: fargs,
                                    } if fsegs.len() == 1 && fargs.is_empty() => {
                                        fdecl.generics.iter().find_map(|gp| match gp {
                                            GenericParam::Type(__tp)
                                                if let TypeGenericParam {
                                                    name,
                                                    fn_bound: Some(fb),
                                                    ..
                                                } = __tp.as_ref()
                                                    && name == &fsegs[0] =>
                                            {
                                                Some(fb.params.clone())
                                            }
                                            _ => None,
                                        })
                                    }
                                    TypeExprKind::Ref { inner, .. } => match &inner.kind {
                                        TypeExprKind::DynTrait(__dt)
                                            if let DynTraitTypeExpr {
                                                fn_bound: Some(fb), ..
                                            } = __dt.as_ref() =>
                                        {
                                            Some(fb.params.clone())
                                        }
                                        TypeExprKind::Path {
                                            segs: fsegs,
                                            args: fargs,
                                        } if fsegs.len() == 1 && fargs.is_empty() => {
                                            fdecl.generics.iter().find_map(|gp| match gp {
                                                GenericParam::Type(__tp)
                                                    if let TypeGenericParam {
                                                        name,
                                                        fn_bound: Some(fb),
                                                        ..
                                                    } = __tp.as_ref()
                                                        && name == &fsegs[0] =>
                                                {
                                                    Some(fb.params.clone())
                                                }
                                                _ => None,
                                            })
                                        }
                                        _ => None,
                                    },
                                    TypeExprKind::FnPtr(__fp) => {
                                        let FnPtrTypeExpr { params: fp_ps, .. } = __fp.as_ref();
                                        Some(fp_ps.clone())
                                    }
                                    _ => None,
                                };
                                if let Some(fb_ps) = fb_opt
                                    && fb_ps.len() == cparams.len()
                                {
                                    self.sema.push_subst(impl_subst);
                                    for (pi, pte) in fb_ps.iter().enumerate() {
                                        if let Ok(pt) =
                                            self.sema.resolve_type(pte, imp_mod, Some(rinner))
                                        {
                                            param_tys[pi] = Some(pt);
                                        }
                                    }
                                    self.sema.pop_subst();
                                }
                            } else if let Some(fid) = self.sema.get_inherent_method(rinner, method)
                                && let Some(&pt) =
                                    self.sema.fn_sigs[fid.0 as usize].params.get(arg_i + 1)
                            {
                                let inner_pt = self.sema.types.deref_inner(pt).unwrap_or(pt);
                                let fn_ps = match self.sema.types.get(inner_pt).clone() {
                                    TypeKind::DynTrait(dt) => dt.fn_sig.map(|(ps, _)| ps),
                                    TypeKind::FnPtr(fp) => Some(fp.params),
                                    _ => None,
                                };
                                if let Some(fps) = fn_ps
                                    && fps.len() == cparams.len()
                                {
                                    for (pi, &fpt) in fps.iter().enumerate() {
                                        param_tys[pi] = Some(fpt);
                                    }
                                }
                            }
                            if cparams.len() == 1 && param_tys[0].is_none() {
                                param_tys[0] = if matches!(method.as_str(), "retain" | "retain_mut")
                                {
                                    self.sema.vec_elem_ty(rinner).map(|et| {
                                        self.sema.types.intern_ref(method == "retain_mut", et)
                                    })
                                } else if let TypeKind::Enum(et) =
                                    self.sema.types.get(rinner).clone()
                                    && let Some(v) = et.variants.iter().find(|v| {
                                        matches!(v.name.as_str(), "Some" | "Ok")
                                            && v.fields.len() == 1
                                    })
                                {
                                    Some(v.fields[0].ty)
                                } else {
                                    None
                                };
                            }
                        }
                        if cparams.len() == 1
                            && param_tys[0].is_none()
                            && let Some(ie) = self.infer_for_iter_elem_ty(receiver, default_nums)
                        {
                            param_tys[0] = if matches!(
                                method.as_str(),
                                "filter" | "find" | "min_by_key" | "max_by_key" | "inspect"
                            ) {
                                Some(self.sema.types.intern_ref(false, ie))
                            } else {
                                Some(ie)
                            };
                        }
                        let mark = self.hint_env.len();
                        for (cp, pt_opt) in cparams.iter().zip(param_tys) {
                            let pt = pt_opt.or_else(|| {
                                cp.ty
                                    .as_ref()
                                    .filter(|te| !type_expr_has_infer(te))
                                    .and_then(|te| {
                                        self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                                    })
                            });
                            if let Some(pt) = pt {
                                self.push_pat_hint_bindings(&cp.pat, pt, var);
                            }
                        }
                        let res = self.scan_expr_for_method_args(
                            var,
                            methods,
                            arity,
                            only_arg,
                            cbody,
                            default_nums,
                        );
                        self.hint_env.truncate(mark);
                        if res.is_some() {
                            return res;
                        }
                        continue;
                    }
                    if let Some(ts) = self.scan_expr_for_method_args(
                        var,
                        methods,
                        arity,
                        only_arg,
                        a,
                        default_nums,
                    ) {
                        return Some(ts);
                    }
                }
                None
            }
            ExprKind::Call { callee, args } => {
                if let Some(ts) = self.scan_expr_for_method_args(
                    var,
                    methods,
                    arity,
                    only_arg,
                    callee,
                    default_nums,
                ) {
                    return Some(ts);
                }
                let callee_params: Option<Vec<TypeId>> =
                    if let ExprKind::Path { segs, .. } = &callee.kind {
                        self.sema
                            .resolve_fn_path(segs, self.mod_id, self.self_ty)
                            .map(|fid| self.sema.fn_sigs[fid.0 as usize].params.clone())
                    } else {
                        None
                    };
                for (arg_i, a) in args.iter().enumerate() {
                    let inner_closure = match &a.kind {
                        ExprKind::Closure { params, body, .. } => Some((params, body)),
                        ExprKind::Unary {
                            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                            expr,
                        } => match &expr.kind {
                            ExprKind::Closure { params, body, .. } => Some((params, body)),
                            _ => None,
                        },
                        _ => None,
                    };
                    if let Some((cparams, cbody)) = inner_closure
                        && let Some(ref cpts) = callee_params
                        && let Some(&pt) = cpts.get(arg_i)
                    {
                        let inner_pt = self.sema.types.deref_inner(pt).unwrap_or(pt);
                        let fn_ps: Option<Vec<TypeId>> = match self.sema.types.get(inner_pt).clone()
                        {
                            TypeKind::DynTrait(dt) => dt.fn_sig.map(|(ps, _)| ps),
                            TypeKind::FnPtr(fp) => Some(fp.params),
                            _ => None,
                        };
                        if let Some(fps) = fn_ps
                            && fps.len() == cparams.len()
                        {
                            let mark = self.hint_env.len();
                            for (cp, &fpt) in cparams.iter().zip(fps.iter()) {
                                self.push_pat_hint_bindings(&cp.pat, fpt, var);
                            }
                            let res = self.scan_expr_for_method_args(
                                var,
                                methods,
                                arity,
                                only_arg,
                                cbody,
                                default_nums,
                            );
                            self.hint_env.truncate(mark);
                            if res.is_some() {
                                return res;
                            }
                            continue;
                        }
                    }
                    if let Some(ts) = self.scan_expr_for_method_args(
                        var,
                        methods,
                        arity,
                        only_arg,
                        a,
                        default_nums,
                    ) {
                        return Some(ts);
                    }
                }
                None
            }
            ExprKind::Block { block, .. } | ExprKind::Loop { body: block, .. } => self
                .scan_stmts_for_method_args_inner(
                    var,
                    methods,
                    arity,
                    only_arg,
                    &block.stmts,
                    block.tail.as_deref(),
                    default_nums,
                ),
            ExprKind::Async(__ae) => {
                let AsyncExpr { body: block, .. } = __ae.as_ref();
                self.scan_stmts_for_method_args_inner(
                    var,
                    methods,
                    arity,
                    only_arg,
                    &block.stmts,
                    block.tail.as_deref(),
                    default_nums,
                )
            }
            ExprKind::Closure { params, body, .. } => {
                if params.iter().any(|cp| pat_binds_name(&cp.pat, var)) {
                    return None;
                }
                let mark = self.hint_env.len();
                for p in params {
                    let pt = p
                        .ty
                        .as_ref()
                        .filter(|te| !type_expr_has_infer(te))
                        .and_then(|te| self.sema.resolve_type(te, self.mod_id, self.self_ty).ok())
                        .or_else(|| {
                            if let PatKind::Ident {
                                name: pname,
                                subpat: None,
                                ..
                            } = &p.pat.kind
                                && pname != var
                                && self.ctor_hint_depth < 4
                            {
                                self.ctor_hint_depth += 1;
                                let h = self.scan_expr_for_var_hint(pname, body);
                                self.ctor_hint_depth -= 1;
                                h
                            } else {
                                None
                            }
                        });
                    if let Some(pt) = pt {
                        self.push_pat_hint_bindings(&p.pat, pt, var);
                    } else {
                        self.push_pat_shadow_none(&p.pat, var);
                    }
                }
                let res = self.scan_expr_for_method_args(
                    var,
                    methods,
                    arity,
                    only_arg,
                    body,
                    default_nums,
                );
                self.hint_env.truncate(mark);
                res
            }
            ExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => {
                if let Some(ts) = self.scan_expr_for_method_args(
                    var,
                    methods,
                    arity,
                    only_arg,
                    cond,
                    default_nums,
                ) {
                    return Some(ts);
                }
                let mark = self.hint_env.len();
                self.push_cond_let_bindings(cond, var);
                let res = self.scan_stmts_for_method_args_inner(
                    var,
                    methods,
                    arity,
                    only_arg,
                    &then_blk.stmts,
                    then_blk.tail.as_deref(),
                    default_nums,
                );
                self.hint_env.truncate(mark);
                res.or_else(|| {
                    else_expr.as_deref().and_then(|e| {
                        self.scan_expr_for_method_args(
                            var,
                            methods,
                            arity,
                            only_arg,
                            e,
                            default_nums,
                        )
                    })
                })
            }
            ExprKind::While(__wh) => {
                let WhileExpr { cond, body, .. } = __wh.as_ref();
                if let Some(ts) = self.scan_expr_for_method_args(
                    var,
                    methods,
                    arity,
                    only_arg,
                    cond,
                    default_nums,
                ) {
                    return Some(ts);
                }
                let mark = self.hint_env.len();
                self.push_cond_let_bindings(cond, var);
                let res = self.scan_stmts_for_method_args_inner(
                    var,
                    methods,
                    arity,
                    only_arg,
                    &body.stmts,
                    body.tail.as_deref(),
                    default_nums,
                );
                self.hint_env.truncate(mark);
                res
            }
            ExprKind::IfLet(__il) => {
                let IfLetExpr {
                    pat,
                    scrutinee,
                    then_blk,
                    else_expr,
                } = __il.as_ref();
                if let Some(ts) = self.scan_expr_for_method_args(
                    var,
                    methods,
                    arity,
                    only_arg,
                    scrutinee,
                    default_nums,
                ) {
                    return Some(ts);
                }
                let res = if stmts_have_var_and_method(
                    &then_blk.stmts,
                    then_blk.tail.as_deref(),
                    var,
                    methods,
                ) {
                    let mark = self.hint_env.len();
                    if let Some(sty) =
                        self.quick_infer_expr_ty(scrutinee)
                            .or_else(|| match &pat.kind {
                                PatKind::Struct(__sp) => {
                                    let StructPat { path, .. } = __sp.as_ref();
                                    self.sema
                                        .resolve_enum_variant_path(path, self.mod_id, self.self_ty)
                                        .map(|(ty, _)| ty)
                                        .or_else(|| {
                                            self.sema.resolve_type_path(
                                                path,
                                                self.mod_id,
                                                self.self_ty,
                                            )
                                        })
                                }
                                PatKind::TupleStruct(__ts) => {
                                    let TupleStructPat { path, .. } = __ts.as_ref();
                                    self.sema
                                        .resolve_enum_variant_path(path, self.mod_id, self.self_ty)
                                        .map(|(ty, _)| ty)
                                        .or_else(|| {
                                            self.sema.resolve_type_path(
                                                path,
                                                self.mod_id,
                                                self.self_ty,
                                            )
                                        })
                                }
                                _ => None,
                            })
                    {
                        self.push_pat_hint_bindings(pat, sty, var);
                    } else {
                        let mut pnames = alloc::collections::BTreeSet::new();
                        super::super::super::closures::collect_pat_bindings(pat, &mut pnames);
                        for pn in pnames {
                            if pn != var {
                                self.hint_env.push((pn, None));
                            }
                        }
                    }
                    let r = self.scan_stmts_for_method_args_inner(
                        var,
                        methods,
                        arity,
                        only_arg,
                        &then_blk.stmts,
                        then_blk.tail.as_deref(),
                        default_nums,
                    );
                    self.hint_env.truncate(mark);
                    r
                } else {
                    None
                };
                res.or_else(|| {
                    else_expr.as_deref().and_then(|e| {
                        self.scan_expr_for_method_args(
                            var,
                            methods,
                            arity,
                            only_arg,
                            e,
                            default_nums,
                        )
                    })
                })
            }
            ExprKind::WhileLet(__wl) => {
                let WhileLetExpr {
                    pat,
                    scrutinee,
                    body,
                    ..
                } = __wl.as_ref();
                if let Some(ts) = self.scan_expr_for_method_args(
                    var,
                    methods,
                    arity,
                    only_arg,
                    scrutinee,
                    default_nums,
                ) {
                    return Some(ts);
                }
                if !stmts_have_var_and_method(&body.stmts, body.tail.as_deref(), var, methods) {
                    return None;
                }
                let mark = self.hint_env.len();
                if let Some(sty) = self.quick_infer_expr_ty(scrutinee) {
                    self.push_pat_hint_bindings(pat, sty, var);
                } else {
                    let mut pnames = alloc::collections::BTreeSet::new();
                    super::super::super::closures::collect_pat_bindings(pat, &mut pnames);
                    for pn in pnames {
                        if pn != var {
                            self.hint_env.push((pn, None));
                        }
                    }
                }
                let res = self.scan_stmts_for_method_args_inner(
                    var,
                    methods,
                    arity,
                    only_arg,
                    &body.stmts,
                    body.tail.as_deref(),
                    default_nums,
                );
                self.hint_env.truncate(mark);
                res
            }
            ExprKind::StructLit(__sl) => {
                let StructLitExpr { fields, base, .. } = __sl.as_ref();
                for (_, fe) in fields {
                    if let Some(ts) = self.scan_expr_for_method_args(
                        var,
                        methods,
                        arity,
                        only_arg,
                        fe,
                        default_nums,
                    ) {
                        return Some(ts);
                    }
                }
                base.as_deref().and_then(|b| {
                    self.scan_expr_for_method_args(var, methods, arity, only_arg, b, default_nums)
                })
            }
            ExprKind::For(__fe) => {
                let ForExpr {
                    pat, iter, body, ..
                } = __fe.as_ref();
                if let Some(ts) = self.scan_expr_for_method_args(
                    var,
                    methods,
                    arity,
                    only_arg,
                    iter,
                    default_nums,
                ) {
                    return Some(ts);
                }
                if !stmts_have_var_and_method(&body.stmts, body.tail.as_deref(), var, methods) {
                    return None;
                }
                let mark = self.hint_env.len();
                let iter_elem = self.infer_for_iter_elem_ty(iter, default_nums);
                if let Some(et) = iter_elem {
                    self.push_pat_hint_bindings(pat, et, var);
                } else {
                    self.push_pat_shadow_none(pat, var);
                }
                let res = self.scan_stmts_for_method_args_inner(
                    var,
                    methods,
                    arity,
                    only_arg,
                    &body.stmts,
                    body.tail.as_deref(),
                    default_nums,
                );
                self.hint_env.truncate(mark);
                res
            }
            ExprKind::Match { scrutinee, arms } => {
                if methods.contains(&"insert")
                    && arity == 2
                    && (only_arg.is_none() || only_arg == Some(1))
                    && let ExprKind::MethodCall(__mc) = &scrutinee.kind
                    && let MethodCallExpr {
                        receiver: entry_recv,
                        method: entry_m,
                        args: entry_args,
                        ..
                    } = __mc.as_ref()
                    && entry_m == "entry"
                    && entry_args.len() == 1
                    && Self::is_var_or_guard_path(entry_recv, var)
                {
                    let kt_opt = if only_arg.is_none() {
                        self.quick_infer_expr_ty_ex(&entry_args[0], default_nums)
                    } else {
                        None
                    };
                    if only_arg == Some(1) || kt_opt.is_some() {
                        for a in arms {
                            if let PatKind::TupleStruct(__ts) = &a.pat.kind
                                && let TupleStructPat { path, elems, .. } = __ts.as_ref()
                                && path.last().map(String::as_str) == Some("Vacant")
                                && elems.len() == 1
                                && let PatKind::Ident {
                                    name: ename,
                                    subpat: None,
                                    ..
                                } = &elems[0].kind
                                && let Some(vs) = self.scan_expr_for_method_args(
                                    ename,
                                    &["insert"],
                                    1,
                                    Some(0),
                                    &a.body,
                                    default_nums,
                                )
                                && let Some(&vt) = vs.first()
                            {
                                if only_arg == Some(1) {
                                    return Some(vec![vt]);
                                }
                                if let Some(kt) = kt_opt {
                                    return Some(vec![kt, vt]);
                                }
                            }
                        }
                    }
                }
                if let Some(ts) = self.scan_expr_for_method_args(
                    var,
                    methods,
                    arity,
                    only_arg,
                    scrutinee,
                    default_nums,
                ) {
                    return Some(ts);
                }
                let mut sty: Option<Option<TypeId>> = None;
                for a in arms {
                    if !expr_mentions_ident(&a.body, var) {
                        continue;
                    }
                    let st_opt = (*sty.get_or_insert_with(|| self.quick_infer_expr_ty(scrutinee)))
                        .or_else(|| match &a.pat.kind {
                            PatKind::Struct(__sp) => {
                                let StructPat { path, .. } = __sp.as_ref();
                                self.sema
                                    .resolve_enum_variant_path(path, self.mod_id, self.self_ty)
                                    .map(|(ty, _)| ty)
                                    .or_else(|| {
                                        self.sema.resolve_type_path(path, self.mod_id, self.self_ty)
                                    })
                            }
                            PatKind::TupleStruct(__ts) => {
                                let TupleStructPat { path, .. } = __ts.as_ref();
                                self.sema
                                    .resolve_enum_variant_path(path, self.mod_id, self.self_ty)
                                    .map(|(ty, _)| ty)
                                    .or_else(|| {
                                        self.sema.resolve_type_path(path, self.mod_id, self.self_ty)
                                    })
                            }
                            _ => None,
                        });
                    let mark = self.hint_env.len();
                    if let Some(st) = st_opt {
                        self.push_pat_hint_bindings(&a.pat, st, var);
                    }
                    let res = self.scan_expr_for_method_args(
                        var,
                        methods,
                        arity,
                        only_arg,
                        &a.body,
                        default_nums,
                    );
                    self.hint_env.truncate(mark);
                    if res.is_some() {
                        return res;
                    }
                }
                None
            }
            ExprKind::Unary { expr: e, .. }
            | ExprKind::Try(e)
            | ExprKind::Cast { expr: e, .. }
            | ExprKind::Field { base: e, .. } => {
                self.scan_expr_for_method_args(var, methods, arity, only_arg, e, default_nums)
            }
            ExprKind::Binary {
                op: BinOpKind::LogAnd,
                lhs,
                rhs,
            } => {
                if let Some(ts) =
                    self.scan_expr_for_method_args(var, methods, arity, only_arg, lhs, default_nums)
                {
                    return Some(ts);
                }
                let mark = self.hint_env.len();
                self.push_cond_let_bindings(lhs, var);
                let res = self.scan_expr_for_method_args(
                    var,
                    methods,
                    arity,
                    only_arg,
                    rhs,
                    default_nums,
                );
                self.hint_env.truncate(mark);
                res
            }
            ExprKind::Binary { lhs, rhs, .. }
            | ExprKind::Assign { lhs, rhs }
            | ExprKind::CompoundAssign { lhs, rhs, .. }
            | ExprKind::Index {
                base: lhs,
                index: rhs,
            } => self
                .scan_expr_for_method_args(var, methods, arity, only_arg, lhs, default_nums)
                .or_else(|| {
                    self.scan_expr_for_method_args(var, methods, arity, only_arg, rhs, default_nums)
                }),
            ExprKind::AssertEq(__aq) => {
                let AssertEqExpr { lhs, rhs, .. } = __aq.as_ref();
                self.scan_expr_for_method_args(var, methods, arity, only_arg, lhs, default_nums)
                    .or_else(|| {
                        self.scan_expr_for_method_args(
                            var,
                            methods,
                            arity,
                            only_arg,
                            rhs,
                            default_nums,
                        )
                    })
            }
            ExprKind::Tuple(es) | ExprKind::Array(es) => {
                for e in es {
                    if let Some(ts) = self.scan_expr_for_method_args(
                        var,
                        methods,
                        arity,
                        only_arg,
                        e,
                        default_nums,
                    ) {
                        return Some(ts);
                    }
                }
                None
            }
            _ => None,
        }
    }

    pub(super) fn scan_stmts_for_extend_elem_ty(
        &mut self,
        var: &str,
        stmts: &[Stmt],
        tail: Option<&Expr>,
        default_nums: bool,
    ) -> Option<TypeId> {
        if !stmts_have_var_and_method(stmts, tail, var, &["extend", "extend_from_slice"]) {
            return None;
        }
        self.scan_stmts_for_extend_elem_ty_inner(var, stmts, tail, default_nums)
    }

    fn scan_stmts_for_extend_elem_ty_inner(
        &mut self,
        var: &str,
        stmts: &[Stmt],
        tail: Option<&Expr>,
        default_nums: bool,
    ) -> Option<TypeId> {
        let saved_hints = self.hint_env.len();
        let mut res = None;
        for st in stmts {
            match &st.kind {
                StmtKind::Let(__ls) => {
                    let LetStmt { pat, ty, init, .. } = __ls.as_ref();
                    if let Some(ie) = init
                        && let Some(t) = self.scan_expr_for_extend_elem_ty(var, ie, default_nums)
                    {
                        res = Some(t);
                        break;
                    }
                    if pat_binds_name(pat, var) {
                        break;
                    }
                    let bty = ty
                        .as_ref()
                        .and_then(|te| self.sema.resolve_type(te, self.mod_id, self.self_ty).ok())
                        .or_else(|| {
                            init.as_ref()
                                .and_then(|ie| self.quick_infer_expr_ty_ex(ie, default_nums))
                        })
                        .or_else(|| {
                            let ie = init.as_ref()?;
                            let item_ty = self.infer_for_iter_elem_ty(ie, default_nums)?;
                            let empty_gid = self.sema.resolve_generic_type_path(
                                &[
                                    String::new(),
                                    String::from("core"),
                                    String::from("iter"),
                                    String::from("Empty"),
                                ],
                                self.mod_id,
                            )?;
                            self.sema
                                .instantiate_generic_type_mono(
                                    empty_gid,
                                    vec![MonoArg::Type(item_ty)],
                                    ie.span,
                                )
                                .ok()
                        });
                    if let Some(bt) = bty {
                        self.push_pat_hint_bindings(pat, bt, var);
                    } else {
                        fn shadow_pat_none(p: &Pat, skip: &str, out: &mut super::super::HintEnv) {
                            match &p.kind {
                                PatKind::Ident {
                                    name: bn, subpat, ..
                                } => {
                                    if bn != skip {
                                        out.push((bn.clone(), None));
                                    }
                                    if let Some(sp) = subpat {
                                        shadow_pat_none(sp, skip, out);
                                    }
                                }
                                PatKind::Tuple { elems, .. } => {
                                    for e in elems {
                                        shadow_pat_none(e, skip, out);
                                    }
                                }
                                PatKind::TupleStruct(__ts) => {
                                    let TupleStructPat { elems, .. } = __ts.as_ref();
                                    for e in elems {
                                        shadow_pat_none(e, skip, out);
                                    }
                                }
                                PatKind::Struct(__sp) => {
                                    let StructPat { fields, .. } = __sp.as_ref();
                                    for f in fields {
                                        shadow_pat_none(&f.pat, skip, out);
                                    }
                                }
                                PatKind::Ref { inner, .. } => shadow_pat_none(inner, skip, out),
                                PatKind::Or(ps) => {
                                    if let Some(first) = ps.first() {
                                        shadow_pat_none(first, skip, out);
                                    }
                                }
                                _ => {}
                            }
                        }
                        shadow_pat_none(pat, var, &mut self.hint_env);
                    }
                }
                StmtKind::Expr { expr, .. } => {
                    if let Some(t) = self.scan_expr_for_extend_elem_ty(var, expr, default_nums) {
                        res = Some(t);
                        break;
                    }
                }
                _ => {}
            }
        }
        if res.is_none() {
            res = tail.and_then(|t| self.scan_expr_for_extend_elem_ty(var, t, default_nums));
        }
        self.hint_env.truncate(saved_hints);
        res
    }

    fn scan_expr_for_extend_elem_ty(
        &mut self,
        var: &str,
        expr: &Expr,
        default_nums: bool,
    ) -> Option<TypeId> {
        match &expr.kind {
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr {
                    receiver,
                    method,
                    args,
                    ..
                } = __mc.as_ref()
                    && method == "extend"
                    && args.len() == 1
                    && is_var_path(receiver, var) =>
            {
                self.infer_for_iter_elem_ty(&args[0], default_nums)
            }
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr {
                    receiver,
                    method,
                    args,
                    ..
                } = __mc.as_ref()
                    && method == "extend_from_slice"
                    && args.len() == 1
                    && is_var_path(receiver, var) =>
            {
                let aty = self.quick_infer_expr_ty_ex(&args[0], default_nums)?;
                let inner = match self.sema.types.get(aty) {
                    TypeKind::Ref { inner, .. } => *inner,
                    _ => aty,
                };
                match self.sema.types.get(inner) {
                    TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                    _ => self.sema.vec_elem_ty(inner),
                }
            }
            ExprKind::Block { block, .. } | ExprKind::Loop { body: block, .. } => self
                .scan_stmts_for_extend_elem_ty_inner(
                    var,
                    &block.stmts,
                    block.tail.as_deref(),
                    default_nums,
                ),
            ExprKind::While(__wh) => {
                let WhileExpr { body: block, .. } = __wh.as_ref();
                self.scan_stmts_for_extend_elem_ty_inner(
                    var,
                    &block.stmts,
                    block.tail.as_deref(),
                    default_nums,
                )
            }
            ExprKind::WhileLet(__wl) => {
                let WhileLetExpr { body: block, .. } = __wl.as_ref();
                self.scan_stmts_for_extend_elem_ty_inner(
                    var,
                    &block.stmts,
                    block.tail.as_deref(),
                    default_nums,
                )
            }
            ExprKind::For(__fe) => {
                let ForExpr {
                    pat, iter, body, ..
                } = __fe.as_ref();
                let mark = self.hint_env.len();
                if let Some(elem_ty) = self.infer_for_iter_elem_ty(iter, default_nums) {
                    self.push_pat_hint_bindings(pat, elem_ty, var);
                }
                let res = self.scan_stmts_for_extend_elem_ty_inner(
                    var,
                    &body.stmts,
                    body.tail.as_deref(),
                    default_nums,
                );
                self.hint_env.truncate(mark);
                res
            }
            ExprKind::If {
                then_blk,
                else_expr,
                ..
            } => self
                .scan_stmts_for_extend_elem_ty_inner(
                    var,
                    &then_blk.stmts,
                    then_blk.tail.as_deref(),
                    default_nums,
                )
                .or_else(|| {
                    else_expr
                        .as_deref()
                        .and_then(|e| self.scan_expr_for_extend_elem_ty(var, e, default_nums))
                }),
            ExprKind::IfLet(__il) => {
                let IfLetExpr {
                    pat,
                    scrutinee,
                    then_blk,
                    else_expr,
                } = __il.as_ref();
                let mark = self.hint_env.len();
                if let Some(sty) = self.quick_infer_expr_ty_ex(scrutinee, default_nums) {
                    self.push_pat_hint_bindings(pat, sty, var);
                } else {
                    fn push_self_typed_pat(this: &mut BodyChecker<'_>, p: &Pat, skip_name: &str) {
                        match &p.kind {
                            PatKind::Struct(__sp) => {
                                let StructPat { path, .. } = __sp.as_ref();
                                if let Some(ty) = this
                                    .sema
                                    .resolve_enum_variant_path(path, this.mod_id, this.self_ty)
                                    .map(|(ety, _)| ety)
                                    .or_else(|| {
                                        this.sema.resolve_type_path(path, this.mod_id, this.self_ty)
                                    })
                                {
                                    this.push_pat_hint_bindings(p, ty, skip_name);
                                }
                            }
                            PatKind::Tuple { elems, .. } => {
                                for ep in elems {
                                    push_self_typed_pat(this, ep, skip_name);
                                }
                            }
                            PatKind::TupleStruct(__ts) => {
                                let TupleStructPat { elems, .. } = __ts.as_ref();
                                for ep in elems {
                                    push_self_typed_pat(this, ep, skip_name);
                                }
                            }
                            PatKind::Ref { inner, .. } => {
                                push_self_typed_pat(this, inner, skip_name);
                            }
                            PatKind::Ident {
                                subpat: Some(sp), ..
                            } => {
                                push_self_typed_pat(this, sp, skip_name);
                            }
                            _ => {}
                        }
                    }
                    push_self_typed_pat(self, pat, var);
                }
                let then_res = self.scan_stmts_for_extend_elem_ty_inner(
                    var,
                    &then_blk.stmts,
                    then_blk.tail.as_deref(),
                    default_nums,
                );
                self.hint_env.truncate(mark);
                then_res.or_else(|| {
                    else_expr
                        .as_deref()
                        .and_then(|e| self.scan_expr_for_extend_elem_ty(var, e, default_nums))
                })
            }
            ExprKind::Match { arms, .. } => arms
                .iter()
                .find_map(|a| self.scan_expr_for_extend_elem_ty(var, &a.body, default_nums)),
            ExprKind::Closure { params, body, .. } => {
                if params.iter().any(|cp| pat_binds_name(&cp.pat, var)) {
                    return None;
                }
                let mark = self.hint_env.len();
                for cp in params {
                    if let Some(pte) = cp.ty.as_ref().filter(|te| !type_expr_has_infer(te))
                        && let Ok(pt) = self.sema.resolve_type(pte, self.mod_id, self.self_ty)
                    {
                        self.push_pat_hint_bindings(&cp.pat, pt, var);
                    } else {
                        self.push_pat_shadow_none(&cp.pat, var);
                    }
                }
                let res = self.scan_expr_for_extend_elem_ty(var, body, default_nums);
                self.hint_env.truncate(mark);
                res
            }
            _ => None,
        }
    }

    pub(super) fn disambiguate_extend_ref_elem(
        &mut self,
        name: &str,
        et: TypeId,
        rem_stmts: &[Stmt],
        tail: Option<&Expr>,
        block_expected: Option<TypeId>,
    ) -> TypeId {
        let TypeKind::Ref {
            mutable: false,
            inner,
        } = self.sema.types.get(et).clone()
        else {
            return et;
        };
        if self.sema.type_needs_drop(inner) {
            return et;
        }
        fn expr_has_extend_on(var: &str, e: &Expr) -> bool {
            match &e.kind {
                ExprKind::MethodCall(__mc)
                    if let MethodCallExpr {
                        receiver,
                        method,
                        args,
                        ..
                    } = __mc.as_ref()
                        && method == "extend"
                        && args.len() == 1
                        && is_var_path(receiver, var) =>
                {
                    true
                }
                ExprKind::Block { block, .. } | ExprKind::Loop { body: block, .. } => {
                    block_has_extend_on(var, block)
                }
                ExprKind::While(__wh) => {
                    let WhileExpr { body: block, .. } = __wh.as_ref();
                    block_has_extend_on(var, block)
                }
                ExprKind::WhileLet(__wl) => {
                    let WhileLetExpr { body: block, .. } = __wl.as_ref();
                    block_has_extend_on(var, block)
                }
                ExprKind::For(__fe) => {
                    let ForExpr { body: block, .. } = __fe.as_ref();
                    block_has_extend_on(var, block)
                }
                ExprKind::Async(__ae) => {
                    let AsyncExpr { body: block, .. } = __ae.as_ref();
                    block_has_extend_on(var, block)
                }
                ExprKind::If {
                    then_blk,
                    else_expr,
                    ..
                } => {
                    block_has_extend_on(var, then_blk)
                        || else_expr
                            .as_deref()
                            .is_some_and(|ee| expr_has_extend_on(var, ee))
                }
                ExprKind::IfLet(__il) => {
                    let IfLetExpr {
                        then_blk,
                        else_expr,
                        ..
                    } = __il.as_ref();
                    block_has_extend_on(var, then_blk)
                        || else_expr
                            .as_deref()
                            .is_some_and(|ee| expr_has_extend_on(var, ee))
                }
                ExprKind::Match { arms, .. } => {
                    arms.iter().any(|a| expr_has_extend_on(var, &a.body))
                }
                _ => false,
            }
        }
        fn block_has_extend_on(var: &str, b: &Block) -> bool {
            b.stmts.iter().any(|s| match &s.kind {
                StmtKind::Expr { expr, .. } => expr_has_extend_on(var, expr),
                StmtKind::Let(__ls) => {
                    let LetStmt { init, .. } = __ls.as_ref();
                    init.as_ref().is_some_and(|ie| expr_has_extend_on(var, ie))
                }
                StmtKind::Item(_) => false,
            }) || b
                .tail
                .as_deref()
                .is_some_and(|t| expr_has_extend_on(var, t))
        }
        let non_extend_stmts: Vec<Stmt> = rem_stmts
            .iter()
            .filter(|st| !match &st.kind {
                StmtKind::Expr { expr, .. } => expr_has_extend_on(name, expr),
                StmtKind::Let(__ls) => {
                    let LetStmt { init, .. } = __ls.as_ref();
                    init.as_ref().is_some_and(|ie| expr_has_extend_on(name, ie))
                }
                StmtKind::Item(_) => false,
            })
            .cloned()
            .collect();
        if let Some(vh) =
            self.scan_stmts_for_var_hint(name, &non_extend_stmts, tail, block_expected)
        {
            let elem_from_vh = self.sema.vec_elem_ty(vh).or_else(|| {
                match self
                    .sema
                    .types
                    .get(self.sema.types.deref_inner(vh).unwrap_or(vh))
                {
                    TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                    _ => None,
                }
            });
            if elem_from_vh == Some(inner) {
                return inner;
            }
        }
        if self.sema.types.is_int(inner) {
            let is_u8 = inner == TY_U8;
            fn has_untyped_int_elem_call(var: &str, is_u8: bool, e: &Expr) -> bool {
                match &e.kind {
                    ExprKind::MethodCall(__mc) => {
                        let MethodCallExpr {
                            receiver,
                            method,
                            args,
                            ..
                        } = __mc.as_ref();
                        if is_var_path(receiver, var) {
                            let matched = match (method.as_str(), args.len()) {
                                ("resize", 2) => is_untyped_int_expr(&args[1]),
                                ("push" | "push_back" | "push_front", 1) => {
                                    is_untyped_int_expr(&args[0])
                                }
                                ("get" | "get_mut" | "drain", 1)
                                    if is_u8 && matches!(args[0].kind, ExprKind::Range { .. }) =>
                                {
                                    true
                                }
                                _ => false,
                            };
                            if matched {
                                return true;
                            }
                        }
                        has_untyped_int_elem_call(var, is_u8, receiver)
                            || args
                                .iter()
                                .any(|a| has_untyped_int_elem_call(var, is_u8, a))
                    }
                    ExprKind::Try(inner_e) | ExprKind::Unary { expr: inner_e, .. } => {
                        has_untyped_int_elem_call(var, is_u8, inner_e)
                    }
                    ExprKind::Block { block, .. } | ExprKind::Loop { body: block, .. } => {
                        block_has_int_elem_call(var, is_u8, block)
                    }
                    ExprKind::While(__wh) => {
                        let WhileExpr { body: block, .. } = __wh.as_ref();
                        block_has_int_elem_call(var, is_u8, block)
                    }
                    ExprKind::WhileLet(__wl) => {
                        let WhileLetExpr { body: block, .. } = __wl.as_ref();
                        block_has_int_elem_call(var, is_u8, block)
                    }
                    ExprKind::For(__fe) => {
                        let ForExpr { body: block, .. } = __fe.as_ref();
                        block_has_int_elem_call(var, is_u8, block)
                    }
                    ExprKind::If {
                        cond,
                        then_blk,
                        else_expr,
                        ..
                    } => {
                        has_untyped_int_elem_call(var, is_u8, cond)
                            || block_has_int_elem_call(var, is_u8, then_blk)
                            || else_expr
                                .as_deref()
                                .is_some_and(|ee| has_untyped_int_elem_call(var, is_u8, ee))
                    }
                    ExprKind::IfLet(__il) => {
                        let IfLetExpr {
                            scrutinee,
                            then_blk,
                            else_expr,
                            ..
                        } = __il.as_ref();
                        has_untyped_int_elem_call(var, is_u8, scrutinee)
                            || block_has_int_elem_call(var, is_u8, then_blk)
                            || else_expr
                                .as_deref()
                                .is_some_and(|ee| has_untyped_int_elem_call(var, is_u8, ee))
                    }
                    _ => false,
                }
            }
            fn block_has_int_elem_call(var: &str, is_u8: bool, b: &Block) -> bool {
                b.stmts.iter().any(|s| match &s.kind {
                    StmtKind::Expr { expr, .. } => has_untyped_int_elem_call(var, is_u8, expr),
                    StmtKind::Let(__ls) => {
                        let LetStmt { init, .. } = __ls.as_ref();
                        init.as_ref()
                            .is_some_and(|ie| has_untyped_int_elem_call(var, is_u8, ie))
                    }
                    StmtKind::Item(_) => false,
                }) || b
                    .tail
                    .as_deref()
                    .is_some_and(|t| has_untyped_int_elem_call(var, is_u8, t))
            }
            let found_int_call = rem_stmts.iter().any(|s| match &s.kind {
                StmtKind::Expr { expr, .. } => has_untyped_int_elem_call(name, is_u8, expr),
                StmtKind::Let(__ls) => {
                    let LetStmt { init, .. } = __ls.as_ref();
                    init.as_ref()
                        .is_some_and(|ie| has_untyped_int_elem_call(name, is_u8, ie))
                }
                StmtKind::Item(_) => false,
            }) || tail
                .is_some_and(|t| has_untyped_int_elem_call(name, is_u8, t));
            if found_int_call {
                return inner;
            }
        }
        et
    }

    pub(super) fn scan_stmts_for_into_iter_inspect_elem(
        &mut self,
        var: &str,
        gid: GenericTypeId,
        stmts: &[Stmt],
    ) -> Option<TypeId> {
        let ii_tid = self.sema.core_trait_id("iter", "IntoIterator")?;
        let mut key_ty_opt: Option<(TypeId, usize)> = None;
        self.sema.sync_trait_impl_index();
        let ii_idxs = self
            .sema
            .trait_impls_by_trait
            .get(&ii_tid)
            .cloned()
            .unwrap_or_default();
        for ti_idx in ii_idxs {
            if self.sema.trait_impls[ti_idx].block.generics.len() != 1 {
                continue;
            }
            let ti_mod = self.sema.trait_impls[ti_idx].mod_id;
            let GenericParam::Type(__tp) = self.sema.trait_impls[ti_idx].block.generics[0].clone()
            else {
                continue;
            };
            let TypeGenericParam { name: tname, .. } = __tp.as_ref();
            let target_base = match &self.sema.trait_impls[ti_idx].block.target.kind {
                TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                _ => &self.sema.trait_impls[ti_idx].block.target,
            };
            let TypeExprKind::Path { segs, .. } = &target_base.kind else {
                continue;
            };
            if self.sema.resolve_generic_type_path(segs, ti_mod) != Some(gid) {
                continue;
            }
            let key_te_opt = self.sema.trait_impls[ti_idx].block.items.iter().find_map(|it| {
                if let ItemKind::TypeAlias(__ta) = &it.kind && let TypeAliasDecl { name, ty, .. } = __ta.as_ref()
                    && name == "Item"
                    && let TypeExprKind::Tuple(elems) = &ty.kind
                    && elems.len() == 2
                {
                    let is_t = |te: &TypeExpr| -> bool {
                        let inner = match &te.kind {
                            TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                            _ => te,
                        };
                        matches!(&inner.kind, TypeExprKind::Path { segs: s, args: a } if s.len() == 1 && a.is_empty() && s[0] == *tname)
                    };
                    if is_t(&elems[1]) && !type_expr_has_infer(&elems[0]) {
                        return Some(elems[0].clone());
                    }
                }
                None
            });
            if let Some(kte) = key_te_opt {
                let saved = core::mem::take(&mut self.sema.subst_stack);
                let kt = self.sema.resolve_type(&kte, ti_mod, None).ok();
                self.sema.subst_stack = saved;
                if let Some(k) = kt {
                    key_ty_opt = Some((k, 0));
                    break;
                }
            }
        }
        let (key_ty, key_idx) = key_ty_opt?;
        let val_idx = 1 - key_idx;
        fn find_inspect_closure<'b>(
            var: &str,
            e: &'b Expr,
        ) -> Option<(&'b [ClosureParam], &'b Expr)> {
            if let ExprKind::MethodCall(__mc) = &e.kind
                && let MethodCallExpr {
                    receiver,
                    method,
                    args,
                    ..
                } = __mc.as_ref()
            {
                if matches!(method.as_str(), "inspect" | "for_each" | "filter" | "map")
                    && args.len() == 1
                    && let ExprKind::Closure { params, body, .. } = &args[0].kind
                    && params.len() == 1
                {
                    let mut cur = receiver.as_ref();
                    while let ExprKind::MethodCall(__mc) = &cur.kind
                        && let MethodCallExpr {
                            receiver: r,
                            method: m,
                            ..
                        } = __mc.as_ref()
                    {
                        if matches!(
                            m.as_str(),
                            "into_iter" | "iter" | "iter_mut" | "rev" | "take" | "skip"
                        ) && is_var_path(r, var)
                        {
                            return Some((params.as_slice(), body.as_ref()));
                        }
                        cur = r.as_ref();
                    }
                }
                return find_inspect_closure(var, receiver);
            }
            None
        }
        for st in stmts {
            let e_opt = match &st.kind {
                StmtKind::Let(__ls) => {
                    let LetStmt { init, .. } = __ls.as_ref();
                    init.as_ref()
                }
                StmtKind::Expr { expr, .. } => Some(expr),
                _ => None,
            };
            let Some(e) = e_opt else { continue };
            if let Some((params, body)) = find_inspect_closure(var, e) {
                let inner_pat = match &params[0].pat.kind {
                    PatKind::Ref { inner, .. } => inner.as_ref(),
                    _ => &params[0].pat,
                };
                if let PatKind::Tuple { elems, .. } = &inner_pat.kind
                    && elems.len() == 2
                    && let PatKind::Ident {
                        name: vname,
                        subpat: None,
                        ..
                    } = &elems[val_idx].kind
                {
                    let mark = self.hint_env.len();
                    self.push_pat_hint_bindings(&elems[key_idx], key_ty, vname);
                    let res = self.scan_expr_for_var_hint(vname, body);
                    self.hint_env.truncate(mark);
                    if let Some(vt) = res {
                        return Some(self.sema.types.deref_inner(vt).unwrap_or(vt));
                    }
                }
            }
        }
        None
    }

    pub(super) fn scan_stmts_for_entry_or_index_elem(
        &mut self,
        var: &str,
        stmts: &[Stmt],
        tail: Option<&Expr>,
        default_nums: bool,
    ) -> Option<TypeId> {
        for (i, st) in stmts.iter().enumerate() {
            match &st.kind {
                StmtKind::Let(__ls)
                    if let LetStmt {
                        pat:
                            Pat {
                                kind:
                                    PatKind::Ident {
                                        name: ename,
                                        subpat: None,
                                        ..
                                    },
                                ..
                            },
                        init:
                            Some(Expr {
                                kind: ExprKind::MethodCall(__mc),
                                ..
                            }),
                        ..
                    } = __ls.as_ref()
                        && let MethodCallExpr {
                            receiver, method, ..
                        } = __mc.as_ref()
                        && is_var_path(receiver, var)
                        && method.contains("entry") =>
                {
                    if let Some(ts) = self.scan_stmts_for_method_args(
                        ename,
                        &["insert"],
                        1,
                        &stmts[i + 1..],
                        tail,
                        default_nums,
                    ) {
                        return Some(ts[0]);
                    }
                }
                StmtKind::Expr { expr, .. } => match &expr.kind {
                    ExprKind::Block { block, .. } => {
                        if let Some(t) = self.scan_stmts_for_entry_or_index_elem(
                            var,
                            &block.stmts,
                            block.tail.as_deref(),
                            default_nums,
                        ) {
                            return Some(t);
                        }
                    }
                    ExprKind::Binary {
                        op: BinOpKind::Eq | BinOpKind::Ne,
                        lhs,
                        rhs,
                    } => {
                        let val_opt = match (&lhs.kind, &rhs.kind) {
                            (ExprKind::Index { base, .. }, _) if is_var_path(base, var) => {
                                Some(rhs.as_ref())
                            }
                            (_, ExprKind::Index { base, .. }) if is_var_path(base, var) => {
                                Some(lhs.as_ref())
                            }
                            _ => None,
                        };
                        if let Some(ve) = val_opt
                            && let Some(vt) = self.quick_infer_expr_ty_ex(ve, default_nums)
                        {
                            return Some(vt);
                        }
                    }
                    ExprKind::AssertEq(__aq) => {
                        let AssertEqExpr { lhs, rhs, .. } = __aq.as_ref();
                        let val_opt = match (&lhs.kind, &rhs.kind) {
                            (ExprKind::Index { base, .. }, _) if is_var_path(base, var) => {
                                Some(rhs.as_ref())
                            }
                            (_, ExprKind::Index { base, .. }) if is_var_path(base, var) => {
                                Some(lhs.as_ref())
                            }
                            _ => None,
                        };
                        if let Some(ve) = val_opt
                            && let Some(vt) = self.quick_infer_expr_ty_ex(ve, default_nums)
                        {
                            return Some(vt);
                        }
                    }
                    _ => {}
                },
                _ => {}
            }
        }
        None
    }
}
