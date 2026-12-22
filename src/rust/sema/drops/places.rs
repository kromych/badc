//! Place, borrow, assignment, and match drop elaboration alongside partial-move
//! and pattern-binding drop analysis.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec;
use alloc::vec::Vec;

use super::elaborate::{
    DropElaborator, DropScope, LocalDropInfo, PathKey, ScopeKind, build_place_expr,
    path_starts_with,
};
use crate::rust::ast::UnaryOp;
use crate::rust::diag::RustError;
use crate::rust::hir::*;
use crate::rust::sema::Sema;
use crate::rust::span::Span;
use crate::rust::types::*;

impl<'a> DropElaborator<'a> {
    pub(super) fn elaborate_borrowed_macro_arg(
        &mut self,
        arg: HirExpr,
    ) -> Result<HirExpr, RustError> {
        let span = arg.span;
        if self.is_hir_place_expr(&arg) {
            return self.elaborate_place_subexprs(arg);
        }
        let ea = self.elaborate_expr(arg, None)?;
        if self.sema.type_needs_drop(ea.ty) {
            let tscope = self.current_temp_scope();
            let tmp = self.register_temp_local(ea.ty, false, tscope, span)?;
            let aty = ea.ty;
            let mut stmts = vec![HirStmt::Let {
                pat: Box::new(HirPat {
                    kind: HirPatKind::Binding {
                        local: tmp,
                        by_ref: false,
                        subpat: None,
                    },
                    ty: aty,
                    span,
                }),
                init: Some(Box::new(ea)),
                span,
            }];
            stmts.extend(self.set_local_live_stmts(tmp, true, span));
            return Ok(HirExpr {
                kind: HirExprKind::Block {
                    label_id: None,
                    block: Box::new(HirBlock {
                        stmts,
                        tail: Some(Box::new(HirExpr {
                            kind: HirExprKind::Local(tmp),
                            ty: aty,
                            span,
                        })),
                        ty: aty,
                        span,
                    }),
                },
                ty: aty,
                span,
            });
        }
        Ok(ea)
    }

