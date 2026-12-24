//! Await flattening, field-offset refresh, and async state-local liveness.

use super::*;

/// Flattens all nested `HirExprKind::Await` expressions into statement-level
/// `let __atmp = await_expr;` bindings so no transient SSA value ever crosses a
/// coroutine suspension point, and assigns sequential `await_idx` numbers.
pub(super) struct AwaitFlattener<'a> {
    pub(super) types: &'a TypeTable,
    pub(super) locals: &'a mut Vec<HirLocal>,
    pub(super) await_points: Vec<HirAwaitPoint>,
}

impl<'a> AwaitFlattener<'a> {
    pub(super) fn alloc_tmp(&mut self, ty: TypeId, span: Span) -> LocalId {
        let id = LocalId(self.locals.len() as u32);
        self.locals.push(HirLocal {
            id,
            name: format!("__atmp_{}", id.0),
            ty,
            is_mut: false,
            is_param: false,
            is_super: false,
            span,
        });
        id
    }

    pub(super) fn bind_tmp(&mut self, expr: HirExpr, out: &mut Vec<HirStmt>) -> HirExpr {
        let ty = expr.ty;
        let span = expr.span;
        if matches!(
            expr.kind,
            HirExprKind::Unit
                | HirExprKind::BoolLit(_)
                | HirExprKind::IntLit(_)
                | HirExprKind::FloatLit(_)
                | HirExprKind::CharLit(_)
                | HirExprKind::CallerLocation
                | HirExprKind::SizeOf(_)
                | HirExprKind::AlignOf(_)
                | HirExprKind::StrLit(_)
                | HirExprKind::ByteStrLit(_)
                | HirExprKind::FnRef(_)
                | HirExprKind::ExternFnRef(_)
                | HirExprKind::Local(_)
                | HirExprKind::Global(_)
        ) {
            return expr;
        }
        let lid = self.alloc_tmp(ty, span);
        out.push(HirStmt::Let {
            pat: Box::new(HirPat {
                kind: HirPatKind::Binding {
                    local: lid,
                    by_ref: false,
                    subpat: None,
                },
                ty,
                span,
            }),
            init: Some(Box::new(expr)),
            span,
        });
        HirExpr {
            kind: HirExprKind::Local(lid),
            ty,
            span,
        }
    }

    pub(super) fn flatten_block(&mut self, blk: HirBlock) -> HirBlock {
        let mut stmts = Vec::with_capacity(blk.stmts.len());
        for s in blk.stmts {
            self.flatten_stmt(s, &mut stmts);
        }
        let tail = blk.tail.map(|t| {
            let ft = self.flatten_stmt_expr(*t, &mut stmts);
            Box::new(ft)
        });
        HirBlock {
            stmts,
            tail,
            ty: blk.ty,
            span: blk.span,
        }
    }

    pub(super) fn flatten_stmt(&mut self, stmt: HirStmt, out: &mut Vec<HirStmt>) {
        match stmt {
            HirStmt::Let { pat, init, span } => {
                let new_init = init.map(|ie| {
                    let ie = *ie;
                    let may_extend = let_init_may_extend_temps(self.types, &pat, &ie);
                    let mut stmt_hoist = Vec::new();
                    let hoist_out: &mut Vec<HirStmt> =
                        if may_extend { out } else { &mut stmt_hoist };
                    // Allow direct `let x = fut.await;` without an extra tmp when `pat` is a plain binding.
                    let fe = if matches!(pat.kind, HirPatKind::Binding { .. })
                        && let HirExprKind::Await(aw) = ie.kind
                    {
                        let HirAwait {
                            into_fut,
                            fut_ty,
                            poll_fn,
                            poll_dyn_slot,
                            poll_ret_ty,
                            ..
                        } = *aw;
                        let flat_fut = self.flatten_expr(*into_fut, hoist_out);
                        let idx = self.await_points.len() as u32;
                        self.await_points.push(HirAwaitPoint {
                            fut_ty,
                            drop_fn: None,
                        });
                        HirExpr {
                            kind: HirExprKind::Await(Box::new(HirAwait {
                                into_fut: Box::new(flat_fut),
                                fut_ty,
                                poll_fn,
                                poll_dyn_slot,
                                poll_ret_ty,
                                await_idx: idx,
                            })),
                            ty: ie.ty,
                            span: ie.span,
                        }
                    } else {
                        self.flatten_stmt_expr(ie, hoist_out)
                    };
                    Box::new(if stmt_hoist.is_empty() {
                        fe
                    } else {
                        let fe_ty = fe.ty;
                        let fe_span = fe.span;
                        HirExpr {
                            kind: HirExprKind::Block {
                                label_id: None,
                                block: Box::new(HirBlock {
                                    stmts: stmt_hoist,
                                    tail: Some(Box::new(fe)),
                                    ty: fe_ty,
                                    span: fe_span,
                                }),
                            },
                            ty: fe_ty,
                            span: fe_span,
                        }
                    })
                });
                out.push(HirStmt::Let {
                    pat,
                    init: new_init,
                    span,
                });
            }
            HirStmt::Expr { expr: e, span } => {
                if let HirExprKind::Await(aw) = e.kind {
                    let HirAwait {
                        into_fut,
                        fut_ty,
                        poll_fn,
                        poll_dyn_slot,
                        poll_ret_ty,
                        ..
                    } = *aw;
                    let mut stmt_hoist = Vec::new();
                    let flat_fut = self.flatten_expr(*into_fut, &mut stmt_hoist);
                    let idx = self.await_points.len() as u32;
                    self.await_points.push(HirAwaitPoint {
                        fut_ty,
                        drop_fn: None,
                    });
                    let await_stmt = HirStmt::Expr {
                        expr: HirExpr {
                            kind: HirExprKind::Await(Box::new(HirAwait {
                                into_fut: Box::new(flat_fut),
                                fut_ty,
                                poll_fn,
                                poll_dyn_slot,
                                poll_ret_ty,
                                await_idx: idx,
                            })),
                            ty: e.ty,
                            span: e.span,
                        },
                        span,
                    };
                    if stmt_hoist.is_empty() {
                        out.push(await_stmt);
                    } else {
                        stmt_hoist.push(await_stmt);
                        out.push(HirStmt::Expr {
                            expr: HirExpr {
                                kind: HirExprKind::Block {
                                    label_id: None,
                                    block: Box::new(HirBlock {
                                        stmts: stmt_hoist,
                                        tail: None,
                                        ty: TY_UNIT,
                                        span,
                                    }),
                                },
                                ty: TY_UNIT,
                                span,
                            },
                            span,
                        });
                    }
                } else if is_hir_let_else_match(&e) {
                    let fe = self.flatten_stmt_expr(e, out);
                    out.push(HirStmt::Expr { expr: fe, span });
                } else {
                    let mut stmt_hoist = Vec::new();
                    let fe = self.flatten_stmt_expr(e, &mut stmt_hoist);
                    if stmt_hoist.is_empty() {
                        out.push(HirStmt::Expr { expr: fe, span });
                    } else {
                        stmt_hoist.push(HirStmt::Expr { expr: fe, span });
                        out.push(HirStmt::Expr {
                            expr: HirExpr {
                                kind: HirExprKind::Block {
                                    label_id: None,
                                    block: Box::new(HirBlock {
                                        stmts: stmt_hoist,
                                        tail: None,
                                        ty: TY_UNIT,
                                        span,
                                    }),
                                },
                                ty: TY_UNIT,
                                span,
                            },
                            span,
                        });
                    }
                }
            }
            other => out.push(other),
        }
    }

    pub(super) fn flatten_expr_list(
        &mut self,
        exprs: Vec<HirExpr>,
        out: &mut Vec<HirStmt>,
    ) -> Vec<HirExpr> {
        let last_aw = exprs.iter().rposition(expr_has_await);
        let Some(last_idx) = last_aw else {
            return exprs;
        };
        let mut res = Vec::with_capacity(exprs.len());
        for (i, e) in exprs.into_iter().enumerate() {
            let fe = self.flatten_expr(e, out);
            if i < last_idx {
                res.push(self.bind_tmp(fe, out));
            } else {
                res.push(fe);
            }
        }
        res
    }

