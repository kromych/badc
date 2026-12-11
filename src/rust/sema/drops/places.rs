//! Place, borrow, assignment, and match drop elaboration alongside partial-move
//! and pattern-binding drop analysis.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec;
use alloc::vec::Vec;

use super::elaborate::{DropElaborator, DropScope, LocalDropInfo, ScopeKind};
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
                pat: HirPat {
                    kind: HirPatKind::Binding {
                        local: tmp,
                        by_ref: false,
                        subpat: None,
                    },
                    ty: aty,
                    span,
                },
                init: Some(ea),
                span,
            }];
            stmts.extend(self.set_local_live_stmts(tmp, true, span));
            return Ok(HirExpr {
                kind: HirExprKind::Block {
                    label_id: None,
                    block: HirBlock {
                        stmts,
                        tail: Some(Box::new(HirExpr {
                            kind: HirExprKind::Local(tmp),
                            ty: aty,
                            span,
                        })),
                        ty: aty,
                        span,
                    },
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
            let pe = self.elaborate_place_subexprs(inner)?;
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
                pat: HirPat {
                    kind: HirPatKind::Binding {
                        local: tmp,
                        by_ref: false,
                        subpat: None,
                    },
                    ty: bty,
                    span,
                },
                init: Some(ebase),
                span,
            });
            stmts.extend(self.set_local_live_stmts(tmp, true, span));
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
                    block: HirBlock {
                        stmts,
                        tail: Some(Box::new(addr_expr)),
                        ty: ref_ty,
                        span,
                    },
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
            pat: HirPat {
                kind: HirPatKind::Binding {
                    local: rhs_tmp,
                    by_ref: false,
                    subpat: None,
                },
                ty: lty,
                span,
            },
            init: Some(erhs),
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
                    block: HirBlock {
                        stmts,
                        tail: None,
                        ty: TY_UNIT,
                        span,
                    },
                },
                ty: TY_UNIT,
                span,
            });
        }

        // Case 2: field assignment `s.f = rhs` or `s.a.b = rhs` on a tracked local `s`.
        if let Some((slid, path)) = extract_local_field_path(&lhs)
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
                    stmts.push(emit_guarded_drop(*flag, drop_call, span));
                }
                LocalDropInfo::Fields {
                    ty: root_ty,
                    fields,
                } => {
                    for f in fields {
                        if f.path.len() >= path.len()
                            && f.path.iter().zip(path.iter()).all(|(s, &p)| s.0 == p)
                        {
                            let ref_ty = self.sema.types.intern_ref(true, f.ty);
                            let ptr_ty = self.sema.types.intern_ptr(true, f.ty);
                            let mut sub_place = HirExpr {
                                kind: HirExprKind::Local(slid),
                                ty: *root_ty,
                                span,
                            };
                            for &(fidx, foff, fpacked, fty) in &f.path {
                                sub_place = HirExpr {
                                    kind: HirExprKind::Field {
                                        base: Box::new(sub_place),
                                        field_idx: fidx,
                                        offset: foff,
                                        is_packed: fpacked,
                                    },
                                    ty: fty,
                                    span,
                                };
                            }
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
                    block: HirBlock {
                        stmts,
                        tail: None,
                        ty: TY_UNIT,
                        span,
                    },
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
                pat: HirPat {
                    kind: HirPatKind::Binding {
                        local: plid,
                        by_ref: false,
                        subpat: None,
                    },
                    ty: ptr_ty,
                    span,
                },
                init: Some(HirExpr {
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
                }),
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
                block: HirBlock {
                    stmts,
                    tail: None,
                    ty: TY_UNIT,
                    span,
                },
            },
            ty: TY_UNIT,
            span,
        })
    }

    pub(super) fn elaborate_match(
        &mut self,
        scrutinee: HirExpr,
        arms: Vec<HirMatchArm>,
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

        let match_temp_idx = self.scopes.len();
        self.scopes.push(DropScope {
            kind: ScopeKind::Temp,
            locals: Vec::new(),
        });

        let mut pre_stmts = Vec::new();
        let (escrut, src_place) = if self.is_hir_place_expr(&scrutinee) {
            let sp = match &scrutinee.kind {
                HirExprKind::Local(l) => Some((*l, None)),
                HirExprKind::Field {
                    base, field_idx, ..
                } if matches!(base.kind, HirExprKind::Local(_)) => {
                    let HirExprKind::Local(l) = base.kind else {
                        unreachable!()
                    };
                    Some((l, Some(*field_idx)))
                }
                _ => None,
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
                } else {
                    match_temp_idx
                };
                let tmp = self.register_temp_local(es.ty, any_partial, tmp_scope, span)?;
                let sty = es.ty;
                pre_stmts.push(HirStmt::Let {
                    pat: HirPat {
                        kind: HirPatKind::Binding {
                            local: tmp,
                            by_ref: false,
                            subpat: None,
                        },
                        ty: sty,
                        span,
                    },
                    init: Some(es),
                    span,
                });
                pre_stmts.extend(self.set_local_live_stmts(tmp, true, span));
                (
                    HirExpr {
                        kind: HirExprKind::Local(tmp),
                        ty: sty,
                        span,
                    },
                    Some((tmp, None)),
                )
            } else {
                (es, None)
            }
        };

        let is_let_chain_match = self.if_cond_target_scope.is_some()
            && arms.len() == 2
            && matches!(arms[0].body.kind, HirExprKind::BoolLit(true))
            && matches!(arms[1].body.kind, HirExprKind::BoolLit(false));

        let mut new_arms = Vec::with_capacity(arms.len());
        for arm in arms {
            let mut by_val_locals = Vec::new();
            let mut has_by_ref = false;
            collect_pat_bindings(&arm.pat, &mut by_val_locals, &mut has_by_ref);
            let any_drop_by_val = by_val_locals
                .iter()
                .any(|(l, _)| self.drop_info.contains_key(l));
            let moved_fields = pat_moved_field_indices(&arm.pat, &self.drop_info);

            let eguard = match arm.guard {
                Some(g) => {
                    let gtemp = self.scopes.len();
                    self.scopes.push(DropScope {
                        kind: ScopeKind::Temp,
                        locals: Vec::new(),
                    });
                    let eg = self.elaborate_expr(g, None)?;
                    let gdrops = self.emit_scope_drops(gtemp, arm.span);
                    self.scopes.pop();
                    if gdrops.is_empty() {
                        Some(eg)
                    } else {
                        let glid =
                            self.alloc_local(String::from("__guard"), TY_BOOL, false, arm.span);
                        let mut gs = vec![HirStmt::Let {
                            pat: HirPat {
                                kind: HirPatKind::Binding {
                                    local: glid,
                                    by_ref: false,
                                    subpat: None,
                                },
                                ty: TY_BOOL,
                                span: arm.span,
                            },
                            init: Some(eg),
                            span: arm.span,
                        }];
                        gs.extend(gdrops);
                        Some(HirExpr {
                            kind: HirExprKind::Block {
                                label_id: None,
                                block: HirBlock {
                                    stmts: gs,
                                    tail: Some(Box::new(HirExpr {
                                        kind: HirExprKind::Local(glid),
                                        ty: TY_BOOL,
                                        span: arm.span,
                                    })),
                                    ty: TY_BOOL,
                                    span: arm.span,
                                },
                            },
                            ty: TY_BOOL,
                            span: arm.span,
                        })
                    }
                }
                None => None,
            };

            let arm_scope_idx = self.scopes.len();
            self.scopes.push(DropScope {
                kind: ScopeKind::Block(None),
                locals: Vec::new(),
            });

            let mut arm_pre = Vec::new();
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
            if any_drop_by_val && let Some((sl, opt_fidx)) = src_place {
                match opt_fidx {
                    Some(fidx) => {
                        let cs = self.set_field_path_live_stmts(sl, &[fidx], false, arm.span);
                        if !cs.is_empty() {
                            arm_pre.extend(cs);
                        } else {
                            arm_pre.extend(self.set_local_live_stmts(sl, false, arm.span));
                        }
                    }
                    None => {
                        self.clear_moved_from_pat(sl, &moved_fields, arm.span, &mut arm_pre);
                    }
                }
            }

            let body_temp = self.scopes.len();
            self.scopes.push(DropScope {
                kind: ScopeKind::Temp,
                locals: Vec::new(),
            });
            let ebody = self.elaborate_expr(arm.body, None)?;
            let mut arm_drops = self.emit_scope_drops(body_temp, arm.span);
            self.scopes.pop();
            arm_drops.extend(self.emit_scope_drops(arm_scope_idx, arm.span));
            self.scopes.pop();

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
                        block: blk,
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

        let match_drops = self.emit_scope_drops(match_temp_idx, span);
        self.scopes.pop();

        let match_expr = HirExpr {
            kind: HirExprKind::Match {
                scrutinee: Box::new(escrut),
                arms: new_arms,
            },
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
                    block: blk,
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
                op: UnaryOp::Deref, ..
            } => true,
            _ => false,
        }
    }
}

