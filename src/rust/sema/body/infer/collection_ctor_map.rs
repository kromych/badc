//! Constructor hint inference for indexed maps and associative maps.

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
                            parent_ty_args: ipta,
                            ty_args: ita,
                        } = &ic.kind
                        else {
                            return None;
                        };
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
                                ExprKind::MethodCall { receiver, args, .. } => {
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
                                ExprKind::IfLet {
                                    pat,
                                    scrutinee,
                                    then_blk,
                                    else_expr,
                                } => {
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
                                ExprKind::While { cond, body, .. } => {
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
                                ExprKind::WhileLet {
                                    pat,
                                    scrutinee,
                                    body,
                                    ..
                                } => {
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
                                ExprKind::For {
                                    pat, iter, body, ..
                                } => {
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
                                            PatKind::TupleStruct { path, .. }
                                            | PatKind::Struct { path, .. } => this
                                                .sema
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
                                                }),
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
                                    StmtKind::Let {
                                        pat,
                                        ty,
                                        init,
                                        else_blk,
                                    } => {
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
                                    ExprKind::MethodCall {
                                        receiver,
                                        method,
                                        args,
                                        ..
                                    } if method == "insert"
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
                                    | ExprKind::Loop { body: block, .. }
                                    | ExprKind::While { body: block, .. }
                                    | ExprKind::WhileLet { body: block, .. }
                                    | ExprKind::For { body: block, .. } => find_insert_val(
                                        this,
                                        name,
                                        &block.stmts,
                                        block.tail.as_deref(),
                                        default_nums,
                                        idx_out,
                                    ),
                                    ExprKind::If {
                                        then_blk,
                                        else_expr,
                                        ..
                                    }
                                    | ExprKind::IfLet {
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
                                    ExprKind::Match { arms, .. } => arms.iter().find_map(|a| {
                                        in_e(this, name, &a.body, default_nums, idx_out)
                                    }),
                                    _ => None,
                                }
                            }
                            for st in stmts {
                                let e_opt = match &st.kind {
                                    StmtKind::Expr { expr, .. } => Some(expr),
                                    StmtKind::Let { init: Some(ie), .. } => Some(ie),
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

    #[allow(clippy::too_many_arguments)]
    pub(super) fn infer_map_ctor_hint(
        &mut self,
        name: &str,
        init: &Expr,
        rem_stmts: &[Stmt],
        tail: Option<&Expr>,
        default_nums: bool,
        call_args: &[Expr],
        ctor: &str,
        raw_gid: GenericTypeId,
        gid: GenericTypeId,
        raw_arity: usize,
    ) -> Option<TypeId> {
        let kv = self
            .scan_stmts_for_method_args(
                name,
                &[
                    "insert",
                    "insert_full",
                    "insert_sorted",
                    "insert_unique_unchecked",
                ],
                2,
                rem_stmts,
                tail,
                default_nums,
            )
            .map(|ts| (ts[0], ts[1]))
            .or_else(|| {
                self.scan_stmts_for_method_args(
                    name,
                    &["shift_insert", "insert_before"],
                    3,
                    rem_stmts,
                    tail,
                    default_nums,
                )
                .map(|ts| (ts[1], ts[2]))
            })
            .or_else(|| {
                let k = self
                    .scan_stmts_for_single_method_arg(
                        name,
                        "insert",
                        2,
                        0,
                        rem_stmts,
                        tail,
                        default_nums,
                    )
                    .or_else(|| {
                        self.infer_generic_enum_from_push_args(
                            name,
                            &["entry", "insert"],
                            rem_stmts,
                            default_nums,
                            init.span,
                        )
                    })?;
                let v = self.scan_stmts_for_single_method_arg(
                    name,
                    "insert",
                    2,
                    1,
                    rem_stmts,
                    tail,
                    default_nums,
                )?;
                Some((k, v))
            })
            .or_else(|| {
                let et = self.scan_stmts_for_extend_elem_ty(name, rem_stmts, tail, default_nums)?;
                let pair = match self.sema.types.get(et) {
                    TypeKind::Tuple(tt) if tt.elems.len() == 2 => Some((tt.elems[0], tt.elems[1])),
                    _ => None,
                };
                if let Some((e0, e1)) = pair {
                    let mut peel = |t: TypeId| {
                        let inner = match self.sema.types.get(t) {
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
                            t
                        }
                    };
                    Some((peel(e0), peel(e1)))
                } else {
                    None
                }
            })
            .or_else(|| {
                // `map.entry(k).or_default().push(v)` -> `(K, Vec<V>)`,
                // nested `map.entry(k1).or_default().entry(k2).or_default().push(v)` ->
                // `(K1, Map<K2, Vec<V>>)`, and
                // `map.entry(k).or_insert_with(Coll::default).insert(v)` -> `(K, Coll<V>)`.
                fn instantiate_map_with_defaults(
                    this: &mut BodyChecker<'_>,
                    map_gid: GenericTypeId,
                    kt: TypeId,
                    vt: TypeId,
                    span: Span,
                ) -> Option<TypeId> {
                    let mut margs = vec![MonoArg::Type(kt), MonoArg::Type(vt)];
                    let g_params = this.sema.generic_types[map_gid.0 as usize].generics.clone();
                    let g_mod = this.sema.generic_types[map_gid.0 as usize].mod_id;
                    for gp in g_params.iter().skip(2) {
                        if let GenericParam::Type {
                            default: Some(d), ..
                        } = gp
                            && let Ok(dt) = this.sema.resolve_type(d, g_mod, None)
                        {
                            margs.push(MonoArg::Type(dt));
                        }
                    }
                    this.sema
                        .instantiate_generic_type_mono(map_gid, margs, span)
                        .ok()
                }
                fn scan_entry_push(
                    this: &mut BodyChecker<'_>,
                    map_gid: GenericTypeId,
                    name: &str,
                    e: &Expr,
                    default_nums: bool,
                ) -> Option<(TypeId, TypeId)> {
                    match &e.kind {
                        ExprKind::MethodCall {
                            receiver,
                            method,
                            args,
                            ..
                        } => {
                            // Peel 1+ nested `.entry(k_i).or_default()` chains ending
                            // at `name`, followed by `.push(v)` or `.insert(k, v)`.
                            if (method == "push" && args.len() == 1)
                                || (method == "insert" && args.len() == 2)
                            {
                                let mut keys_rev: Vec<TypeId> = Vec::new();
                                let mut cur = receiver.as_ref();
                                let mut ok_chain = false;
                                while let ExprKind::MethodCall {
                                    receiver: od_recv,
                                    method: od_m,
                                    args: od_args,
                                    ..
                                } = &cur.kind
                                    && ((od_m == "or_default" && od_args.is_empty())
                                        || (od_m == "or_insert"
                                            && od_args.len() == 1
                                            && this
                                                .extract_unannotated_ctor_gid(&od_args[0])
                                                .is_some()))
                                    && let ExprKind::MethodCall {
                                        receiver: ent_recv,
                                        method: ent_m,
                                        args: ent_args,
                                        ..
                                    } = &od_recv.kind
                                    && ent_m == "entry"
                                    && ent_args.len() == 1
                                {
                                    let Some(kt) = this
                                        .quick_infer_expr_ty_ex(&ent_args[0], default_nums)
                                        .filter(|&t| !this.sema.types.is_unsized(t))
                                    else {
                                        break;
                                    };
                                    keys_rev.push(kt);
                                    if is_var_path(ent_recv, name) {
                                        ok_chain = true;
                                        break;
                                    }
                                    cur = ent_recv;
                                }
                                if ok_chain && !keys_rev.is_empty() {
                                    let leaf_val = if method == "push" {
                                        this.quick_infer_expr_ty_ex(&args[0], default_nums)
                                            .filter(|&vt| !this.sema.types.is_unsized(vt))
                                            .and_then(|vt| {
                                                let vgid = this.sema.core_vec_gid()?;
                                                this.sema
                                                    .instantiate_generic_type_mono(
                                                        vgid,
                                                        vec![MonoArg::Type(vt)],
                                                        e.span,
                                                    )
                                                    .ok()
                                            })
                                    } else {
                                        let lk = this
                                            .quick_infer_expr_ty_ex(&args[0], default_nums)
                                            .filter(|&t| !this.sema.types.is_unsized(t));
                                        let lv = this
                                            .quick_infer_expr_ty_ex(&args[1], default_nums)
                                            .filter(|&t| !this.sema.types.is_unsized(t));
                                        match (lk, lv) {
                                            (Some(kt), Some(vt)) => instantiate_map_with_defaults(
                                                this, map_gid, kt, vt, e.span,
                                            ),
                                            _ => None,
                                        }
                                    };
                                    if let Some(mut cur_v) = leaf_val {
                                        let mut all_ok = true;
                                        for &inner_k in &keys_rev[..keys_rev.len() - 1] {
                                            if let Some(mty) = instantiate_map_with_defaults(
                                                this, map_gid, inner_k, cur_v, e.span,
                                            ) {
                                                cur_v = mty;
                                            } else {
                                                all_ok = false;
                                                break;
                                            }
                                        }
                                        if all_ok {
                                            return Some((*keys_rev.last().unwrap(), cur_v));
                                        }
                                    }
                                }
                            }
                            if matches!(method.as_str(), "push" | "insert")
                                && args.len() == 1
                                && let ExprKind::MethodCall {
                                    receiver: od_recv,
                                    method: od_m,
                                    args: od_args,
                                    ..
                                } = &receiver.kind
                                && let ExprKind::MethodCall {
                                    receiver: ent_recv,
                                    method: ent_m,
                                    args: ent_args,
                                    ..
                                } = &od_recv.kind
                                && ent_m == "entry"
                                && ent_args.len() == 1
                                && is_var_path(ent_recv, name)
                                && let Some(kt) =
                                    this.quick_infer_expr_ty_ex(&ent_args[0], default_nums)
                                && let Some(vt) =
                                    this.quick_infer_expr_ty_ex(&args[0], default_nums)
                                && !this.sema.types.is_unsized(kt)
                                && !this.sema.types.is_unsized(vt)
                            {
                                if method == "push"
                                    && od_m == "or_default"
                                    && od_args.is_empty()
                                    && let Some(vgid) = this.sema.core_vec_gid()
                                    && let Ok(vec_t) = this.sema.instantiate_generic_type_mono(
                                        vgid,
                                        vec![MonoArg::Type(vt)],
                                        e.span,
                                    )
                                {
                                    return Some((kt, vec_t));
                                }
                                if od_m == "or_insert_with"
                                    && od_args.len() == 1
                                    && let Some(coll_segs) = match &od_args[0].kind {
                                        ExprKind::Path {
                                            segs,
                                            parent_ty_args,
                                            ty_args,
                                        } if segs.len() >= 2
                                            && parent_ty_args.is_empty()
                                            && ty_args.is_empty()
                                            && matches!(
                                                segs.last().map(String::as_str),
                                                Some("default" | "new")
                                            ) =>
                                        {
                                            Some(&segs[..segs.len() - 1])
                                        }
                                        ExprKind::Closure { params, body, .. }
                                            if params.is_empty() =>
                                        {
                                            if let ExprKind::Call {
                                                callee,
                                                args: cargs,
                                            } = &body.kind
                                                && cargs.is_empty()
                                                && let ExprKind::Path {
                                                    segs,
                                                    parent_ty_args,
                                                    ty_args,
                                                } = &callee.kind
                                                && segs.len() >= 2
                                                && parent_ty_args.is_empty()
                                                && ty_args.is_empty()
                                                && matches!(
                                                    segs.last().map(String::as_str),
                                                    Some("default" | "new")
                                                )
                                            {
                                                Some(&segs[..segs.len() - 1])
                                            } else {
                                                None
                                            }
                                        }
                                        _ => None,
                                    }
                                    && let Some(cgid) =
                                        this.sema.resolve_generic_type_path(coll_segs, this.mod_id)
                                    && let Some(coll_t) =
                                        this.instantiate_collect_container(cgid, vt, e.span)
                                {
                                    return Some((kt, coll_t));
                                }
                            }
                            scan_entry_push(this, map_gid, name, receiver, default_nums).or_else(
                                || {
                                    let iter_item = if matches!(
                                        method.as_str(),
                                        "fold"
                                            | "try_fold"
                                            | "for_each"
                                            | "try_for_each"
                                            | "map"
                                            | "filter_map"
                                            | "flat_map"
                                            | "filter"
                                            | "inspect"
                                            | "find"
                                            | "any"
                                            | "all"
                                    ) {
                                        this.infer_for_iter_elem_ty(receiver, default_nums)
                                    } else {
                                        None
                                    };
                                    let item_param_idx =
                                        usize::from(matches!(method.as_str(), "fold" | "try_fold"));
                                    args.iter().find_map(|a| {
                                        if let Some(ity) = iter_item
                                            && let ExprKind::Closure {
                                                params: cparams,
                                                body: cbody,
                                                ..
                                            } = &a.kind
                                            && let Some(ip) = cparams.get(item_param_idx)
                                        {
                                            let mark = this.hint_env.len();
                                            for (pi, cp) in cparams.iter().enumerate() {
                                                if pi == item_param_idx {
                                                    this.push_pat_hint_bindings(&ip.pat, ity, name);
                                                } else if let Some(te) = &cp.ty
                                                    && !type_expr_has_infer(te)
                                                    && let Ok(pt) = this.sema.resolve_type(
                                                        te,
                                                        this.mod_id,
                                                        this.self_ty,
                                                    )
                                                {
                                                    this.push_pat_hint_bindings(&cp.pat, pt, name);
                                                }
                                            }
                                            let res = scan_entry_push(
                                                this,
                                                map_gid,
                                                name,
                                                cbody,
                                                default_nums,
                                            );
                                            this.hint_env.truncate(mark);
                                            return res;
                                        }
                                        scan_entry_push(this, map_gid, name, a, default_nums)
                                    })
                                },
                            )
                        }
                        ExprKind::Closure { params, body, .. } => {
                            let mark = this.hint_env.len();
                            for cp in params {
                                if let Some(te) = &cp.ty
                                    && !type_expr_has_infer(te)
                                    && let Ok(pt) =
                                        this.sema.resolve_type(te, this.mod_id, this.self_ty)
                                {
                                    this.push_pat_hint_bindings(&cp.pat, pt, name);
                                }
                            }
                            let r = scan_entry_push(this, map_gid, name, body, default_nums);
                            this.hint_env.truncate(mark);
                            r
                        }
                        ExprKind::Unary { expr: body, .. } | ExprKind::Try(body) => {
                            scan_entry_push(this, map_gid, name, body, default_nums)
                        }
                        ExprKind::Call { callee, args } => {
                            scan_entry_push(this, map_gid, name, callee, default_nums).or_else(
                                || {
                                    args.iter().find_map(|a| {
                                        scan_entry_push(this, map_gid, name, a, default_nums)
                                    })
                                },
                            )
                        }
                        ExprKind::Block { block, .. }
                        | ExprKind::Loop { body: block, .. }
                        | ExprKind::While { body: block, .. }
                        | ExprKind::WhileLet { body: block, .. } => scan_entry_push_stmts(
                            this,
                            map_gid,
                            name,
                            &block.stmts,
                            block.tail.as_deref(),
                            default_nums,
                        ),
                        ExprKind::For {
                            pat, iter, body, ..
                        } => {
                            let mark = this.hint_env.len();
                            if let Some(it) = this.infer_for_iter_elem_ty(iter, false) {
                                this.push_pat_hint_bindings(pat, it, name);
                            }
                            let r = scan_entry_push_stmts(
                                this,
                                map_gid,
                                name,
                                &body.stmts,
                                body.tail.as_deref(),
                                default_nums,
                            );
                            this.hint_env.truncate(mark);
                            r
                        }
                        ExprKind::If {
                            cond,
                            then_blk,
                            else_expr,
                        } => {
                            let mark = this.hint_env.len();
                            this.push_cond_let_bindings(cond, name);
                            let r = scan_entry_push_stmts(
                                this,
                                map_gid,
                                name,
                                &then_blk.stmts,
                                then_blk.tail.as_deref(),
                                default_nums,
                            );
                            this.hint_env.truncate(mark);
                            r.or_else(|| {
                                else_expr.as_deref().and_then(|ee| {
                                    scan_entry_push(this, map_gid, name, ee, default_nums)
                                })
                            })
                        }
                        ExprKind::IfLet {
                            pat,
                            scrutinee,
                            then_blk,
                            else_expr,
                        } => {
                            let mark = this.hint_env.len();
                            if let Some(sty) = this.quick_infer_expr_ty_ex(scrutinee, default_nums)
                            {
                                this.push_pat_hint_bindings(pat, sty, name);
                            }
                            let r = scan_entry_push_stmts(
                                this,
                                map_gid,
                                name,
                                &then_blk.stmts,
                                then_blk.tail.as_deref(),
                                default_nums,
                            );
                            this.hint_env.truncate(mark);
                            r.or_else(|| {
                                else_expr.as_deref().and_then(|ee| {
                                    scan_entry_push(this, map_gid, name, ee, default_nums)
                                })
                            })
                        }
                        ExprKind::Match { scrutinee, arms } => {
                            if let ExprKind::MethodCall {
                                receiver: erecv,
                                method: em,
                                args: eargs,
                                ..
                            } = &scrutinee.kind
                                && em == "entry"
                                && eargs.len() == 1
                                && is_var_path(erecv, name)
                                && let Some(kt) = this
                                    .quick_infer_expr_ty_ex(&eargs[0], default_nums)
                                    .filter(|&t| !this.sema.types.is_unsized(t))
                            {
                                for a in arms {
                                    if let PatKind::TupleStruct { path, elems, .. } = &a.pat.kind
                                        && path.last().map(String::as_str) == Some("Vacant")
                                        && elems.len() == 1
                                        && let PatKind::Ident {
                                            name: vname,
                                            subpat: None,
                                            ..
                                        } = &elems[0].kind
                                    {
                                        let dummy_stmts: &[Stmt] = &[];
                                        if let Some(vt) = this
                                            .scan_stmts_for_method_args(
                                                vname,
                                                &["insert"],
                                                1,
                                                dummy_stmts,
                                                Some(&a.body),
                                                default_nums,
                                            )
                                            .map(|ts| ts[0])
                                            .filter(|&t| !this.sema.types.is_unsized(t))
                                        {
                                            return Some((kt, vt));
                                        }
                                    }
                                }
                            }
                            let sty = this.quick_infer_expr_ty_ex(scrutinee, default_nums);
                            for a in arms {
                                let mark = this.hint_env.len();
                                if let Some(st) = sty {
                                    this.push_pat_hint_bindings(&a.pat, st, name);
                                }
                                let r = scan_entry_push(this, map_gid, name, &a.body, default_nums);
                                this.hint_env.truncate(mark);
                                if r.is_some() {
                                    return r;
                                }
                            }
                            None
                        }
                        _ => None,
                    }
                }
                fn extract_empty_coll_gid(
                    this: &BodyChecker<'_>,
                    e: &Expr,
                ) -> Option<GenericTypeId> {
                    if let ExprKind::Call { callee, args } = &e.kind
                        && args.is_empty()
                        && let ExprKind::Path {
                            segs,
                            parent_ty_args,
                            ty_args,
                        } = &callee.kind
                        && segs.len() >= 2
                        && parent_ty_args.is_empty()
                        && ty_args.is_empty()
                        && matches!(segs.last().map(String::as_str), Some("default" | "new"))
                    {
                        return this
                            .sema
                            .resolve_generic_type_path(&segs[..segs.len() - 1], this.mod_id);
                    }
                    None
                }
                fn extract_tuple_coll_gids(
                    this: &BodyChecker<'_>,
                    e: &Expr,
                ) -> Option<Vec<GenericTypeId>> {
                    let body = match &e.kind {
                        ExprKind::Closure { params, body, .. } if params.is_empty() => {
                            let mut cur = body.as_ref();
                            while let ExprKind::Block { block, .. } = &cur.kind {
                                if let Some(t) = block.tail.as_deref() {
                                    cur = t;
                                } else {
                                    break;
                                }
                            }
                            cur
                        }
                        _ => return None,
                    };
                    let ExprKind::Tuple(elems) = &body.kind else {
                        return None;
                    };
                    if elems.is_empty() {
                        return None;
                    }
                    let mut gids = Vec::with_capacity(elems.len());
                    for el in elems {
                        gids.push(extract_empty_coll_gid(this, el)?);
                    }
                    Some(gids)
                }
                fn scan_entry_push_stmts(
                    this: &mut BodyChecker<'_>,
                    map_gid: GenericTypeId,
                    name: &str,
                    stmts: &[Stmt],
                    tail: Option<&Expr>,
                    default_nums: bool,
                ) -> Option<(TypeId, TypeId)> {
                    type PendingEntryTuple = (
                        String,
                        TypeId,
                        Vec<GenericTypeId>,
                        Vec<Option<TypeId>>,
                        Span,
                    );
                    let mark = this.hint_env.len();
                    let mut pending_entry: Option<(String, TypeId)> = None;
                    let mut pending_tuple: Option<PendingEntryTuple> = None;
                    let mut pending_single: Option<(String, TypeId, GenericTypeId, Span)> = None;
                    fn extract_single_coll_gid(
                        this: &BodyChecker<'_>,
                        arg: &Expr,
                    ) -> Option<GenericTypeId> {
                        let inner = match &arg.kind {
                            ExprKind::Closure { params, body, .. } if params.is_empty() => {
                                match &body.kind {
                                    ExprKind::Call { callee, args } if args.is_empty() => {
                                        callee.as_ref()
                                    }
                                    _ => return None,
                                }
                            }
                            _ => arg,
                        };
                        let ExprKind::Path {
                            segs,
                            parent_ty_args,
                            ty_args,
                        } = &inner.kind
                        else {
                            return None;
                        };
                        if !parent_ty_args.is_empty()
                            || !ty_args.is_empty()
                            || segs.len() < 2
                            || !matches!(segs.last().map(String::as_str), Some("new" | "default"))
                        {
                            return None;
                        }
                        let raw_gid = this
                            .sema
                            .resolve_generic_type_path(&segs[..segs.len() - 1], this.mod_id)?;
                        let gid = this.unwrap_generic_type_alias(raw_gid);
                        let gname = this.sema.generic_types[gid.0 as usize].name.as_str();
                        matches!(gname, "Vec" | "VecDeque" | "HashSet" | "BTreeSet")
                            .then_some(raw_gid)
                    }
                    fn find_single_coll_push(
                        this: &mut BodyChecker<'_>,
                        vname: &str,
                        e: &Expr,
                        default_nums: bool,
                    ) -> Option<TypeId> {
                        match &e.kind {
                            ExprKind::MethodCall {
                                receiver,
                                method,
                                args,
                                ..
                            } if matches!(
                                method.as_str(),
                                "push" | "push_back" | "push_front" | "insert"
                            ) && args.len() == 1
                                && is_var_path(receiver, vname) =>
                            {
                                this.quick_infer_expr_ty_ex(&args[0], default_nums)
                                    .filter(|&et| !this.sema.types.is_unsized(et))
                            }
                            ExprKind::If {
                                then_blk,
                                else_expr,
                                ..
                            }
                            | ExprKind::IfLet {
                                then_blk,
                                else_expr,
                                ..
                            } => then_blk
                                .stmts
                                .iter()
                                .find_map(|s| match &s.kind {
                                    StmtKind::Expr { expr, .. } => {
                                        find_single_coll_push(this, vname, expr, default_nums)
                                    }
                                    _ => None,
                                })
                                .or_else(|| {
                                    then_blk.tail.as_deref().and_then(|t| {
                                        find_single_coll_push(this, vname, t, default_nums)
                                    })
                                })
                                .or_else(|| {
                                    else_expr.as_deref().and_then(|ee| {
                                        find_single_coll_push(this, vname, ee, default_nums)
                                    })
                                }),
                            ExprKind::Block { block, .. } => block
                                .stmts
                                .iter()
                                .find_map(|s| match &s.kind {
                                    StmtKind::Expr { expr, .. } => {
                                        find_single_coll_push(this, vname, expr, default_nums)
                                    }
                                    _ => None,
                                })
                                .or_else(|| {
                                    block.tail.as_deref().and_then(|t| {
                                        find_single_coll_push(this, vname, t, default_nums)
                                    })
                                }),
                            _ => None,
                        }
                    }
                    for st in stmts {
                        match &st.kind {
                            StmtKind::Let { pat, ty, init, .. } => {
                                if let Some(ie) = init
                                    && let Some(r) =
                                        scan_entry_push(this, map_gid, name, ie, default_nums)
                                {
                                    this.hint_env.truncate(mark);
                                    return Some(r);
                                }
                                if let Some(ie) = init
                                    && let PatKind::Ident {
                                        name: bname,
                                        subpat: None,
                                        ..
                                    } = &pat.kind
                                    && let ExprKind::MethodCall {
                                        receiver,
                                        method,
                                        args,
                                        ..
                                    } = &ie.kind
                                {
                                    if method == "entry"
                                        && args.len() == 1
                                        && is_var_path(receiver, name)
                                        && let Some(kt) =
                                            this.quick_infer_expr_ty_ex(&args[0], default_nums)
                                        && !this.sema.types.is_unsized(kt)
                                    {
                                        pending_entry = Some((bname.clone(), kt));
                                    } else if method == "or_insert_with"
                                        && args.len() == 1
                                        && let Some(gids) = extract_tuple_coll_gids(this, &args[0])
                                    {
                                        let kt_opt = pending_entry
                                            .as_ref()
                                            .and_then(|(en, kt)| {
                                                is_var_path(receiver, en).then_some(*kt)
                                            })
                                            .or_else(|| {
                                                if let ExprKind::MethodCall {
                                                    receiver: er,
                                                    method: em,
                                                    args: ea,
                                                    ..
                                                } = &receiver.kind
                                                    && em == "entry"
                                                    && ea.len() == 1
                                                    && is_var_path(er, name)
                                                {
                                                    this.quick_infer_expr_ty_ex(
                                                        &ea[0],
                                                        default_nums,
                                                    )
                                                    .filter(|&kt| !this.sema.types.is_unsized(kt))
                                                } else {
                                                    None
                                                }
                                            });
                                        if let Some(kt) = kt_opt {
                                            let slots = vec![None; gids.len()];
                                            pending_tuple =
                                                Some((bname.clone(), kt, gids, slots, ie.span));
                                        }
                                    } else if method == "or_insert_with"
                                        && args.len() == 1
                                        && let Some(cgid) = extract_single_coll_gid(this, &args[0])
                                    {
                                        let kt_opt = pending_entry
                                            .as_ref()
                                            .and_then(|(en, kt)| {
                                                is_var_path(receiver, en).then_some(*kt)
                                            })
                                            .or_else(|| {
                                                if let ExprKind::MethodCall {
                                                    receiver: er,
                                                    method: em,
                                                    args: ea,
                                                    ..
                                                } = &receiver.kind
                                                    && em == "entry"
                                                    && ea.len() == 1
                                                    && is_var_path(er, name)
                                                {
                                                    this.quick_infer_expr_ty_ex(
                                                        &ea[0],
                                                        default_nums,
                                                    )
                                                    .filter(|&kt| !this.sema.types.is_unsized(kt))
                                                } else {
                                                    None
                                                }
                                            });
                                        if let Some(kt) = kt_opt {
                                            pending_single =
                                                Some((bname.clone(), kt, cgid, ie.span));
                                        }
                                    }
                                }
                                if let Some(bty) = ty
                                    .as_ref()
                                    .filter(|t| !type_expr_has_infer(t))
                                    .and_then(|t| {
                                        this.sema.resolve_type(t, this.mod_id, this.self_ty).ok()
                                    })
                                    .or_else(|| {
                                        init.as_ref().and_then(|ie| {
                                            this.quick_infer_expr_ty_ex(ie, default_nums)
                                        })
                                    })
                                {
                                    this.push_pat_hint_bindings(pat, bty, name);
                                }
                            }
                            StmtKind::Expr { expr, .. } => {
                                if let Some((ref vname, kt, cgid, espan)) = pending_single
                                    && let Some(et) =
                                        find_single_coll_push(this, vname, expr, default_nums)
                                    && let Some(ct) =
                                        this.instantiate_collect_container(cgid, et, espan)
                                {
                                    this.hint_env.truncate(mark);
                                    return Some((kt, ct));
                                }
                                if let Some((ref vname, kt, ref gids, ref mut slots, espan)) =
                                    pending_tuple
                                    && let ExprKind::MethodCall {
                                        receiver,
                                        method,
                                        args,
                                        ..
                                    } = &expr.kind
                                    && matches!(method.as_str(), "insert" | "push")
                                    && args.len() == 1
                                    && let ExprKind::Field {
                                        base,
                                        field: FieldName::Index(fidx),
                                    } = &receiver.kind
                                    && is_var_path(base, vname)
                                    && (*fidx as usize) < slots.len()
                                    && slots[*fidx as usize].is_none()
                                    && let Some(et) =
                                        this.quick_infer_expr_ty_ex(&args[0], default_nums)
                                    && !this.sema.types.is_unsized(et)
                                {
                                    slots[*fidx as usize] = Some(et);
                                    if slots.iter().all(Option::is_some) {
                                        let mut coll_tys = Vec::with_capacity(gids.len());
                                        let mut all_ok = true;
                                        for (&cgid, et_opt) in gids.iter().zip(slots.iter()) {
                                            if let Some(ct) = this.instantiate_collect_container(
                                                cgid,
                                                et_opt.unwrap(),
                                                espan,
                                            ) {
                                                coll_tys.push(ct);
                                            } else {
                                                all_ok = false;
                                                break;
                                            }
                                        }
                                        if all_ok {
                                            let tup_ty = this.sema.types.intern_tuple(coll_tys);
                                            this.hint_env.truncate(mark);
                                            return Some((kt, tup_ty));
                                        }
                                    }
                                }
                                if let Some(r) =
                                    scan_entry_push(this, map_gid, name, expr, default_nums)
                                {
                                    this.hint_env.truncate(mark);
                                    return Some(r);
                                }
                            }
                            _ => {}
                        }
                    }
                    let r = tail.and_then(|t| {
                        if let Some((ref vname, kt, cgid, espan)) = pending_single
                            && let Some(et) = find_single_coll_push(this, vname, t, default_nums)
                            && let Some(ct) = this.instantiate_collect_container(cgid, et, espan)
                        {
                            return Some((kt, ct));
                        }
                        scan_entry_push(this, map_gid, name, t, default_nums)
                    });
                    this.hint_env.truncate(mark);
                    r
                }
                scan_entry_push_stmts(self, gid, name, rem_stmts, tail, default_nums)
            })
            .or_else(|| {
                // `map.entry(k).or_insert(0)` where value is an untyped int literal
                // and `map[k]` is later used in a typed int context (e.g. `if c { map[k] - 1 } else { u64_val }`).
                if default_nums {
                    return None;
                }
                fn find_entry_untyped_int_key(
                    this: &mut BodyChecker<'_>,
                    name: &str,
                    e: &Expr,
                ) -> Option<TypeId> {
                    match &e.kind {
                        ExprKind::MethodCall {
                            receiver,
                            method,
                            args,
                            ..
                        } => {
                            if method == "or_insert"
                                && args.len() == 1
                                && is_untyped_int_expr(&args[0])
                                && let ExprKind::MethodCall {
                                    receiver: er,
                                    method: em,
                                    args: ea,
                                    ..
                                } = &receiver.kind
                                && em == "entry"
                                && ea.len() == 1
                                && is_var_path(er, name)
                                && let Some(kt) = this.quick_infer_expr_ty_ex(&ea[0], false)
                                && !this.sema.types.is_unsized(kt)
                            {
                                return Some(kt);
                            }
                            find_entry_untyped_int_key(this, name, receiver).or_else(|| {
                                args.iter()
                                    .find_map(|a| find_entry_untyped_int_key(this, name, a))
                            })
                        }
                        ExprKind::Unary { expr: sub, .. } | ExprKind::Try(sub) => {
                            find_entry_untyped_int_key(this, name, sub)
                        }
                        ExprKind::CompoundAssign { lhs, rhs, .. }
                        | ExprKind::Assign { lhs, rhs }
                        | ExprKind::Binary { lhs, rhs, .. } => {
                            find_entry_untyped_int_key(this, name, lhs)
                                .or_else(|| find_entry_untyped_int_key(this, name, rhs))
                        }
                        ExprKind::Block { block, .. }
                        | ExprKind::Loop { body: block, .. }
                        | ExprKind::While { body: block, .. }
                        | ExprKind::WhileLet { body: block, .. } => {
                            find_key_stmts(this, name, &block.stmts, block.tail.as_deref())
                        }
                        ExprKind::For {
                            pat, iter, body, ..
                        } => {
                            let mark = this.hint_env.len();
                            if let Some(it) = this.infer_for_iter_elem_ty(iter, false) {
                                this.push_pat_hint_bindings(pat, it, name);
                            }
                            let r = find_key_stmts(this, name, &body.stmts, body.tail.as_deref());
                            this.hint_env.truncate(mark);
                            r
                        }
                        ExprKind::If {
                            then_blk,
                            else_expr,
                            ..
                        }
                        | ExprKind::IfLet {
                            then_blk,
                            else_expr,
                            ..
                        } => find_key_stmts(this, name, &then_blk.stmts, then_blk.tail.as_deref())
                            .or_else(|| {
                                else_expr
                                    .as_deref()
                                    .and_then(|ee| find_entry_untyped_int_key(this, name, ee))
                            }),
                        _ => None,
                    }
                }
                fn find_key_stmts(
                    this: &mut BodyChecker<'_>,
                    name: &str,
                    stmts: &[Stmt],
                    tail: Option<&Expr>,
                ) -> Option<TypeId> {
                    for st in stmts {
                        match &st.kind {
                            StmtKind::Expr { expr, .. } => {
                                if let Some(k) = find_entry_untyped_int_key(this, name, expr) {
                                    return Some(k);
                                }
                            }
                            StmtKind::Let { init: Some(ie), .. } => {
                                if let Some(k) = find_entry_untyped_int_key(this, name, ie) {
                                    return Some(k);
                                }
                            }
                            _ => {}
                        }
                    }
                    tail.and_then(|t| find_entry_untyped_int_key(this, name, t))
                }
                fn expr_indexes_var(e: &Expr, name: &str) -> bool {
                    match &e.kind {
                        ExprKind::Index { base, .. } => is_var_path(base, name),
                        ExprKind::Binary { lhs, rhs, .. } => {
                            expr_indexes_var(lhs, name) || expr_indexes_var(rhs, name)
                        }
                        ExprKind::Unary { expr: sub, .. } => expr_indexes_var(sub, name),
                        ExprKind::Block { block, .. } => block
                            .tail
                            .as_deref()
                            .is_some_and(|t| expr_indexes_var(t, name)),
                        _ => false,
                    }
                }
                fn find_indexed_int_val(
                    this: &mut BodyChecker<'_>,
                    name: &str,
                    e: &Expr,
                ) -> Option<TypeId> {
                    match &e.kind {
                        ExprKind::If {
                            then_blk,
                            else_expr: Some(ee),
                            ..
                        }
                        | ExprKind::IfLet {
                            then_blk,
                            else_expr: Some(ee),
                            ..
                        } => {
                            if then_blk
                                .tail
                                .as_deref()
                                .is_some_and(|t| expr_indexes_var(t, name))
                                && !expr_indexes_var(ee, name)
                                && let Some(vt) = this.quick_infer_expr_ty_ex(ee, false)
                                && this.sema.types.is_int(vt)
                            {
                                return Some(vt);
                            }
                            if expr_indexes_var(ee, name)
                                && let Some(tt) = then_blk.tail.as_deref()
                                && !expr_indexes_var(tt, name)
                                && let Some(vt) = this.quick_infer_expr_ty_ex(tt, false)
                                && this.sema.types.is_int(vt)
                            {
                                return Some(vt);
                            }
                            find_val_stmts(this, name, &then_blk.stmts, then_blk.tail.as_deref())
                                .or_else(|| find_indexed_int_val(this, name, ee))
                        }
                        ExprKind::Block { block, .. }
                        | ExprKind::Loop { body: block, .. }
                        | ExprKind::While { body: block, .. }
                        | ExprKind::WhileLet { body: block, .. } => {
                            find_val_stmts(this, name, &block.stmts, block.tail.as_deref())
                        }
                        ExprKind::For {
                            pat, iter, body, ..
                        } => {
                            let mark = this.hint_env.len();
                            if let Some(it) = this.infer_for_iter_elem_ty(iter, false) {
                                this.push_pat_hint_bindings(pat, it, name);
                            }
                            let r = find_val_stmts(this, name, &body.stmts, body.tail.as_deref());
                            this.hint_env.truncate(mark);
                            r
                        }
                        _ => None,
                    }
                }
                fn find_val_stmts(
                    this: &mut BodyChecker<'_>,
                    name: &str,
                    stmts: &[Stmt],
                    tail: Option<&Expr>,
                ) -> Option<TypeId> {
                    for st in stmts {
                        match &st.kind {
                            StmtKind::Expr { expr, .. } => {
                                if let Some(v) = find_indexed_int_val(this, name, expr) {
                                    return Some(v);
                                }
                            }
                            StmtKind::Let { init: Some(ie), .. } => {
                                if let Some(v) = find_indexed_int_val(this, name, ie) {
                                    return Some(v);
                                }
                            }
                            _ => {}
                        }
                    }
                    tail.and_then(|t| find_indexed_int_val(this, name, t))
                }
                let kt = find_key_stmts(self, name, rem_stmts, tail)?;
                let vt = self
                    .hint_partial_val_ty
                    .or_else(|| find_val_stmts(self, name, rem_stmts, tail))?;
                Some((kt, vt))
            })
            .or_else(|| {
                // Infer `(K, V)` from `for (k, v) in map` (combined with partial
                // `insert(k_expr, v_expr)` args when one side is e.g. `x.into()`).
                fn scan_for_map_kv(
                    this: &mut BodyChecker<'_>,
                    name: &str,
                    stmts: &[Stmt],
                    tail: Option<&Expr>,
                    k_out: &mut Option<TypeId>,
                    v_out: &mut Option<TypeId>,
                ) {
                    fn visit_expr(
                        this: &mut BodyChecker<'_>,
                        name: &str,
                        e: &Expr,
                        k_out: &mut Option<TypeId>,
                        v_out: &mut Option<TypeId>,
                    ) {
                        if k_out.is_some() && v_out.is_some() {
                            return;
                        }
                        match &e.kind {
                            ExprKind::For {
                                pat, iter, body, ..
                            } => {
                                let iter_is_map = is_var_path(iter, name)
                                    || matches!(
                                        &iter.kind,
                                        ExprKind::MethodCall { receiver, method, args, .. }
                                            if method == "into_iter"
                                                && args.is_empty()
                                                && is_var_path(receiver, name)
                                    );
                                if iter_is_map
                                    && let PatKind::Tuple { elems, .. } = &pat.kind
                                    && elems.len() == 2
                                {
                                    if k_out.is_none()
                                        && let PatKind::Ident {
                                            name: kn,
                                            subpat: None,
                                            ..
                                        } = &elems[0].kind
                                    {
                                        let prev_tgid = this.hint_target_gid.take();
                                        *k_out = this
                                            .scan_stmts_for_var_hint(
                                                kn,
                                                &body.stmts,
                                                body.tail.as_deref(),
                                                None,
                                            )
                                            .filter(|&t| !this.sema.types.is_unsized(t));
                                        this.hint_target_gid = prev_tgid;
                                    }
                                    if v_out.is_none()
                                        && let PatKind::Ident {
                                            name: vn,
                                            subpat: None,
                                            ..
                                        } = &elems[1].kind
                                    {
                                        let prev_tgid = this.hint_target_gid.take();
                                        *v_out = this
                                            .scan_stmts_for_var_hint(
                                                vn,
                                                &body.stmts,
                                                body.tail.as_deref(),
                                                None,
                                            )
                                            .filter(|&t| !this.sema.types.is_unsized(t));
                                        this.hint_target_gid = prev_tgid;
                                    }
                                } else if !pat_binds_name(pat, name) {
                                    scan_for_map_kv(
                                        this,
                                        name,
                                        &body.stmts,
                                        body.tail.as_deref(),
                                        k_out,
                                        v_out,
                                    );
                                }
                            }
                            ExprKind::Block { block, .. }
                            | ExprKind::Loop { body: block, .. }
                            | ExprKind::While { body: block, .. }
                            | ExprKind::WhileLet { body: block, .. } => {
                                scan_for_map_kv(
                                    this,
                                    name,
                                    &block.stmts,
                                    block.tail.as_deref(),
                                    k_out,
                                    v_out,
                                );
                            }
                            ExprKind::If {
                                then_blk,
                                else_expr,
                                ..
                            }
                            | ExprKind::IfLet {
                                then_blk,
                                else_expr,
                                ..
                            } => {
                                scan_for_map_kv(
                                    this,
                                    name,
                                    &then_blk.stmts,
                                    then_blk.tail.as_deref(),
                                    k_out,
                                    v_out,
                                );
                                if let Some(ee) = else_expr {
                                    visit_expr(this, name, ee, k_out, v_out);
                                }
                            }
                            _ => {}
                        }
                    }
                    for st in stmts {
                        match &st.kind {
                            StmtKind::Expr { expr, .. } => {
                                visit_expr(this, name, expr, k_out, v_out);
                            }
                            StmtKind::Let { pat, init, .. } => {
                                if let Some(ie) = init {
                                    visit_expr(this, name, ie, k_out, v_out);
                                }
                                if pat_binds_name(pat, name) {
                                    return;
                                }
                            }
                            _ => {}
                        }
                        if k_out.is_some() && v_out.is_some() {
                            return;
                        }
                    }
                    if let Some(t) = tail {
                        visit_expr(this, name, t, k_out, v_out);
                    }
                }
                let mut k_ty = self.scan_stmts_for_single_method_arg(
                    name,
                    "insert",
                    2,
                    0,
                    rem_stmts,
                    tail,
                    default_nums,
                );
                let mut v_ty = self.scan_stmts_for_single_method_arg(
                    name,
                    "insert",
                    2,
                    1,
                    rem_stmts,
                    tail,
                    default_nums,
                );
                if k_ty.is_none() || v_ty.is_none() {
                    scan_for_map_kv(self, name, rem_stmts, tail, &mut k_ty, &mut v_ty);
                }
                if let Some(kt) = k_ty
                    && v_ty.is_none()
                {
                    // `map.insert(k, Coll::default())` paired with
                    // `map.get_mut(...).unwrap().insert(elem)` / `.push(elem)`.
                    fn find_insert_val_ctor(
                        this: &mut BodyChecker<'_>,
                        var: &str,
                        e: &Expr,
                    ) -> Option<GenericTypeId> {
                        match &e.kind {
                            ExprKind::MethodCall {
                                receiver,
                                method,
                                args,
                                ..
                            } => {
                                if method == "insert"
                                    && args.len() == 2
                                    && is_var_path(receiver, var)
                                    && let Some(cgid) = this.extract_unannotated_ctor_gid(&args[1])
                                {
                                    return Some(cgid);
                                }
                                find_insert_val_ctor(this, var, receiver).or_else(|| {
                                    args.iter().find_map(|a| find_insert_val_ctor(this, var, a))
                                })
                            }
                            ExprKind::Block { block: b, .. }
                            | ExprKind::Loop { body: b, .. }
                            | ExprKind::While { body: b, .. }
                            | ExprKind::WhileLet { body: b, .. }
                            | ExprKind::For { body: b, .. } => {
                                find_insert_val_ctor_stmts(this, var, &b.stmts, b.tail.as_deref())
                            }
                            ExprKind::If {
                                then_blk,
                                else_expr,
                                ..
                            }
                            | ExprKind::IfLet {
                                then_blk,
                                else_expr,
                                ..
                            } => find_insert_val_ctor_stmts(
                                this,
                                var,
                                &then_blk.stmts,
                                then_blk.tail.as_deref(),
                            )
                            .or_else(|| {
                                else_expr
                                    .as_deref()
                                    .and_then(|el| find_insert_val_ctor(this, var, el))
                            }),
                            ExprKind::Match { arms, .. } => arms
                                .iter()
                                .find_map(|a| find_insert_val_ctor(this, var, &a.body)),
                            _ => None,
                        }
                    }
                    fn find_insert_val_ctor_stmts(
                        this: &mut BodyChecker<'_>,
                        var: &str,
                        stmts: &[Stmt],
                        tail: Option<&Expr>,
                    ) -> Option<GenericTypeId> {
                        for st in stmts {
                            match &st.kind {
                                StmtKind::Expr { expr, .. } => {
                                    if let Some(g) = find_insert_val_ctor(this, var, expr) {
                                        return Some(g);
                                    }
                                }
                                StmtKind::Let {
                                    pat,
                                    init: Some(ie),
                                    ..
                                } => {
                                    if let Some(g) = find_insert_val_ctor(this, var, ie) {
                                        return Some(g);
                                    }
                                    if pat_binds_name(pat, var) {
                                        return None;
                                    }
                                }
                                StmtKind::Let { pat, .. } if pat_binds_name(pat, var) => {
                                    return None;
                                }
                                _ => {}
                            }
                        }
                        tail.and_then(|t| find_insert_val_ctor(this, var, t))
                    }
                    fn find_get_mut_elem_ty(
                        this: &mut BodyChecker<'_>,
                        var: &str,
                        e: &Expr,
                        default_nums: bool,
                    ) -> Option<TypeId> {
                        match &e.kind {
                            ExprKind::MethodCall {
                                receiver,
                                method,
                                args,
                                ..
                            } => {
                                if matches!(method.as_str(), "insert" | "push")
                                    && args.len() == 1
                                    && let ExprKind::MethodCall {
                                        receiver: ur,
                                        method: um,
                                        ..
                                    } = &receiver.kind
                                    && matches!(um.as_str(), "unwrap" | "expect")
                                    && let ExprKind::MethodCall {
                                        receiver: gr,
                                        method: gm,
                                        ..
                                    } = &ur.kind
                                    && gm == "get_mut"
                                    && is_var_path(gr, var)
                                    && let Some(et) =
                                        this.quick_infer_expr_ty_ex(&args[0], default_nums)
                                    && !this.sema.types.is_unsized(et)
                                {
                                    return Some(et);
                                }
                                find_get_mut_elem_ty(this, var, receiver, default_nums).or_else(
                                    || {
                                        args.iter().find_map(|a| {
                                            find_get_mut_elem_ty(this, var, a, default_nums)
                                        })
                                    },
                                )
                            }
                            ExprKind::For {
                                pat, iter, body, ..
                            } => {
                                let mark = this.hint_env.len();
                                if let Some(it) = this.infer_for_iter_elem_ty(iter, default_nums) {
                                    this.push_pat_hint_bindings(pat, it, var);
                                } else {
                                    this.push_pat_shadow_none(pat, var);
                                }
                                let r = find_get_mut_elem_ty_stmts(
                                    this,
                                    var,
                                    &body.stmts,
                                    body.tail.as_deref(),
                                    default_nums,
                                );
                                this.hint_env.truncate(mark);
                                r
                            }
                            ExprKind::IfLet {
                                pat,
                                scrutinee,
                                then_blk,
                                else_expr,
                            } => {
                                let mark = this.hint_env.len();
                                if let Some(st) =
                                    this.quick_infer_expr_ty_ex(scrutinee, default_nums)
                                {
                                    this.push_pat_hint_bindings(pat, st, var);
                                } else {
                                    this.push_pat_shadow_none(pat, var);
                                }
                                let r = find_get_mut_elem_ty_stmts(
                                    this,
                                    var,
                                    &then_blk.stmts,
                                    then_blk.tail.as_deref(),
                                    default_nums,
                                );
                                this.hint_env.truncate(mark);
                                r.or_else(|| {
                                    else_expr.as_deref().and_then(|el| {
                                        find_get_mut_elem_ty(this, var, el, default_nums)
                                    })
                                })
                            }
                            ExprKind::If {
                                then_blk,
                                else_expr,
                                ..
                            } => find_get_mut_elem_ty_stmts(
                                this,
                                var,
                                &then_blk.stmts,
                                then_blk.tail.as_deref(),
                                default_nums,
                            )
                            .or_else(|| {
                                else_expr.as_deref().and_then(|el| {
                                    find_get_mut_elem_ty(this, var, el, default_nums)
                                })
                            }),
                            ExprKind::Block { block: b, .. }
                            | ExprKind::Loop { body: b, .. }
                            | ExprKind::While { body: b, .. }
                            | ExprKind::WhileLet { body: b, .. } => find_get_mut_elem_ty_stmts(
                                this,
                                var,
                                &b.stmts,
                                b.tail.as_deref(),
                                default_nums,
                            ),
                            ExprKind::Match { arms, .. } => arms.iter().find_map(|a| {
                                find_get_mut_elem_ty(this, var, &a.body, default_nums)
                            }),
                            ExprKind::Try(i) | ExprKind::Unary { expr: i, .. } => {
                                find_get_mut_elem_ty(this, var, i, default_nums)
                            }
                            _ => None,
                        }
                    }
                    fn find_get_mut_elem_ty_stmts(
                        this: &mut BodyChecker<'_>,
                        var: &str,
                        stmts: &[Stmt],
                        tail: Option<&Expr>,
                        default_nums: bool,
                    ) -> Option<TypeId> {
                        let mark = this.hint_env.len();
                        let mut out = None;
                        for st in stmts {
                            match &st.kind {
                                StmtKind::Expr { expr, .. } => {
                                    if let Some(et) =
                                        find_get_mut_elem_ty(this, var, expr, default_nums)
                                    {
                                        out = Some(et);
                                        break;
                                    }
                                }
                                StmtKind::Let { pat, ty, init, .. } => {
                                    if let Some(ie) = init
                                        && let Some(et) =
                                            find_get_mut_elem_ty(this, var, ie, default_nums)
                                    {
                                        out = Some(et);
                                        break;
                                    }
                                    if pat_binds_name(pat, var) {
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
                                            init.as_ref().and_then(|ie| {
                                                this.quick_infer_expr_ty_ex(ie, default_nums)
                                            })
                                        });
                                    if let Some(bt) = bty {
                                        this.push_pat_hint_bindings(pat, bt, var);
                                    } else {
                                        this.push_pat_shadow_none(pat, var);
                                    }
                                }
                                _ => {}
                            }
                        }
                        if out.is_none()
                            && let Some(t) = tail
                        {
                            out = find_get_mut_elem_ty(this, var, t, default_nums);
                        }
                        this.hint_env.truncate(mark);
                        out
                    }
                    if let Some(val_ctor_gid) =
                        find_insert_val_ctor_stmts(self, name, rem_stmts, tail)
                        && let Some(elem_ty) =
                            find_get_mut_elem_ty_stmts(self, name, rem_stmts, tail, default_nums)
                        && let Some(coll_ty) =
                            self.instantiate_collect_container(val_ctor_gid, elem_ty, init.span)
                    {
                        return Some((kt, coll_ty));
                    }
                }
                if k_ty.is_none() || v_ty.is_none() {
                    fn scan_get_if_let(
                        this: &mut BodyChecker<'_>,
                        var: &str,
                        e: &Expr,
                        default_nums: bool,
                        k_ty: &mut Option<TypeId>,
                        v_ty: &mut Option<TypeId>,
                    ) {
                        if k_ty.is_some() && v_ty.is_some() {
                            return;
                        }
                        match &e.kind {
                            ExprKind::IfLet {
                                pat,
                                scrutinee,
                                then_blk,
                                else_expr,
                            } => {
                                if let ExprKind::MethodCall {
                                    receiver,
                                    method,
                                    args,
                                    ..
                                } = &scrutinee.kind
                                    && matches!(method.as_str(), "get" | "get_mut" | "remove")
                                    && args.len() == 1
                                    && is_var_path(receiver, var)
                                {
                                    if k_ty.is_none() {
                                        let raw_k = match &args[0].kind {
                                            ExprKind::Unary {
                                                op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                                expr,
                                            } => expr.as_ref(),
                                            _ => &args[0],
                                        };
                                        if let Some(kt) = this
                                            .quick_infer_expr_ty_ex(raw_k, default_nums)
                                            .map(|t| this.sema.types.deref_inner(t).unwrap_or(t))
                                            .filter(|&t| !this.sema.types.is_unsized(t))
                                        {
                                            *k_ty = Some(kt);
                                        }
                                    }
                                    if v_ty.is_none()
                                        && let PatKind::TupleStruct { path, elems, .. } = &pat.kind
                                        && path.last().map(String::as_str) == Some("Some")
                                        && elems.len() == 1
                                        && let PatKind::Ident {
                                            name: vname,
                                            subpat: None,
                                            ..
                                        } = &elems[0].kind
                                        && let Some(vt) = this
                                            .scan_stmts_for_var_hint(
                                                vname,
                                                &then_blk.stmts,
                                                then_blk.tail.as_deref(),
                                                None,
                                            )
                                            .map(|t| {
                                                if matches!(method.as_str(), "get" | "get_mut") {
                                                    this.sema.types.deref_inner(t).unwrap_or(t)
                                                } else {
                                                    t
                                                }
                                            })
                                            .filter(|&t| !this.sema.types.is_unsized(t))
                                    {
                                        *v_ty = Some(vt);
                                    }
                                }
                                let mark = this.hint_env.len();
                                if let Some(st) =
                                    this.quick_infer_expr_ty_ex(scrutinee, default_nums)
                                {
                                    this.push_pat_hint_bindings(pat, st, var);
                                } else {
                                    this.push_pat_shadow_none(pat, var);
                                }
                                scan_get_if_let_stmts(
                                    this,
                                    var,
                                    &then_blk.stmts,
                                    then_blk.tail.as_deref(),
                                    default_nums,
                                    k_ty,
                                    v_ty,
                                );
                                this.hint_env.truncate(mark);
                                if let Some(el) = else_expr {
                                    scan_get_if_let(this, var, el, default_nums, k_ty, v_ty);
                                }
                            }
                            ExprKind::MethodCall {
                                receiver,
                                method,
                                args,
                                ..
                            } => {
                                scan_get_if_let(this, var, receiver, default_nums, k_ty, v_ty);
                                let iter_elem = matches!(
                                    method.as_str(),
                                    "map"
                                        | "for_each"
                                        | "filter"
                                        | "filter_map"
                                        | "flat_map"
                                        | "any"
                                        | "all"
                                        | "find"
                                        | "find_map"
                                )
                                .then(|| this.infer_for_iter_elem_ty(receiver, default_nums))
                                .flatten();
                                for a in args {
                                    if let ExprKind::Closure { params, body, .. } = &a.kind {
                                        let mark = this.hint_env.len();
                                        if params.len() == 1
                                            && let Some(it) = iter_elem
                                        {
                                            this.push_pat_hint_bindings(&params[0].pat, it, var);
                                        }
                                        scan_get_if_let(this, var, body, default_nums, k_ty, v_ty);
                                        this.hint_env.truncate(mark);
                                    } else {
                                        scan_get_if_let(this, var, a, default_nums, k_ty, v_ty);
                                    }
                                }
                            }
                            ExprKind::Call { callee, args } => {
                                scan_get_if_let(this, var, callee, default_nums, k_ty, v_ty);
                                for a in args {
                                    scan_get_if_let(this, var, a, default_nums, k_ty, v_ty);
                                }
                            }
                            ExprKind::Block { block: b, .. }
                            | ExprKind::Loop { body: b, .. }
                            | ExprKind::While { body: b, .. }
                            | ExprKind::WhileLet { body: b, .. } => {
                                scan_get_if_let_stmts(
                                    this,
                                    var,
                                    &b.stmts,
                                    b.tail.as_deref(),
                                    default_nums,
                                    k_ty,
                                    v_ty,
                                );
                            }
                            ExprKind::For {
                                pat, iter, body, ..
                            } => {
                                let mark = this.hint_env.len();
                                if let Some(it) = this.infer_for_iter_elem_ty(iter, default_nums) {
                                    this.push_pat_hint_bindings(pat, it, var);
                                }
                                scan_get_if_let_stmts(
                                    this,
                                    var,
                                    &body.stmts,
                                    body.tail.as_deref(),
                                    default_nums,
                                    k_ty,
                                    v_ty,
                                );
                                this.hint_env.truncate(mark);
                            }
                            ExprKind::If {
                                then_blk,
                                else_expr,
                                ..
                            } => {
                                scan_get_if_let_stmts(
                                    this,
                                    var,
                                    &then_blk.stmts,
                                    then_blk.tail.as_deref(),
                                    default_nums,
                                    k_ty,
                                    v_ty,
                                );
                                if let Some(el) = else_expr {
                                    scan_get_if_let(this, var, el, default_nums, k_ty, v_ty);
                                }
                            }
                            ExprKind::Match { arms, .. } => {
                                for arm in arms {
                                    scan_get_if_let(this, var, &arm.body, default_nums, k_ty, v_ty);
                                }
                            }
                            ExprKind::Closure { body, .. } => {
                                scan_get_if_let(this, var, body, default_nums, k_ty, v_ty);
                            }
                            _ => {}
                        }
                    }
                    fn scan_get_if_let_stmts(
                        this: &mut BodyChecker<'_>,
                        var: &str,
                        stmts: &[Stmt],
                        tail: Option<&Expr>,
                        default_nums: bool,
                        k_ty: &mut Option<TypeId>,
                        v_ty: &mut Option<TypeId>,
                    ) {
                        let mark = this.hint_env.len();
                        for st in stmts {
                            if k_ty.is_some() && v_ty.is_some() {
                                break;
                            }
                            match &st.kind {
                                StmtKind::Expr { expr, .. } => {
                                    scan_get_if_let(this, var, expr, default_nums, k_ty, v_ty);
                                }
                                StmtKind::Let { pat, ty, init, .. } => {
                                    if let Some(ie) = init {
                                        scan_get_if_let(this, var, ie, default_nums, k_ty, v_ty);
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
                                        this.push_pat_hint_bindings(pat, bt, var);
                                    } else {
                                        this.push_pat_shadow_none(pat, var);
                                    }
                                }
                                _ => {}
                            }
                        }
                        if (k_ty.is_none() || v_ty.is_none())
                            && let Some(t) = tail
                        {
                            scan_get_if_let(this, var, t, default_nums, k_ty, v_ty);
                        }
                        this.hint_env.truncate(mark);
                    }
                    scan_get_if_let_stmts(
                        self,
                        name,
                        rem_stmts,
                        tail,
                        default_nums,
                        &mut k_ty,
                        &mut v_ty,
                    );
                }
                Some((k_ty?, v_ty?))
            })?;
        if raw_gid != gid
            && raw_arity == 2
            && let Ok(t) = self.sema.instantiate_generic_type_mono(
                raw_gid,
                vec![MonoArg::Type(kv.0), MonoArg::Type(kv.1)],
                init.span,
            )
        {
            return Some(t);
        }
        let mut margs = vec![MonoArg::Type(kv.0), MonoArg::Type(kv.1)];
        let g_params = self.sema.generic_types[gid.0 as usize].generics.clone();
        let g_mod = self.sema.generic_types[gid.0 as usize].mod_id;
        let explicit_hasher_ty = if matches!(ctor, "with_hasher" | "with_capacity_and_hasher")
            && let Some(harg) = call_args.last()
        {
            self.quick_infer_expr_ty_ex(harg, default_nums)
        } else {
            None
        };
        for (idx, gp) in g_params.iter().enumerate().skip(2) {
            let def_ty = if idx == 2 && explicit_hasher_ty.is_some() {
                explicit_hasher_ty
            } else {
                match gp {
                    GenericParam::Type {
                        default: Some(d), ..
                    } => self.sema.resolve_type(d, g_mod, None).ok(),
                    _ => None,
                }
                .or_else(|| {
                    if idx == 2 {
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
                })
            }?;
            margs.push(MonoArg::Type(def_ty));
        }
        self.sema
            .instantiate_generic_type_mono(gid, margs, init.span)
            .ok()
    }
}