    pub(super) fn flatten_place(&mut self, place: HirExpr, out: &mut Vec<HirStmt>) -> HirExpr {
        if !expr_has_await(&place) {
            return place;
        }
        let ty = place.ty;
        let span = place.span;
        match place.kind {
            HirExprKind::Field {
                base,
                field_idx,
                offset,
                is_packed,
            } => {
                let fb = self.flatten_place(*base, out);
                HirExpr {
                    kind: HirExprKind::Field {
                        base: Box::new(fb),
                        field_idx,
                        offset,
                        is_packed,
                    },
                    ty,
                    span,
                }
            }
            HirExprKind::Index { base, index } => {
                let idx_has_aw = expr_has_await(&index);
                let fb = self.flatten_place(*base, out);
                let fi = self.flatten_expr(*index, out);
                let _ = idx_has_aw;
                HirExpr {
                    kind: HirExprKind::Index {
                        base: Box::new(fb),
                        index: Box::new(fi),
                    },
                    ty,
                    span,
                }
            }
            HirExprKind::Unary {
                op: UnaryOp::Deref,
                expr,
            } => {
                let fe = self.flatten_expr(*expr, out);
                HirExpr {
                    kind: HirExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: Box::new(fe),
                    },
                    ty,
                    span,
                }
            }
            other => self.flatten_expr(
                HirExpr {
                    kind: other,
                    ty,
                    span,
                },
                out,
            ),
        }
    }

    pub(super) fn flatten_if_cond(&mut self, cond: HirExpr) -> HirExpr {
        if !expr_has_await(&cond) {
            return cond;
        }
        if is_hir_let_chain_match(&cond) {
            let ty = cond.ty;
            let span = cond.span;
            let mut mstmts = Vec::new();
            let fm = self.flatten_stmt_expr(cond, &mut mstmts);
            return if mstmts.is_empty() {
                fm
            } else {
                HirExpr {
                    kind: HirExprKind::Block {
                        label_id: None,
                        block: Box::new(HirBlock {
                            stmts: mstmts,
                            tail: Some(Box::new(fm)),
                            ty,
                            span,
                        }),
                    },
                    ty,
                    span,
                }
            };
        }
        let ty = cond.ty;
        let span = cond.span;
        match cond.kind {
            HirExprKind::Binary {
                op: BinOpKind::LogAnd,
                lhs,
                rhs,
            } => {
                let fl = self.flatten_if_cond(*lhs);
                let fr = self.flatten_if_cond(*rhs);
                HirExpr {
                    kind: HirExprKind::Binary {
                        op: BinOpKind::LogAnd,
                        lhs: Box::new(fl),
                        rhs: Box::new(fr),
                    },
                    ty,
                    span,
                }
            }
            HirExprKind::Block {
                label_id: None,
                mut block,
            } if block.stmts.is_empty() && block.tail.is_some() => {
                let tail = block.tail.take().unwrap();
                self.flatten_if_cond(*tail)
            }
            other => {
                let mut cstmts = Vec::new();
                let fc = self.flatten_expr(
                    HirExpr {
                        kind: other,
                        ty,
                        span,
                    },
                    &mut cstmts,
                );
                if cstmts.is_empty() {
                    fc
                } else {
                    HirExpr {
                        kind: HirExprKind::Block {
                            label_id: None,
                            block: Box::new(HirBlock {
                                stmts: cstmts,
                                tail: Some(Box::new(fc)),
                                ty,
                                span,
                            }),
                        },
                        ty,
                        span,
                    }
                }
            }
        }
    }

    pub(super) fn flatten_expr(&mut self, expr: HirExpr, out: &mut Vec<HirStmt>) -> HirExpr {
        let fe = self.flatten_stmt_expr(expr, out);
        if expr_has_await(&fe) {
            self.bind_tmp(fe, out)
        } else {
            fe
        }
    }

    pub(super) fn flatten_stmt_expr(&mut self, expr: HirExpr, out: &mut Vec<HirStmt>) -> HirExpr {
        // When an expression contains no `.await`, leave rvalue borrows for Pass 9
        // (`DropElaborator::elaborate_addr_of`), which materializes both drop-needing
        // and non-drop rvalue borrows into State-backed locals with exact Rust
        // temporary-drop and lifetime-extension scopes.
        if !expr_has_await(&expr) {
            return expr;
        }
        let ty = expr.ty;
        let span = expr.span;
        match expr.kind {
            HirExprKind::Await(aw) => {
                let HirAwait {
                    into_fut,
                    fut_ty,
                    poll_fn,
                    poll_dyn_slot,
                    poll_ret_ty,
                    ..
                } = *aw;
                let flat_fut = self.flatten_expr(*into_fut, out);
                let idx = self.await_points.len() as u32;
                self.await_points.push(HirAwaitPoint {
                    fut_ty,
                    drop_fn: None,
                });
                let aw = HirExpr {
                    kind: HirExprKind::Await(Box::new(HirAwait {
                        into_fut: Box::new(flat_fut),
                        fut_ty,
                        poll_fn,
                        poll_dyn_slot,
                        poll_ret_ty,
                        await_idx: idx,
                    })),
                    ty,
                    span,
                };
                let lid = self.alloc_tmp(ty, span);
                out.push(HirStmt::Let {
                    pat: Box::new(HirPat {
                        kind: HirPatKind::Binding {
                            local: lid,
                            by_ref: false,
                            subpat: None,
                        },
                        ty,
                        span,
                    }),
                    init: Some(Box::new(aw)),
                    span,
                });
                HirExpr {
                    kind: HirExprKind::Local(lid),
                    ty,
                    span,
                }
            }
            HirExprKind::Block { label_id, block } => {
                let fb = self.flatten_block(*block);
                HirExpr {
                    kind: HirExprKind::Block {
                        label_id,
                        block: Box::new(fb),
                    },
                    ty,
                    span,
                }
            }
            HirExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => {
                let fc = self.flatten_if_cond(*cond);
                let ft = self.flatten_block(*then_blk);
                let fe = else_expr.map(|e| {
                    let mut estmts = Vec::new();
                    let ev = self.flatten_stmt_expr(*e, &mut estmts);
                    if estmts.is_empty() {
                        Box::new(ev)
                    } else {
                        let ev_ty = ev.ty;
                        let ev_span = ev.span;
                        Box::new(HirExpr {
                            kind: HirExprKind::Block {
                                label_id: None,
                                block: Box::new(HirBlock {
                                    stmts: estmts,
                                    tail: Some(Box::new(ev)),
                                    ty: ev_ty,
                                    span: ev_span,
                                }),
                            },
                            ty: ev_ty,
                            span: ev_span,
                        })
                    }
                });
                HirExpr {
                    kind: HirExprKind::If {
                        cond: Box::new(fc),
                        then_blk: Box::new(ft),
                        else_expr: fe,
                    },
                    ty,
                    span,
                }
            }
            HirExprKind::Match(m) => {
                let HirMatch {
                    scrutinee,
                    arms,
                    drop_before_else,
                } = *m;
                let is_let_chain = is_let_chain_arms(&arms);
                let is_let_else = is_let_else_arms(&arms, span);
                let is_place = is_hir_place(self.types, &scrutinee);
                // Keep place scrutinees (e.g. `if let Some(ref mut stdin) = child.stdin`)
                // as places so `by_ref` patterns borrow in place instead of bitwise-moving
                // and double-dropping the field; scope any hoisted scrutinee temporaries
                // to the `match` itself so they drop when the `match` finishes.
                let mut scrut_hoist = Vec::new();
                let fs = if is_place {
                    self.flatten_place(*scrutinee, &mut scrut_hoist)
                } else {
                    let fs = self.flatten_expr(*scrutinee, &mut scrut_hoist);
                    if matches!(fs.kind, HirExprKind::Local(_)) || !expr_has_await(&fs) {
                        fs
                    } else {
                        self.bind_tmp(fs, &mut scrut_hoist)
                    }
                };
                // For let-chain and let-else matches on non-place scrutinees (which never have
                // arm guards), keep hoisted `.await` statements inside the scrutinee expression so
                // no synthetic wrapper block breaks `let-else` outer-scope bindings or `if let`
                // chain temporary/binding lifetimes in Pass 9 drop elaboration.
                let fs = if !is_place && (is_let_chain || is_let_else) && !scrut_hoist.is_empty() {
                    let fs_ty = fs.ty;
                    let fs_span = fs.span;
                    let stmts = core::mem::take(&mut scrut_hoist);
                    HirExpr {
                        kind: HirExprKind::Block {
                            label_id: None,
                            block: Box::new(HirBlock {
                                stmts,
                                tail: Some(Box::new(fs)),
                                ty: fs_ty,
                                span: fs_span,
                            }),
                        },
                        ty: fs_ty,
                        span: fs_span,
                    }
                } else {
                    fs
                };
                let new_arms = arms
                    .into_iter()
                    .map(|arm| {
                        let guard = arm.guard.map(|g| self.flatten_if_cond(g));
                        let mut bstmts = Vec::new();
                        let bv = self.flatten_stmt_expr(arm.body, &mut bstmts);
                        let body = if bstmts.is_empty() {
                            bv
                        } else {
                            let bv_ty = bv.ty;
                            let bv_span = bv.span;
                            HirExpr {
                                kind: HirExprKind::Block {
                                    label_id: None,
                                    block: Box::new(HirBlock {
                                        stmts: bstmts,
                                        tail: Some(Box::new(bv)),
                                        ty: bv_ty,
                                        span: bv_span,
                                    }),
                                },
                                ty: bv_ty,
                                span: bv_span,
                            }
                        };
                        HirMatchArm {
                            pat: arm.pat,
                            guard,
                            body,
                            span: arm.span,
                        }
                    })
                    .collect();
                let mexpr = HirExpr {
                    kind: HirExprKind::Match(Box::new(HirMatch {
                        scrutinee: Box::new(fs),
                        arms: new_arms,
                        drop_before_else,
                    })),
                    ty,
                    span,
                };
                if scrut_hoist.is_empty() {
                    mexpr
                } else if is_let_else {
                    out.extend(scrut_hoist);
                    mexpr
                } else {
                    HirExpr {
                        kind: HirExprKind::Block {
                            label_id: None,
                            block: Box::new(HirBlock {
                                stmts: scrut_hoist,
                                tail: Some(Box::new(mexpr)),
                                ty,
                                span,
                            }),
                        },
                        ty,
                        span,
                    }
                }
            }
            HirExprKind::Loop { label_id, body } => {
                let fb = self.flatten_block(*body);
                HirExpr {
                    kind: HirExprKind::Loop {
                        label_id,
                        body: Box::new(fb),
                    },
                    ty,
                    span,
                }
            }
            HirExprKind::Break { label_id, value } => {
                let fv = value.map(|v| Box::new(self.flatten_expr(*v, out)));
                HirExpr {
                    kind: HirExprKind::Break {
                        label_id,
                        value: fv,
                    },
                    ty,
                    span,
                }
            }
            HirExprKind::Return { value } => {
                let fv = value.map(|v| Box::new(self.flatten_expr(*v, out)));
                HirExpr {
                    kind: HirExprKind::Return { value: fv },
                    ty,
                    span,
                }
            }
            HirExprKind::Binary {
                op: BinOpKind::LogAnd,
                lhs,
                rhs,
            } if expr_has_await(&rhs) => {
                // Short-circuit `a && b.await` -> `if a { b.await } else { false }`.
                let fl = self.flatten_expr(*lhs, out);
                let mut rstmts = Vec::new();
                let fr = self.flatten_expr(*rhs, &mut rstmts);
                HirExpr {
                    kind: HirExprKind::If {
                        cond: Box::new(fl),
                        then_blk: Box::new(HirBlock {
                            stmts: rstmts,
                            tail: Some(Box::new(fr)),
                            ty: TY_BOOL,
                            span,
                        }),
                        else_expr: Some(Box::new(HirExpr {
                            kind: HirExprKind::BoolLit(false),
                            ty: TY_BOOL,
                            span,
                        })),
                    },
                    ty: TY_BOOL,
                    span,
                }
            }
            HirExprKind::Binary {
                op: BinOpKind::LogOr,
                lhs,
                rhs,
            } if expr_has_await(&rhs) => {
                let fl = self.flatten_expr(*lhs, out);
                let mut rstmts = Vec::new();
                let fr = self.flatten_expr(*rhs, &mut rstmts);
                HirExpr {
                    kind: HirExprKind::If {
                        cond: Box::new(fl),
                        then_blk: Box::new(HirBlock {
                            stmts: Vec::new(),
                            tail: Some(Box::new(HirExpr {
                                kind: HirExprKind::BoolLit(true),
                                ty: TY_BOOL,
                                span,
                            })),
                            ty: TY_BOOL,
                            span,
                        }),
                        else_expr: Some(Box::new(HirExpr {
                            kind: HirExprKind::Block {
                                label_id: None,
                                block: Box::new(HirBlock {
                                    stmts: rstmts,
                                    tail: Some(Box::new(fr)),
                                    ty: TY_BOOL,
                                    span,
                                }),
                            },
                            ty: TY_BOOL,
                            span,
                        })),
                    },
                    ty: TY_BOOL,
                    span,
                }
            }
            HirExprKind::Binary { op, lhs, rhs } => {
                let rhs_aw = expr_has_await(&rhs);
                let fl = self.flatten_expr(*lhs, out);
                let fl = if rhs_aw { self.bind_tmp(fl, out) } else { fl };
                let fr = self.flatten_expr(*rhs, out);
                HirExpr {
                    kind: HirExprKind::Binary {
                        op,
                        lhs: Box::new(fl),
                        rhs: Box::new(fr),
                    },
                    ty,
                    span,
                }
            }
            HirExprKind::Unary {
                op:
                    op @ (UnaryOp::AddrOf
                    | UnaryOp::AddrOfMut
                    | UnaryOp::RawAddrOfConst
                    | UnaryOp::RawAddrOfMut),
                expr,
            } => {
                let fe = if is_hir_place(self.types, &expr) {
                    self.flatten_place(*expr, out)
                } else {
                    let v = self.flatten_expr(*expr, out);
                    if let HirExprKind::Local(lid) = v.kind {
                        if let Some(loc) = self.locals.get_mut(lid.0 as usize) {
                            loc.is_mut = true;
                        }
                        v
                    } else {
                        self.bind_mut_tmp(v, out)
                    }
                };
                HirExpr {
                    kind: HirExprKind::Unary {
                        op,
                        expr: Box::new(fe),
                    },
                    ty,
                    span,
                }
            }
            HirExprKind::Unary { op, expr } => {
                let fe = self.flatten_expr(*expr, out);
                HirExpr {
                    kind: HirExprKind::Unary {
                        op,
                        expr: Box::new(fe),
                    },
                    ty,
                    span,
                }
            }
            HirExprKind::Cast { expr } => {
                let fe = self.flatten_expr(*expr, out);
                HirExpr {
                    kind: HirExprKind::Cast { expr: Box::new(fe) },
                    ty,
                    span,
                }
            }
            HirExprKind::Assign { lhs, rhs } => {
                // Evaluate RHS into a tmp if RHS contains `.await` so LHS place isn't live across `.await`.
                let fl = self.flatten_place(*lhs, out);
                let fr = self.flatten_expr(*rhs, out);
                let fr = self.bind_tmp(fr, out);
                HirExpr {
                    kind: HirExprKind::Assign {
                        lhs: Box::new(fl),
                        rhs: Box::new(fr),
                    },
                    ty,
                    span,
                }
            }
            HirExprKind::CompoundAssign { op, lhs, rhs } => {
                let fr = self.flatten_expr(*rhs, out);
                let fr = self.bind_tmp(fr, out);
                let fl = self.flatten_place(*lhs, out);
                HirExpr {
                    kind: HirExprKind::CompoundAssign {
                        op,
                        lhs: Box::new(fl),
                        rhs: Box::new(fr),
                    },
                    ty,
                    span,
                }
            }
            HirExprKind::CallDirect { callee, args } => {
                let fargs = self.flatten_expr_list(args, out);
                HirExpr {
                    kind: HirExprKind::CallDirect {
                        callee,
                        args: fargs,
                    },
                    ty,
                    span,
                }
            }
            HirExprKind::CallExtern { callee, args } => {
                let fargs = self.flatten_expr_list(args, out);
                HirExpr {
                    kind: HirExprKind::CallExtern {
                        callee,
                        args: fargs,
                    },
                    ty,
                    span,
                }
            }
            HirExprKind::CallIndirect(ci) => {
                let HirCallIndirect { callee, args } = *ci;
                let args_aw = args.iter().any(expr_has_await);
                let fc = self.flatten_expr(*callee, out);
                let fc = if args_aw { self.bind_tmp(fc, out) } else { fc };
                let fargs = self.flatten_expr_list(args, out);
                HirExpr {
                    kind: HirExprKind::CallIndirect(Box::new(HirCallIndirect {
                        callee: Box::new(fc),
                        args: fargs,
                    })),
                    ty,
                    span,
                }
            }
            HirExprKind::DynMethodCall(dmc) => {
                let HirDynMethodCall {
                    receiver,
                    slot,
                    args,
                    self_param_ty,
                    param_tys,
                    ret_ty,
                } = *dmc;
                let args_aw = args.iter().any(expr_has_await);
                let fr = self.flatten_expr(*receiver, out);
                let fr = if args_aw { self.bind_tmp(fr, out) } else { fr };
                let fargs = self.flatten_expr_list(args, out);
                HirExpr {
                    kind: HirExprKind::DynMethodCall(Box::new(HirDynMethodCall {
                        receiver: Box::new(fr),
                        slot,
                        args: fargs,
                        self_param_ty,
                        param_tys,
                        ret_ty,
                    })),
                    ty,
                    span,
                }
            }
            HirExprKind::StructInit { fields } => {
                let (idxs, vals): (Vec<usize>, Vec<HirExpr>) = fields.into_iter().unzip();
                let fvals = self.flatten_expr_list(vals, out);
                HirExpr {
                    kind: HirExprKind::StructInit {
                        fields: idxs.into_iter().zip(fvals).collect(),
                    },
                    ty,
                    span,
                }
            }
            HirExprKind::UnionInit { field_idx, value } => {
                let fv = self.flatten_expr(*value, out);
                HirExpr {
                    kind: HirExprKind::UnionInit {
                        field_idx,
                        value: Box::new(fv),
                    },
                    ty,
                    span,
                }
            }
            HirExprKind::EnumInit(ei) => {
                let HirEnumInit {
                    variant_idx,
                    discriminant,
                    fields,
                } = *ei;
                let (idxs, vals): (Vec<usize>, Vec<HirExpr>) = fields.into_iter().unzip();
                let fvals = self.flatten_expr_list(vals, out);
                HirExpr {
                    kind: HirExprKind::EnumInit(Box::new(HirEnumInit {
                        variant_idx,
                        discriminant,
                        fields: idxs.into_iter().zip(fvals).collect(),
                    })),
                    ty,
                    span,
                }
            }
            HirExprKind::TupleInit(elems) => {
                let fe = self.flatten_expr_list(elems, out);
                HirExpr {
                    kind: HirExprKind::TupleInit(fe),
                    ty,
                    span,
                }
            }
            HirExprKind::ArrayInit(elems) => {
                let fe = self.flatten_expr_list(elems, out);
                HirExpr {
                    kind: HirExprKind::ArrayInit(fe),
                    ty,
                    span,
                }
            }
            HirExprKind::ArrayRepeat { value, len } => {
                let fv = self.flatten_expr(*value, out);
                HirExpr {
                    kind: HirExprKind::ArrayRepeat {
                        value: Box::new(fv),
                        len,
                    },
                    ty,
                    span,
                }
            }
            HirExprKind::Field {
                base,
                field_idx,
                offset,
                is_packed,
            } => {
                let fb = self.flatten_expr(*base, out);
                HirExpr {
                    kind: HirExprKind::Field {
                        base: Box::new(fb),
                        field_idx,
                        offset,
                        is_packed,
                    },
                    ty,
                    span,
                }
            }
            HirExprKind::UnionField { base, field_idx } => {
                let fb = self.flatten_expr(*base, out);
                HirExpr {
                    kind: HirExprKind::UnionField {
                        base: Box::new(fb),
                        field_idx,
                    },
                    ty,
                    span,
                }
            }
            HirExprKind::Index { base, index } => {
                let idx_aw = expr_has_await(&index);
                let fb = if is_hir_place(self.types, &base) {
                    self.flatten_place(*base, out)
                } else {
                    let fb = self.flatten_expr(*base, out);
                    if idx_aw { self.bind_tmp(fb, out) } else { fb }
                };
                let fi = self.flatten_expr(*index, out);
                HirExpr {
                    kind: HirExprKind::Index {
                        base: Box::new(fb),
                        index: Box::new(fi),
                    },
                    ty,
                    span,
                }
            }
            HirExprKind::Slice {
                base,
                start,
                end,
                inclusive,
            } => {
                let rest_aw = start.as_deref().is_some_and(expr_has_await)
                    || end.as_deref().is_some_and(expr_has_await);
                let fb = if is_hir_place(self.types, &base) {
                    self.flatten_place(*base, out)
                } else {
                    let fb = self.flatten_expr(*base, out);
                    if rest_aw { self.bind_tmp(fb, out) } else { fb }
                };
                let end_aw = end.as_deref().is_some_and(expr_has_await);
                let fs = start.map(|s| {
                    let v = self.flatten_expr(*s, out);
                    Box::new(if end_aw { self.bind_tmp(v, out) } else { v })
                });
                let fe = end.map(|e| Box::new(self.flatten_expr(*e, out)));
                HirExpr {
                    kind: HirExprKind::Slice {
                        base: Box::new(fb),
                        start: fs,
                        end: fe,
                        inclusive,
                    },
                    ty,
                    span,
                }
            }
            HirExprKind::ArrayToSlice { array_ptr, len } => {
                let fa = self.flatten_expr(*array_ptr, out);
                HirExpr {
                    kind: HirExprKind::ArrayToSlice {
                        array_ptr: Box::new(fa),
                        len,
                    },
                    ty,
                    span,
                }
            }
            HirExprKind::MakeSlice { ptr, len } => {
                let len_aw = expr_has_await(&len);
                let fp = self.flatten_expr(*ptr, out);
                let fp = if len_aw { self.bind_tmp(fp, out) } else { fp };
                let fl = self.flatten_expr(*len, out);
                HirExpr {
                    kind: HirExprKind::MakeSlice {
                        ptr: Box::new(fp),
                        len: Box::new(fl),
                    },
                    ty,
                    span,
                }
            }
            HirExprKind::PtrWrite {
                dst,
                val,
                unaligned,
            } => {
                let val_aw = expr_has_await(&val);
                let fd = self.flatten_expr(*dst, out);
                let fd = if val_aw { self.bind_tmp(fd, out) } else { fd };
                let fv = self.flatten_expr(*val, out);
                HirExpr {
                    kind: HirExprKind::PtrWrite {
                        dst: Box::new(fd),
                        val: Box::new(fv),
                        unaligned,
                    },
                    ty,
                    span,
                }
            }
            HirExprKind::AtomicOp(ao) => {
                let HirAtomicOpExpr {
                    op,
                    order,
                    ptr,
                    val,
                    val2,
                    elem_ty,
                } = *ao;
                let fp = ptr.map(|p| {
                    let v = self.flatten_expr(*p, out);
                    Box::new(self.bind_tmp(v, out))
                });
                let fv = val.map(|v| {
                    let r = self.flatten_expr(*v, out);
                    Box::new(self.bind_tmp(r, out))
                });
                let fv2 = val2.map(|v| Box::new(self.flatten_expr(*v, out)));
                HirExpr {
                    kind: HirExprKind::AtomicOp(Box::new(HirAtomicOpExpr {
                        op,
                        order,
                        ptr: fp,
                        val: fv,
                        val2: fv2,
                        elem_ty,
                    })),
                    ty,
                    span,
                }
            }
            HirExprKind::UnsizeToDyn { expr, vtable } => {
                let fe = self.flatten_expr(*expr, out);
                HirExpr {
                    kind: HirExprKind::UnsizeToDyn {
                        expr: Box::new(fe),
                        vtable,
                    },
                    ty,
                    span,
                }
            }
            HirExprKind::DynUpcast { expr, vtable_slot } => {
                let fe = self.flatten_expr(*expr, out);
                HirExpr {
                    kind: HirExprKind::DynUpcast {
                        expr: Box::new(fe),
                        vtable_slot,
                    },
                    ty,
                    span,
                }
            }
            HirExprKind::Transmute(inner) => {
                let fi = self.flatten_expr(*inner, out);
                HirExpr {
                    kind: HirExprKind::Transmute(Box::new(fi)),
                    ty,
                    span,
                }
            }
            HirExprKind::SliceLen(inner) => {
                let fi = self.flatten_expr(*inner, out);
                HirExpr {
                    kind: HirExprKind::SliceLen(Box::new(fi)),
                    ty,
                    span,
                }
            }
            HirExprKind::SlicePtr(inner) => {
                let fi = self.flatten_expr(*inner, out);
                HirExpr {
                    kind: HirExprKind::SlicePtr(Box::new(fi)),
                    ty,
                    span,
                }
            }
            HirExprKind::DropBoxDyn {
                ptr: inner,
                free_mem,
            } => {
                let fi = self.flatten_expr(*inner, out);
                HirExpr {
                    kind: HirExprKind::DropBoxDyn {
                        ptr: Box::new(fi),
                        free_mem,
                    },
                    ty,
                    span,
                }
            }
            HirExprKind::BuiltinInt { op, lhs, rhs } => {
                let rhs_aw = rhs.as_deref().is_some_and(expr_has_await);
                let fl = self.flatten_expr(*lhs, out);
                let fl = if rhs_aw { self.bind_tmp(fl, out) } else { fl };
                let fr = rhs.map(|r| Box::new(self.flatten_expr(*r, out)));
                HirExpr {
                    kind: HirExprKind::BuiltinInt {
                        op,
                        lhs: Box::new(fl),
                        rhs: fr,
                    },
                    ty,
                    span,
                }
            }
            HirExprKind::BuiltinFloat { op, lhs, rhs } => {
                let rhs_aw = rhs.as_deref().is_some_and(expr_has_await);
                let fl = self.flatten_expr(*lhs, out);
                let fl = if rhs_aw { self.bind_tmp(fl, out) } else { fl };
                let fr = rhs.map(|r| Box::new(self.flatten_expr(*r, out)));
                HirExpr {
                    kind: HirExprKind::BuiltinFloat {
                        op,
                        lhs: Box::new(fl),
                        rhs: fr,
                    },
                    ty,
                    span,
                }
            }
            HirExprKind::FormatPrint(fp) => {
                let HirFormatPrint {
                    stderr,
                    newline,
                    fmt,
                    args,
                } = *fp;
                let fargs = self.flatten_expr_list(args, out);
                HirExpr {
                    kind: HirExprKind::FormatPrint(Box::new(HirFormatPrint {
                        stderr,
                        newline,
                        fmt,
                        args: fargs,
                    })),
                    ty,
                    span,
                }
            }
            HirExprKind::Panic(p) => {
                let HirPanic { fmt, args } = *p;
                let fargs = self.flatten_expr_list(args, out);
                HirExpr {
                    kind: HirExprKind::Panic(Box::new(HirPanic { fmt, args: fargs })),
                    ty,
                    span,
                }
            }
            HirExprKind::AssertEq(ae) => {
                let HirAssertEq {
                    is_ne,
                    lhs,
                    rhs,
                    msg,
                } = *ae;
                let rhs_aw = expr_has_await(&rhs);
                let fl = self.flatten_expr(*lhs, out);
                let fl = if rhs_aw { self.bind_tmp(fl, out) } else { fl };
                let fr = self.flatten_expr(*rhs, out);
                HirExpr {
                    kind: HirExprKind::AssertEq(Box::new(HirAssertEq {
                        is_ne,
                        lhs: Box::new(fl),
                        rhs: Box::new(fr),
                        msg,
                    })),
                    ty,
                    span,
                }
            }
            other => HirExpr {
                kind: other,
                ty,
                span,
            },
        }
    }

    pub(super) fn bind_mut_tmp(&mut self, expr: HirExpr, out: &mut Vec<HirStmt>) -> HirExpr {
        let ty = expr.ty;
        let span = expr.span;
        let lid = LocalId(self.locals.len() as u32);
        self.locals.push(HirLocal {
            id: lid,
            name: format!("__arval_{}", lid.0),
            ty,
            is_mut: true,
            is_param: false,
            is_super: false,
            span,
        });
        out.push(HirStmt::Let {
            pat: Box::new(HirPat {
                kind: HirPatKind::Binding {
                    local: lid,
                    by_ref: false,
                    subpat: None,
                },
                ty,
                span,
            }),
            init: Some(Box::new(expr)),
            span,
        });
        HirExpr {
            kind: HirExprKind::Local(lid),
            ty,
            span,
        }
    }
}