    pub(super) fn elaborate_addr_of(
        &mut self,
        op: UnaryOp,
        inner: HirExpr,
        ref_ty: TypeId,
        extend_scope: Option<usize>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        // Place borrow (`&x`, `&x.f`, `&arr[i]`, `&*p`): never moves `x`.
        if self.is_hir_place_expr(&inner) {
            let pe = self.elaborate_place_subexprs_ext(inner, extend_scope)?;
            return Ok(HirExpr {
                kind: HirExprKind::Unary {
                    op,
                    expr: Box::new(pe),
                },
                ty: ref_ty,
                span,
            });
        }
        // Nested `&(&rvalue)`: keep `extend_scope` alive for the inner `&`.
        if matches!(
            inner.kind,
            HirExprKind::Unary {
                op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                ..
            }
        ) {
            let ei = self.elaborate_expr(inner, extend_scope)?;
            if self.hfn.async_meta.is_some() {
                let bty = ei.ty;
                let tmp = self.alloc_local(String::from("__arval"), bty, true, span);
                let stmts = vec![HirStmt::Let {
                    pat: Box::new(HirPat {
                        kind: HirPatKind::Binding {
                            local: tmp,
                            by_ref: false,
                            subpat: None,
                        },
                        ty: bty,
                        span,
                    }),
                    init: Some(Box::new(ei)),
                    span,
                }];
                return Ok(HirExpr {
                    kind: HirExprKind::Block {
                        label_id: None,
                        block: Box::new(HirBlock {
                            stmts,
                            tail: Some(Box::new(HirExpr {
                                kind: HirExprKind::Unary {
                                    op,
                                    expr: Box::new(HirExpr {
                                        kind: HirExprKind::Local(tmp),
                                        ty: bty,
                                        span,
                                    }),
                                },
                                ty: ref_ty,
                                span,
                            })),
                            ty: ref_ty,
                            span,
                        }),
                    },
                    ty: ref_ty,
                    span,
                });
            }
            return Ok(HirExpr {
                kind: HirExprKind::Unary {
                    op,
                    expr: Box::new(ei),
                },
                ty: ref_ty,
                span,
            });
        }
        // Peel any field/index projections around a non-place rvalue base:
        // e.g. `&((Box { f: add_flags(1) }).f)` or `&(([add_flags(1)])[0])`.
        enum Proj {
            Field {
                field_idx: usize,
                offset: u64,
                is_packed: bool,
                ty: TypeId,
                span: Span,
            },
            UnionField {
                field_idx: usize,
                ty: TypeId,
                span: Span,
            },
            Index {
                index: HirExpr,
                ty: TypeId,
                span: Span,
            },
            DerefBox {
                ptr_ty: TypeId,
                ptr_span: Span,
                ty: TypeId,
                span: Span,
            },
        }
        let mut projs = Vec::new();
        let mut cur = inner;
        loop {
            match cur.kind {
                HirExprKind::Field {
                    base,
                    field_idx,
                    offset,
                    is_packed,
                } => {
                    projs.push(Proj::Field {
                        field_idx,
                        offset,
                        is_packed,
                        ty: cur.ty,
                        span: cur.span,
                    });
                    cur = *base;
                }
                HirExprKind::UnionField { base, field_idx } => {
                    projs.push(Proj::UnionField {
                        field_idx,
                        ty: cur.ty,
                        span: cur.span,
                    });
                    cur = *base;
                }
                HirExprKind::Index { base, index } => {
                    let eidx = self.elaborate_expr(*index, None)?;
                    projs.push(Proj::Index {
                        index: eidx,
                        ty: cur.ty,
                        span: cur.span,
                    });
                    cur = *base;
                }
                HirExprKind::Unary {
                    op: UnaryOp::Deref,
                    expr: box_ptr,
                } if matches!(
                    &box_ptr.kind,
                    HirExprKind::Field { base, field_idx: 0, .. }
                        if self.sema.box_inner_ty(base.ty) == Some(cur.ty)
                            && !self.sema.types.is_unsized(cur.ty)
                ) =>
                {
                    let ptr_ty = box_ptr.ty;
                    let ptr_span = box_ptr.span;
                    let HirExprKind::Field { base, .. } = box_ptr.kind else {
                        unreachable!()
                    };
                    projs.push(Proj::DerefBox {
                        ptr_ty,
                        ptr_span,
                        ty: cur.ty,
                        span: cur.span,
                    });
                    cur = *base;
                }
                _ => break,
            }
        }
        let ebase = self.elaborate_expr(cur, extend_scope)?;
        let mut stmts = Vec::new();
        let mut place = if self.sema.type_needs_drop(ebase.ty) {
            let target = extend_scope.unwrap_or_else(|| self.current_temp_scope());
            let tmp = self.register_temp_local(ebase.ty, false, target, span)?;
            let bty = ebase.ty;
            stmts.push(HirStmt::Let {
                pat: Box::new(HirPat {
                    kind: HirPatKind::Binding {
                        local: tmp,
                        by_ref: false,
                        subpat: None,
                    },
                    ty: bty,
                    span,
                }),
                init: Some(Box::new(ebase)),
                span,
            });
            stmts.extend(self.set_local_live_stmts(tmp, true, span));
            HirExpr {
                kind: HirExprKind::Local(tmp),
                ty: bty,
                span,
            }
        } else if self.hfn.async_meta.is_some() {
            // Materialize non-drop rvalue borrows into a HirLocal in async fns so
            // `compute_async_state_locals` backs them in `State` rather than `poll`'s stack.
            let bty = ebase.ty;
            let tmp = self.alloc_local(String::from("__arval"), bty, true, span);
            stmts.push(HirStmt::Let {
                pat: Box::new(HirPat {
                    kind: HirPatKind::Binding {
                        local: tmp,
                        by_ref: false,
                        subpat: None,
                    },
                    ty: bty,
                    span,
                }),
                init: Some(Box::new(ebase)),
                span,
            });
            HirExpr {
                kind: HirExprKind::Local(tmp),
                ty: bty,
                span,
            }
        } else {
            ebase
        };
        for p in projs.into_iter().rev() {
            place = match p {
                Proj::Field {
                    field_idx,
                    offset,
                    is_packed,
                    ty: pty,
                    span: pspan,
                } => HirExpr {
                    kind: HirExprKind::Field {
                        base: Box::new(place),
                        field_idx,
                        offset,
                        is_packed,
                    },
                    ty: pty,
                    span: pspan,
                },
                Proj::UnionField {
                    field_idx,
                    ty: pty,
                    span: pspan,
                } => HirExpr {
                    kind: HirExprKind::UnionField {
                        base: Box::new(place),
                        field_idx,
                    },
                    ty: pty,
                    span: pspan,
                },
                Proj::Index {
                    index,
                    ty: pty,
                    span: pspan,
                } => HirExpr {
                    kind: HirExprKind::Index {
                        base: Box::new(place),
                        index: Box::new(index),
                    },
                    ty: pty,
                    span: pspan,
                },
                Proj::DerefBox {
                    ptr_ty,
                    ptr_span,
                    ty: pty,
                    span: pspan,
                } => HirExpr {
                    kind: HirExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: Box::new(HirExpr {
                            kind: HirExprKind::Field {
                                base: Box::new(place),
                                field_idx: 0,
                                offset: 0,
                                is_packed: false,
                            },
                            ty: ptr_ty,
                            span: ptr_span,
                        }),
                    },
                    ty: pty,
                    span: pspan,
                },
            };
        }
        let addr_expr = HirExpr {
            kind: HirExprKind::Unary {
                op,
                expr: Box::new(place),
            },
            ty: ref_ty,
            span,
        };
        if stmts.is_empty() {
            Ok(addr_expr)
        } else {
            Ok(HirExpr {
                kind: HirExprKind::Block {
                    label_id: None,
                    block: Box::new(HirBlock {
                        stmts,
                        tail: Some(Box::new(addr_expr)),
                        ty: ref_ty,
                        span,
                    }),
                },
                ty: ref_ty,
                span,
            })
        }
    }

    pub(super) fn elaborate_assign(
        &mut self,
        lhs: HirExpr,
        rhs: HirExpr,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let erhs = self.elaborate_expr(rhs, None)?;
        let lty = lhs.ty;
        if !self.sema.type_needs_drop(lty) || matches!(lhs.kind, HirExprKind::UnionField { .. }) {
            let elhs = self.elaborate_place_subexprs(lhs)?;
            return Ok(HirExpr {
                kind: HirExprKind::Assign {
                    lhs: Box::new(elhs),
                    rhs: Box::new(erhs),
                },
                ty: TY_UNIT,
                span,
            });
        }

        // Evaluate RHS first into a temp (moving any source local before dropping LHS).
        let rhs_tmp = self.alloc_local(String::from("__assign_rhs"), lty, false, span);
        let mut stmts = vec![HirStmt::Let {
            pat: Box::new(HirPat {
                kind: HirPatKind::Binding {
                    local: rhs_tmp,
                    by_ref: false,
                    subpat: None,
                },
                ty: lty,
                span,
            }),
            init: Some(Box::new(erhs)),
            span,
        }];

        // Case 1: direct assignment to a tracked local `x = rhs`.
        if let HirExprKind::Local(lid) = lhs.kind
            && self.drop_info.contains_key(&lid)
        {
            stmts.extend(self.emit_local_drop_stmts(lid, span));
            stmts.push(HirStmt::Expr {
                expr: HirExpr {
                    kind: HirExprKind::Assign {
                        lhs: Box::new(HirExpr {
                            kind: HirExprKind::Local(lid),
                            ty: lty,
                            span,
                        }),
                        rhs: Box::new(HirExpr {
                            kind: HirExprKind::Local(rhs_tmp),
                            ty: lty,
                            span,
                        }),
                    },
                    ty: TY_UNIT,
                    span,
                },
                span,
            });
            stmts.extend(self.set_local_live_stmts(lid, true, span));
            return Ok(HirExpr {
                kind: HirExprKind::Block {
                    label_id: None,
                    block: Box::new(HirBlock {
                        stmts,
                        tail: None,
                        ty: TY_UNIT,
                        span,
                    }),
                },
                ty: TY_UNIT,
                span,
            });
        }

        // Case 2: field/box-field assignment `s.f = rhs`, `s.a.b = rhs`, or `b.f = rhs` on a tracked local.
        if let Some((slid, path)) = extract_local_place_path(self.sema, &lhs)
            && let Some(info) = self.drop_info.get(&slid).cloned()
            && let Some(df) = self.sema.get_or_create_drop_glue(lty, span)?
        {
            match &info {
                LocalDropInfo::Whole { flag, .. } => {
                    let ref_ty = self.sema.types.intern_ref(true, lty);
                    let ptr_ty = self.sema.types.intern_ptr(true, lty);
                    let drop_call = HirStmt::Expr {
                        expr: HirExpr {
                            kind: HirExprKind::CallDirect {
                                callee: df,
                                args: vec![HirExpr {
                                    kind: HirExprKind::Cast {
                                        expr: Box::new(HirExpr {
                                            kind: HirExprKind::Unary {
                                                op: UnaryOp::AddrOfMut,
                                                expr: Box::new(lhs.clone()),
                                            },
                                            ty: ref_ty,
                                            span,
                                        }),
                                    },
                                    ty: ptr_ty,
                                    span,
                                }],
                            },
                            ty: TY_UNIT,
                            span,
                        },
                        span,
                    };
                    // Leave the whole-local flag untouched because `lhs` is overwritten next.
                    stmts.push(HirStmt::Expr {
                        expr: HirExpr {
                            kind: HirExprKind::If {
                                cond: Box::new(HirExpr {
                                    kind: HirExprKind::Local(*flag),
                                    ty: TY_BOOL,
                                    span,
                                }),
                                then_blk: Box::new(HirBlock {
                                    stmts: vec![drop_call],
                                    tail: None,
                                    ty: TY_UNIT,
                                    span,
                                }),
                                else_expr: None,
                            },
                            ty: TY_UNIT,
                            span,
                        },
                        span,
                    });
                }
                LocalDropInfo::Fields {
                    ty: root_ty,
                    fields,
                    box_frees,
                } => {
                    for f in fields {
                        if path_starts_with(&f.path, &path) {
                            let ref_ty = self.sema.types.intern_ref(true, f.ty);
                            let ptr_ty = self.sema.types.intern_ptr(true, f.ty);
                            let sub_place = build_place_expr(slid, *root_ty, &f.path, span);
                            let drop_call = HirStmt::Expr {
                                expr: HirExpr {
                                    kind: HirExprKind::CallDirect {
                                        callee: f.drop_fn,
                                        args: vec![HirExpr {
                                            kind: HirExprKind::Cast {
                                                expr: Box::new(HirExpr {
                                                    kind: HirExprKind::Unary {
                                                        op: UnaryOp::AddrOfMut,
                                                        expr: Box::new(sub_place),
                                                    },
                                                    ty: ref_ty,
                                                    span,
                                                }),
                                            },
                                            ty: ptr_ty,
                                            span,
                                        }],
                                    },
                                    ty: TY_UNIT,
                                    span,
                                },
                                span,
                            };
                            stmts.push(emit_guarded_drop(f.flag, drop_call, span));
                        }
                    }
                    for bf in box_frees {
                        if path_starts_with(&bf.path, &path)
                            && let Some(st) = self.emit_box_free_stmt(slid, *root_ty, bf, span)
                        {
                            stmts.push(st);
                        }
                    }
                }
            }
            stmts.push(HirStmt::Expr {
                expr: HirExpr {
                    kind: HirExprKind::Assign {
                        lhs: Box::new(lhs),
                        rhs: Box::new(HirExpr {
                            kind: HirExprKind::Local(rhs_tmp),
                            ty: lty,
                            span,
                        }),
                    },
                    ty: TY_UNIT,
                    span,
                },
                span,
            });
            stmts.extend(self.set_field_path_live_stmts(slid, &path, true, span));
            return Ok(HirExpr {
                kind: HirExprKind::Block {
                    label_id: None,
                    block: Box::new(HirBlock {
                        stmts,
                        tail: None,
                        ty: TY_UNIT,
                        span,
                    }),
                },
                ty: TY_UNIT,
                span,
            });
        }

        // Case 3: arbitrary place (`*p = rhs`, `arr[i] = rhs`, `GLOBAL = rhs`).
        let elhs = self.elaborate_place_subexprs(lhs)?;
        if let Some(df) = self.sema.get_or_create_drop_glue(lty, span)? {
            let ref_ty = self.sema.types.intern_ref(true, lty);
            let ptr_ty = self.sema.types.intern_ptr(true, lty);
            let plid = self.alloc_local(String::from("__assign_ptr"), ptr_ty, false, span);
            stmts.push(HirStmt::Let {
                pat: Box::new(HirPat {
                    kind: HirPatKind::Binding {
                        local: plid,
                        by_ref: false,
                        subpat: None,
                    },
                    ty: ptr_ty,
                    span,
                }),
                init: Some(Box::new(HirExpr {
                    kind: HirExprKind::Cast {
                        expr: Box::new(HirExpr {
                            kind: HirExprKind::Unary {
                                op: UnaryOp::AddrOfMut,
                                expr: Box::new(elhs),
                            },
                            ty: ref_ty,
                            span,
                        }),
                    },
                    ty: ptr_ty,
                    span,
                })),
                span,
            });
            stmts.push(HirStmt::Expr {
                expr: HirExpr {
                    kind: HirExprKind::CallDirect {
                        callee: df,
                        args: vec![HirExpr {
                            kind: HirExprKind::Local(plid),
                            ty: ptr_ty,
                            span,
                        }],
                    },
                    ty: TY_UNIT,
                    span,
                },
                span,
            });
            stmts.push(HirStmt::Expr {
                expr: HirExpr {
                    kind: HirExprKind::Assign {
                        lhs: Box::new(HirExpr {
                            kind: HirExprKind::Unary {
                                op: UnaryOp::Deref,
                                expr: Box::new(HirExpr {
                                    kind: HirExprKind::Local(plid),
                                    ty: ptr_ty,
                                    span,
                                }),
                            },
                            ty: lty,
                            span,
                        }),
                        rhs: Box::new(HirExpr {
                            kind: HirExprKind::Local(rhs_tmp),
                            ty: lty,
                            span,
                        }),
                    },
                    ty: TY_UNIT,
                    span,
                },
                span,
            });
        } else {
            stmts.push(HirStmt::Expr {
                expr: HirExpr {
                    kind: HirExprKind::Assign {
                        lhs: Box::new(elhs),
                        rhs: Box::new(HirExpr {
                            kind: HirExprKind::Local(rhs_tmp),
                            ty: lty,
                            span,
                        }),
                    },
                    ty: TY_UNIT,
                    span,
                },
                span,
            });
        }
        Ok(HirExpr {
            kind: HirExprKind::Block {
                label_id: None,
                block: Box::new(HirBlock {
                    stmts,
                    tail: None,
                    ty: TY_UNIT,
                    span,
                }),
            },
            ty: TY_UNIT,
            span,
        })
    }

    pub(super) fn elaborate_match(
        &mut self,
        scrutinee: HirExpr,
        arms: Vec<HirMatchArm>,
        drop_before_else: bool,
        extend_scope: Option<usize>,
        ty: TypeId,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let outer_block_scope = self.current_block_scope();
        let is_let_else_match = arms.len() == 2
            && matches!(arms[0].body.kind, HirExprKind::Unit)
            && arms[0].body.span == span
            && arms[0].guard.is_none()
            && arms[1].guard.is_none()
            && matches!(arms[1].pat.kind, HirPatKind::Wildcard)
            && arms[1].body.ty == TY_NEVER;
        let let_else_has_by_ref = if is_let_else_match {
            let mut bv = Vec::new();
            let mut hr = false;
            collect_pat_bindings(&arms[0].pat, &mut bv, &mut hr);
            hr
        } else {
            false
        };

        let is_let_chain_match = self.if_cond_target_scope.is_some()
            && arms.len() == 2
            && matches!(arms[0].body.kind, HirExprKind::BoolLit(true))
            && matches!(arms[1].body.kind, HirExprKind::BoolLit(false));

        let reuse_enclosing_temp = !drop_before_else
            && !is_let_else_match
            && !is_let_chain_match
            && matches!(self.scopes.last().map(|s| &s.kind), Some(ScopeKind::Temp));
        let match_temp_idx = if reuse_enclosing_temp {
            self.scopes.len() - 1
        } else {
            let idx = self.scopes.len();
            self.scopes.push(DropScope {
                kind: ScopeKind::Temp,
                locals: Vec::new(),
            });
            idx
        };

        let mut pre_stmts = Vec::new();
        let (escrut, src_place) = if self.is_hir_place_expr(&scrutinee) {
            let sp = match &scrutinee.kind {
                HirExprKind::Local(l) => Some((*l, Vec::new())),
                _ => extract_local_place_path(self.sema, &scrutinee),
            };
            (self.elaborate_place_subexprs(scrutinee)?, sp)
        } else {
            let es = self.elaborate_expr(scrutinee, None)?;
            if self.sema.type_needs_drop(es.ty) {
                let any_partial = arms
                    .iter()
                    .any(|a| !pat_moved_field_indices(&a.pat, &self.drop_info).is_empty());
                let tmp_scope = if let_else_has_by_ref {
                    outer_block_scope
                } else if is_let_chain_match && let Some(target_scope) = self.if_cond_target_scope {
                    target_scope
                } else {
                    match_temp_idx
                };
                let tmp = self.register_temp_local(es.ty, any_partial, tmp_scope, span)?;
                let sty = es.ty;
                pre_stmts.push(HirStmt::Let {
                    pat: Box::new(HirPat {
                        kind: HirPatKind::Binding {
                            local: tmp,
                            by_ref: false,
                            subpat: None,
                        },
                        ty: sty,
                        span,
                    }),
                    init: Some(Box::new(es)),
                    span,
                });
                pre_stmts.extend(self.set_local_live_stmts(tmp, true, span));
                (
                    HirExpr {
                        kind: HirExprKind::Local(tmp),
                        ty: sty,
                        span,
                    },
                    Some((tmp, Vec::new())),
                )
            } else {
                (es, None)
            }
        };

        let drop_before_last = (drop_before_else || is_let_else_match)
            && !is_let_chain_match
            && arms.len() == 2
            && arms[0].guard.is_none()
            && arms[1].guard.is_none()
            && matches!(arms[1].pat.kind, HirPatKind::Wildcard)
            && !self.scopes[match_temp_idx].locals.is_empty();

        let mut new_arms = Vec::with_capacity(arms.len());
        for (arm_idx, arm) in arms.into_iter().enumerate() {
            let mut by_val_locals = Vec::new();
            let mut has_by_ref = false;
            collect_pat_bindings(&arm.pat, &mut by_val_locals, &mut has_by_ref);
            let any_drop_by_val = by_val_locals
                .iter()
                .any(|(l, _)| self.drop_info.contains_key(l));
            let moved_fields = pat_moved_field_indices(&arm.pat, &self.drop_info);

            let eguard = match arm.guard {
                Some(g) => {
                    let prev_if_target = self.if_cond_target_scope;
                    self.if_cond_target_scope = Some(match_temp_idx);
                    let guard_temp = self.scopes.len();
                    self.scopes.push(DropScope {
                        kind: ScopeKind::Temp,
                        locals: Vec::new(),
                    });
                    let eg = self.elaborate_expr(g, None)?;
                    let guard_drops = self.emit_scope_drops(guard_temp, arm.span);
                    self.scopes.pop();
                    self.if_cond_target_scope = prev_if_target;
                    let eg = if guard_drops.is_empty() {
                        eg
                    } else {
                        let gty = eg.ty;
                        let blk = self.append_drops_to_block(
                            HirBlock {
                                stmts: Vec::new(),
                                tail: Some(Box::new(eg)),
                                ty: gty,
                                span: arm.span,
                            },
                            guard_drops,
                            arm.span,
                        );
                        HirExpr {
                            kind: HirExprKind::Block {
                                label_id: None,
                                block: Box::new(blk),
                            },
                            ty: gty,
                            span: arm.span,
                        }
                    };
                    Some(eg)
                }
                None => None,
            };

            let arm_scope_idx = self.scopes.len();
            self.scopes.push(DropScope {
                kind: ScopeKind::Block(None),
                locals: Vec::new(),
            });

            let mut arm_pre = Vec::new();
            if drop_before_last && arm_idx == 1 {
                arm_pre.extend(self.emit_scope_drops(match_temp_idx, arm.span));
                self.scopes[match_temp_idx].locals.clear();
            }
            let bind_scope = if is_let_chain_match {
                self.if_cond_target_scope.unwrap_or(arm_scope_idx)
            } else if is_let_else_match {
                outer_block_scope
            } else {
                arm_scope_idx
            };
            for &(lid, _) in &by_val_locals {
                if self.drop_info.contains_key(&lid) {
                    arm_pre.extend(self.set_local_live_stmts(lid, true, arm.span));
                    self.scopes[bind_scope].locals.push(lid);
                }
            }
            if any_drop_by_val && let Some((sl, base_path)) = &src_place {
                self.clear_moved_from_pat(*sl, base_path, &moved_fields, arm.span, &mut arm_pre);
            }

            let body_temp = self.scopes.len();
            self.scopes.push(DropScope {
                kind: ScopeKind::Temp,
                locals: Vec::new(),
            });
            let ebody = self.elaborate_expr(arm.body, extend_scope)?;
            let mut arm_drops = self.emit_scope_drops(body_temp, arm.span);
            self.scopes.pop();
            arm_drops.extend(self.emit_scope_drops(arm_scope_idx, arm.span));
            self.scopes.pop();
            if drop_before_last && arm_idx == 0 {
                arm_drops.extend(self.emit_scope_drops(match_temp_idx, arm.span));
            }

            let final_body = if arm_pre.is_empty() && arm_drops.is_empty() {
                ebody
            } else {
                let bty = ebody.ty;
                let blk = self.append_drops_to_block(
                    HirBlock {
                        stmts: arm_pre,
                        tail: Some(Box::new(ebody)),
                        ty: bty,
                        span: arm.span,
                    },
                    arm_drops,
                    arm.span,
                );
                HirExpr {
                    kind: HirExprKind::Block {
                        label_id: None,
                        block: Box::new(blk),
                    },
                    ty: bty,
                    span: arm.span,
                }
            };

            new_arms.push(HirMatchArm {
                pat: arm.pat,
                guard: eguard,
                body: final_body,
                span: arm.span,
            });
        }

        let match_drops = if reuse_enclosing_temp {
            Vec::new()
        } else {
            let drops = if is_let_chain_match && let Some(target_scope) = self.if_cond_target_scope
            {
                let tlocs = core::mem::take(&mut self.scopes[match_temp_idx].locals);
                self.scopes[target_scope].locals.extend(tlocs);
                Vec::new()
            } else {
                self.emit_scope_drops(match_temp_idx, span)
            };
            self.scopes.pop();
            drops
        };

        let match_expr = HirExpr {
            kind: HirExprKind::Match(Box::new(HirMatch {
                scrutinee: Box::new(escrut),
                arms: new_arms,
                drop_before_else: false,
            })),
            ty,
            span,
        };
        if pre_stmts.is_empty() && match_drops.is_empty() {
            Ok(match_expr)
        } else {
            let blk = self.append_drops_to_block(
                HirBlock {
                    stmts: pre_stmts,
                    tail: Some(Box::new(match_expr)),
                    ty,
                    span,
                },
                match_drops,
                span,
            );
            Ok(HirExpr {
                kind: HirExprKind::Block {
                    label_id: None,
                    block: Box::new(blk),
                },
                ty,
                span,
            })
        }
    }
    pub(super) fn is_hir_place_expr(&self, e: &HirExpr) -> bool {
        match &e.kind {
            HirExprKind::Local(_) | HirExprKind::Global(_) => true,
            HirExprKind::Field { base, .. } | HirExprKind::UnionField { base, .. } => {
                self.is_hir_place_expr(base)
            }
            HirExprKind::Index { base, .. } => {
                matches!(
                    self.sema.types.get(base.ty),
                    TypeKind::Ref { .. } | TypeKind::Ptr { .. }
                ) || self.is_hir_place_expr(base)
            }
            HirExprKind::Unary {
                op: UnaryOp::Deref,
                expr: inner,
            } => {
                if let HirExprKind::Field {
                    base, field_idx: 0, ..
                } = &inner.kind
                    && self.sema.box_inner_ty(base.ty) == Some(e.ty)
                    && !self.sema.types.is_unsized(e.ty)
                {
                    self.is_hir_place_expr(base)
                } else {
                    true
                }
            }
            _ => false,
        }
    }
}

