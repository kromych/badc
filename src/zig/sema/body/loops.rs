//! Loop operands, captures, and inline iteration.

use super::super::comptime_val::*;
use super::{
    FnAnalyzer, ForSrc, LocalEntry, ResultLoc, Scope, followed_by, known_bool, labeled_void,
    leaves_inline_iteration,
};
use crate::zig::ast::*;
use crate::zig::hir::*;
use crate::zig::span::Span;
use crate::zig::types::*;
use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

impl<'a> FnAnalyzer<'a> {
    /// A capturing loop's body and continue expression, unreachable and not
    /// analyzed when `never` says the payload's type is `noreturn`.
    fn loop_body(
        &mut self,
        never: bool,
        body_expr: ExprId,
        cont_expr: Option<ExprId>,
        cont: &mut Option<Box<HirExpr>>,
        span: Span,
    ) -> HirExpr {
        if never {
            *cont = cont_expr.map(|_| Box::new(self.unreachable_expr(span)));
            return self.unreachable_expr(span);
        }
        let body = self.check_unused(body_expr);
        *cont = cont_expr.map(|ce| Box::new(self.check_unused(ce)));
        body
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn check_while(
        &mut self,
        label: Option<&str>,
        is_inline: bool,
        cond_expr: ExprId,
        capture: Option<&Capture>,
        cont_expr: Option<ExprId>,
        body_expr: ExprId,
        else_capture: Option<&Capture>,
        else_expr: Option<ExprId>,
        rl: &ResultLoc,
        is_statement: bool,
        span: Span,
    ) -> HirExpr {
        if is_inline {
            return self.unroll_inline_while(
                label,
                cond_expr,
                capture,
                cont_expr,
                body_expr,
                else_capture,
                else_expr,
                rl,
                is_statement,
                span,
            );
        }
        self.under(Some(FlowCause::Loop(self.file, span)), |s| {
            s.check_run_time_while(
                label,
                cond_expr,
                capture,
                cont_expr,
                body_expr,
                else_capture,
                else_expr,
                rl,
                is_statement,
                span,
            )
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn check_run_time_while(
        &mut self,
        label: Option<&str>,
        cond_expr: ExprId,
        capture: Option<&Capture>,
        cont_expr: Option<ExprId>,
        body_expr: ExprId,
        else_capture: Option<&Capture>,
        else_expr: Option<ExprId>,
        rl: &ResultLoc,
        is_statement: bool,
        span: Span,
    ) -> HirExpr {
        let lid = self.sema.fresh_label();
        let mut sc = Scope::new();
        sc.is_loop = true;
        sc.loop_id = Some(lid);
        sc.break_rl = rl.clone();
        if let Some(name) = label {
            sc.label = Some((String::from(name), lid));
        }
        // As AstGen's `whileExpr`, the condition is outside the loop's own
        // `break` and `continue` targets.
        let cond_raw = self.check_captured(cond_expr, capture.is_some_and(|c| c.is_ptr));
        if !self
            .sema
            .check_condition(self.file, cond_expr, cond_raw.ty, capture, else_capture)
        {
            return self.void_expr(span);
        }
        self.enter(sc);
        // A comptime-known false condition leaves the body and the continue
        // expression unanalyzed, as `if` does its branch not taken.
        if matches!(cond_raw.kind, HirExprKind::Bool(false)) {
            self.leave();
            return match else_expr {
                Some(ee) => self.check_expr_rl(ee, rl),
                None => self.void_expr(span),
            };
        }
        let flow = match known_bool(&cond_raw) {
            Some(_) => None,
            None => self.condition(self.expr_span(cond_expr)),
        };
        let mut err_else_local: Option<LocalId> = None;
        // The continue expression sees the payload capture, so a capturing
        // arm checks it in the capture's scope.
        let mut cont = None;
        let c_ptr = capture.is_some() && self.sema.types.is_c_ptr(cond_raw.ty);
        let kind = match c_ptr {
            true => TypeKind::Optional(cond_raw.ty),
            false => self.sema.types.get(cond_raw.ty).clone(),
        };
        let (cond_bool, body_wrapped) = match kind {
            TypeKind::Optional(inner_ty) => {
                // `while (opt) |val| : (cont) body` or `while (opt) |*ptr| : (cont) body`
                let cap_is_ptr = capture.is_some_and(|c| c.is_ptr);
                let (assign_and_test, opt_ref_expr) = if cap_is_ptr {
                    let pty = self.place_ptr_ty(&cond_raw, cond_raw.ty, false);
                    let ploc = self.alloc_local(String::from("__woptp"), pty, false, None, span);
                    let deref = HirExpr {
                        kind: HirExprKind::Deref(Box::new(HirExpr {
                            kind: HirExprKind::Local(ploc),
                            ty: pty,
                            span,
                        })),
                        ty: cond_raw.ty,
                        span,
                    };
                    let test = HirExpr {
                        kind: HirExprKind::Block(HirBlock {
                            label: None,
                            stmts: vec![HirStmt::InitLocal {
                                local: ploc,
                                value: Some(HirExpr {
                                    kind: HirExprKind::AddrOf(Box::new(cond_raw)),
                                    ty: pty,
                                    span,
                                }),
                                span,
                            }],
                            result: Some(Box::new(self.non_null_hir(deref.clone(), c_ptr, span))),
                            ty: TypeId::BOOL,
                            span,
                        }),
                        ty: TypeId::BOOL,
                        span,
                    };
                    (test, deref)
                } else {
                    let tmp =
                        self.alloc_local(String::from("__wopt"), cond_raw.ty, false, None, span);
                    let lref = HirExpr {
                        kind: HirExprKind::Local(tmp),
                        ty: cond_raw.ty,
                        span,
                    };
                    let test = HirExpr {
                        kind: HirExprKind::Block(HirBlock {
                            label: None,
                            stmts: vec![HirStmt::InitLocal {
                                local: tmp,
                                value: Some(cond_raw),
                                span,
                            }],
                            result: Some(Box::new(self.non_null_hir(lref.clone(), c_ptr, span))),
                            ty: TypeId::BOOL,
                            span,
                        }),
                        ty: TypeId::BOOL,
                        span,
                    };
                    (test, lref)
                };
                // A `?noreturn` payload leaves the body and the continue
                // expression unreachable and unanalyzed.
                let never_some = inner_ty == TypeId::NORETURN;
                self.enter_under(flow, Scope::new());
                let mut bstmts = Vec::new();
                if let Some(cap) = capture
                    && cap.name != "_"
                    && !never_some
                {
                    let holder = opt_ref_expr.ty;
                    let unwrap = self.payload_hir(opt_ref_expr, inner_ty, c_ptr, span);
                    let cap_init = match cap.is_ptr {
                        true => self.payload_addr(unwrap, holder, span),
                        false => unwrap,
                    };
                    let cap_ty = cap_init.ty;
                    let cloc = self.alloc_local(cap.name.clone(), cap_ty, false, None, cap.span);
                    self.bind_local(
                        cap.name.clone(),
                        LocalEntry::Runtime {
                            id: cloc,
                            ty: cap_ty,
                            comptime_val: None,
                        },
                    );
                    bstmts.push(HirStmt::InitLocal {
                        local: cloc,
                        value: Some(cap_init),
                        span: cap.span,
                    });
                }
                let body = self.loop_body(never_some, body_expr, cont_expr, &mut cont, span);
                self.leave();
                bstmts.push(HirStmt::Expr(body));
                (
                    assign_and_test,
                    HirExpr {
                        kind: HirExprKind::Block(HirBlock {
                            label: None,
                            stmts: bstmts,
                            result: None,
                            ty: TypeId::VOID,
                            span,
                        }),
                        ty: TypeId::VOID,
                        span,
                    },
                )
            }
            TypeKind::ErrorUnion {
                err: err_ty,
                payload,
            } => {
                // `while (eu) |val| : (cont) body else |err| else_body`
                // `|*v|` points into the operand, which is held by reference.
                let cap_is_ptr = capture.is_some_and(|c| c.is_ptr);
                let eu_ty = cond_raw.ty;
                let held = match cap_is_ptr {
                    true => self.addr_of(cond_raw, span),
                    false => cond_raw,
                };
                let tmp = self.alloc_local(String::from("__weu"), held.ty, false, None, span);
                let eloc = self.alloc_local(String::from("__werr"), err_ty, false, None, span);
                err_else_local = Some(eloc);
                let mut lref = HirExpr {
                    kind: HirExprKind::Local(tmp),
                    ty: held.ty,
                    span,
                };
                if cap_is_ptr {
                    lref = HirExpr {
                        kind: HirExprKind::Deref(Box::new(lref)),
                        ty: eu_ty,
                        span,
                    };
                }
                let assign_and_test = HirExpr {
                    kind: HirExprKind::Block(HirBlock {
                        label: None,
                        stmts: vec![
                            HirStmt::InitLocal {
                                local: tmp,
                                value: Some(held),
                                span,
                            },
                            HirStmt::InitLocal {
                                local: eloc,
                                value: Some(HirExpr {
                                    kind: HirExprKind::ErrorUnionCode(Box::new(lref.clone())),
                                    ty: err_ty,
                                    span,
                                }),
                                span,
                            },
                        ],
                        result: Some(Box::new(HirExpr {
                            kind: HirExprKind::Binary {
                                op: HirBinOp::Eq,
                                lhs: Box::new(HirExpr {
                                    kind: HirExprKind::Cast {
                                        kind: HirCastKind::IntToInt,
                                        operand: Box::new(HirExpr {
                                            kind: HirExprKind::Local(eloc),
                                            ty: err_ty,
                                            span,
                                        }),
                                    },
                                    ty: TypeId::U16,
                                    span,
                                }),
                                rhs: Box::new(HirExpr {
                                    kind: HirExprKind::Int(0),
                                    ty: TypeId::U16,
                                    span,
                                }),
                            },
                            ty: TypeId::BOOL,
                            span,
                        })),
                        ty: TypeId::BOOL,
                        span,
                    }),
                    ty: TypeId::BOOL,
                    span,
                };
                let never_some = payload == TypeId::NORETURN;
                self.enter_under(flow, Scope::new());
                let mut bstmts = Vec::new();
                if let Some(cap) = capture
                    && cap.name != "_"
                    && !never_some
                {
                    let unwrap = HirExpr {
                        kind: HirExprKind::ErrorUnionPayload(Box::new(lref)),
                        ty: payload,
                        span,
                    };
                    let cap_init = match cap.is_ptr {
                        true => self.payload_addr(unwrap, eu_ty, span),
                        false => unwrap,
                    };
                    let cap_ty = cap_init.ty;
                    let cloc = self.alloc_local(cap.name.clone(), cap_ty, false, None, cap.span);
                    self.bind_local(
                        cap.name.clone(),
                        LocalEntry::Runtime {
                            id: cloc,
                            ty: cap_ty,
                            comptime_val: None,
                        },
                    );
                    bstmts.push(HirStmt::InitLocal {
                        local: cloc,
                        value: Some(cap_init),
                        span: cap.span,
                    });
                }
                let body = self.loop_body(never_some, body_expr, cont_expr, &mut cont, span);
                self.leave();
                bstmts.push(HirStmt::Expr(body));
                (
                    assign_and_test,
                    HirExpr {
                        kind: HirExprKind::Block(HirBlock {
                            label: None,
                            stmts: bstmts,
                            result: None,
                            ty: TypeId::VOID,
                            span,
                        }),
                        ty: TypeId::VOID,
                        span,
                    },
                )
            }
            _ => {
                let body = self.under(flow, |s| {
                    let body = s.check_unused(body_expr);
                    cont = cont_expr.map(|ce| Box::new(s.check_unused(ce)));
                    body
                });
                (cond_raw, body)
            }
        };

        let mut popped = self.leave();
        let mut else_brk = None;
        let else_hir = else_expr.map(|ee| {
            let capture = (else_capture.zip(err_else_local)).filter(|(ec, _)| ec.name != "_");
            if let Some((ec, eloc)) = capture {
                self.enter(Scope::new());
                let ty = self.locals[eloc.0 as usize].ty;
                let entry = LocalEntry::Runtime {
                    id: eloc,
                    ty,
                    comptime_val: None,
                };
                self.bind_local(ec.name.clone(), entry);
            }
            let (eb, brk) = self.under(flow, |s| {
                s.check_loop_else(label, ee, is_statement, &mut popped)
            });
            if capture.is_some() {
                self.leave();
            }
            else_brk = brk;
            Box::new(eb)
        });
        // A loop whose condition is `true` and that nothing breaks out of never
        // completes.
        let always = matches!(cond_bool.kind, HirExprKind::Bool(true)) && else_hir.is_none();
        let endless = always && popped.breaks.is_empty();
        let mut else_hir = match always {
            true => else_hir,
            false => else_hir.or_else(|| self.loop_completion(&popped, span).map(Box::new)),
        };
        let mut body_wrapped = [HirStmt::Expr(body_wrapped)];
        let (eh, eb) = (else_hir.as_deref_mut(), else_brk.is_some());
        let value = self.take_loop_merge(&popped, lid, &mut body_wrapped, eh, eb);
        let [HirStmt::Expr(mut body_wrapped)] = body_wrapped else {
            unreachable!("the loop body is one expression")
        };
        let res_ty = if endless {
            TypeId::NORETURN
        } else if value.is_some() {
            TypeId::VOID
        } else {
            self.loop_peer_type(lid, popped, &mut body_wrapped, &mut else_hir, span)
        };

        let res = HirExpr {
            kind: HirExprKind::While {
                label: lid,
                cond: Box::new(cond_bool),
                cont,
                body: Box::new(body_wrapped),
                else_expr: else_hir,
            },
            ty: res_ty,
            span,
        };
        if let Some(v) = value {
            return followed_by(res, v, span);
        }
        self.loop_with_else_breaks(res, else_brk, span)
    }

    #[allow(clippy::too_many_arguments)]
    fn unroll_inline_while(
        &mut self,
        label: Option<&str>,
        cond_expr: ExprId,
        capture: Option<&Capture>,
        cont_expr: Option<ExprId>,
        body_expr: ExprId,
        else_capture: Option<&Capture>,
        else_expr: Option<ExprId>,
        rl: &ResultLoc,
        is_statement: bool,
        span: Span,
    ) -> HirExpr {
        let lid = self.sema.fresh_label();
        let mut sc = Scope::new();
        sc.is_loop = true;
        sc.loop_id = Some(lid);
        sc.break_rl = rl.clone();
        if let Some(name) = label {
            sc.label = Some((String::from(name), lid));
        }
        let outer_scope_idx = self.scopes.len();
        self.enter(sc);
        let mut stmts = Vec::new();
        let mut exited = false;
        let mut err_value = None;
        let cspan = self.sema.files[self.file.0 as usize]
            .ast
            .expr(cond_expr)
            .span;
        // A failed analysis unrolls no further: Zig abandons it at its
        // first error.
        while self.sema.unit_failed != Some(true) {
            self.sema.eval_steps += 1;
            if self.sema.eval_steps > self.sema.eval_quota {
                self.sema.err(
                    self.file,
                    cspan,
                    "comptime evaluation exceeded branch quota",
                );
                break;
            }
            let Some(cv) = self.eval_comptime_checked(cond_expr, None, cspan) else {
                break;
            };
            if !self
                .sema
                .check_condition(self.file, cond_expr, cv.ty, capture, else_capture)
            {
                break;
            }
            let cv = self.sema.capture_condition(cv, capture);
            if self.sema.null_unknown(&cv.val) {
                let msg = "unable to resolve comptime value";
                self.sema.err(self.file, cspan, msg);
                break;
            }
            let (keep, cap_val) = match self.sema.types.get(cv.ty).clone() {
                TypeKind::ErrorUnion { payload, err } => match cv.val {
                    ComptimeVal::ErrorUnion(Ok(v)) => (true, Some(TypedComptime::new(payload, *v))),
                    ComptimeVal::ErrorUnion(Err(c)) | ComptimeVal::Error(c) => {
                        err_value = Some(TypedComptime::new(err, ComptimeVal::Error(c)));
                        (false, None)
                    }
                    _ => (false, None),
                },
                TypeKind::Optional(inner_ty) => match cv.val {
                    ComptimeVal::Optional(Some(v)) => {
                        (true, Some(TypedComptime::new(inner_ty, *v)))
                    }
                    _ => (false, None),
                },
                _ => match self.sema.comptime_cond(self.file, cspan, &cv) {
                    Some(b) => (b, None),
                    None => break,
                },
            };
            if !keep {
                break;
            }
            let iter_lid = self.sema.fresh_label();
            self.scopes[outer_scope_idx].inline_continue_label = Some(iter_lid);
            self.enter(Scope::new());
            if let (Some(cap), Some(val)) = (capture, cap_val.clone())
                && cap.name != "_"
            {
                self.bind_local(cap.name.clone(), LocalEntry::Comptime(val));
            }
            let mut iter_stmts = Vec::new();
            let bh = self.check_unused(body_expr);
            exited = leaves_inline_iteration(&bh, iter_lid);
            if bh.ty != TypeId::VOID || !matches!(bh.kind, HirExprKind::Void) {
                iter_stmts.push(HirStmt::Expr(bh));
            }
            let sidx = self.scopes.len() - 1;
            self.emit_defers_from(sidx, &mut iter_stmts);
            self.leave();
            if !iter_stmts.is_empty() {
                stmts.push(HirStmt::Expr(HirExpr {
                    kind: HirExprKind::Block(HirBlock {
                        label: Some(iter_lid),
                        stmts: iter_stmts,
                        result: None,
                        ty: TypeId::VOID,
                        span,
                    }),
                    ty: TypeId::VOID,
                    span,
                }));
            }
            if exited {
                break;
            }
            if let Some(ce) = cont_expr {
                self.enter(Scope::new());
                if let (Some(cap), Some(val)) = (capture, cap_val)
                    && cap.name != "_"
                {
                    self.bind_local(cap.name.clone(), LocalEntry::Comptime(val));
                }
                let ch = self.check_unused(ce);
                self.leave();
                if !matches!(ch.kind, HirExprKind::Void) {
                    stmts.push(HirStmt::Expr(ch));
                }
            }
        }
        let mut popped = self.leave();
        let mut else_brk = None;
        let else_hir = else_expr.filter(|_| !exited).map(|ee| {
            let bind = else_capture.zip(err_value).filter(|(ec, _)| ec.name != "_");
            let scoped = bind.is_some();
            if let Some((ec, val)) = bind {
                self.enter(Scope::new());
                self.bind_local(ec.name.clone(), LocalEntry::Comptime(val));
            }
            let (h, brk) = self.check_loop_else(label, ee, is_statement, &mut popped);
            if scoped {
                self.leave();
            }
            else_brk = brk;
            h
        });
        let mut else_hir = match exited {
            true => else_hir,
            false => else_hir.or_else(|| self.loop_completion(&popped, span)),
        };
        let (eh, eb) = (else_hir.as_mut(), else_brk.is_some());
        if let Some(v) = self.take_loop_merge(&popped, lid, &mut stmts, eh, eb) {
            stmts.extend(else_hir.map(HirStmt::Expr));
            return followed_by(labeled_void(stmts, lid, span), v, span);
        }
        let has_breaks = !popped.breaks.is_empty();
        let bty = self.loop_result_type(popped, exited, else_hir.as_ref(), span);
        if has_breaks && bty != TypeId::NORETURN {
            self.coerce_breaks_in_stmts(&mut stmts, lid, bty);
        }
        let else_coerced = else_hir.map(|eh| {
            Box::new(if eh.ty != TypeId::NORETURN {
                self.coerce_hir(eh, bty)
            } else {
                eh
            })
        });
        let res = HirExpr {
            kind: HirExprKind::Block(HirBlock {
                label: Some(lid),
                stmts,
                result: else_coerced,
                ty: bty,
                span,
            }),
            ty: bty,
            span,
        };
        self.loop_with_else_breaks(res, else_brk, span)
    }

    /// The comptime-known length of a checked `for` operand: an
    /// array's or vector's, or a comptime-known slice's.
    fn for_operand_len(&self, value: &HirExpr) -> Option<u64> {
        match self.sema.types.get(value.ty) {
            TypeKind::Array(a) => Some(a.len),
            TypeKind::Vector(v) => Some(u64::from(v.len)),
            TypeKind::Pointer(p) if p.size == PtrSize::One => match self.sema.types.get(p.child) {
                TypeKind::Array(a) => Some(a.len),
                _ => None,
            },
            TypeKind::Pointer(p) if p.size == PtrSize::Slice => {
                self.known_slice_len(value).map(|n| n as u64)
            }
            _ => None,
        }
    }

    /// Reports `for` operands whose comptime-known lengths `known` differ.
    fn check_for_lens(&mut self, known: &[(Span, u64)], span: Span) -> bool {
        let Some(&(first_at, first)) = known.first() else {
            return true;
        };
        let Some(&(at, n)) = known.iter().find(|&&(_, n)| n != first) else {
            return true;
        };
        let notes = vec![
            (first_at, format!("length {first} here")),
            (at, format!("length {n} here")),
        ];
        let msg = "non-matching for loop lengths";
        self.sema.err_with_notes(self.file, span, msg, notes);
        false
    }

    pub(in crate::zig::sema) fn expr_span(&self, e: ExprId) -> Span {
        self.sema.expr_span(self.file, e)
    }

    /// Reports the `for` operand `e` of type `ty`, which is neither indexable
    /// nor a range.
    fn report_for_operand(&mut self, e: ExprId, ty: TypeId) {
        let at = self.expr_span(e);
        let name = self.sema.types.type_name(ty);
        let msg = format!("type `{name}` is not indexable and not a range");
        self.sema.err(self.file, at, msg);
    }

    /// Whether the operand `e` of type `ty` suits its capture: Zig's
    /// `elemPtr` of a by-reference capture takes a pointer operand.
    fn capture_operand_ok(&mut self, e: ExprId, ty: TypeId, cap: Option<&Capture>) -> bool {
        let t = &self.sema.types;
        let Some(cap) = cap.filter(|c| c.is_ptr && !matches!(t.get(ty), TypeKind::Pointer(_)))
        else {
            return true;
        };
        let indexable = matches!(t.get(ty), TypeKind::Array(_) | TypeKind::Vector(_))
            || matches!(t.get(ty), TypeKind::Struct(st) if st.is_tuple);
        let name = t.type_name(ty);
        let msg = format!("pointer capture of non pointer type `{name}`");
        let notes = (indexable.then(|| (self.expr_span(e), "consider using `&` here".into())))
            .into_iter()
            .collect();
        self.sema.err_with_notes(self.file, cap.span, &msg, notes);
        false
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn check_for(
        &mut self,
        label: Option<&str>,
        is_inline: bool,
        inputs: &[ForInput],
        captures: &[Capture],
        body_expr: ExprId,
        else_expr: Option<ExprId>,
        rl: &ResultLoc,
        is_statement: bool,
        span: Span,
    ) -> HirExpr {
        // Handle `inline for` by unrolling at compile time
        if is_inline {
            return self.unroll_inline_for(
                label,
                inputs,
                captures,
                body_expr,
                else_expr,
                rl,
                is_statement,
                span,
            );
        }

        // Desugar runtime `for (in0, in1, ...) |c0, c1, ...| body` into a `While` loop over `__i: usize`
        let mut init_stmts = Vec::new();
        let mut sources = Vec::with_capacity(inputs.len());
        // The length of each operand that has one; the first is the loop's.
        let mut lens: Vec<HirExpr> = Vec::new();
        let mut known = Vec::new();
        // The captures are checked in the body, which a zero length leaves
        // unanalyzed.
        let mut operands = Vec::new();

        for (i, inp) in inputs.iter().enumerate() {
            match inp {
                ForInput::Range { start, end } => {
                    let s = self.check_expr(*start, Some(TypeId::USIZE));
                    let lo = self.known_operand(&s).and_then(|v| v.val.as_int());
                    let s = self.coerce_hir(s, TypeId::USIZE);
                    let sloc =
                        self.alloc_local(format!("__fstart{i}"), TypeId::USIZE, false, None, span);
                    init_stmts.push(HirStmt::InitLocal {
                        local: sloc,
                        value: Some(s),
                        span,
                    });
                    if let Some(ee) = end {
                        let e = self.check_expr(*ee, Some(TypeId::USIZE));
                        if let Some(lo) = lo
                            && let Some(hi) = self.known_operand(&e).and_then(|v| v.val.as_int())
                            && let Some(n) = hi.checked_sub(lo).and_then(|d| u64::try_from(d).ok())
                        {
                            known.push((self.expr_span(*start), n));
                        }
                        let e = self.coerce_hir(e, TypeId::USIZE);
                        let el = self.alloc_local(
                            format!("__fend{i}"),
                            TypeId::USIZE,
                            false,
                            None,
                            span,
                        );
                        init_stmts.push(HirStmt::InitLocal {
                            local: el,
                            value: Some(e),
                            span,
                        });
                        lens.push(HirExpr {
                            kind: HirExprKind::Binary {
                                op: HirBinOp::Sub,
                                lhs: Box::new(HirExpr {
                                    kind: HirExprKind::Local(el),
                                    ty: TypeId::USIZE,
                                    span,
                                }),
                                rhs: Box::new(HirExpr {
                                    kind: HirExprKind::Local(sloc),
                                    ty: TypeId::USIZE,
                                    span,
                                }),
                            },
                            ty: TypeId::USIZE,
                            span,
                        });
                    }
                    sources.push(ForSrc::Range { start_loc: sloc });
                }
                ForInput::Expr(e) => {
                    let v = self.check_expr(*e, None);
                    let vty = v.ty;
                    operands.push((*e, vty, captures.get(i)));
                    if let Some(n) = self.for_operand_len(&v) {
                        known.push((self.expr_span(*e), n));
                    }
                    match self.sema.types.get(vty).clone() {
                        TypeKind::Pointer(p) if p.size == PtrSize::Slice => {
                            let sloc =
                                self.alloc_local(format!("__fsl{i}"), vty, false, None, span);
                            init_stmts.push(HirStmt::InitLocal {
                                local: sloc,
                                value: Some(v),
                                span,
                            });
                            lens.push(HirExpr {
                                kind: HirExprKind::SliceLen(Box::new(HirExpr {
                                    kind: HirExprKind::Local(sloc),
                                    ty: vty,
                                    span,
                                })),
                                ty: TypeId::USIZE,
                                span,
                            });
                            sources.push(ForSrc::Indexed {
                                loc: sloc,
                                ty: vty,
                                elem_ty: p.child,
                            });
                        }
                        // A many-item pointer takes its length from another operand.
                        TypeKind::Pointer(p) if matches!(p.size, PtrSize::Many | PtrSize::C) => {
                            let ploc =
                                self.alloc_local(format!("__fmp{i}"), vty, false, None, span);
                            init_stmts.push(HirStmt::InitLocal {
                                local: ploc,
                                value: Some(v),
                                span,
                            });
                            sources.push(ForSrc::Indexed {
                                loc: ploc,
                                ty: vty,
                                elem_ty: p.child,
                            });
                        }
                        TypeKind::Pointer(p) if p.size == PtrSize::One => {
                            if let TypeKind::Array(a) = self.sema.types.get(p.child).clone() {
                                let aloc =
                                    self.alloc_local(format!("__farr{i}"), vty, false, None, span);
                                init_stmts.push(HirStmt::InitLocal {
                                    local: aloc,
                                    value: Some(v),
                                    span,
                                });
                                lens.push(HirExpr {
                                    kind: HirExprKind::Int(i128::from(a.len)),
                                    ty: TypeId::USIZE,
                                    span,
                                });
                                sources.push(ForSrc::Indexed {
                                    loc: aloc,
                                    ty: vty,
                                    elem_ty: a.child,
                                });
                            } else {
                                self.report_for_operand(*e, vty);
                                return self.void_expr(span);
                            }
                        }
                        TypeKind::Vector(vt) if !captures.get(i).is_some_and(|c| c.is_ptr) => {
                            let vloc =
                                self.alloc_local(format!("__fvec{i}"), vty, false, None, span);
                            init_stmts.push(HirStmt::InitLocal {
                                local: vloc,
                                value: Some(v),
                                span,
                            });
                            lens.push(HirExpr {
                                kind: HirExprKind::Int(i128::from(vt.len)),
                                ty: TypeId::USIZE,
                                span,
                            });
                            sources.push(ForSrc::Indexed {
                                loc: vloc,
                                ty: vty,
                                elem_ty: vt.child,
                            });
                        }
                        TypeKind::Array(a) => {
                            let cap_wants_ptr = captures.get(i).is_some_and(|c| c.is_ptr);
                            if cap_wants_ptr {
                                let pty = self.sema.types.intern_one_ptr(vty, false);
                                let aloc =
                                    self.alloc_local(format!("__farrp{i}"), pty, false, None, span);
                                init_stmts.push(HirStmt::InitLocal {
                                    local: aloc,
                                    value: Some(HirExpr {
                                        kind: HirExprKind::AddrOf(Box::new(v)),
                                        ty: pty,
                                        span,
                                    }),
                                    span,
                                });
                                lens.push(HirExpr {
                                    kind: HirExprKind::Int(i128::from(a.len)),
                                    ty: TypeId::USIZE,
                                    span,
                                });
                                sources.push(ForSrc::Indexed {
                                    loc: aloc,
                                    ty: pty,
                                    elem_ty: a.child,
                                });
                            } else {
                                let aloc =
                                    self.alloc_local(format!("__farr{i}"), vty, false, None, span);
                                init_stmts.push(HirStmt::InitLocal {
                                    local: aloc,
                                    value: Some(v),
                                    span,
                                });
                                lens.push(HirExpr {
                                    kind: HirExprKind::Int(i128::from(a.len)),
                                    ty: TypeId::USIZE,
                                    span,
                                });
                                sources.push(ForSrc::Indexed {
                                    loc: aloc,
                                    ty: vty,
                                    elem_ty: a.child,
                                });
                            }
                        }
                        _ => {
                            self.report_for_operand(*e, vty);
                            return self.void_expr(span);
                        }
                    }
                }
            }
        }
        let mut lens = lens.into_iter();
        let len_expr = lens.next();
        if len_expr.is_none() && !inputs.is_empty() {
            self.sema.err(self.file, span, "unbounded for loop");
            return self.void_expr(span);
        }
        // The comptime-known length is the loop's; with 0 the body is never analyzed.
        if !self.check_for_lens(&known, span) {
            return self.void_expr(span);
        }
        if known.first().is_some_and(|&(_, n)| n == 0) {
            let res = else_expr.map(|ee| self.check_expr_rl(ee, rl));
            let ty = res.as_ref().map_or(TypeId::VOID, |h| h.ty);
            return HirExpr {
                kind: HirExprKind::Block(HirBlock {
                    label: None,
                    stmts: init_stmts,
                    result: res.map(Box::new),
                    ty,
                    span,
                }),
                ty,
                span,
            };
        }
        for (e, ty, cap) in operands {
            if !self.capture_operand_ok(e, ty, cap) {
                return self.void_expr(span);
            }
        }

        let idx_loc = self.alloc_local(String::from("__fi"), TypeId::USIZE, false, None, span);
        init_stmts.push(HirStmt::InitLocal {
            local: idx_loc,
            value: Some(HirExpr {
                kind: HirExprKind::Int(0),
                ty: TypeId::USIZE,
                span,
            }),
            span,
        });
        let len_loc = self.alloc_local(String::from("__flen"), TypeId::USIZE, false, None, span);
        init_stmts.push(HirStmt::InitLocal {
            local: len_loc,
            value: Some(len_expr.unwrap_or(HirExpr {
                kind: HirExprKind::Int(0),
                ty: TypeId::USIZE,
                span,
            })),
            span,
        });
        let other_lens: Vec<HirExpr> = lens.collect();
        if !other_lens.is_empty() {
            let len = HirExpr {
                kind: HirExprKind::Local(len_loc),
                ty: TypeId::USIZE,
                span,
            };
            init_stmts.push(HirStmt::Expr(HirExpr {
                kind: HirExprKind::Builtin {
                    op: HirBuiltinOp::CheckForLens,
                    args: core::iter::once(len).chain(other_lens).collect(),
                },
                ty: TypeId::VOID,
                span,
            }));
        }

        let lid = self.sema.fresh_label();
        let mut sc = Scope::new();
        sc.is_loop = true;
        sc.loop_id = Some(lid);
        sc.break_rl = rl.clone();
        if let Some(name) = label {
            sc.label = Some((String::from(name), lid));
        }
        let flow = self.condition(span);
        self.enter_under(flow, sc);

        let mut body_stmts = self.bind_for_captures(&sources, captures, idx_loc, span);
        let body = self.check_unused(body_expr);
        body_stmts.push(HirStmt::Expr(body));
        let mut popped = self.leave();

        let cond = HirExpr {
            kind: HirExprKind::Binary {
                op: HirBinOp::Lt,
                lhs: Box::new(HirExpr {
                    kind: HirExprKind::Local(idx_loc),
                    ty: TypeId::USIZE,
                    span,
                }),
                rhs: Box::new(HirExpr {
                    kind: HirExprKind::Local(len_loc),
                    ty: TypeId::USIZE,
                    span,
                }),
            },
            ty: TypeId::BOOL,
            span,
        };
        let cont = HirExpr {
            kind: HirExprKind::Block(HirBlock {
                label: None,
                stmts: vec![HirStmt::Assign {
                    lhs: HirExpr {
                        kind: HirExprKind::Local(idx_loc),
                        ty: TypeId::USIZE,
                        span,
                    },
                    rhs: HirExpr {
                        kind: HirExprKind::Binary {
                            op: HirBinOp::AddWrap,
                            lhs: Box::new(HirExpr {
                                kind: HirExprKind::Local(idx_loc),
                                ty: TypeId::USIZE,
                                span,
                            }),
                            rhs: Box::new(HirExpr {
                                kind: HirExprKind::Int(1),
                                ty: TypeId::USIZE,
                                span,
                            }),
                        },
                        ty: TypeId::USIZE,
                        span,
                    },
                    span,
                }],
                result: None,
                ty: TypeId::VOID,
                span,
            }),
            ty: TypeId::VOID,
            span,
        };
        let mut else_brk = None;
        let else_hir = else_expr.map(|ee| {
            let (h, brk) = self.under(flow, |s| {
                s.check_loop_else(label, ee, is_statement, &mut popped)
            });
            else_brk = brk;
            Box::new(h)
        });
        let mut else_hir = else_hir.or_else(|| self.loop_completion(&popped, span).map(Box::new));
        let (eh, eb) = (else_hir.as_deref_mut(), else_brk.is_some());
        let value = self.take_loop_merge(&popped, lid, &mut body_stmts, eh, eb);
        let mut body = HirExpr {
            kind: HirExprKind::Block(HirBlock {
                label: None,
                stmts: body_stmts,
                result: None,
                ty: TypeId::VOID,
                span,
            }),
            ty: TypeId::VOID,
            span,
        };
        let res_ty = match value {
            Some(_) => TypeId::VOID,
            None => self.loop_peer_type(lid, popped, &mut body, &mut else_hir, span),
        };

        let res = HirExpr {
            kind: HirExprKind::Block(HirBlock {
                label: None,
                stmts: init_stmts,
                result: Some(Box::new(HirExpr {
                    kind: HirExprKind::While {
                        label: lid,
                        cond: Box::new(cond),
                        cont: Some(Box::new(cont)),
                        body: Box::new(body),
                        else_expr: else_hir,
                    },
                    ty: res_ty,
                    span,
                })),
                ty: res_ty,
                span,
            }),
            ty: res_ty,
            span,
        };
        if let Some(v) = value {
            return followed_by(res, v, span);
        }
        self.loop_with_else_breaks(res, else_brk, span)
    }

    /// The statements binding each capture of a run-time `for` loop to its
    /// operand's element at index `idx_loc`.
    fn bind_for_captures(
        &mut self,
        sources: &[ForSrc],
        captures: &[Capture],
        idx_loc: LocalId,
        span: Span,
    ) -> Vec<HirStmt> {
        let mut stmts = Vec::new();
        for (src, cap) in sources.iter().zip(captures.iter()) {
            if cap.name == "_" {
                continue;
            }
            let idx_ref = HirExpr {
                kind: HirExprKind::Local(idx_loc),
                ty: TypeId::USIZE,
                span,
            };
            let (cty, cval) = match *src {
                ForSrc::Range { start_loc } => {
                    let start = HirExpr {
                        kind: HirExprKind::Local(start_loc),
                        ty: TypeId::USIZE,
                        span,
                    };
                    let kind = HirExprKind::Binary {
                        op: HirBinOp::AddWrap,
                        lhs: Box::new(start),
                        rhs: Box::new(idx_ref),
                    };
                    (
                        TypeId::USIZE,
                        HirExpr {
                            kind,
                            ty: TypeId::USIZE,
                            span,
                        },
                    )
                }
                ForSrc::Indexed { loc, ty, elem_ty } => {
                    let base = HirExpr {
                        kind: HirExprKind::Local(loc),
                        ty,
                        span,
                    };
                    let elem = self.elem_hir(base, idx_ref, elem_ty, span);
                    if cap.is_ptr {
                        let pty = self.place_ptr_ty(&elem, elem_ty, false);
                        let kind = HirExprKind::AddrOf(Box::new(elem));
                        (
                            pty,
                            HirExpr {
                                kind,
                                ty: pty,
                                span,
                            },
                        )
                    } else {
                        (elem_ty, elem)
                    }
                }
            };
            let cloc = self.alloc_local(cap.name.clone(), cty, false, None, cap.span);
            let entry = LocalEntry::Runtime {
                id: cloc,
                ty: cty,
                comptime_val: None,
            };
            self.bind_local(cap.name.clone(), entry);
            stmts.push(HirStmt::InitLocal {
                local: cloc,
                value: Some(cval),
                span: cap.span,
            });
        }
        stmts
    }

    /// A pointer capture always has a pointer or slice operand. Keep that
    /// checked address for both the comptime and runtime views of each item.
    fn inline_seq_base(
        &mut self,
        cv: &TypedComptime,
        elem: TypeId,
        sent: Option<Sentinel>,
        span: Span,
    ) -> Option<HirExpr> {
        debug_assert!(matches!(self.sema.types.get(cv.ty), TypeKind::Pointer(_)));
        if cv.val.refs_comptime_var(&self.sema.heap) {
            return None;
        }
        let mut ptr = self.comptime_to_hir(cv.clone(), None, span);
        if self.sema.types.is_slice(cv.ty) {
            ptr = HirExpr {
                kind: HirExprKind::SlicePtr(Box::new(ptr)),
                ty: self.sema.types.intern_many_ptr(elem, true, sent),
                span,
            };
        }
        Some(HirExpr {
            kind: HirExprKind::Cast {
                kind: HirCastKind::PtrToPtr,
                operand: Box::new(ptr),
            },
            ty: self.sema.types.intern_one_ptr(elem, true),
            span,
        })
    }

    /// The value used to unroll a range or the checked runtime bound.
    /// Preserve any runtime effects that precede a known bound.
    fn inline_bound(
        &mut self,
        expr: ExprId,
        init: &mut Vec<HirStmt>,
    ) -> Result<usize, Box<HirExpr>> {
        let h = self.check_expr(expr, Some(TypeId::USIZE));
        if let Some(v) = self.known_operand(&h)
            && let Some(i) = self
                .sema
                .checked_usize(self.file, expr, v)
                .and_then(|v| v.as_usize())
        {
            if matches!(h.kind, HirExprKind::Block(_)) {
                let tail = self.void_expr(h.span);
                init.push(HirStmt::Expr(Self::after_operand(h, tail)));
            }
            Ok(i)
        } else {
            Err(Box::new(self.coerce_hir(h, TypeId::USIZE)))
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn unroll_inline_for(
        &mut self,
        label: Option<&str>,
        inputs: &[ForInput],
        captures: &[Capture],
        body_expr: ExprId,
        else_expr: Option<ExprId>,
        rl: &ResultLoc,
        is_statement: bool,
        span: Span,
    ) -> HirExpr {
        enum InlineSrc {
            Range(usize),
            List {
                elems: Vec<(ComptimeVal, TypeId)>,
                /// For pointer captures: a `*const T` to the first element at
                /// run time, and the pointer to the sequence when it is
                /// comptime-known.
                base: Option<Box<(Option<HirExpr>, TypedComptime)>>,
            },
            RuntimeSeq {
                loc: LocalId,
                ty: TypeId,
            },
            /// A range whose start is known at run time, held in a local.
            RuntimeRange(LocalId),
        }
        let mut init_stmts = Vec::new();
        let mut srcs = Vec::new();
        let mut known: Vec<(Span, u64)> = Vec::new();
        let mut runtime_len = false;
        for (idx, inp) in inputs.iter().enumerate() {
            match inp {
                ForInput::Range { start, end } => {
                    let start_val = self.inline_bound(*start, &mut init_stmts);
                    let s = match start_val {
                        Ok(s) => Some(s),
                        Err(h) => {
                            let loc = self.alloc_local(
                                format!("__ifstart{idx}"),
                                TypeId::USIZE,
                                false,
                                None,
                                span,
                            );
                            init_stmts.push(HirStmt::InitLocal {
                                local: loc,
                                value: Some(*h),
                                span,
                            });
                            runtime_len = true;
                            srcs.push(InlineSrc::RuntimeRange(loc));
                            None
                        }
                    };
                    let e = end.and_then(|ee| match self.inline_bound(ee, &mut init_stmts) {
                        Ok(n) => Some(n),
                        Err(h) => {
                            init_stmts.push(HirStmt::Expr(*h));
                            runtime_len = true;
                            None
                        }
                    });
                    if let Some(s) = s {
                        if let Some(ev) = e {
                            known.push((self.expr_span(*start), ev.saturating_sub(s) as u64));
                        }
                        srcs.push(InlineSrc::Range(s));
                    }
                }
                ForInput::Expr(e) => {
                    let hir = if self.comptime_reference(*e) {
                        let Some(v) = self.eval_comptime_checked(*e, None, span) else {
                            return self.void_expr(span);
                        };
                        HirExpr {
                            kind: HirExprKind::Comptime(v.val),
                            ty: v.ty,
                            span: self.expr_span(*e),
                        }
                    } else {
                        self.check_expr(*e, None)
                    };
                    if let Some(cv) = self.bound_constant(*e).or_else(|| self.known_operand(&hir))
                        && !cv.val.holds_runtime()
                        && let Some(list) = self.sema.seq_elems(&cv)
                    {
                        if matches!(hir.kind, HirExprKind::Block(_)) {
                            let tail = self.void_expr(hir.span);
                            init_stmts.push(HirStmt::Expr(Self::after_operand(hir, tail)));
                        }
                        if !self.capture_operand_ok(*e, cv.ty, captures.get(idx)) {
                            return self.void_expr(span);
                        }
                        self.sema.ensure_fields(cv.ty);
                        let (typed_list, uniform_elem) = self.sema.typed_seq_elems(cv.ty, list);
                        let base = if captures.get(idx).is_some_and(|c| c.is_ptr)
                            && !typed_list.is_empty()
                        {
                            uniform_elem.and_then(|(ety, sent)| {
                                if self.sema.size_of(ety) == 0 || self.sema.comptime_only(ety) {
                                    None
                                } else {
                                    let ptr = self.inline_seq_base(&cv, ety, sent, span);
                                    Some(Box::new((ptr, cv)))
                                }
                            })
                        } else {
                            None
                        };
                        known.push((self.expr_span(*e), typed_list.len() as u64));
                        srcs.push(InlineSrc::List {
                            elems: typed_list,
                            base,
                        });
                        continue;
                    }
                    // Runtime fixed-length array, vector, pointer-to-array, or tuple:
                    // unroll using its comptime-known length and bind runtime elements.
                    let hty = hir.ty;
                    if !self.capture_operand_ok(*e, hty, captures.get(idx)) {
                        return self.void_expr(span);
                    }
                    self.sema.ensure_fields(hty);
                    let seq_len = match self.sema.types.get(hty).clone() {
                        TypeKind::Array(a) => Some(a.len as usize),
                        TypeKind::Vector(v) => Some(v.len as usize),
                        TypeKind::Pointer(p) if p.size == PtrSize::One => {
                            self.sema.ensure_fields(p.child);
                            match self.sema.types.get(p.child) {
                                TypeKind::Array(a) => Some(a.len as usize),
                                TypeKind::Vector(v) => Some(v.len as usize),
                                TypeKind::Struct(s) if s.is_tuple => Some(s.fields.len()),
                                _ => None,
                            }
                        }
                        TypeKind::Struct(s) if s.is_tuple => Some(s.fields.len()),
                        _ => None,
                    };
                    // A slice or many-item pointer takes its length from another operand.
                    let unbounded = matches!(self.sema.types.get(hty),
                        TypeKind::Pointer(p) if p.size != PtrSize::One);
                    if seq_len.is_none() && !unbounded {
                        self.report_for_operand(*e, hty);
                        return self.void_expr(span);
                    }
                    let loc = self.alloc_local(format!("__ifseq{idx}"), hty, false, None, span);
                    init_stmts.push(HirStmt::InitLocal {
                        local: loc,
                        value: Some(hir),
                        span,
                    });
                    if let Some(n) = seq_len {
                        known.push((self.expr_span(*e), n as u64));
                    }
                    runtime_len |= unbounded;
                    srcs.push(InlineSrc::RuntimeSeq { loc, ty: hty });
                }
            }
        }
        if !self.check_for_lens(&known, span) {
            return self.void_expr(span);
        }
        let count = known.first().map(|&(_, n)| n as usize);
        if count.is_none() && !inputs.is_empty() {
            let msg = match runtime_len {
                true => {
                    "unable to resolve comptime value: inline loop operands must be comptime-known"
                }
                false => "unbounded for loop",
            };
            self.sema.err(self.file, span, msg);
            return self.void_expr(span);
        }
        let n = count.unwrap_or(0);
        let lid = self.sema.fresh_label();
        let mut sc = Scope::new();
        sc.is_loop = true;
        sc.loop_id = Some(lid);
        sc.break_rl = rl.clone();
        if let Some(name) = label {
            sc.label = Some((String::from(name), lid));
        }
        let outer_scope_idx = self.scopes.len();
        self.enter(sc);

        let mut stmts = init_stmts;
        let mut exited = false;
        for i in 0..n {
            if exited || self.sema.unit_failed == Some(true) {
                break;
            }
            let iter_lid = self.sema.fresh_label();
            self.scopes[outer_scope_idx].inline_continue_label = Some(iter_lid);
            self.enter(Scope::new());
            let mut iter_stmts = Vec::new();
            for (src, cap) in srcs.iter().zip(captures.iter()) {
                if cap.name == "_" {
                    continue;
                }
                match src {
                    InlineSrc::Range(s) => {
                        let val =
                            TypedComptime::new(TypeId::USIZE, ComptimeVal::Int((s + i) as i128));
                        self.bind_local(cap.name.clone(), LocalEntry::Comptime(val));
                    }
                    InlineSrc::RuntimeRange(loc) => {
                        let usize_expr = |kind| HirExpr {
                            kind,
                            ty: TypeId::USIZE,
                            span,
                        };
                        let v = usize_expr(HirExprKind::Binary {
                            op: HirBinOp::AddWrap,
                            lhs: Box::new(usize_expr(HirExprKind::Local(*loc))),
                            rhs: Box::new(usize_expr(HirExprKind::Int(i as i128))),
                        });
                        let cloc = self.alloc_local(
                            cap.name.clone(),
                            TypeId::USIZE,
                            false,
                            None,
                            cap.span,
                        );
                        let entry = LocalEntry::Runtime {
                            id: cloc,
                            ty: TypeId::USIZE,
                            comptime_val: None,
                        };
                        self.bind_local(cap.name.clone(), entry);
                        iter_stmts.push(HirStmt::InitLocal {
                            local: cloc,
                            value: Some(v),
                            span,
                        });
                    }
                    InlineSrc::List { elems, base } => {
                        let (ev, ety) = elems
                            .get(i)
                            .cloned()
                            .unwrap_or((ComptimeVal::Undef, TypeId::VOID));
                        if cap.is_ptr {
                            let seq = base.as_ref().map(|b| &b.1);
                            let pty = match seq.and_then(|s| self.sema.types.pointee_place(s.ty)) {
                                Some(a) => {
                                    let a = self.sema.types.elem_place(a, ety, Some(i as u64));
                                    self.sema.types.place_ptr(ety, a)
                                }
                                _ => self.sema.types.intern_one_ptr(ety, true),
                            };
                            let ct_ptr = seq
                                .and_then(|s| self.sema.seq_elem_ptr(s, i, pty))
                                .unwrap_or_else(|| {
                                    let ptr = ComptimePtr::Const {
                                        val: Box::new(ev),
                                        ty: ety,
                                    };
                                    TypedComptime::new(pty, ComptimeVal::Ptr(ptr))
                                });
                            if let Some(b) = base.as_ref().and_then(|b| b.0.as_ref()) {
                                let mut base_ptr = b.clone();
                                base_ptr.ty = pty;
                                let esz = self.sema.size_of(ety) as i64;
                                let elem_ptr = if i == 0 || esz == 0 {
                                    base_ptr
                                } else {
                                    HirExpr {
                                        kind: HirExprKind::PtrByteOffset {
                                            base: Box::new(base_ptr),
                                            byte_offset: (i as i64) * esz,
                                        },
                                        ty: pty,
                                        span,
                                    }
                                };
                                let ploc =
                                    self.alloc_local(cap.name.clone(), pty, false, None, cap.span);
                                self.bind_local(
                                    cap.name.clone(),
                                    LocalEntry::Runtime {
                                        id: ploc,
                                        ty: pty,
                                        comptime_val: Some(ct_ptr),
                                    },
                                );
                                iter_stmts.push(HirStmt::InitLocal {
                                    local: ploc,
                                    value: Some(elem_ptr),
                                    span: cap.span,
                                });
                            } else {
                                self.bind_local(cap.name.clone(), LocalEntry::Comptime(ct_ptr));
                            }
                        } else {
                            self.bind_local(
                                cap.name.clone(),
                                LocalEntry::Comptime(TypedComptime::new(ety, ev)),
                            );
                        }
                    }
                    InlineSrc::RuntimeSeq { loc, ty: seq_ty } => {
                        // A comptime field of a tuple is comptime-known.
                        let tuple = match self.sema.types.get(*seq_ty).clone() {
                            TypeKind::Pointer(p) => self.sema.types.get(p.child).clone(),
                            t => t,
                        };
                        if let TypeKind::Struct(s) = tuple
                            && !cap.is_ptr
                            && let Some(f) = s.fields.get(i).filter(|f| f.is_comptime)
                            && let Some(ci) = f.comptime_val_idx
                        {
                            let v = self.sema.comptime_defaults[ci].clone();
                            self.bind_local(cap.name.clone(), LocalEntry::Comptime(v));
                            continue;
                        }
                        let base_expr = HirExpr {
                            kind: HirExprKind::Local(*loc),
                            ty: *seq_ty,
                            span,
                        };
                        let elem = match self.sema.types.get(*seq_ty).clone() {
                            TypeKind::Struct(s) => self.struct_field_read(base_expr, &s, i, span),
                            TypeKind::Array(a) => {
                                let at = HirExpr {
                                    kind: HirExprKind::Int(i as i128),
                                    ty: TypeId::USIZE,
                                    span,
                                };
                                self.elem_hir(base_expr, at, a.child, span)
                            }
                            TypeKind::Vector(v) => {
                                let at = HirExpr {
                                    kind: HirExprKind::Int(i as i128),
                                    ty: TypeId::USIZE,
                                    span,
                                };
                                self.elem_hir(base_expr, at, v.child, span)
                            }
                            TypeKind::Pointer(p) => match self.sema.types.get(p.child).clone() {
                                TypeKind::Struct(s) if s.is_tuple => {
                                    let base = HirExpr {
                                        kind: HirExprKind::Deref(Box::new(base_expr)),
                                        ty: p.child,
                                        span,
                                    };
                                    self.struct_field_read(base, &s, i, span)
                                }
                                other => {
                                    let child = match other {
                                        TypeKind::Array(a) => a.child,
                                        TypeKind::Vector(v) => v.child,
                                        _ => p.child,
                                    };
                                    let at = HirExpr {
                                        kind: HirExprKind::Int(i as i128),
                                        ty: TypeId::USIZE,
                                        span,
                                    };
                                    self.elem_hir(base_expr, at, child, span)
                                }
                            },
                            _ => base_expr,
                        };
                        let (cty, cinit) = if cap.is_ptr {
                            let pty = self.place_ptr_ty(&elem, elem.ty, false);
                            (
                                pty,
                                HirExpr {
                                    kind: HirExprKind::AddrOf(Box::new(elem)),
                                    ty: pty,
                                    span,
                                },
                            )
                        } else {
                            (elem.ty, elem)
                        };
                        let cloc = self.alloc_local(cap.name.clone(), cty, false, None, cap.span);
                        self.bind_local(
                            cap.name.clone(),
                            LocalEntry::Runtime {
                                id: cloc,
                                ty: cty,
                                comptime_val: None,
                            },
                        );
                        iter_stmts.push(HirStmt::InitLocal {
                            local: cloc,
                            value: Some(cinit),
                            span,
                        });
                    }
                }
            }
            let h = self.check_unused(body_expr);
            exited = leaves_inline_iteration(&h, iter_lid);
            let mut defer_stmts = Vec::new();
            self.emit_defers_from(self.scopes.len() - 1, &mut defer_stmts);
            self.leave();
            iter_stmts.push(HirStmt::Expr(h));
            iter_stmts.extend(defer_stmts);
            stmts.push(HirStmt::Expr(HirExpr {
                kind: HirExprKind::Block(HirBlock {
                    label: Some(iter_lid),
                    stmts: iter_stmts,
                    result: None,
                    ty: TypeId::VOID,
                    span,
                }),
                ty: TypeId::VOID,
                span,
            }));
        }
        let mut popped = self.leave();
        let mut else_brk = None;
        let else_hir = else_expr.filter(|_| !exited).map(|ee| {
            let (h, brk) = self.check_loop_else(label, ee, is_statement, &mut popped);
            else_brk = brk;
            Box::new(h)
        });
        let mut else_hir = match exited {
            true => else_hir,
            false => else_hir.or_else(|| self.loop_completion(&popped, span).map(Box::new)),
        };
        let (eh, eb) = (else_hir.as_deref_mut(), else_brk.is_some());
        if let Some(v) = self.take_loop_merge(&popped, lid, &mut stmts, eh, eb) {
            stmts.extend(else_hir.map(|e| HirStmt::Expr(*e)));
            return followed_by(labeled_void(stmts, lid, span), v, span);
        }
        let has_breaks = !popped.breaks.is_empty();
        let res_ty = self.loop_result_type(popped, exited, else_hir.as_deref(), span);
        let else_hir = else_hir.map(|eh| match eh.ty == res_ty || eh.ty == TypeId::NORETURN {
            true => eh,
            false => Box::new(self.coerce_hir(*eh, res_ty)),
        });
        if has_breaks && res_ty != TypeId::NORETURN {
            self.coerce_breaks_in_stmts(&mut stmts, lid, res_ty);
        }
        let res = HirExpr {
            kind: HirExprKind::Block(HirBlock {
                label: Some(lid),
                stmts,
                result: else_hir,
                ty: res_ty,
                span,
            }),
            ty: res_ty,
            span,
        };
        self.loop_with_else_breaks(res, else_brk, span)
    }
}