pub(super) fn pat_has_by_ref_binding(pat: &HirPat) -> bool {
    match &pat.kind {
        HirPatKind::Binding { by_ref, subpat, .. } => {
            *by_ref || subpat.as_deref().is_some_and(pat_has_by_ref_binding)
        }
        HirPatKind::EnumVariant(ev) => ev.fields.iter().any(|(_, p)| pat_has_by_ref_binding(p)),
        HirPatKind::Struct { fields } => fields.iter().any(|(_, p)| pat_has_by_ref_binding(p)),
        HirPatKind::Tuple { elems } | HirPatKind::Array { elems } => {
            elems.iter().any(|(_, p)| pat_has_by_ref_binding(p))
        }
        HirPatKind::Slice(sp) => {
            sp.rest_binding.is_some()
                || sp.prefix.iter().any(pat_has_by_ref_binding)
                || sp.suffix.iter().any(pat_has_by_ref_binding)
        }
        HirPatKind::Deref(inner) => pat_has_by_ref_binding(inner),
        HirPatKind::Or(alts) => alts.iter().any(pat_has_by_ref_binding),
        _ => false,
    }
}

pub(super) fn expr_may_extend_temps(types: &TypeTable, e: &HirExpr) -> bool {
    match &e.kind {
        HirExprKind::Unary {
            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
            ..
        } => true,
        HirExprKind::Cast { expr }
        | HirExprKind::UnsizeToDyn { expr, .. }
        | HirExprKind::DynUpcast { expr, .. }
        | HirExprKind::ArrayToSlice {
            array_ptr: expr, ..
        } => expr_may_extend_temps(types, expr),
        HirExprKind::StructInit { fields } => {
            fields.iter().any(|(_, f)| expr_may_extend_temps(types, f))
        }
        HirExprKind::EnumInit(ei) => ei
            .fields
            .iter()
            .any(|(_, f)| expr_may_extend_temps(types, f)),
        HirExprKind::TupleInit(es) | HirExprKind::ArrayInit(es) => {
            es.iter().any(|x| expr_may_extend_temps(types, x))
        }
        HirExprKind::ArrayRepeat { value, .. } => expr_may_extend_temps(types, value),
        HirExprKind::Block { block, .. } => block
            .tail
            .as_deref()
            .is_some_and(|t| expr_may_extend_temps(types, t)),
        HirExprKind::CallDirect { args, .. } if matches!(types.get(e.ty), TypeKind::Ref { .. }) => {
            args.first()
                .is_some_and(|a| expr_may_extend_temps(types, a))
        }
        _ => false,
    }
}

