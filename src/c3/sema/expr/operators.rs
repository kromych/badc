//! Unary, binary, vector, and overloaded operators.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::{
    Analyzer, BinaryOp, CallArg, Callee, ConstVal, Expr, ExprKind, FnId, IntSuffix, MacroDecl,
    OperatorKind, Span, TypeId, TypeKind, TypedExpr, TypedExprKind, TypedStmt, TypedStmtKind,
    TypedUnaryOp, UnaryOp, binary_op_to_kind, make_opt_fault_branch,
};

impl Analyzer {
    fn temporary_address(&mut self, value: TypedExpr, span: Span) -> TypedExpr {
        let ty = value.ty;
        let ptr = self.types.make_ptr(ty);
        // A static temporary is a writable object with its own initializer.
        // Its address can then appear in a constant or associated value.
        if self.initializer.static_storage {
            let folded = self.fold_initializer(&value);
            if folded.is_some() || self.is_runtime_const_typed_expr(&value, self.initializer.global)
            {
                let init = self.static_global_init(super::super::initializers::StaticInit {
                    ty,
                    expr: value,
                    locals: self.cur_locals.clone(),
                    value: folded,
                    ok: true,
                });
                let gid = self.alloc_static_const_global(ty, init);
                self.globals[gid.0 as usize].is_const = false;
                return TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::GlobalAddr {
                        gid: gid.0,
                        offset: 0,
                    }),
                    ty: ptr,
                    span,
                };
            }
        }
        let (init_stmt, storage_ref) = self.alloc_temp_storage("__c3_tmp", ty, value, false, span);
        TypedExpr {
            kind: TypedExprKind::BlockExpr {
                stmts: alloc::vec![init_stmt],
                value: Some(Box::new(TypedExpr {
                    kind: TypedExprKind::AddrOf(Box::new(storage_ref)),
                    ty: ptr,
                    span,
                })),
            },
            ty: ptr,
            span,
        }
    }

    pub(super) fn check_unary(
        &mut self,
        op: UnaryOp,
        sub: &Expr,
        expected: Option<TypeId>,
        span: Span,
    ) -> TypedExpr {
        match op {
            UnaryOp::AddrOf => self.check_addr_of(sub, span),
            UnaryOp::TempAddrOf => {
                let e = self.check_expr(sub, None);
                if self.types.is_optional(e.ty) {
                    return self
                        .lift_one_opt(e, span, |this, inner| this.temporary_address(inner, span));
                }
                self.temporary_address(e, span)
            }
            UnaryOp::Deref => {
                let ptr_name = Self::expr_display_name(sub);
                let e = self.check_value_expr(sub, None);
                if self.types.is_optional(e.ty) {
                    return self.lift_one_opt(e, span, |this, inner| {
                        let elem = this.types.ptr_elem(inner.ty).unwrap_or_else(|| {
                            this.err(
                                span,
                                format!("cannot dereference `{}`", this.types.type_name(inner.ty)),
                            );
                            TypeId::INT
                        });
                        this.wrap_deref_safety(inner, elem, ptr_name, span)
                    });
                }
                let elem = self.types.ptr_elem(e.ty).unwrap_or_else(|| {
                    self.err(
                        span,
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
                    self.err(span, "cannot dereference `void*`");
                }
                let res = self.wrap_deref_safety(e, elem, ptr_name, span);
                self.check_out_param_read(&res, span);
                res
            }
            UnaryOp::MaybeDeref => {
                let ptr_name = Self::expr_display_name(sub);
                let e = self.check_lvalue_expr(sub);
                if self.types.is_optional(e.ty) {
                    return self.lift_one_opt(e, span, |this, inner| {
                        if let Some(elem) = this.types.ptr_elem(inner.ty) {
                            let res = this.wrap_deref_safety(inner, elem, ptr_name, span);
                            this.check_out_param_read(&res, span);
                            res
                        } else {
                            inner
                        }
                    });
                }
                if let Some(elem) = self.types.ptr_elem(e.ty) {
                    let res = self.wrap_deref_safety(e, elem, ptr_name, span);
                    self.check_out_param_read(&res, span);
                    res
                } else {
                    e
                }
            }
            UnaryOp::Pos => {
                let e = self.check_expr(sub, expected);
                let non_opt = self.types.unwrap_optional(e.ty);
                let u = self.types.underlying_repr(non_opt);
                let (has_neg_ov, _) = self.with_speculative_probe(|this| {
                    let dummy = TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Int(0)),
                        ty: non_opt,
                        span,
                    };
                    this.try_unary_operator(OperatorKind::Neg, dummy, span)
                        .is_some()
                });
                let ok_pos = has_neg_ov
                    || self.types.is_int(u)
                    || self.types.is_float(u)
                    || self.types.vector_info(u).is_some_and(|(ve, _)| {
                        let vu = self.types.underlying_repr(ve);
                        self.types.is_int(vu) || self.types.is_float(vu)
                    });
                if !ok_pos {
                    self.err(
                        span,
                        format!("cannot apply unary `+` to `{}`", self.types.type_name(e.ty)),
                    );
                }
                e
            }
            UnaryOp::Neg => {
                if let ExprKind::IntLit(v, IntSuffix::None | IntSuffix::NonDecimal) = sub.kind
                    && v <= (1u128 << 127)
                    && expected.is_none_or(|et| {
                        let b = self.types.unwrap_distinct(self.types.unwrap_optional(et));
                        !matches!(
                            self.types.get(b).kind,
                            TypeKind::Int { .. } | TypeKind::Float { .. }
                        )
                    })
                {
                    let ty = if v <= 0x8000_0000 {
                        TypeId::INT
                    } else if v <= 0x8000_0000_0000_0000 {
                        TypeId::LONG
                    } else {
                        TypeId::INT128
                    };
                    return TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Int(v.wrapping_neg() as i128)),
                        ty,
                        span,
                    };
                }
                let e = self.check_expr(sub, expected);
                if self.types.is_optional(e.ty) {
                    return self.lift_one_opt(e, span, |this, inner| {
                        this.check_unary_typed(UnaryOp::Neg, inner, span)
                    });
                }
                self.check_unary_typed(UnaryOp::Neg, e, span)
            }
            UnaryOp::BitNot => {
                let e = self.check_expr(sub, expected);
                if self.types.is_optional(e.ty) {
                    return self.lift_one_opt(e, span, |this, inner| {
                        this.check_unary_typed(UnaryOp::BitNot, inner, span)
                    });
                }
                self.check_unary_typed(UnaryOp::BitNot, e, span)
            }
            UnaryOp::LogNot => {
                let e = self.check_expr(sub, None);
                if self.types.is_optional(e.ty) {
                    return self.lift_one_opt(e, span, |this, inner| {
                        this.check_unary_typed(UnaryOp::LogNot, inner, span)
                    });
                }
                self.check_unary_typed(UnaryOp::LogNot, e, span)
            }
            UnaryOp::PreInc | UnaryOp::PreDec | UnaryOp::PostInc | UnaryOp::PostDec => {
                let eval_sub: Option<Expr> = if let ExprKind::CtEval(inner) = &sub.kind {
                    self.eval_const_str_name(inner)
                        .filter(|s| !s.contains("::"))
                        .map(|s| Expr {
                            kind: ExprKind::Ident(s),
                            span: sub.span,
                        })
                } else {
                    None
                };
                let sub = eval_sub.as_ref().unwrap_or(sub);
                if let ExprKind::Ident(name) = &sub.kind
                    && let Some(binding) = self
                        .macro_expr_frames
                        .last()
                        .and_then(|f| f.get(name))
                        .and_then(|o| o.as_ref())
                        .cloned()
                {
                    return self.with_macro_binding_context(&binding, |this| {
                        this.check_unary(op, &binding.expr, expected, span)
                    });
                }
                let delta = if matches!(op, UnaryOp::PreInc | UnaryOp::PostInc) {
                    1
                } else {
                    -1
                };
                let is_post = matches!(op, UnaryOp::PostInc | UnaryOp::PostDec);
                if let Some(ct_res) = self.try_check_ct_inc_dec(sub, delta, is_post, expected, span)
                {
                    return ct_res;
                }
                if let ExprKind::Index {
                    base,
                    index,
                    from_end,
                } = &sub.kind
                    && let Some(res) = self
                        .try_check_op_index_inc_dec(base, index, *from_end, delta, is_post, span)
                {
                    return res;
                }
                let Ok(e) = self.check_lvalue_for_mutation(sub, span) else {
                    return TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Int(0)),
                        ty: expected.unwrap_or(TypeId::INT),
                        span,
                    };
                };
                self.check_out_param_read(&e, span);
                self.check_lvalue_write_allowed(&e, span);
                if let TypedExprKind::VectorSwizzle {
                    ref base,
                    ref lanes,
                } = e.kind
                {
                    if !self.is_mutable_lvalue(base) {
                        self.err(span, "cannot increment/decrement non-lvalue vector swizzle");
                    }
                    let swiz_ty = e.ty;
                    let elem_ty = self
                        .types
                        .vector_info(swiz_ty)
                        .map(|(et, _)| et)
                        .unwrap_or(TypeId::INT);
                    let (mut setup, base_once) = self.stabilize_lvalue((**base).clone(), span);
                    let cur = TypedExpr {
                        kind: TypedExprKind::VectorSwizzle {
                            base: Box::new(base_once.clone()),
                            lanes: lanes.clone(),
                        },
                        ty: swiz_ty,
                        span,
                    };
                    let old_lid = self.alloc_local(String::from("__sw_old"), swiz_ty, false);
                    setup.push(TypedStmt {
                        kind: TypedStmtKind::VarInit {
                            local: old_lid,
                            init: Some(cur),
                            zero_init: false,
                        },
                        span,
                    });
                    let old_ref = TypedExpr {
                        kind: TypedExprKind::Local(old_lid),
                        ty: swiz_ty,
                        span,
                    };
                    let step_scalar = TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Int(1)),
                        ty: TypeId::INT,
                        span,
                    };
                    let step_coerced = self.coerce_expr(step_scalar, elem_ty);
                    let step_vec = TypedExpr {
                        kind: TypedExprKind::VectorSplat(Box::new(step_coerced)),
                        ty: swiz_ty,
                        span,
                    };
                    let bin_op = if delta > 0 {
                        BinaryOp::Add
                    } else {
                        BinaryOp::Sub
                    };
                    let updated = TypedExpr {
                        kind: TypedExprKind::Binary {
                            op: bin_op,
                            lhs: Box::new(old_ref.clone()),
                            rhs: Box::new(step_vec),
                        },
                        ty: swiz_ty,
                        span,
                    };
                    let new_lid = self.alloc_local(String::from("__sw_new"), swiz_ty, false);
                    setup.push(TypedStmt {
                        kind: TypedStmtKind::VarInit {
                            local: new_lid,
                            init: Some(updated),
                            zero_init: false,
                        },
                        span,
                    });
                    let new_ref = TypedExpr {
                        kind: TypedExprKind::Local(new_lid),
                        ty: swiz_ty,
                        span,
                    };
                    let write_back = TypedExpr {
                        kind: TypedExprKind::VectorSwizzleAssign {
                            base: Box::new(base_once),
                            lanes: lanes.clone(),
                            rhs: Box::new(new_ref.clone()),
                        },
                        ty: swiz_ty,
                        span,
                    };
                    setup.push(TypedStmt {
                        kind: TypedStmtKind::Expr(write_back),
                        span,
                    });
                    return TypedExpr {
                        kind: TypedExprKind::BlockExpr {
                            stmts: setup,
                            value: Some(Box::new(if is_post { old_ref } else { new_ref })),
                        },
                        ty: swiz_ty,
                        span,
                    };
                }
                let ty = e.ty;
                if !self.is_mutable_lvalue(&e) {
                    self.err(span, "cannot increment/decrement non-lvalue expression");
                }
                let unw_inc = self.types.unwrap_distinct(self.types.unwrap_optional(ty));
                let u_inc = self.types.underlying_repr(unw_inc);
                let ok_inc = !matches!(self.types.get(unw_inc).kind, TypeKind::Bitstruct(_))
                    && (self.types.is_int(u_inc)
                        || self.types.is_float(u_inc)
                        || self.types.is_ptr(u_inc)
                        || self.types.vector_info(u_inc).is_some_and(|(ve, _)| {
                            let vu = self.types.underlying_repr(ve);
                            self.types.is_int(vu)
                                || self.types.is_float(vu)
                                || self.types.is_ptr(vu)
                        }));
                if !ok_inc {
                    self.err(
                        span,
                        format!("cannot increment/decrement `{}`", self.types.type_name(ty)),
                    );
                }
                if let Some((ve, _)) = self.types.vector_info(u_inc)
                    && self.types.is_ptr(ve)
                {
                    let (mut setup, l_once) = self.stabilize_lvalue(e, span);
                    let old_lid = self.alloc_local(String::from("__pvec_old"), ty, false);
                    setup.push(TypedStmt {
                        kind: TypedStmtKind::VarInit {
                            local: old_lid,
                            init: Some(l_once.clone()),
                            zero_init: false,
                        },
                        span,
                    });
                    let old_ref = TypedExpr {
                        kind: TypedExprKind::Local(old_lid),
                        ty,
                        span,
                    };
                    let bin_op = if delta > 0 {
                        BinaryOp::Add
                    } else {
                        BinaryOp::Sub
                    };
                    let one = TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Int(1)),
                        ty: TypeId::INT,
                        span,
                    };
                    let next_val = self.check_vector_binary(bin_op, old_ref.clone(), one, span);
                    let new_lid = self.alloc_local(String::from("__pvec_new"), ty, false);
                    setup.push(TypedStmt {
                        kind: TypedStmtKind::VarInit {
                            local: new_lid,
                            init: Some(next_val),
                            zero_init: false,
                        },
                        span,
                    });
                    let new_ref = TypedExpr {
                        kind: TypedExprKind::Local(new_lid),
                        ty,
                        span,
                    };
                    setup.push(TypedStmt {
                        kind: TypedStmtKind::Expr(TypedExpr {
                            kind: TypedExprKind::Assign {
                                lhs: Box::new(l_once),
                                rhs: Box::new(new_ref.clone()),
                            },
                            ty,
                            span,
                        }),
                        span,
                    });
                    return TypedExpr {
                        kind: TypedExprKind::BlockExpr {
                            stmts: setup,
                            value: Some(Box::new(if is_post { old_ref } else { new_ref })),
                        },
                        ty,
                        span,
                    };
                }
                TypedExpr {
                    kind: TypedExprKind::IncDec {
                        target: Box::new(e),
                        delta,
                        is_post,
                    },
                    ty,
                    span,
                }
            }
        }
    }

    fn check_unary_typed(&mut self, op: UnaryOp, e: TypedExpr, span: Span) -> TypedExpr {
        match op {
            UnaryOp::Neg => {
                if let Some(op_call) = self.try_unary_operator(OperatorKind::Neg, e.clone(), span) {
                    return op_call;
                }
                let u = self.types.underlying_repr(e.ty);
                let ok_neg = self.types.is_int(u)
                    || self.types.is_float(u)
                    || self.types.vector_info(u).is_some_and(|(ve, _)| {
                        let vu = self.types.underlying_repr(ve);
                        self.types.is_int(vu) || self.types.is_float(vu)
                    });
                if !ok_neg {
                    self.err(
                        span,
                        format!("cannot apply unary `-` to `{}`", self.types.type_name(e.ty)),
                    );
                }
                let ty = self.promote_arith_type(e.ty);
                let e = self.coerce_expr(e, ty);
                TypedExpr {
                    kind: TypedExprKind::Unary {
                        op: TypedUnaryOp::Neg,
                        expr: Box::new(e),
                    },
                    ty,
                    span,
                }
            }
            UnaryOp::BitNot => {
                if let Some(op_call) =
                    self.try_unary_operator(OperatorKind::BitNot, e.clone(), span)
                {
                    return op_call;
                }
                let ty = e.ty;
                let u = self.types.underlying_repr(ty);
                let unw = self.types.unwrap_distinct(ty);
                let is_bs = matches!(self.types.get(unw).kind, TypeKind::Bitstruct(_));
                let ok_bitnot = self.types.is_int(u)
                    || self.types.is_bool(u)
                    || is_bs
                    || self.types.vector_info(u).is_some_and(|(ve, _)| {
                        let vu = self.types.underlying_repr(ve);
                        self.types.is_int(vu) || self.types.is_bool(vu)
                    });
                if !ok_bitnot {
                    let name = if matches!(e.kind, TypedExprKind::StringLit(_)) {
                        String::from("String")
                    } else {
                        self.canonical_type_short_name(ty)
                    };
                    self.err(span, format!("Cannot bit negate '{name}'."));
                }
                // C3: `~` on a constant or compound-literal bitstruct (`~(Flags){}`, `~FLAGS`)
                // inverts only the declared bitstruct fields, whereas runtime `~flags` inverts all backing bits.
                let is_const_bs = is_bs
                    && (matches!(
                        e.kind,
                        TypedExprKind::Const(_) | TypedExprKind::StructLit { .. }
                    ) || matches!(e.kind, TypedExprKind::Local(lid) if self.local_const_vals.contains_key(&lid))
                        || matches!(e.kind, TypedExprKind::Global(gid) if self.globals[gid.0 as usize].is_const));
                if is_const_bs
                    && let TypeKind::Bitstruct(ref bl) = self.types.get(unw).kind.clone()
                    && let Some((bits, _)) = self.types.int_info(bl.backing)
                    && bits <= 64
                {
                    let mut mask = 0u64;
                    for &(_, _, lo, w) in &bl.fields {
                        if w >= 64 {
                            mask = u64::MAX;
                        } else if w > 0 && lo < 64 {
                            mask |= ((1u64 << w) - 1) << lo;
                        }
                    }
                    let inv = TypedExpr {
                        kind: TypedExprKind::Unary {
                            op: TypedUnaryOp::BitNot,
                            expr: Box::new(e),
                        },
                        ty,
                        span,
                    };
                    return TypedExpr {
                        kind: TypedExprKind::Binary {
                            op: BinaryOp::BitAnd,
                            lhs: Box::new(inv),
                            rhs: Box::new(TypedExpr {
                                kind: TypedExprKind::Const(ConstVal::Uint(u128::from(mask))),
                                ty,
                                span,
                            }),
                        },
                        ty,
                        span,
                    };
                }
                let res_ty = self.promote_arith_type(ty);
                let e = self.coerce_expr(e, res_ty);
                TypedExpr {
                    kind: TypedExprKind::Unary {
                        op: TypedUnaryOp::BitNot,
                        expr: Box::new(e),
                    },
                    ty: res_ty,
                    span,
                }
            }
            UnaryOp::LogNot => {
                let unw_ln = self.types.unwrap_distinct(e.ty);
                if matches!(
                    self.types.get(unw_ln).kind,
                    TypeKind::Struct(_) | TypeKind::Array { .. } | TypeKind::Void
                ) {
                    self.err(
                        span,
                        format!("cannot apply `!` to `{}`", self.types.type_name(e.ty)),
                    );
                }
                if let Some((elem_ty, len)) = self.types.vector_info(e.ty) {
                    let bvec_ty = self.types.make_vector(TypeId::BOOL, len);
                    let as_bvec = if self.types.is_bool(self.types.underlying_repr(elem_ty)) {
                        e
                    } else {
                        let from = e.ty;
                        TypedExpr {
                            kind: TypedExprKind::Cast {
                                expr: Box::new(e),
                                from,
                                to: bvec_ty,
                            },
                            ty: bvec_ty,
                            span,
                        }
                    };
                    return TypedExpr {
                        kind: TypedExprKind::Unary {
                            op: TypedUnaryOp::LogNot,
                            expr: Box::new(as_bvec),
                        },
                        ty: bvec_ty,
                        span,
                    };
                }
                let e = self.coerce_to_bool(e);
                TypedExpr {
                    kind: TypedExprKind::Unary {
                        op: TypedUnaryOp::LogNot,
                        expr: Box::new(e),
                    },
                    ty: TypeId::BOOL,
                    span,
                }
            }
            _ => e,
        }
    }

    /// An operand already failed. Use the surrounding type for recovery so
    /// neither the operator nor its consumer diagnoses a placeholder type.
    fn failed_binary(&self, expected: Option<TypeId>, span: Span) -> TypedExpr {
        let ty = expected.unwrap_or(TypeId::INT);
        TypedExpr {
            kind: TypedExprKind::Const(self.zero_const(ty)),
            ty,
            span,
        }
    }

    pub(super) fn check_binary(
        &mut self,
        op: BinaryOp,
        lhs: &Expr,
        rhs: &Expr,
        expected: Option<TypeId>,
        span: Span,
    ) -> TypedExpr {
        if matches!(op, BinaryOp::CtAnd | BinaryOp::CtOr) {
            return self.check_ct_and_or(op == BinaryOp::CtAnd, lhs, rhs, span);
        }
        if op == BinaryOp::CtConcat {
            return self.check_ct_concat(lhs, rhs, expected, span);
        }
        let before_operands = self.errors.len();
        if matches!(op, BinaryOp::LogAnd | BinaryOp::LogOr) {
            let l = self.check_expr(lhs, None);
            let r = if op == BinaryOp::LogAnd {
                let mut narrows = Vec::new();
                self.collect_try_opt_locals(lhs, &mut narrows);
                if narrows.is_empty() {
                    self.check_expr(rhs, None)
                } else {
                    let saved = self.unwrapped_opt_locals.clone();
                    for (lid, inner) in narrows {
                        self.unwrapped_opt_locals.insert(lid, inner);
                    }
                    let rv = self.check_expr(rhs, None);
                    self.unwrapped_opt_locals = saved;
                    rv
                }
            } else {
                self.check_expr(rhs, None)
            };
            if self.errors.len() != before_operands {
                return self.failed_binary(expected.or(Some(TypeId::BOOL)), span);
            }
            if self.types.is_optional(l.ty) || self.types.is_optional(r.ty) {
                return self.lift_logical_opt(op, l, r, span);
            }
            let l = self.coerce_to_bool(l);
            let r = self.coerce_to_bool(r);
            return TypedExpr {
                kind: TypedExprKind::Binary {
                    op,
                    lhs: Box::new(l),
                    rhs: Box::new(r),
                },
                ty: TypeId::BOOL,
                span,
            };
        }
        let enum_hint = expected
            .map(|t| self.types.unwrap_optional(t))
            .filter(|&t| {
                matches!(
                    self.types.get(self.types.unwrap_distinct(t)).kind,
                    TypeKind::Enum(_)
                )
            });
        if matches!(lhs.kind, ExprKind::InitList(_)) && !matches!(rhs.kind, ExprKind::InitList(_)) {
            let r = self.check_expr(rhs, enum_hint);
            let r_unwrapped = self.types.unwrap_optional(r.ty);
            let l = self.check_expr(lhs, Some(r_unwrapped));
            if self.errors.len() != before_operands {
                return self.failed_binary(expected, span);
            }
            return self.check_binary_typed(op, l, r, span);
        }
        let l = self.check_expr(lhs, enum_hint);
        let l_unwrapped = self.types.unwrap_optional(l.ty);
        let custom_op_rhs_ty = if matches!(
            self.types.get(l_unwrapped).kind,
            TypeKind::Distinct { .. } | TypeKind::Struct(_)
        ) && let Some(ok) = binary_op_to_kind(op)
        {
            let lookup_k = |k: OperatorKind| {
                self.operators
                    .get(&(l_unwrapped, k))
                    .or_else(|| self.symmetric_ops.get(&(l_unwrapped, k)))
                    .and_then(|v| v.first().copied())
            };
            let fid_opt = lookup_k(ok).or_else(|| {
                if ok == OperatorKind::Ne {
                    lookup_k(OperatorKind::Eq)
                } else {
                    None
                }
            });
            fid_opt.map(|fid| {
                self.fn_sigs
                    .get(fid.0 as usize)
                    .and_then(|s| s.params.get(1))
                    .map(|p| p.ty)
            })
        } else {
            None
        };
        let has_custom_op = custom_op_rhs_ty.is_some();
        let rhs_arg = self.vaarg_source(rhs);
        let rhs_eff = self.resolve_macro_expr_kind(rhs_arg.as_ref().unwrap_or(rhs));
        let rhs_is_enum_ident = matches!(rhs_eff.kind, ExprKind::Ident(_))
            && matches!(
                self.types.get(self.types.unwrap_distinct(l_unwrapped)).kind,
                TypeKind::Enum(_)
            );
        let rhs_infer_from_l = matches!(rhs_eff.kind, ExprKind::InitList(_))
            || rhs_is_enum_ident
            || (matches!(rhs_eff.kind, ExprKind::StringLit(_) | ExprKind::BytesLit(_))
                && (self.types.is_ptr(l_unwrapped)
                    || self.types.is_slice(l_unwrapped)
                    || self.types.array_info(l_unwrapped).is_some()));
        let r_expected = if let Some(op_pty) = custom_op_rhs_ty {
            if matches!(rhs_eff.kind, ExprKind::InitList(_)) {
                op_pty.or(enum_hint).or(Some(l_unwrapped))
            } else if rhs_infer_from_l {
                enum_hint.or(Some(l_unwrapped))
            } else {
                None
            }
        } else if !has_custom_op && rhs_infer_from_l {
            enum_hint.or(Some(l_unwrapped))
        } else if !has_custom_op
            && !matches!(op, BinaryOp::Shl | BinaryOp::Shr)
            && matches!(self.types.get(l_unwrapped).kind, TypeKind::Int { .. })
            && let ExprKind::IntLit(v, IntSuffix::None | IntSuffix::NonDecimal) = rhs_eff.kind
        {
            let prom = self.promote_arith_type(l_unwrapped);
            let fits = match self.types.get(prom).kind {
                TypeKind::Int { bits, signed } => {
                    let max = if signed {
                        (1u128 << (bits - 1)) - 1
                    } else if bits >= 128 {
                        u128::MAX
                    } else {
                        (1u128 << bits) - 1
                    };
                    v <= max
                }
                _ => false,
            };
            if fits {
                enum_hint.or(Some(prom))
            } else {
                enum_hint
            }
        } else {
            enum_hint
        };
        let r = self.check_expr(rhs, r_expected);
        if self.errors.len() != before_operands {
            return self.failed_binary(expected, span);
        }
        if !self.types.is_optional(l.ty)
            && !self.types.is_optional(r.ty)
            && let Some(mac_res) = self.try_binary_macro_operator(op, lhs, rhs, l.ty, r.ty, span)
        {
            return mac_res;
        }
        self.check_binary_typed(op, l, r, span)
    }

    fn try_binary_macro_operator(
        &mut self,
        op: BinaryOp,
        lhs_ast: &Expr,
        rhs_ast: &Expr,
        lty: TypeId,
        rty: TypeId,
        span: Span,
    ) -> Option<TypedExpr> {
        let ok = binary_op_to_kind(op)?;
        let try_list = |this: &mut Self,
                        recv_ty: TypeId,
                        arg_ty: TypeId,
                        kind: OperatorKind,
                        sym: bool|
         -> Option<(String, usize, MacroDecl)> {
            let entries = this.macro_operators.get(&(recv_ty, kind, sym))?.clone();
            let unw_arg = this.types.unwrap_inline_distinct(arg_ty);
            for (mmod, munit, mdecl) in &entries {
                let Some(p1) = mdecl.params.get(1) else {
                    continue;
                };
                if let Some(p1_ty) = this.resolve_macro_param_ty(mmod, p1) {
                    if p1_ty == arg_ty || p1_ty == unw_arg {
                        return Some((mmod.clone(), *munit, mdecl.clone()));
                    }
                } else {
                    return Some((mmod.clone(), *munit, mdecl.clone()));
                }
            }
            let mut conv_matches: Vec<(String, usize, MacroDecl, TypeId)> = Vec::new();
            for (mmod, munit, mdecl) in entries {
                let Some(p1) = mdecl.params.get(1) else {
                    continue;
                };
                if let Some(p1_ty) = this.resolve_macro_param_ty(&mmod, p1)
                    && this.can_implicitly_convert(arg_ty, p1_ty)
                    && !conv_matches.iter().any(|(_, _, _, t)| *t == p1_ty)
                {
                    conv_matches.push((mmod, munit, mdecl, p1_ty));
                }
            }
            if conv_matches.len() > 1 {
                this.err(
                    span,
                    "This operator expression is ambiguous and has more than one candidate method.",
                );
            }
            conv_matches
                .into_iter()
                .next()
                .map(|(m, u, d, _)| (m, u, d))
        };
        let lookup_pair = |this: &mut Self, kind: OperatorKind| {
            if let Some(hit) = try_list(this, lty, rty, kind, false)
                .or_else(|| try_list(this, lty, rty, kind, true))
            {
                return Some((hit, false));
            }
            if let Some(hit) = try_list(this, rty, lty, kind, true) {
                return Some((hit, true));
            }
            None
        };
        let (found, invert) = if let Some(hit) = lookup_pair(self, ok) {
            (hit, false)
        } else if ok == OperatorKind::Ne
            && let Some(hit) = lookup_pair(self, OperatorKind::Eq)
        {
            (hit, true)
        } else {
            return None;
        };
        let ((mmod, munit, mdecl), swapped) = found;
        let (first_ast, second_ast) = if swapped {
            (rhs_ast, lhs_ast)
        } else {
            (lhs_ast, rhs_ast)
        };
        let args = alloc::vec![
            CallArg {
                name: None,
                name_expr: None,
                is_splat: false,
                value: first_ast.clone(),
                span: first_ast.span,
                text: String::new(),
            },
            CallArg {
                name: None,
                name_expr: None,
                is_splat: false,
                value: second_ast.clone(),
                span: second_ast.span,
                text: String::new(),
            },
        ];
        let res = self.expand_macro_call((&mmod, munit), &mdecl, None, &args, None, None, span);
        if invert {
            let b = self.coerce_to_bool(res);
            Some(TypedExpr {
                kind: TypedExprKind::Unary {
                    op: TypedUnaryOp::LogNot,
                    expr: Box::new(b),
                },
                ty: TypeId::BOOL,
                span,
            })
        } else {
            Some(res)
        }
    }

    fn lift_logical_opt(
        &mut self,
        op: BinaryOp,
        l: TypedExpr,
        r: TypedExpr,
        span: Span,
    ) -> TypedExpr {
        let is_and = op == BinaryOp::LogAnd;
        let opt_bool = self.types.make_optional(TypeId::BOOL);
        let out_lid = self.alloc_local(String::from("__opt_logic"), opt_bool, false);
        let out_ref = TypedExpr {
            kind: TypedExprKind::Local(out_lid),
            ty: opt_bool,
            span,
        };
        let eval_r_stmt = if self.types.is_optional(r.ty) {
            let r_lid = self.alloc_local(String::from("__opt_logic_r"), r.ty, false);
            let r_oty = r.ty;
            let r_inner = self.types.unwrap_optional(r_oty);
            let r_val_bool = self.coerce_to_bool(TypedExpr {
                kind: TypedExprKind::OptionalVal(Box::new(TypedExpr {
                    kind: TypedExprKind::Local(r_lid),
                    ty: r_oty,
                    span,
                })),
                ty: r_inner,
                span,
            });
            let ok_stmt = TypedStmt {
                kind: TypedStmtKind::Expr(TypedExpr {
                    kind: TypedExprKind::Assign {
                        lhs: Box::new(out_ref.clone()),
                        rhs: Box::new(TypedExpr {
                            kind: TypedExprKind::OptionalOk(Box::new(r_val_bool)),
                            ty: opt_bool,
                            span,
                        }),
                    },
                    ty: opt_bool,
                    span,
                }),
                span,
            };
            TypedStmt {
                kind: TypedStmtKind::Block(alloc::vec![
                    TypedStmt {
                        kind: TypedStmtKind::VarInit {
                            local: r_lid,
                            init: Some(r),
                            zero_init: false,
                        },
                        span,
                    },
                    make_opt_fault_branch(r_lid, r_oty, &out_ref, opt_bool, ok_stmt, span),
                ]),
                span,
            }
        } else {
            let rb = self.coerce_to_bool(r);
            TypedStmt {
                kind: TypedStmtKind::Expr(TypedExpr {
                    kind: TypedExprKind::Assign {
                        lhs: Box::new(out_ref.clone()),
                        rhs: Box::new(TypedExpr {
                            kind: TypedExprKind::OptionalOk(Box::new(rb)),
                            ty: opt_bool,
                            span,
                        }),
                    },
                    ty: opt_bool,
                    span,
                }),
                span,
            }
        };

        let short_stmt = TypedStmt {
            kind: TypedStmtKind::Expr(TypedExpr {
                kind: TypedExprKind::Assign {
                    lhs: Box::new(out_ref.clone()),
                    rhs: Box::new(TypedExpr {
                        kind: TypedExprKind::OptionalOk(Box::new(TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Bool(!is_and)),
                            ty: TypeId::BOOL,
                            span,
                        })),
                        ty: opt_bool,
                        span,
                    }),
                },
                ty: opt_bool,
                span,
            }),
            span,
        };

        let check_l = if self.types.is_optional(l.ty) {
            let l_lid = self.alloc_local(String::from("__opt_logic_l"), l.ty, false);
            let l_oty = l.ty;
            let l_inner = self.types.unwrap_optional(l_oty);
            let l_bool = self.coerce_to_bool(TypedExpr {
                kind: TypedExprKind::OptionalVal(Box::new(TypedExpr {
                    kind: TypedExprKind::Local(l_lid),
                    ty: l_oty,
                    span,
                })),
                ty: l_inner,
                span,
            });
            let (then_b, else_b) = if is_and {
                (eval_r_stmt, short_stmt)
            } else {
                (short_stmt, eval_r_stmt)
            };
            let ok_stmt = TypedStmt {
                kind: TypedStmtKind::If {
                    label_id: None,
                    cond: l_bool,
                    then_br: Box::new(then_b),
                    else_br: Some(Box::new(else_b)),
                },
                span,
            };
            TypedStmt {
                kind: TypedStmtKind::Block(alloc::vec![
                    TypedStmt {
                        kind: TypedStmtKind::VarInit {
                            local: l_lid,
                            init: Some(l),
                            zero_init: false,
                        },
                        span,
                    },
                    make_opt_fault_branch(l_lid, l_oty, &out_ref, opt_bool, ok_stmt, span),
                ]),
                span,
            }
        } else {
            let l_bool = self.coerce_to_bool(l);
            let (then_b, else_b) = if is_and {
                (eval_r_stmt, short_stmt)
            } else {
                (short_stmt, eval_r_stmt)
            };
            TypedStmt {
                kind: TypedStmtKind::If {
                    label_id: None,
                    cond: l_bool,
                    then_br: Box::new(then_b),
                    else_br: Some(Box::new(else_b)),
                },
                span,
            }
        };

        TypedExpr {
            kind: TypedExprKind::BlockExpr {
                stmts: alloc::vec![
                    TypedStmt {
                        kind: TypedStmtKind::VarInit {
                            local: out_lid,
                            init: None,
                            zero_init: true,
                        },
                        span,
                    },
                    check_l,
                ],
                value: Some(Box::new(out_ref)),
            },
            ty: opt_bool,
            span,
        }
    }

    fn check_vector_binary(
        &mut self,
        op: BinaryOp,
        l: TypedExpr,
        r: TypedExpr,
        span: Span,
    ) -> TypedExpr {
        // Pointer vector +/- int vector (or scalar int) scales by element size.
        if let Some((le, len)) = self.types.vector_info(l.ty)
            && let Some(pointee) = self.types.ptr_elem(le)
            && matches!(op, BinaryOp::Add | BinaryOp::Sub)
        {
            let esz = self.types.size_of(pointee).max(1) as i128;
            // `ptr_vec - ptr_vec` -> `sz[<N>]` element difference.
            if op == BinaryOp::Sub
                && let Some((re, rlen)) = self.types.vector_info(r.ty)
                && rlen == len
                && self.types.is_ptr(re)
            {
                let (stmts, al, bl) = self.materialize_vec_pair(l, r, span);
                let mut lanes = Vec::with_capacity(len as usize);
                for i in 0..len {
                    let ai = self.vec_lane_expr(al, le, len, i, span);
                    let bi = self.vec_lane_expr(bl, re, len, i, span);
                    let diff_bytes = TypedExpr {
                        kind: TypedExprKind::Binary {
                            op: BinaryOp::Sub,
                            lhs: Box::new(TypedExpr {
                                kind: TypedExprKind::Cast {
                                    expr: Box::new(ai),
                                    from: le,
                                    to: TypeId::ISZ,
                                },
                                ty: TypeId::ISZ,
                                span,
                            }),
                            rhs: Box::new(TypedExpr {
                                kind: TypedExprKind::Cast {
                                    expr: Box::new(bi),
                                    from: re,
                                    to: TypeId::ISZ,
                                },
                                ty: TypeId::ISZ,
                                span,
                            }),
                        },
                        ty: TypeId::ISZ,
                        span,
                    };
                    lanes.push(if esz > 1 {
                        TypedExpr {
                            kind: TypedExprKind::Binary {
                                op: BinaryOp::Div,
                                lhs: Box::new(diff_bytes),
                                rhs: Box::new(TypedExpr {
                                    kind: TypedExprKind::Const(ConstVal::Int(esz)),
                                    ty: TypeId::ISZ,
                                    span,
                                }),
                            },
                            ty: TypeId::ISZ,
                            span,
                        }
                    } else {
                        diff_bytes
                    });
                }
                let out_ty = self.types.make_vector(TypeId::ISZ, len);
                return TypedExpr {
                    kind: TypedExprKind::BlockExpr {
                        stmts,
                        value: Some(Box::new(TypedExpr {
                            kind: TypedExprKind::ArrayLit(lanes),
                            ty: out_ty,
                            span,
                        })),
                    },
                    ty: out_ty,
                    span,
                };
            }
            // `ptr_vec +/- int_vec` or `ptr_vec +/- int` -> `ptr_vec`.
            let r_is_int_vec = self
                .types
                .vector_info(r.ty)
                .is_some_and(|(re, rlen)| rlen == len && self.types.is_int(re));
            if r_is_int_vec || self.types.is_int(r.ty) {
                let ivec_ty = self.types.make_vector(TypeId::ISZ, len);
                let rv = self.coerce_vector_operand(r, ivec_ty);
                let out_ty = l.ty;
                let (stmts, al, bl) = self.materialize_vec_pair(l, rv, span);
                let mut lanes = Vec::with_capacity(len as usize);
                for i in 0..len {
                    let ai = self.vec_lane_expr(al, le, len, i, span);
                    let bi = self.vec_lane_expr(bl, TypeId::ISZ, len, i, span);
                    let scaled = if esz > 1 {
                        TypedExpr {
                            kind: TypedExprKind::Binary {
                                op: BinaryOp::Mul,
                                lhs: Box::new(bi),
                                rhs: Box::new(TypedExpr {
                                    kind: TypedExprKind::Const(ConstVal::Int(esz)),
                                    ty: TypeId::ISZ,
                                    span,
                                }),
                            },
                            ty: TypeId::ISZ,
                            span,
                        }
                    } else {
                        bi
                    };
                    lanes.push(TypedExpr {
                        kind: TypedExprKind::Binary {
                            op,
                            lhs: Box::new(ai),
                            rhs: Box::new(scaled),
                        },
                        ty: le,
                        span,
                    });
                }
                return TypedExpr {
                    kind: TypedExprKind::BlockExpr {
                        stmts,
                        value: Some(Box::new(TypedExpr {
                            kind: TypedExprKind::ArrayLit(lanes),
                            ty: out_ty,
                            span,
                        })),
                    },
                    ty: out_ty,
                    span,
                };
            }
        }
        let (elem_ty, len) = match (self.types.vector_info(l.ty), self.types.vector_info(r.ty)) {
            (Some((e1, n1)), Some((e2, n2))) => {
                if n1 != n2 {
                    self.err(
                        span,
                        format!(
                            "cannot apply `{op:?}` to vectors of different lengths ({n1} vs {n2})"
                        ),
                    );
                    return TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Int(0)),
                        ty: if matches!(op, BinaryOp::Eq | BinaryOp::Ne) {
                            TypeId::BOOL
                        } else {
                            l.ty
                        },
                        span,
                    };
                }
                if matches!(op, BinaryOp::Shl | BinaryOp::Shr) {
                    (e1, n1)
                } else {
                    (self.common_arith_type(e1, e2), n1)
                }
            }
            (Some((e, n)), None) | (None, Some((e, n))) => {
                let other_ty = if self.types.is_vector(l.ty) {
                    r.ty
                } else {
                    l.ty
                };
                if let Some((_, arr_n)) = self.types.array_info(other_ty) {
                    if arr_n != n {
                        self.err(
                            span,
                            format!("vector/array length mismatch ({n} vs {arr_n})"),
                        );
                        return TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Int(0)),
                            ty: if matches!(op, BinaryOp::Eq | BinaryOp::Ne) {
                                TypeId::BOOL
                            } else {
                                l.ty
                            },
                            span,
                        };
                    }
                } else if let Some(sl_elem) = self.types.slice_elem(other_ty)
                    && (self.types.underlying_repr(sl_elem) == self.types.underlying_repr(e)
                        || self.can_implicitly_convert(sl_elem, e))
                {
                    // Allow slice -> vector coercion in vector binary ops (e.g. `x *= y[:2]`).
                } else if (self.types.is_aggregate(other_ty) && !self.types.is_int128(other_ty))
                    || self.types.is_non_inline_distinct(other_ty)
                {
                    self.err(
                        span,
                        format!(
                            "cannot apply `{op:?}` to `{}` and `{}`",
                            self.types.type_name(l.ty),
                            self.types.type_name(r.ty),
                        ),
                    );
                    return TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Int(0)),
                        ty: TypeId::BOOL,
                        span,
                    };
                }
                (e, n)
            }
            (None, None) => unreachable!(),
        };
        let vty = self.types.make_vector(elem_ty, len);
        if self.types.is_ptr(self.types.underlying_repr(elem_ty))
            && !matches!(op, BinaryOp::Eq | BinaryOp::Ne)
        {
            let msg = match op {
                BinaryOp::Div => format!(
                    "Cannot divide `{}` and `{}`.",
                    self.types.type_name(l.ty),
                    self.types.type_name(r.ty)
                ),
                BinaryOp::Mod => format!(
                    "Cannot calculate the remainder of `{}` and `{}`.",
                    self.types.type_name(l.ty),
                    self.types.type_name(r.ty)
                ),
                BinaryOp::Mul => format!(
                    "Cannot multiply `{}` and `{}`.",
                    self.types.type_name(l.ty),
                    self.types.type_name(r.ty)
                ),
                _ => format!(
                    "Operator `{op:?}` is not defined for `{}` and `{}`.",
                    self.types.type_name(l.ty),
                    self.types.type_name(r.ty)
                ),
            };
            self.err(span, msg);
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(0)),
                ty: vty,
                span,
            };
        }
        if self.types.is_float(elem_ty)
            && matches!(
                op,
                BinaryOp::BitAnd
                    | BinaryOp::BitOr
                    | BinaryOp::BitXor
                    | BinaryOp::Shl
                    | BinaryOp::Shr
            )
        {
            self.err(
                span,
                format!(
                    "bitwise/shift operator `{op:?}` cannot be applied to floating-point vector `{}`",
                    self.types.type_name(vty)
                ),
            );
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(0)),
                ty: vty,
                span,
            };
        }
        if matches!(op, BinaryOp::Shl | BinaryOp::Shr)
            && let Some((lbits, _)) = self.types.int_info(elem_ty)
        {
            return self.wrap_vector_shift_safety(op, l, r, vty, lbits, len, span);
        }
        let lv = self.coerce_vector_operand(l, vty);
        let rv = self.coerce_vector_operand(r, vty);
        let res_ty = if matches!(op, BinaryOp::Eq | BinaryOp::Ne) {
            TypeId::BOOL
        } else {
            vty
        };
        TypedExpr {
            kind: TypedExprKind::Binary {
                op,
                lhs: Box::new(lv),
                rhs: Box::new(rv),
            },
            ty: res_ty,
            span,
        }
    }

    /// Whether `ty` is a distinct type or a constset over an integer type.
    fn is_distinct_int(&self, ty: TypeId) -> bool {
        let distinct = match &self.types.get(ty).kind {
            TypeKind::Distinct { .. } => true,
            TypeKind::Enum(e) => e.is_constset,
            _ => false,
        };
        distinct && self.types.is_int(ty)
    }

    pub(super) fn check_binary_typed(
        &mut self,
        op: BinaryOp,
        l: TypedExpr,
        r: TypedExpr,
        span: Span,
    ) -> TypedExpr {
        let Some((l, r)) = self.type_untyped_list_operands(l, r, span) else {
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Bool(false)),
                ty: TypeId::BOOL,
                span,
            };
        };
        if self.types.is_optional(l.ty) || self.types.is_optional(r.ty) {
            return self.lift_binary_opt(op, l, r, span);
        }
        if l.ty == TypeId::VOID && self.is_diverging_expr(&l) && r.ty != TypeId::VOID {
            let dummy = self.check_init_list(&[], r.ty, span);
            let synth_l = TypedExpr {
                kind: TypedExprKind::BlockExpr {
                    stmts: alloc::vec![TypedStmt {
                        kind: TypedStmtKind::Expr(l),
                        span,
                    }],
                    value: Some(Box::new(dummy)),
                },
                ty: r.ty,
                span,
            };
            return self.check_binary_typed(op, synth_l, r, span);
        }
        if r.ty == TypeId::VOID && self.is_diverging_expr(&r) && l.ty != TypeId::VOID {
            let dummy = self.check_init_list(&[], l.ty, span);
            let synth_r = TypedExpr {
                kind: TypedExprKind::BlockExpr {
                    stmts: alloc::vec![TypedStmt {
                        kind: TypedStmtKind::Expr(r),
                        span,
                    }],
                    value: Some(Box::new(dummy)),
                },
                ty: l.ty,
                span,
            };
            return self.check_binary_typed(op, l, synth_r, span);
        }

        if let Some(op_call) = self.try_binary_operator(op, &l, &r, span) {
            return op_call;
        }

        // SIMD vector arithmetic, scalar broadcasts, and comparisons (`T[<N>]`)
        if self.types.is_vector(l.ty) || self.types.is_vector(r.ty) {
            return self.check_vector_binary(op, l, r, span);
        }

        // Pointer arithmetic: `ptr + int` / `ptr - int` / `ptr - ptr`
        if self.types.is_ptr(l.ty)
            && self.types.is_int(r.ty)
            && matches!(op, BinaryOp::Add | BinaryOp::Sub)
        {
            let pty = l.ty;
            let elem = self.types.ptr_elem(pty).unwrap_or(TypeId::CHAR);
            let esz = self.types.size_of(elem).max(1) as i128;
            let r64 = self.coerce_ptr_offset(r, op == BinaryOp::Sub, span);
            let scaled = if esz == 1 {
                r64
            } else {
                TypedExpr {
                    kind: TypedExprKind::Binary {
                        op: BinaryOp::Mul,
                        lhs: Box::new(r64),
                        rhs: Box::new(TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Int(esz)),
                            ty: TypeId::ISZ,
                            span,
                        }),
                    },
                    ty: TypeId::ISZ,
                    span,
                }
            };
            return TypedExpr {
                kind: TypedExprKind::Binary {
                    op,
                    lhs: Box::new(l),
                    rhs: Box::new(scaled),
                },
                ty: pty,
                span,
            };
        }
        // Commutative pointer arithmetic: `int + ptr`
        if self.types.is_int(l.ty) && self.types.is_ptr(r.ty) && op == BinaryOp::Add {
            let pty = r.ty;
            let elem = self.types.ptr_elem(pty).unwrap_or(TypeId::CHAR);
            let esz = self.types.size_of(elem).max(1) as i128;
            let l64 = self.coerce_ptr_offset(l, false, span);
            let scaled = if esz == 1 {
                l64
            } else {
                TypedExpr {
                    kind: TypedExprKind::Binary {
                        op: BinaryOp::Mul,
                        lhs: Box::new(l64),
                        rhs: Box::new(TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Int(esz)),
                            ty: TypeId::ISZ,
                            span,
                        }),
                    },
                    ty: TypeId::ISZ,
                    span,
                }
            };
            return TypedExpr {
                kind: TypedExprKind::Binary {
                    op: BinaryOp::Add,
                    lhs: Box::new(r),
                    rhs: Box::new(scaled),
                },
                ty: pty,
                span,
            };
        }
        if self.types.is_ptr(l.ty) && self.types.is_ptr(r.ty) && op == BinaryOp::Sub {
            let elem = self.types.ptr_elem(l.ty).unwrap_or(TypeId::CHAR);
            let esz = self.types.size_of(elem).max(1) as i128;
            let diff = TypedExpr {
                kind: TypedExprKind::Binary {
                    op: BinaryOp::Sub,
                    lhs: Box::new(l),
                    rhs: Box::new(r),
                },
                ty: TypeId::ISZ,
                span,
            };
            if esz == 1 {
                return diff;
            }
            return TypedExpr {
                kind: TypedExprKind::Binary {
                    op: BinaryOp::Div,
                    lhs: Box::new(diff),
                    rhs: Box::new(TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Int(esz)),
                        ty: TypeId::ISZ,
                        span,
                    }),
                },
                ty: TypeId::ISZ,
                span,
            };
        }

        // Comparisons
        if matches!(
            op,
            BinaryOp::Eq | BinaryOp::Ne | BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge
        ) {
            return self.check_comparison_typed(op, l, r, span);
        }

        // A non-inline enum exposes its ordinal through an explicit cast.
        // Only a declared operator can supply arithmetic for it.
        if [l.ty, r.ty].into_iter().any(|ty| {
            matches!(&self.types.get(self.types.unwrap_inline_distinct(ty)).kind,
                TypeKind::Enum(e) if !e.is_constset && !e.is_inline_backing)
        }) {
            let left = self.canonical_type_qname(l.ty);
            let right = self.canonical_type_qname(r.ty);
            self.err(
                span,
                match op {
                    BinaryOp::Add => format!("Cannot do the addition '{left}' + '{right}'."),
                    BinaryOp::Sub => {
                        format!("The subtraction '{left}' - '{right}' is not possible.")
                    }
                    _ => format!("Operator '{op:?}' is not defined for '{left}' and '{right}'."),
                },
            );
            return l;
        }

        // Shifts on a distinct or enum/constset integer type (`AsciiCharset << c`, `NSEventMask << type`)
        // preserve the left-hand type while coercing the shift amount to its underlying integer.
        if matches!(op, BinaryOp::Shl | BinaryOp::Shr)
            && matches!(
                self.types.get(l.ty).kind,
                TypeKind::Distinct { .. } | TypeKind::Enum(_)
            )
            && self.types.is_int(self.types.underlying_repr(l.ty))
        {
            let lty = l.ty;
            let shift_ty = self.types.underlying_repr(lty);
            let lhs_bits = self
                .types
                .int_info(shift_ty)
                .map(|(b, _)| b.max(32))
                .unwrap_or(32);
            return self.wrap_scalar_shift_safety(op, l, r, lty, shift_ty, lhs_bits, span);
        }
        // A distinct or constset integer combined with a constant integer keeps its type.
        if self.is_distinct_int(l.ty)
            && !self.is_distinct_int(r.ty)
            && self.types.is_int(r.ty)
            && matches!(
                r.kind,
                TypedExprKind::Const(ConstVal::Int(_) | ConstVal::Uint(_))
            )
        {
            let lty = l.ty;
            let r_coerced = TypedExpr {
                kind: TypedExprKind::Cast {
                    from: r.ty,
                    to: lty,
                    expr: Box::new(r),
                },
                ty: lty,
                span,
            };
            return TypedExpr {
                kind: TypedExprKind::Binary {
                    op,
                    lhs: Box::new(l),
                    rhs: Box::new(r_coerced),
                },
                ty: lty,
                span,
            };
        }
        if self.is_distinct_int(r.ty)
            && !self.is_distinct_int(l.ty)
            && self.types.is_int(l.ty)
            && matches!(
                l.kind,
                TypedExprKind::Const(ConstVal::Int(_) | ConstVal::Uint(_))
            )
        {
            let rty = r.ty;
            let l_coerced = TypedExpr {
                kind: TypedExprKind::Cast {
                    from: l.ty,
                    to: rty,
                    expr: Box::new(l),
                },
                ty: rty,
                span,
            };
            return TypedExpr {
                kind: TypedExprKind::Binary {
                    op,
                    lhs: Box::new(l_coerced),
                    rhs: Box::new(r),
                },
                ty: rty,
                span,
            };
        }

        if matches!(op, BinaryOp::Shl | BinaryOp::Shr)
            && let Some((lbits, _)) = self.types.int_info(l.ty)
            && self.types.is_int(r.ty)
        {
            let res_ty = if lbits < 32 { TypeId::INT } else { l.ty };
            let lhs_bits = lbits.max(32);
            let lname = self.types.type_name(res_ty);
            let wide =
                |n: String| format!("The shift ({n}) is not less than the bitsize of '{lname}'.");
            let msg = match self.fold_const(&r) {
                Some(ConstVal::Int(n)) if n < 0 => {
                    Some(String::from("A shift must be a positive number."))
                }
                Some(ConstVal::Int(n)) if n >= lhs_bits.into() => Some(wide(format!("{n}"))),
                Some(ConstVal::Uint(n)) if n >= lhs_bits.into() => Some(wide(format!("{n}"))),
                _ => None,
            };
            if let Some(msg) = msg {
                self.err(r.span, msg);
            }
            return self.wrap_scalar_shift_safety(op, l, r, res_ty, res_ty, lhs_bits, span);
        }
        let l_u = self.types.underlying_repr(l.ty);
        let r_u = self.types.underlying_repr(r.ty);
        let ok_arith = (self.types.is_int(l_u)
            || self.types.is_float(l_u)
            || self.types.is_bool(l_u)
            || matches!(
                self.types.get(self.types.unwrap_distinct(l.ty)).kind,
                TypeKind::Bitstruct(_)
            ))
            && (self.types.is_int(r_u)
                || self.types.is_float(r_u)
                || self.types.is_bool(r_u)
                || matches!(
                    self.types.get(self.types.unwrap_distinct(r.ty)).kind,
                    TypeKind::Bitstruct(_)
                ));
        if !ok_arith {
            self.err(
                span,
                format!(
                    "binary operator `{op:?}` cannot be applied to `{}` and `{}`",
                    self.types.type_name(l.ty),
                    self.types.type_name(r.ty)
                ),
            );
        }
        let common = self.promote_arith_type(self.common_arith_type(l.ty, r.ty));
        if self.types.is_float(common)
            && matches!(
                op,
                BinaryOp::BitAnd
                    | BinaryOp::BitOr
                    | BinaryOp::BitXor
                    | BinaryOp::Shl
                    | BinaryOp::Shr
            )
        {
            self.err(
                span,
                format!(
                    "bitwise/shift operator `{op:?}` cannot be applied to floating-point type `{}`",
                    self.types.type_name(common)
                ),
            );
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Float(0.0)),
                ty: common,
                span,
            };
        }
        let l = self.coerce_expr(l, common);
        let r = self.coerce_expr(r, common);
        if matches!(op, BinaryOp::Div | BinaryOp::Mod) && self.types.is_int(common) {
            if matches!(
                self.fold_const(&r),
                Some(ConstVal::Int(0) | ConstVal::Uint(0))
            ) {
                self.err(
                    r.span,
                    match op {
                        BinaryOp::Div => {
                            "This expression evaluates to zero and division by zero is not allowed."
                        }
                        _ => "Cannot perform % with a constant zero.",
                    },
                );
            }
            return self.wrap_div_mod_safety(op, l, r, common, span);
        }
        TypedExpr {
            kind: TypedExprKind::Binary {
                op,
                lhs: Box::new(l),
                rhs: Box::new(r),
            },
            ty: common,
            span,
        }
    }

    fn check_comparison_typed(
        &mut self,
        op: BinaryOp,
        l: TypedExpr,
        r: TypedExpr,
        span: Span,
    ) -> TypedExpr {
        if self.is_fam_array_type(l.ty) || self.is_fam_array_type(r.ty) {
            self.err(span, "Flexible array members cannot be compared.");
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Bool(false)),
                ty: TypeId::BOOL,
                span,
            };
        }
        self.check_unsigned_zero_comparison(op, &l, &r, span);
        let is_eq = matches!(op, BinaryOp::Eq | BinaryOp::Ne);
        let l_is_agg = self.types.is_aggregate(l.ty)
            && !self.types.is_int128(l.ty)
            && !self.types.is_vector(l.ty);
        let r_is_agg = self.types.is_aggregate(r.ty)
            && !self.types.is_int128(r.ty)
            && !self.types.is_vector(r.ty);
        if l_is_agg || r_is_agg {
            // C3: `T[N]*` / `T[<N>]*` compared with `T[]` decays pointer to slice `T[]`.
            if is_eq {
                if let Some(se) = self.types.slice_elem(r.ty)
                    && let Some(pe) = self.types.ptr_elem(l.ty)
                    && let Some((ae, _)) = self
                        .types
                        .array_info(pe)
                        .or_else(|| self.types.vector_info(pe))
                    && (self.types.underlying_repr(ae) == self.types.underlying_repr(se)
                        || se == TypeId::VOID)
                {
                    let sl_ty = self.types.make_slice(se);
                    let sl_l = self.coerce_expr(l, sl_ty);
                    let sl_r = self.coerce_expr(r, sl_ty);
                    return TypedExpr {
                        kind: TypedExprKind::Binary {
                            op,
                            lhs: Box::new(sl_l),
                            rhs: Box::new(sl_r),
                        },
                        ty: TypeId::BOOL,
                        span,
                    };
                }
                if let Some(se) = self.types.slice_elem(l.ty)
                    && let Some(pe) = self.types.ptr_elem(r.ty)
                    && let Some((ae, _)) = self
                        .types
                        .array_info(pe)
                        .or_else(|| self.types.vector_info(pe))
                    && (self.types.underlying_repr(ae) == self.types.underlying_repr(se)
                        || se == TypeId::VOID)
                {
                    let sl_ty = self.types.make_slice(se);
                    let sl_l = self.coerce_expr(l, sl_ty);
                    let sl_r = self.coerce_expr(r, sl_ty);
                    return TypedExpr {
                        kind: TypedExprKind::Binary {
                            op,
                            lhs: Box::new(sl_l),
                            rhs: Box::new(sl_r),
                        },
                        ty: TypeId::BOOL,
                        span,
                    };
                }
                // C3: `T[]` (e.g. `String`) compared with `T*` (e.g. `ZString`, `void*`)
                // compares the slice pointer against the pointer.
                if let Some(se) = self.types.slice_elem(l.ty)
                    && let Some(pe) = self.types.ptr_elem(r.ty)
                    && (self.types.underlying_repr(se) == self.types.underlying_repr(pe)
                        || pe == TypeId::VOID
                        || se == TypeId::VOID)
                {
                    let pty = self.types.make_ptr(se);
                    let lp = TypedExpr {
                        kind: TypedExprKind::SlicePtr(Box::new(l)),
                        ty: pty,
                        span,
                    };
                    let rp = self.coerce_expr(r, pty);
                    return TypedExpr {
                        kind: TypedExprKind::Binary {
                            op,
                            lhs: Box::new(lp),
                            rhs: Box::new(rp),
                        },
                        ty: TypeId::BOOL,
                        span,
                    };
                }
                if let Some(se) = self.types.slice_elem(r.ty)
                    && let Some(pe) = self.types.ptr_elem(l.ty)
                    && (self.types.underlying_repr(se) == self.types.underlying_repr(pe)
                        || pe == TypeId::VOID
                        || se == TypeId::VOID)
                {
                    let pty = self.types.make_ptr(se);
                    let rp = TypedExpr {
                        kind: TypedExprKind::SlicePtr(Box::new(r)),
                        ty: pty,
                        span,
                    };
                    let lp = self.coerce_expr(l, pty);
                    return TypedExpr {
                        kind: TypedExprKind::Binary {
                            op,
                            lhs: Box::new(lp),
                            rhs: Box::new(rp),
                        },
                        ty: TypeId::BOOL,
                        span,
                    };
                }
            }
            let both_slice = if let (Some(le), Some(re)) =
                (self.types.slice_elem(l.ty), self.types.slice_elem(r.ty))
            {
                self.types.underlying_repr(le) == self.types.underlying_repr(re)
                    || le == TypeId::VOID
                    || re == TypeId::VOID
            } else {
                false
            };
            let arr_vs_slice = if let (Some((ae, _)), Some(se)) =
                (self.types.array_info(l.ty), self.types.slice_elem(r.ty))
            {
                self.types.underlying_repr(ae) == self.types.underlying_repr(se)
                    || se == TypeId::VOID
            } else if let (Some(se), Some((ae, _))) =
                (self.types.slice_elem(l.ty), self.types.array_info(r.ty))
            {
                self.types.underlying_repr(ae) == self.types.underlying_repr(se)
                    || se == TypeId::VOID
            } else {
                false
            };
            let both_arr = if let (Some((le, ll)), Some((re, rl))) =
                (self.types.array_info(l.ty), self.types.array_info(r.ty))
            {
                ll == rl
                    && (self.types.underlying_repr(le) == self.types.underlying_repr(re)
                        || self.can_implicitly_convert(re, le)
                        || self.can_implicitly_convert(le, re))
            } else {
                false
            };
            let l_is_any = l.ty == TypeId::ANY || self.types.is_interface(l.ty);
            let r_is_any = r.ty == TypeId::ANY || self.types.is_interface(r.ty);
            if is_eq && l_is_any && matches!(r.kind, TypedExprKind::Const(ConstVal::Null)) {
                return TypedExpr {
                    kind: TypedExprKind::Binary {
                        op,
                        lhs: Box::new(TypedExpr {
                            kind: TypedExprKind::AnyPtr(Box::new(l)),
                            ty: TypeId::VOID_PTR,
                            span,
                        }),
                        rhs: Box::new(r),
                    },
                    ty: TypeId::BOOL,
                    span,
                };
            }
            if is_eq && r_is_any && matches!(l.kind, TypedExprKind::Const(ConstVal::Null)) {
                return TypedExpr {
                    kind: TypedExprKind::Binary {
                        op,
                        lhs: Box::new(l),
                        rhs: Box::new(TypedExpr {
                            kind: TypedExprKind::AnyPtr(Box::new(r)),
                            ty: TypeId::VOID_PTR,
                            span,
                        }),
                    },
                    ty: TypeId::BOOL,
                    span,
                };
            }
            let both_any = l_is_any && r_is_any;
            let both_same_bitstruct = self.types.unwrap_distinct(l.ty)
                == self.types.unwrap_distinct(r.ty)
                && matches!(
                    self.types.get(self.types.unwrap_distinct(l.ty)).kind,
                    TypeKind::Bitstruct(_)
                );
            if !is_eq
                || !(both_slice || arr_vs_slice || both_arr || both_any || both_same_bitstruct)
            {
                self.err(
                    span,
                    format!(
                        "cannot compare `{}` and `{}` with `{op:?}`",
                        self.types.type_name(l.ty),
                        self.types.type_name(r.ty)
                    ),
                );
                return TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Bool(false)),
                    ty: TypeId::BOOL,
                    span,
                };
            }
        }
        let common = if self.types.is_ptr(l.ty) || self.types.is_ptr(r.ty) {
            if self.types.is_ptr(l.ty) && self.types.is_ptr(r.ty) && l.ty != r.ty {
                TypeId::VOID_PTR
            } else if self.types.is_ptr(l.ty) {
                l.ty
            } else {
                r.ty
            }
        } else if self.types.is_slice(l.ty) && self.types.array_info(r.ty).is_some() {
            self.types.unwrap_distinct(l.ty)
        } else if self.types.is_slice(r.ty) && self.types.array_info(l.ty).is_some() {
            self.types.unwrap_distinct(r.ty)
        } else if l.ty == TypeId::FAULT || r.ty == TypeId::FAULT {
            TypeId::FAULT
        } else if l.ty == TypeId::TYPEID || r.ty == TypeId::TYPEID {
            TypeId::TYPEID
        } else if matches!(self.types.get(l.ty).kind, TypeKind::Distinct { .. })
            && self.types.is_int(l.ty)
            && matches!(
                r.kind,
                TypedExprKind::Const(ConstVal::Int(_) | ConstVal::Uint(_))
            )
            && self.types.is_int(r.ty)
        {
            let r_coerced = TypedExpr {
                kind: TypedExprKind::Cast {
                    from: r.ty,
                    to: l.ty,
                    expr: Box::new(r),
                },
                ty: l.ty,
                span,
            };
            return TypedExpr {
                kind: TypedExprKind::Binary {
                    op,
                    lhs: Box::new(l),
                    rhs: Box::new(r_coerced),
                },
                ty: TypeId::BOOL,
                span,
            };
        } else if matches!(self.types.get(r.ty).kind, TypeKind::Distinct { .. })
            && self.types.is_int(r.ty)
            && matches!(
                l.kind,
                TypedExprKind::Const(ConstVal::Int(_) | ConstVal::Uint(_))
            )
            && self.types.is_int(l.ty)
        {
            let l_coerced = TypedExpr {
                kind: TypedExprKind::Cast {
                    from: l.ty,
                    to: r.ty,
                    expr: Box::new(l),
                },
                ty: r.ty,
                span,
            };
            return TypedExpr {
                kind: TypedExprKind::Binary {
                    op,
                    lhs: Box::new(l_coerced),
                    rhs: Box::new(r),
                },
                ty: TypeId::BOOL,
                span,
            };
        } else {
            self.common_arith_type(l.ty, r.ty)
        };
        let l = self.coerce_expr(l, common);
        let r = self.coerce_expr(r, common);
        TypedExpr {
            kind: TypedExprKind::Binary {
                op,
                lhs: Box::new(l),
                rhs: Box::new(r),
            },
            ty: TypeId::BOOL,
            span,
        }
    }

    fn check_ct_concat(
        &mut self,
        lhs: &Expr,
        rhs: &Expr,
        expected: Option<TypeId>,
        span: Span,
    ) -> TypedExpr {
        if let Some((ct_ty, cv)) = self.eval_const_ct_concat(lhs, rhs) {
            if ct_ty == TypeId::CT_UNTYPED_LIST && expected.is_none() {
                return TypedExpr {
                    kind: TypedExprKind::Const(cv),
                    ty: ct_ty,
                    span,
                };
            }
            let explicit = (ct_ty != TypeId::CT_UNTYPED_LIST).then_some(ct_ty);
            let exp = expected.or(explicit);
            return self.materialize_const_val(cv, explicit, exp, span);
        }
        self.err(
            span,
            "`+++` requires compile-time strings, arrays, or lists",
        );
        TypedExpr {
            kind: TypedExprKind::StringLit(Vec::new()),
            ty: TypeId::STRING,
            span,
        }
    }

    pub(crate) fn find_operator(&self, ty: TypeId, kind: OperatorKind) -> Option<FnId> {
        self.find_operator_matching(ty, kind, None, false)
    }

    pub(crate) fn find_operator_matching(
        &self,
        ty: TypeId,
        kind: OperatorKind,
        rhs_ty: Option<TypeId>,
        symmetric: bool,
    ) -> Option<FnId> {
        let map = if symmetric {
            &self.symmetric_ops
        } else {
            &self.operators
        };
        let mut cands = alloc::vec![ty];
        if let Some(d) = self.types.ptr_elem(ty) {
            cands.push(d);
        }
        let u = self.types.unwrap_distinct(ty);
        if u != ty {
            cands.push(u);
        }
        // Pass 1: exact RHS type match (or first match when rhs_ty is None).
        for &c in &cands {
            if let Some(fids) = map.get(&(c, kind)) {
                let Some(rty) = rhs_ty else {
                    return fids.first().copied();
                };
                for &fid in fids {
                    if let Some(p1) = self.fn_sigs[fid.0 as usize].params.get(1)
                        && (p1.ty == rty || self.types.unwrap_inline_distinct(rty) == p1.ty)
                    {
                        return Some(fid);
                    }
                }
            }
        }
        // Pass 2: implicitly convertible RHS type match.
        if let Some(rty) = rhs_ty {
            for &c in &cands {
                if let Some(fids) = map.get(&(c, kind)) {
                    for &fid in fids {
                        if let Some(p1) = self.fn_sigs[fid.0 as usize].params.get(1)
                            && self.can_implicitly_convert(rty, p1.ty)
                        {
                            return Some(fid);
                        }
                    }
                }
            }
        }
        None
    }

    pub(crate) fn build_operator_call(
        &mut self,
        fid: FnId,
        recv: TypedExpr,
        extra: Vec<TypedExpr>,
        span: Span,
    ) -> TypedExpr {
        let sig = self.fn_sigs[fid.0 as usize].clone();
        let mut args = Vec::with_capacity(1 + extra.len());
        if let Some(p0) = sig.params.first() {
            let adapted = if self.types.ptr_elem(p0.ty).is_some_and(|e| e == recv.ty)
                || (matches!(self.types.get(p0.ty).kind, TypeKind::Ptr(_))
                    && !matches!(self.types.get(recv.ty).kind, TypeKind::Ptr(_)))
            {
                TypedExpr {
                    kind: TypedExprKind::AddrOf(Box::new(recv)),
                    ty: p0.ty,
                    span,
                }
            } else if self.types.ptr_elem(recv.ty).is_some_and(|e| e == p0.ty)
                || (!matches!(self.types.get(p0.ty).kind, TypeKind::Ptr(_))
                    && matches!(self.types.get(recv.ty).kind, TypeKind::Ptr(_)))
            {
                TypedExpr {
                    kind: TypedExprKind::Deref(Box::new(recv)),
                    ty: p0.ty,
                    span,
                }
            } else {
                self.coerce_expr(recv, p0.ty)
            };
            args.push(adapted);
        }
        for (i, e) in extra.into_iter().enumerate() {
            let coerced = if let Some(p) = sig.params.get(i + 1) {
                self.coerce_expr(e, p.ty)
            } else {
                e
            };
            args.push(coerced);
        }
        TypedExpr {
            kind: TypedExprKind::Call {
                callee: if sig.is_extern {
                    Callee::Extern(fid)
                } else {
                    Callee::Direct(fid)
                },
                args,
            },
            ty: sig.ret,
            span,
        }
    }

    fn try_unary_operator(
        &mut self,
        kind: OperatorKind,
        expr: TypedExpr,
        span: Span,
    ) -> Option<TypedExpr> {
        let fid = self.find_operator(expr.ty, kind)?;
        Some(self.build_operator_call(fid, expr, Vec::new(), span))
    }

    fn try_binary_operator(
        &mut self,
        op: BinaryOp,
        lhs: &TypedExpr,
        rhs: &TypedExpr,
        span: Span,
    ) -> Option<TypedExpr> {
        let kind = match op {
            BinaryOp::Add => OperatorKind::Add,
            BinaryOp::Sub => OperatorKind::Sub,
            BinaryOp::Mul => OperatorKind::Mul,
            BinaryOp::Div => OperatorKind::Div,
            BinaryOp::Mod => OperatorKind::Mod,
            BinaryOp::BitAnd => OperatorKind::BitAnd,
            BinaryOp::BitOr => OperatorKind::BitOr,
            BinaryOp::BitXor => OperatorKind::BitXor,
            BinaryOp::Shl => OperatorKind::Shl,
            BinaryOp::Shr => OperatorKind::Shr,
            BinaryOp::Eq => OperatorKind::Eq,
            BinaryOp::Ne => OperatorKind::Ne,
            BinaryOp::Lt | BinaryOp::Gt | BinaryOp::Le | BinaryOp::Ge => {
                // C3 derives `<`, `>`, `<=`, `>=` from `@operator(<)`.
                let (a, b, negate) = match op {
                    BinaryOp::Lt => (lhs, rhs, false),
                    BinaryOp::Gt => (rhs, lhs, false),
                    BinaryOp::Le => (rhs, lhs, true),
                    BinaryOp::Ge => (lhs, rhs, true),
                    _ => unreachable!(),
                };
                let lt_call = if let Some(fid) =
                    self.find_operator_matching(a.ty, OperatorKind::Lt, Some(b.ty), false)
                {
                    self.check_ambiguous_operator_candidates(
                        a.ty,
                        OperatorKind::Lt,
                        b.ty,
                        false,
                        span,
                    );
                    Some(self.build_operator_call(fid, a.clone(), alloc::vec![b.clone()], span))
                } else {
                    self.find_operator_matching(b.ty, OperatorKind::Lt, Some(a.ty), true)
                        .map(|fid| {
                            self.check_ambiguous_operator_candidates(
                                b.ty,
                                OperatorKind::Lt,
                                a.ty,
                                true,
                                span,
                            );
                            self.build_operator_call(fid, b.clone(), alloc::vec![a.clone()], span)
                        })
                };
                if let Some(lt) = lt_call {
                    let lt_bool = self.coerce_to_bool(lt);
                    return Some(if negate {
                        TypedExpr {
                            kind: TypedExprKind::Unary {
                                op: TypedUnaryOp::LogNot,
                                expr: Box::new(lt_bool),
                            },
                            ty: TypeId::BOOL,
                            span,
                        }
                    } else {
                        lt_bool
                    });
                }
                return None;
            }
            _ => return None,
        };
        if let Some(fid) = self.find_operator_matching(lhs.ty, kind, Some(rhs.ty), false) {
            self.check_ambiguous_operator_candidates(lhs.ty, kind, rhs.ty, false, span);
            return Some(self.build_operator_call(
                fid,
                lhs.clone(),
                alloc::vec![rhs.clone()],
                span,
            ));
        }
        if let Some(fid) = self.find_operator_matching(rhs.ty, kind, Some(lhs.ty), true) {
            self.check_ambiguous_operator_candidates(rhs.ty, kind, lhs.ty, true, span);
            return Some(self.build_operator_call(
                fid,
                rhs.clone(),
                alloc::vec![lhs.clone()],
                span,
            ));
        }
        // Synthesize `!=` from `@operator(==)` or `@operator_s(==)` if `!=` is not overloaded.
        if kind == OperatorKind::Ne {
            if let Some(fid) =
                self.find_operator_matching(lhs.ty, OperatorKind::Eq, Some(rhs.ty), false)
            {
                self.check_ambiguous_operator_candidates(
                    lhs.ty,
                    OperatorKind::Eq,
                    rhs.ty,
                    false,
                    span,
                );
                let eq = self.build_operator_call(fid, lhs.clone(), alloc::vec![rhs.clone()], span);
                let eq_bool = self.coerce_to_bool(eq);
                return Some(TypedExpr {
                    kind: TypedExprKind::Unary {
                        op: TypedUnaryOp::LogNot,
                        expr: Box::new(eq_bool),
                    },
                    ty: TypeId::BOOL,
                    span,
                });
            }
            if let Some(fid) =
                self.find_operator_matching(rhs.ty, OperatorKind::Eq, Some(lhs.ty), true)
            {
                let eq = self.build_operator_call(fid, rhs.clone(), alloc::vec![lhs.clone()], span);
                let eq_bool = self.coerce_to_bool(eq);
                return Some(TypedExpr {
                    kind: TypedExprKind::Unary {
                        op: TypedUnaryOp::LogNot,
                        expr: Box::new(eq_bool),
                    },
                    ty: TypeId::BOOL,
                    span,
                });
            }
        }
        None
    }

    pub(super) fn unwrap_inline_for_operator(
        &self,
        mut obj: TypedExpr,
        op: OperatorKind,
        span: Span,
    ) -> Option<(TypedExpr, FnId)> {
        for _ in 0..self.types.len() {
            if matches!(self.types.get(obj.ty).kind, TypeKind::Ptr(_)) {
                return None;
            }
            if let Some(fid) = self.find_operator(obj.ty, op) {
                return Some((obj, fid));
            }
            let u = self.types.unwrap_inline_distinct(obj.ty);
            let TypeKind::Struct(ref sl) = self.types.get(u).kind else {
                return None;
            };
            let (f_off, f_ty) = sl
                .fields
                .iter()
                .find(|f| f.is_inline)
                .map(|f| (f.offset, f.ty))?;
            obj = TypedExpr {
                kind: TypedExprKind::Field {
                    base: Box::new(obj),
                    offset: f_off,
                    bitfield: None,
                    member: None,
                },
                ty: f_ty,
                span,
            };
        }
        None
    }

    pub(super) fn has_inline_operator(&self, mut ty: TypeId, op: OperatorKind) -> bool {
        for _ in 0..self.types.len() {
            if matches!(self.types.get(ty).kind, TypeKind::Ptr(_)) {
                return false;
            }
            if self.find_operator(ty, op).is_some() {
                return true;
            }
            let u = self.types.unwrap_inline_distinct(ty);
            let TypeKind::Struct(ref sl) = self.types.get(u).kind else {
                return false;
            };
            let Some(f_ty) = sl.fields.iter().find(|f| f.is_inline).map(|f| f.ty) else {
                return false;
            };
            ty = f_ty;
        }
        false
    }
}
