//! Returns, breaks, and continues across scopes.

use super::super::Peer;
use super::super::comptime_val::*;
use super::super::eval::DeferItem;
use super::{FnAnalyzer, ResultLoc, constant_of};
use crate::zig::ast::*;
use crate::zig::hir::*;
use crate::zig::span::Span;
use crate::zig::types::*;
use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

impl<'a> FnAnalyzer<'a> {
    /// Whether `e` cannot evaluate to an error by its form, as Zig's
    /// `nodeMayEvalToError` decides: an initializer, a literal, an operator
    /// other than `orelse`, an unlabeled block or a type.
    fn never_an_error(&self, mut e: ExprId) -> bool {
        loop {
            return match &self.sema.files[self.file.0 as usize].ast.expr(e).kind {
                ExprKind::Try(x)
                | ExprKind::Comptime(x)
                | ExprKind::NoSuspend(x)
                | ExprKind::UnwrapOptional(x) => {
                    e = *x;
                    continue;
                }
                ExprKind::ErrorValue(_)
                | ExprKind::Asm(_)
                | ExprKind::Ident(_)
                | ExprKind::Field { .. }
                | ExprKind::Deref(_)
                | ExprKind::Index { .. }
                | ExprKind::Call { .. }
                | ExprKind::If { .. }
                | ExprKind::While { .. }
                | ExprKind::For { .. }
                | ExprKind::Switch { .. }
                | ExprKind::Catch { .. }
                | ExprKind::Block { label: Some(_), .. } => false,
                ExprKind::Binary { op, .. } => *op != BinaryOp::Orelse,
                ExprKind::BuiltinCall { name, .. } => !matches!(
                    name.as_str(),
                    "as" | "call" | "errorCast" | "field" | "errorFromInt"
                ),
                _ => true,
            };
        }
    }

    /// Whether the error union `e` holds no error: a wrapped payload or a
    /// constant whose error code is 0. A `return` of one runs no errdefer.
    fn known_non_error(&self, e: &HirExpr) -> bool {
        matches!(self.sema.types.get(e.ty), TypeKind::ErrorUnion { .. })
            && match &e.kind {
                HirExprKind::ErrorUnionOk(_) => true,
                HirExprKind::ConstAggregate { bytes, .. } => bytes.get(..2) == Some(&[0, 0][..]),
                _ => false,
            }
    }

    pub(super) fn check_return(&mut self, val_expr: Option<ExprId>, span: Span) -> HirExpr {
        if self.in_naked_fn() && self.inlined.is_empty() {
            let note = vec![(span, String::from("can only return using assembly"))];
            let msg = "cannot return from naked function";
            self.sema.err_with_notes(self.file, span, msg, note);
        }
        let val = val_expr.map(|ve| {
            // Keep a pointer to comptime storage typed until its immediate
            // consumer, without turning it into a runtime address.
            if self.inlined.last().is_some_and(|f| f.pointer_operand) && self.comptime_reference(ve)
            {
                let Some(cv) = self.eval_comptime_checked(ve, Some(self.ret_ty), span) else {
                    return (self.void_expr(span), false);
                };
                let cv = self.sema.coerce_comptime(self.file, span, cv, self.ret_ty);
                let at = self.expr_span(ve);
                self.inlined.last_mut().unwrap().comptime_pointer = Some(at);
                return (
                    HirExpr {
                        kind: HirExprKind::Comptime(cv.val),
                        ty: cv.ty,
                        span,
                    },
                    false,
                );
            }
            let raw = self.check_expr(ve, Some(self.ret_ty));
            // As Zig's `ret_is_non_err`, an operand that cannot be an error
            // runs no errdefer, which is then never analyzed.
            let may_err = !self.never_an_error(ve)
                && matches!(
                    self.sema.types.get(raw.ty),
                    TypeKind::ErrorUnion { .. } | TypeKind::ErrorSet(_) | TypeKind::AnyError
                );
            (self.coerce_hir(raw, self.ret_ty), may_err)
        });
        self.return_value(val, span)
    }