pub(super) fn let_init_may_extend_temps(types: &TypeTable, pat: &HirPat, init: &HirExpr) -> bool {
    pat_has_by_ref_binding(pat) || expr_may_extend_temps(types, init)
}

pub(super) fn is_let_chain_arms(arms: &[HirMatchArm]) -> bool {
    arms.len() == 2
        && arms[0].guard.is_none()
        && arms[1].guard.is_none()
        && matches!(arms[0].body.kind, HirExprKind::BoolLit(true))
        && matches!(arms[1].body.kind, HirExprKind::BoolLit(false))
}

pub(super) fn is_let_else_arms(arms: &[HirMatchArm], span: Span) -> bool {
    arms.len() == 2
        && matches!(arms[0].body.kind, HirExprKind::Unit)
        && arms[0].body.span == span
        && arms[0].guard.is_none()
        && arms[1].guard.is_none()
        && matches!(arms[1].pat.kind, HirPatKind::Wildcard)
        && arms[1].body.ty == TY_NEVER
}

pub(super) fn is_hir_let_chain_match(e: &HirExpr) -> bool {
    matches!(&e.kind, HirExprKind::Match(m) if is_let_chain_arms(&m.arms))
}

pub(super) fn is_hir_let_else_match(e: &HirExpr) -> bool {
    matches!(&e.kind, HirExprKind::Match(m) if is_let_else_arms(&m.arms, e.span))
}

