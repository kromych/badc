//! Optional operands and propagation of faults across calls and expressions.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::{
    Analyzer, BinaryOp, Callee, ConstVal, Expr, FnId, Span, TypeId, TypedExpr, TypedExprKind,
    TypedStmt, TypedStmtKind, make_opt_fault_branch,
};

impl Analyzer {
    pub(crate) fn lift_one_opt(
        &mut self,
        opt_expr: TypedExpr,
        span: Span,
        build_inner: impl FnOnce(&mut Self, TypedExpr) -> TypedExpr,
    ) -> TypedExpr {
        let opt_ty = opt_expr.ty;
        let inner_ty = self.types.unwrap_optional(opt_ty);
        let opt_lid = self.alloc_local(String::from("__opt_l"), opt_ty, false);
        let opt_ref = TypedExpr {
            kind: TypedExprKind::Local(opt_lid),
            ty: opt_ty,
            span,
        };
        let unwrapped = TypedExpr {
            kind: TypedExprKind::OptionalVal(Box::new(opt_ref)),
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
        let branch = make_opt_fault_branch(opt_lid, opt_ty, &out_ref, res_opt_ty, ok_stmt, span);
        TypedExpr {
            kind: TypedExprKind::BlockExpr {
                stmts: alloc::vec![
                    TypedStmt {
                        kind: TypedStmtKind::VarInit {
                            local: opt_lid,
                            init: Some(opt_expr),
                            zero_init: false,
                        },
                        span,
                    },
                    TypedStmt {
                        kind: TypedStmtKind::VarInit {
                            local: out_lid,
                            init: None,
                            zero_init: true,
                        },
                        span,
                    },
                    branch,
                ],
                value: Some(Box::new(out_ref)),
            },
            ty: res_opt_ty,
            span,
        }
    }

    pub(super) fn lift_binary_opt(
        &mut self,
        op: BinaryOp,
        l: TypedExpr,
        r: TypedExpr,
        span: Span,
    ) -> TypedExpr {
        if self.types.is_optional(l.ty) {
            return self.lift_one_opt(l, span, |this, lv| this.check_binary_typed(op, lv, r, span));
        }
        let l_lid = self.alloc_local(String::from("__opt_lhs"), l.ty, false);
        let l_ref = TypedExpr {
            kind: TypedExprKind::Local(l_lid),
            ty: l.ty,
            span,
        };
        let lifted = self.lift_one_opt(r, span, |this, rv| {
            this.check_binary_typed(op, l_ref, rv, span)
        });
        let res_ty = lifted.ty;
        TypedExpr {
            kind: TypedExprKind::BlockExpr {
                stmts: alloc::vec![TypedStmt {
                    kind: TypedStmtKind::VarInit {
                        local: l_lid,
                        init: Some(l),
                        zero_init: false,
                    },
                    span,
                }],
                value: Some(Box::new(lifted)),
            },
            ty: res_ty,
            span,
        }
    }

    /// A call's optionality belongs to its own output temporary. Two
    /// expansions at identical definition offsets can lift different calls.
    pub(in crate::c3::sema) fn lifted_call_result(
        &self,
        mut expr: &TypedExpr,
    ) -> Option<crate::c3::hir::LocalId> {
        // A splat or argument binding can add an enclosing block.
        while let TypedExprKind::BlockExpr {
            value: Some(value), ..
        } = &expr.kind
        {
            expr = value;
        }
        let TypedExprKind::Local(id) = expr.kind else {
            return None;
        };
        self.cur_locals
            .get(id.0 as usize)?
            .is_lifted_call_result
            .then_some(id)
    }

    pub(super) fn wrap_lifted_opt_call(
        &mut self,
        fid: FnId,
        sig: &crate::c3::sema::FnSig,
        args: Vec<TypedExpr>,
        span: Span,
    ) -> TypedExpr {
        let res_opt_ty = self.types.make_optional(sig.ret);
        let out_lid = self.alloc_local(String::from("__opt_call"), res_opt_ty, false);
        self.cur_locals[out_lid.0 as usize].is_lifted_call_result = true;
        let out_ref = TypedExpr {
            kind: TypedExprKind::Local(out_lid),
            ty: res_opt_ty,
            span,
        };
        // Evaluate every argument strictly left-to-right; for optional args being lifted
        // to non-optional params, branch immediately on fault before evaluating later args.
        enum ArgStep {
            Plain(crate::c3::hir::LocalId, TypedExpr),
            Opt(crate::c3::hir::LocalId, TypedExpr),
        }
        let mut steps: Vec<ArgStep> = Vec::with_capacity(args.len());
        let mut unwrapped_args = Vec::with_capacity(args.len());
        for (i, a) in args.into_iter().enumerate() {
            let pty = sig.params.get(i).map(|p| p.ty);
            if self.types.is_optional(a.ty) && pty.is_some_and(|p| !self.types.is_optional(p)) {
                let pty = pty.unwrap();
                let oty = a.ty;
                let inner_ty = self.types.unwrap_optional(oty);
                let lid = self.alloc_local(format!("__opt_arg_{i}"), oty, false);
                steps.push(ArgStep::Opt(lid, a));
                let val = TypedExpr {
                    kind: TypedExprKind::OptionalVal(Box::new(TypedExpr {
                        kind: TypedExprKind::Local(lid),
                        ty: oty,
                        span,
                    })),
                    ty: inner_ty,
                    span,
                };
                unwrapped_args.push(self.coerce_expr(val, pty));
            } else {
                let aty = a.ty;
                let lid = self.alloc_local(format!("__call_arg_{i}"), aty, false);
                steps.push(ArgStep::Plain(lid, a));
                unwrapped_args.push(TypedExpr {
                    kind: TypedExprKind::Local(lid),
                    ty: aty,
                    span,
                });
            }
        }
        let raw_call = TypedExpr {
            kind: TypedExprKind::Call {
                callee: if sig.is_extern {
                    Callee::Extern(fid)
                } else {
                    Callee::Direct(fid)
                },
                args: unwrapped_args,
            },
            ty: sig.ret,
            span,
        };
        let ok_rhs = if self.types.is_optional(sig.ret) {
            raw_call
        } else {
            TypedExpr {
                kind: TypedExprKind::OptionalOk(Box::new(raw_call)),
                ty: res_opt_ty,
                span,
            }
        };
        let mut body = TypedStmt {
            kind: TypedStmtKind::Expr(TypedExpr {
                kind: TypedExprKind::Assign {
                    lhs: Box::new(out_ref.clone()),
                    rhs: Box::new(ok_rhs),
                },
                ty: res_opt_ty,
                span,
            }),
            span,
        };
        for step in steps.into_iter().rev() {
            match step {
                ArgStep::Plain(lid, aexpr) => {
                    body = TypedStmt {
                        kind: TypedStmtKind::Block(alloc::vec![
                            TypedStmt {
                                kind: TypedStmtKind::VarInit {
                                    local: lid,
                                    init: Some(aexpr),
                                    zero_init: false,
                                },
                                span,
                            },
                            body,
                        ]),
                        span,
                    };
                }
                ArgStep::Opt(lid, aexpr) => {
                    let oty = aexpr.ty;
                    let check = make_opt_fault_branch(lid, oty, &out_ref, res_opt_ty, body, span);
                    body = TypedStmt {
                        kind: TypedStmtKind::Block(alloc::vec![
                            TypedStmt {
                                kind: TypedStmtKind::VarInit {
                                    local: lid,
                                    init: Some(aexpr),
                                    zero_init: false,
                                },
                                span,
                            },
                            check,
                        ]),
                        span,
                    };
                }
            }
        }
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
                    body,
                ],
                value: Some(Box::new(out_ref)),
            },
            ty: res_opt_ty,
            span,
        }
    }

    pub(super) fn check_rethrow_expr(&mut self, sub: &Expr, span: Span) -> TypedExpr {
        self.check_naked_rethrow(span);
        self.check_defer_rethrow(span);
        let oe = self.check_expr(sub, None);
        if !self.types.is_optional(oe.ty) {
            self.err(
                span,
                format!(
                    "`!` rethrow requires an optional expression, got `{}`",
                    self.types.type_name(oe.ty)
                ),
            );
            return oe;
        }
        if !self.in_defined_probe
            && self.macro_ret_stack.is_empty()
            && self.cur_fn_id.is_some()
            && !self.types.is_optional(self.cur_fn_ret)
        {
            self.err(
                span,
                "Rethrow '!' can only be used in functions returning an optional.",
            );
        }
        let inner = self.types.unwrap_optional(oe.ty);
        // Check if we are inside a macro with an optional return type (or non-optional enclosing fn).
        let macro_opt_target = self.macro_ret_stack.last().and_then(|top| {
            let ty = top.expected_ty.or(top.result_ty);
            if let Some(t) = ty
                && self.types.is_optional(t)
            {
                Some((top.exit_label, t))
            } else if top.expected_ty.is_none() {
                let void_opt = self.types.make_optional(TypeId::VOID);
                Some((top.exit_label, ty.unwrap_or(void_opt)))
            } else {
                None
            }
        });
        if let Some((exit_label, macro_opt_ty)) = macro_opt_target {
            let macro_opt_ty = if self.types.is_optional(macro_opt_ty) {
                macro_opt_ty
            } else {
                self.types.make_optional(macro_opt_ty)
            };
            let existing_lid = self.macro_ret_stack.last().and_then(|t| t.result_local);
            let res_lid = if let Some(l) = existing_lid {
                if let Some(info) = self.cur_locals.get_mut(l.0 as usize)
                    && info.ty != macro_opt_ty
                {
                    info.ty = macro_opt_ty;
                }
                l
            } else {
                self.alloc_local(String::from("__c3_macro_ret"), macro_opt_ty, false)
            };
            if let Some(top) = self.macro_ret_stack.last_mut() {
                top.result_ty = Some(macro_opt_ty);
                top.result_local = Some(res_lid);
                top.used_return = true;
            }
            if let TypedExprKind::OptionalErr(fe) = oe.kind {
                let stmts = alloc::vec![
                    TypedStmt {
                        kind: TypedStmtKind::Expr(TypedExpr {
                            kind: TypedExprKind::Assign {
                                lhs: Box::new(TypedExpr {
                                    kind: TypedExprKind::Local(res_lid),
                                    ty: macro_opt_ty,
                                    span,
                                }),
                                rhs: Box::new(TypedExpr {
                                    kind: TypedExprKind::OptionalErr(fe),
                                    ty: macro_opt_ty,
                                    span,
                                }),
                            },
                            ty: macro_opt_ty,
                            span,
                        }),
                        span,
                    },
                    TypedStmt {
                        kind: TypedStmtKind::BreakCatch(exit_label),
                        span,
                    },
                ];
                return TypedExpr {
                    kind: TypedExprKind::BlockExpr { stmts, value: None },
                    ty: TypeId::VOID,
                    span,
                };
            }
            let tmp_ty = oe.ty;
            let tmp_lid = self.alloc_local(String::from("__c3_rethrow_tmp"), tmp_ty, false);
            let tmp_ref = TypedExpr {
                kind: TypedExprKind::Local(tmp_lid),
                ty: tmp_ty,
                span,
            };
            let fault_lid = self.alloc_local(String::from("__c3_rethrow_f"), TypeId::FAULT, false);
            let fault_ref = TypedExpr {
                kind: TypedExprKind::Local(fault_lid),
                ty: TypeId::FAULT,
                span,
            };
            let stmts = alloc::vec![
                TypedStmt {
                    kind: TypedStmtKind::VarInit {
                        local: tmp_lid,
                        init: Some(oe),
                        zero_init: false,
                    },
                    span,
                },
                TypedStmt {
                    kind: TypedStmtKind::VarInit {
                        local: fault_lid,
                        init: Some(TypedExpr {
                            kind: TypedExprKind::OptionalFault(Box::new(tmp_ref.clone())),
                            ty: TypeId::FAULT,
                            span,
                        }),
                        zero_init: false,
                    },
                    span,
                },
                TypedStmt {
                    kind: TypedStmtKind::If {
                        label_id: None,
                        cond: TypedExpr {
                            kind: TypedExprKind::Binary {
                                op: BinaryOp::Ne,
                                lhs: Box::new(fault_ref.clone()),
                                rhs: Box::new(TypedExpr {
                                    kind: TypedExprKind::Const(ConstVal::Uint(0)),
                                    ty: TypeId::FAULT,
                                    span,
                                }),
                            },
                            ty: TypeId::BOOL,
                            span,
                        },
                        then_br: Box::new(TypedStmt {
                            kind: TypedStmtKind::Block(alloc::vec![
                                TypedStmt {
                                    kind: TypedStmtKind::Expr(TypedExpr {
                                        kind: TypedExprKind::Assign {
                                            lhs: Box::new(TypedExpr {
                                                kind: TypedExprKind::Local(res_lid),
                                                ty: macro_opt_ty,
                                                span,
                                            }),
                                            rhs: Box::new(TypedExpr {
                                                kind: TypedExprKind::OptionalErr(Box::new(
                                                    fault_ref,
                                                )),
                                                ty: macro_opt_ty,
                                                span,
                                            }),
                                        },
                                        ty: macro_opt_ty,
                                        span,
                                    }),
                                    span,
                                },
                                TypedStmt {
                                    kind: TypedStmtKind::BreakCatch(exit_label),
                                    span,
                                },
                            ]),
                            span,
                        }),
                        else_br: None,
                    },
                    span,
                },
            ];
            let value = if inner == TypeId::VOID {
                None
            } else {
                Some(Box::new(TypedExpr {
                    kind: TypedExprKind::OptionalVal(Box::new(tmp_ref)),
                    ty: inner,
                    span,
                }))
            };
            return TypedExpr {
                kind: TypedExprKind::BlockExpr { stmts, value },
                ty: inner,
                span,
            };
        }
        TypedExpr {
            kind: TypedExprKind::Rethrow(Box::new(oe)),
            ty: inner,
            span,
        }
    }
}