    /// Leaves the function with `value`: a `return`, or a `break` out of the
    /// block an inlined body is analyzed in, as Zig's `analyzeRet`.
    pub(super) fn leave_fn(&mut self, value: Option<Box<HirExpr>>, span: Span) -> HirExpr {
        let kind = match self.inlined.last() {
            Some(f) => {
                self.scopes[0]
                    .breaks
                    .push(Peer::typed(self.ret_ty, Some(span)));
                HirExprKind::Break {
                    label: f.label,
                    value,
                }
            }
            None => HirExprKind::Return(value),
        };
        HirExpr {
            kind,
            ty: TypeId::NORETURN,
            span,
        }
    }

    /// The run-time `return` of the value a `comptime` block returned.
    pub(super) fn comptime_return(&mut self, cv: TypedComptime, span: Span) -> HirExpr {
        if self.ret_ty == TypeId::VOID {
            return self.return_value(None, span);
        }
        let may_err = matches!(
            cv.val,
            ComptimeVal::Error(_) | ComptimeVal::ErrorUnion(Err(_))
        );
        let raw = self.comptime_to_hir(cv, Some(self.ret_ty), span);
        self.return_value(Some((raw, may_err)), span)
    }

    /// `return` with the analyzed operand `val` and whether it may be an error.
    fn return_value(&mut self, val: Option<(HirExpr, bool)>, span: Span) -> HirExpr {
        let mut stmts = Vec::new();
        let has_defers = self
            .scopes
            .iter()
            .any(|s| s.cleanups.iter().any(|c| matches!(c, DeferItem::Defer(_))));
        let has_errdefers = self.scopes.iter().any(|s| {
            s.cleanups
                .iter()
                .any(|c| matches!(c, DeferItem::ErrDefer { .. }))
        });

        let ret_val = match val {
            Some((raw, may_err)) => {
                let coerced = self.coerce_hir(raw, self.ret_ty);
                // A known return may depend on an inline binding. Keep its
                // value before the callee's local names leave scope.
                let coerced = if !self.inlined.is_empty()
                    && (matches!(
                        coerced.kind,
                        HirExprKind::OptionalWrap(_) | HirExprKind::ErrorUnionOk(_)
                    ) || (matches!(coerced.kind, HirExprKind::Local(_))
                        && (self.sema.types.is_int(coerced.ty)
                            || self.sema.types.is_float(coerced.ty)
                            || coerced.ty == TypeId::BOOL)))
                    && let Some(cv) = self.constant_operand(&coerced)
                {
                    self.comptime_to_hir(cv, None, span)
                } else {
                    coerced
                };
                let may_err = may_err && !self.known_non_error(&coerced);
                let is_eu = matches!(
                    self.sema.types.get(self.ret_ty),
                    TypeKind::ErrorUnion { .. }
                );
                let known = (!is_eu && (has_defers || has_errdefers))
                    .then(|| self.known_value(&coerced))
                    .flatten();
                if let Some(cv) = known {
                    // As in Zig's ZIR, the operand keeps its value across the
                    // `defer`s; a type with no errors runs no `errdefer`.
                    stmts.push(HirStmt::Expr(coerced));
                    self.emit_cleanups_lifo(0, None, true, span, &mut stmts);
                    Some(Box::new(self.comptime_to_hir(cv, Some(self.ret_ty), span)))
                } else if has_defers || has_errdefers {
                    let rloc =
                        self.alloc_local(String::from("__ret"), self.ret_ty, false, None, span);
                    stmts.push(HirStmt::InitLocal {
                        local: rloc,
                        value: Some(coerced),
                        span,
                    });
                    let eloc = if has_errdefers
                        && may_err
                        && matches!(
                            self.sema.types.get(self.ret_ty),
                            TypeKind::ErrorUnion { .. }
                        ) {
                        let el = self.alloc_local(
                            String::from("__reterr"),
                            TypeId::ANYERROR,
                            false,
                            None,
                            span,
                        );
                        stmts.push(HirStmt::InitLocal {
                            local: el,
                            value: Some(HirExpr {
                                kind: HirExprKind::ErrorUnionCode(Box::new(HirExpr {
                                    kind: HirExprKind::Local(rloc),
                                    ty: self.ret_ty,
                                    span,
                                })),
                                ty: TypeId::ANYERROR,
                                span,
                            }),
                            span,
                        });
                        Some(el)
                    } else {
                        None
                    };
                    // As AstGen's `ret`: an operand that may be an error decides
                    // which of them run.
                    let flow = eloc.and_then(|_| self.condition(span));
                    self.under(flow, |s| {
                        s.emit_cleanups_lifo(0, eloc, true, span, &mut stmts)
                    });
                    Some(Box::new(HirExpr {
                        kind: HirExprKind::Local(rloc),
                        ty: self.ret_ty,
                        span,
                    }))
                } else {
                    Some(Box::new(coerced))
                }
            }
            None => {
                if has_defers {
                    self.emit_defers_from(0, &mut stmts);
                }
                if matches!(
                    self.sema.types.get(self.ret_ty),
                    TypeKind::ErrorUnion { .. }
                ) {
                    Some(Box::new(HirExpr {
                        kind: HirExprKind::ErrorUnionOk(Box::new(self.void_expr(span))),
                        ty: self.ret_ty,
                        span,
                    }))
                } else {
                    None
                }
            }
        };

        let ret_hir = self.leave_fn(ret_val, span);
        if stmts.is_empty() {
            ret_hir
        } else {
            stmts.push(HirStmt::Expr(ret_hir));
            HirExpr {
                kind: HirExprKind::Block(HirBlock {
                    label: None,
                    stmts,
                    result: None,
                    ty: TypeId::NORETURN,
                    span,
                }),
                ty: TypeId::NORETURN,
                span,
            }
        }
    }