pub(super) fn is_hir_place(types: &TypeTable, e: &HirExpr) -> bool {
    match &e.kind {
        HirExprKind::Local(_) | HirExprKind::Global(_) | HirExprKind::ConstBytes(_) => true,
        HirExprKind::Unary {
            op: UnaryOp::Deref, ..
        } => true,
        HirExprKind::Field { base, .. } | HirExprKind::UnionField { base, .. } => {
            is_hir_place(types, base)
        }
        HirExprKind::Index { base, .. } => {
            matches!(
                types.get(base.ty),
                TypeKind::Ref { .. } | TypeKind::Ptr { .. }
            ) || is_hir_place(types, base)
        }
        _ => false,
    }
}

pub(super) fn block_has_await(b: &HirBlock) -> bool {
    b.stmts.iter().any(|s| match s {
        HirStmt::Let { init, .. } => init.as_deref().is_some_and(expr_has_await),
        HirStmt::Expr { expr: e, .. } => expr_has_await(e),
        HirStmt::StorageDead { .. } => false,
    }) || b.tail.as_deref().is_some_and(expr_has_await)
}

pub(crate) fn expr_has_await(e: &HirExpr) -> bool {
    match &e.kind {
        HirExprKind::Await(_) => true,
        HirExprKind::Block { block: b, .. } | HirExprKind::Loop { body: b, .. } => {
            block_has_await(b)
        }
        HirExprKind::If {
            cond,
            then_blk,
            else_expr,
        } => {
            expr_has_await(cond)
                || block_has_await(then_blk)
                || else_expr.as_deref().is_some_and(expr_has_await)
        }
        HirExprKind::Match(m) => {
            expr_has_await(&m.scrutinee)
                || m.arms.iter().any(|a| {
                    a.guard.as_ref().is_some_and(expr_has_await) || expr_has_await(&a.body)
                })
        }
        HirExprKind::InlineAsm(asm) => {
            asm.operands.iter().any(|op| match op {
                HirAsmOperand::In { expr, .. } => expr_has_await(expr),
                HirAsmOperand::Out { place, .. } => place.as_ref().is_some_and(expr_has_await),
                HirAsmOperand::InOut {
                    in_expr, out_place, ..
                } => expr_has_await(in_expr) || out_place.as_ref().is_some_and(expr_has_await),
            }) || asm.labels.iter().any(block_has_await)
        }
        HirExprKind::Break { value, .. } | HirExprKind::Return { value } => {
            value.as_deref().is_some_and(expr_has_await)
        }
        HirExprKind::Unary { expr, .. }
        | HirExprKind::Cast { expr }
        | HirExprKind::UnionInit { value: expr, .. }
        | HirExprKind::Field { base: expr, .. }
        | HirExprKind::UnionField { base: expr, .. }
        | HirExprKind::ArrayRepeat { value: expr, .. }
        | HirExprKind::ArrayToSlice {
            array_ptr: expr, ..
        }
        | HirExprKind::UnsizeToDyn { expr, .. }
        | HirExprKind::DynUpcast { expr, .. }
        | HirExprKind::Transmute(expr)
        | HirExprKind::DropBoxDyn { ptr: expr, .. }
        | HirExprKind::SliceLen(expr)
        | HirExprKind::SlicePtr(expr) => expr_has_await(expr),
        HirExprKind::Binary { lhs, rhs, .. }
        | HirExprKind::Assign { lhs, rhs }
        | HirExprKind::CompoundAssign { lhs, rhs, .. }
        | HirExprKind::Index {
            base: lhs,
            index: rhs,
        }
        | HirExprKind::MakeSlice { ptr: lhs, len: rhs }
        | HirExprKind::PtrWrite {
            dst: lhs, val: rhs, ..
        } => expr_has_await(lhs) || expr_has_await(rhs),
        HirExprKind::AssertEq(ae) => expr_has_await(&ae.lhs) || expr_has_await(&ae.rhs),
        HirExprKind::BuiltinInt { lhs, rhs, .. } | HirExprKind::BuiltinFloat { lhs, rhs, .. } => {
            expr_has_await(lhs) || rhs.as_deref().is_some_and(expr_has_await)
        }
        HirExprKind::Slice {
            base, start, end, ..
        } => {
            expr_has_await(base)
                || start.as_deref().is_some_and(expr_has_await)
                || end.as_deref().is_some_and(expr_has_await)
        }
        HirExprKind::CallDirect { args, .. }
        | HirExprKind::CallExtern { args, .. }
        | HirExprKind::TupleInit(args)
        | HirExprKind::ArrayInit(args) => args.iter().any(expr_has_await),
        HirExprKind::FormatPrint(fp) => fp.args.iter().any(expr_has_await),
        HirExprKind::Panic(p) => p.args.iter().any(expr_has_await),
        HirExprKind::CallIndirect(ci) => {
            expr_has_await(&ci.callee) || ci.args.iter().any(expr_has_await)
        }
        HirExprKind::DynMethodCall(dmc) => {
            expr_has_await(&dmc.receiver) || dmc.args.iter().any(expr_has_await)
        }
        HirExprKind::StructInit { fields } => fields.iter().any(|(_, e)| expr_has_await(e)),
        HirExprKind::EnumInit(ei) => ei.fields.iter().any(|(_, e)| expr_has_await(e)),
        HirExprKind::AtomicOp(ao) => {
            ao.ptr.as_deref().is_some_and(expr_has_await)
                || ao.val.as_deref().is_some_and(expr_has_await)
                || ao.val2.as_deref().is_some_and(expr_has_await)
        }
        _ => false,
    }
}