pub(crate) fn emit_guarded_drop(flag: LocalId, drop_call: HirStmt, span: Span) -> HirStmt {
    HirStmt::Expr {
        expr: HirExpr {
            kind: HirExprKind::If {
                cond: Box::new(HirExpr {
                    kind: HirExprKind::Local(flag),
                    ty: TY_BOOL,
                    span,
                }),
                then_blk: Box::new(HirBlock {
                    stmts: vec![
                        HirStmt::Expr {
                            expr: HirExpr {
                                kind: HirExprKind::Assign {
                                    lhs: Box::new(HirExpr {
                                        kind: HirExprKind::Local(flag),
                                        ty: TY_BOOL,
                                        span,
                                    }),
                                    rhs: Box::new(HirExpr {
                                        kind: HirExprKind::BoolLit(false),
                                        ty: TY_BOOL,
                                        span,
                                    }),
                                },
                                ty: TY_UNIT,
                                span,
                            },
                            span,
                        },
                        drop_call,
                    ],
                    tail: None,
                    ty: TY_UNIT,
                    span,
                }),
                else_expr: None,
            },
            ty: TY_UNIT,
            span,
        },
        span,
    }
}

pub(super) fn collect_pat_bindings(
    pat: &HirPat,
    by_val: &mut Vec<(LocalId, TypeId)>,
    has_by_ref: &mut bool,
) {
    match &pat.kind {
        HirPatKind::Binding {
            local,
            by_ref,
            subpat,
        } => {
            if *by_ref {
                *has_by_ref = true;
            } else if !by_val.iter().any(|(l, _)| l == local) {
                by_val.push((*local, pat.ty));
            }
            if let Some(sp) = subpat {
                collect_pat_bindings(sp, by_val, has_by_ref);
            }
        }
        HirPatKind::EnumVariant(ev) => {
            for (_, p) in &ev.fields {
                collect_pat_bindings(p, by_val, has_by_ref);
            }
        }
        HirPatKind::Struct { fields } => {
            for (_, p) in fields {
                collect_pat_bindings(p, by_val, has_by_ref);
            }
        }
        HirPatKind::Tuple { elems } | HirPatKind::Array { elems } => {
            for (_, p) in elems {
                collect_pat_bindings(p, by_val, has_by_ref);
            }
        }
        HirPatKind::Slice(sp) => {
            for p in &sp.prefix {
                collect_pat_bindings(p, by_val, has_by_ref);
            }
            for p in &sp.suffix {
                collect_pat_bindings(p, by_val, has_by_ref);
            }
        }
        HirPatKind::Deref(inner) => collect_pat_bindings(inner, by_val, has_by_ref),
        HirPatKind::Or(alts) => {
            for a in alts {
                collect_pat_bindings(a, by_val, has_by_ref);
            }
        }
        _ => {}
    }
}

