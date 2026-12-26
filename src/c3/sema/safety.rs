//! C3 safe-mode runtime checks and `std::core::builtin::panic` lowering.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::Analyzer;
use crate::c3::ast::{BinaryOp, ContractClause, Expr, ExprKind};
use crate::c3::hir::{
    C3Builtin, Callee, GlobalId, LocalId, TypedExpr, TypedExprKind, TypedStmt, TypedStmtKind,
};
use crate::c3::span::Span;
use crate::c3::types::{ConstVal, TypeId, TypeKind};

impl Analyzer {
    pub(crate) fn safe_mode_panic_enabled(&self) -> bool {
        self.runtime_checks
            && self.features.contains("SAFE_MODE")
            && !self.initializer.static_storage
            && !self.in_defined_probe
            && self.lookup_builtin_panic_global().is_some()
    }

    pub(crate) fn lookup_builtin_panic_global(&self) -> Option<(GlobalId, TypeId)> {
        let (_, gid) = self.lookup_global_qualified_with_mod("std::core::builtin", "panic")?;
        let ty = self.globals[gid.0 as usize].ty;
        Some((gid, ty))
    }

    pub(crate) fn source_snippet(&self, span: Span) -> Option<String> {
        let src = self.unit_sources.get(self.cur_unit_idx)?;
        let s = span.start as usize;
        let e = span.end as usize;
        if s < e && e <= src.len() && src.is_char_boundary(s) && src.is_char_boundary(e) {
            Some(String::from(src[s..e].trim()))
        } else {
            None
        }
    }

    pub(crate) fn expr_display_name(expr: &Expr) -> Option<String> {
        match &expr.kind {
            ExprKind::Ident(name) => Some(name.clone()),
            ExprKind::Path { segments, .. } if !segments.is_empty() => Some(segments.join("::")),
            _ => None,
        }
    }

    /// Build a statement that invokes `std::core::builtin::panic(summary, file, fn, line, fmt, args)`
    /// (if linked and non-null) and traps.
    pub(crate) fn build_safe_panic_stmt(
        &mut self,
        summary: String,
        fmt: String,
        args: Vec<TypedExpr>,
        span: Span,
    ) -> TypedStmt {
        let sty = self
            .lookup_type_in_scope("String")
            .unwrap_or(TypeId::STRING);
        let summary_expr = TypedExpr {
            kind: TypedExprKind::StringLit(summary.into_bytes()),
            ty: sty,
            span,
        };
        let fmt_escaped = if args.is_empty() && !fmt.is_empty() {
            fmt.replace('%', "%%")
        } else {
            fmt
        };
        let fmt_expr = TypedExpr {
            kind: TypedExprKind::StringLit(fmt_escaped.into_bytes()),
            ty: sty,
            span,
        };
        self.build_safe_panic_stmt_exprs(summary_expr, fmt_expr, args, span)
    }