    /// The scope a `break` or `continue` transfers to: the one its label
    /// names, else the innermost loop. A labeled switch is reached only by
    /// its label.
    fn find_target_scope(&self, label: Option<&str>) -> Option<(usize, u32)> {
        for (i, s) in self.scopes.iter().enumerate().rev() {
            if let Some(target_name) = label {
                if let Some((ref name, id)) = s.label
                    && name == target_name
                {
                    return Some((i, id));
                }
            } else if s.is_loop && s.switch_operand.is_none() {
                if let Some(id) = s.loop_id {
                    return Some((i, id));
                }
                if let Some((_, id)) = s.label {
                    return Some((i, id));
                }
            }
        }
        None
    }

    /// `comptime break :blk v` and `comptime continue`: control transfers at
    /// run time and the operand is evaluated at comptime. `None` for any
    /// other operand of `comptime`. A statement's operand is the block the
    /// parser wraps it in.
    pub(super) fn check_comptime_transfer(&mut self, e: ExprId) -> Option<HirExpr> {
        let ast = &self.sema.files[self.file.0 as usize].ast;
        let mut ie = ast.expr(e).clone();
        if let ExprKind::Block { label: None, stmts } = &ie.kind
            && let [s] = stmts.as_slice()
            && let StmtKind::Expr(inner) = ast.stmt(*s).kind
        {
            ie = ast.expr(inner).clone();
        }
        Some(match ie.kind {
            ExprKind::Break { label, value } => {
                self.check_break(label.as_deref(), value, true, ie.span)
            }
            ExprKind::Continue { label, value } => {
                self.check_continue(label.as_deref(), value, true, ie.span)
            }
            // `comptime if (c) break;`: the branch `c` selects, at comptime.
            ExprKind::If {
                cond,
                capture: None,
                then_expr,
                else_expr,
                ..
            } if self.transfers_control(then_expr)
                || else_expr.is_some_and(|x| self.transfers_control(x)) =>
            {
                let c = self.eval_comptime_checked(cond, Some(TypeId::BOOL), ie.span)?;
                let branch = match c.val {
                    ComptimeVal::Bool(true) => Some(then_expr),
                    ComptimeVal::Bool(false) => else_expr,
                    _ => return None,
                };
                let Some(b) = branch else {
                    return Some(self.void_expr(ie.span));
                };
                if let Some(h) = self.check_comptime_transfer(b) {
                    return Some(h);
                }
                let cv = self.eval_comptime_checked(b, None, ie.span)?;
                self.comptime_to_hir(cv, None, ie.span)
            }
            _ => return None,
        })
    }