pub(super) fn emit_guarded_drop(flag: LocalId, drop_call: HirStmt, span: Span) -> HirStmt {
    HirStmt::Expr {
        expr: HirExpr {
            kind: HirExprKind::If {
                cond: Box::new(HirExpr {
                    kind: HirExprKind::Local(flag),
                    ty: TY_BOOL,
                    span,
                }),
                then_blk: HirBlock {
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
                },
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
        HirPatKind::EnumVariant { fields, .. } | HirPatKind::Struct { fields } => {
            for (_, p) in fields {
                collect_pat_bindings(p, by_val, has_by_ref);
            }
        }
        HirPatKind::Tuple { elems } | HirPatKind::Array { elems } => {
            for (_, p) in elems {
                collect_pat_bindings(p, by_val, has_by_ref);
            }
        }
        HirPatKind::Slice { prefix, suffix, .. } => {
            for p in prefix {
                collect_pat_bindings(p, by_val, has_by_ref);
            }
            for p in suffix {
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

pub(super) fn collect_partial_move_locals(sema: &mut Sema, hfn: &HirFn) -> BTreeSet<LocalId> {
    let mut out = BTreeSet::new();
    scan_block_partial_moves(sema, &hfn.body, &mut out);
    out
}

fn scan_block_partial_moves(sema: &mut Sema, blk: &HirBlock, out: &mut BTreeSet<LocalId>) {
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
                        out.insert(lid);
                    }
                    scan_expr_partial_moves(sema, ie, false, out);
                }
            }
            HirStmt::Expr { expr, .. } => scan_expr_partial_moves(sema, expr, false, out),
        }
    }
    if let Some(t) = &blk.tail {
        scan_expr_partial_moves(sema, t, false, out);
    }
}

pub(super) fn extract_local_field_path(expr: &HirExpr) -> Option<(LocalId, Vec<usize>)> {
    let mut rev = Vec::new();
    let mut cur = expr;
    while let HirExprKind::Field {
        base, field_idx, ..
    } = &cur.kind
    {
        rev.push(*field_idx);
        cur = base;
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
    out: &mut BTreeSet<LocalId>,
) {
    match &expr.kind {
        HirExprKind::Field { base, .. } => {
            if !in_borrow
                && let Some((lid, _)) = extract_local_field_path(expr)
                && sema.type_needs_drop(expr.ty)
            {
                out.insert(lid);
            }
            scan_expr_partial_moves(sema, base, in_borrow, out);
        }
        HirExprKind::Unary {
            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
            expr: inner,
        } => scan_expr_partial_moves(sema, inner, true, out),
        HirExprKind::Unary { expr: inner, .. }
        | HirExprKind::Cast { expr: inner }
        | HirExprKind::UnsizeToDyn { expr: inner, .. }
        | HirExprKind::UnionInit { value: inner, .. }
        | HirExprKind::UnionField { base: inner, .. }
        | HirExprKind::ArrayRepeat { value: inner, .. }
        | HirExprKind::ArrayToSlice {
            array_ptr: inner, ..
        }
        | HirExprKind::DropBoxDyn(inner)
        | HirExprKind::SliceLen(inner)
        | HirExprKind::SlicePtr(inner) => scan_expr_partial_moves(sema, inner, false, out),
        HirExprKind::Transmute(inner) => scan_expr_partial_moves(sema, inner, true, out),
        HirExprKind::MakeSlice { ptr, len } => {
            scan_expr_partial_moves(sema, ptr, false, out);
            scan_expr_partial_moves(sema, len, false, out);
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
        HirExprKind::Match { scrutinee, arms } => {
            if let HirExprKind::Local(lid) = scrutinee.kind
                && arms.iter().any(|a| {
                    matches!(
                        a.pat.kind,
                        HirPatKind::Struct { .. } | HirPatKind::Tuple { .. }
                    )
                })
            {
                out.insert(lid);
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
        HirExprKind::Binary { lhs, rhs, .. } | HirExprKind::AssertEq { lhs, rhs, .. } => {
            scan_expr_partial_moves(sema, lhs, false, out);
            scan_expr_partial_moves(sema, rhs, false, out);
        }
        HirExprKind::Assign { lhs, rhs } | HirExprKind::CompoundAssign { lhs, rhs, .. } => {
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
        | HirExprKind::ArrayInit(args)
        | HirExprKind::FormatPrint { args, .. }
        | HirExprKind::Panic { args, .. } => {
            for a in args {
                scan_expr_partial_moves(sema, a, false, out);
            }
        }
        HirExprKind::CallIndirect { callee, args } => {
            scan_expr_partial_moves(sema, callee, false, out);
            for a in args {
                scan_expr_partial_moves(sema, a, false, out);
            }
        }
        HirExprKind::DynMethodCall { receiver, args, .. } => {
            scan_expr_partial_moves(sema, receiver, false, out);
            for a in args {
                scan_expr_partial_moves(sema, a, false, out);
            }
        }
        HirExprKind::StructInit { fields } | HirExprKind::EnumInit { fields, .. } => {
            for (_, e) in fields {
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