pub(super) fn pat_has_drop_by_val(
    pat: &HirPat,
    drop_info: &BTreeMap<LocalId, LocalDropInfo>,
) -> bool {
    let mut bv = Vec::new();
    let mut hr = false;
    collect_pat_bindings(pat, &mut bv, &mut hr);
    bv.iter().any(|(l, _)| drop_info.contains_key(l))
}

pub(super) fn pat_moved_field_indices(
    pat: &HirPat,
    drop_info: &BTreeMap<LocalId, LocalDropInfo>,
) -> Vec<usize> {
    let mut out = Vec::new();
    match &pat.kind {
        HirPatKind::Struct { fields } => {
            for (idx, p) in fields {
                if pat_has_drop_by_val(p, drop_info) && !out.contains(idx) {
                    out.push(*idx);
                }
            }
        }
        HirPatKind::Tuple { elems } => {
            for (idx, p) in elems {
                if pat_has_drop_by_val(p, drop_info) && !out.contains(idx) {
                    out.push(*idx);
                }
            }
        }
        _ => {}
    }
    out
}

pub(super) fn collect_partial_move_locals(
    sema: &mut Sema,
    hfn: &HirFn,
) -> BTreeMap<LocalId, BTreeSet<Vec<PathKey>>> {
    let mut out = BTreeMap::new();
    scan_block_partial_moves(sema, &hfn.body, &mut out);
    out
}