pub(super) fn refresh_block_field_offsets(b: &mut HirBlock, types: &TypeTable) {
    for st in &mut b.stmts {
        match st {
            HirStmt::Let { init, .. } => {
                if let Some(e) = init {
                    refresh_expr_field_offsets(e, types);
                }
            }
            HirStmt::Expr { expr, .. } => refresh_expr_field_offsets(expr, types),
            HirStmt::StorageDead { .. } => {}
        }
    }
    if let Some(t) = &mut b.tail {
        refresh_expr_field_offsets(t, types);
    }
}

pub(super) fn refresh_expr_field_offsets(e: &mut HirExpr, types: &TypeTable) {
    match &mut e.kind {
        HirExprKind::Field {
            base,
            field_idx,
            offset,
            ..
        } => {
            refresh_expr_field_offsets(base, types);
            match types.get(base.ty) {
                TypeKind::Struct(st) => {
                    if let Some(fi) = st.fields.get(*field_idx) {
                        *offset = fi.offset;
                    }
                }
                TypeKind::Tuple(tt) => {
                    if let Some(&off) = tt.offsets.get(*field_idx) {
                        *offset = off;
                    }
                }
                _ => {}
            }
        }
        HirExprKind::Block { block, .. } | HirExprKind::Loop { body: block, .. } => {
            refresh_block_field_offsets(block, types);
        }
        HirExprKind::If {
            cond,
            then_blk,
            else_expr,
        } => {
            refresh_expr_field_offsets(cond, types);
            refresh_block_field_offsets(then_blk, types);
            if let Some(ee) = else_expr {
                refresh_expr_field_offsets(ee, types);
            }
        }
        HirExprKind::Match(m) => {
            refresh_expr_field_offsets(&mut m.scrutinee, types);
            for a in &mut m.arms {
                if let Some(g) = &mut a.guard {
                    refresh_expr_field_offsets(g, types);
                }
                refresh_expr_field_offsets(&mut a.body, types);
            }
        }
        HirExprKind::Break { value, .. } | HirExprKind::Return { value } => {
            if let Some(v) = value {
                refresh_expr_field_offsets(v, types);
            }
        }
        HirExprKind::Unary { expr, .. }
        | HirExprKind::Cast { expr }
        | HirExprKind::UnionInit { value: expr, .. }
        | HirExprKind::UnionField { base: expr, .. }
        | HirExprKind::ArrayRepeat { value: expr, .. }
        | HirExprKind::ArrayToSlice {
            array_ptr: expr, ..
        }
        | HirExprKind::UnsizeToDyn { expr, .. }
        | HirExprKind::DynUpcast { expr, .. }
        | HirExprKind::Transmute(expr)
        | HirExprKind::DropBoxDyn { ptr: expr, .. }
        | HirExprKind::SliceLen(expr)
        | HirExprKind::SlicePtr(expr) => {
            refresh_expr_field_offsets(expr, types);
        }
        HirExprKind::Await(aw) => {
            refresh_expr_field_offsets(&mut aw.into_fut, types);
        }
        HirExprKind::Binary { lhs, rhs, .. }
        | HirExprKind::Assign { lhs, rhs }
        | HirExprKind::CompoundAssign { lhs, rhs, .. }
        | HirExprKind::Index {
            base: lhs,
            index: rhs,
        }
        | HirExprKind::MakeSlice { ptr: lhs, len: rhs }
        | HirExprKind::PtrWrite {
            dst: lhs, val: rhs, ..
        } => {
            refresh_expr_field_offsets(lhs, types);
            refresh_expr_field_offsets(rhs, types);
        }
        HirExprKind::AssertEq(ae) => {
            refresh_expr_field_offsets(&mut ae.lhs, types);
            refresh_expr_field_offsets(&mut ae.rhs, types);
        }
        HirExprKind::BuiltinInt { lhs, rhs, .. } | HirExprKind::BuiltinFloat { lhs, rhs, .. } => {
            refresh_expr_field_offsets(lhs, types);
            if let Some(r) = rhs {
                refresh_expr_field_offsets(r, types);
            }
        }
        HirExprKind::InlineAsm(asm) => {
            for op in &mut asm.operands {
                match op {
                    HirAsmOperand::In { expr, .. } => refresh_expr_field_offsets(expr, types),
                    HirAsmOperand::Out { place: Some(p), .. } => {
                        refresh_expr_field_offsets(p, types);
                    }
                    HirAsmOperand::Out { place: None, .. } => {}
                    HirAsmOperand::InOut {
                        in_expr, out_place, ..
                    } => {
                        refresh_expr_field_offsets(in_expr, types);
                        if let Some(p) = out_place {
                            refresh_expr_field_offsets(p, types);
                        }
                    }
                }
            }
            for blk in &mut asm.labels {
                refresh_block_field_offsets(blk, types);
            }
        }
        HirExprKind::Slice {
            base, start, end, ..
        } => {
            refresh_expr_field_offsets(base, types);
            if let Some(s) = start {
                refresh_expr_field_offsets(s, types);
            }
            if let Some(en) = end {
                refresh_expr_field_offsets(en, types);
            }
        }
        HirExprKind::CallDirect { args, .. }
        | HirExprKind::CallExtern { args, .. }
        | HirExprKind::TupleInit(args)
        | HirExprKind::ArrayInit(args) => {
            for a in args {
                refresh_expr_field_offsets(a, types);
            }
        }
        HirExprKind::FormatPrint(fp) => {
            for a in &mut fp.args {
                refresh_expr_field_offsets(a, types);
            }
        }
        HirExprKind::Panic(p) => {
            for a in &mut p.args {
                refresh_expr_field_offsets(a, types);
            }
        }
        HirExprKind::CallIndirect(ci) => {
            refresh_expr_field_offsets(&mut ci.callee, types);
            for a in &mut ci.args {
                refresh_expr_field_offsets(a, types);
            }
        }
        HirExprKind::DynMethodCall(dmc) => {
            refresh_expr_field_offsets(&mut dmc.receiver, types);
            for a in &mut dmc.args {
                refresh_expr_field_offsets(a, types);
            }
        }
        HirExprKind::StructInit { fields } => {
            for (_, f) in fields {
                refresh_expr_field_offsets(f, types);
            }
        }
        HirExprKind::EnumInit(ei) => {
            for (_, f) in &mut ei.fields {
                refresh_expr_field_offsets(f, types);
            }
        }
        HirExprKind::AtomicOp(ao) => {
            if let Some(p) = &mut ao.ptr {
                refresh_expr_field_offsets(p, types);
            }
            if let Some(v) = &mut ao.val {
                refresh_expr_field_offsets(v, types);
            }
            if let Some(v2) = &mut ao.val2 {
                refresh_expr_field_offsets(v2, types);
            }
        }
        _ => {}
    }
}

