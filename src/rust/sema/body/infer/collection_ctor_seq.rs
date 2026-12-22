//! Constructor hint inference for sequences, sets, cells, and generic empty collections.

use super::*;

impl<'a> BodyChecker<'a> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn infer_seq_set_ctor_hint(
        &mut self,
        name: &str,
        init: &Expr,
        rem_stmts: &[Stmt],
        tail: Option<&Expr>,
        block_expected: Option<TypeId>,
        default_nums: bool,
        call_args: &[Expr],
        ctor: &str,
        raw_gid: GenericTypeId,
        gid: GenericTypeId,
        raw_arity: usize,
        type_name: &str,
        type_arity: usize,
    ) -> ControlFlow<Option<TypeId>> {
        match type_name {
            "CFMutableArray" if type_arity == 1 && ctor == "empty" => {
                if let Some(ins_args) = self.scan_stmts_for_method_args(
                    name,
                    &["insert"],
                    2,
                    rem_stmts,
                    tail,
                    default_nums,
                ) {
                    let elem = self
                        .sema
                        .types
                        .deref_inner(ins_args[1])
                        .unwrap_or(ins_args[1]);
                    if let Ok(arr_ty) = self.sema.instantiate_generic_type_mono(
                        gid,
                        vec![MonoArg::Type(elem)],
                        init.span,
                    ) {
                        if let Some(ret_gid) = self
                            .sema
                            .find_generic_impl_for_type_template(gid, "empty")
                            .and_then(|(_, imp, fdecl, _)| {
                                let TypeExprKind::Path { segs: rsegs, .. } =
                                    &fdecl.ret.as_ref()?.kind
                                else {
                                    return None;
                                };
                                self.sema.resolve_generic_type_path(rsegs, imp.mod_id)
                            })
                            && let Ok(wrapped) = self.sema.instantiate_generic_type_mono(
                                ret_gid,
                                vec![MonoArg::Type(arr_ty)],
                                init.span,
                            )
                        {
                            return ControlFlow::Break(Some(wrapped));
                        }
                        return ControlFlow::Break(Some(arr_ty));
                    }
                }
            }
            "Vec" | "TryVec" | "BinaryHeap" | "FuturesUnordered" if type_arity == 1 => {
                if let Some(elem) = self
                    .scan_stmts_for_method_args(name, &["push"], 1, rem_stmts, tail, default_nums)
                    .map(|ts| ts[0])
                    .filter(|&e| !self.sema.types.is_unsized(e))
                    .or_else(|| {
                        self.infer_generic_enum_from_push_args(
                            name,
                            &["push"],
                            rem_stmts,
                            default_nums,
                            init.span,
                        )
                    })
                    .or_else(|| {
                        let et = self.scan_stmts_for_extend_elem_ty(
                            name,
                            rem_stmts,
                            tail,
                            default_nums,
                        )?;
                        Some(self.disambiguate_extend_ref_elem(
                            name,
                            et,
                            rem_stmts,
                            tail,
                            block_expected,
                        ))
                    })
                    .or_else(|| self.scan_stmts_for_iter_find_elem_ty(name, rem_stmts, tail))
                    .or_else(|| self.scan_stmts_for_iter_param_item_ty(name, rem_stmts, tail))
                    .or_else(|| {
                        fn is_var_or_borrowed_slice(e: &Expr, var: &str) -> bool {
                            if is_var_path(e, var) {
                                return true;
                            }
                            match &e.kind {
                                ExprKind::Unary {
                                    op: UnaryOp::AddrOf | UnaryOp::AddrOfMut | UnaryOp::Deref,
                                    expr,
                                } => is_var_or_borrowed_slice(expr, var),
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
                                            "borrow"
                                                | "borrow_mut"
                                                | "lock"
                                                | "read"
                                                | "write"
                                                | "unwrap"
                                                | "expect"
                                                | "as_slice"
                                                | "as_mut_slice"
                                                | "as_ref"
                                                | "deref"
                                        ) =>
                                {
                                    is_var_or_borrowed_slice(receiver, var)
                                }
                                _ => false,
                            }
                        }
                        fn slice_elem_from_other(
                            this: &mut BodyChecker<'_>,
                            other: &Expr,
                            default_nums: bool,
                        ) -> Option<TypeId> {
                            if let Some(t) = this.quick_infer_expr_ty_ex(other, default_nums) {
                                let inner = this.sema.types.deref_inner(t).unwrap_or(t);
                                match this.sema.types.get(inner) {
                                    TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => {
                                        return Some(*e);
                                    }
                                    _ => {
                                        if let Some(e) = this.sema.vec_elem_ty(inner) {
                                            return Some(e);
                                        }
                                    }
                                }
                            }
                            let unwrapped = match &other.kind {
                                ExprKind::Unary {
                                    op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                    expr,
                                } => expr.as_ref(),
                                _ => other,
                            };
                            if let ExprKind::Array(es) = &unwrapped.kind
                                && let Some(first) = es.first()
                            {
                                return this.quick_infer_expr_ty_ex(first, default_nums);
                            }
                            None
                        }
                        for st in rem_stmts {
                            if let StmtKind::Expr { expr, .. } = &st.kind
                                && let Some((lhs, rhs)) = match &expr.kind {
                                    ExprKind::AssertEq(ae) => Some((&ae.lhs, &ae.rhs)),
                                    ExprKind::Binary {
                                        op: BinOpKind::Eq | BinOpKind::Ne,
                                        lhs,
                                        rhs,
                                    } => Some((lhs, rhs)),
                                    _ => None,
                                }
                            {
                                if is_var_or_borrowed_slice(lhs, name)
                                    && let Some(et) = slice_elem_from_other(self, rhs, default_nums)
                                    && !self.sema.types.is_unsized(et)
                                {
                                    return Some(et);
                                }
                                if is_var_or_borrowed_slice(rhs, name)
                                    && let Some(et) = slice_elem_from_other(self, lhs, default_nums)
                                    && !self.sema.types.is_unsized(et)
                                {
                                    return Some(et);
                                }
                            }
                        }
                        None
                    })
                    .or_else(|| {
                        // `let mut f = |ty: ValType, vec: &mut TryVec<_>| { vec.push(ty)?; ... }; ... f(p, &mut var)`
                        let mut local_closures: Vec<(&str, &[ClosureParam], &Expr)> = Vec::new();
                        for st in rem_stmts {
                            if let StmtKind::Let(__ls) = &st.kind
                                && let LetStmt {
                                    pat:
                                        Pat {
                                            kind:
                                                PatKind::Ident {
                                                    name: cname,
                                                    subpat: None,
                                                    ..
                                                },
                                            ..
                                        },
                                    init:
                                        Some(Expr {
                                            kind: ExprKind::Closure { params, body, .. },
                                            ..
                                        }),
                                    ..
                                } = __ls.as_ref()
                            {
                                local_closures.push((
                                    cname.as_str(),
                                    params.as_slice(),
                                    body.as_ref(),
                                ));
                            }
                        }
                        if local_closures.is_empty() {
                            return None;
                        }
                        fn find_closure_call_slot(
                            e: &Expr,
                            cname: &str,
                            var: &str,
                        ) -> Option<usize> {
                            match &e.kind {
                                ExprKind::Call { callee, args } => {
                                    if is_var_path(callee, cname) {
                                        for (idx, a) in args.iter().enumerate() {
                                            let inner = match &a.kind {
                                                ExprKind::Unary {
                                                    op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                                    expr,
                                                } => expr.as_ref(),
                                                _ => a,
                                            };
                                            if is_var_path(inner, var) {
                                                return Some(idx);
                                            }
                                        }
                                    }
                                    find_closure_call_slot(callee, cname, var).or_else(|| {
                                        args.iter()
                                            .find_map(|a| find_closure_call_slot(a, cname, var))
                                    })
                                }
                                ExprKind::MethodCall(__mc) => {
                                    let MethodCallExpr { receiver, args, .. } = __mc.as_ref();
                                    find_closure_call_slot(receiver, cname, var).or_else(|| {
                                        args.iter()
                                            .find_map(|a| find_closure_call_slot(a, cname, var))
                                    })
                                }
                                ExprKind::Closure { body, .. }
                                | ExprKind::Try(body)
                                | ExprKind::Unary { expr: body, .. }
                                | ExprKind::Field { base: body, .. } => {
                                    find_closure_call_slot(body, cname, var)
                                }
                                ExprKind::Block { block, .. } => block
                                    .stmts
                                    .iter()
                                    .find_map(|s| match &s.kind {
                                        StmtKind::Expr { expr: ie, .. } => {
                                            find_closure_call_slot(ie, cname, var)
                                        }
                                        StmtKind::Let(__ls)
                                            if let LetStmt { init: Some(ie), .. } =
                                                __ls.as_ref() =>
                                        {
                                            find_closure_call_slot(ie, cname, var)
                                        }
                                        _ => None,
                                    })
                                    .or_else(|| {
                                        block
                                            .tail
                                            .as_deref()
                                            .and_then(|t| find_closure_call_slot(t, cname, var))
                                    }),
                                _ => None,
                            }
                        }
                        for (cname, cparams, cbody) in local_closures {
                            let slot_opt = rem_stmts
                                .iter()
                                .find_map(|s| match &s.kind {
                                    StmtKind::Expr { expr: ie, .. } => {
                                        find_closure_call_slot(ie, cname, name)
                                    }
                                    StmtKind::Let(__ls)
                                        if let LetStmt { init: Some(ie), .. } = __ls.as_ref() =>
                                    {
                                        find_closure_call_slot(ie, cname, name)
                                    }
                                    _ => None,
                                })
                                .or_else(|| {
                                    tail.and_then(|t| find_closure_call_slot(t, cname, name))
                                });
                            let Some(slot) = slot_opt else {
                                continue;
                            };
                            let Some(cp) = cparams.get(slot) else {
                                continue;
                            };
                            let PatKind::Ident {
                                name: param_var,
                                subpat: None,
                                ..
                            } = &cp.pat.kind
                            else {
                                continue;
                            };
                            let mark = self.hint_env.len();
                            for other_cp in cparams {
                                if let Some(te) = &other_cp.ty
                                    && !super::super::type_expr_has_infer(te)
                                    && let Ok(rt) =
                                        self.sema.resolve_type(te, self.mod_id, self.self_ty)
                                {
                                    self.push_pat_hint_bindings(&other_cp.pat, rt, param_var);
                                }
                            }
                            let found = self
                                .scan_stmts_for_method_args(
                                    param_var,
                                    &["push"],
                                    1,
                                    &[],
                                    Some(cbody),
                                    default_nums,
                                )
                                .map(|ts| ts[0])
                                .filter(|&e| !self.sema.types.is_unsized(e));
                            self.hint_env.truncate(mark);
                            if found.is_some() {
                                return found;
                            }
                        }
                        None
                    })
                    .or_else(|| {
                        // Nested `Vec<Vec<T>>`: `v.push(Vec::new()); v[i].push(elem);`.
                        let vgid = self.sema.core_vec_gid()?;
                        fn scan_idx_push(
                            this: &mut BodyChecker<'_>,
                            name: &str,
                            e: &Expr,
                            default_nums: bool,
                        ) -> Option<TypeId> {
                            match &e.kind {
                                ExprKind::MethodCall(__mc) => {
                                    let MethodCallExpr {
                                        receiver,
                                        method,
                                        args,
                                        ..
                                    } = __mc.as_ref();
                                    if method == "push"
                                        && args.len() == 1
                                        && let ExprKind::Index { base, .. } = &receiver.kind
                                        && is_var_path(base, name)
                                        && let Some(t) =
                                            this.quick_infer_expr_ty_ex(&args[0], default_nums)
                                        && !this.sema.types.is_unsized(t)
                                    {
                                        return Some(t);
                                    }
                                    scan_idx_push(this, name, receiver, default_nums).or_else(
                                        || {
                                            args.iter().find_map(|a| {
                                                scan_idx_push(this, name, a, default_nums)
                                            })
                                        },
                                    )
                                }
                                ExprKind::Block { block, .. }
                                | ExprKind::Loop { body: block, .. } => scan_idx_push_stmts(
                                    this,
                                    name,
                                    &block.stmts,
                                    block.tail.as_deref(),
                                    default_nums,
                                ),
                                ExprKind::While(__wh) => {
                                    let WhileExpr { body: block, .. } = __wh.as_ref();
                                    scan_idx_push_stmts(
                                        this,
                                        name,
                                        &block.stmts,
                                        block.tail.as_deref(),
                                        default_nums,
                                    )
                                }
                                ExprKind::WhileLet(__wl) => {
                                    let WhileLetExpr { body: block, .. } = __wl.as_ref();
                                    scan_idx_push_stmts(
                                        this,
                                        name,
                                        &block.stmts,
                                        block.tail.as_deref(),
                                        default_nums,
                                    )
                                }
                                ExprKind::For(__fe) => {
                                    let ForExpr { body: block, .. } = __fe.as_ref();
                                    scan_idx_push_stmts(
                                        this,
                                        name,
                                        &block.stmts,
                                        block.tail.as_deref(),
                                        default_nums,
                                    )
                                }
                                ExprKind::If {
                                    then_blk,
                                    else_expr,
                                    ..
                                } => scan_idx_push_stmts(
                                    this,
                                    name,
                                    &then_blk.stmts,
                                    then_blk.tail.as_deref(),
                                    default_nums,
                                )
                                .or_else(|| {
                                    else_expr
                                        .as_deref()
                                        .and_then(|ee| scan_idx_push(this, name, ee, default_nums))
                                }),
                                ExprKind::IfLet(__il) => {
                                    let IfLetExpr {
                                        then_blk,
                                        else_expr,
                                        ..
                                    } = __il.as_ref();
                                    scan_idx_push_stmts(
                                        this,
                                        name,
                                        &then_blk.stmts,
                                        then_blk.tail.as_deref(),
                                        default_nums,
                                    )
                                    .or_else(|| {
                                        else_expr.as_deref().and_then(|ee| {
                                            scan_idx_push(this, name, ee, default_nums)
                                        })
                                    })
                                }
                                ExprKind::Match { arms, .. } => arms
                                    .iter()
                                    .find_map(|a| scan_idx_push(this, name, &a.body, default_nums)),
                                _ => None,
                            }
                        }
                        fn scan_idx_push_stmts(
                            this: &mut BodyChecker<'_>,
                            name: &str,
                            stmts: &[Stmt],
                            tail: Option<&Expr>,
                            default_nums: bool,
                        ) -> Option<TypeId> {
                            let mark = this.hint_env.len();
                            let mut found = None;
                            for st in stmts {
                                match &st.kind {
                                    StmtKind::Let(__ls) => {
                                        let LetStmt { pat, ty, init, .. } = __ls.as_ref();
                                        if let Some(ie) = init {
                                            if let Some(t) =
                                                scan_idx_push(this, name, ie, default_nums)
                                            {
                                                found = Some(t);
                                                break;
                                            }
                                            let bty = ty
                                                .as_ref()
                                                .filter(|te| !type_expr_has_infer(te))
                                                .and_then(|te| {
                                                    this.sema
                                                        .resolve_type(te, this.mod_id, this.self_ty)
                                                        .ok()
                                                })
                                                .or_else(|| {
                                                    this.quick_infer_expr_ty_ex(ie, default_nums)
                                                });
                                            if let Some(bt) = bty {
                                                this.push_pat_hint_bindings(pat, bt, name);
                                            }
                                        }
                                        if pat_binds_name(pat, name) {
                                            break;
                                        }
                                    }
                                    StmtKind::Expr { expr, .. } => {
                                        if let Some(t) =
                                            scan_idx_push(this, name, expr, default_nums)
                                        {
                                            found = Some(t);
                                            break;
                                        }
                                    }
                                    StmtKind::Item(_) => {}
                                }
                            }
                            if found.is_none()
                                && let Some(t) = tail
                            {
                                found = scan_idx_push(this, name, t, default_nums);
                            }
                            this.hint_env.truncate(mark);
                            found
                        }
                        let inner_elem =
                            scan_idx_push_stmts(self, name, rem_stmts, tail, default_nums)?;
                        self.sema
                            .instantiate_generic_type_mono(
                                vgid,
                                vec![MonoArg::Type(inner_elem)],
                                init.span,
                            )
                            .ok()
                    })
                    .or_else(|| {
                        self.infer_partial_tuple_push_elem(
                            name,
                            &["push"],
                            rem_stmts,
                            tail,
                            default_nums,
                        )
                    })
                    .filter(|&e| !self.sema.types.is_unsized(e))
                {
                    return ControlFlow::Break(
                        self.sema
                            .instantiate_generic_type_mono(
                                gid,
                                vec![MonoArg::Type(elem)],
                                init.span,
                            )
                            .ok(),
                    );
                }
            }
            "OnceCell" | "OnceLock" if type_arity == 1 => {
                fn scan_once_init(
                    this: &mut BodyChecker<'_>,
                    name: &str,
                    e: &Expr,
                    default_nums: bool,
                ) -> Option<TypeId> {
                    match &e.kind {
                        ExprKind::MethodCall(__mc) => {
                            let MethodCallExpr {
                                receiver,
                                method,
                                args,
                                ..
                            } = __mc.as_ref();
                            if matches!(method.as_str(), "get_or_init" | "get_mut_or_init")
                                && args.len() == 1
                                && is_var_path(receiver, name)
                                && let ExprKind::Closure { body, .. } = &args[0].kind
                                && let Some(t) = this.quick_infer_expr_ty_ex(body, default_nums)
                                && !this.sema.types.is_unsized(t)
                            {
                                return Some(t);
                            }
                            if method == "set"
                                && args.len() == 1
                                && is_var_path(receiver, name)
                                && let Some(t) = this.quick_infer_expr_ty_ex(&args[0], default_nums)
                                && !this.sema.types.is_unsized(t)
                            {
                                return Some(t);
                            }
                            scan_once_init(this, name, receiver, default_nums).or_else(|| {
                                args.iter()
                                    .find_map(|a| scan_once_init(this, name, a, default_nums))
                            })
                        }
                        ExprKind::Closure { body, .. }
                        | ExprKind::Unary { expr: body, .. }
                        | ExprKind::Try(body) => scan_once_init(this, name, body, default_nums),
                        ExprKind::Binary { lhs, rhs, .. } | ExprKind::Assign { lhs, rhs } => {
                            scan_once_init(this, name, lhs, default_nums)
                                .or_else(|| scan_once_init(this, name, rhs, default_nums))
                        }
                        ExprKind::Block { block, .. } | ExprKind::Loop { body: block, .. } => {
                            scan_once_init_stmts(
                                this,
                                name,
                                &block.stmts,
                                block.tail.as_deref(),
                                default_nums,
                            )
                        }
                        ExprKind::While(__wh) => {
                            let WhileExpr { body: block, .. } = __wh.as_ref();
                            scan_once_init_stmts(
                                this,
                                name,
                                &block.stmts,
                                block.tail.as_deref(),
                                default_nums,
                            )
                        }
                        ExprKind::WhileLet(__wl) => {
                            let WhileLetExpr { body: block, .. } = __wl.as_ref();
                            scan_once_init_stmts(
                                this,
                                name,
                                &block.stmts,
                                block.tail.as_deref(),
                                default_nums,
                            )
                        }
                        ExprKind::For(__fe) => {
                            let ForExpr { body: block, .. } = __fe.as_ref();
                            scan_once_init_stmts(
                                this,
                                name,
                                &block.stmts,
                                block.tail.as_deref(),
                                default_nums,
                            )
                        }
                        ExprKind::If {
                            cond,
                            then_blk,
                            else_expr,
                            ..
                        } => scan_once_init(this, name, cond, default_nums)
                            .or_else(|| {
                                scan_once_init_stmts(
                                    this,
                                    name,
                                    &then_blk.stmts,
                                    then_blk.tail.as_deref(),
                                    default_nums,
                                )
                            })
                            .or_else(|| {
                                else_expr
                                    .as_deref()
                                    .and_then(|ee| scan_once_init(this, name, ee, default_nums))
                            }),
                        ExprKind::IfLet(__il) => {
                            let IfLetExpr {
                                scrutinee,
                                then_blk,
                                else_expr,
                                ..
                            } = __il.as_ref();
                            scan_once_init(this, name, scrutinee, default_nums)
                                .or_else(|| {
                                    scan_once_init_stmts(
                                        this,
                                        name,
                                        &then_blk.stmts,
                                        then_blk.tail.as_deref(),
                                        default_nums,
                                    )
                                })
                                .or_else(|| {
                                    else_expr
                                        .as_deref()
                                        .and_then(|ee| scan_once_init(this, name, ee, default_nums))
                                })
                        }
                        ExprKind::Match { scrutinee, arms } => {
                            scan_once_init(this, name, scrutinee, default_nums).or_else(|| {
                                arms.iter()
                                    .find_map(|a| scan_once_init(this, name, &a.body, default_nums))
                            })
                        }
                        ExprKind::Call { callee, args } => {
                            scan_once_init(this, name, callee, default_nums).or_else(|| {
                                args.iter()
                                    .find_map(|a| scan_once_init(this, name, a, default_nums))
                            })
                        }
                        _ => None,
                    }
                }
                fn scan_once_init_stmts(
                    this: &mut BodyChecker<'_>,
                    name: &str,
                    stmts: &[Stmt],
                    tail: Option<&Expr>,
                    default_nums: bool,
                ) -> Option<TypeId> {
                    for st in stmts {
                        match &st.kind {
                            StmtKind::Let(__ls) => {
                                let LetStmt { pat, init, .. } = __ls.as_ref();
                                if let Some(ie) = init
                                    && let Some(t) = scan_once_init(this, name, ie, default_nums)
                                {
                                    return Some(t);
                                }
                                if pat_binds_name(pat, name) {
                                    return None;
                                }
                            }
                            StmtKind::Expr { expr, .. } => {
                                if let Some(t) = scan_once_init(this, name, expr, default_nums) {
                                    return Some(t);
                                }
                            }
                            StmtKind::Item(_) => {}
                        }
                    }
                    tail.and_then(|t| scan_once_init(this, name, t, default_nums))
                }
                if let Some(elem) = scan_once_init_stmts(self, name, rem_stmts, tail, default_nums)
                {
                    return ControlFlow::Break(
                        self.sema
                            .instantiate_generic_type_mono(
                                gid,
                                vec![MonoArg::Type(elem)],
                                init.span,
                            )
                            .ok(),
                    );
                }
            }
            "VecDeque" | "LinkedList" => {
                let Some(elem) = self
                    .scan_stmts_for_method_args(
                        name,
                        &["push_back", "push_front"],
                        1,
                        rem_stmts,
                        tail,
                        default_nums,
                    )
                    .map(|ts| ts[0])
                    .filter(|&e| !self.sema.types.is_unsized(e))
                    .or_else(|| {
                        self.scan_stmts_for_single_method_arg(
                            name,
                            "resize",
                            2,
                            1,
                            rem_stmts,
                            tail,
                            default_nums,
                        )
                    })
                    .or_else(|| {
                        self.infer_generic_enum_from_push_args(
                            name,
                            &["push_back", "push_front"],
                            rem_stmts,
                            default_nums,
                            init.span,
                        )
                    })
                    .or_else(|| {
                        let et = self.scan_stmts_for_extend_elem_ty(
                            name,
                            rem_stmts,
                            tail,
                            default_nums,
                        )?;
                        Some(self.disambiguate_extend_ref_elem(
                            name,
                            et,
                            rem_stmts,
                            tail,
                            block_expected,
                        ))
                    })
                    .or_else(|| self.scan_stmts_for_iter_find_elem_ty(name, rem_stmts, tail))
                    .or_else(|| self.scan_stmts_for_iter_param_item_ty(name, rem_stmts, tail))
                    .or_else(|| {
                        fn is_var_or_borrowed_slice(e: &Expr, var: &str) -> bool {
                            if is_var_path(e, var) {
                                return true;
                            }
                            match &e.kind {
                                ExprKind::Unary {
                                    op: UnaryOp::AddrOf | UnaryOp::AddrOfMut | UnaryOp::Deref,
                                    expr,
                                } => is_var_or_borrowed_slice(expr, var),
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
                                            "borrow"
                                                | "borrow_mut"
                                                | "lock"
                                                | "read"
                                                | "write"
                                                | "unwrap"
                                                | "expect"
                                                | "as_slice"
                                                | "as_mut_slice"
                                                | "as_ref"
                                                | "deref"
                                        ) =>
                                {
                                    is_var_or_borrowed_slice(receiver, var)
                                }
                                _ => false,
                            }
                        }
                        fn slice_elem_from_other(
                            this: &mut BodyChecker<'_>,
                            other: &Expr,
                            default_nums: bool,
                        ) -> Option<TypeId> {
                            if let Some(t) = this.quick_infer_expr_ty_ex(other, default_nums) {
                                let inner = this.sema.types.deref_inner(t).unwrap_or(t);
                                match this.sema.types.get(inner) {
                                    TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => {
                                        return Some(*e);
                                    }
                                    _ => {
                                        if let Some(e) = this.sema.vec_elem_ty(inner) {
                                            return Some(e);
                                        }
                                    }
                                }
                            }
                            let unwrapped = match &other.kind {
                                ExprKind::Unary {
                                    op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                    expr,
                                } => expr.as_ref(),
                                _ => other,
                            };
                            if let ExprKind::Array(es) = &unwrapped.kind
                                && let Some(first) = es.first()
                            {
                                return this.quick_infer_expr_ty_ex(first, default_nums);
                            }
                            None
                        }
                        for st in rem_stmts {
                            if let StmtKind::Expr { expr, .. } = &st.kind
                                && let Some((lhs, rhs)) = match &expr.kind {
                                    ExprKind::AssertEq(ae) => Some((&ae.lhs, &ae.rhs)),
                                    ExprKind::Binary {
                                        op: BinOpKind::Eq | BinOpKind::Ne,
                                        lhs,
                                        rhs,
                                    } => Some((lhs, rhs)),
                                    _ => None,
                                }
                            {
                                if is_var_or_borrowed_slice(lhs, name)
                                    && let Some(et) = slice_elem_from_other(self, rhs, default_nums)
                                    && !self.sema.types.is_unsized(et)
                                {
                                    return Some(et);
                                }
                                if is_var_or_borrowed_slice(rhs, name)
                                    && let Some(et) = slice_elem_from_other(self, lhs, default_nums)
                                    && !self.sema.types.is_unsized(et)
                                {
                                    return Some(et);
                                }
                            }
                        }
                        None
                    })
                    .or_else(|| {
                        // `let mut f = |ty: ValType, vec: &mut TryVec<_>| { vec.push(ty)?; ... }; ... f(p, &mut var)`
                        let mut local_closures: Vec<(&str, &[ClosureParam], &Expr)> = Vec::new();
                        for st in rem_stmts {
                            if let StmtKind::Let(__ls) = &st.kind
                                && let LetStmt {
                                    pat:
                                        Pat {
                                            kind:
                                                PatKind::Ident {
                                                    name: cname,
                                                    subpat: None,
                                                    ..
                                                },
                                            ..
                                        },
                                    init:
                                        Some(Expr {
                                            kind: ExprKind::Closure { params, body, .. },
                                            ..
                                        }),
                                    ..
                                } = __ls.as_ref()
                            {
                                local_closures.push((
                                    cname.as_str(),
                                    params.as_slice(),
                                    body.as_ref(),
                                ));
                            }
                        }
                        if local_closures.is_empty() {
                            return None;
                        }
                        fn find_closure_call_slot(
                            e: &Expr,
                            cname: &str,
                            var: &str,
                        ) -> Option<usize> {
                            match &e.kind {
                                ExprKind::Call { callee, args } => {
                                    if is_var_path(callee, cname) {
                                        for (idx, a) in args.iter().enumerate() {
                                            let inner = match &a.kind {
                                                ExprKind::Unary {
                                                    op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                                    expr,
                                                } => expr.as_ref(),
                                                _ => a,
                                            };
                                            if is_var_path(inner, var) {
                                                return Some(idx);
                                            }
                                        }
                                    }
                                    find_closure_call_slot(callee, cname, var).or_else(|| {
                                        args.iter()
                                            .find_map(|a| find_closure_call_slot(a, cname, var))
                                    })
                                }
                                ExprKind::MethodCall(__mc) => {
                                    let MethodCallExpr { receiver, args, .. } = __mc.as_ref();
                                    find_closure_call_slot(receiver, cname, var).or_else(|| {
                                        args.iter()
                                            .find_map(|a| find_closure_call_slot(a, cname, var))
                                    })
                                }
                                ExprKind::Closure { body, .. }
                                | ExprKind::Try(body)
                                | ExprKind::Unary { expr: body, .. }
                                | ExprKind::Field { base: body, .. } => {
                                    find_closure_call_slot(body, cname, var)
                                }
                                ExprKind::Block { block, .. } => block
                                    .stmts
                                    .iter()
                                    .find_map(|s| match &s.kind {
                                        StmtKind::Expr { expr: ie, .. } => {
                                            find_closure_call_slot(ie, cname, var)
                                        }
                                        StmtKind::Let(__ls)
                                            if let LetStmt { init: Some(ie), .. } =
                                                __ls.as_ref() =>
                                        {
                                            find_closure_call_slot(ie, cname, var)
                                        }
                                        _ => None,
                                    })
                                    .or_else(|| {
                                        block
                                            .tail
                                            .as_deref()
                                            .and_then(|t| find_closure_call_slot(t, cname, var))
                                    }),
                                _ => None,
                            }
                        }
                        for (cname, cparams, cbody) in local_closures {
                            let slot_opt = rem_stmts
                                .iter()
                                .find_map(|s| match &s.kind {
                                    StmtKind::Expr { expr: ie, .. } => {
                                        find_closure_call_slot(ie, cname, name)
                                    }
                                    StmtKind::Let(__ls)
                                        if let LetStmt { init: Some(ie), .. } = __ls.as_ref() =>
                                    {
                                        find_closure_call_slot(ie, cname, name)
                                    }
                                    _ => None,
                                })
                                .or_else(|| {
                                    tail.and_then(|t| find_closure_call_slot(t, cname, name))
                                });
                            let Some(slot) = slot_opt else {
                                continue;
                            };
                            let Some(cp) = cparams.get(slot) else {
                                continue;
                            };
                            let PatKind::Ident {
                                name: param_var,
                                subpat: None,
                                ..
                            } = &cp.pat.kind
                            else {
                                continue;
                            };
                            let mark = self.hint_env.len();
                            for other_cp in cparams {
                                if let Some(te) = &other_cp.ty
                                    && !super::super::type_expr_has_infer(te)
                                    && let Ok(rt) =
                                        self.sema.resolve_type(te, self.mod_id, self.self_ty)
                                {
                                    self.push_pat_hint_bindings(&other_cp.pat, rt, param_var);
                                }
                            }
                            let found = self
                                .scan_stmts_for_method_args(
                                    param_var,
                                    &["push"],
                                    1,
                                    &[],
                                    Some(cbody),
                                    default_nums,
                                )
                                .map(|ts| ts[0])
                                .filter(|&e| !self.sema.types.is_unsized(e));
                            self.hint_env.truncate(mark);
                            if found.is_some() {
                                return found;
                            }
                        }
                        None
                    })
                    .or_else(|| {
                        self.infer_partial_tuple_push_elem(
                            name,
                            &["push_back", "push_front"],
                            rem_stmts,
                            tail,
                            default_nums,
                        )
                    })
                    .filter(|&e| !self.sema.types.is_unsized(e))
                else {
                    return ControlFlow::Break(None);
                };
                return ControlFlow::Break(
                    self.sema
                        .instantiate_generic_type_mono(gid, vec![MonoArg::Type(elem)], init.span)
                        .ok(),
                );
            }
            "HashSet" | "IndexSet" | "UnordSet" | "MixedBitSet" | "DenseBitSet"
            | "ChunkedBitSet" => {
                let Some(elem) = self
                    .scan_stmts_for_method_args(
                        name,
                        &[
                            "insert",
                            "insert_full",
                            "insert_sorted",
                            "insert_unique_unchecked",
                            "replace",
                            "replace_full",
                        ],
                        1,
                        rem_stmts,
                        tail,
                        default_nums,
                    )
                    .map(|ts| ts[0])
                    .or_else(|| {
                        let ms = ["shift_insert", "insert_before"];
                        if !stmts_have_var_and_method(rem_stmts, tail, name, &ms) {
                            return None;
                        }
                        self.scan_stmts_for_method_args_inner(
                            name,
                            &ms,
                            2,
                            Some(1),
                            rem_stmts,
                            tail,
                            default_nums,
                        )
                        .map(|ts| ts[0])
                    })
                    .or_else(|| {
                        self.scan_stmts_for_extend_elem_ty(name, rem_stmts, tail, default_nums)
                            .map(|et| {
                                let inner = match self.sema.types.get(et) {
                                    TypeKind::Ref {
                                        mutable: false,
                                        inner,
                                    } if !self.sema.types.is_unsized(*inner) => Some(*inner),
                                    _ => None,
                                };
                                if let Some(i) = inner
                                    && !self.sema.type_is_non_copy_for_capture(i)
                                {
                                    i
                                } else {
                                    et
                                }
                            })
                    })
                else {
                    return ControlFlow::Break(None);
                };
                if raw_gid != gid
                    && raw_arity == 1
                    && let Ok(t) = self.sema.instantiate_generic_type_mono(
                        raw_gid,
                        vec![MonoArg::Type(elem)],
                        init.span,
                    )
                {
                    return ControlFlow::Break(Some(t));
                }
                let mut margs = vec![MonoArg::Type(elem)];
                let g_params = self.sema.generic_types[gid.0 as usize].generics.clone();
                let g_mod = self.sema.generic_types[gid.0 as usize].mod_id;
                for (idx, gp) in g_params.iter().enumerate().skip(1) {
                    let Some(def_ty) = match gp {
                        GenericParam::Type(__tp)
                            if let TypeGenericParam {
                                default: Some(d), ..
                            } = __tp.as_ref() =>
                        {
                            self.sema.resolve_type(d, g_mod, None).ok()
                        }
                        _ => None,
                    }
                    .or_else(|| {
                        if idx == 1 {
                            self.sema.resolve_type_path(
                                &[
                                    String::new(),
                                    String::from("core"),
                                    String::from("hash"),
                                    String::from("RandomState"),
                                ],
                                self.mod_id,
                                None,
                            )
                        } else {
                            None
                        }
                    }) else {
                        return ControlFlow::Break(None);
                    };
                    margs.push(MonoArg::Type(def_ty));
                }
                return ControlFlow::Break(
                    self.sema
                        .instantiate_generic_type_mono(gid, margs, init.span)
                        .ok(),
                );
            }
            "BTreeSet" => {
                let Some(elem) = self
                    .scan_stmts_for_method_args(name, &["insert"], 1, rem_stmts, tail, default_nums)
                    .map(|ts| ts[0])
                    .or_else(|| {
                        self.scan_stmts_for_extend_elem_ty(name, rem_stmts, tail, default_nums)
                            .map(|et| {
                                let inner = match self.sema.types.get(et) {
                                    TypeKind::Ref {
                                        mutable: false,
                                        inner,
                                    } if !self.sema.types.is_unsized(*inner) => Some(*inner),
                                    _ => None,
                                };
                                if let Some(i) = inner
                                    && !self.sema.type_is_non_copy_for_capture(i)
                                {
                                    i
                                } else {
                                    et
                                }
                            })
                    })
                    .or_else(|| {
                        self.scan_stmts_for_method_args(
                            name,
                            &["contains", "remove", "take"],
                            1,
                            rem_stmts,
                            tail,
                            default_nums,
                        )
                        .and_then(|ts| {
                            let inner = self.sema.types.deref_inner(ts[0])?;
                            (!self.sema.types.is_unsized(inner)).then_some(inner)
                        })
                    })
                    .or_else(|| {
                        // `set.append(&mut arr.into())` / `set.append(&mut other_set)`
                        fn scan_append_e(
                            this: &mut BodyChecker<'_>,
                            var: &str,
                            e: &Expr,
                            default_nums: bool,
                        ) -> Option<TypeId> {
                            match &e.kind {
                                ExprKind::MethodCall(__mc)
                                    if let MethodCallExpr {
                                        receiver,
                                        method,
                                        args,
                                        ..
                                    } = __mc.as_ref()
                                        && method == "append"
                                        && args.len() == 1
                                        && is_var_path(receiver, var) =>
                                {
                                    let mut arg = &args[0];
                                    if let ExprKind::Unary {
                                        op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                        expr: inner,
                                    } = &arg.kind
                                    {
                                        arg = inner;
                                    }
                                    if let ExprKind::MethodCall(__mc) = &arg.kind
                                        && let MethodCallExpr {
                                            receiver: src,
                                            method: m,
                                            args: margs,
                                            ..
                                        } = __mc.as_ref()
                                        && m == "into"
                                        && margs.is_empty()
                                    {
                                        let st = this.quick_infer_expr_ty_ex(src, default_nums)?;
                                        let inner = this.sema.types.deref_inner(st).unwrap_or(st);
                                        return match this.sema.types.get(inner) {
                                            TypeKind::Array { elem, .. }
                                            | TypeKind::Slice(elem) => Some(*elem),
                                            _ => this.sema.vec_elem_ty(inner),
                                        };
                                    }
                                    let st = this.quick_infer_expr_ty_ex(arg, default_nums)?;
                                    let inner = this.sema.types.deref_inner(st).unwrap_or(st);
                                    this.sema.mono_type_origin.get(&inner).and_then(|(_, ma)| {
                                        match ma.first() {
                                            Some(MonoArg::Type(t)) => Some(*t),
                                            _ => None,
                                        }
                                    })
                                }
                                ExprKind::Block { block, .. }
                                | ExprKind::Loop { body: block, .. } => scan_append_s(
                                    this,
                                    var,
                                    &block.stmts,
                                    block.tail.as_deref(),
                                    default_nums,
                                ),
                                ExprKind::While(__wh) => {
                                    let WhileExpr { body: block, .. } = __wh.as_ref();
                                    scan_append_s(
                                        this,
                                        var,
                                        &block.stmts,
                                        block.tail.as_deref(),
                                        default_nums,
                                    )
                                }
                                ExprKind::WhileLet(__wl) => {
                                    let WhileLetExpr { body: block, .. } = __wl.as_ref();
                                    scan_append_s(
                                        this,
                                        var,
                                        &block.stmts,
                                        block.tail.as_deref(),
                                        default_nums,
                                    )
                                }
                                ExprKind::For(__fe) => {
                                    let ForExpr { body: block, .. } = __fe.as_ref();
                                    scan_append_s(
                                        this,
                                        var,
                                        &block.stmts,
                                        block.tail.as_deref(),
                                        default_nums,
                                    )
                                }
                                ExprKind::If {
                                    then_blk,
                                    else_expr,
                                    ..
                                } => scan_append_s(
                                    this,
                                    var,
                                    &then_blk.stmts,
                                    then_blk.tail.as_deref(),
                                    default_nums,
                                )
                                .or_else(|| {
                                    else_expr
                                        .as_deref()
                                        .and_then(|ee| scan_append_e(this, var, ee, default_nums))
                                }),
                                ExprKind::IfLet(__il) => {
                                    let IfLetExpr {
                                        then_blk,
                                        else_expr,
                                        ..
                                    } = __il.as_ref();
                                    scan_append_s(
                                        this,
                                        var,
                                        &then_blk.stmts,
                                        then_blk.tail.as_deref(),
                                        default_nums,
                                    )
                                    .or_else(|| {
                                        else_expr.as_deref().and_then(|ee| {
                                            scan_append_e(this, var, ee, default_nums)
                                        })
                                    })
                                }
                                ExprKind::Match { arms, .. } => arms
                                    .iter()
                                    .find_map(|a| scan_append_e(this, var, &a.body, default_nums)),
                                _ => None,
                            }
                        }
                        fn scan_append_s(
                            this: &mut BodyChecker<'_>,
                            var: &str,
                            stmts: &[Stmt],
                            tail: Option<&Expr>,
                            default_nums: bool,
                        ) -> Option<TypeId> {
                            for st in stmts {
                                match &st.kind {
                                    StmtKind::Expr { expr, .. } => {
                                        if let Some(t) =
                                            scan_append_e(this, var, expr, default_nums)
                                        {
                                            return Some(t);
                                        }
                                    }
                                    StmtKind::Let(__ls) => {
                                        let LetStmt { pat, init, .. } = __ls.as_ref();
                                        if let Some(ie) = init
                                            && let Some(t) =
                                                scan_append_e(this, var, ie, default_nums)
                                        {
                                            return Some(t);
                                        }
                                        if super::super::ast_util::pat_binds_name(pat, var) {
                                            return None;
                                        }
                                    }
                                    StmtKind::Item(_) => {}
                                }
                            }
                            tail.and_then(|t| scan_append_e(this, var, t, default_nums))
                        }
                        scan_append_s(self, name, rem_stmts, tail, default_nums)
                    })
                else {
                    return ControlFlow::Break(None);
                };
                return ControlFlow::Break(
                    self.sema
                        .instantiate_generic_type_mono(gid, vec![MonoArg::Type(elem)], init.span)
                        .ok(),
                );
            }
            "RawTable" => {
                let Some(val_ty) = self
                    .scan_stmts_for_single_method_arg(
                        name,
                        "insert",
                        3,
                        1,
                        rem_stmts,
                        tail,
                        default_nums,
                    )
                    .or_else(|| {
                        self.scan_stmts_for_single_method_arg(
                            name,
                            "insert",
                            3,
                            2,
                            rem_stmts,
                            tail,
                            default_nums,
                        )
                        .and_then(|ht| {
                            let p0 = self
                                .sema
                                .closures
                                .get(&ht)
                                .and_then(|ci| ci.params.first().copied())
                                .or_else(|| match self.sema.types.get(ht) {
                                    TypeKind::FnPtr(fp) => fp.params.first().copied(),
                                    _ => None,
                                })?;
                            Some(self.sema.types.deref_inner(p0).unwrap_or(p0))
                        })
                    })
                else {
                    return ControlFlow::Break(None);
                };
                let mut margs = vec![MonoArg::Type(val_ty)];
                let g_params = self.sema.generic_types[gid.0 as usize].generics.clone();
                let g_mod = self.sema.generic_types[gid.0 as usize].mod_id;
                for gp in g_params.iter().skip(1) {
                    if let GenericParam::Type(__tp) = gp
                        && let TypeGenericParam {
                            default: Some(d), ..
                        } = __tp.as_ref()
                        && let Ok(dt) = self.sema.resolve_type(d, g_mod, None)
                    {
                        margs.push(MonoArg::Type(dt));
                    }
                }
                if margs.len() == g_params.len() {
                    return ControlFlow::Break(
                        self.sema
                            .instantiate_generic_type_mono(gid, margs, init.span)
                            .ok(),
                    );
                }
            }
            "Punctuated" => {
                let t_ty = self
                    .scan_stmts_for_single_method_arg(
                        name,
                        "push_value",
                        1,
                        0,
                        rem_stmts,
                        tail,
                        default_nums,
                    )
                    .or_else(|| {
                        self.scan_stmts_for_single_method_arg(
                            name,
                            "push",
                            1,
                            0,
                            rem_stmts,
                            tail,
                            default_nums,
                        )
                    });
                let p_ty = self.scan_stmts_for_single_method_arg(
                    name,
                    "push_punct",
                    1,
                    0,
                    rem_stmts,
                    tail,
                    default_nums,
                );
                if let (Some(tt), Some(pt)) = (t_ty, p_ty) {
                    return ControlFlow::Break(
                        self.sema
                            .instantiate_generic_type_mono(
                                gid,
                                vec![MonoArg::Type(tt), MonoArg::Type(pt)],
                                init.span,
                            )
                            .ok(),
                    );
                }
            }
            _ => {
                // Generic 1-param empty collection fallback (e.g. `FlatSet::new()`,
                // `FlatSet::with_capacity(n)`). Exclude value wrappers like `ManuallyDrop::new(x)`.
                let is_empty_ctor = (ctor == "new" && call_args.is_empty())
                    || (matches!(ctor, "with_capacity" | "new_empty") && call_args.len() == 1);
                if is_empty_ctor
                    && type_name != "SmallVec"
                    && self.sema.generic_types[gid.0 as usize].generics.len() == 1
                    && matches!(
                        self.sema.generic_types[gid.0 as usize].generics[0],
                        GenericParam::Type(_)
                    )
                {
                    let mut elem = None;
                    for mname in ["insert", "push"] {
                        if let Some(ts) = self.scan_stmts_for_method_args(
                            name,
                            &[mname],
                            1,
                            rem_stmts,
                            tail,
                            default_nums,
                        ) {
                            let raw_arg = ts[0];
                            let unified = self
                                .sema
                                .find_generic_impl_for_type_template(gid, mname)
                                .and_then(|(_, imp, fdecl, _)| {
                                    let FnParam::Typed { ty: pte, .. } = fdecl.params.get(1)?
                                    else {
                                        return None;
                                    };
                                    let mut inf_t = BTreeMap::new();
                                    let mut inf_c = BTreeMap::new();
                                    let mut all_g = imp.block.generics.clone();
                                    all_g.extend(fdecl.generics.iter().cloned());
                                    self.sema.unify_type_expr(
                                        pte, raw_arg, &all_g, &mut inf_t, &mut inf_c, imp.mod_id,
                                        None,
                                    );
                                    let TypeExprKind::Path { args: targs, .. } =
                                        &imp.block.target.kind
                                    else {
                                        return None;
                                    };
                                    let GenericArg::Type(t0) = targs.first()? else {
                                        return None;
                                    };
                                    self.try_resolve_under(
                                        t0, imp.mod_id, None, None, &inf_t, &inf_c,
                                    )
                                });
                            elem = Some(unified.unwrap_or(raw_arg));
                            break;
                        }
                    }
                    let elem = elem
                        .or_else(|| {
                            self.scan_stmts_for_extend_elem_ty(name, rem_stmts, tail, default_nums)
                        })
                        .or_else(|| {
                            self.scan_stmts_for_entry_or_index_elem(
                                name,
                                rem_stmts,
                                tail,
                                default_nums,
                            )
                        })
                        .or_else(|| {
                            self.scan_stmts_for_into_iter_inspect_elem(name, gid, rem_stmts)
                        })
                        .or_else(|| {
                            // Scan inherent methods on `name` OR a `&mut name` alias (e.g.
                            // `let pm = match ... { _ => &mut int_parallel_moves }; pm.add(..., Some(*vreg))`).
                            fn expr_borrows_var(e: &Expr, vname: &str) -> bool {
                                match &e.kind {
                                    ExprKind::Unary {
                                        op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                        expr: inner,
                                    } => is_var_path(inner, vname),
                                    ExprKind::Match { arms, .. } => {
                                        arms.iter().any(|a| expr_borrows_var(&a.body, vname))
                                    }
                                    ExprKind::If {
                                        then_blk,
                                        else_expr,
                                        ..
                                    } => {
                                        then_blk
                                            .tail
                                            .as_deref()
                                            .is_some_and(|t| expr_borrows_var(t, vname))
                                            || else_expr
                                                .as_deref()
                                                .is_some_and(|el| expr_borrows_var(el, vname))
                                    }
                                    ExprKind::IfLet(__il) => {
                                        let IfLetExpr {
                                            then_blk,
                                            else_expr,
                                            ..
                                        } = __il.as_ref();
                                        then_blk
                                            .tail
                                            .as_deref()
                                            .is_some_and(|t| expr_borrows_var(t, vname))
                                            || else_expr
                                                .as_deref()
                                                .is_some_and(|el| expr_borrows_var(el, vname))
                                    }
                                    ExprKind::Block { block, .. } => block
                                        .tail
                                        .as_deref()
                                        .is_some_and(|t| expr_borrows_var(t, vname)),
                                    _ => false,
                                }
                            }
                            fn scan_alias_method_stmts(
                                this: &mut BodyChecker<'_>,
                                gid: GenericTypeId,
                                names: &mut Vec<String>,
                                stmts: &[Stmt],
                                tail: Option<&Expr>,
                                default_nums: bool,
                            ) -> Option<TypeId> {
                                let mark = this.hint_env.len();
                                let nlen = names.len();
                                let mut found = None;
                                for st in stmts {
                                    match &st.kind {
                                        StmtKind::Let(__ls) => {
                                            let LetStmt { pat, init, .. } = __ls.as_ref();
                                            if let Some(ie) = init {
                                                if let PatKind::Ident {
                                                    name: aname,
                                                    subpat: None,
                                                    ..
                                                } = &pat.kind
                                                    && names.iter().any(|n| expr_borrows_var(ie, n))
                                                    && !names.iter().any(|n| n == aname)
                                                {
                                                    names.push(aname.clone());
                                                }
                                                if let Some(t) = scan_alias_method_expr(
                                                    this,
                                                    gid,
                                                    names,
                                                    ie,
                                                    default_nums,
                                                ) {
                                                    found = Some(t);
                                                    break;
                                                }
                                                if let Some(lt) =
                                                    this.quick_infer_expr_ty_ex(ie, default_nums)
                                                {
                                                    this.push_pat_hint_bindings(pat, lt, "");
                                                }
                                            }
                                        }
                                        StmtKind::Expr { expr, .. } => {
                                            if let Some(t) = scan_alias_method_expr(
                                                this,
                                                gid,
                                                names,
                                                expr,
                                                default_nums,
                                            ) {
                                                found = Some(t);
                                                break;
                                            }
                                        }
                                        StmtKind::Item(_) => {}
                                    }
                                }
                                if found.is_none()
                                    && let Some(t) = tail
                                {
                                    found =
                                        scan_alias_method_expr(this, gid, names, t, default_nums);
                                }
                                names.truncate(nlen);
                                this.hint_env.truncate(mark);
                                found
                            }
                            fn scan_alias_method_expr(
                                this: &mut BodyChecker<'_>,
                                gid: GenericTypeId,
                                names: &mut Vec<String>,
                                e: &Expr,
                                default_nums: bool,
                            ) -> Option<TypeId> {
                                match &e.kind {
                                    ExprKind::MethodCall(__mc) => {
                                        let MethodCallExpr {
                                            receiver,
                                            method,
                                            args,
                                            ..
                                        } = __mc.as_ref();
                                        if !args.is_empty()
                                            && names.iter().any(|n| is_var_path(receiver, n))
                                            && let Some((_, imp, fdecl, _)) = this
                                                .sema
                                                .find_generic_impl_for_type_template(gid, method)
                                            && fdecl.params.len() == args.len() + 1
                                        {
                                            let mut inf_t = BTreeMap::new();
                                            let mut inf_c = BTreeMap::new();
                                            let mut all_g = imp.block.generics.clone();
                                            all_g.extend(fdecl.generics.iter().cloned());
                                            for (p, a) in
                                                fdecl.params.iter().skip(1).zip(args.iter())
                                            {
                                                if let FnParam::Typed { ty: pte, .. } = p
                                                    && let Some(at) =
                                                        this.quick_infer_expr_ty_ex(a, default_nums)
                                                {
                                                    this.sema.unify_type_expr(
                                                        pte, at, &all_g, &mut inf_t, &mut inf_c,
                                                        imp.mod_id, None,
                                                    );
                                                }
                                            }
                                            if let TypeExprKind::Path { args: targs, .. } =
                                                &imp.block.target.kind
                                                && let Some(GenericArg::Type(t0)) = targs.first()
                                                && let Some(rt) = this.try_resolve_under(
                                                    t0, imp.mod_id, None, None, &inf_t, &inf_c,
                                                )
                                            {
                                                return Some(rt);
                                            }
                                        }
                                        None
                                    }
                                    ExprKind::For(__fe) => {
                                        let ForExpr {
                                            pat, iter, body, ..
                                        } = __fe.as_ref();
                                        let mark = this.hint_env.len();
                                        if let Some(et) =
                                            this.infer_for_iter_elem_ty(iter, default_nums)
                                        {
                                            this.push_pat_hint_bindings(pat, et, "");
                                        }
                                        let r = scan_alias_method_stmts(
                                            this,
                                            gid,
                                            names,
                                            &body.stmts,
                                            body.tail.as_deref(),
                                            default_nums,
                                        );
                                        this.hint_env.truncate(mark);
                                        r
                                    }
                                    ExprKind::Block { block, .. }
                                    | ExprKind::Loop { body: block, .. } => {
                                        scan_alias_method_stmts(
                                            this,
                                            gid,
                                            names,
                                            &block.stmts,
                                            block.tail.as_deref(),
                                            default_nums,
                                        )
                                    }
                                    ExprKind::While(__wh) => {
                                        let WhileExpr { body: block, .. } = __wh.as_ref();
                                        scan_alias_method_stmts(
                                            this,
                                            gid,
                                            names,
                                            &block.stmts,
                                            block.tail.as_deref(),
                                            default_nums,
                                        )
                                    }
                                    ExprKind::WhileLet(__wl) => {
                                        let WhileLetExpr { body: block, .. } = __wl.as_ref();
                                        scan_alias_method_stmts(
                                            this,
                                            gid,
                                            names,
                                            &block.stmts,
                                            block.tail.as_deref(),
                                            default_nums,
                                        )
                                    }
                                    ExprKind::If {
                                        then_blk,
                                        else_expr,
                                        ..
                                    } => scan_alias_method_stmts(
                                        this,
                                        gid,
                                        names,
                                        &then_blk.stmts,
                                        then_blk.tail.as_deref(),
                                        default_nums,
                                    )
                                    .or_else(|| {
                                        else_expr.as_deref().and_then(|el| {
                                            scan_alias_method_expr(
                                                this,
                                                gid,
                                                names,
                                                el,
                                                default_nums,
                                            )
                                        })
                                    }),
                                    ExprKind::IfLet(__il) => {
                                        let IfLetExpr {
                                            then_blk,
                                            else_expr,
                                            ..
                                        } = __il.as_ref();
                                        scan_alias_method_stmts(
                                            this,
                                            gid,
                                            names,
                                            &then_blk.stmts,
                                            then_blk.tail.as_deref(),
                                            default_nums,
                                        )
                                        .or_else(|| {
                                            else_expr.as_deref().and_then(|el| {
                                                scan_alias_method_expr(
                                                    this,
                                                    gid,
                                                    names,
                                                    el,
                                                    default_nums,
                                                )
                                            })
                                        })
                                    }
                                    _ => None,
                                }
                            }
                            let mut names = vec![String::from(name)];
                            scan_alias_method_stmts(
                                self,
                                gid,
                                &mut names,
                                rem_stmts,
                                tail,
                                default_nums,
                            )
                        });
                    if let Some(et) = elem
                        && !self.sema.types.is_unsized(et)
                    {
                        return ControlFlow::Break(
                            self.sema
                                .instantiate_generic_type_mono(
                                    gid,
                                    vec![MonoArg::Type(et)],
                                    init.span,
                                )
                                .ok(),
                        );
                    }
                }
            }
        }
        ControlFlow::Continue(())
    }

    fn infer_partial_tuple_push_elem(
        &mut self,
        name: &str,
        push_methods: &[&str],
        rem_stmts: &[Stmt],
        tail: Option<&Expr>,
        default_nums: bool,
    ) -> Option<TypeId> {
        if default_nums {
            return None;
        }
        fn collect_push_tuple_args(
            this: &mut BodyChecker<'_>,
            var: &str,
            push_methods: &[&str],
            e: &Expr,
            slots: &mut Option<Vec<Option<TypeId>>>,
        ) {
            match &e.kind {
                ExprKind::MethodCall(__mc) => {
                    let MethodCallExpr {
                        receiver,
                        method,
                        args,
                        ..
                    } = __mc.as_ref();
                    if push_methods.contains(&method.as_str())
                        && args.len() == 1
                        && is_var_path(receiver, var)
                        && let ExprKind::Tuple(es) = &args[0].kind
                        && !es.is_empty()
                    {
                        let slot_vec = slots.get_or_insert_with(|| vec![None; es.len()]);
                        if slot_vec.len() == es.len() {
                            for (i, el) in es.iter().enumerate() {
                                if slot_vec[i].is_none()
                                    && let Some(t) = this.quick_infer_expr_ty_ex(el, false)
                                    && !this.sema.types.is_unsized(t)
                                {
                                    slot_vec[i] = Some(t);
                                }
                            }
                        }
                    }
                    collect_push_tuple_args(this, var, push_methods, receiver, slots);
                    for a in args {
                        collect_push_tuple_args(this, var, push_methods, a, slots);
                    }
                }
                ExprKind::Block { block: b, .. } | ExprKind::Loop { body: b, .. } => {
                    collect_push_tuple_stmts(
                        this,
                        var,
                        push_methods,
                        &b.stmts,
                        b.tail.as_deref(),
                        slots,
                    );
                }
                ExprKind::While(__wh) => {
                    let WhileExpr { body: b, .. } = __wh.as_ref();
                    collect_push_tuple_stmts(
                        this,
                        var,
                        push_methods,
                        &b.stmts,
                        b.tail.as_deref(),
                        slots,
                    );
                }
                ExprKind::WhileLet(__wl) => {
                    let WhileLetExpr {
                        pat,
                        scrutinee,
                        body: b,
                        ..
                    } = __wl.as_ref();
                    let mark = this.hint_env.len();
                    if let Some(sty) = this.quick_infer_expr_ty(scrutinee) {
                        this.push_pat_hint_bindings(pat, sty, var);
                    }
                    collect_push_tuple_stmts(
                        this,
                        var,
                        push_methods,
                        &b.stmts,
                        b.tail.as_deref(),
                        slots,
                    );
                    this.hint_env.truncate(mark);
                }
                ExprKind::For(__fe) => {
                    let ForExpr {
                        pat, iter, body: b, ..
                    } = __fe.as_ref();
                    let mark = this.hint_env.len();
                    if let Some(et) = this.infer_for_iter_elem_ty(iter, true) {
                        this.push_pat_hint_bindings(pat, et, var);
                    }
                    collect_push_tuple_stmts(
                        this,
                        var,
                        push_methods,
                        &b.stmts,
                        b.tail.as_deref(),
                        slots,
                    );
                    this.hint_env.truncate(mark);
                }
                ExprKind::If {
                    then_blk,
                    else_expr,
                    ..
                } => {
                    collect_push_tuple_stmts(
                        this,
                        var,
                        push_methods,
                        &then_blk.stmts,
                        then_blk.tail.as_deref(),
                        slots,
                    );
                    if let Some(el) = else_expr {
                        collect_push_tuple_args(this, var, push_methods, el, slots);
                    }
                }
                ExprKind::IfLet(__il) => {
                    let IfLetExpr {
                        pat,
                        scrutinee,
                        then_blk,
                        else_expr,
                    } = __il.as_ref();
                    let mark = this.hint_env.len();
                    if let Some(sty) = this.quick_infer_expr_ty(scrutinee) {
                        this.push_pat_hint_bindings(pat, sty, var);
                    }
                    collect_push_tuple_stmts(
                        this,
                        var,
                        push_methods,
                        &then_blk.stmts,
                        then_blk.tail.as_deref(),
                        slots,
                    );
                    this.hint_env.truncate(mark);
                    if let Some(el) = else_expr {
                        collect_push_tuple_args(this, var, push_methods, el, slots);
                    }
                }
                ExprKind::Match { scrutinee, arms } => {
                    let sty = this.quick_infer_expr_ty(scrutinee);
                    for a in arms {
                        let mark = this.hint_env.len();
                        if let Some(st) = sty {
                            this.push_pat_hint_bindings(&a.pat, st, var);
                        }
                        collect_push_tuple_args(this, var, push_methods, &a.body, slots);
                        this.hint_env.truncate(mark);
                    }
                }
                _ => {}
            }
        }
        fn collect_push_tuple_stmts(
            this: &mut BodyChecker<'_>,
            var: &str,
            push_methods: &[&str],
            stmts: &[Stmt],
            tail: Option<&Expr>,
            slots: &mut Option<Vec<Option<TypeId>>>,
        ) {
            let mark = this.hint_env.len();
            for st in stmts {
                match &st.kind {
                    StmtKind::Expr { expr, .. } => {
                        collect_push_tuple_args(this, var, push_methods, expr, slots);
                    }
                    StmtKind::Let(__ls) => {
                        let LetStmt { pat, ty, init, .. } = __ls.as_ref();
                        if let Some(ie) = init {
                            collect_push_tuple_args(this, var, push_methods, ie, slots);
                        }
                        if pat_binds_name(pat, var) {
                            this.hint_env.truncate(mark);
                            return;
                        }
                        let bty = ty
                            .as_ref()
                            .filter(|t| !type_expr_has_infer(t))
                            .and_then(|t| this.sema.resolve_type(t, this.mod_id, this.self_ty).ok())
                            .or_else(|| init.as_ref().and_then(|ie| this.quick_infer_expr_ty(ie)));
                        if let Some(bt) = bty {
                            this.push_pat_hint_bindings(pat, bt, var);
                        } else {
                            this.push_pat_shadow_none(pat, var);
                        }
                    }
                    _ => {}
                }
            }
            if let Some(t) = tail {
                collect_push_tuple_args(this, var, push_methods, t, slots);
            }
            this.hint_env.truncate(mark);
        }
        fn find_for_tuple_loops<'a>(
            var: &str,
            e: &'a Expr,
            arity: usize,
            out: &mut Vec<(bool, &'a [Pat], &'a Block)>,
        ) {
            match &e.kind {
                ExprKind::For(__fe) => {
                    let ForExpr {
                        pat, iter, body, ..
                    } = __fe.as_ref();
                    let iter_is_ref = if is_var_path(iter, var) {
                        Some(false)
                    } else {
                        match &iter.kind {
                            ExprKind::Unary {
                                op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                expr: inner,
                            } if is_var_path(inner, var) => Some(true),
                            ExprKind::MethodCall(__mc)
                                if let MethodCallExpr {
                                    receiver,
                                    method,
                                    args,
                                    ..
                                } = __mc.as_ref()
                                    && args.is_empty()
                                    && is_var_path(receiver, var) =>
                            {
                                match method.as_str() {
                                    "into_iter" => Some(false),
                                    "iter" | "iter_mut" => Some(true),
                                    _ => None,
                                }
                            }
                            _ => None,
                        }
                    };
                    if let Some(is_ref) = iter_is_ref {
                        let inner_pat = match &pat.kind {
                            PatKind::Ref { inner, .. } => inner.as_ref(),
                            _ => pat,
                        };
                        if let PatKind::Tuple { elems, .. } = &inner_pat.kind
                            && elems.len() == arity
                        {
                            out.push((is_ref, elems.as_slice(), body));
                        }
                    } else if !pat_binds_name(pat, var) {
                        find_for_tuple_stmts(var, &body.stmts, body.tail.as_deref(), arity, out);
                    }
                }
                ExprKind::Block { block: b, .. } | ExprKind::Loop { body: b, .. } => {
                    find_for_tuple_stmts(var, &b.stmts, b.tail.as_deref(), arity, out);
                }
                ExprKind::While(__wh) => {
                    let WhileExpr { body: b, .. } = __wh.as_ref();
                    find_for_tuple_stmts(var, &b.stmts, b.tail.as_deref(), arity, out);
                }
                ExprKind::WhileLet(__wl) => {
                    let WhileLetExpr { body: b, .. } = __wl.as_ref();
                    find_for_tuple_stmts(var, &b.stmts, b.tail.as_deref(), arity, out);
                }
                ExprKind::If {
                    then_blk,
                    else_expr,
                    ..
                } => {
                    find_for_tuple_stmts(
                        var,
                        &then_blk.stmts,
                        then_blk.tail.as_deref(),
                        arity,
                        out,
                    );
                    if let Some(el) = else_expr {
                        find_for_tuple_loops(var, el, arity, out);
                    }
                }
                ExprKind::IfLet(__il) => {
                    let IfLetExpr {
                        then_blk,
                        else_expr,
                        ..
                    } = __il.as_ref();
                    find_for_tuple_stmts(
                        var,
                        &then_blk.stmts,
                        then_blk.tail.as_deref(),
                        arity,
                        out,
                    );
                    if let Some(el) = else_expr {
                        find_for_tuple_loops(var, el, arity, out);
                    }
                }
                ExprKind::Match { arms, .. } => {
                    for a in arms {
                        find_for_tuple_loops(var, &a.body, arity, out);
                    }
                }
                _ => {}
            }
        }
        fn find_for_tuple_stmts<'a>(
            var: &str,
            stmts: &'a [Stmt],
            tail: Option<&'a Expr>,
            arity: usize,
            out: &mut Vec<(bool, &'a [Pat], &'a Block)>,
        ) {
            for st in stmts {
                match &st.kind {
                    StmtKind::Expr { expr, .. } => {
                        find_for_tuple_loops(var, expr, arity, out);
                    }
                    StmtKind::Let(__ls)
                        if let LetStmt {
                            pat,
                            init: Some(ie),
                            ..
                        } = __ls.as_ref() =>
                    {
                        find_for_tuple_loops(var, ie, arity, out);
                        if pat_binds_name(pat, var) {
                            return;
                        }
                    }
                    StmtKind::Let(__ls)
                        if let LetStmt { pat, .. } = __ls.as_ref()
                            && pat_binds_name(pat, var) =>
                    {
                        return;
                    }
                    _ => {}
                }
            }
            if let Some(t) = tail {
                find_for_tuple_loops(var, t, arity, out);
            }
        }
        let mut slots_opt: Option<Vec<Option<TypeId>>> = None;
        collect_push_tuple_stmts(self, name, push_methods, rem_stmts, tail, &mut slots_opt);
        let mut slots = slots_opt?;
        let arity = slots.len();
        if slots.iter().any(Option::is_none) {
            let mut loops = Vec::new();
            find_for_tuple_stmts(name, rem_stmts, tail, arity, &mut loops);
            for (is_ref, pats, body) in loops {
                for (i, p) in pats.iter().enumerate() {
                    if slots[i].is_some() {
                        continue;
                    }
                    if let PatKind::Ident {
                        name: pname,
                        subpat: None,
                        ..
                    } = &p.kind
                    {
                        let prev_tgid = self.hint_target_gid.take();
                        let h = self.scan_stmts_for_var_hint(
                            pname,
                            &body.stmts,
                            body.tail.as_deref(),
                            None,
                        );
                        self.hint_target_gid = prev_tgid;
                        if let Some(ht) = h {
                            let elem_t = if is_ref {
                                self.sema.types.deref_inner(ht).unwrap_or(ht)
                            } else {
                                ht
                            };
                            if !self.sema.types.is_unsized(elem_t) {
                                slots[i] = Some(elem_t);
                            }
                        }
                    }
                }
            }
        }
        if slots.iter().all(Option::is_some) {
            let concrete: Vec<TypeId> = slots.into_iter().flatten().collect();
            Some(self.sema.types.intern_tuple(concrete))
        } else {
            None
        }
    }
}
