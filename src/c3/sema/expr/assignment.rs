//! Assignments, addressable operands, and mutations of indexed and sliced values.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::super::OperandContext;
use super::{
    Analyzer, AssignOp, BinaryOp, C3Builtin, CallArg, ConstId, ConstVal, Expr, ExprKind,
    OperatorKind, ScopeBinding, Span, TypeId, TypeKind, TypedExpr, TypedExprKind, TypedStmt,
    TypedStmtKind, UnaryOp, binary_op_to_kind, make_opt_fault_branch_expr, parse_swizzle,
};

impl Analyzer {
    fn with_operand<R>(
        &mut self,
        operand: OperandContext,
        check: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let saved = core::mem::replace(&mut self.operand, operand);
        let result = check(self);
        self.operand = saved;
        result
    }

    pub(super) fn check_value_expr(&mut self, e: &Expr, expected: Option<TypeId>) -> TypedExpr {
        self.with_operand(OperandContext::default(), |this| {
            this.check_expr(e, expected)
        })
    }

    pub(in crate::c3::sema) fn try_check_ct_inc_dec(
        &mut self,
        sub: &Expr,
        delta: i64,
        is_post: bool,
        expected: Option<TypeId>,
        span: Span,
    ) -> Option<TypedExpr> {
        match &sub.kind {
            ExprKind::Ident(name) if name.starts_with('$') => {
                let old_cv = self.ct_var_env.get(name).cloned()?;
                let explicit_ty = self.ct_var_types.get(name).copied();
                let ty = explicit_ty.unwrap_or_else(|| self.const_default_type(&old_cv));
                let op = if delta > 0 {
                    BinaryOp::Add
                } else {
                    BinaryOp::Sub
                };
                let new_cv = self.fold_binary(op, old_cv.clone(), ConstVal::Int(1), ty)?;
                self.ct_var_env.insert(name.clone(), new_cv.clone());
                let ret_cv = if is_post { old_cv } else { new_cv };
                Some(self.materialize_const_val(ret_cv, explicit_ty, expected, span))
            }
            ExprKind::Index { base, .. }
                if matches!(
                    &base.kind,
                    ExprKind::Ident(n) if n.starts_with('$') && self.ct_var_env.contains_key(n)
                ) =>
            {
                let op = if delta > 0 {
                    BinaryOp::Add
                } else {
                    BinaryOp::Sub
                };
                Some(
                    self.update_ct_element(sub, span, expected, is_post, |this, _, ty, old| {
                        let value = this.fold_binary(op, old, ConstVal::Int(1), ty)?;
                        Some((ty, value))
                    }),
                )
            }
            _ => None,
        }
    }

    pub(in crate::c3::sema) fn assign_ct_element(
        &mut self,
        op: AssignOp,
        lhs: &Expr,
        rhs: &Expr,
        span: Span,
    ) -> TypedExpr {
        self.update_ct_element(lhs, span, None, false, |this, elem, ty, old| {
            if op == AssignOp::Assign {
                return match elem {
                    Some(t) => this.checked_const(rhs, Some(t)),
                    None => this.eval_const_typed(rhs),
                };
            }
            let left = this.materialize_const_val(old, Some(ty), None, lhs.span);
            let right = this.check_value_expr(rhs, None);
            let mut out = this.check_compound_binary(op.binary(), left, right, span);
            if let Some(elem) = elem {
                out = this.coerce_expr(out, elem);
            }
            Some((out.ty, this.fold_const(&out)?))
        })
    }

    /// Resolve the slot once. The right operand can change another slot of
    /// the same sequence, so write through its current binding after folding.
    fn update_ct_element(
        &mut self,
        lhs: &Expr,
        span: Span,
        expected: Option<TypeId>,
        post: bool,
        update: impl FnOnce(&mut Self, Option<TypeId>, TypeId, ConstVal) -> Option<(TypeId, ConstVal)>,
    ) -> TypedExpr {
        let ExprKind::Index {
            base,
            index,
            from_end,
        } = &lhs.kind
        else {
            unreachable!()
        };
        let ExprKind::Ident(name) = &base.kind else {
            unreachable!()
        };
        let mark = self.errors.len();
        let result = (|| {
            let raw = self.eval_const_int(index)?;
            let elem = self.ct_var_types.get(name).and_then(|&t| self.elem_of(t));
            let byte_ty = elem.unwrap_or(TypeId::CHAR);
            let width = self.types.size_of(byte_ty).max(1) as usize;
            let len = match self.ct_var_env.get(name) {
                Some(ConstVal::List(items)) => items.len(),
                Some(ConstVal::String(b) | ConstVal::Bytes(b)) => b.len() / width,
                Some(_) => {
                    self.err(base.span, "Expected an indexable compile time value.");
                    return None;
                }
                None => {
                    self.err(base.span, "Expected a compile time variable.");
                    return None;
                }
            };
            let slot = self.ct_index(raw, *from_end, len, index.span)?;
            let old = match self.ct_var_env.get(name)? {
                ConstVal::List(items) => items[slot].clone(),
                ConstVal::String(b) | ConstVal::Bytes(b) => {
                    self.decode_const_elem(b, slot, byte_ty)?
                }
                _ => unreachable!(),
            };
            let (hint, old) = old.into_list_item();
            let old_ty = elem
                .or(hint)
                .unwrap_or_else(|| self.const_default_type(&old));
            let old = self.bytes_as_scalar(old, old_ty);
            let prior = post.then(|| (old_ty, old.clone()));
            let (ty, value) = update(self, elem, old_ty, old)?;
            if self.errors.len() != mark {
                return None;
            }
            match self.ct_var_env.get(name)? {
                ConstVal::List(_) => {
                    let stored = if elem.is_none() {
                        self.list_item(ty, value.clone())
                    } else {
                        value.clone()
                    };
                    let ConstVal::List(items) = self.ct_var_env.get_mut(name)? else {
                        unreachable!()
                    };
                    *items.get_mut(slot)? = stored;
                }
                ConstVal::String(_) | ConstVal::Bytes(_) => {
                    let data = self
                        .serialize_const_bytes(&value, byte_ty)
                        .filter(|b| b.len() == width)?;
                    let (ConstVal::String(bytes) | ConstVal::Bytes(bytes)) =
                        self.ct_var_env.get_mut(name)?
                    else {
                        unreachable!()
                    };
                    bytes
                        .get_mut(slot * width..(slot + 1) * width)?
                        .copy_from_slice(&data);
                }
                _ => return None,
            }
            Some(prior.unwrap_or((ty, value)))
        })();
        if let Some((ty, value)) = result {
            return self.materialize_const_val(value, Some(ty), expected, span);
        }
        if self.errors.len() == mark {
            self.err(lhs.span, "The argument must be a constant value.");
        }
        let ty = expected.unwrap_or(TypeId::INT);
        TypedExpr {
            kind: TypedExprKind::Const(self.zero_const(ty)),
            ty,
            span,
        }
    }

    fn check_compound_binary(
        &mut self,
        op: BinaryOp,
        lhs: TypedExpr,
        rhs: TypedExpr,
        span: Span,
    ) -> TypedExpr {
        // Unlike plain pointer addition, += requires an implicit conversion
        // to sz. Subtraction already requires that conversion for both forms.
        let rhs = if op == BinaryOp::Add && self.types.is_ptr(lhs.ty) && self.types.is_int(rhs.ty) {
            self.coerce_ptr_offset(rhs, true, span)
        } else {
            rhs
        };
        self.check_binary_typed(op, lhs, rhs, span)
    }

    pub(super) fn check_assign(
        &mut self,
        op: AssignOp,
        lhs: &Expr,
        rhs: &Expr,
        span: Span,
    ) -> TypedExpr {
        let operand = OperandContext {
            writing: op == AssignOp::Assign,
            ..self.operand
        };
        self.with_operand(operand, |this| this.check_assign_inner(op, lhs, rhs, span))
    }