    pub(crate) fn build_safe_panic_stmt_exprs(
        &mut self,
        summary_expr: TypedExpr,
        fmt_expr: TypedExpr,
        args: Vec<TypedExpr>,
        span: Span,
    ) -> TypedStmt {
        let Some((panic_gid, panic_ty)) = self.lookup_builtin_panic_global() else {
            return TypedStmt {
                kind: TypedStmtKind::Trap,
                span,
            };
        };
        let sty = self
            .lookup_type_in_scope("String")
            .unwrap_or(TypeId::STRING);
        let (eff_span, eff_uidx) = self
            .macro_call_site
            .as_ref()
            .map(|(sp, _, u)| (*sp, *u))
            .unwrap_or((span, self.cur_unit_idx));
        let file_str = self
            .unit_files
            .get(eff_uidx)
            .cloned()
            .unwrap_or_else(|| String::from("<c3>"));
        let line_no = self
            .unit_line_maps
            .get(eff_uidx)
            .map(|m| m.line_col(eff_span.start).line as i128)
            .unwrap_or(1);
        let fn_name = self.cur_fn_name.clone();

        let mut stmts: Vec<TypedStmt> = Vec::new();
        let any_slice_ty = self.types.make_slice(TypeId::ANY);
        let args_slice = if args.is_empty() {
            TypedExpr {
                kind: TypedExprKind::SliceMake {
                    ptr: Box::new(TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Null),
                        ty: self.types.make_ptr(TypeId::ANY),
                        span,
                    }),
                    len: Box::new(TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Uint(0)),
                        ty: TypeId::USZ,
                        span,
                    }),
                },
                ty: any_slice_ty,
                span,
            }
        } else {
            let mut boxed = Vec::with_capacity(args.len());
            for (i, a) in args.into_iter().enumerate() {
                let aty = a.ty;
                let lid = self.alloc_local(format!("__p_arg_{i}"), aty, false);
                stmts.push(TypedStmt {
                    kind: TypedStmtKind::VarInit {
                        local: lid,
                        init: Some(a),
                        zero_init: false,
                    },
                    span,
                });
                let ptr_e = TypedExpr {
                    kind: TypedExprKind::AddrOf(Box::new(TypedExpr {
                        kind: TypedExprKind::Local(lid),
                        ty: aty,
                        span,
                    })),
                    ty: self.types.make_ptr(aty),
                    span,
                };
                let tid_e = TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Typeid(self.types.stable_typeid(aty))),
                    ty: TypeId::TYPEID,
                    span,
                };
                boxed.push(TypedExpr {
                    kind: TypedExprKind::AnyMake {
                        ptr: Box::new(ptr_e),
                        typeid: Box::new(tid_e),
                    },
                    ty: TypeId::ANY,
                    span,
                });
            }
            let n = boxed.len() as u64;
            let arr_ty = self.types.make_array(TypeId::ANY, n);
            let arr_lid = self.alloc_local(String::from("__p_args"), arr_ty, false);
            stmts.push(TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: arr_lid,
                    init: Some(TypedExpr {
                        kind: TypedExprKind::ArrayLit(boxed),
                        ty: arr_ty,
                        span,
                    }),
                    zero_init: false,
                },
                span,
            });
            TypedExpr {
                kind: TypedExprKind::SliceMake {
                    ptr: Box::new(TypedExpr {
                        kind: TypedExprKind::AddrOf(Box::new(TypedExpr {
                            kind: TypedExprKind::Local(arr_lid),
                            ty: arr_ty,
                            span,
                        })),
                        ty: self.types.make_ptr(TypeId::ANY),
                        span,
                    }),
                    len: Box::new(TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Uint(u128::from(n))),
                        ty: TypeId::USZ,
                        span,
                    }),
                },
                ty: any_slice_ty,
                span,
            }
        };

        let call = TypedExpr {
            kind: TypedExprKind::Call {
                callee: Callee::Indirect(Box::new(TypedExpr {
                    kind: TypedExprKind::Global(panic_gid),
                    ty: panic_ty,
                    span,
                })),
                args: alloc::vec![
                    summary_expr,
                    TypedExpr {
                        kind: TypedExprKind::StringLit(file_str.into_bytes()),
                        ty: sty,
                        span,
                    },
                    TypedExpr {
                        kind: TypedExprKind::StringLit(fn_name.into_bytes()),
                        ty: sty,
                        span,
                    },
                    TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Int(line_no)),
                        ty: TypeId::INT,
                        span,
                    },
                    fmt_expr,
                    args_slice,
                ],
            },
            ty: TypeId::VOID,
            span,
        };
        let p_ne_null = TypedExpr {
            kind: TypedExprKind::Binary {
                op: BinaryOp::Ne,
                lhs: Box::new(TypedExpr {
                    kind: TypedExprKind::Global(panic_gid),
                    ty: panic_ty,
                    span,
                }),
                rhs: Box::new(TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Null),
                    ty: panic_ty,
                    span,
                }),
            },
            ty: TypeId::BOOL,
            span,
        };
        stmts.push(TypedStmt {
            kind: TypedStmtKind::If {
                label_id: None,
                cond: p_ne_null,
                then_br: Box::new(TypedStmt {
                    kind: TypedStmtKind::Expr(call),
                    span,
                }),
                else_br: None,
            },
            span,
        });
        stmts.push(TypedStmt {
            kind: TypedStmtKind::Trap,
            span,
        });
        TypedStmt {
            kind: TypedStmtKind::Block(stmts),
            span,
        }
    }

    pub(crate) fn build_assert_check(
        &mut self,
        cond: &Expr,
        msg: Option<&Expr>,
        args: &[Expr],
        span: Span,
    ) -> TypedStmt {
        let ce = self.check_expr(cond, Some(TypeId::BOOL));
        let ce = self.coerce_to_bool(ce);
        let sty = self
            .lookup_type_in_scope("String")
            .unwrap_or(TypeId::STRING);
        // Both panic paths require a compile-time string. C3 strings are
        // byte sequences, including when an escape is not valid UTF-8.
        let message = msg.and_then(|m| {
            match self.ct_value(m, None, "Expected a compile time expression")? {
                (_, ConstVal::String(bytes)) => Some(bytes),
                _ => {
                    self.err(m.span, "Expected a constant string as the error message.");
                    None
                }
            }
        });
        let mut targs = Vec::with_capacity(args.len());
        for a in args {
            let raw_a = self.resolve_macro_expr_kind(a);
            if matches!(raw_a.kind, ExprKind::InitList(_)) {
                self.err(
                    a.span,
                    "The type of an untyped list cannot be inferred here.",
                );
                continue;
            }
            let ta = self.check_expr(a, None);
            if matches!(ta.kind, TypedExprKind::Rethrow(ref inner) if matches!(inner.kind, TypedExprKind::OptionalErr(_)))
            {
                self.err(
                    a.span,
                    "This value is always rethrown and doesn't have a definite type. This is not valid.",
                );
                continue;
            }
            if ta.ty == TypeId::VOID || ta.ty.is_ct_only() {
                self.err(
                    a.span,
                    format!(
                        "This expression is of type '{}' and cannot be passed as an assert argument.",
                        self.types.type_name(ta.ty)
                    ),
                );
                continue;
            }
            targs.push(ta);
        }
        if !self.safe_mode_panic_enabled() {
            return TypedStmt {
                kind: TypedStmtKind::Assert {
                    cond: ce,
                    msg: message.unwrap_or_else(|| b"assertion failed".to_vec()),
                },
                span,
            };
        }
        let is_const_false = matches!(ce.kind, TypedExprKind::Const(ConstVal::Bool(false)));
        let panic_stmt = if let Some(bytes) = message {
            let m_expr = TypedExpr {
                kind: TypedExprKind::StringLit(bytes),
                ty: sty,
                span,
            };
            if args.is_empty() {
                let empty_fmt = TypedExpr {
                    kind: TypedExprKind::StringLit(Vec::new()),
                    ty: sty,
                    span,
                };
                self.build_safe_panic_stmt_exprs(m_expr, empty_fmt, Vec::new(), span)
            } else {
                let summary_expr = TypedExpr {
                    kind: TypedExprKind::StringLit(b"Assert violation".to_vec()),
                    ty: sty,
                    span,
                };
                self.build_safe_panic_stmt_exprs(summary_expr, m_expr, targs, span)
            }
        } else if is_const_false {
            self.build_safe_panic_stmt(
                String::from("Assert violation"),
                String::new(),
                Vec::new(),
                span,
            )
        } else {
            let cond_str = self
                .source_snippet(cond.span)
                .unwrap_or_else(|| String::from("condition"));
            self.build_safe_panic_stmt(
                String::from("Assert failed"),
                format!("Assert \"{cond_str}\" failed."),
                Vec::new(),
                span,
            )
        };
        if is_const_false {
            return panic_stmt;
        }
        let not_cond = TypedExpr {
            kind: TypedExprKind::Unary {
                op: crate::c3::hir::TypedUnaryOp::LogNot,
                expr: Box::new(ce),
            },
            ty: TypeId::BOOL,
            span,
        };
        TypedStmt {
            kind: TypedStmtKind::If {
                label_id: None,
                cond: not_cond,
                then_br: Box::new(panic_stmt),
                else_br: None,
            },
            span,
        }
    }

    pub(crate) fn build_contract_check(&mut self, clause: &ContractClause) -> TypedStmt {
        let ce = self.check_expr(&clause.cond, Some(TypeId::BOOL));
        let ce = self.coerce_to_bool(ce);
        if !self.safe_mode_panic_enabled() {
            let msg = clause.msg.clone().unwrap_or_else(|| {
                String::from(if clause.is_ensure {
                    "@ensure contract failed"
                } else {
                    "@require contract failed"
                })
            });
            return TypedStmt {
                kind: TypedStmtKind::Assert {
                    cond: ce,
                    msg: msg.into_bytes(),
                },
                span: clause.span,
            };
        }
        let tag = if clause.is_ensure {
            "@ensure"
        } else {
            "@require"
        };
        let summary = format!("{tag} violated");
        let cond_txt = if clause.cond_text.is_empty() {
            String::from("condition")
        } else {
            clause.cond_text.clone()
        };
        let fmt = if let Some(ref m) = clause.msg {
            format!("{tag} \"{cond_txt}\" violated: '{m}'.")
        } else {
            format!("{tag} \"{cond_txt}\" violated.")
        };
        let panic_stmt = self.build_safe_panic_stmt(summary, fmt, Vec::new(), clause.span);
        let not_cond = TypedExpr {
            kind: TypedExprKind::Unary {
                op: crate::c3::hir::TypedUnaryOp::LogNot,
                expr: Box::new(ce),
            },
            ty: TypeId::BOOL,
            span: clause.span,
        };
        TypedStmt {
            kind: TypedStmtKind::If {
                label_id: None,
                cond: not_cond,
                then_br: Box::new(panic_stmt),
                else_br: None,
            },
            span: clause.span,
        }
    }

    pub(crate) fn build_ref_param_null_check(
        &mut self,
        lid: LocalId,
        ty: TypeId,
        param_name: &str,
        is_macro: bool,
        is_method_self: bool,
        span: Span,
    ) -> TypedStmt {
        let (summary, fmt) = if is_macro {
            if is_method_self {
                (
                    String::from("Called a method on a null value."),
                    String::new(),
                )
            } else {
                (
                    String::from("Passed null to a ref ('&') parameter."),
                    String::new(),
                )
            }
        } else {
            (
                String::from("Reference parameter was passed a null pointer argument."),
                format!("Reference parameter '{param_name}' was passed a null pointer argument."),
            )
        };
        let is_null = TypedExpr {
            kind: TypedExprKind::Binary {
                op: BinaryOp::Eq,
                lhs: Box::new(TypedExpr {
                    kind: TypedExprKind::Local(lid),
                    ty,
                    span,
                }),
                rhs: Box::new(TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Null),
                    ty,
                    span,
                }),
            },
            ty: TypeId::BOOL,
            span,
        };
        let panic_stmt = self.build_safe_panic_stmt(summary, fmt, Vec::new(), span);
        TypedStmt {
            kind: TypedStmtKind::If {
                label_id: None,
                cond: is_null,
                then_br: Box::new(panic_stmt),
                else_br: None,
            },
            span,
        }
    }

    pub(crate) fn wrap_deref_safety(
        &mut self,
        ptr: TypedExpr,
        elem_ty: TypeId,
        ptr_name: Option<String>,
        span: Span,
    ) -> TypedExpr {
        if !self.safe_mode_panic_enabled()
            || self.operand.field_base
            || matches!(
                ptr.kind,
                TypedExprKind::AddrOf(_) | TypedExprKind::CStringLit(_)
            )
        {
            return TypedExpr {
                kind: TypedExprKind::Deref(Box::new(ptr)),
                ty: elem_ty,
                span,
            };
        }
        let pty = ptr.ty;
        let lid = self.alloc_local(String::from("__chk_ptr"), pty, false);
        let pref = TypedExpr {
            kind: TypedExprKind::Local(lid),
            ty: pty,
            span,
        };
        let mut stmts = alloc::vec![TypedStmt {
            kind: TypedStmtKind::VarInit {
                local: lid,
                init: Some(ptr),
                zero_init: false,
            },
            span,
        }];
        let is_null = TypedExpr {
            kind: TypedExprKind::Binary {
                op: BinaryOp::Eq,
                lhs: Box::new(pref.clone()),
                rhs: Box::new(TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Null),
                    ty: pty,
                    span,
                }),
            },
            ty: TypeId::BOOL,
            span,
        };
        let null_fmt = match ptr_name {
            Some(ref n) => format!("Dereference of null pointer, '{n}' was null."),
            None => String::new(),
        };
        let null_panic = self.build_safe_panic_stmt(
            String::from("Dereference of null pointer"),
            null_fmt,
            Vec::new(),
            span,
        );
        stmts.push(TypedStmt {
            kind: TypedStmtKind::If {
                label_id: None,
                cond: is_null,
                then_br: Box::new(null_panic),
                else_br: None,
            },
            span,
        });
        let align = self.types.align_of(elem_ty);
        if align > 1 && align.is_power_of_two() {
            let as_uptr = TypedExpr {
                kind: TypedExprKind::Cast {
                    expr: Box::new(pref.clone()),
                    from: pty,
                    to: TypeId::UPTR,
                },
                ty: TypeId::UPTR,
                span,
            };
            let rem = TypedExpr {
                kind: TypedExprKind::Binary {
                    op: BinaryOp::BitAnd,
                    lhs: Box::new(as_uptr),
                    rhs: Box::new(TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Uint(u128::from(align - 1))),
                        ty: TypeId::UPTR,
                        span,
                    }),
                },
                ty: TypeId::UPTR,
                span,
            };
            let rem_lid = self.alloc_local(String::from("__chk_al"), TypeId::UPTR, false);
            let rem_ref = TypedExpr {
                kind: TypedExprKind::Local(rem_lid),
                ty: TypeId::UPTR,
                span,
            };
            stmts.push(TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: rem_lid,
                    init: Some(rem),
                    zero_init: false,
                },
                span,
            });
            let bad_align = TypedExpr {
                kind: TypedExprKind::Binary {
                    op: BinaryOp::Ne,
                    lhs: Box::new(rem_ref.clone()),
                    rhs: Box::new(TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Uint(0)),
                        ty: TypeId::UPTR,
                        span,
                    }),
                },
                ty: TypeId::BOOL,
                span,
            };
            let align_panic = self.build_safe_panic_stmt(
                String::from("Unaligned pointer access detected"),
                String::from(
                    "Unaligned access: ptr %% %s = %s, use mem::load / mem::store for unaligned access.",
                ),
                alloc::vec![
                    TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Uint(u128::from(align))),
                        ty: TypeId::USZ,
                        span,
                    },
                    rem_ref,
                ],
                span,
            );
            stmts.push(TypedStmt {
                kind: TypedStmtKind::If {
                    label_id: None,
                    cond: bad_align,
                    then_br: Box::new(align_panic),
                    else_br: None,
                },
                span,
            });
        }
        TypedExpr {
            kind: TypedExprKind::BlockExpr {
                stmts,
                value: Some(Box::new(TypedExpr {
                    kind: TypedExprKind::Deref(Box::new(pref)),
                    ty: elem_ty,
                    span,
                })),
            },
            ty: elem_ty,
            span,
        }
    }

    pub(crate) fn wrap_fnptr_null_check(
        &mut self,
        cexpr: TypedExpr,
        callee_name: Option<String>,
        span: Span,
    ) -> (Vec<TypedStmt>, TypedExpr) {
        if !self.safe_mode_panic_enabled()
            || matches!(
                cexpr.kind,
                TypedExprKind::FnRef(_) | TypedExprKind::ExternFnRef(_)
            )
        {
            return (Vec::new(), cexpr);
        }
        let cty = cexpr.ty;
        let lid = self.alloc_local(String::from("__chk_fn"), cty, false);
        let cref = TypedExpr {
            kind: TypedExprKind::Local(lid),
            ty: cty,
            span,
        };
        let is_null = TypedExpr {
            kind: TypedExprKind::Binary {
                op: BinaryOp::Eq,
                lhs: Box::new(cref.clone()),
                rhs: Box::new(TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Null),
                    ty: cty,
                    span,
                }),
            },
            ty: TypeId::BOOL,
            span,
        };
        let fmt = match callee_name {
            Some(ref n) => format!("Calling null function pointer, '{n}' was null."),
            None => String::new(),
        };
        let panic_stmt = self.build_safe_panic_stmt(
            String::from("Calling null function pointer"),
            fmt,
            Vec::new(),
            span,
        );
        let stmts = alloc::vec![
            TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: lid,
                    init: Some(cexpr),
                    zero_init: false,
                },
                span,
            },
            TypedStmt {
                kind: TypedStmtKind::If {
                    label_id: None,
                    cond: is_null,
                    then_br: Box::new(panic_stmt),
                    else_br: None,
                },
                span,
            },
        ];
        (stmts, cref)
    }

    pub(crate) fn wrap_force_unwrap_safety(&mut self, oe: TypedExpr, span: Span) -> TypedExpr {
        let inner = self.types.unwrap_optional(oe.ty);
        if !self.safe_mode_panic_enabled() {
            return TypedExpr {
                kind: TypedExprKind::ForceUnwrap(Box::new(oe)),
                ty: inner,
                span,
            };
        }
        let faults = matches!(oe.kind, TypedExprKind::OptionalErr(_));
        let oty = oe.ty;
        let olid = self.alloc_local(String::from("__fu_opt"), oty, false);
        let flid = self.alloc_local(String::from("__fu_fault"), TypeId::FAULT, false);
        let oref = TypedExpr {
            kind: TypedExprKind::Local(olid),
            ty: oty,
            span,
        };
        let fref = TypedExpr {
            kind: TypedExprKind::Local(flid),
            ty: TypeId::FAULT,
            span,
        };
        let is_err = TypedExpr {
            kind: TypedExprKind::Binary {
                op: BinaryOp::Ne,
                lhs: Box::new(fref.clone()),
                rhs: Box::new(TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Fault(0)),
                    ty: TypeId::FAULT,
                    span,
                }),
            },
            ty: TypeId::BOOL,
            span,
        };
        let panic_stmt = self.build_safe_panic_stmt(
            String::from("Force unwrap failed!"),
            String::from("Unexpected fault '%s' was unwrapped!"),
            alloc::vec![fref],
            span,
        );
        let mut stmts = alloc::vec![
            TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: olid,
                    init: Some(oe),
                    zero_init: false,
                },
                span,
            },
            TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: flid,
                    init: Some(TypedExpr {
                        kind: TypedExprKind::OptionalFault(Box::new(oref.clone())),
                        ty: TypeId::FAULT,
                        span,
                    }),
                    zero_init: false,
                },
                span,
            },
        ];
        // `F~!!` panics unconditionally: it diverges, and coerces to any type.
        if faults {
            stmts.push(panic_stmt);
            stmts.push(TypedStmt {
                kind: TypedStmtKind::Trap,
                span,
            });
            return TypedExpr {
                kind: TypedExprKind::BlockExpr { stmts, value: None },
                ty: TypeId::VOID,
                span,
            };
        }
        stmts.push(TypedStmt {
            kind: TypedStmtKind::If {
                label_id: None,
                cond: is_err,
                then_br: Box::new(panic_stmt),
                else_br: None,
            },
            span,
        });
        let val = if inner == TypeId::VOID {
            None
        } else {
            Some(Box::new(TypedExpr {
                kind: TypedExprKind::OptionalVal(Box::new(oref)),
                ty: inner,
                span,
            }))
        };
        TypedExpr {
            kind: TypedExprKind::BlockExpr { stmts, value: val },
            ty: inner,
            span,
        }
    }

    /// The cast of integer `inner` to enum `enum_ty`, or of an integer
    /// vector to an enum vector, checking each value in safe mode.
    pub(crate) fn wrap_enum_cast_safety(
        &mut self,
        inner: TypedExpr,
        enum_ty: TypeId,
        span: Span,
    ) -> TypedExpr {
        let from = inner.ty;
        let cast_raw = |e: TypedExpr| TypedExpr {
            kind: TypedExprKind::Cast {
                expr: Box::new(e),
                from,
                to: enum_ty,
            },
            ty: enum_ty,
            span,
        };
        if !self.safe_mode_panic_enabled() {
            return cast_raw(inner);
        }
        let (from_elem, enum_elem, lanes) = match (
            self.types.vector_info(from),
            self.types.vector_info(enum_ty),
        ) {
            (Some((fe, n)), Some((ee, _))) => (fe, ee, Some(n)),
            (None, None) => (from, enum_ty, None),
            _ => return cast_raw(inner),
        };
        let Some((fbits, fsigned)) = self.types.int_info(from_elem) else {
            return cast_raw(inner);
        };
        let TypeKind::Enum(ref el) = self.types.get(enum_elem).kind else {
            return cast_raw(inner);
        };
        if el.is_constset || el.variants.is_empty() {
            return cast_raw(inner);
        }
        let max_ord = (el.variants.len() - 1) as u128;
        if let TypedExprKind::Const(cv) = &inner.kind {
            match cv {
                ConstVal::Int(n) if *n >= 0 && (*n as u128) <= max_ord => return cast_raw(inner),
                ConstVal::Uint(u) if *u <= max_ord => return cast_raw(inner),
                _ => {}
            }
        }
        let short_name = String::from(el.name.rsplit("::").next().unwrap_or(&el.name));
        let lid = self.alloc_local(String::from("__ec_val"), from, false);
        let vref = TypedExpr {
            kind: TypedExprKind::Local(lid),
            ty: from,
            span,
        };
        let mut stmts = alloc::vec![TypedStmt {
            kind: TypedStmtKind::VarInit {
                local: lid,
                init: Some(inner),
                zero_init: false,
            },
            span,
        }];
        let values: Vec<TypedExpr> = match lanes {
            Some(n) => {
                let base = TypedExpr {
                    kind: TypedExprKind::AddrOf(Box::new(vref.clone())),
                    ty: self.types.make_ptr(from_elem),
                    span,
                };
                let elem_size = self.types.size_of(from_elem);
                (0..n)
                    .map(|i| TypedExpr {
                        kind: TypedExprKind::Index {
                            base: Box::new(base.clone()),
                            index: Box::new(TypedExpr {
                                kind: TypedExprKind::Const(ConstVal::Int(i128::from(i))),
                                ty: TypeId::ISZ,
                                span,
                            }),
                            elem_size,
                            bound: Some(n),
                        },
                        ty: from_elem,
                        span,
                    })
                    .collect()
            }
            None => alloc::vec![vref.clone()],
        };
        for value in values {
            self.push_enum_ordinal_checks(
                &mut stmts,
                value,
                (fbits, fsigned),
                max_ord,
                &short_name,
            );
        }
        TypedExpr {
            kind: TypedExprKind::BlockExpr {
                stmts,
                value: Some(Box::new(cast_raw(vref))),
            },
            ty: enum_ty,
            span,
        }
    }

    /// Appends the safe-mode panics for an integer `value` that is negative
    /// or exceeds `max_ord` as an ordinal of enum `short_name`.
    fn push_enum_ordinal_checks(
        &mut self,
        stmts: &mut Vec<TypedStmt>,
        value: TypedExpr,
        (fbits, fsigned): (u8, bool),
        max_ord: u128,
        short_name: &str,
    ) {
        let (ty, span) = (value.ty, value.span);
        let mut check = |this: &mut Self, op, bound, title: &str, msg: String| {
            let cond = TypedExpr {
                kind: TypedExprKind::Binary {
                    op,
                    lhs: Box::new(value.clone()),
                    rhs: Box::new(TypedExpr {
                        kind: TypedExprKind::Const(bound),
                        ty,
                        span,
                    }),
                },
                ty: TypeId::BOOL,
                span,
            };
            let p = this.build_safe_panic_stmt(
                String::from(title),
                msg,
                alloc::vec![value.clone()],
                span,
            );
            stmts.push(TypedStmt {
                kind: TypedStmtKind::If {
                    label_id: None,
                    cond,
                    then_br: Box::new(p),
                    else_br: None,
                },
                span,
            });
        };
        if fsigned {
            check(
                self,
                BinaryOp::Lt,
                ConstVal::Int(0),
                "Attempt to convert negative value to enum failed.",
                format!("Attempt to convert a negative value (%d) to enum '{short_name}' failed."),
            );
        }
        let type_max: u128 = match (fsigned, fbits >= 128) {
            (true, true) => i128::MAX as u128,
            (true, false) => (1u128 << (fbits - 1)) - 1,
            (false, true) => u128::MAX,
            (false, false) => (1u128 << fbits) - 1,
        };
        if max_ord < type_max {
            let bound = if fsigned {
                ConstVal::Int(max_ord as i128)
            } else {
                ConstVal::Uint(max_ord)
            };
            check(
                self,
                BinaryOp::Gt,
                bound,
                "Failed integer to enum conversion",
                format!(
                    "Attempting to convert %d to enum '{short_name}' failed as the value exceeds the max ordinal ({max_ord})."
                ),
            );
        }
    }

    pub(crate) fn wrap_div_mod_safety(
        &mut self,
        op: BinaryOp,
        l: TypedExpr,
        r: TypedExpr,
        common: TypeId,
        span: Span,
    ) -> TypedExpr {
        if !self.safe_mode_panic_enabled() || !self.types.is_int(common) {
            return TypedExpr {
                kind: TypedExprKind::Binary {
                    op,
                    lhs: Box::new(l),
                    rhs: Box::new(r),
                },
                ty: common,
                span,
            };
        }
        if matches!(
            r.kind,
            TypedExprKind::Const(ConstVal::Int(n)) if n != 0
        ) || matches!(
            r.kind,
            TypedExprKind::Const(ConstVal::Uint(u)) if u != 0
        ) {
            return TypedExpr {
                kind: TypedExprKind::Binary {
                    op,
                    lhs: Box::new(l),
                    rhs: Box::new(r),
                },
                ty: common,
                span,
            };
        }
        let llid = self.alloc_local(String::from("__div_l"), common, false);
        let rlid = self.alloc_local(String::from("__div_r"), common, false);
        let lref = TypedExpr {
            kind: TypedExprKind::Local(llid),
            ty: common,
            span,
        };
        let rref = TypedExpr {
            kind: TypedExprKind::Local(rlid),
            ty: common,
            span,
        };
        let zero_cv = if self.types.int_info(common).is_some_and(|(_, s)| !s) {
            ConstVal::Uint(0)
        } else {
            ConstVal::Int(0)
        };
        let is_zero = TypedExpr {
            kind: TypedExprKind::Binary {
                op: BinaryOp::Eq,
                lhs: Box::new(rref.clone()),
                rhs: Box::new(TypedExpr {
                    kind: TypedExprKind::Const(zero_cv),
                    ty: common,
                    span,
                }),
            },
            ty: TypeId::BOOL,
            span,
        };
        let summary = if op == BinaryOp::Div {
            String::from("Division by zero.")
        } else {
            String::from("% by zero.")
        };
        let panic_stmt = self.build_safe_panic_stmt(summary, String::new(), Vec::new(), span);
        let stmts = alloc::vec![
            TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: llid,
                    init: Some(l),
                    zero_init: false,
                },
                span,
            },
            TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: rlid,
                    init: Some(r),
                    zero_init: false,
                },
                span,
            },
            TypedStmt {
                kind: TypedStmtKind::If {
                    label_id: None,
                    cond: is_zero,
                    then_br: Box::new(panic_stmt),
                    else_br: None,
                },
                span,
            },
        ];
        TypedExpr {
            kind: TypedExprKind::BlockExpr {
                stmts,
                value: Some(Box::new(TypedExpr {
                    kind: TypedExprKind::Binary {
                        op,
                        lhs: Box::new(lref),
                        rhs: Box::new(rref),
                    },
                    ty: common,
                    span,
                })),
            },
            ty: common,
            span,
        }
    }

    pub(crate) fn build_shift_amt_check(
        &mut self,
        amt_ref: TypedExpr,
        lhs_bits: u8,
        span: Span,
    ) -> Option<TypedStmt> {
        let rty = amt_ref.ty;
        let (rbits, rsigned) = self.types.int_info(rty)?;
        let limit = u128::from(lhs_bits);
        let type_max: u128 = if rsigned {
            if rbits >= 128 {
                i128::MAX as u128
            } else {
                (1u128 << (rbits - 1)) - 1
            }
        } else if rbits >= 128 {
            u128::MAX
        } else {
            (1u128 << rbits) - 1
        };
        let neg_cond = if rsigned {
            Some(TypedExpr {
                kind: TypedExprKind::Binary {
                    op: BinaryOp::Lt,
                    lhs: Box::new(amt_ref.clone()),
                    rhs: Box::new(TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Int(0)),
                        ty: rty,
                        span,
                    }),
                },
                ty: TypeId::BOOL,
                span,
            })
        } else {
            None
        };
        let hi_cond = if limit <= type_max {
            let lim_cv = if rsigned {
                ConstVal::Int(limit as i128)
            } else {
                ConstVal::Uint(limit)
            };
            Some(TypedExpr {
                kind: TypedExprKind::Binary {
                    op: BinaryOp::Ge,
                    lhs: Box::new(amt_ref.clone()),
                    rhs: Box::new(TypedExpr {
                        kind: TypedExprKind::Const(lim_cv),
                        ty: rty,
                        span,
                    }),
                },
                ty: TypeId::BOOL,
                span,
            })
        } else {
            None
        };
        let bad = match (neg_cond, hi_cond) {
            (Some(a), Some(b)) => TypedExpr {
                kind: TypedExprKind::Binary {
                    op: BinaryOp::LogOr,
                    lhs: Box::new(a),
                    rhs: Box::new(b),
                },
                ty: TypeId::BOOL,
                span,
            },
            (Some(a), None) => a,
            (None, Some(b)) => b,
            (None, None) => return None,
        };
        let panic_stmt = self.build_safe_panic_stmt(
            String::from("Invalid shift"),
            String::from("Shift amount out of range (was %s)."),
            alloc::vec![amt_ref],
            span,
        );
        Some(TypedStmt {
            kind: TypedStmtKind::If {
                label_id: None,
                cond: bad,
                then_br: Box::new(panic_stmt),
                else_br: None,
            },
            span,
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn wrap_scalar_shift_safety(
        &mut self,
        op: BinaryOp,
        l: TypedExpr,
        r: TypedExpr,
        result_ty: TypeId,
        shift_ty: TypeId,
        lhs_bits: u8,
        span: Span,
    ) -> TypedExpr {
        let emit_raw = |this: &mut Self, lv: TypedExpr, rv: TypedExpr| {
            let lc = this.cast_internal(lv, result_ty);
            let rc = this.cast_internal(rv, shift_ty);
            TypedExpr {
                kind: TypedExprKind::Binary {
                    op,
                    lhs: Box::new(lc),
                    rhs: Box::new(rc),
                },
                ty: result_ty,
                span,
            }
        };
        if !self.safe_mode_panic_enabled() {
            return emit_raw(self, l, r);
        }
        if let TypedExprKind::Const(cv) = &r.kind {
            match cv {
                ConstVal::Int(n) if *n >= 0 && (*n as u128) < u128::from(lhs_bits) => {
                    return emit_raw(self, l, r);
                }
                ConstVal::Uint(u) if *u < u128::from(lhs_bits) => {
                    return emit_raw(self, l, r);
                }
                _ => {}
            }
        }
        let lty = l.ty;
        let rty = r.ty;
        let llid = self.alloc_local(String::from("__sh_l"), lty, false);
        let rlid = self.alloc_local(String::from("__sh_r"), rty, false);
        let lref = TypedExpr {
            kind: TypedExprKind::Local(llid),
            ty: lty,
            span,
        };
        let rref = TypedExpr {
            kind: TypedExprKind::Local(rlid),
            ty: rty,
            span,
        };
        let mut stmts = alloc::vec![
            TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: llid,
                    init: Some(l),
                    zero_init: false,
                },
                span,
            },
            TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: rlid,
                    init: Some(r),
                    zero_init: false,
                },
                span,
            },
        ];
        if let Some(chk) = self.build_shift_amt_check(rref.clone(), lhs_bits, span) {
            stmts.push(chk);
        }
        let body = emit_raw(self, lref, rref);
        TypedExpr {
            kind: TypedExprKind::BlockExpr {
                stmts,
                value: Some(Box::new(body)),
            },
            ty: result_ty,
            span,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn wrap_vector_shift_safety(
        &mut self,
        op: BinaryOp,
        l: TypedExpr,
        r: TypedExpr,
        vty: TypeId,
        lhs_bits: u8,
        len: u64,
        span: Span,
    ) -> TypedExpr {
        let coerce_shift_rhs = |this: &mut Self, rhs: TypedExpr| -> TypedExpr {
            if rhs.ty == vty {
                return rhs;
            }
            if this
                .types
                .vector_info(rhs.ty)
                .is_some_and(|(_, rl)| rl == len)
            {
                return this.cast_internal(rhs, vty);
            }
            if let Some((ve, _)) = this.types.vector_info(vty)
                && this.types.is_int(this.types.underlying_repr(rhs.ty))
            {
                let sc = this.cast_internal(rhs, ve);
                return TypedExpr {
                    kind: TypedExprKind::VectorSplat(Box::new(sc)),
                    ty: vty,
                    span,
                };
            }
            this.coerce_expr(rhs, vty)
        };
        if !self.safe_mode_panic_enabled() {
            let lv = self.coerce_vector_operand(l, vty);
            let rv = coerce_shift_rhs(self, r);
            return TypedExpr {
                kind: TypedExprKind::Binary {
                    op,
                    lhs: Box::new(lv),
                    rhs: Box::new(rv),
                },
                ty: vty,
                span,
            };
        }
        let lty = l.ty;
        let rty = r.ty;
        let llid = self.alloc_local(String::from("__vsh_l"), lty, false);
        let rlid = self.alloc_local(String::from("__vsh_r"), rty, false);
        let lref = TypedExpr {
            kind: TypedExprKind::Local(llid),
            ty: lty,
            span,
        };
        let rref = TypedExpr {
            kind: TypedExprKind::Local(rlid),
            ty: rty,
            span,
        };
        let mut stmts = alloc::vec![
            TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: llid,
                    init: Some(l),
                    zero_init: false,
                },
                span,
            },
            TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: rlid,
                    init: Some(r),
                    zero_init: false,
                },
                span,
            },
        ];
        if let Some((relem, rlen)) = self.types.vector_info(rty) {
            let rptr_ty = self.types.make_ptr(relem);
            let resz = self.types.size_of(relem);
            for i in 0..rlen.min(len) {
                let lane = TypedExpr {
                    kind: TypedExprKind::Index {
                        base: Box::new(TypedExpr {
                            kind: TypedExprKind::AddrOf(Box::new(rref.clone())),
                            ty: rptr_ty,
                            span,
                        }),
                        index: Box::new(TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Int(i128::from(i))),
                            ty: TypeId::ISZ,
                            span,
                        }),
                        elem_size: resz,
                        bound: None,
                    },
                    ty: relem,
                    span,
                };
                if let Some(chk) = self.build_shift_amt_check(lane, lhs_bits, span) {
                    stmts.push(chk);
                }
            }
        } else if self.types.is_int(rty)
            && let Some(chk) = self.build_shift_amt_check(rref.clone(), lhs_bits, span)
        {
            stmts.push(chk);
        }
        let lv = self.coerce_vector_operand(lref, vty);
        let rv = coerce_shift_rhs(self, rref);
        TypedExpr {
            kind: TypedExprKind::BlockExpr {
                stmts,
                value: Some(Box::new(TypedExpr {
                    kind: TypedExprKind::Binary {
                        op,
                        lhs: Box::new(lv),
                        rhs: Box::new(rv),
                    },
                    ty: vty,
                    span,
                })),
            },
            ty: vty,
            span,
        }
    }

    /// Emit safe-mode bounds checks for array, vector, or slice element indexing.
    /// Returns `(check_stmts, checked_isz_index)`.
    pub(crate) fn build_index_bounds_checks(
        &mut self,
        len_expr: TypedExpr,
        raw_idx: TypedExpr,
        from_end: bool,
        span: Span,
    ) -> (Vec<TypedStmt>, TypedExpr) {
        let len_const: Option<u64> = match len_expr.kind {
            TypedExprKind::Const(ConstVal::Uint(u)) => Some(u as u64),
            TypedExprKind::Const(ConstVal::Int(i)) if i >= 0 => Some(i as u64),
            _ => None,
        };
        let coerce_to_isz = |this: &mut Self, ix: TypedExpr| -> TypedExpr {
            this.coerce_index_expr(ix, TypeId::ISZ, false)
        };
        // Fast path: compile-time in-bounds constant index on fixed-length array/vector.
        if let Some(n) = len_const {
            let idx_val: Option<i128> = match raw_idx.kind {
                TypedExprKind::Const(ConstVal::Int(v)) => Some(v),
                TypedExprKind::Const(ConstVal::Uint(v)) => i128::try_from(v).ok(),
                _ => None,
            };
            if let Some(iv) = idx_val {
                let eff = if from_end { i128::from(n) - iv } else { iv };
                if eff >= 0 && (eff as u128) < u128::from(n) {
                    return (
                        Vec::new(),
                        TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Int(eff)),
                            ty: TypeId::ISZ,
                            span,
                        },
                    );
                }
            }
        }
        let mut stmts = Vec::new();
        let len_usz = self.cast_internal(len_expr, TypeId::USZ);
        let len_ref = if matches!(len_usz.kind, TypedExprKind::Const(_)) {
            len_usz
        } else {
            let llid = self.alloc_local(String::from("__idx_len"), TypeId::USZ, false);
            stmts.push(TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: llid,
                    init: Some(len_usz),
                    zero_init: false,
                },
                span,
            });
            TypedExpr {
                kind: TypedExprKind::Local(llid),
                ty: TypeId::USZ,
                span,
            }
        };

        if from_end {
            let idx_isz = coerce_to_isz(self, raw_idx);
            let len_isz = self.cast_internal(len_ref.clone(), TypeId::ISZ);
            let diff = TypedExpr {
                kind: TypedExprKind::Binary {
                    op: BinaryOp::Sub,
                    lhs: Box::new(len_isz),
                    rhs: Box::new(idx_isz),
                },
                ty: TypeId::ISZ,
                span,
            };
            let flid = self.alloc_local(String::from("__idx_fe"), TypeId::ISZ, false);
            let fref = TypedExpr {
                kind: TypedExprKind::Local(flid),
                ty: TypeId::ISZ,
                span,
            };
            stmts.push(TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: flid,
                    init: Some(diff),
                    zero_init: false,
                },
                span,
            });
            let is_neg = TypedExpr {
                kind: TypedExprKind::Binary {
                    op: BinaryOp::Lt,
                    lhs: Box::new(fref.clone()),
                    rhs: Box::new(TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Int(0)),
                        ty: TypeId::ISZ,
                        span,
                    }),
                },
                ty: TypeId::BOOL,
                span,
            };
            let neg_panic = self.build_safe_panic_stmt(
                String::from("Negative array indexing"),
                String::from("Negative array indexing (index was %d)"),
                alloc::vec![fref.clone()],
                span,
            );
            stmts.push(TypedStmt {
                kind: TypedStmtKind::If {
                    label_id: None,
                    cond: is_neg,
                    then_br: Box::new(neg_panic),
                    else_br: None,
                },
                span,
            });
            let fref_usz = self.cast_internal(fref.clone(), TypeId::USZ);
            let is_oob = TypedExpr {
                kind: TypedExprKind::Binary {
                    op: BinaryOp::Ge,
                    lhs: Box::new(fref_usz),
                    rhs: Box::new(len_ref.clone()),
                },
                ty: TypeId::BOOL,
                span,
            };
            let oob_panic = self.build_safe_panic_stmt(
                String::from("Array index out of bounds"),
                String::from("Array index out of bounds (array had size %d, index was %d)"),
                alloc::vec![len_ref, fref.clone()],
                span,
            );
            stmts.push(TypedStmt {
                kind: TypedStmtKind::If {
                    label_id: None,
                    cond: is_oob,
                    then_br: Box::new(oob_panic),
                    else_br: None,
                },
                span,
            });
            return (stmts, fref);
        }

        let rty = raw_idx.ty;
        let is_signed = self.types.int_info(rty).is_some_and(|(_, s)| s);
        let ilid = self.alloc_local(String::from("__idx_v"), rty, false);
        let iref = TypedExpr {
            kind: TypedExprKind::Local(ilid),
            ty: rty,
            span,
        };
        stmts.push(TypedStmt {
            kind: TypedStmtKind::VarInit {
                local: ilid,
                init: Some(raw_idx),
                zero_init: false,
            },
            span,
        });
        if is_signed {
            let is_neg = TypedExpr {
                kind: TypedExprKind::Binary {
                    op: BinaryOp::Lt,
                    lhs: Box::new(iref.clone()),
                    rhs: Box::new(TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Int(0)),
                        ty: rty,
                        span,
                    }),
                },
                ty: TypeId::BOOL,
                span,
            };
            let neg_panic = self.build_safe_panic_stmt(
                String::from("Negative array indexing"),
                String::from("Negative array indexing (index was %d)"),
                alloc::vec![iref.clone()],
                span,
            );
            stmts.push(TypedStmt {
                kind: TypedStmtKind::If {
                    label_id: None,
                    cond: is_neg,
                    then_br: Box::new(neg_panic),
                    else_br: None,
                },
                span,
            });
        }
        let iref_usz = self.cast_internal(iref.clone(), TypeId::USZ);
        let is_oob = TypedExpr {
            kind: TypedExprKind::Binary {
                op: BinaryOp::Ge,
                lhs: Box::new(iref_usz),
                rhs: Box::new(len_ref.clone()),
            },
            ty: TypeId::BOOL,
            span,
        };
        let oob_panic = self.build_safe_panic_stmt(
            String::from("Array index out of bounds"),
            String::from("Array index out of bounds (array had size %d, index was %d)"),
            alloc::vec![len_ref, iref.clone()],
            span,
        );
        stmts.push(TypedStmt {
            kind: TypedStmtKind::If {
                label_id: None,
                cond: is_oob,
                then_br: Box::new(oob_panic),
                else_br: None,
            },
            span,
        });
        let final_isz = coerce_to_isz(self, iref);
        (stmts, final_isz)
    }

    pub(crate) fn build_slice_start_checks(
        &mut self,
        raw_start: TypedExpr,
        start_from_end: bool,
        total_len: TypedExpr,
        has_known_len: bool,
        span: Span,
    ) -> (Vec<TypedStmt>, TypedExpr) {
        let mut stmts = Vec::new();
        let rty = raw_start.ty;
        let is_signed = self.types.int_info(rty).is_some_and(|(_, s)| s);
        let lo_isz = if start_from_end {
            let t_isz = self.cast_internal(total_len.clone(), TypeId::ISZ);
            let s_isz = self.coerce_index_expr(raw_start, TypeId::ISZ, false);
            TypedExpr {
                kind: TypedExprKind::Binary {
                    op: BinaryOp::Sub,
                    lhs: Box::new(t_isz),
                    rhs: Box::new(s_isz),
                },
                ty: TypeId::ISZ,
                span,
            }
        } else if is_signed {
            self.coerce_index_expr(raw_start, TypeId::ISZ, false)
        } else {
            let s_usz = self.coerce_index_expr(raw_start, TypeId::USZ, false);
            if has_known_len && self.safe_mode_panic_enabled() {
                let slid = self.alloc_local(String::from("__sl_lo_u"), TypeId::USZ, false);
                let sref = TypedExpr {
                    kind: TypedExprKind::Local(slid),
                    ty: TypeId::USZ,
                    span,
                };
                stmts.push(TypedStmt {
                    kind: TypedStmtKind::VarInit {
                        local: slid,
                        init: Some(s_usz),
                        zero_init: false,
                    },
                    span,
                });
                let gt_len = TypedExpr {
                    kind: TypedExprKind::Binary {
                        op: BinaryOp::Gt,
                        lhs: Box::new(sref.clone()),
                        rhs: Box::new(total_len.clone()),
                    },
                    ty: TypeId::BOOL,
                    span,
                };
                let p = self.build_safe_panic_stmt(
                    String::from("Index exceeds array len"),
                    String::from("Index exceeds array length (array had size %d, index was %d)."),
                    alloc::vec![total_len, sref.clone()],
                    span,
                );
                stmts.push(TypedStmt {
                    kind: TypedStmtKind::If {
                        label_id: None,
                        cond: gt_len,
                        then_br: Box::new(p),
                        else_br: None,
                    },
                    span,
                });
                return (stmts, sref);
            }
            return (stmts, s_usz);
        };
        let slid = self.alloc_local(String::from("__sl_lo_s"), TypeId::ISZ, false);
        let sref = TypedExpr {
            kind: TypedExprKind::Local(slid),
            ty: TypeId::ISZ,
            span,
        };
        stmts.push(TypedStmt {
            kind: TypedStmtKind::VarInit {
                local: slid,
                init: Some(lo_isz),
                zero_init: false,
            },
            span,
        });
        if has_known_len && self.safe_mode_panic_enabled() {
            let is_neg = TypedExpr {
                kind: TypedExprKind::Binary {
                    op: BinaryOp::Lt,
                    lhs: Box::new(sref.clone()),
                    rhs: Box::new(TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Int(0)),
                        ty: TypeId::ISZ,
                        span,
                    }),
                },
                ty: TypeId::BOOL,
                span,
            };
            let neg_p = self.build_safe_panic_stmt(
                String::from("Negative value"),
                String::from("Negative indexing (%d)"),
                alloc::vec![sref.clone()],
                span,
            );
            stmts.push(TypedStmt {
                kind: TypedStmtKind::If {
                    label_id: None,
                    cond: is_neg,
                    then_br: Box::new(neg_p),
                    else_br: None,
                },
                span,
            });
            let sref_usz = self.cast_internal(sref.clone(), TypeId::USZ);
            let gt_len = TypedExpr {
                kind: TypedExprKind::Binary {
                    op: BinaryOp::Gt,
                    lhs: Box::new(sref_usz),
                    rhs: Box::new(total_len.clone()),
                },
                ty: TypeId::BOOL,
                span,
            };
            let gt_p = self.build_safe_panic_stmt(
                String::from("Index exceeds array len"),
                String::from("Index exceeds array length (array had size %d, index was %d)."),
                alloc::vec![total_len, sref.clone()],
                span,
            );
            stmts.push(TypedStmt {
                kind: TypedStmtKind::If {
                    label_id: None,
                    cond: gt_len,
                    then_br: Box::new(gt_p),
                    else_br: None,
                },
                span,
            });
        }
        let sref_usz = self.cast_internal(sref, TypeId::USZ);
        (stmts, sref_usz)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn build_slice_end_checks(
        &mut self,
        lo_usz: &TypedExpr,
        raw_end: TypedExpr,
        end_from_end: bool,
        is_len: bool,
        total_len: &TypedExpr,
        has_known_len: bool,
        span: Span,
    ) -> (Vec<TypedStmt>, TypedExpr) {
        let mut stmts = Vec::new();
        let rty = raw_end.ty;
        let is_signed = self.types.int_info(rty).is_some_and(|(_, s)| s);
        if is_len {
            let (eff_end, eff_ty, eff_signed) = if end_from_end {
                let t_isz = self.cast_internal(total_len.clone(), TypeId::ISZ);
                let e_isz = self.coerce_index_expr(raw_end, TypeId::ISZ, true);
                (
                    TypedExpr {
                        kind: TypedExprKind::Binary {
                            op: BinaryOp::Sub,
                            lhs: Box::new(t_isz),
                            rhs: Box::new(e_isz),
                        },
                        ty: TypeId::ISZ,
                        span,
                    },
                    TypeId::ISZ,
                    true,
                )
            } else {
                let _ = self.coerce_index_expr(raw_end.clone(), TypeId::ISZ, true);
                (raw_end, rty, is_signed)
            };
            let len_lid = self.alloc_local(String::from("__sl_len_v"), eff_ty, false);
            let len_ref = TypedExpr {
                kind: TypedExprKind::Local(len_lid),
                ty: eff_ty,
                span,
            };
            stmts.push(TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: len_lid,
                    init: Some(eff_end),
                    zero_init: false,
                },
                span,
            });
            if self.safe_mode_panic_enabled() {
                if eff_signed {
                    let is_neg = TypedExpr {
                        kind: TypedExprKind::Binary {
                            op: BinaryOp::Lt,
                            lhs: Box::new(len_ref.clone()),
                            rhs: Box::new(TypedExpr {
                                kind: TypedExprKind::Const(ConstVal::Int(0)),
                                ty: eff_ty,
                                span,
                            }),
                        },
                        ty: TypeId::BOOL,
                        span,
                    };
                    let neg_p = self.build_safe_panic_stmt(
                        String::from("Negative slice length"),
                        String::from("Negative value (%d) given for slice length."),
                        alloc::vec![len_ref.clone()],
                        span,
                    );
                    stmts.push(TypedStmt {
                        kind: TypedStmtKind::If {
                            label_id: None,
                            cond: is_neg,
                            then_br: Box::new(neg_p),
                            else_br: None,
                        },
                        span,
                    });
                }
                if has_known_len {
                    let l_usz = self.cast_internal(len_ref.clone(), TypeId::USZ);
                    let sum = TypedExpr {
                        kind: TypedExprKind::Binary {
                            op: BinaryOp::Add,
                            lhs: Box::new(lo_usz.clone()),
                            rhs: Box::new(l_usz),
                        },
                        ty: TypeId::USZ,
                        span,
                    };
                    let oob = TypedExpr {
                        kind: TypedExprKind::Binary {
                            op: BinaryOp::Gt,
                            lhs: Box::new(sum.clone()),
                            rhs: Box::new(total_len.clone()),
                        },
                        ty: TypeId::BOOL,
                        span,
                    };
                    let end_idx = TypedExpr {
                        kind: TypedExprKind::Binary {
                            op: BinaryOp::Sub,
                            lhs: Box::new(sum),
                            rhs: Box::new(TypedExpr {
                                kind: TypedExprKind::Const(ConstVal::Uint(1)),
                                ty: TypeId::USZ,
                                span,
                            }),
                        },
                        ty: TypeId::USZ,
                        span,
                    };
                    let oob_p = self.build_safe_panic_stmt(
                        String::from("End index out of bounds"),
                        String::from(
                            "End index out of bounds (end index of %d exceeds size of %d)",
                        ),
                        alloc::vec![end_idx, total_len.clone()],
                        span,
                    );
                    stmts.push(TypedStmt {
                        kind: TypedStmtKind::If {
                            label_id: None,
                            cond: oob,
                            then_br: Box::new(oob_p),
                            else_br: None,
                        },
                        span,
                    });
                }
            }
            let out = self.cast_internal(len_ref, TypeId::USZ);
            return (stmts, out);
        }

        // Range end `arr[lo..hi]` (inclusive `hi`).
        let hi_isz = if end_from_end {
            let t_isz = self.cast_internal(total_len.clone(), TypeId::ISZ);
            let e_isz = self.coerce_index_expr(raw_end, TypeId::ISZ, false);
            TypedExpr {
                kind: TypedExprKind::Binary {
                    op: BinaryOp::Sub,
                    lhs: Box::new(t_isz),
                    rhs: Box::new(e_isz),
                },
                ty: TypeId::ISZ,
                span,
            }
        } else {
            self.coerce_index_expr(raw_end, TypeId::ISZ, false)
        };
        let hlid = self.alloc_local(String::from("__sl_hi_s"), TypeId::ISZ, false);
        let href = TypedExpr {
            kind: TypedExprKind::Local(hlid),
            ty: TypeId::ISZ,
            span,
        };
        stmts.push(TypedStmt {
            kind: TypedStmtKind::VarInit {
                local: hlid,
                init: Some(hi_isz),
                zero_init: false,
            },
            span,
        });
        let lo_isz = self.cast_internal(lo_usz.clone(), TypeId::ISZ);
        let hi_plus_1 = TypedExpr {
            kind: TypedExprKind::Binary {
                op: BinaryOp::Add,
                lhs: Box::new(href.clone()),
                rhs: Box::new(TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Int(1)),
                    ty: TypeId::ISZ,
                    span,
                }),
            },
            ty: TypeId::ISZ,
            span,
        };
        if has_known_len && self.safe_mode_panic_enabled() {
            let neg_size = TypedExpr {
                kind: TypedExprKind::Binary {
                    op: BinaryOp::Lt,
                    lhs: Box::new(hi_plus_1.clone()),
                    rhs: Box::new(lo_isz.clone()),
                },
                ty: TypeId::BOOL,
                span,
            };
            let neg_p = self.build_safe_panic_stmt(
                String::from("Negative size"),
                String::from("Negative size (slice was: [%d..%d])"),
                alloc::vec![lo_isz.clone(), href.clone()],
                span,
            );
            stmts.push(TypedStmt {
                kind: TypedStmtKind::If {
                    label_id: None,
                    cond: neg_size,
                    then_br: Box::new(neg_p),
                    else_br: None,
                },
                span,
            });
            let total_isz = self.cast_internal(total_len.clone(), TypeId::ISZ);
            let non_empty = TypedExpr {
                kind: TypedExprKind::Binary {
                    op: BinaryOp::Gt,
                    lhs: Box::new(hi_plus_1.clone()),
                    rhs: Box::new(lo_isz.clone()),
                },
                ty: TypeId::BOOL,
                span,
            };
            let hi_oob = TypedExpr {
                kind: TypedExprKind::Binary {
                    op: BinaryOp::Ge,
                    lhs: Box::new(href.clone()),
                    rhs: Box::new(total_isz),
                },
                ty: TypeId::BOOL,
                span,
            };
            let bad_end = TypedExpr {
                kind: TypedExprKind::Binary {
                    op: BinaryOp::LogAnd,
                    lhs: Box::new(non_empty),
                    rhs: Box::new(hi_oob),
                },
                ty: TypeId::BOOL,
                span,
            };
            let oob_p = self.build_safe_panic_stmt(
                String::from("End index out of bounds"),
                String::from("End index out of bounds (end index of %d exceeds size of %d)"),
                alloc::vec![href, total_len.clone()],
                span,
            );
            stmts.push(TypedStmt {
                kind: TypedStmtKind::If {
                    label_id: None,
                    cond: bad_end,
                    then_br: Box::new(oob_p),
                    else_br: None,
                },
                span,
            });
        }
        let len_isz = TypedExpr {
            kind: TypedExprKind::Binary {
                op: BinaryOp::Sub,
                lhs: Box::new(hi_plus_1),
                rhs: Box::new(lo_isz),
            },
            ty: TypeId::ISZ,
            span,
        };
        let len_usz = self.cast_internal(len_isz, TypeId::USZ);
        (stmts, len_usz)
    }

    pub(crate) fn build_slice_copy_len_check(
        &mut self,
        dst_len: TypedExpr,
        src_len: TypedExpr,
        span: Span,
    ) -> TypedStmt {
        let ne = TypedExpr {
            kind: TypedExprKind::Binary {
                op: BinaryOp::Ne,
                lhs: Box::new(dst_len.clone()),
                rhs: Box::new(src_len.clone()),
            },
            ty: TypeId::BOOL,
            span,
        };
        let p = self.build_safe_panic_stmt(
            String::from("Length mismatch"),
            String::from("Slice copy length mismatch (%d != %d)."),
            alloc::vec![dst_len, src_len],
            span,
        );
        TypedStmt {
            kind: TypedStmtKind::If {
                label_id: None,
                cond: ne,
                then_br: Box::new(p),
                else_br: None,
            },
            span,
        }
    }

    pub(crate) fn wrap_typeid_prop_safety(
        &mut self,
        prop: &str,
        obj: TypedExpr,
        res_ty: TypeId,
        builtin_kind: C3Builtin,
        span: Span,
    ) -> TypedExpr {
        if !self.safe_mode_panic_enabled() {
            return TypedExpr {
                kind: TypedExprKind::Builtin {
                    kind: builtin_kind,
                    args: alloc::vec![obj],
                },
                ty: res_ty,
                span,
            };
        }
        // Valid `canonical_type_kind` ordinals:
        // inner: ENUM(8), CONSTDEF(9), BITSTRUCT(12), OPTIONAL(14), ARRAY(15), SLICE(16), VECTOR(17), DISTINCT(18), POINTER(19)
        // names: ENUM(8), CONSTDEF(9)
        // len:   ENUM(8), CONSTDEF(9), ARRAY(15), SLICE(16), VECTOR(17)
        let (valid_kinds, summary): (&[i128], &str) = match prop {
            "inner" => (
                &[8, 9, 12, 14, 15, 16, 17, 18, 19],
                "Attempted to access 'inner' on non composite type",
            ),
            "names" => (
                &[8, 9],
                "Attempted to access 'names' on non enum/fault type.",
            ),
            "len" | "elements" => (
                &[8, 9, 15, 16, 17],
                "Attempted to access 'len' on non array type",
            ),
            _ => {
                return TypedExpr {
                    kind: TypedExprKind::Builtin {
                        kind: builtin_kind,
                        args: alloc::vec![obj],
                    },
                    ty: res_ty,
                    span,
                };
            }
        };
        let tid_lid = self.alloc_local(String::from("__tid_chk"), TypeId::TYPEID, false);
        let k_lid = self.alloc_local(String::from("__tid_k"), TypeId::CHAR, false);
        let tid_ref = TypedExpr {
            kind: TypedExprKind::Local(tid_lid),
            ty: TypeId::TYPEID,
            span,
        };
        let k_ref = TypedExpr {
            kind: TypedExprKind::Local(k_lid),
            ty: TypeId::CHAR,
            span,
        };
        let mut is_valid: Option<TypedExpr> = None;
        for &vk in valid_kinds {
            let eq = TypedExpr {
                kind: TypedExprKind::Binary {
                    op: BinaryOp::Eq,
                    lhs: Box::new(k_ref.clone()),
                    rhs: Box::new(TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Uint(vk as u128)),
                        ty: TypeId::CHAR,
                        span,
                    }),
                },
                ty: TypeId::BOOL,
                span,
            };
            is_valid = Some(match is_valid {
                None => eq,
                Some(prev) => TypedExpr {
                    kind: TypedExprKind::Binary {
                        op: BinaryOp::LogOr,
                        lhs: Box::new(prev),
                        rhs: Box::new(eq),
                    },
                    ty: TypeId::BOOL,
                    span,
                },
            });
        }
        let not_valid = TypedExpr {
            kind: TypedExprKind::Unary {
                op: crate::c3::hir::TypedUnaryOp::LogNot,
                expr: Box::new(is_valid.unwrap()),
            },
            ty: TypeId::BOOL,
            span,
        };
        let panic_stmt =
            self.build_safe_panic_stmt(String::from(summary), String::new(), Vec::new(), span);
        let stmts = alloc::vec![
            TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: tid_lid,
                    init: Some(obj),
                    zero_init: false,
                },
                span,
            },
            TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: k_lid,
                    init: Some(TypedExpr {
                        kind: TypedExprKind::Builtin {
                            kind: C3Builtin::TypeidKind,
                            args: alloc::vec![tid_ref.clone()],
                        },
                        ty: TypeId::CHAR,
                        span,
                    }),
                    zero_init: false,
                },
                span,
            },
            TypedStmt {
                kind: TypedStmtKind::If {
                    label_id: None,
                    cond: not_valid,
                    then_br: Box::new(panic_stmt),
                    else_br: None,
                },
                span,
            },
        ];
        TypedExpr {
            kind: TypedExprKind::BlockExpr {
                stmts,
                value: Some(Box::new(TypedExpr {
                    kind: TypedExprKind::Builtin {
                        kind: builtin_kind,
                        args: alloc::vec![tid_ref],
                    },
                    ty: res_ty,
                    span,
                })),
            },
            ty: res_ty,
            span,
        }
    }
}