    /// Whether `e` is a `break` or `continue`, alone or in a block.
    fn transfers_control(&self, e: ExprId) -> bool {
        let ast = &self.sema.files[self.file.0 as usize].ast;
        match &ast.expr(e).kind {
            ExprKind::Break { .. } | ExprKind::Continue { .. } => true,
            ExprKind::Block { label: None, stmts } => match stmts.as_slice() {
                [s] => matches!(ast.stmt(*s).kind, StmtKind::Expr(x) if self.transfers_control(x)),
                _ => false,
            },
            _ => false,
        }
    }

    /// Expression `e`, evaluated at comptime when `comptime`.
    fn check_operand(&mut self, e: ExprId, rl: &ResultLoc, comptime: bool) -> HirExpr {
        if !comptime {
            return self.check_expr_rl(e, rl);
        }
        let target = rl.ty();
        let span = self.sema.files[self.file.0 as usize].ast.expr(e).span;
        match self.eval_comptime_checked(e, target, span) {
            Some(cv) => self.comptime_to_hir(cv, target, span),
            None => self.void_expr(span),
        }
    }

    pub(super) fn check_break(
        &mut self,
        label: Option<&str>,
        value: Option<ExprId>,
        comptime: bool,
        span: Span,
    ) -> HirExpr {
        let Some((sidx, lid)) = self.find_target_scope(label) else {
            self.sema.err(self.file, span, "break target not found");
            return self.void_expr(span);
        };
        let rl = self.scopes[sidx].break_rl.clone();
        let target_ty = rl.ty();
        let val = value.map(|ve| {
            let h = self.check_operand(ve, &rl, comptime);
            let at = self.expr_span(ve);
            let peer = self.peer_of(&h, at);
            self.scopes[sidx].breaks.push(peer);
            // Without a result type, the operand is coerced once, to the peer
            // type of all the `break`s, where its block or loop ends.
            Box::new(match self.result_type(target_ty) {
                Some(t) => self.coerce_hir(h, t),
                None => h,
            })
        });
        let val = match value {
            Some(_) => val,
            None => self.void_break(sidx, span),
        };
        let mut defers = Vec::new();
        self.emit_defers_from(sidx, &mut defers);
        if self.scopes[sidx].loop_id.is_none() {
            self.note_break(sidx);
        }
        let mut stmts = Vec::new();
        // The operand is evaluated before the defers the `break` runs.
        let val = match val {
            Some(v)
                if !defers.is_empty()
                    && constant_of(&v).is_none()
                    && !self.sema.comptime_only(v.ty) =>
            {
                let by_ref = matches!(rl, ResultLoc::Ref(_));
                Some(Box::new(self.evaluate_first(*v, by_ref, &mut stmts)))
            }
            v => v,
        };
        stmts.append(&mut defers);
        let brk = HirExpr {
            kind: HirExprKind::Break {
                label: lid,
                value: val,
            },
            ty: TypeId::NORETURN,
            span,
        };
        if stmts.is_empty() {
            brk
        } else {
            stmts.push(HirStmt::Expr(brk));
            HirExpr {
                kind: HirExprKind::Block(HirBlock {
                    label: None,
                    stmts,
                    result: None,
                    ty: TypeId::NORETURN,
                    span,
                }),
                ty: TypeId::NORETURN,
                span,
            }
        }
    }

    /// The `{}` that a `break` with no operand gives the scope `sidx`: its
    /// type joins the scope's break type, and under a result type it is the
    /// `break`'s operand, coerced.
    pub(super) fn void_break(&mut self, sidx: usize, span: Span) -> Option<Box<HirExpr>> {
        let rl = self.scopes[sidx].break_rl.clone();
        self.scopes[sidx]
            .breaks
            .push(Peer::typed(TypeId::VOID, Some(span)));
        let t = (self.result_type(rl.value_ty())).filter(|&t| t != TypeId::VOID)?;
        let v = self.void_under(Some(t), span)?;
        Some(Box::new(self.give(v, &rl)))
    }

