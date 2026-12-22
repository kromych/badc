//! Constructor hint inference for indexed maps (`IndexVec`, `PrimaryMap`, `SecondaryMap`).

use super::*;

impl<'a> BodyChecker<'a> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn infer_index_map_ctor_hint(
        &mut self,
        name: &str,
        init: &Expr,
        rem_stmts: &[Stmt],
        tail: Option<&Expr>,
        default_nums: bool,
        call_args: &[Expr],
        parent_ty_args: &[GenericArg],
        ctor: &str,
        gid: GenericTypeId,
        type_name: &str,
        type_arity: usize,
    ) -> ControlFlow<Option<TypeId>> {
        if matches!(
            type_name,
            "IndexVec" | "PrimaryMap" | "TryPrimaryMap" | "SecondaryMap"
        ) && type_arity == 2
            && matches!(
                ctor,
                "new"
                    | "with_capacity"
                    | "with_default"
                    | "default"
                    | "from_elem"
                    | "from_elem_n"
                    | "from_fn_n"
                    | "from_raw"
            )
        {
            let mut idx_ty: Option<TypeId> = match parent_ty_args.first() {
                Some(GenericArg::Type(te)) if !type_expr_has_infer(te) => {
                    self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                }
                _ => self.hint_partial_idx_ty,
            };
            if ctor == "from_elem"
                && call_args.len() == 2
                && let Some(u_ty) = self.quick_infer_expr_ty_ex(&call_args[1], default_nums)
            {
                let deref_tid = self.sema.core_trait_id("ops", "Deref");
                let mut cur = u_ty;
                for _ in 0..6 {
                    if let Some((ugid, uargs)) = self.sema.mono_type_origin.get(&cur)
                        && matches!(
                            self.sema.generic_types[ugid.0 as usize].name.as_str(),
                            "IndexVec" | "IndexSlice"
                        )
                        && let Some(MonoArg::Type(it)) = uargs.first()
                    {
                        idx_ty = Some(*it);
                        break;
                    }
                    let next = self
                        .sema
                        .types
                        .deref_inner(cur)
                        .or_else(|| self.sema.box_inner_ty(cur))
                        .or_else(|| {
                            deref_tid.and_then(|dtid| {
                                self.sema.resolve_assoc_type(cur, Some(dtid), "Target")
                            })
                        });
                    let Some(nt) = next else { break };
                    if nt == cur {
                        break;
                    }
                    cur = nt;
                }
            }
            if idx_ty.is_none()
                && ctor == "from_fn_n"
                && call_args.len() == 2
                && let ExprKind::Closure { params, .. } = &call_args[0].kind
                && params.len() == 1
                && let Some(pty) = &params[0].ty
                && !type_expr_has_infer(pty)
            {
                idx_ty = self.sema.resolve_type(pty, self.mod_id, self.self_ty).ok();
            }
            if idx_ty.is_none() {
                idx_ty = self.scan_stmts_for_index_key_ty(name, rem_stmts, tail, default_nums);
            }
            let elem_ty: Option<TypeId> = if matches!(ctor, "from_elem" | "from_elem_n")
                && call_args.len() == 2
            {
                let direct = if !super::super::expr_needs_inference_hint(&call_args[0]) {
                    self.quick_infer_expr_ty_ex(&call_args[0], default_nums)
                } else {
                    None
                };
                direct.or_else(|| {
                    self.scan_stmts_for_indexed_elem_ty(
                        name,
                        &call_args[0],
                        rem_stmts,
                        tail,
                        default_nums,
                    )
                })
            } else if ctor == "with_default" && call_args.len() == 1 {
                let direct = if !super::super::expr_needs_inference_hint(&call_args[0])
                    && !is_untyped_int_expr(&call_args[0])
                    && !is_untyped_float_expr(&call_args[0])
                {
                    self.quick_infer_expr_ty_ex(&call_args[0], default_nums)
                } else {
                    None
                };
                direct
                    .or_else(|| {
                        self.scan_stmts_for_indexed_elem_ty(
                            name,
                            &call_args[0],
                            rem_stmts,
                            tail,
                            default_nums,
                        )
                    })
                    .or_else(|| self.quick_infer_expr_ty_ex(&call_args[0], default_nums))
            } else if ctor == "from_fn_n" && call_args.len() == 2 {
                if let ExprKind::Path { segs: fsegs, .. } = &call_args[0].kind
                    && fsegs.last().map(String::as_str) == Some("identity")
                {
                    idx_ty
                } else if let ExprKind::Closure { params, body, .. } = &call_args[0].kind
                    && params.len() == 1
                    && let Some(it) = idx_ty
                {
                    let mark = self.hint_env.len();
                    self.push_pat_hint_bindings(&params[0].pat, it, name);
                    let r = self.quick_infer_expr_ty_ex(body, default_nums).or_else(|| {
                        // Nested `IndexVec::from_fn_n(|bb| IndexVec::from_elem_n(v, n), ...)`:
                        // infer inner index & elem types from `name[i0][i1]` usage.
                        let ExprKind::Call {
                            callee: ic,
                            args: ia,
                        } = &body.kind
                        else {
                            return None;
                        };
                        let ExprKind::Path {
                            segs: isegs,
                            args: __pa,
                        } = &ic.kind
                        else {
                            return None;
                        };
                        let ipta = __pa.parent_ty_args();
                        let ita = __pa.ty_args();
                        if isegs.len() < 2
                            || !ipta.is_empty()
                            || !ita.is_empty()
                            || ia.len() != 2
                            || !matches!(
                                isegs.last().map(String::as_str),
                                Some("from_elem" | "from_elem_n")
                            )
                        {
                            return None;
                        }
                        let igid = self
                            .sema
                            .resolve_generic_type_path(&isegs[..isegs.len() - 1], self.mod_id)
                            .map(|g| self.unwrap_generic_type_alias(g))?;
                        if self.sema.generic_types[igid.0 as usize].name != "IndexVec" {
                            return None;
                        }
                        let inner_elem_direct = (!super::super::expr_needs_inference_hint(&ia[0])
                            && !is_untyped_int_expr(&ia[0])
                            && !is_untyped_float_expr(&ia[0]))
                        .then(|| self.quick_infer_expr_ty_ex(&ia[0], default_nums))
                        .flatten();
                        let mut inner_idx: Option<TypeId> = None;
                        let mut inner_val: Option<TypeId> = inner_elem_direct;
                        fn scan_dbl_expr(
                            this: &mut BodyChecker<'_>,
                            name: &str,
                            e: &Expr,
                            default_nums: bool,
                            inner_idx: &mut Option<TypeId>,
                            inner_val: &mut Option<TypeId>,
                        ) {
                            match &e.kind {
                                ExprKind::Index { base, index } => {
                                    if let ExprKind::Index { base: b0, .. } = &base.kind
                                        && is_var_path(b0, name)
                                        && inner_idx.is_none()
                                    {
                                        *inner_idx =
                                            this.quick_infer_expr_ty_ex(index, default_nums);
                                    }
                                    scan_dbl_expr(
                                        this,
                                        name,
                                        base,
                                        default_nums,
                                        inner_idx,
                                        inner_val,
                                    );
                                    scan_dbl_expr(
                                        this,
                                        name,
                                        index,
                                        default_nums,
                                        inner_idx,
                                        inner_val,
                                    );
                                }
                                ExprKind::Assign { lhs, rhs }
                                | ExprKind::CompoundAssign { lhs, rhs, .. } => {
                                    if let ExprKind::Index { base, index } = &lhs.kind
                                        && let ExprKind::Index { base: b0, .. } = &base.kind
                                        && is_var_path(b0, name)
                                    {
                                        if inner_idx.is_none() {
                                            *inner_idx =
                                                this.quick_infer_expr_ty_ex(index, default_nums);
                                        }
                                        if inner_val.is_none()
                                            && !super::super::expr_needs_inference_hint(rhs)
                                        {
                                            *inner_val =
                                                this.quick_infer_expr_ty_ex(rhs, default_nums);
                                        }
                                    }
                                    scan_dbl_expr(
                                        this,
                                        name,
                                        lhs,
                                        default_nums,
                                        inner_idx,
                                        inner_val,
                                    );
                                    scan_dbl_expr(
                                        this,
                                        name,
                                        rhs,
                                        default_nums,
                                        inner_idx,
                                        inner_val,
                                    );
                                }
                                ExprKind::Binary { lhs, rhs, .. } => {
                                    scan_dbl_expr(
                                        this,
                                        name,
                                        lhs,
                                        default_nums,
                                        inner_idx,
                                        inner_val,
                                    );
                                    scan_dbl_expr(
                                        this,
                                        name,
                                        rhs,
                                        default_nums,
                                        inner_idx,
                                        inner_val,
                                    );
                                }
                                ExprKind::Unary { expr: x, .. }
                                | ExprKind::Try(x)
                                | ExprKind::Cast { expr: x, .. }
                                | ExprKind::Field { base: x, .. }
                                | ExprKind::Return { value: Some(x) }
                                | ExprKind::Break { value: Some(x), .. } => {
                                    scan_dbl_expr(
                                        this,
                                        name,
                                        x,
                                        default_nums,
                                        inner_idx,
                                        inner_val,
                                    );
                                }
                                ExprKind::Call { callee, args } => {
                                    scan_dbl_expr(
                                        this,
                                        name,
                                        callee,
                                        default_nums,
                                        inner_idx,
                                        inner_val,
                                    );
                                    for a in args {
                                        scan_dbl_expr(
                                            this,
                                            name,
                                            a,
                                            default_nums,
                                            inner_idx,
                                            inner_val,
                                        );
                                    }
                                }
                                ExprKind::MethodCall(__mc) => {
                                    let MethodCallExpr { receiver, args, .. } = __mc.as_ref();
                                    scan_dbl_expr(
                                        this,
                                        name,
                                        receiver,
                                        default_nums,
                                        inner_idx,
                                        inner_val,
                                    );
                                    for a in args {
                                        scan_dbl_expr(
                                            this,
                                            name,
                                            a,
                                            default_nums,
                                            inner_idx,
                                            inner_val,
                                        );
                                    }
                                }
                                ExprKind::Block { block, .. }
                                | ExprKind::Loop { body: block, .. } => {
                                    scan_dbl_stmts(
                                        this,
                                        name,
                                        &block.stmts,
                                        block.tail.as_deref(),
                                        default_nums,
                                        inner_idx,
                                        inner_val,
                                    );
                                }
                                ExprKind::If {
                                    cond,
                                    then_blk,
                                    else_expr,
                                } => {
                                    scan_dbl_expr(
                                        this,
                                        name,
                                        cond,
                                        default_nums,
                                        inner_idx,
                                        inner_val,
                                    );
                                    scan_dbl_stmts(
                                        this,
                                        name,
                                        &then_blk.stmts,
                                        then_blk.tail.as_deref(),
                                        default_nums,
                                        inner_idx,
                                        inner_val,
                                    );
                                    if let Some(ee) = else_expr {
                                        scan_dbl_expr(
                                            this,
                                            name,
                                            ee,
                                            default_nums,
                                            inner_idx,
                                            inner_val,
                                        );
                                    }
                                }
                                ExprKind::IfLet(__il) => {
                                    let IfLetExpr {
                                        pat,
                                        scrutinee,
                                        then_blk,
                                        else_expr,
                                    } = __il.as_ref();
                                    let m = this.hint_env.len();
                                    if let Some(st) =
                                        this.quick_infer_expr_ty_ex(scrutinee, default_nums)
                                    {
                                        this.push_pat_hint_bindings(pat, st, name);
                                    }
                                    scan_dbl_stmts(
                                        this,
                                        name,
                                        &then_blk.stmts,
                                        then_blk.tail.as_deref(),
                                        default_nums,
                                        inner_idx,
                                        inner_val,
                                    );
                                    this.hint_env.truncate(m);
                                    if let Some(ee) = else_expr {
                                        scan_dbl_expr(
                                            this,
                                            name,
                                            ee,
                                            default_nums,
                                            inner_idx,
                                            inner_val,
                                        );
                                    }
                                }
                                ExprKind::While(__wh) => {
                                    let WhileExpr { cond, body, .. } = __wh.as_ref();
                                    scan_dbl_expr(
                                        this,
                                        name,
                                        cond,
                                        default_nums,
                                        inner_idx,
                                        inner_val,
                                    );
                                    scan_dbl_stmts(
                                        this,
                                        name,
                                        &body.stmts,
                                        body.tail.as_deref(),
                                        default_nums,
                                        inner_idx,
                                        inner_val,
                                    );
                                }
                                ExprKind::WhileLet(__wl) => {
                                    let WhileLetExpr {
                                        pat,
                                        scrutinee,
                                        body,
                                        ..
                                    } = __wl.as_ref();
                                    let m = this.hint_env.len();
                                    if let Some(st) =
                                        this.quick_infer_expr_ty_ex(scrutinee, default_nums)
                                    {
                                        this.push_pat_hint_bindings(pat, st, name);
                                    }
                                    scan_dbl_stmts(
                                        this,
                                        name,
                                        &body.stmts,
                                        body.tail.as_deref(),
                                        default_nums,
                                        inner_idx,
                                        inner_val,
                                    );
                                    this.hint_env.truncate(m);
                                }
                                ExprKind::For(__fe) => {
                                    let ForExpr {
                                        pat, iter, body, ..
                                    } = __fe.as_ref();
                                    let m = this.hint_env.len();
                                    if let Some(et) =
                                        this.infer_for_iter_elem_ty(iter, default_nums)
                                    {
                                        this.push_pat_hint_bindings(pat, et, name);
                                    }
                                    scan_dbl_stmts(
                                        this,
                                        name,
                                        &body.stmts,
                                        body.tail.as_deref(),
                                        default_nums,
                                        inner_idx,
                                        inner_val,
                                    );
                                    this.hint_env.truncate(m);
                                }
                                ExprKind::Match { scrutinee, arms } => {
                                    scan_dbl_expr(
                                        this,
                                        name,
                                        scrutinee,
                                        default_nums,
                                        inner_idx,
                                        inner_val,
                                    );
                                    let sty = this.quick_infer_expr_ty_ex(scrutinee, default_nums);
                                    for a in arms {
                                        let m = this.hint_env.len();
                                        let pat_ty = match &a.pat.kind {
                                            PatKind::Struct(__sp) => {
                                                let StructPat { path, .. } = __sp.as_ref();
                                                this.sema
                                                    .resolve_enum_variant_path(
                                                        path,
                                                        this.mod_id,
                                                        this.self_ty,
                                                    )
                                                    .map(|(ety, _)| ety)
                                                    .or_else(|| {
                                                        this.sema.resolve_type_path(
                                                            path,
                                                            this.mod_id,
                                                            this.self_ty,
                                                        )
                                                    })
                                            }
                                            PatKind::TupleStruct(__ts) => {
                                                let TupleStructPat { path, .. } = __ts.as_ref();
                                                this.sema
                                                    .resolve_enum_variant_path(
                                                        path,
                                                        this.mod_id,
                                                        this.self_ty,
                                                    )
                                                    .map(|(ety, _)| ety)
                                                    .or_else(|| {
                                                        this.sema.resolve_type_path(
                                                            path,
                                                            this.mod_id,
                                                            this.self_ty,
                                                        )
                                                    })
                                            }
                                            _ => None,
                                        };
                                        let eff_st = match (sty, pat_ty) {
                                            (Some(st), Some(pt))
                                                if this
                                                    .sema
                                                    .types
                                                    .deref_inner(st)
                                                    .unwrap_or(st)
                                                    != pt =>
                                            {
                                                Some(pt)
                                            }
                                            (Some(st), _) => Some(st),
                                            (None, Some(pt)) => Some(pt),
                                            (None, None) => None,
                                        };
                                        if let Some(st) = eff_st {
                                            this.push_pat_hint_bindings(&a.pat, st, name);
                                        }
                                        scan_dbl_expr(
                                            this,
                                            name,
                                            &a.body,
                                            default_nums,
                                            inner_idx,
                                            inner_val,
                                        );
                                        this.hint_env.truncate(m);
                                    }
                                }
                                ExprKind::Closure { body, .. } => {
                                    scan_dbl_expr(
                                        this,
                                        name,
                                        body,
                                        default_nums,
                                        inner_idx,
                                        inner_val,
                                    );
                                }
                                ExprKind::Tuple(es) | ExprKind::Array(es) => {
                                    for x in es {
                                        scan_dbl_expr(
                                            this,
                                            name,
                                            x,
                                            default_nums,
                                            inner_idx,
                                            inner_val,
                                        );
                                    }
                                }
                                _ => {}
                            }
                        }
                        fn scan_dbl_stmts(
                            this: &mut BodyChecker<'_>,
                            name: &str,
                            stmts: &[Stmt],
                            tail: Option<&Expr>,
                            default_nums: bool,
                            inner_idx: &mut Option<TypeId>,
                            inner_val: &mut Option<TypeId>,
                        ) {
                            let m = this.hint_env.len();
                            for st in stmts {
                                match &st.kind {
                                    StmtKind::Expr { expr, .. } => {
                                        scan_dbl_expr(
                                            this,
                                            name,
                                            expr,
                                            default_nums,
                                            inner_idx,
                                            inner_val,
                                        );
                                    }
                                    StmtKind::Let(__ls) => {
                                        let LetStmt {
                                            pat,
                                            ty,
                                            init,
                                            else_blk,
                                        } = __ls.as_ref();
                                        if let Some(ie) = init {
                                            scan_dbl_expr(
                                                this,
                                                name,
                                                ie,
                                                default_nums,
                                                inner_idx,
                                                inner_val,
                                            );
                                        }
                                        if let Some(eb) = else_blk {
                                            scan_dbl_stmts(
                                                this,
                                                name,
                                                &eb.stmts,
                                                eb.tail.as_deref(),
                                                default_nums,
                                                inner_idx,
                                                inner_val,
                                            );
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
                                                init.as_ref().and_then(|ie| {
                                                    this.quick_infer_expr_ty_ex(ie, default_nums)
                                                })
                                            });
                                        if let Some(bt) = bty {
                                            this.push_pat_hint_bindings(pat, bt, name);
                                        }
                                    }
                                    StmtKind::Item(_) => {}
                                }
                                if inner_idx.is_some() && inner_val.is_some() {
                                    break;
                                }
                            }
                            if (inner_idx.is_none() || inner_val.is_none())
                                && let Some(t) = tail
                            {
                                scan_dbl_expr(this, name, t, default_nums, inner_idx, inner_val);
                            }
                            this.hint_env.truncate(m);
                        }
                        scan_dbl_stmts(
                            self,
                            name,
                            rem_stmts,
                            tail,
                            default_nums,
                            &mut inner_idx,
                            &mut inner_val,
                        );
                        if inner_val.is_none() && default_nums {
                            if is_untyped_int_expr(&ia[0]) {
                                inner_val = Some(TY_I32);
                            } else if is_untyped_float_expr(&ia[0]) {
                                inner_val = Some(TY_F64);
                            }
                        }
                        let (i_idx, i_val) = (inner_idx?, inner_val?);
                        self.sema
                            .instantiate_generic_type_mono(
                                igid,
                                vec![MonoArg::Type(i_idx), MonoArg::Type(i_val)],
                                body.span,
                            )
                            .ok()
                    });
                    self.hint_env.truncate(mark);
                    r
                } else {
                    None
                }
            } else if ctor == "from_raw" && call_args.len() == 1 {
                self.quick_infer_expr_ty_ex(&call_args[0], default_nums)
                    .and_then(|vt| self.sema.vec_elem_ty(vt))
            } else {
                self.scan_stmts_for_method_args(name, &["push"], 1, rem_stmts, tail, default_nums)
                    .map(|ts| ts[0])
                    .or_else(|| {
                        // `IndexVec<I, Option<T>>::insert(&mut self, index: I, value: T)`:
                        // infer `Option<val_ty>` even when `index` depends on `name.next_index()`.
                        fn find_insert_val(
                            this: &mut BodyChecker<'_>,
                            name: &str,
                            stmts: &[Stmt],
                            tail: Option<&Expr>,
                            default_nums: bool,
                            idx_out: &mut Option<TypeId>,
                        ) -> Option<TypeId> {
                            fn in_e(
                                this: &mut BodyChecker<'_>,
                                name: &str,
                                e: &Expr,
                                default_nums: bool,
                                idx_out: &mut Option<TypeId>,
                            ) -> Option<TypeId> {
                                match &e.kind {
                                    ExprKind::MethodCall(__mc)
                                        if let MethodCallExpr {
                                            receiver,
                                            method,
                                            args,
                                            ..
                                        } = __mc.as_ref()
                                            && method == "insert"
                                            && args.len() == 2
                                            && is_var_path(receiver, name) =>
                                    {
                                        if idx_out.is_none() {
                                            *idx_out =
                                                this.quick_infer_expr_ty_ex(&args[0], default_nums);
                                        }
                                        this.quick_infer_expr_ty_ex(&args[1], default_nums)
                                    }
                                    ExprKind::Block { block, .. }
                                    | ExprKind::Loop { body: block, .. } => find_insert_val(
                                        this,
                                        name,
                                        &block.stmts,
                                        block.tail.as_deref(),
                                        default_nums,
                                        idx_out,
                                    ),
                                    ExprKind::While(__wh) => {
                                        let WhileExpr { body: block, .. } = __wh.as_ref();
                                        find_insert_val(
                                            this,
                                            name,
                                            &block.stmts,
                                            block.tail.as_deref(),
                                            default_nums,
                                            idx_out,
                                        )
                                    }
                                    ExprKind::WhileLet(__wl) => {
                                        let WhileLetExpr { body: block, .. } = __wl.as_ref();
                                        find_insert_val(
                                            this,
                                            name,
                                            &block.stmts,
                                            block.tail.as_deref(),
                                            default_nums,
                                            idx_out,
                                        )
                                    }
                                    ExprKind::For(__fe) => {
                                        let ForExpr { body: block, .. } = __fe.as_ref();
                                        find_insert_val(
                                            this,
                                            name,
                                            &block.stmts,
                                            block.tail.as_deref(),
                                            default_nums,
                                            idx_out,
                                        )
                                    }
                                    ExprKind::If {
                                        then_blk,
                                        else_expr,
                                        ..
                                    } => find_insert_val(
                                        this,
                                        name,
                                        &then_blk.stmts,
                                        then_blk.tail.as_deref(),
                                        default_nums,
                                        idx_out,
                                    )
                                    .or_else(|| {
                                        else_expr.as_deref().and_then(|ee| {
                                            in_e(this, name, ee, default_nums, idx_out)
                                        })
                                    }),
                                    ExprKind::IfLet(__il) => {
                                        let IfLetExpr {
                                            then_blk,
                                            else_expr,
                                            ..
                                        } = __il.as_ref();
                                        find_insert_val(
                                            this,
                                            name,
                                            &then_blk.stmts,
                                            then_blk.tail.as_deref(),
                                            default_nums,
                                            idx_out,
                                        )
                                        .or_else(|| {
                                            else_expr.as_deref().and_then(|ee| {
                                                in_e(this, name, ee, default_nums, idx_out)
                                            })
                                        })
                                    }
                                    ExprKind::Match { arms, .. } => arms.iter().find_map(|a| {
                                        in_e(this, name, &a.body, default_nums, idx_out)
                                    }),
                                    _ => None,
                                }
                            }
                            for st in stmts {
                                let e_opt = match &st.kind {
                                    StmtKind::Expr { expr, .. } => Some(expr),
                                    StmtKind::Let(__ls)
                                        if let LetStmt { init: Some(ie), .. } = __ls.as_ref() =>
                                    {
                                        Some(ie)
                                    }
                                    _ => None,
                                };
                                if let Some(e) = e_opt
                                    && let Some(vt) = in_e(this, name, e, default_nums, idx_out)
                                {
                                    return Some(vt);
                                }
                            }
                            tail.and_then(|t| in_e(this, name, t, default_nums, idx_out))
                        }
                        let val_ty = find_insert_val(
                            self,
                            name,
                            rem_stmts,
                            tail,
                            default_nums,
                            &mut idx_ty,
                        )?;
                        let ogid = self.sema.core_option_gid()?;
                        self.sema
                            .instantiate_generic_type_mono(
                                ogid,
                                vec![MonoArg::Type(val_ty)],
                                init.span,
                            )
                            .ok()
                    })
            };
            if let (Some(it), Some(et)) = (idx_ty, elem_ty)
                && !self.sema.types.is_unsized(it)
                && !self.sema.types.is_unsized(et)
            {
                return ControlFlow::Break(
                    self.sema
                        .instantiate_generic_type_mono(
                            gid,
                            vec![MonoArg::Type(it), MonoArg::Type(et)],
                            init.span,
                        )
                        .ok(),
                );
            }
        }
        ControlFlow::Continue(())
    }
}