fn record_partial_place(
    out: &mut BTreeMap<LocalId, BTreeSet<Vec<PathKey>>>,
    lid: LocalId,
    path: &[PathKey],
) {
    let entry = out.entry(lid).or_default();
    for (i, &step) in path.iter().enumerate() {
        if step == PathKey::DerefBox {
            entry.insert(path[..i].to_vec());
        }
    }
}

fn scan_block_partial_moves(
    sema: &mut Sema,
    blk: &HirBlock,
    out: &mut BTreeMap<LocalId, BTreeSet<Vec<PathKey>>>,
) {
    for st in &blk.stmts {
        match st {
            HirStmt::Let { pat, init, .. } => {
                if let Some(ie) = init {
                    if let HirExprKind::Local(lid) = ie.kind
                        && matches!(
                            pat.kind,
                            HirPatKind::Struct { .. } | HirPatKind::Tuple { .. }
                        )
                    {
                        out.entry(lid).or_default();
                    } else if !matches!(
                        pat.kind,
                        HirPatKind::Binding { subpat: None, .. } | HirPatKind::Wildcard
                    ) && let Some((lid, path)) = extract_local_place_path(sema, ie)
                        && sema.type_needs_drop(ie.ty)
                    {
                        record_partial_place(out, lid, &path);
                    }
                    scan_expr_partial_moves(sema, ie, false, out);
                }
            }
            HirStmt::Expr { expr, .. } => scan_expr_partial_moves(sema, expr, false, out),
            HirStmt::StorageDead { .. } => {}
        }
    }
    if let Some(t) = &blk.tail {
        scan_expr_partial_moves(sema, t, false, out);
    }
}