    fn check_assign_inner(
        &mut self,
        op: AssignOp,
        lhs: &Expr,
        rhs: &Expr,
        span: Span,
    ) -> TypedExpr {
        let eval_lhs: Option<Expr> = if let ExprKind::CtEval(inner) = &lhs.kind {
            self.eval_const_str_name(inner)
                .filter(|s| !s.contains("::"))
                .map(|s| Expr {
                    kind: ExprKind::Ident(s),
                    span: lhs.span,
                })
        } else {
            None
        };
        let lhs = eval_lhs.as_ref().unwrap_or(lhs);
        let mut macro_bound_lhs: Option<TypedExpr> = None;
        let resolved_ct_lhs: Option<Expr> = if let ExprKind::Ident(name) = &lhs.kind
            && name.starts_with('#')
            && let Some(binding) = self
                .macro_expr_frames
                .last()
                .and_then(|f| f.get(name))
                .and_then(|o| o.as_ref())
                .cloned()
        {
            let target = self.with_macro_binding_context(&binding, |this| {
                if let ExprKind::CtEval(inner) = &binding.expr.kind
                    && let Some(s) = this
                        .eval_const_str_name(inner)
                        .filter(|s| !s.contains("::"))
                {
                    Expr {
                        kind: ExprKind::Ident(s),
                        span: binding.expr.span,
                    }
                } else {
                    binding.expr.clone()
                }
            });
            let target_is_ct = match &target.kind {
                ExprKind::Ident(n) => n.starts_with('$') && self.ct_var_env.contains_key(n),
                ExprKind::Index { base, .. } => {
                    matches!(&base.kind, ExprKind::Ident(n) if n.starts_with('$') && self.ct_var_env.contains_key(n))
                }
                _ => false,
            };
            if target_is_ct {
                Some(target)
            } else {
                macro_bound_lhs =
                    Some(self.with_macro_binding_context(&binding, |this| {
                        this.check_lvalue_expr(&target)
                    }));
                None
            }
        } else {
            None
        };
        let lhs = resolved_ct_lhs.as_ref().unwrap_or(lhs);
        if op == AssignOp::CtConcatEq {
            if let ExprKind::Ident(ref name) = lhs.kind
                && name.starts_with('$')
            {
                self.exec_ct_step(&Expr {
                    kind: ExprKind::Assign {
                        op,
                        lhs: Box::new(lhs.clone()),
                        rhs: Box::new(rhs.clone()),
                    },
                    span,
                });
                return self.check_ident(name, None, span);
            }
            self.err(
                span,
                "`+++=` can only be used on compile-time `$` variables",
            );
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(0)),
                ty: TypeId::INT,
                span,
            };
        }

        // Compile-time `$var = ...` or `$arr[$i] = ...` assignment inside macro / `$foreach` body.
        let is_ct_lhs = match &lhs.kind {
            ExprKind::Ident(n) => n.starts_with('$') && self.ct_var_env.contains_key(n),
            ExprKind::Index { base, .. } => {
                matches!(&base.kind, ExprKind::Ident(n) if n.starts_with('$') && self.ct_var_env.contains_key(n))
            }
            _ => false,
        };
        if is_ct_lhs {
            if matches!(lhs.kind, ExprKind::Index { .. }) {
                return self.assign_ct_element(op, lhs, rhs, span);
            }
            self.exec_ct_step(&Expr {
                kind: ExprKind::Assign {
                    op,
                    lhs: Box::new(lhs.clone()),
                    rhs: Box::new(rhs.clone()),
                },
                span,
            });
            return self.check_expr(lhs, None);
        }

        // Single-pass LHS evaluation: check `Field` / `FieldEval` / `Deref` / `Index` once,
        // handling optional-write errors, swizzles, and `@operator([]=)` / `@operator(&[])`.
        let mut prechecked_lhs: Option<TypedExpr> = macro_bound_lhs;
        if prechecked_lhs.is_none() {
            match &lhs.kind {
                ExprKind::Field { base, name } => {
                    let raw_base = self.check_lvalue_expr(base);
                    if self.types.is_optional(raw_base.ty) {
                        self.err(span, "You cannot assign to an optional value.");
                        let _ = self.check_value_expr(rhs, None);
                        return TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Int(0)),
                            ty: TypeId::INT,
                            span,
                        };
                    }
                    let mut bobj = raw_base.clone();
                    if let Some(elem) = self.types.ptr_elem(bobj.ty) {
                        bobj = TypedExpr {
                            kind: TypedExprKind::Deref(Box::new(bobj)),
                            ty: elem,
                            span,
                        };
                    }
                    if !self.types.is_vector(bobj.ty) {
                        for (inline_off, anc_ty) in self.types.inline_ancestors(bobj.ty) {
                            if self.types.is_vector(anc_ty) {
                                bobj = TypedExpr {
                                    kind: TypedExprKind::Field {
                                        base: Box::new(bobj),
                                        offset: inline_off,
                                        bitfield: None,
                                        member: None,
                                    },
                                    ty: anc_ty,
                                    span,
                                };
                                break;
                            }
                        }
                    }
                    if let Some((elem_ty, vlen)) = self.types.vector_info(bobj.ty)
                        && let Some(lanes) = parse_swizzle(name, vlen)
                        && lanes.len() > 1
                    {
                        return self
                            .check_swizzle_assign(op, bobj, elem_ty, name, lanes, rhs, span);
                    }
                    prechecked_lhs = Some(self.check_field_typed(raw_base, name, lhs.span));
                }
                ExprKind::FieldEval { .. }
                | ExprKind::Unary {
                    op: UnaryOp::Deref, ..
                } => match self.check_lvalue_for_mutation(lhs, span) {
                    Ok(checked) => prechecked_lhs = Some(checked),
                    Err(()) => {
                        let _ = self.check_value_expr(rhs, None);
                        return TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Int(0)),
                            ty: TypeId::INT,
                            span,
                        };
                    }
                },
                ExprKind::Index {
                    base,
                    index,
                    from_end,
                } => match self
                    .check_index_assign_target(op, base, index, *from_end, rhs, lhs.span, span)
                {
                    Ok(done) => return done,
                    Err(lval) => prechecked_lhs = Some(lval),
                },
                _ => {}
            }
        }
        // Reassigning a flow-unwrapped optional local (`x = ...`) targets the real `T?` slot.
        if op == AssignOp::Assign
            && let ExprKind::Ident(ref name) = lhs.kind
            && let Some((ScopeBinding::Local(lid), full_ty)) = self.lookup_scope(name)
            && self.unwrapped_opt_locals.contains_key(&lid)
        {
            let r = self.check_value_expr(rhs, Some(full_ty));
            if self.types.is_optional(r.ty) || r.ty == TypeId::FAULT {
                self.unwrapped_opt_locals.remove(&lid);
            }
            let r = self.coerce_expr(r, full_ty);
            return TypedExpr {
                kind: TypedExprKind::Assign {
                    lhs: Box::new(TypedExpr {
                        kind: TypedExprKind::Local(lid),
                        ty: full_ty,
                        span: lhs.span,
                    }),
                    rhs: Box::new(r),
                },
                ty: full_ty,
                span,
            };
        }
        // Slice copy / fill assignment: `a[2..3] = b[..]` or `a[5..7] = 5`.
        if op == AssignOp::Assign && matches!(lhs.kind, ExprKind::Slice { .. }) {
            let dst = self.check_expr(lhs, None);
            self.check_lvalue_write_allowed(&dst, span);
            if let Some(elem_ty) = self.types.slice_elem(dst.ty) {
                return self.with_operand(OperandContext::default(), |this| {
                    this.lower_slice_assign(dst, elem_ty, rhs, span)
                });
            }
        }
        let l = prechecked_lhs.unwrap_or_else(|| self.check_lvalue_expr(lhs));
        let err_before_mut = self.errors.len();
        self.check_lvalue_write_allowed(&l, span);
        if op != AssignOp::Assign {
            self.check_out_param_read(&l, span);
        }
        if self.errors.len() == err_before_mut && !self.is_mutable_lvalue(&l) {
            self.err(span, "cannot assign to non-lvalue or constant expression");
        }
        let lty = l.ty;
        if op == AssignOp::Assign {
            let r = self.check_value_expr(rhs, Some(lty));
            let r = self.coerce_expr(r, lty);
            return TypedExpr {
                kind: TypedExprKind::Assign {
                    lhs: Box::new(l),
                    rhs: Box::new(r),
                },
                ty: lty,
                span,
            };
        }
        let compound_op = match op {
            AssignOp::AddAssign => Some(OperatorKind::AddAssign),
            AssignOp::SubAssign => Some(OperatorKind::SubAssign),
            AssignOp::MulAssign => Some(OperatorKind::MulAssign),
            AssignOp::DivAssign => Some(OperatorKind::DivAssign),
            AssignOp::ModAssign => Some(OperatorKind::ModAssign),
            AssignOp::BitAndAssign => Some(OperatorKind::BitAndAssign),
            AssignOp::BitOrAssign => Some(OperatorKind::BitOrAssign),
            AssignOp::BitXorAssign => Some(OperatorKind::BitXorAssign),
            AssignOp::ShlAssign => Some(OperatorKind::ShlAssign),
            AssignOp::ShrAssign => Some(OperatorKind::ShrAssign),
            AssignOp::Assign | AssignOp::CtConcatEq => None,
        };
        if let Some(ck) = compound_op {
            let has_op = self.operators.contains_key(&(lty, ck))
                || self.macro_operators.contains_key(&(lty, ck, false));
            let r_exp = if has_op
                || (matches!(op, AssignOp::AddAssign | AssignOp::SubAssign)
                    && self.types.is_ptr(lty))
            {
                None
            } else if matches!(op, AssignOp::ShlAssign | AssignOp::ShrAssign) {
                // Shift counts keep their own type, except that a brace list
                // takes the vector type just as it does for `<<` and `>>`.
                let arg = self.vaarg_source(rhs);
                let counts = self.resolve_macro_expr_kind(arg.as_ref().unwrap_or(rhs));
                (self.types.is_vector(lty) && matches!(counts.kind, ExprKind::InitList(_)))
                    .then_some(lty)
            } else if matches!(op, AssignOp::AddAssign | AssignOp::SubAssign)
                && let Some((ve, vlen)) = self.types.vector_info(lty)
                && self.types.is_ptr(ve)
            {
                Some(self.types.make_vector(TypeId::ISZ, vlen))
            } else {
                Some(lty)
            };
            let r = self.check_expr(rhs, r_exp);
            if let Some(fid) = self.find_operator_matching(lty, ck, Some(r.ty), false) {
                return self.build_operator_call(fid, l, alloc::vec![r], span);
            }
            if let Some(entries) = self.macro_operators.get(&(lty, ck, false)).cloned() {
                for (mmod, munit, mdecl) in entries {
                    let ok_match = mdecl.params.get(1).is_some_and(|p1| {
                        self.resolve_macro_param_ty(&mmod, p1).is_none_or(|p1_ty| {
                            r.ty == p1_ty || self.can_implicitly_convert(r.ty, p1_ty)
                        })
                    });
                    if ok_match {
                        let rhs_arg = CallArg {
                            name: None,
                            name_expr: None,
                            is_splat: false,
                            value: rhs.clone(),
                            span: rhs.span,
                            text: String::new(),
                        };
                        return self.expand_macro_call(
                            (&mmod, munit),
                            &mdecl,
                            Some(l),
                            &[rhs_arg],
                            None,
                            None,
                            span,
                        );
                    }
                }
            }
            if matches!(
                self.types.get(self.types.unwrap_distinct(lty)).kind,
                TypeKind::Bitstruct(_)
            ) && !matches!(
                op,
                AssignOp::BitAndAssign | AssignOp::BitOrAssign | AssignOp::BitXorAssign
            ) {
                self.err(
                    span,
                    format!(
                        "compound assignment `{op:?}` is not valid on bitstruct `{}`",
                        self.types.type_name(lty)
                    ),
                );
            } else if matches!(
                self.types.get(self.types.unwrap_distinct(lty)).kind,
                TypeKind::Bitstruct(_)
            ) && self.types.unwrap_distinct(r.ty) != self.types.unwrap_distinct(lty)
            {
                self.err(
                    span,
                    format!(
                        "bitstruct compound assignment requires `{}` RHS, got `{}`",
                        self.types.type_name(lty),
                        self.types.type_name(r.ty)
                    ),
                );
            }
            let bin_op = op.binary();
            let (setup, l_once) = self.stabilize_lvalue(l, span);
            let mac_bin = if !self.types.is_optional(l_once.ty)
                && !self.types.is_optional(r.ty)
                && let Some(ok) = binary_op_to_kind(bin_op)
            {
                let mut hit = None;
                for sym in [false, true] {
                    if let Some(entries) = self.macro_operators.get(&(l_once.ty, ok, sym)).cloned()
                    {
                        for (mmod, munit, mdecl) in entries {
                            let ok_match = mdecl.params.get(1).is_some_and(|p1| {
                                self.resolve_macro_param_ty(&mmod, p1).is_none_or(|p1_ty| {
                                    r.ty == p1_ty || self.can_implicitly_convert(r.ty, p1_ty)
                                })
                            });
                            if ok_match {
                                hit = Some((mmod, munit, mdecl));
                                break;
                            }
                        }
                    }
                    if hit.is_some() {
                        break;
                    }
                }
                hit.map(|(mmod, munit, mdecl)| {
                    let rhs_arg = CallArg {
                        name: None,
                        name_expr: None,
                        is_splat: false,
                        value: rhs.clone(),
                        span: rhs.span,
                        text: String::new(),
                    };
                    self.expand_macro_call(
                        (&mmod, munit),
                        &mdecl,
                        Some(l_once.clone()),
                        &[rhs_arg],
                        None,
                        None,
                        span,
                    )
                })
            } else {
                None
            };
            let bin = if let Some(mb) = mac_bin {
                mb
            } else if l_once.ty == r.ty
                && matches!(self.types.get(lty).kind, TypeKind::Distinct { .. })
                && (self.types.is_int(lty) || self.types.is_float(lty))
                && binary_op_to_kind(bin_op).is_some_and(|ok| {
                    self.find_operator_matching(lty, ok, Some(r.ty), false)
                        .is_some_and(|fid| {
                            let op_ret = self.fn_sigs[fid.0 as usize].ret;
                            op_ret != lty && !self.can_implicitly_convert(op_ret, lty)
                        })
                })
            {
                TypedExpr {
                    kind: TypedExprKind::Binary {
                        op: bin_op,
                        lhs: Box::new(l_once.clone()),
                        rhs: Box::new(r),
                    },
                    ty: lty,
                    span,
                }
            } else {
                let r_adj = if !matches!(op, AssignOp::ShlAssign | AssignOp::ShrAssign)
                    && matches!(
                        self.types
                            .get(crate::c3::sema::validate_casts::unwrap_inline_numeric(
                                &self.types,
                                lty
                            ))
                            .kind,
                        TypeKind::Int { .. } | TypeKind::Float { .. }
                    )
                    && matches!(
                        self.types
                            .get(crate::c3::sema::validate_casts::unwrap_inline_numeric(
                                &self.types,
                                r.ty
                            ))
                            .kind,
                        TypeKind::Int { .. } | TypeKind::Float { .. }
                    ) {
                    self.coerce_expr(r, lty)
                } else {
                    r
                };
                self.check_compound_binary(bin_op, l_once.clone(), r_adj, span)
            };
            let coerced = self.coerce_expr(bin, lty);
            let assign = TypedExpr {
                kind: TypedExprKind::Assign {
                    lhs: Box::new(l_once),
                    rhs: Box::new(coerced),
                },
                ty: lty,
                span,
            };
            return if setup.is_empty() {
                assign
            } else {
                TypedExpr {
                    kind: TypedExprKind::BlockExpr {
                        stmts: setup,
                        value: Some(Box::new(assign)),
                    },
                    ty: lty,
                    span,
                }
            };
        }
        unreachable!()
    }

    /// Evaluate any side-effecting subexpressions in an lvalue address once,
    /// returning setup statements and a pure repeatable lvalue expression.
    pub(super) fn stabilize_lvalue(
        &mut self,
        lval: TypedExpr,
        span: Span,
    ) -> (Vec<TypedStmt>, TypedExpr) {
        match lval.kind {
            TypedExprKind::Local(_) | TypedExprKind::Global(_) => (Vec::new(), lval),
            TypedExprKind::OptionalVal(ref inner)
                if matches!(
                    inner.kind,
                    TypedExprKind::Local(_) | TypedExprKind::Global(_)
                ) =>
            {
                (Vec::new(), lval)
            }
            TypedExprKind::Field {
                base,
                offset,
                bitfield: Some(bf),
                member: _,
            } => {
                let (setup, base_once) = self.stabilize_lvalue(*base, span);
                (
                    setup,
                    TypedExpr {
                        kind: TypedExprKind::Field {
                            base: Box::new(base_once),
                            offset,
                            bitfield: Some(bf),
                            member: None,
                        },
                        ty: lval.ty,
                        span: lval.span,
                    },
                )
            }
            _ => {
                let lty = lval.ty;
                let pty = self.types.make_ptr(lty);
                let ptr_lid = self.alloc_local(String::from("__lval_ptr"), pty, false);
                let init = TypedStmt {
                    kind: TypedStmtKind::VarInit {
                        local: ptr_lid,
                        init: Some(TypedExpr {
                            kind: TypedExprKind::AddrOf(Box::new(lval)),
                            ty: pty,
                            span,
                        }),
                        zero_init: false,
                    },
                    span,
                };
                let deref = TypedExpr {
                    kind: TypedExprKind::Deref(Box::new(TypedExpr {
                        kind: TypedExprKind::Local(ptr_lid),
                        ty: pty,
                        span,
                    })),
                    ty: lty,
                    span,
                };
                (alloc::vec![init], deref)
            }
        }
    }

    pub(super) fn is_mutable_lvalue(&self, e: &TypedExpr) -> bool {
        match &e.kind {
            TypedExprKind::Local(lid) => !self.local_const_vals.contains_key(lid),
            TypedExprKind::Global(gid) => {
                !self.globals.get(gid.0 as usize).is_some_and(|g| g.is_const)
            }
            TypedExprKind::Deref(_) | TypedExprKind::Index { .. } => true,
            TypedExprKind::Field { base, .. } => self.is_mutable_lvalue(base),
            TypedExprKind::OptionalVal(v) | TypedExprKind::BlockExpr { value: Some(v), .. } => {
                self.is_mutable_lvalue(v)
            }
            _ => false,
        }
    }

    pub(super) fn prepare_operator_index(
        &mut self,
        obj: TypedExpr,
        idx: TypedExpr,
        from_end: bool,
        span: Span,
    ) -> (Vec<TypedStmt>, TypedExpr, TypedExpr) {
        if !from_end {
            let (setup, obj_once) = self.stabilize_lvalue(obj, span);
            return (setup, obj_once, idx);
        }
        let (setup, obj_once) = self.stabilize_lvalue(obj, span);
        if let Some(len_fid) = self.find_operator(obj_once.ty, OperatorKind::Len) {
            let len_call = self.build_operator_call(len_fid, obj_once.clone(), Vec::new(), span);
            let len_usz = self.cast_internal(len_call, TypeId::USZ);
            let idx_usz = self.coerce_index_expr(idx, TypeId::USZ, false);
            let sub = TypedExpr {
                kind: TypedExprKind::Binary {
                    op: BinaryOp::Sub,
                    lhs: Box::new(len_usz),
                    rhs: Box::new(idx_usz),
                },
                ty: TypeId::USZ,
                span,
            };
            (setup, obj_once, sub)
        } else {
            (setup, obj_once, idx)
        }
    }

    fn lower_slice_assign(
        &mut self,
        dst: TypedExpr,
        elem_ty: TypeId,
        rhs: &Expr,
        span: Span,
    ) -> TypedExpr {
        let dst_ty = dst.ty;
        let dst_lid = self.alloc_local(String::from("__sl_dst"), dst_ty, false);
        let dst_ref = TypedExpr {
            kind: TypedExprKind::Local(dst_lid),
            ty: dst_ty,
            span,
        };
        // C3 evaluates the RHS value/slice BEFORE evaluating the LHS slice expression.
        let mut stmts: Vec<TypedStmt> = Vec::new();
        let rhs_is_slice_expr = matches!(rhs.kind, ExprKind::Slice { .. });
        let elem_is_agg = matches!(
            self.types.get(self.types.unwrap_distinct(elem_ty)).kind,
            TypeKind::Struct(_)
                | TypeKind::Bitstruct(_)
                | TypeKind::Array { .. }
                | TypeKind::Vector { .. }
        );
        if matches!(&rhs.kind, ExprKind::InitList(es) if !es.is_empty()) && !elem_is_agg {
            self.err(
                rhs.span,
                "Cannot assign an initializer list to a slice. Maybe you wanted to do a slice copy?",
            );
            return dst;
        }
        let rhs_hint = match &rhs.kind {
            ExprKind::InitList(_) => Some(elem_ty),
            ExprKind::Slice { .. } => Some(dst_ty),
            _ => None,
        };
        let rv = self.check_expr(rhs, rhs_hint);
        self.check_out_param_read(&rv, rhs.span);
        let idx_lid = self.alloc_local(String::from("__sl_i"), TypeId::USZ, false);
        let idx_ref = TypedExpr {
            kind: TypedExprKind::Local(idx_lid),
            ty: TypeId::USZ,
            span,
        };
        let esz = self.types.size_of(elem_ty);
        let ptr_ty = self.types.make_ptr(elem_ty);
        let dst_ptr = TypedExpr {
            kind: TypedExprKind::SlicePtr(Box::new(dst_ref.clone())),
            ty: ptr_ty,
            span,
        };
        let dst_len = TypedExpr {
            kind: TypedExprKind::SliceLen(Box::new(dst_ref.clone())),
            ty: TypeId::USZ,
            span,
        };
        let dst_elem = TypedExpr {
            kind: TypedExprKind::Index {
                base: Box::new(dst_ptr.clone()),
                index: Box::new(idx_ref.clone()),
                elem_size: esz,
                bound: None,
            },
            ty: elem_ty,
            span,
        };

        let rhs_fills_elem_directly = self.types.underlying_repr(rv.ty)
            == self.types.underlying_repr(elem_ty)
            || (self.types.is_slice(elem_ty) && self.can_implicitly_convert(rv.ty, elem_ty));
        let src_elem_opt = if rhs_is_slice_expr && !rhs_fills_elem_directly {
            self.types
                .slice_elem(rv.ty)
                .or_else(|| self.types.array_info(rv.ty).map(|(e, _)| e))
                .or_else(|| self.types.vector_info(rv.ty).map(|(e, _)| e))
        } else {
            None
        };

        if let Some(src_elem) = src_elem_opt {
            let same_repr = self.types.underlying_repr(src_elem)
                == self.types.underlying_repr(elem_ty)
                && self.types.size_of(src_elem) == esz;
            if !same_repr && !self.can_implicitly_convert(src_elem, elem_ty) {
                self.err(
                    span,
                    format!(
                        "cannot assign `{}` to slice `{}`",
                        self.types.type_name(rv.ty),
                        self.types.type_name(dst_ty)
                    ),
                );
                return dst;
            }
            let src_slice_ty = self.types.make_slice(src_elem);
            let src_ptr_ty = self.types.make_ptr(src_elem);
            let src_esz = self.types.size_of(src_elem);
            let src_slice = if self.types.is_slice(rv.ty) {
                rv
            } else if let Some((_, n)) = self
                .types
                .array_info(rv.ty)
                .or_else(|| self.types.vector_info(rv.ty))
            {
                let tmp_lid = self.alloc_local(String::from("__sl_src_arr"), rv.ty, false);
                let rv_ty = rv.ty;
                stmts.push(TypedStmt {
                    kind: TypedStmtKind::VarInit {
                        local: tmp_lid,
                        init: Some(rv),
                        zero_init: false,
                    },
                    span,
                });
                TypedExpr {
                    kind: TypedExprKind::SliceMake {
                        ptr: Box::new(TypedExpr {
                            kind: TypedExprKind::AddrOf(Box::new(TypedExpr {
                                kind: TypedExprKind::Local(tmp_lid),
                                ty: rv_ty,
                                span,
                            })),
                            ty: src_ptr_ty,
                            span,
                        }),
                        len: Box::new(TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Uint(u128::from(n))),
                            ty: TypeId::USZ,
                            span,
                        }),
                    },
                    ty: src_slice_ty,
                    span,
                }
            } else {
                self.coerce_expr(rv, src_slice_ty)
            };
            let src_lid = self.alloc_local(String::from("__sl_src"), src_slice_ty, false);
            stmts.push(TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: src_lid,
                    init: Some(src_slice),
                    zero_init: false,
                },
                span,
            });
            // C3 evaluates RHS before LHS slice expression.
            stmts.push(TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: dst_lid,
                    init: Some(dst),
                    zero_init: false,
                },
                span,
            });
            let src_ref = TypedExpr {
                kind: TypedExprKind::Local(src_lid),
                ty: src_slice_ty,
                span,
            };
            let src_len = TypedExpr {
                kind: TypedExprKind::SliceLen(Box::new(src_ref.clone())),
                ty: TypeId::USZ,
                span,
            };
            if self.safe_mode_panic_enabled() {
                stmts.push(self.build_slice_copy_len_check(dst_len.clone(), src_len.clone(), span));
            }
            let limit = TypedExpr {
                kind: TypedExprKind::Ternary {
                    cond: Box::new(TypedExpr {
                        kind: TypedExprKind::Binary {
                            op: BinaryOp::Lt,
                            lhs: Box::new(dst_len.clone()),
                            rhs: Box::new(src_len.clone()),
                        },
                        ty: TypeId::BOOL,
                        span,
                    }),
                    then_expr: Box::new(dst_len),
                    else_expr: Box::new(src_len),
                },
                ty: TypeId::USZ,
                span,
            };
            let lim_lid = self.alloc_local(String::from("__sl_n"), TypeId::USZ, false);
            stmts.push(TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: lim_lid,
                    init: Some(limit),
                    zero_init: false,
                },
                span,
            });
            let lim_ref = TypedExpr {
                kind: TypedExprKind::Local(lim_lid),
                ty: TypeId::USZ,
                span,
            };
            if same_repr {
                // Overlap-safe byte copy (`arr[1..3] = arr[0..2]`): guard `n > 0` before memmove.
                let byte_len = TypedExpr {
                    kind: TypedExprKind::Binary {
                        op: BinaryOp::Mul,
                        lhs: Box::new(lim_ref.clone()),
                        rhs: Box::new(TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Uint(u128::from(esz))),
                            ty: TypeId::USZ,
                            span,
                        }),
                    },
                    ty: TypeId::USZ,
                    span,
                };
                let src_ptr = TypedExpr {
                    kind: TypedExprKind::SlicePtr(Box::new(src_ref)),
                    ty: src_ptr_ty,
                    span,
                };
                let mv = TypedExpr {
                    kind: TypedExprKind::Builtin {
                        kind: C3Builtin::Memmove,
                        args: alloc::vec![
                            self.coerce_expr(dst_ptr, TypeId::VOID_PTR),
                            self.coerce_expr(src_ptr, TypeId::VOID_PTR),
                            byte_len,
                        ],
                    },
                    ty: TypeId::VOID_PTR,
                    span,
                };
                stmts.push(TypedStmt {
                    kind: TypedStmtKind::If {
                        label_id: None,
                        cond: TypedExpr {
                            kind: TypedExprKind::Binary {
                                op: BinaryOp::Gt,
                                lhs: Box::new(lim_ref),
                                rhs: Box::new(TypedExpr {
                                    kind: TypedExprKind::Const(ConstVal::Uint(0)),
                                    ty: TypeId::USZ,
                                    span,
                                }),
                            },
                            ty: TypeId::BOOL,
                            span,
                        },
                        then_br: Box::new(TypedStmt {
                            kind: TypedStmtKind::Expr(mv),
                            span,
                        }),
                        else_br: None,
                    },
                    span,
                });
                return TypedExpr {
                    kind: TypedExprKind::BlockExpr {
                        stmts,
                        value: Some(Box::new(dst_ref)),
                    },
                    ty: dst_ty,
                    span,
                };
            }
            let src_elem_expr = TypedExpr {
                kind: TypedExprKind::Index {
                    base: Box::new(TypedExpr {
                        kind: TypedExprKind::SlicePtr(Box::new(src_ref)),
                        ty: src_ptr_ty,
                        span,
                    }),
                    index: Box::new(idx_ref.clone()),
                    elem_size: src_esz,
                    bound: None,
                },
                ty: src_elem,
                span,
            };
            let coerced_elem = self.coerce_expr(src_elem_expr, elem_ty);
            return self.finish_slice_assign_loop(
                stmts,
                dst_ref,
                idx_lid,
                lim_ref,
                dst_elem,
                coerced_elem,
                span,
            );
        }

        let fill = self.coerce_expr(rv, elem_ty);
        let val_lid = self.alloc_local(String::from("__sl_fill"), elem_ty, false);
        stmts.push(TypedStmt {
            kind: TypedStmtKind::VarInit {
                local: val_lid,
                init: Some(fill),
                zero_init: false,
            },
            span,
        });
        let rhs_elem = TypedExpr {
            kind: TypedExprKind::Local(val_lid),
            ty: elem_ty,
            span,
        };

        stmts.push(TypedStmt {
            kind: TypedStmtKind::VarInit {
                local: dst_lid,
                init: Some(dst),
                zero_init: false,
            },
            span,
        });

        let lim_lid = self.alloc_local(String::from("__sl_n"), TypeId::USZ, false);
        stmts.push(TypedStmt {
            kind: TypedStmtKind::VarInit {
                local: lim_lid,
                init: Some(dst_len),
                zero_init: false,
            },
            span,
        });
        let lim_ref = TypedExpr {
            kind: TypedExprKind::Local(lim_lid),
            ty: TypeId::USZ,
            span,
        };
        self.finish_slice_assign_loop(stmts, dst_ref, idx_lid, lim_ref, dst_elem, rhs_elem, span)
    }

    #[allow(clippy::too_many_arguments)]
    fn finish_slice_assign_loop(
        &mut self,
        mut stmts: Vec<TypedStmt>,
        dst_ref: TypedExpr,
        idx_lid: crate::c3::hir::LocalId,
        lim_ref: TypedExpr,
        dst_elem: TypedExpr,
        rhs_elem: TypedExpr,
        span: Span,
    ) -> TypedExpr {
        let dst_ty = dst_ref.ty;
        let elem_ty = dst_elem.ty;
        let idx_ref = TypedExpr {
            kind: TypedExprKind::Local(idx_lid),
            ty: TypeId::USZ,
            span,
        };
        stmts.push(TypedStmt {
            kind: TypedStmtKind::VarInit {
                local: idx_lid,
                init: Some(TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Uint(0)),
                    ty: TypeId::USZ,
                    span,
                }),
                zero_init: false,
            },
            span,
        });
        let loop_lbl = self.alloc_label();
        stmts.push(TypedStmt {
            kind: TypedStmtKind::Loop {
                label_id: loop_lbl,
                cond: Some(TypedExpr {
                    kind: TypedExprKind::Binary {
                        op: BinaryOp::Lt,
                        lhs: Box::new(idx_ref.clone()),
                        rhs: Box::new(lim_ref),
                    },
                    ty: TypeId::BOOL,
                    span,
                }),
                step: Some(TypedExpr {
                    kind: TypedExprKind::IncDec {
                        target: Box::new(idx_ref),
                        delta: 1,
                        is_post: false,
                    },
                    ty: TypeId::USZ,
                    span,
                }),
                body: Box::new(TypedStmt {
                    kind: TypedStmtKind::Expr(TypedExpr {
                        kind: TypedExprKind::Assign {
                            lhs: Box::new(dst_elem),
                            rhs: Box::new(rhs_elem),
                        },
                        ty: elem_ty,
                        span,
                    }),
                    span,
                }),
            },
            span,
        });
        TypedExpr {
            kind: TypedExprKind::BlockExpr {
                stmts,
                value: Some(Box::new(dst_ref)),
            },
            ty: dst_ty,
            span,
        }
    }

    fn lift_opt_lvalue_in_place(
        &mut self,
        opt_lval: TypedExpr,
        span: Span,
        build_inner: impl FnOnce(&mut Self, TypedExpr) -> TypedExpr,
    ) -> TypedExpr {
        let (mut stmts, opt_once) = self.stabilize_lvalue(opt_lval, span);
        let inner_ty = self.types.unwrap_optional(opt_once.ty);
        let unwrapped = TypedExpr {
            kind: TypedExprKind::OptionalVal(Box::new(opt_once.clone())),
            ty: inner_ty,
            span,
        };
        let res = build_inner(self, unwrapped);
        let res_opt_ty = self.types.make_optional(res.ty);
        let out_lid = self.alloc_local(String::from("__opt_res"), res_opt_ty, false);
        let out_ref = TypedExpr {
            kind: TypedExprKind::Local(out_lid),
            ty: res_opt_ty,
            span,
        };
        let ok_stmt = if res.ty == TypeId::VOID {
            TypedStmt {
                kind: TypedStmtKind::Expr(res),
                span,
            }
        } else {
            let ok_rhs = if self.types.is_optional(res.ty) {
                res
            } else {
                TypedExpr {
                    kind: TypedExprKind::OptionalOk(Box::new(res)),
                    ty: res_opt_ty,
                    span,
                }
            };
            TypedStmt {
                kind: TypedStmtKind::Expr(TypedExpr {
                    kind: TypedExprKind::Assign {
                        lhs: Box::new(out_ref.clone()),
                        rhs: Box::new(ok_rhs),
                    },
                    ty: res_opt_ty,
                    span,
                }),
                span,
            }
        };
        let branch = make_opt_fault_branch_expr(opt_once, &out_ref, res_opt_ty, ok_stmt, span);
        stmts.push(TypedStmt {
            kind: TypedStmtKind::VarInit {
                local: out_lid,
                init: None,
                zero_init: true,
            },
            span,
        });
        stmts.push(branch);
        TypedExpr {
            kind: TypedExprKind::BlockExpr {
                stmts,
                value: Some(Box::new(out_ref)),
            },
            ty: res_opt_ty,
            span,
        }
    }

    fn base_expr_can_addr(&mut self, base: &Expr) -> bool {
        match &base.kind {
            ExprKind::Ident(id) => {
                if let Some(binding) = self
                    .macro_expr_frames
                    .last()
                    .and_then(|f| f.get(id))
                    .and_then(|o| o.as_ref())
                    .cloned()
                {
                    return self.with_macro_binding_context(&binding, |this| {
                        this.base_expr_can_addr(&binding.expr)
                    });
                }
                !id.starts_with('$')
                    && (self.lookup_scope(id).is_some()
                        || self.lookup_global_in_scope(id).is_some()
                        || self.find_const_in_scope(id).is_some())
            }
            ExprKind::Field { .. }
            | ExprKind::Index { .. }
            | ExprKind::Unary {
                op: UnaryOp::Deref | UnaryOp::MaybeDeref,
                ..
            } => true,
            _ => false,
        }
    }

    fn reject_non_addressable_target(&mut self, e: &TypedExpr, span: Span) {
        match &e.kind {
            TypedExprKind::Field {
                bitfield: Some(_), ..
            } => {
                self.err(span, "cannot take address of bitfield");
            }
            TypedExprKind::Field {
                bitfield: None,
                base,
                ..
            } if !self.operand.field_base => {
                self.reject_non_addressable_target(base, span);
            }
            TypedExprKind::Call { .. }
                if !self.operand.field_base
                    && !matches!(self.types.get(e.ty).kind, TypeKind::FnPtr { .. }) =>
            {
                self.err(
                    span,
                    "Cannot take the address of a temporary value, use '&&' instead of '&'.",
                );
            }
            TypedExprKind::VectorSwizzle { .. } => {
                self.err(span, "cannot take address of vector swizzle");
            }
            TypedExprKind::BlockExpr { value: Some(v), .. } | TypedExprKind::OptionalVal(v) => {
                self.reject_non_addressable_target(v, span);
            }
            _ => {}
        }
    }

    pub(super) fn check_addr_of(&mut self, sub: &Expr, span: Span) -> TypedExpr {
        let operand = OperandContext {
            address: true,
            ..self.operand
        };
        self.with_operand(operand, |this| this.check_addr_of_inner(sub, span))
    }

    fn check_addr_of_inner(&mut self, sub: &Expr, span: Span) -> TypedExpr {
        if matches!(&sub.kind, ExprKind::BuiltinCall { name, .. } if name != "FUNCTION") {
            self.err(span, "You cannot take the address of a builtin function.");
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Null),
                ty: TypeId::VOID_PTR,
                span,
            };
        }
        if let ExprKind::TypeProp { prop, .. } = &sub.kind
            && matches!(
                prop.as_str(),
                "from_ordinal" | "is_generic" | "has_tag" | "get_tag"
            )
        {
            self.err(span, "You cannot take the address of a type function.");
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Null),
                ty: TypeId::VOID_PTR,
                span,
            };
        }
        if let ExprKind::Ident(name) = &sub.kind
            && let Some(binding) = self
                .macro_expr_frames
                .last()
                .and_then(|f| f.get(name))
                .and_then(|o| o.as_ref())
                .cloned()
        {
            return self.with_macro_binding_context(&binding, |this| {
                this.check_addr_of(&binding.expr, span)
            });
        }
        if let ExprKind::Unary {
            op: UnaryOp::Deref,
            expr: inner,
        } = &sub.kind
        {
            return self.check_value_expr(inner, None);
        }
        if let ExprKind::Unary {
            op: UnaryOp::MaybeDeref,
            expr: inner,
        } = &sub.kind
        {
            let e = self.check_lvalue_expr(inner);
            if self.types.is_ptr(self.types.unwrap_optional(e.ty)) {
                return e;
            }
            return self.check_addr_of(inner, span);
        }
        if let ExprKind::Field { base, name } = &sub.kind
            && self.base_expr_can_addr(base)
        {
            let field = OperandContext {
                field_base: true,
                ..self.operand
            };
            let bp = self.with_operand(field, |this| this.check_addr_of(base, base.span));
            if self.types.is_optional(bp.ty) {
                return self.with_operand(field, |this| {
                    this.lift_one_opt(bp, span, |this, ptr_val| {
                        let base_ty = this.types.ptr_elem(ptr_val.ty).unwrap_or(TypeId::INT);
                        let deref = TypedExpr {
                            kind: TypedExprKind::Deref(Box::new(ptr_val)),
                            ty: base_ty,
                            span,
                        };
                        let fld = this.check_field_typed(deref, name, span);
                        this.reject_non_addressable_target(&fld, span);
                        let pty = this.types.make_ptr(fld.ty);
                        TypedExpr {
                            kind: TypedExprKind::AddrOf(Box::new(fld)),
                            ty: pty,
                            span,
                        }
                    })
                });
            }
            if let TypedExprKind::AddrOf(inner_base) = bp.kind {
                if self.types.is_ptr(inner_base.ty) {
                    match inner_base.kind {
                        TypedExprKind::Local(lid) if self.initializer.local == Some(lid) => {
                            self.err(
                                inner_base.span,
                                "This looks like the initialization of the variable was circular.",
                            );
                        }
                        TypedExprKind::Global(gid) if self.initializer.global == Some(gid) => {
                            self.err(
                                inner_base.span,
                                "This looks like the initialization of the variable was circular.",
                            );
                        }
                        _ => {}
                    }
                }
                let fld = self.with_operand(field, |this| {
                    this.check_field_typed(*inner_base, name, span)
                });
                self.reject_non_addressable_target(&fld, span);
                if matches!(
                    fld.kind,
                    TypedExprKind::FnRef(_) | TypedExprKind::ExternFnRef(_)
                ) || (matches!(fld.kind, TypedExprKind::BlockExpr { .. })
                    && matches!(self.types.get(fld.ty).kind, TypeKind::FnPtr { .. }))
                {
                    return fld;
                }
                let pty = self.types.make_ptr(fld.ty);
                return TypedExpr {
                    kind: TypedExprKind::AddrOf(Box::new(fld)),
                    ty: pty,
                    span,
                };
            } else if let Some(base_ty) = self.types.ptr_elem(bp.ty) {
                let deref = TypedExpr {
                    kind: TypedExprKind::Deref(Box::new(bp)),
                    ty: base_ty,
                    span,
                };
                let fld =
                    self.with_operand(field, |this| this.check_field_typed(deref, name, span));
                self.reject_non_addressable_target(&fld, span);
                let pty = self.types.make_ptr(fld.ty);
                return TypedExpr {
                    kind: TypedExprKind::AddrOf(Box::new(fld)),
                    ty: pty,
                    span,
                };
            }
        }
        if let ExprKind::Index {
            base,
            index,
            from_end,
        } = &sub.kind
            && self.base_expr_can_addr(base)
        {
            let bp = self.check_addr_of(base, base.span);
            let bp_inner_ty = self.types.unwrap_optional(bp.ty);
            let deref_oty = self.types.ptr_elem(bp_inner_ty);
            if let Some(oty) = deref_oty
                && !matches!(self.types.get(oty).kind, TypeKind::Ptr(_))
                && self.has_inline_operator(oty, OperatorKind::IndexRef)
            {
                let idx_ty_hint = self
                    .find_operator(oty, OperatorKind::IndexRef)
                    .and_then(|fid| self.fn_sigs.get(fid.0 as usize))
                    .and_then(|s| s.params.get(1))
                    .map(|p| p.ty);
                let idx = self.check_value_expr(index, idx_ty_hint);
                let call_ref = |this: &mut Self, target: TypedExpr, ix: TypedExpr| -> TypedExpr {
                    let (t_obj, ref_fid) = this
                        .unwrap_inline_for_operator(target, OperatorKind::IndexRef, span)
                        .unwrap();
                    let (setup, obj_once, final_idx) =
                        this.prepare_operator_index(t_obj, ix, *from_end, span);
                    let ptr_call =
                        this.build_operator_call(ref_fid, obj_once, alloc::vec![final_idx], span);
                    let rty = ptr_call.ty;
                    if setup.is_empty() {
                        ptr_call
                    } else {
                        TypedExpr {
                            kind: TypedExprKind::BlockExpr {
                                stmts: setup,
                                value: Some(Box::new(ptr_call)),
                            },
                            ty: rty,
                            span,
                        }
                    }
                };
                if self.types.is_optional(bp.ty) {
                    return self.lift_one_opt(bp, span, |this, ptr_val| {
                        let deref = TypedExpr {
                            kind: TypedExprKind::Deref(Box::new(ptr_val)),
                            ty: oty,
                            span,
                        };
                        if this.types.is_optional(idx.ty) {
                            this.lift_one_opt(idx, span, |this2, inner_idx| {
                                call_ref(this2, deref, inner_idx)
                            })
                        } else {
                            call_ref(this, deref, idx)
                        }
                    });
                }
                let target = match bp.kind {
                    TypedExprKind::AddrOf(inner_base) => *inner_base,
                    _ => TypedExpr {
                        kind: TypedExprKind::Deref(Box::new(bp)),
                        ty: oty,
                        span,
                    },
                };
                return if self.types.is_optional(idx.ty) {
                    let (setup, obj_once) = self.stabilize_lvalue(target, span);
                    let lifted = self.lift_one_opt(idx, span, |this, inner_idx| {
                        call_ref(this, obj_once, inner_idx)
                    });
                    let rty = lifted.ty;
                    if setup.is_empty() {
                        lifted
                    } else {
                        TypedExpr {
                            kind: TypedExprKind::BlockExpr {
                                stmts: setup,
                                value: Some(Box::new(lifted)),
                            },
                            ty: rty,
                            span,
                        }
                    }
                } else {
                    call_ref(self, target, idx)
                };
            }
            let idx = self.check_value_expr(index, Some(TypeId::ISZ));
            if self.types.is_optional(bp.ty) {
                return self.lift_one_opt(bp, span, |this, ptr_val| {
                    let base_ty = this.types.ptr_elem(ptr_val.ty).unwrap_or(TypeId::INT);
                    let deref = TypedExpr {
                        kind: TypedExprKind::Deref(Box::new(ptr_val)),
                        ty: base_ty,
                        span,
                    };
                    if this.types.is_optional(idx.ty) {
                        this.lift_one_opt(idx, span, |this2, inner_idx| {
                            let elem = this2.check_index_typed(deref, inner_idx, *from_end, span);
                            this2.reject_non_addressable_target(&elem, span);
                            let pty = this2.types.make_ptr(elem.ty);
                            TypedExpr {
                                kind: TypedExprKind::AddrOf(Box::new(elem)),
                                ty: pty,
                                span,
                            }
                        })
                    } else {
                        let elem = this.check_index_typed(deref, idx, *from_end, span);
                        this.reject_non_addressable_target(&elem, span);
                        let pty = this.types.make_ptr(elem.ty);
                        TypedExpr {
                            kind: TypedExprKind::AddrOf(Box::new(elem)),
                            ty: pty,
                            span,
                        }
                    }
                });
            }
            if let TypedExprKind::AddrOf(inner_base) = bp.kind {
                if self.types.is_optional(idx.ty) {
                    let (stmts, base_once) = self.stabilize_lvalue(*inner_base, span);
                    let lifted = self.lift_one_opt(idx, span, |this, inner_idx| {
                        let elem = this.check_index_typed(base_once, inner_idx, *from_end, span);
                        this.reject_non_addressable_target(&elem, span);
                        let pty = this.types.make_ptr(elem.ty);
                        TypedExpr {
                            kind: TypedExprKind::AddrOf(Box::new(elem)),
                            ty: pty,
                            span,
                        }
                    });
                    let rty = lifted.ty;
                    return if stmts.is_empty() {
                        lifted
                    } else {
                        TypedExpr {
                            kind: TypedExprKind::BlockExpr {
                                stmts,
                                value: Some(Box::new(lifted)),
                            },
                            ty: rty,
                            span,
                        }
                    };
                }
                let elem = self.check_index_typed(*inner_base, idx, *from_end, span);
                self.reject_non_addressable_target(&elem, span);
                let pty = self.types.make_ptr(elem.ty);
                return TypedExpr {
                    kind: TypedExprKind::AddrOf(Box::new(elem)),
                    ty: pty,
                    span,
                };
            } else if let Some(base_ty) = self.types.ptr_elem(bp.ty)
                && !matches!(self.types.get(base_ty).kind, TypeKind::Ptr(_))
            {
                let deref = TypedExpr {
                    kind: TypedExprKind::Deref(Box::new(bp)),
                    ty: base_ty,
                    span,
                };
                if self.types.is_optional(idx.ty) {
                    let (stmts, base_once) = self.stabilize_lvalue(deref, span);
                    let lifted = self.lift_one_opt(idx, span, |this, inner_idx| {
                        let elem = this.check_index_typed(base_once, inner_idx, *from_end, span);
                        this.reject_non_addressable_target(&elem, span);
                        let pty = this.types.make_ptr(elem.ty);
                        TypedExpr {
                            kind: TypedExprKind::AddrOf(Box::new(elem)),
                            ty: pty,
                            span,
                        }
                    });
                    let rty = lifted.ty;
                    return if stmts.is_empty() {
                        lifted
                    } else {
                        TypedExpr {
                            kind: TypedExprKind::BlockExpr {
                                stmts,
                                value: Some(Box::new(lifted)),
                            },
                            ty: rty,
                            span,
                        }
                    };
                }
                let elem = self.check_index_typed(deref, idx, *from_end, span);
                self.reject_non_addressable_target(&elem, span);
                let pty = self.types.make_ptr(elem.ty);
                return TypedExpr {
                    kind: TypedExprKind::AddrOf(Box::new(elem)),
                    ty: pty,
                    span,
                };
            }
        }
        let mark = self.errors.len();
        let e = self.check_expr(sub, None);
        if self.errors.len() > mark {
            return e;
        }
        // In C3, `&func` produces a function pointer value of type `fn Ret(Params...)`,
        // not a pointer-to-function-pointer.
        if matches!(
            e.kind,
            TypedExprKind::FnRef(_) | TypedExprKind::ExternFnRef(_)
        ) || (matches!(e.kind, TypedExprKind::AnyPtr(_))
            && matches!(self.types.get(e.ty).kind, TypeKind::FnPtr { .. }))
        {
            return e;
        }
        if self.types.is_optional(e.ty) {
            if matches!(
                e.kind,
                TypedExprKind::Local(_)
                    | TypedExprKind::Global(_)
                    | TypedExprKind::Deref(_)
                    | TypedExprKind::Field { .. }
                    | TypedExprKind::Index { .. }
            ) {
                return self.lift_opt_lvalue_in_place(e, span, |this, inner| {
                    this.reject_non_addressable_target(&inner, span);
                    let pty = this.types.make_ptr(inner.ty);
                    TypedExpr {
                        kind: TypedExprKind::AddrOf(Box::new(inner)),
                        ty: pty,
                        span,
                    }
                });
            }
            return self.lift_one_opt(e, span, |this, inner| {
                this.reject_non_addressable_target(&inner, span);
                let pty = this.types.make_ptr(inner.ty);
                TypedExpr {
                    kind: TypedExprKind::AddrOf(Box::new(inner)),
                    ty: pty,
                    span,
                }
            });
        }
        if let TypedExprKind::Cast {
            expr: inner,
            from,
            to,
        } = e.kind
        {
            if self.types.unwrap_distinct(from) == self.types.unwrap_distinct(to)
                && self.is_addrable_lvalue(&inner)
            {
                let inner_pty = self.types.make_ptr(from);
                let out_pty = self.types.make_ptr(to);
                return TypedExpr {
                    kind: TypedExprKind::Cast {
                        expr: Box::new(TypedExpr {
                            kind: TypedExprKind::AddrOf(inner),
                            ty: inner_pty,
                            span,
                        }),
                        from: inner_pty,
                        to: out_pty,
                    },
                    ty: out_pty,
                    span,
                };
            }
            let recast = TypedExpr {
                kind: TypedExprKind::Cast {
                    expr: inner,
                    from,
                    to,
                },
                ty: e.ty,
                span: e.span,
            };
            self.err(span, "cannot take address of non-lvalue expression");
            let pty = self.types.make_ptr(recast.ty);
            return TypedExpr {
                kind: TypedExprKind::AddrOf(Box::new(recast)),
                ty: pty,
                span,
            };
        }
        if !self.is_addrable_lvalue(&e) {
            if let TypedExprKind::Const(cv) = &e.kind
                && matches!(sub.kind, ExprKind::Ident(_) | ExprKind::Path { .. })
                && let Some(gid) = self
                    .named_const_of(sub)
                    .and_then(|id| self.const_addr_storage(id))
                    .or_else(|| self.alloc_const_val_global(cv.clone(), e.ty, span))
            {
                let pty = self.types.make_ptr(e.ty);
                return TypedExpr {
                    kind: TypedExprKind::AddrOf(Box::new(TypedExpr {
                        kind: TypedExprKind::Global(gid),
                        ty: e.ty,
                        span,
                    })),
                    ty: pty,
                    span,
                };
            }
            self.err(span, "cannot take address of non-lvalue expression");
        }
        let pty = self.types.make_ptr(e.ty);
        TypedExpr {
            kind: TypedExprKind::AddrOf(Box::new(e)),
            ty: pty,
            span,
        }
    }

    /// The module constant an identifier or path names.
    pub(crate) fn named_const_of(&self, e: &Expr) -> Option<ConstId> {
        match &e.kind {
            ExprKind::Ident(name) => self.find_const_in_scope(name).map(|(_, id)| id),
            ExprKind::Path {
                segments,
                generic_args,
            } if generic_args.is_empty() && segments.len() >= 2 => {
                let prefix = segments[..segments.len() - 1].join("::");
                let leaf = segments.last()?;
                self.find_const_qualified(&prefix, leaf).map(|(_, id)| id)
            }
            _ => None,
        }
    }

    fn is_addrable_lvalue(&self, e: &TypedExpr) -> bool {
        match &e.kind {
            TypedExprKind::Local(_)
            | TypedExprKind::Global(_)
            | TypedExprKind::Deref(_)
            | TypedExprKind::Index { .. }
            | TypedExprKind::StructLit { .. }
            | TypedExprKind::ArrayLit(_) => true,
            TypedExprKind::Field { base, bitfield, .. } => {
                bitfield.is_none() && self.is_addrable_lvalue(base)
            }
            TypedExprKind::OptionalVal(base) => self.is_addrable_lvalue(base),
            TypedExprKind::BlockExpr { value: Some(v), .. } => self.is_addrable_lvalue(v),
            _ => false,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_op_index_mutate_inner(
        &mut self,
        obj: TypedExpr,
        idx: TypedExpr,
        from_end: bool,
        bin_op: BinaryOp,
        rhs_expr: Option<&Expr>,
        is_post: bool,
        span: Span,
    ) -> TypedExpr {
        let (mut setup, obj_once, raw_idx) = self.prepare_operator_index(obj, idx, from_end, span);
        let Some((get_obj, get_fid)) =
            self.unwrap_inline_for_operator(obj_once.clone(), OperatorKind::Index, span)
        else {
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(0)),
                ty: TypeId::INT,
                span,
            };
        };
        let Some((set_obj, set_fid)) =
            self.unwrap_inline_for_operator(obj_once, OperatorKind::IndexAssign, span)
        else {
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(0)),
                ty: TypeId::INT,
                span,
            };
        };
        let final_idx = if let Some(param_idx_ty) =
            self.fn_sigs[get_fid.0 as usize].params.get(1).map(|p| p.ty)
        {
            self.coerce_expr(raw_idx, param_idx_ty)
        } else {
            raw_idx
        };
        let idx_ty = final_idx.ty;
        let idx_lid = self.alloc_local(String::from("__op_idx"), idx_ty, false);
        setup.push(TypedStmt {
            kind: TypedStmtKind::VarInit {
                local: idx_lid,
                init: Some(final_idx),
                zero_init: false,
            },
            span,
        });
        let idx_ref = TypedExpr {
            kind: TypedExprKind::Local(idx_lid),
            ty: idx_ty,
            span,
        };
        let cur = self.build_operator_call(get_fid, get_obj, alloc::vec![idx_ref.clone()], span);
        let mutate_val = |this: &mut Self, old_val: TypedExpr| -> TypedExpr {
            let val_ty = old_val.ty;
            let old_lid = this.alloc_local(String::from("__op_old"), val_ty, false);
            let old_init = TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: old_lid,
                    init: Some(old_val),
                    zero_init: false,
                },
                span,
            };
            let old_ref = TypedExpr {
                kind: TypedExprKind::Local(old_lid),
                ty: val_ty,
                span,
            };
            let rhs_val = match rhs_expr {
                Some(re) => this.check_expr(re, Some(val_ty)),
                None => TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Int(1)),
                    ty: TypeId::INT,
                    span,
                },
            };
            let updated = this.check_compound_binary(bin_op, old_ref.clone(), rhs_val, span);
            let finish_set = |this2: &mut Self, new_raw: TypedExpr| -> TypedExpr {
                let new_coerced = this2.coerce_expr(new_raw, val_ty);
                let new_lid = this2.alloc_local(String::from("__op_new"), val_ty, false);
                let new_init = TypedStmt {
                    kind: TypedStmtKind::VarInit {
                        local: new_lid,
                        init: Some(new_coerced),
                        zero_init: false,
                    },
                    span,
                };
                let new_ref = TypedExpr {
                    kind: TypedExprKind::Local(new_lid),
                    ty: val_ty,
                    span,
                };
                let set_call = this2.build_operator_call(
                    set_fid,
                    set_obj.clone(),
                    alloc::vec![idx_ref.clone(), new_ref.clone()],
                    span,
                );
                let ret_expr = if is_post { old_ref.clone() } else { new_ref };
                if this2.types.is_optional(set_call.ty) {
                    let lifted = this2.lift_one_opt(set_call, span, |_, _| ret_expr);
                    let rty = lifted.ty;
                    TypedExpr {
                        kind: TypedExprKind::BlockExpr {
                            stmts: alloc::vec![new_init],
                            value: Some(Box::new(lifted)),
                        },
                        ty: rty,
                        span,
                    }
                } else {
                    TypedExpr {
                        kind: TypedExprKind::BlockExpr {
                            stmts: alloc::vec![
                                new_init,
                                TypedStmt {
                                    kind: TypedStmtKind::Expr(set_call),
                                    span,
                                },
                            ],
                            value: Some(Box::new(ret_expr)),
                        },
                        ty: val_ty,
                        span,
                    }
                }
            };
            let body = if this.types.is_optional(updated.ty) {
                this.lift_one_opt(updated, span, finish_set)
            } else {
                finish_set(this, updated)
            };
            let bty = body.ty;
            TypedExpr {
                kind: TypedExprKind::BlockExpr {
                    stmts: alloc::vec![old_init],
                    value: Some(Box::new(body)),
                },
                ty: bty,
                span,
            }
        };
        let res = if self.types.is_optional(cur.ty) {
            self.lift_one_opt(cur, span, mutate_val)
        } else {
            mutate_val(self, cur)
        };
        let rty = res.ty;
        TypedExpr {
            kind: TypedExprKind::BlockExpr {
                stmts: setup,
                value: Some(Box::new(res)),
            },
            ty: rty,
            span,
        }
    }

    pub(super) fn try_check_op_index_inc_dec(
        &mut self,
        base: &Expr,
        index: &Expr,
        from_end: bool,
        delta: i64,
        is_post: bool,
        span: Span,
    ) -> Option<TypedExpr> {
        let obj = self.check_expr(base, None);
        let inner_ty = self.types.unwrap_optional(obj.ty);
        if matches!(self.types.get(inner_ty).kind, TypeKind::Ptr(_))
            || self.has_inline_operator(inner_ty, OperatorKind::IndexRef)
            || !self.has_inline_operator(inner_ty, OperatorKind::Index)
            || !self.has_inline_operator(inner_ty, OperatorKind::IndexAssign)
        {
            return None;
        }
        let idx = self.check_expr(index, None);
        let bin_op = if delta > 0 {
            BinaryOp::Add
        } else {
            BinaryOp::Sub
        };
        let run = |this: &mut Self, target: TypedExpr, idx_val: TypedExpr| -> TypedExpr {
            this.emit_op_index_mutate_inner(target, idx_val, from_end, bin_op, None, is_post, span)
        };
        Some(if self.types.is_optional(obj.ty) {
            self.lift_opt_lvalue_in_place(obj, span, |this, inner_obj| {
                if this.types.is_optional(idx.ty) {
                    this.lift_one_opt(idx, span, |this2, inner_idx| {
                        run(this2, inner_obj, inner_idx)
                    })
                } else {
                    run(this, inner_obj, idx)
                }
            })
        } else if self.types.is_optional(idx.ty) {
            let (setup, obj_once) = self.stabilize_lvalue(obj, span);
            let lifted =
                self.lift_one_opt(idx, span, |this, inner_idx| run(this, obj_once, inner_idx));
            let rty = lifted.ty;
            if setup.is_empty() {
                lifted
            } else {
                TypedExpr {
                    kind: TypedExprKind::BlockExpr {
                        stmts: setup,
                        value: Some(Box::new(lifted)),
                    },
                    ty: rty,
                    span,
                }
            }
        } else {
            run(self, obj, idx)
        })
    }

    /// Evaluate an expression in lvalue/addressable position, preferring `@operator(&[])`
    /// over `@operator([])` for nested container indexing (e.g. `t["a"]["b"] = "ab"`).
    pub(super) fn check_lvalue_expr(&mut self, expr: &Expr) -> TypedExpr {
        let span = expr.span;
        match &expr.kind {
            ExprKind::Ident(name) => {
                if let Some(binding) = self
                    .macro_expr_frames
                    .last()
                    .and_then(|f| f.get(name))
                    .and_then(|o| o.as_ref())
                    .cloned()
                {
                    return self.with_macro_binding_context(&binding, |this| {
                        this.check_lvalue_expr(&binding.expr)
                    });
                }
                self.check_expr(expr, None)
            }
            ExprKind::Field { base, name } => self.check_field(base, name, span),
            ExprKind::Index {
                base,
                index,
                from_end,
            } => {
                if let Some(te) = self.try_eval_const_index_expr(expr, base, None, span) {
                    return te;
                }
                let obj = self.check_lvalue_expr(base);
                let inner_ty = self.types.unwrap_optional(obj.ty);
                if !matches!(self.types.get(inner_ty).kind, TypeKind::Ptr(_))
                    && self.has_inline_operator(inner_ty, OperatorKind::IndexRef)
                {
                    let idx_hint = self.operator_index_param_ty(inner_ty);
                    let idx = self.check_value_expr(index, idx_hint);
                    if !self.types.is_optional(obj.ty) && !self.types.is_optional(idx.ty) {
                        let (t_obj, ref_fid) = self
                            .unwrap_inline_for_operator(obj, OperatorKind::IndexRef, span)
                            .unwrap();
                        let (setup, obj_once, final_idx) =
                            self.prepare_operator_index(t_obj, idx, *from_end, span);
                        let ptr_call = self.build_operator_call(
                            ref_fid,
                            obj_once,
                            alloc::vec![final_idx],
                            span,
                        );
                        let deref_l = if self.types.is_optional(ptr_call.ty) {
                            self.lift_one_opt(ptr_call, span, |this, inner_ptr| {
                                let elem_ty =
                                    this.types.ptr_elem(inner_ptr.ty).unwrap_or(TypeId::INT);
                                TypedExpr {
                                    kind: TypedExprKind::Deref(Box::new(inner_ptr)),
                                    ty: elem_ty,
                                    span,
                                }
                            })
                        } else {
                            let elem_ty = self.types.ptr_elem(ptr_call.ty).unwrap_or(TypeId::INT);
                            TypedExpr {
                                kind: TypedExprKind::Deref(Box::new(ptr_call)),
                                ty: elem_ty,
                                span,
                            }
                        };
                        let dty = deref_l.ty;
                        return if setup.is_empty() {
                            deref_l
                        } else {
                            TypedExpr {
                                kind: TypedExprKind::BlockExpr {
                                    stmts: setup,
                                    value: Some(Box::new(deref_l)),
                                },
                                ty: dty,
                                span,
                            }
                        };
                    }
                }
                self.check_index_with_obj(obj, index, *from_end, span)
            }
            _ => self.check_expr(expr, None),
        }
    }

    pub(super) fn try_eval_const_index_expr(
        &mut self,
        expr: &Expr,
        base: &Expr,
        expected: Option<TypeId>,
        span: Span,
    ) -> Option<TypedExpr> {
        if !(matches!(&base.kind, ExprKind::Ident(n) if n.starts_with('$'))
            || matches!(
                &base.kind,
                ExprKind::TypeProp { .. } | ExprKind::InitList(_)
            ))
        {
            return None;
        }
        let (ty, cv) = self.eval_const_typed(expr)?;
        let elem = (!ty.is_ct_only()).then_some(ty);
        Some(self.materialize_const_val(cv, elem, expected, span))
    }

    pub(super) fn resolve_field_eval_name(&mut self, name_expr: &Expr) -> Option<String> {
        if let Some(name) = self.eval_const_str_name(name_expr) {
            Some(name)
        } else if let Some(ConstVal::Member {
            owner_ty,
            field_idx,
        }) = self.eval_const_expr(name_expr)
            && let Some(ConstVal::String(b)) = self.eval_member_prop(owner_ty, field_idx, "name")
        {
            String::from_utf8(b).ok()
        } else {
            None
        }
    }

    pub(super) fn check_lvalue_for_mutation(
        &mut self,
        raw_lhs: &Expr,
        mut_span: Span,
    ) -> Result<TypedExpr, ()> {
        match &raw_lhs.kind {
            ExprKind::Ident(name) => {
                if let Some(binding) = self
                    .macro_expr_frames
                    .last()
                    .and_then(|f| f.get(name))
                    .and_then(|o| o.as_ref())
                    .cloned()
                {
                    return self.with_macro_binding_context(&binding, |this| {
                        this.check_lvalue_for_mutation(&binding.expr, mut_span)
                    });
                }
                Ok(self.check_lvalue_expr(raw_lhs))
            }
            ExprKind::Unary {
                op: UnaryOp::Deref,
                expr: sub,
            } => {
                let ptr_name = Self::expr_display_name(sub);
                let e = self.check_value_expr(sub, None);
                if self.types.is_optional(e.ty) {
                    self.err(mut_span, "You cannot assign to a dereferenced optional.");
                    return Err(());
                }
                let elem = self.types.ptr_elem(e.ty).unwrap_or_else(|| {
                    self.err(
                        raw_lhs.span,
                        format!("cannot dereference `{}`", self.types.type_name(e.ty)),
                    );
                    TypeId::INT
                });
                if matches!(e.kind, TypedExprKind::Const(ConstVal::Null)) {
                    self.err(
                        sub.span,
                        "This value is known to be null so you cannot dereference it.",
                    );
                }
                if elem == TypeId::VOID {
                    self.err(raw_lhs.span, "cannot dereference `void*`");
                }
                Ok(self.wrap_deref_safety(e, elem, ptr_name, raw_lhs.span))
            }
            ExprKind::Field { base, name } => {
                let raw_base = self.check_lvalue_expr(base);
                if self.types.is_optional(raw_base.ty) {
                    self.err(mut_span, "You cannot assign to an optional value.");
                    return Err(());
                }
                Ok(self.check_field_typed(raw_base, name, raw_lhs.span))
            }
            ExprKind::FieldEval { base, name_expr } => {
                let resolved = self.resolve_field_eval_name(name_expr);
                let raw_base = self.check_lvalue_expr(base);
                if self.types.is_optional(raw_base.ty) {
                    self.err(mut_span, "You cannot assign to an optional value.");
                    return Err(());
                }
                if let Some(name) = resolved {
                    Ok(self.check_field_typed(raw_base, &name, raw_lhs.span))
                } else {
                    self.err(
                        name_expr.span,
                        "`$eval` member name must be a compile-time string",
                    );
                    Err(())
                }
            }
            _ => Ok(self.check_lvalue_expr(raw_lhs)),
        }
    }

    #[allow(clippy::too_many_arguments, clippy::result_large_err)]
    fn check_index_assign_target(
        &mut self,
        op: AssignOp,
        base: &Expr,
        index: &Expr,
        from_end: bool,
        rhs: &Expr,
        lhs_span: Span,
        span: Span,
    ) -> Result<TypedExpr, TypedExpr> {
        let obj = self.check_lvalue_expr(base);
        let inner_ty = self.types.unwrap_optional(obj.ty);
        if !matches!(self.types.get(inner_ty).kind, TypeKind::Ptr(_))
            && self.has_inline_operator(inner_ty, OperatorKind::IndexRef)
            && !(op == AssignOp::Assign
                && self.has_inline_operator(inner_ty, OperatorKind::IndexAssign))
        {
            let idx_hint = self.operator_index_param_ty(inner_ty);
            let idx = self.check_value_expr(index, idx_hint);
            if !self.types.is_optional(obj.ty) && !self.types.is_optional(idx.ty) {
                let (t_obj, ref_fid) = self
                    .unwrap_inline_for_operator(obj, OperatorKind::IndexRef, span)
                    .unwrap();
                let (setup, obj_once, final_idx) =
                    self.prepare_operator_index(t_obj, idx, from_end, span);
                let ptr_call =
                    self.build_operator_call(ref_fid, obj_once, alloc::vec![final_idx], span);
                let elem_ty = self.types.ptr_elem(ptr_call.ty).unwrap_or(TypeId::INT);
                let deref_l = TypedExpr {
                    kind: TypedExprKind::Deref(Box::new(ptr_call)),
                    ty: elem_ty,
                    span,
                };
                return Err(if setup.is_empty() {
                    deref_l
                } else {
                    TypedExpr {
                        kind: TypedExprKind::BlockExpr {
                            stmts: setup,
                            value: Some(Box::new(deref_l)),
                        },
                        ty: elem_ty,
                        span,
                    }
                });
            }
        }
        if !matches!(self.types.get(inner_ty).kind, TypeKind::Ptr(_))
            && self.has_inline_operator(inner_ty, OperatorKind::IndexAssign)
            && (op == AssignOp::Assign || self.has_inline_operator(inner_ty, OperatorKind::Index))
        {
            if let Some(set_fid) = self.find_operator(inner_ty, OperatorKind::IndexAssign)
                && self.fn_sigs[set_fid.0 as usize]
                    .params
                    .first()
                    .is_some_and(|p| self.types.is_ptr(p.ty))
                && !self.is_mutable_lvalue(&obj)
            {
                if let Some(outer_ty) = self.index_rvalue_receiver_ty(base) {
                    self.err(
                        lhs_span,
                        format!(
                            "'@operator(&[])' is not defined for '{}'.",
                            crate::c3::sema::eval::short_type_display(&self.types, outer_ty)
                        ),
                    );
                } else if self.is_const_write_target(&obj) {
                    self.err(lhs_span, "cannot assign through non-lvalue expression");
                }
            }
            let idx_hint = self.operator_index_param_ty(inner_ty);
            let idx = self.check_value_expr(index, idx_hint);
            let run = |this: &mut Self, target: TypedExpr, idx_val: TypedExpr| -> TypedExpr {
                if op == AssignOp::Assign {
                    let (t_obj, set_fid) = this
                        .unwrap_inline_for_operator(target, OperatorKind::IndexAssign, span)
                        .unwrap();
                    let (setup, obj_once, final_idx) =
                        this.prepare_operator_index(t_obj, idx_val, from_end, span);
                    let val_expected = this.fn_sigs[set_fid.0 as usize].params.get(2).map(|p| p.ty);
                    let val = this.check_value_expr(rhs, val_expected);
                    let call = if this.types.is_optional(val.ty)
                        && !val_expected.is_some_and(|t| this.types.is_optional(t))
                    {
                        this.lift_one_opt(val, span, |this2, iv| {
                            this2.build_operator_call(
                                set_fid,
                                obj_once,
                                alloc::vec![final_idx, iv],
                                span,
                            )
                        })
                    } else {
                        this.build_operator_call(
                            set_fid,
                            obj_once,
                            alloc::vec![final_idx, val],
                            span,
                        )
                    };
                    let rty = call.ty;
                    return if setup.is_empty() {
                        call
                    } else {
                        TypedExpr {
                            kind: TypedExprKind::BlockExpr {
                                stmts: setup,
                                value: Some(Box::new(call)),
                            },
                            ty: rty,
                            span,
                        }
                    };
                }
                let bin_op = op.binary();
                this.emit_op_index_mutate_inner(
                    target,
                    idx_val,
                    from_end,
                    bin_op,
                    Some(rhs),
                    false,
                    span,
                )
            };
            return Ok(if self.types.is_optional(obj.ty) {
                self.lift_opt_lvalue_in_place(obj, span, |this, inner_obj| {
                    if this.types.is_optional(idx.ty) {
                        this.lift_one_opt(idx, span, |this2, inner_idx| {
                            run(this2, inner_obj, inner_idx)
                        })
                    } else {
                        run(this, inner_obj, idx)
                    }
                })
            } else if self.types.is_optional(idx.ty) {
                let (setup, obj_once) = self.stabilize_lvalue(obj, span);
                let lifted =
                    self.lift_one_opt(idx, span, |this, inner_idx| run(this, obj_once, inner_idx));
                let rty = lifted.ty;
                if setup.is_empty() {
                    lifted
                } else {
                    TypedExpr {
                        kind: TypedExprKind::BlockExpr {
                            stmts: setup,
                            value: Some(Box::new(lifted)),
                        },
                        ty: rty,
                        span,
                    }
                }
            } else {
                run(self, obj, idx)
            });
        }
        if op == AssignOp::Assign
            && !matches!(self.types.get(inner_ty).kind, TypeKind::Ptr(_))
            && !self.types.is_optional(obj.ty)
            && let Some(entries) = self
                .macro_operators
                .get(&(inner_ty, OperatorKind::IndexAssign, false))
                .cloned()
            && let Some((mmod, munit, mdecl)) = entries.into_iter().next()
        {
            let idx_arg = CallArg {
                name: None,
                name_expr: None,
                is_splat: false,
                value: index.clone(),
                span: index.span,
                text: String::new(),
            };
            let rhs_arg = CallArg {
                name: None,
                name_expr: None,
                is_splat: false,
                value: rhs.clone(),
                span: rhs.span,
                text: String::new(),
            };
            return Ok(self.expand_macro_call(
                (&mmod, munit),
                &mdecl,
                Some(obj),
                &[idx_arg, rhs_arg],
                None,
                None,
                span,
            ));
        }
        let idx = self.check_expr(index, Some(TypeId::ISZ));
        Err(self.check_index_typed(obj, idx, from_end, lhs_span))
    }

    fn index_rvalue_receiver_ty(&mut self, expr: &Expr) -> Option<TypeId> {
        match &expr.kind {
            ExprKind::Ident(name) => {
                let binding = self
                    .macro_expr_frames
                    .last()
                    .and_then(|f| f.get(name))
                    .and_then(|o| o.as_ref())
                    .cloned()?;
                self.with_macro_binding_context(&binding, |this| {
                    this.index_rvalue_receiver_ty(&binding.expr)
                })
            }
            ExprKind::Index { base, .. } => {
                let (b_ty, _) = self.with_speculative_probe(|this| this.check_expr(base, None).ty);
                let ty = self.types.unwrap_optional(b_ty);
                let ty = self.types.ptr_elem(ty).unwrap_or(ty);
                (!self.has_inline_operator(ty, OperatorKind::IndexRef)
                    && self.has_inline_operator(ty, OperatorKind::Index))
                .then_some(ty)
            }
            _ => None,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn check_swizzle_assign(
        &mut self,
        op: AssignOp,
        bobj: TypedExpr,
        elem_ty: TypeId,
        name: &str,
        lanes: Vec<u8>,
        rhs: &Expr,
        span: Span,
    ) -> TypedExpr {
        let mut seen = 0u32;
        let mut dup = false;
        for &lane in &lanes {
            let bit = 1u32 << lane;
            if seen & bit != 0 {
                dup = true;
            }
            seen |= bit;
        }
        if dup {
            let msg = format!("duplicate lane in swizzle assignment `.{name}`");
            if self.in_defined_probe {
                self.fatal_err(span, msg);
            } else {
                self.err(span, msg);
            }
        }
        self.check_lvalue_write_allowed(&bobj, span);
        if op != AssignOp::Assign {
            self.check_out_param_read(&bobj, span);
        }
        if !self.is_mutable_lvalue(&bobj) {
            self.err(
                span,
                "cannot assign to non-lvalue or constant vector swizzle",
            );
        }
        let swiz_ty = self.types.make_vector(elem_ty, lanes.len() as u64);
        let r = self.check_value_expr(rhs, Some(swiz_ty));
        if op == AssignOp::Assign {
            let r = self.coerce_expr(r, swiz_ty);
            return TypedExpr {
                kind: TypedExprKind::VectorSwizzleAssign {
                    base: Box::new(bobj),
                    lanes,
                    rhs: Box::new(r),
                },
                ty: swiz_ty,
                span,
            };
        }
        let r = self.coerce_vector_operand(r, swiz_ty);
        let (setup, bobj_once) = self.stabilize_lvalue(bobj, span);
        let bin_op = op.binary();
        let cur = TypedExpr {
            kind: TypedExprKind::VectorSwizzle {
                base: Box::new(bobj_once.clone()),
                lanes: lanes.clone(),
            },
            ty: swiz_ty,
            span,
        };
        let final_rhs = TypedExpr {
            kind: TypedExprKind::Binary {
                op: bin_op,
                lhs: Box::new(cur),
                rhs: Box::new(r),
            },
            ty: swiz_ty,
            span,
        };
        let assign = TypedExpr {
            kind: TypedExprKind::VectorSwizzleAssign {
                base: Box::new(bobj_once),
                lanes,
                rhs: Box::new(final_rhs),
            },
            ty: swiz_ty,
            span,
        };
        if setup.is_empty() {
            assign
        } else {
            TypedExpr {
                kind: TypedExprKind::BlockExpr {
                    stmts: setup,
                    value: Some(Box::new(assign)),
                },
                ty: swiz_ty,
                span,
            }
        }
    }
}

impl AssignOp {
    pub(in crate::c3::sema) fn binary(self) -> BinaryOp {
        match self {
            AssignOp::AddAssign => BinaryOp::Add,
            AssignOp::SubAssign => BinaryOp::Sub,
            AssignOp::MulAssign => BinaryOp::Mul,
            AssignOp::DivAssign => BinaryOp::Div,
            AssignOp::ModAssign => BinaryOp::Mod,
            AssignOp::ShlAssign => BinaryOp::Shl,
            AssignOp::ShrAssign => BinaryOp::Shr,
            AssignOp::BitAndAssign => BinaryOp::BitAnd,
            AssignOp::BitOrAssign => BinaryOp::BitOr,
            AssignOp::BitXorAssign => BinaryOp::BitXor,
            AssignOp::CtConcatEq => BinaryOp::CtConcat,
            AssignOp::Assign => unreachable!(),
        }
    }
}