    /// `{}`, coerced to the result type `t` if any: `None` when it does not
    /// coerce, which `coerce_hir` reports.
    pub(super) fn void_under(&mut self, t: Option<TypeId>, span: Span) -> Option<HirExpr> {
        let v = self.void_expr(span);
        let Some(t) = t else {
            return Some(v);
        };
        let coerces = self.sema.coercion_ok(TypeId::VOID, t, false);
        let h = self.coerce_hir(v, t);
        coerces.then_some(h)
    }

    /// `e` evaluated into a temporary ahead of `out`: the temporary, or the
    /// place it points to when `by_ref`.
    fn evaluate_first(&mut self, e: HirExpr, by_ref: bool, out: &mut Vec<HirStmt>) -> HirExpr {
        let (ty, span) = (e.ty, e.span);
        let (init, held_ty) = match by_ref {
            true => {
                let pty = self.sema.types.intern_one_ptr(ty, false);
                let addr = HirExpr {
                    kind: HirExprKind::AddrOf(Box::new(e)),
                    ty: pty,
                    span,
                };
                (addr, pty)
            }
            false => (e, ty),
        };
        let local = self.alloc_local(String::from("__break"), held_ty, false, None, span);
        out.push(HirStmt::InitLocal {
            local,
            value: Some(init),
            span,
        });
        let held = HirExpr {
            kind: HirExprKind::Local(local),
            ty: held_ty,
            span,
        };
        match by_ref {
            true => HirExpr {
                kind: HirExprKind::Deref(Box::new(held)),
                ty,
                span,
            },
            false => held,
        }
    }

    pub(super) fn check_continue(
        &mut self,
        label: Option<&str>,
        value: Option<ExprId>,
        comptime: bool,
        span: Span,
    ) -> HirExpr {
        let Some((sidx, lid)) = self.find_target_scope(label) else {
            self.sema.err(self.file, span, "continue target not found");
            return self.void_expr(span);
        };
        if self.scopes[sidx].inline_continue_label.is_some()
            && !self.check_inline_continue(sidx, span)
        {
            return self.void_expr(span);
        }
        let cont_ty = self.scopes[sidx].continue_ty;
        let operand = self.scopes[sidx].switch_operand;
        let mut stmts = Vec::new();
        if let Some(ve) = value {
            let h = self.check_operand(ve, &ResultLoc::of(cont_ty), comptime);
            let h = match cont_ty {
                Some(ct) => self.coerce_hir(h, ct),
                None => h,
            };
            match operand {
                Some((loc, by_ref)) => {
                    let ty = self.locals[loc.0 as usize].ty;
                    let rhs = if by_ref {
                        HirExpr {
                            kind: HirExprKind::AddrOf(Box::new(h)),
                            ty,
                            span,
                        }
                    } else {
                        h
                    };
                    stmts.push(HirStmt::Assign {
                        lhs: HirExpr {
                            kind: HirExprKind::Local(loc),
                            ty,
                            span,
                        },
                        rhs,
                        span,
                    });
                }
                None => self.sema.err(
                    self.file,
                    span,
                    "only a labeled switch's `continue` takes an operand",
                ),
            }
        }
        self.emit_defers_from(sidx + 1, &mut stmts);
        let cont = if let Some(iter_lid) = self.scopes[sidx].inline_continue_label {
            HirExpr {
                kind: HirExprKind::Break {
                    label: iter_lid,
                    value: None,
                },
                ty: TypeId::NORETURN,
                span,
            }
        } else {
            HirExpr {
                kind: HirExprKind::Continue { label: lid },
                ty: TypeId::NORETURN,
                span,
            }
        };
        if stmts.is_empty() {
            cont
        } else {
            stmts.push(HirStmt::Expr(cont));
            HirExpr {
                kind: HirExprKind::Block(HirBlock {
                    label: None,
                    stmts,
                    result: None,
                    ty: TypeId::NORETURN,
                    span,
                }),
                ty: TypeId::NORETURN,
                span,
            }
        }
    }
}