pub(super) fn extract_local_place_path(
    sema: &Sema,
    expr: &HirExpr,
) -> Option<(LocalId, Vec<PathKey>)> {
    let mut rev = Vec::new();
    let mut cur = expr;
    loop {
        match &cur.kind {
            HirExprKind::Field {
                base, field_idx, ..
            } => {
                if sema.box_inner_ty(base.ty).is_some() {
                    break;
                }
                rev.push(PathKey::Field(*field_idx));
                cur = base;
            }
            HirExprKind::Unary {
                op: UnaryOp::Deref,
                expr: inner,
            } => {
                if let HirExprKind::Field {
                    base, field_idx: 0, ..
                } = &inner.kind
                    && sema.box_inner_ty(base.ty) == Some(cur.ty)
                    && !sema.types.is_unsized(cur.ty)
                {
                    rev.push(PathKey::DerefBox);
                    cur = base;
                } else {
                    break;
                }
            }
            _ => break,
        }
    }
    if rev.is_empty() {
        return None;
    }
    if let HirExprKind::Local(lid) = cur.kind {
        rev.reverse();
        Some((lid, rev))
    } else {
        None
    }
}

fn scan_expr_partial_moves(
    sema: &mut Sema,
    expr: &HirExpr,
    in_borrow: bool,
    out: &mut BTreeMap<LocalId, BTreeSet<Vec<PathKey>>>,
) {
    match &expr.kind {
        HirExprKind::Field { base, .. } => {
            if !in_borrow
                && let Some((lid, path)) = extract_local_place_path(sema, expr)
                && sema.type_needs_drop(expr.ty)
            {
                record_partial_place(out, lid, &path);
            }
            scan_expr_partial_moves(sema, base, in_borrow, out);
        }
        HirExprKind::Unary {
            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
            expr: inner,
        } => scan_expr_partial_moves(sema, inner, true, out),
        HirExprKind::Unary {
            op: UnaryOp::Deref,
            expr: inner,
        } => {
            if !in_borrow
                && let Some((lid, path)) = extract_local_place_path(sema, expr)
                && sema.type_needs_drop(expr.ty)
            {
                record_partial_place(out, lid, &path);
            }
            scan_expr_partial_moves(sema, inner, in_borrow, out);
        }
        HirExprKind::Unary { expr: inner, .. }
        | HirExprKind::Cast { expr: inner }
        | HirExprKind::UnsizeToDyn { expr: inner, .. }
        | HirExprKind::DynUpcast { expr: inner, .. }
        | HirExprKind::UnionInit { value: inner, .. }
        | HirExprKind::UnionField { base: inner, .. }
        | HirExprKind::ArrayRepeat { value: inner, .. }
        | HirExprKind::ArrayToSlice {
            array_ptr: inner, ..
        }
        | HirExprKind::DropBoxDyn { ptr: inner, .. }
        | HirExprKind::SliceLen(inner)
        | HirExprKind::SlicePtr(inner) => scan_expr_partial_moves(sema, inner, false, out),
        HirExprKind::Await(aw) => scan_expr_partial_moves(sema, &aw.into_fut, false, out),
        HirExprKind::Transmute(inner) => scan_expr_partial_moves(sema, inner, true, out),
        HirExprKind::MakeSlice { ptr, len } => {
            scan_expr_partial_moves(sema, ptr, false, out);
            scan_expr_partial_moves(sema, len, false, out);
        }
        HirExprKind::PtrWrite { dst, val, .. } => {
            scan_expr_partial_moves(sema, dst, false, out);
            scan_expr_partial_moves(sema, val, false, out);
        }
        HirExprKind::InlineAsm(asm) => {
            for op in &asm.operands {
                match op {
                    HirAsmOperand::In { expr, .. } => {
                        scan_expr_partial_moves(sema, expr, false, out);
                    }
                    HirAsmOperand::Out { place: Some(p), .. } => {
                        scan_expr_partial_moves(sema, p, false, out);
                    }
                    HirAsmOperand::Out { place: None, .. } => {}
                    HirAsmOperand::InOut {
                        in_expr, out_place, ..
                    } => {
                        scan_expr_partial_moves(sema, in_expr, false, out);
                        if let Some(p) = out_place {
                            scan_expr_partial_moves(sema, p, false, out);
                        }
                    }
                }
            }
            for blk in &asm.labels {
                scan_block_partial_moves(sema, blk, out);
            }
        }
        HirExprKind::AtomicOp(ao) => {
            if let Some(p) = &ao.ptr {
                scan_expr_partial_moves(sema, p, false, out);
            }
            if let Some(v) = &ao.val {
                scan_expr_partial_moves(sema, v, false, out);
            }
            if let Some(v2) = &ao.val2 {
                scan_expr_partial_moves(sema, v2, false, out);
            }
        }
        HirExprKind::Block { block, .. } => scan_block_partial_moves(sema, block, out),
        HirExprKind::If {
            cond,
            then_blk,
            else_expr,
        } => {
            scan_expr_partial_moves(sema, cond, false, out);
            scan_block_partial_moves(sema, then_blk, out);
            if let Some(ee) = else_expr {
                scan_expr_partial_moves(sema, ee, false, out);
            }
        }
        HirExprKind::Match(m) => {
            let scrutinee = &m.scrutinee;
            let arms = &m.arms;
            if let HirExprKind::Local(lid) = scrutinee.kind {
                if arms.iter().any(|a| {
                    matches!(
                        a.pat.kind,
                        HirPatKind::Struct { .. } | HirPatKind::Tuple { .. }
                    )
                }) {
                    out.entry(lid).or_default();
                }
            } else if let Some((lid, path)) = extract_local_place_path(sema, scrutinee)
                && sema.type_needs_drop(scrutinee.ty)
            {
                record_partial_place(out, lid, &path);
            }
            scan_expr_partial_moves(sema, scrutinee, false, out);
            for a in arms {
                if let Some(g) = &a.guard {
                    scan_expr_partial_moves(sema, g, false, out);
                }
                scan_expr_partial_moves(sema, &a.body, false, out);
            }
        }
        HirExprKind::Loop { body, .. } => scan_block_partial_moves(sema, body, out),
        HirExprKind::Break { value, .. } | HirExprKind::Return { value } => {
            if let Some(v) = value {
                scan_expr_partial_moves(sema, v, false, out);
            }
        }
        HirExprKind::Binary { lhs, rhs, .. } => {
            scan_expr_partial_moves(sema, lhs, false, out);
            scan_expr_partial_moves(sema, rhs, false, out);
        }
        HirExprKind::AssertEq(ae) => {
            scan_expr_partial_moves(sema, &ae.lhs, false, out);
            scan_expr_partial_moves(sema, &ae.rhs, false, out);
        }
        HirExprKind::Assign { lhs, rhs } | HirExprKind::CompoundAssign { lhs, rhs, .. } => {
            if let Some((lid, path)) = extract_local_place_path(sema, lhs)
                && path.contains(&PathKey::DerefBox)
                && sema.type_needs_drop(lhs.ty)
            {
                record_partial_place(out, lid, &path);
            }
            scan_expr_partial_moves(sema, lhs, true, out);
            scan_expr_partial_moves(sema, rhs, false, out);
        }
        HirExprKind::Index { base, index } => {
            scan_expr_partial_moves(sema, base, in_borrow, out);
            scan_expr_partial_moves(sema, index, false, out);
        }
        HirExprKind::Slice {
            base, start, end, ..
        } => {
            scan_expr_partial_moves(sema, base, true, out);
            if let Some(s) = start {
                scan_expr_partial_moves(sema, s, false, out);
            }
            if let Some(e) = end {
                scan_expr_partial_moves(sema, e, false, out);
            }
        }
        HirExprKind::CallDirect { args, .. }
        | HirExprKind::CallExtern { args, .. }
        | HirExprKind::TupleInit(args)
        | HirExprKind::ArrayInit(args) => {
            for a in args {
                scan_expr_partial_moves(sema, a, false, out);
            }
        }
        HirExprKind::FormatPrint(fp) => {
            for a in &fp.args {
                scan_expr_partial_moves(sema, a, false, out);
            }
        }
        HirExprKind::Panic(p) => {
            for a in &p.args {
                scan_expr_partial_moves(sema, a, false, out);
            }
        }
        HirExprKind::CallIndirect(ci) => {
            scan_expr_partial_moves(sema, &ci.callee, false, out);
            for a in &ci.args {
                scan_expr_partial_moves(sema, a, false, out);
            }
        }
        HirExprKind::DynMethodCall(dmc) => {
            scan_expr_partial_moves(sema, &dmc.receiver, false, out);
            for a in &dmc.args {
                scan_expr_partial_moves(sema, a, false, out);
            }
        }
        HirExprKind::StructInit { fields } => {
            for (_, e) in fields {
                scan_expr_partial_moves(sema, e, false, out);
            }
        }
        HirExprKind::EnumInit(ei) => {
            for (_, e) in &ei.fields {
                scan_expr_partial_moves(sema, e, false, out);
            }
        }
        HirExprKind::BuiltinInt { lhs, rhs, .. } | HirExprKind::BuiltinFloat { lhs, rhs, .. } => {
            scan_expr_partial_moves(sema, lhs, false, out);
            if let Some(r) = rhs {
                scan_expr_partial_moves(sema, r, false, out);
            }
        }
        _ => {}
    }
}