/// Determine which body locals of a lowered async coroutine must live inside the
/// heap/pinned `State` struct vs remaining ordinary stack locals of `poll`.
///
/// A local stays on `poll`'s stack unless it is:
/// - a captured variable / async fn parameter,
/// - referenced in more than one await epoch (including across loop back-edges),
/// - address-taken (`&x`, `&mut x`, slice, or `by_ref` pattern) in a coroutine
///   that has at least one `.await`, or
/// - a drop-flag local belonging to another local kept in `State`.
pub(super) fn compute_async_state_locals(
    hfn: &HirFn,
    meta: &HirAsyncMeta,
    cancel_drops: Option<&BTreeMap<LocalId, LocalDropInfo>>,
) -> Vec<bool> {
    let n = hfn.locals.len();
    let mut in_state = vec![false; n];
    for &(lid, _) in &meta.capture_locals {
        if let Some(slot) = in_state.get_mut(lid.0 as usize) {
            *slot = true;
        }
    }
    if !meta.await_points.is_empty() {
        struct StateScan {
            epoch: u32,
            /// `None` = unseen, `Some(Some(e))` = single epoch `e`, `Some(None)` = multiple epochs.
            seen: Vec<Option<Option<u32>>>,
            addr_taken: Vec<bool>,
        }
        impl StateScan {
            fn touch(&mut self, lid: LocalId) {
                let idx = lid.0 as usize;
                if idx >= self.seen.len() {
                    return;
                }
                match self.seen[idx] {
                    None => self.seen[idx] = Some(Some(self.epoch)),
                    Some(Some(e)) if e == self.epoch => {}
                    _ => self.seen[idx] = Some(None),
                }
            }

            fn mark_root_addr_taken(&mut self, expr: &HirExpr) {
                let mut cur = expr;
                loop {
                    match &cur.kind {
                        HirExprKind::Local(lid) => {
                            if let Some(slot) = self.addr_taken.get_mut(lid.0 as usize) {
                                *slot = true;
                            }
                            return;
                        }
                        HirExprKind::Field { base, .. }
                        | HirExprKind::UnionField { base, .. }
                        | HirExprKind::Index { base, .. }
                        | HirExprKind::Slice { base, .. } => {
                            cur = base;
                        }
                        _ => return,
                    }
                }
            }

            fn pat_has_by_ref(pat: &HirPat) -> bool {
                match &pat.kind {
                    HirPatKind::Binding { by_ref, subpat, .. } => {
                        *by_ref || subpat.as_deref().is_some_and(Self::pat_has_by_ref)
                    }
                    HirPatKind::EnumVariant(ev) => {
                        ev.fields.iter().any(|(_, p)| Self::pat_has_by_ref(p))
                    }
                    HirPatKind::Struct { fields } => {
                        fields.iter().any(|(_, p)| Self::pat_has_by_ref(p))
                    }
                    HirPatKind::Tuple { elems } | HirPatKind::Array { elems } => {
                        elems.iter().any(|(_, p)| Self::pat_has_by_ref(p))
                    }
                    HirPatKind::Slice(sp) => {
                        sp.rest_binding.is_some()
                            || sp.prefix.iter().any(Self::pat_has_by_ref)
                            || sp.suffix.iter().any(Self::pat_has_by_ref)
                    }
                    HirPatKind::Deref(inner) => Self::pat_has_by_ref(inner),
                    HirPatKind::Or(alts) => alts.iter().any(Self::pat_has_by_ref),
                    HirPatKind::Wildcard
                    | HirPatKind::IntLit(_)
                    | HirPatKind::FloatLit(_)
                    | HirPatKind::BoolLit(_)
                    | HirPatKind::StrLit(_)
                    | HirPatKind::ByteStrLit(_)
                    | HirPatKind::IntRange(_)
                    | HirPatKind::FloatRange { .. } => false,
                }
            }

            fn visit_pat(&mut self, pat: &HirPat) {
                match &pat.kind {
                    HirPatKind::Binding { local, subpat, .. } => {
                        self.touch(*local);
                        if let Some(sp) = subpat {
                            self.visit_pat(sp);
                        }
                    }
                    HirPatKind::EnumVariant(ev) => {
                        for (_, p) in &ev.fields {
                            self.visit_pat(p);
                        }
                    }
                    HirPatKind::Struct { fields } => {
                        for (_, p) in fields {
                            self.visit_pat(p);
                        }
                    }
                    HirPatKind::Tuple { elems } | HirPatKind::Array { elems } => {
                        for (_, p) in elems {
                            self.visit_pat(p);
                        }
                    }
                    HirPatKind::Slice(sp) => {
                        for p in &sp.prefix {
                            self.visit_pat(p);
                        }
                        if let Some(rb) = sp.rest_binding {
                            self.touch(rb);
                        }
                        for p in &sp.suffix {
                            self.visit_pat(p);
                        }
                    }
                    HirPatKind::Deref(inner) => self.visit_pat(inner),
                    HirPatKind::Or(alts) => {
                        for p in alts {
                            self.visit_pat(p);
                        }
                    }
                    HirPatKind::Wildcard
                    | HirPatKind::IntLit(_)
                    | HirPatKind::FloatLit(_)
                    | HirPatKind::BoolLit(_)
                    | HirPatKind::StrLit(_)
                    | HirPatKind::ByteStrLit(_)
                    | HirPatKind::IntRange(_)
                    | HirPatKind::FloatRange { .. } => {}
                }
            }

            fn block_has_await(blk: &HirBlock) -> bool {
                blk.stmts.iter().any(Self::stmt_has_await)
                    || blk.tail.as_deref().is_some_and(Self::expr_has_await)
            }

            fn stmt_has_await(st: &HirStmt) -> bool {
                match st {
                    HirStmt::Let { init, .. } => init.as_deref().is_some_and(Self::expr_has_await),
                    HirStmt::Expr { expr, .. } => Self::expr_has_await(expr),
                    HirStmt::StorageDead { .. } => false,
                }
            }

            fn expr_has_await(e: &HirExpr) -> bool {
                match &e.kind {
                    HirExprKind::Await(_) => true,
                    HirExprKind::Block { block, .. } | HirExprKind::Loop { body: block, .. } => {
                        Self::block_has_await(block)
                    }
                    HirExprKind::If {
                        cond,
                        then_blk,
                        else_expr,
                    } => {
                        Self::expr_has_await(cond)
                            || Self::block_has_await(then_blk)
                            || else_expr.as_deref().is_some_and(Self::expr_has_await)
                    }
                    HirExprKind::Match(m) => {
                        Self::expr_has_await(&m.scrutinee)
                            || m.arms.iter().any(|a| {
                                a.guard.as_ref().is_some_and(Self::expr_has_await)
                                    || Self::expr_has_await(&a.body)
                            })
                    }
                    HirExprKind::Break { value, .. } | HirExprKind::Return { value } => {
                        value.as_deref().is_some_and(Self::expr_has_await)
                    }
                    HirExprKind::Unary { expr, .. }
                    | HirExprKind::Cast { expr }
                    | HirExprKind::UnsizeToDyn { expr, .. }
                    | HirExprKind::DynUpcast { expr, .. }
                    | HirExprKind::Transmute(expr)
                    | HirExprKind::UnionInit { value: expr, .. }
                    | HirExprKind::ArrayRepeat { value: expr, .. }
                    | HirExprKind::Field { base: expr, .. }
                    | HirExprKind::UnionField { base: expr, .. }
                    | HirExprKind::ArrayToSlice {
                        array_ptr: expr, ..
                    }
                    | HirExprKind::DropBoxDyn { ptr: expr, .. }
                    | HirExprKind::SliceLen(expr)
                    | HirExprKind::SlicePtr(expr) => Self::expr_has_await(expr),
                    HirExprKind::Binary { lhs, rhs, .. }
                    | HirExprKind::Assign { lhs, rhs }
                    | HirExprKind::CompoundAssign { lhs, rhs, .. }
                    | HirExprKind::Index {
                        base: lhs,
                        index: rhs,
                    }
                    | HirExprKind::MakeSlice { ptr: lhs, len: rhs }
                    | HirExprKind::PtrWrite {
                        dst: lhs, val: rhs, ..
                    } => Self::expr_has_await(lhs) || Self::expr_has_await(rhs),
                    HirExprKind::AssertEq(ae) => {
                        Self::expr_has_await(&ae.lhs) || Self::expr_has_await(&ae.rhs)
                    }
                    HirExprKind::CallDirect { args, .. }
                    | HirExprKind::CallExtern { args, .. }
                    | HirExprKind::TupleInit(args)
                    | HirExprKind::ArrayInit(args) => args.iter().any(Self::expr_has_await),
                    HirExprKind::FormatPrint(fp) => fp.args.iter().any(Self::expr_has_await),
                    HirExprKind::Panic(p) => p.args.iter().any(Self::expr_has_await),
                    HirExprKind::CallIndirect(ci) => {
                        Self::expr_has_await(&ci.callee) || ci.args.iter().any(Self::expr_has_await)
                    }
                    HirExprKind::DynMethodCall(dmc) => {
                        Self::expr_has_await(&dmc.receiver)
                            || dmc.args.iter().any(Self::expr_has_await)
                    }
                    HirExprKind::StructInit { fields } => {
                        fields.iter().any(|(_, f)| Self::expr_has_await(f))
                    }
                    HirExprKind::EnumInit(ei) => {
                        ei.fields.iter().any(|(_, f)| Self::expr_has_await(f))
                    }
                    HirExprKind::Slice {
                        base, start, end, ..
                    } => {
                        Self::expr_has_await(base)
                            || start.as_deref().is_some_and(Self::expr_has_await)
                            || end.as_deref().is_some_and(Self::expr_has_await)
                    }
                    HirExprKind::AtomicOp(ao) => {
                        ao.ptr.as_deref().is_some_and(Self::expr_has_await)
                            || ao.val.as_deref().is_some_and(Self::expr_has_await)
                            || ao.val2.as_deref().is_some_and(Self::expr_has_await)
                    }
                    HirExprKind::BuiltinInt { lhs, rhs, .. }
                    | HirExprKind::BuiltinFloat { lhs, rhs, .. } => {
                        Self::expr_has_await(lhs)
                            || rhs.as_deref().is_some_and(Self::expr_has_await)
                    }
                    HirExprKind::InlineAsm(asm) => {
                        asm.operands.iter().any(|op| match op {
                            HirAsmOperand::In { expr, .. } => Self::expr_has_await(expr),
                            HirAsmOperand::Out { place, .. } => {
                                place.as_ref().is_some_and(Self::expr_has_await)
                            }
                            HirAsmOperand::InOut {
                                in_expr, out_place, ..
                            } => {
                                Self::expr_has_await(in_expr)
                                    || out_place.as_ref().is_some_and(Self::expr_has_await)
                            }
                        }) || asm.labels.iter().any(Self::block_has_await)
                    }
                    HirExprKind::Unit
                    | HirExprKind::IntLit(_)
                    | HirExprKind::FloatLit(_)
                    | HirExprKind::BoolLit(_)
                    | HirExprKind::CharLit(_)
                    | HirExprKind::CallerLocation
                    | HirExprKind::SizeOf(_)
                    | HirExprKind::AlignOf(_)
                    | HirExprKind::StrLit(_)
                    | HirExprKind::ByteStrLit(_)
                    | HirExprKind::Local(_)
                    | HirExprKind::Global(_)
                    | HirExprKind::FnRef(_)
                    | HirExprKind::ExternFnRef(_)
                    | HirExprKind::ConstBytes(_)
                    | HirExprKind::Continue { .. }
                    | HirExprKind::NakedAsm(_) => false,
                }
            }

            fn visit_block(&mut self, blk: &HirBlock) {
                for st in &blk.stmts {
                    match st {
                        HirStmt::Let { pat, init, .. } => {
                            if let Some(ie) = init {
                                if Self::pat_has_by_ref(pat) {
                                    self.mark_root_addr_taken(ie);
                                }
                                self.visit_expr(ie);
                            }
                            self.visit_pat(pat);
                        }
                        HirStmt::Expr { expr, .. } => self.visit_expr(expr),
                        HirStmt::StorageDead { .. } => {}
                    }
                }
                if let Some(t) = blk.tail.as_deref() {
                    self.visit_expr(t);
                }
            }

            fn visit_expr(&mut self, e: &HirExpr) {
                match &e.kind {
                    HirExprKind::Local(lid) => self.touch(*lid),
                    HirExprKind::Await(aw) => {
                        self.visit_expr(&aw.into_fut);
                        self.epoch = self.epoch.wrapping_add(1);
                    }
                    HirExprKind::Block { block, .. } => self.visit_block(block),
                    HirExprKind::Loop { body, .. } => {
                        let has_aw = Self::block_has_await(body);
                        self.visit_block(body);
                        if has_aw {
                            self.visit_block(body);
                        }
                    }
                    HirExprKind::If {
                        cond,
                        then_blk,
                        else_expr,
                    } => {
                        self.visit_expr(cond);
                        self.visit_block(then_blk);
                        if let Some(ee) = else_expr {
                            self.visit_expr(ee);
                        }
                    }
                    HirExprKind::Match(m) => {
                        if m.arms.iter().any(|a| Self::pat_has_by_ref(&a.pat)) {
                            self.mark_root_addr_taken(&m.scrutinee);
                        }
                        self.visit_expr(&m.scrutinee);
                        for arm in &m.arms {
                            self.visit_pat(&arm.pat);
                            if let Some(g) = &arm.guard {
                                self.visit_expr(g);
                            }
                            self.visit_expr(&arm.body);
                        }
                    }
                    HirExprKind::Break { value, .. } | HirExprKind::Return { value } => {
                        if let Some(v) = value {
                            self.visit_expr(v);
                        }
                    }
                    HirExprKind::Unary { op, expr } => {
                        if matches!(op, UnaryOp::AddrOf | UnaryOp::AddrOfMut) {
                            self.mark_root_addr_taken(expr);
                        }
                        self.visit_expr(expr);
                    }
                    HirExprKind::Cast { expr }
                    | HirExprKind::UnsizeToDyn { expr, .. }
                    | HirExprKind::DynUpcast { expr, .. }
                    | HirExprKind::Transmute(expr)
                    | HirExprKind::UnionInit { value: expr, .. }
                    | HirExprKind::ArrayRepeat { value: expr, .. }
                    | HirExprKind::Field { base: expr, .. }
                    | HirExprKind::UnionField { base: expr, .. }
                    | HirExprKind::DropBoxDyn { ptr: expr, .. }
                    | HirExprKind::SliceLen(expr)
                    | HirExprKind::SlicePtr(expr) => self.visit_expr(expr),
                    HirExprKind::ArrayToSlice { array_ptr, .. } => {
                        self.mark_root_addr_taken(array_ptr);
                        self.visit_expr(array_ptr);
                    }
                    HirExprKind::Binary { lhs, rhs, .. }
                    | HirExprKind::Assign { lhs, rhs }
                    | HirExprKind::CompoundAssign { lhs, rhs, .. }
                    | HirExprKind::Index {
                        base: lhs,
                        index: rhs,
                    }
                    | HirExprKind::MakeSlice { ptr: lhs, len: rhs }
                    | HirExprKind::PtrWrite {
                        dst: lhs, val: rhs, ..
                    } => {
                        self.visit_expr(lhs);
                        self.visit_expr(rhs);
                    }
                    HirExprKind::AssertEq(ae) => {
                        self.visit_expr(&ae.lhs);
                        self.visit_expr(&ae.rhs);
                    }
                    HirExprKind::CallDirect { args, .. }
                    | HirExprKind::CallExtern { args, .. }
                    | HirExprKind::TupleInit(args)
                    | HirExprKind::ArrayInit(args) => {
                        for a in args {
                            self.visit_expr(a);
                        }
                    }
                    HirExprKind::FormatPrint(fp) => {
                        for a in &fp.args {
                            self.visit_expr(a);
                        }
                    }
                    HirExprKind::Panic(p) => {
                        for a in &p.args {
                            self.visit_expr(a);
                        }
                    }
                    HirExprKind::CallIndirect(ci) => {
                        self.visit_expr(&ci.callee);
                        for a in &ci.args {
                            self.visit_expr(a);
                        }
                    }
                    HirExprKind::DynMethodCall(dmc) => {
                        self.visit_expr(&dmc.receiver);
                        for a in &dmc.args {
                            self.visit_expr(a);
                        }
                    }
                    HirExprKind::StructInit { fields } => {
                        for (_, f) in fields {
                            self.visit_expr(f);
                        }
                    }
                    HirExprKind::EnumInit(ei) => {
                        for (_, f) in &ei.fields {
                            self.visit_expr(f);
                        }
                    }
                    HirExprKind::Slice {
                        base, start, end, ..
                    } => {
                        self.mark_root_addr_taken(base);
                        self.visit_expr(base);
                        if let Some(s) = start {
                            self.visit_expr(s);
                        }
                        if let Some(en) = end {
                            self.visit_expr(en);
                        }
                    }
                    HirExprKind::AtomicOp(ao) => {
                        if let Some(p) = &ao.ptr {
                            self.visit_expr(p);
                        }
                        if let Some(v) = &ao.val {
                            self.visit_expr(v);
                        }
                        if let Some(v2) = &ao.val2 {
                            self.visit_expr(v2);
                        }
                    }
                    HirExprKind::BuiltinInt { lhs, rhs, .. }
                    | HirExprKind::BuiltinFloat { lhs, rhs, .. } => {
                        self.visit_expr(lhs);
                        if let Some(r) = rhs {
                            self.visit_expr(r);
                        }
                    }
                    HirExprKind::InlineAsm(asm) => {
                        for op in &asm.operands {
                            match op {
                                HirAsmOperand::In { expr, .. } => self.visit_expr(expr),
                                HirAsmOperand::Out { place, .. } => {
                                    if let Some(p) = place {
                                        self.visit_expr(p);
                                    }
                                }
                                HirAsmOperand::InOut {
                                    in_expr, out_place, ..
                                } => {
                                    self.visit_expr(in_expr);
                                    if let Some(p) = out_place {
                                        self.visit_expr(p);
                                    }
                                }
                            }
                        }
                        for blk in &asm.labels {
                            self.visit_block(blk);
                        }
                    }
                    HirExprKind::Unit
                    | HirExprKind::IntLit(_)
                    | HirExprKind::FloatLit(_)
                    | HirExprKind::BoolLit(_)
                    | HirExprKind::CharLit(_)
                    | HirExprKind::CallerLocation
                    | HirExprKind::SizeOf(_)
                    | HirExprKind::AlignOf(_)
                    | HirExprKind::StrLit(_)
                    | HirExprKind::ByteStrLit(_)
                    | HirExprKind::Global(_)
                    | HirExprKind::FnRef(_)
                    | HirExprKind::ExternFnRef(_)
                    | HirExprKind::ConstBytes(_)
                    | HirExprKind::Continue { .. }
                    | HirExprKind::NakedAsm(_) => {}
                }
            }
        }

        let mut scan = StateScan {
            epoch: 0,
            seen: vec![None; n],
            addr_taken: vec![false; n],
        };
        scan.visit_block(&hfn.body);
        for i in 0..n {
            if matches!(scan.seen[i], Some(None)) || scan.addr_taken[i] {
                in_state[i] = true;
            }
        }
    }

    if let Some(cd) = cancel_drops {
        for i in 0..n {
            if !in_state[i] {
                continue;
            }
            match cd.get(&LocalId(i as u32)) {
                Some(LocalDropInfo::Whole { flag, .. }) => {
                    if let Some(slot) = in_state.get_mut(flag.0 as usize) {
                        *slot = true;
                    }
                }
                Some(LocalDropInfo::Fields { fields, .. }) => {
                    for fslot in fields {
                        if let Some(slot) = in_state.get_mut(fslot.flag.0 as usize) {
                            *slot = true;
                        }
                    }
                }
                None => {}
            }
        }
    }

    in_state
}
