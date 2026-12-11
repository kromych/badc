//! Dynamic drop-flag tracking and HIR block/statement/expression drop elaboration.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::places::{
    collect_partial_move_locals, collect_pat_bindings, emit_guarded_drop, extract_local_field_path,
    pat_moved_field_indices,
};
use crate::rust::ast::UnaryOp;
use crate::rust::diag::RustError;
use crate::rust::hir::*;
use crate::rust::sema::Sema;
use crate::rust::span::Span;
use crate::rust::types::*;

#[derive(Clone)]
pub(super) struct FieldDropSlot {
    pub(super) path: Vec<(usize, u64, bool, TypeId)>,
    pub(super) ty: TypeId,
    pub(super) flag: LocalId,
    pub(super) drop_fn: FnId,
}

#[derive(Clone)]
pub(super) enum LocalDropInfo {
    Whole {
        ty: TypeId,
        flag: LocalId,
        drop_fn: FnId,
    },
    Fields {
        ty: TypeId,
        fields: Vec<FieldDropSlot>,
    },
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ScopeKind {
    FnRoot,
    Block(Option<u32>),
    Loop(u32),
    Temp,
}

pub(super) struct DropScope {
    pub(super) kind: ScopeKind,
    pub(super) locals: Vec<LocalId>,
}

pub(super) struct DropElaborator<'a> {
    pub(super) sema: &'a mut Sema,
    pub(super) hfn: &'a mut HirFn,
    pub(super) drop_info: BTreeMap<LocalId, LocalDropInfo>,
    pub(super) flag_inits: Vec<(LocalId, bool)>,
    pub(super) scopes: Vec<DropScope>,
    pub(super) if_cond_target_scope: Option<usize>,
}

impl<'a> DropElaborator<'a> {
    pub(super) fn new(sema: &'a mut Sema, hfn: &'a mut HirFn) -> Result<Self, RustError> {
        let partial_locals = collect_partial_move_locals(sema, hfn);
        let orig_locals = hfn.locals.clone();
        let mut elab = Self {
            sema,
            hfn,
            drop_info: BTreeMap::new(),
            flag_inits: Vec::new(),
            scopes: Vec::new(),
            if_cond_target_scope: None,
        };
        for l in &orig_locals {
            if !elab.sema.type_needs_drop(l.ty) {
                continue;
            }
            let init_live = l.is_param;
            if partial_locals.contains(&l.id)
                && let Some(info) = elab.alloc_field_drop_info(l.ty, init_live, l.span)?
            {
                elab.drop_info.insert(l.id, info);
                continue;
            }
            if let Some(df) = elab.sema.get_or_create_drop_glue(l.ty, l.span)? {
                let flag = elab.alloc_flag(init_live, l.span);
                elab.drop_info.insert(
                    l.id,
                    LocalDropInfo::Whole {
                        ty: l.ty,
                        flag,
                        drop_fn: df,
                    },
                );
            }
        }
        Ok(elab)
    }

    pub(super) fn alloc_local(
        &mut self,
        name: String,
        ty: TypeId,
        is_mut: bool,
        span: Span,
    ) -> LocalId {
        let id = LocalId(self.hfn.locals.len() as u32);
        self.hfn.locals.push(HirLocal {
            id,
            name,
            ty,
            is_mut,
            is_param: false,
            span,
        });
        id
    }

    pub(super) fn alloc_flag(&mut self, init_val: bool, span: Span) -> LocalId {
        let id = self.alloc_local(String::from("__dflag"), TY_BOOL, true, span);
        self.flag_inits.push((id, init_val));
        id
    }

    fn collect_leaf_field_slots(
        &mut self,
        ty: TypeId,
        prefix: &mut Vec<(usize, u64, bool, TypeId)>,
        init_live: bool,
        span: Span,
        out: &mut Vec<FieldDropSlot>,
    ) -> Result<(), RustError> {
        let field_specs: Vec<(usize, u64, bool, TypeId)> = match self.sema.types.get(ty).clone() {
            TypeKind::Struct(st) => st
                .fields
                .iter()
                .enumerate()
                .map(|(i, f)| (i, f.offset, st.repr.packed.is_some(), f.ty))
                .collect(),
            TypeKind::Tuple(tt) => tt
                .elems
                .iter()
                .enumerate()
                .map(|(i, &et)| (i, tt.offsets[i], false, et))
                .collect(),
            _ => return Ok(()),
        };
        for (idx, off, packed, fty) in field_specs {
            if !self.sema.type_needs_drop(fty) {
                continue;
            }
            prefix.push((idx, off, packed, fty));
            if !self.sema.has_explicit_drop_impl(fty)
                && !self.sema.is_no_drop_wrapper(fty)
                && matches!(
                    self.sema.types.get(fty),
                    TypeKind::Struct(_) | TypeKind::Tuple(_)
                )
            {
                self.collect_leaf_field_slots(fty, prefix, init_live, span, out)?;
            } else if let Some(df) = self.sema.get_or_create_drop_glue(fty, span)? {
                let flag = self.alloc_flag(init_live, span);
                out.push(FieldDropSlot {
                    path: prefix.clone(),
                    ty: fty,
                    flag,
                    drop_fn: df,
                });
            }
            prefix.pop();
        }
        Ok(())
    }

    fn alloc_field_drop_info(
        &mut self,
        ty: TypeId,
        init_live: bool,
        span: Span,
    ) -> Result<Option<LocalDropInfo>, RustError> {
        if self.sema.has_explicit_drop_impl(ty) || self.sema.is_no_drop_wrapper(ty) {
            return Ok(None);
        }
        if !matches!(
            self.sema.types.get(ty),
            TypeKind::Struct(_) | TypeKind::Tuple(_)
        ) {
            return Ok(None);
        }
        let mut slots = Vec::new();
        let mut prefix = Vec::new();
        self.collect_leaf_field_slots(ty, &mut prefix, init_live, span, &mut slots)?;
        if slots.is_empty() {
            return Ok(None);
        }
        Ok(Some(LocalDropInfo::Fields { ty, fields: slots }))
    }

    pub(super) fn register_temp_local(
        &mut self,
        ty: TypeId,
        per_field: bool,
        scope_idx: usize,
        span: Span,
    ) -> Result<LocalId, RustError> {
        let lid = self.alloc_local(String::from("__dtmp"), ty, true, span);
        if per_field && let Some(info) = self.alloc_field_drop_info(ty, false, span)? {
            self.drop_info.insert(lid, info);
            self.scopes[scope_idx].locals.push(lid);
            return Ok(lid);
        }
        if let Some(df) = self.sema.get_or_create_drop_glue(ty, span)? {
            let flag = self.alloc_flag(false, span);
            self.drop_info.insert(
                lid,
                LocalDropInfo::Whole {
                    ty,
                    flag,
                    drop_fn: df,
                },
            );
            self.scopes[scope_idx].locals.push(lid);
        }
        Ok(lid)
    }

    pub(super) fn run(&mut self) -> Result<(), RustError> {
        let span = self.hfn.span;
        let param_locals: Vec<LocalId> = self
            .hfn
            .params
            .iter()
            .map(|(lid, _)| *lid)
            .filter(|lid| self.drop_info.contains_key(lid))
            .collect();

        self.scopes.push(DropScope {
            kind: ScopeKind::FnRoot,
            locals: param_locals,
        });

        let body = self.hfn.body.clone();
        let mut new_body = self.elaborate_block(body, ScopeKind::Block(None), None)?;

        // Drop function parameters on normal exit of the function body.
        let root_drops = self.emit_scope_drops(0, span);
        self.scopes.pop();
        if !root_drops.is_empty() {
            new_body = self.append_drops_to_block(new_body, root_drops, span);
        }

        // Prepend drop-flag initializations at the very top of the function body.
        if !self.flag_inits.is_empty() {
            let mut prefix = Vec::with_capacity(self.flag_inits.len() + new_body.stmts.len());
            for &(flid, init_val) in &self.flag_inits {
                prefix.push(HirStmt::Let {
                    pat: HirPat {
                        kind: HirPatKind::Binding {
                            local: flid,
                            by_ref: false,
                            subpat: None,
                        },
                        ty: TY_BOOL,
                        span,
                    },
                    init: Some(HirExpr {
                        kind: HirExprKind::BoolLit(init_val),
                        ty: TY_BOOL,
                        span,
                    }),
                    span,
                });
            }
            prefix.extend(new_body.stmts);
            new_body.stmts = prefix;
        }

        self.hfn.body = new_body;
        Ok(())
    }

    pub(super) fn current_temp_scope(&self) -> usize {
        for i in (0..self.scopes.len()).rev() {
            if self.scopes[i].kind == ScopeKind::Temp {
                return i;
            }
        }
        self.scopes.len() - 1
    }

    pub(super) fn current_block_scope(&self) -> usize {
        for i in (0..self.scopes.len()).rev() {
            if !matches!(self.scopes[i].kind, ScopeKind::Temp) {
                return i;
            }
        }
        0
    }

    pub(super) fn set_local_live_stmts(
        &self,
        lid: LocalId,
        live: bool,
        span: Span,
    ) -> Vec<HirStmt> {
        let Some(info) = self.drop_info.get(&lid) else {
            return Vec::new();
        };
        let assign_flag = |flid: LocalId| HirStmt::Expr {
            expr: HirExpr {
                kind: HirExprKind::Assign {
                    lhs: Box::new(HirExpr {
                        kind: HirExprKind::Local(flid),
                        ty: TY_BOOL,
                        span,
                    }),
                    rhs: Box::new(HirExpr {
                        kind: HirExprKind::BoolLit(live),
                        ty: TY_BOOL,
                        span,
                    }),
                },
                ty: TY_UNIT,
                span,
            },
            span,
        };
        match info {
            LocalDropInfo::Whole { flag, .. } => vec![assign_flag(*flag)],
            LocalDropInfo::Fields { fields, .. } => {
                fields.iter().map(|f| assign_flag(f.flag)).collect()
            }
        }
    }

    pub(super) fn set_field_path_live_stmts(
        &self,
        lid: LocalId,
        path: &[usize],
        live: bool,
        span: Span,
    ) -> Vec<HirStmt> {
        let Some(LocalDropInfo::Fields { fields, .. }) = self.drop_info.get(&lid) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for slot in fields {
            if slot.path.len() >= path.len()
                && slot
                    .path
                    .iter()
                    .zip(path.iter())
                    .all(|(step, &p)| step.0 == p)
            {
                out.push(HirStmt::Expr {
                    expr: HirExpr {
                        kind: HirExprKind::Assign {
                            lhs: Box::new(HirExpr {
                                kind: HirExprKind::Local(slot.flag),
                                ty: TY_BOOL,
                                span,
                            }),
                            rhs: Box::new(HirExpr {
                                kind: HirExprKind::BoolLit(live),
                                ty: TY_BOOL,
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
        out
    }

    pub(super) fn emit_local_drop_stmts(&mut self, lid: LocalId, span: Span) -> Vec<HirStmt> {
        let Some(info) = self.drop_info.get(&lid).cloned() else {
            return Vec::new();
        };
        match info {
            LocalDropInfo::Whole { ty, flag, drop_fn } => {
                let ref_ty = self.sema.types.intern_ref(true, ty);
                let ptr_ty = self.sema.types.intern_ptr(true, ty);
                let call = HirStmt::Expr {
                    expr: HirExpr {
                        kind: HirExprKind::CallDirect {
                            callee: drop_fn,
                            args: vec![HirExpr {
                                kind: HirExprKind::Cast {
                                    expr: Box::new(HirExpr {
                                        kind: HirExprKind::Unary {
                                            op: UnaryOp::AddrOfMut,
                                            expr: Box::new(HirExpr {
                                                kind: HirExprKind::Local(lid),
                                                ty,
                                                span,
                                            }),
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
                vec![emit_guarded_drop(flag, call, span)]
            }
            LocalDropInfo::Fields { ty, fields } => {
                let mut out = Vec::with_capacity(fields.len());
                for f in fields {
                    let ref_ty = self.sema.types.intern_ref(true, f.ty);
                    let ptr_ty = self.sema.types.intern_ptr(true, f.ty);
                    let mut fplace = HirExpr {
                        kind: HirExprKind::Local(lid),
                        ty,
                        span,
                    };
                    for &(fidx, foff, fpacked, fty) in &f.path {
                        fplace = HirExpr {
                            kind: HirExprKind::Field {
                                base: Box::new(fplace),
                                field_idx: fidx,
                                offset: foff,
                                is_packed: fpacked,
                            },
                            ty: fty,
                            span,
                        };
                    }
                    let call = HirStmt::Expr {
                        expr: HirExpr {
                            kind: HirExprKind::CallDirect {
                                callee: f.drop_fn,
                                args: vec![HirExpr {
                                    kind: HirExprKind::Cast {
                                        expr: Box::new(HirExpr {
                                            kind: HirExprKind::Unary {
                                                op: UnaryOp::AddrOfMut,
                                                expr: Box::new(fplace),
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
                    out.push(emit_guarded_drop(f.flag, call, span));
                }
                out
            }
        }
    }

    pub(super) fn emit_scope_drops(&mut self, scope_idx: usize, span: Span) -> Vec<HirStmt> {
        let lids: Vec<LocalId> = self.scopes[scope_idx].locals.clone();
        let mut out = Vec::new();
        for lid in lids.into_iter().rev() {
            out.extend(self.emit_local_drop_stmts(lid, span));
        }
        out
    }

    pub(super) fn emit_drops_down_to(
        &mut self,
        lowest_inclusive: usize,
        span: Span,
    ) -> Vec<HirStmt> {
        let mut out = Vec::new();
        for idx in (lowest_inclusive..self.scopes.len()).rev() {
            out.extend(self.emit_scope_drops(idx, span));
        }
        out
    }

    pub(super) fn append_drops_to_block(
        &mut self,
        mut blk: HirBlock,
        drops: Vec<HirStmt>,
        span: Span,
    ) -> HirBlock {
        if drops.is_empty() {
            return blk;
        }
        if let Some(tail) = blk.tail.take() {
            if tail.ty == TY_NEVER {
                blk.tail = Some(tail);
                return blk;
            }
            if tail.ty == TY_UNIT {
                blk.stmts.push(HirStmt::Expr {
                    span: tail.span,
                    expr: *tail,
                });
                blk.stmts.extend(drops);
                return blk;
            }
            let rty = tail.ty;
            let rlid = self.alloc_local(String::from("__blk_ret"), rty, false, span);
            blk.stmts.push(HirStmt::Let {
                pat: HirPat {
                    kind: HirPatKind::Binding {
                        local: rlid,
                        by_ref: false,
                        subpat: None,
                    },
                    ty: rty,
                    span,
                },
                init: Some(*tail),
                span,
            });
            blk.stmts.extend(drops);
            blk.tail = Some(Box::new(HirExpr {
                kind: HirExprKind::Local(rlid),
                ty: rty,
                span,
            }));
            return blk;
        }
        let diverged = blk
            .stmts
            .last()
            .is_some_and(|s| matches!(s, HirStmt::Expr { expr, .. } if expr.ty == TY_NEVER));
        if !diverged {
            blk.stmts.extend(drops);
        }
        blk
    }

    pub(super) fn elaborate_block(
        &mut self,
        blk: HirBlock,
        kind: ScopeKind,
        tail_extend: Option<usize>,
    ) -> Result<HirBlock, RustError> {
        let block_scope_idx = self.scopes.len();
        self.scopes.push(DropScope {
            kind,
            locals: Vec::new(),
        });

        let mut out_stmts = Vec::new();
        for stmt in blk.stmts {
            self.elaborate_stmt(stmt, block_scope_idx, &mut out_stmts)?;
        }

        let mut out_tail = None;
        if let Some(tail) = blk.tail {
            let tspan = tail.span;
            let temp_idx = self.scopes.len();
            self.scopes.push(DropScope {
                kind: ScopeKind::Temp,
                locals: Vec::new(),
            });
            let etail = self.elaborate_expr(*tail, tail_extend)?;
            let temp_drops = self.emit_scope_drops(temp_idx, tspan);
            self.scopes.pop();
            if temp_drops.is_empty() || etail.ty == TY_NEVER {
                out_tail = Some(Box::new(etail));
            } else if etail.ty == TY_UNIT {
                out_stmts.push(HirStmt::Expr {
                    expr: etail,
                    span: tspan,
                });
                out_stmts.extend(temp_drops);
            } else {
                let rty = etail.ty;
                let rlid = self.alloc_local(String::from("__tail_res"), rty, false, tspan);
                out_stmts.push(HirStmt::Let {
                    pat: HirPat {
                        kind: HirPatKind::Binding {
                            local: rlid,
                            by_ref: false,
                            subpat: None,
                        },
                        ty: rty,
                        span: tspan,
                    },
                    init: Some(etail),
                    span: tspan,
                });
                out_stmts.extend(temp_drops);
                out_tail = Some(Box::new(HirExpr {
                    kind: HirExprKind::Local(rlid),
                    ty: rty,
                    span: tspan,
                }));
            }
        }

        let blk_drops = self.emit_scope_drops(block_scope_idx, blk.span);
        self.scopes.pop();

        let res = HirBlock {
            stmts: out_stmts,
            tail: out_tail,
            ty: blk.ty,
            span: blk.span,
        };
        Ok(self.append_drops_to_block(res, blk_drops, blk.span))
    }

    pub(super) fn elaborate_stmt(
        &mut self,
        stmt: HirStmt,
        block_scope_idx: usize,
        out: &mut Vec<HirStmt>,
    ) -> Result<(), RustError> {
        match stmt {
            HirStmt::Expr { expr, span } => {
                let temp_idx = self.scopes.len();
                self.scopes.push(DropScope {
                    kind: ScopeKind::Temp,
                    locals: Vec::new(),
                });
                if self.is_hir_place_expr(&expr) {
                    // Bare place statement (`x;` / `s.f;`): evaluate index subexprs only, no move/drop.
                    let pe = self.elaborate_place_subexprs(expr)?;
                    out.push(HirStmt::Expr { expr: pe, span });
                } else {
                    let ee = self.elaborate_expr(expr, None)?;
                    if self.sema.type_needs_drop(ee.ty) {
                        let tmp = self.register_temp_local(ee.ty, false, temp_idx, span)?;
                        let tmp_ty = ee.ty;
                        out.push(HirStmt::Let {
                            pat: HirPat {
                                kind: HirPatKind::Binding {
                                    local: tmp,
                                    by_ref: false,
                                    subpat: None,
                                },
                                ty: tmp_ty,
                                span,
                            },
                            init: Some(ee),
                            span,
                        });
                        out.extend(self.set_local_live_stmts(tmp, true, span));
                    } else {
                        out.push(HirStmt::Expr { expr: ee, span });
                    }
                }
                let tdrops = self.emit_scope_drops(temp_idx, span);
                self.scopes.pop();
                out.extend(tdrops);
            }
            HirStmt::Let { pat, init, span } => {
                let mut by_val_locals = Vec::new();
                let mut has_by_ref = false;
                collect_pat_bindings(&pat, &mut by_val_locals, &mut has_by_ref);

                let Some(init_expr) = init else {
                    out.push(HirStmt::Let {
                        pat,
                        init: None,
                        span,
                    });
                    for (lid, _) in by_val_locals {
                        if self.drop_info.contains_key(&lid) {
                            self.scopes[block_scope_idx].locals.push(lid);
                        }
                    }
                    return Ok(());
                };

                let temp_idx = self.scopes.len();
                self.scopes.push(DropScope {
                    kind: ScopeKind::Temp,
                    locals: Vec::new(),
                });

                match &pat.kind {
                    HirPatKind::Binding {
                        local: lid,
                        by_ref: false,
                        subpat: None,
                    } => {
                        let lid = *lid;
                        let einit = self.elaborate_expr(init_expr, Some(block_scope_idx))?;
                        out.push(HirStmt::Let {
                            pat,
                            init: Some(einit),
                            span,
                        });
                        if self.drop_info.contains_key(&lid) {
                            out.extend(self.set_local_live_stmts(lid, true, span));
                            self.scopes[block_scope_idx].locals.push(lid);
                        }
                    }
                    HirPatKind::Wildcard => {
                        if self.is_hir_place_expr(&init_expr) {
                            let pe = self.elaborate_place_subexprs(init_expr)?;
                            out.push(HirStmt::Let {
                                pat,
                                init: Some(pe),
                                span,
                            });
                        } else {
                            let einit = self.elaborate_expr(init_expr, Some(block_scope_idx))?;
                            if self.sema.type_needs_drop(einit.ty) {
                                let tmp =
                                    self.register_temp_local(einit.ty, false, temp_idx, span)?;
                                let tty = einit.ty;
                                out.push(HirStmt::Let {
                                    pat: HirPat {
                                        kind: HirPatKind::Binding {
                                            local: tmp,
                                            by_ref: false,
                                            subpat: None,
                                        },
                                        ty: tty,
                                        span,
                                    },
                                    init: Some(einit),
                                    span,
                                });
                                out.extend(self.set_local_live_stmts(tmp, true, span));
                            } else {
                                out.push(HirStmt::Let {
                                    pat,
                                    init: Some(einit),
                                    span,
                                });
                            }
                        }
                    }
                    _ => {
                        let any_drop_by_val = by_val_locals
                            .iter()
                            .any(|(l, _)| self.drop_info.contains_key(l));
                        if self.is_hir_place_expr(&init_expr) {
                            let src_place = match &init_expr.kind {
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
                            let pe = self.elaborate_place_subexprs(init_expr)?;
                            let moved_fields = pat_moved_field_indices(&pat, &self.drop_info);
                            out.push(HirStmt::Let {
                                pat,
                                init: Some(pe),
                                span,
                            });
                            for &(lid, _) in &by_val_locals {
                                if self.drop_info.contains_key(&lid) {
                                    out.extend(self.set_local_live_stmts(lid, true, span));
                                    self.scopes[block_scope_idx].locals.push(lid);
                                }
                            }
                            if any_drop_by_val && let Some((sl, opt_fidx)) = src_place {
                                match opt_fidx {
                                    Some(fidx) => {
                                        let cs = self.set_field_path_live_stmts(
                                            sl,
                                            &[fidx],
                                            false,
                                            span,
                                        );
                                        if !cs.is_empty() {
                                            out.extend(cs);
                                        } else {
                                            out.extend(self.set_local_live_stmts(sl, false, span));
                                        }
                                    }
                                    None => {
                                        self.clear_moved_from_pat(sl, &moved_fields, span, out);
                                    }
                                }
                            }
                        } else {
                            let einit = self.elaborate_expr(init_expr, Some(block_scope_idx))?;
                            if self.sema.type_needs_drop(einit.ty) {
                                let target_scope = if has_by_ref {
                                    block_scope_idx
                                } else {
                                    temp_idx
                                };
                                let moved_fields = pat_moved_field_indices(&pat, &self.drop_info);
                                let use_per_field = !moved_fields.is_empty();
                                let tmp = self.register_temp_local(
                                    einit.ty,
                                    use_per_field,
                                    target_scope,
                                    span,
                                )?;
                                let tty = einit.ty;
                                out.push(HirStmt::Let {
                                    pat: HirPat {
                                        kind: HirPatKind::Binding {
                                            local: tmp,
                                            by_ref: false,
                                            subpat: None,
                                        },
                                        ty: tty,
                                        span,
                                    },
                                    init: Some(einit),
                                    span,
                                });
                                out.extend(self.set_local_live_stmts(tmp, true, span));
                                out.push(HirStmt::Let {
                                    pat,
                                    init: Some(HirExpr {
                                        kind: HirExprKind::Local(tmp),
                                        ty: tty,
                                        span,
                                    }),
                                    span,
                                });
                                for &(lid, _) in &by_val_locals {
                                    if self.drop_info.contains_key(&lid) {
                                        out.extend(self.set_local_live_stmts(lid, true, span));
                                        self.scopes[block_scope_idx].locals.push(lid);
                                    }
                                }
                                if any_drop_by_val {
                                    self.clear_moved_from_pat(tmp, &moved_fields, span, out);
                                }
                            } else {
                                out.push(HirStmt::Let {
                                    pat,
                                    init: Some(einit),
                                    span,
                                });
                                for &(lid, _) in &by_val_locals {
                                    if self.drop_info.contains_key(&lid) {
                                        out.extend(self.set_local_live_stmts(lid, true, span));
                                        self.scopes[block_scope_idx].locals.push(lid);
                                    }
                                }
                            }
                        }
                    }
                }

                let tdrops = self.emit_scope_drops(temp_idx, span);
                self.scopes.pop();
                out.extend(tdrops);
            }
        }
        Ok(())
    }

    pub(super) fn clear_moved_from_pat(
        &self,
        src: LocalId,
        moved_fields: &[usize],
        span: Span,
        out: &mut Vec<HirStmt>,
    ) {
        match self.drop_info.get(&src) {
            Some(LocalDropInfo::Fields { .. }) if !moved_fields.is_empty() => {
                for &fidx in moved_fields {
                    out.extend(self.set_field_path_live_stmts(src, &[fidx], false, span));
                }
            }
            Some(_) => {
                out.extend(self.set_local_live_stmts(src, false, span));
            }
            None => {}
        }
    }

    pub(super) fn elaborate_place_subexprs(&mut self, expr: HirExpr) -> Result<HirExpr, RustError> {
        let ty = expr.ty;
        let span = expr.span;
        match expr.kind {
            HirExprKind::Field {
                base,
                field_idx,
                offset,
                is_packed,
            } => Ok(HirExpr {
                kind: HirExprKind::Field {
                    base: Box::new(self.elaborate_place_subexprs(*base)?),
                    field_idx,
                    offset,
                    is_packed,
                },
                ty,
                span,
            }),
            HirExprKind::UnionField { base, field_idx } => Ok(HirExpr {
                kind: HirExprKind::UnionField {
                    base: Box::new(self.elaborate_place_subexprs(*base)?),
                    field_idx,
                },
                ty,
                span,
            }),
            HirExprKind::Index { base, index } => {
                let ebase = if self.is_hir_place_expr(&base) {
                    self.elaborate_place_subexprs(*base)?
                } else {
                    self.elaborate_expr(*base, None)?
                };
                Ok(HirExpr {
                    kind: HirExprKind::Index {
                        base: Box::new(ebase),
                        index: Box::new(self.elaborate_expr(*index, None)?),
                    },
                    ty,
                    span,
                })
            }
            HirExprKind::Unary {
                op: UnaryOp::Deref,
                expr: inner,
            } => Ok(HirExpr {
                kind: HirExprKind::Unary {
                    op: UnaryOp::Deref,
                    expr: Box::new(self.elaborate_expr(*inner, None)?),
                },
                ty,
                span,
            }),
            other => Ok(HirExpr {
                kind: other,
                ty,
                span,
            }),
        }
    }

    pub(super) fn elaborate_expr(
        &mut self,
        expr: HirExpr,
        extend_scope: Option<usize>,
    ) -> Result<HirExpr, RustError> {
        let ty = expr.ty;
        let span = expr.span;
        match expr.kind {
            // Move out of a drop-tracked local variable!
            HirExprKind::Local(lid) => {
                if self.drop_info.contains_key(&lid) {
                    let mv = self.alloc_local(String::from("__mv"), ty, false, span);
                    let mut stmts = vec![HirStmt::Let {
                        pat: HirPat {
                            kind: HirPatKind::Binding {
                                local: mv,
                                by_ref: false,
                                subpat: None,
                            },
                            ty,
                            span,
                        },
                        init: Some(HirExpr {
                            kind: HirExprKind::Local(lid),
                            ty,
                            span,
                        }),
                        span,
                    }];
                    stmts.extend(self.set_local_live_stmts(lid, false, span));
                    return Ok(HirExpr {
                        kind: HirExprKind::Block {
                            label_id: None,
                            block: HirBlock {
                                stmts,
                                tail: Some(Box::new(HirExpr {
                                    kind: HirExprKind::Local(mv),
                                    ty,
                                    span,
                                })),
                                ty,
                                span,
                            },
                        },
                        ty,
                        span,
                    });
                }
                Ok(HirExpr {
                    kind: HirExprKind::Local(lid),
                    ty,
                    span,
                })
            }

            // Borrowing `&expr` / `&mut expr`: place borrows don't move; rvalue borrows materialize
            // into a temporary (extended to `extend_scope` if in `let`-extending position!).
            HirExprKind::Unary {
                op: op @ (UnaryOp::AddrOf | UnaryOp::AddrOfMut),
                expr: inner,
            } => self.elaborate_addr_of(op, *inner, ty, extend_scope, span),

            // Move out of `*box_place` (`DerefMove` on `Box<T>` when `T` needs drop):
            // copy `*b.__ptr`, free `b.__ptr` without dropping `T`, clear drop flag on `b` or `s.f`!
            HirExprKind::Unary {
                op: UnaryOp::Deref,
                expr: inner,
            } if self.sema.type_needs_drop(ty)
                && matches!(
                    &inner.kind,
                    HirExprKind::Field { base, field_idx: 0, .. }
                        if self.sema.box_inner_ty(base.ty) == Some(ty)
                            && (matches!(base.kind, HirExprKind::Local(l) if self.drop_info.contains_key(&l))
                                || extract_local_field_path(base)
                                    .is_some_and(|(l, _)| self.drop_info.contains_key(&l)))
                ) =>
            {
                let HirExprKind::Field { base, .. } = &inner.kind else {
                    unreachable!()
                };
                let (blid, bpath) = match base.kind {
                    HirExprKind::Local(l) => (l, Vec::new()),
                    _ => extract_local_field_path(base).unwrap(),
                };
                let mv = self.alloc_local(String::from("__box_mv"), ty, false, span);
                let mut stmts = vec![HirStmt::Let {
                    pat: HirPat {
                        kind: HirPatKind::Binding {
                            local: mv,
                            by_ref: false,
                            subpat: None,
                        },
                        ty,
                        span,
                    },
                    init: Some(HirExpr {
                        kind: HirExprKind::Unary {
                            op: UnaryOp::Deref,
                            expr: inner.clone(),
                        },
                        ty,
                        span,
                    }),
                    span,
                }];
                if self.sema.types.size_of(ty) > 0
                    && let Some(free_eid) = self.sema.resolve_core_alloc_free()
                {
                    let u8_ptr = self.sema.types.intern_ptr(true, crate::rust::types::TY_U8);
                    stmts.push(HirStmt::Expr {
                        expr: HirExpr {
                            kind: HirExprKind::CallExtern {
                                callee: free_eid,
                                args: vec![HirExpr {
                                    kind: HirExprKind::Cast { expr: inner },
                                    ty: u8_ptr,
                                    span,
                                }],
                            },
                            ty: TY_UNIT,
                            span,
                        },
                        span,
                    });
                }
                if bpath.is_empty() {
                    stmts.extend(self.set_local_live_stmts(blid, false, span));
                } else {
                    stmts.extend(self.set_field_path_live_stmts(blid, &bpath, false, span));
                }
                Ok(HirExpr {
                    kind: HirExprKind::Block {
                        label_id: None,
                        block: HirBlock {
                            stmts,
                            tail: Some(Box::new(HirExpr {
                                kind: HirExprKind::Local(mv),
                                ty,
                                span,
                            })),
                            ty,
                            span,
                        },
                    },
                    ty,
                    span,
                })
            }

            // Move out of an rvalue `*box_expr` (e.g. `*Box::from_raw(p)`):
            // copy `*b.__ptr`, free `b.__ptr` without running `Box<T>::drop` on the moved-out `T`.
            HirExprKind::Unary {
                op: UnaryOp::Deref,
                expr: inner,
            } if matches!(
                &inner.kind,
                HirExprKind::Field { base, field_idx: 0, .. }
                    if self.sema.box_inner_ty(base.ty) == Some(ty)
                        && !self.is_hir_place_expr(base)
            ) =>
            {
                let HirExprKind::Field {
                    base,
                    field_idx,
                    offset,
                    is_packed,
                } = inner.kind
                else {
                    unreachable!()
                };
                let ptr_ty = inner.ty;
                let ptr_span = inner.span;
                let ebase = self.elaborate_expr(*base, None)?;
                let bptr = self.alloc_local(String::from("__box_ptr"), ptr_ty, false, span);
                let mv = self.alloc_local(String::from("__box_mv"), ty, false, span);
                let bptr_expr = HirExpr {
                    kind: HirExprKind::Local(bptr),
                    ty: ptr_ty,
                    span: ptr_span,
                };
                let mut stmts = vec![
                    HirStmt::Let {
                        pat: HirPat {
                            kind: HirPatKind::Binding {
                                local: bptr,
                                by_ref: false,
                                subpat: None,
                            },
                            ty: ptr_ty,
                            span: ptr_span,
                        },
                        init: Some(HirExpr {
                            kind: HirExprKind::Field {
                                base: Box::new(ebase),
                                field_idx,
                                offset,
                                is_packed,
                            },
                            ty: ptr_ty,
                            span: ptr_span,
                        }),
                        span: ptr_span,
                    },
                    HirStmt::Let {
                        pat: HirPat {
                            kind: HirPatKind::Binding {
                                local: mv,
                                by_ref: false,
                                subpat: None,
                            },
                            ty,
                            span,
                        },
                        init: Some(HirExpr {
                            kind: HirExprKind::Unary {
                                op: UnaryOp::Deref,
                                expr: Box::new(bptr_expr.clone()),
                            },
                            ty,
                            span,
                        }),
                        span,
                    },
                ];
                if self.sema.types.size_of(ty) > 0
                    && let Some(free_eid) = self.sema.resolve_core_alloc_free()
                {
                    let u8_ptr = self.sema.types.intern_ptr(true, crate::rust::types::TY_U8);
                    stmts.push(HirStmt::Expr {
                        expr: HirExpr {
                            kind: HirExprKind::CallExtern {
                                callee: free_eid,
                                args: vec![HirExpr {
                                    kind: HirExprKind::Cast {
                                        expr: Box::new(bptr_expr),
                                    },
                                    ty: u8_ptr,
                                    span,
                                }],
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
                            tail: Some(Box::new(HirExpr {
                                kind: HirExprKind::Local(mv),
                                ty,
                                span,
                            })),
                            ty,
                            span,
                        },
                    },
                    ty,
                    span,
                })
            }

            HirExprKind::Unary { op, expr: inner } => Ok(HirExpr {
                kind: HirExprKind::Unary {
                    op,
                    expr: Box::new(self.elaborate_expr(*inner, None)?),
                },
                ty,
                span,
            }),

            HirExprKind::Field {
                base,
                field_idx,
                offset,
                is_packed,
            } => {
                // Case 1: field projection of a place (`s.f`, `s.a.b`, or `p.f`).
                if self.is_hir_place_expr(&base) {
                    let fexpr = HirExpr {
                        kind: HirExprKind::Field {
                            base,
                            field_idx,
                            offset,
                            is_packed,
                        },
                        ty,
                        span,
                    };
                    if let Some((lid, path)) = extract_local_field_path(&fexpr)
                        && self.sema.type_needs_drop(ty)
                    {
                        let clear_stmts = self.set_field_path_live_stmts(lid, &path, false, span);
                        if !clear_stmts.is_empty() {
                            let mv = self.alloc_local(String::from("__mv_f"), ty, false, span);
                            let mut stmts = Vec::with_capacity(1 + clear_stmts.len());
                            stmts.push(HirStmt::Let {
                                pat: HirPat {
                                    kind: HirPatKind::Binding {
                                        local: mv,
                                        by_ref: false,
                                        subpat: None,
                                    },
                                    ty,
                                    span,
                                },
                                init: Some(fexpr),
                                span,
                            });
                            stmts.extend(clear_stmts);
                            return Ok(HirExpr {
                                kind: HirExprKind::Block {
                                    label_id: None,
                                    block: HirBlock {
                                        stmts,
                                        tail: Some(Box::new(HirExpr {
                                            kind: HirExprKind::Local(mv),
                                            ty,
                                            span,
                                        })),
                                        ty,
                                        span,
                                    },
                                },
                                ty,
                                span,
                            });
                        }
                    }
                    let HirExprKind::Field {
                        base,
                        field_idx,
                        offset,
                        is_packed,
                    } = fexpr.kind
                    else {
                        unreachable!();
                    };
                    let ebase = self.elaborate_place_subexprs(*base)?;
                    return Ok(HirExpr {
                        kind: HirExprKind::Field {
                            base: Box::new(ebase),
                            field_idx,
                            offset,
                            is_packed,
                        },
                        ty,
                        span,
                    });
                }
                // Case 2: field projection of an rvalue temporary (`foo().field`).
                let ebase = self.elaborate_expr(*base, None)?;
                if self.sema.type_needs_drop(ebase.ty) {
                    let tscope = self.current_temp_scope();
                    let field_needs_drop = self.sema.type_needs_drop(ty);
                    let tmp = self.register_temp_local(ebase.ty, field_needs_drop, tscope, span)?;
                    let bty = ebase.ty;
                    let mv = self.alloc_local(String::from("__fval"), ty, false, span);
                    let mut stmts = vec![HirStmt::Let {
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
                    }];
                    stmts.extend(self.set_local_live_stmts(tmp, true, span));
                    stmts.push(HirStmt::Let {
                        pat: HirPat {
                            kind: HirPatKind::Binding {
                                local: mv,
                                by_ref: false,
                                subpat: None,
                            },
                            ty,
                            span,
                        },
                        init: Some(HirExpr {
                            kind: HirExprKind::Field {
                                base: Box::new(HirExpr {
                                    kind: HirExprKind::Local(tmp),
                                    ty: bty,
                                    span,
                                }),
                                field_idx,
                                offset,
                                is_packed,
                            },
                            ty,
                            span,
                        }),
                        span,
                    });
                    if field_needs_drop {
                        let cs = self.set_field_path_live_stmts(tmp, &[field_idx], false, span);
                        if !cs.is_empty() {
                            stmts.extend(cs);
                        } else {
                            stmts.extend(self.set_local_live_stmts(tmp, false, span));
                        }
                    }
                    return Ok(HirExpr {
                        kind: HirExprKind::Block {
                            label_id: None,
                            block: HirBlock {
                                stmts,
                                tail: Some(Box::new(HirExpr {
                                    kind: HirExprKind::Local(mv),
                                    ty,
                                    span,
                                })),
                                ty,
                                span,
                            },
                        },
                        ty,
                        span,
                    });
                }
                Ok(HirExpr {
                    kind: HirExprKind::Field {
                        base: Box::new(ebase),
                        field_idx,
                        offset,
                        is_packed,
                    },
                    ty,
                    span,
                })
            }

            HirExprKind::UnionField { base, field_idx } => {
                let ebase = if self.is_hir_place_expr(&base) {
                    self.elaborate_place_subexprs(*base)?
                } else {
                    self.elaborate_expr(*base, None)?
                };
                Ok(HirExpr {
                    kind: HirExprKind::UnionField {
                        base: Box::new(ebase),
                        field_idx,
                    },
                    ty,
                    span,
                })
            }

            HirExprKind::Index { base, index } => {
                let eindex = self.elaborate_expr(*index, None)?;
                if self.is_hir_place_expr(&base) {
                    let ebase = self.elaborate_place_subexprs(*base)?;
                    return Ok(HirExpr {
                        kind: HirExprKind::Index {
                            base: Box::new(ebase),
                            index: Box::new(eindex),
                        },
                        ty,
                        span,
                    });
                }
                let ebase = self.elaborate_expr(*base, None)?;
                if self.sema.type_needs_drop(ebase.ty) {
                    let tscope = self.current_temp_scope();
                    let tmp = self.register_temp_local(ebase.ty, false, tscope, span)?;
                    let bty = ebase.ty;
                    let mut stmts = vec![HirStmt::Let {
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
                    }];
                    stmts.extend(self.set_local_live_stmts(tmp, true, span));
                    return Ok(HirExpr {
                        kind: HirExprKind::Block {
                            label_id: None,
                            block: HirBlock {
                                stmts,
                                tail: Some(Box::new(HirExpr {
                                    kind: HirExprKind::Index {
                                        base: Box::new(HirExpr {
                                            kind: HirExprKind::Local(tmp),
                                            ty: bty,
                                            span,
                                        }),
                                        index: Box::new(eindex),
                                    },
                                    ty,
                                    span,
                                })),
                                ty,
                                span,
                            },
                        },
                        ty,
                        span,
                    });
                }
                Ok(HirExpr {
                    kind: HirExprKind::Index {
                        base: Box::new(ebase),
                        index: Box::new(eindex),
                    },
                    ty,
                    span,
                })
            }

            HirExprKind::Slice {
                base,
                start,
                end,
                inclusive,
            } => {
                let ebase = if self.is_hir_place_expr(&base) {
                    self.elaborate_place_subexprs(*base)?
                } else {
                    let b = self.elaborate_expr(*base, None)?;
                    if self.sema.type_needs_drop(b.ty) {
                        let target = extend_scope.unwrap_or_else(|| self.current_temp_scope());
                        let tmp = self.register_temp_local(b.ty, false, target, span)?;
                        let bty = b.ty;
                        let mut stmts = vec![HirStmt::Let {
                            pat: HirPat {
                                kind: HirPatKind::Binding {
                                    local: tmp,
                                    by_ref: false,
                                    subpat: None,
                                },
                                ty: bty,
                                span,
                            },
                            init: Some(b),
                            span,
                        }];
                        stmts.extend(self.set_local_live_stmts(tmp, true, span));
                        let hs = match start {
                            Some(s) => Some(Box::new(self.elaborate_expr(*s, None)?)),
                            None => None,
                        };
                        let he = match end {
                            Some(e) => Some(Box::new(self.elaborate_expr(*e, None)?)),
                            None => None,
                        };
                        return Ok(HirExpr {
                            kind: HirExprKind::Block {
                                label_id: None,
                                block: HirBlock {
                                    stmts,
                                    tail: Some(Box::new(HirExpr {
                                        kind: HirExprKind::Slice {
                                            base: Box::new(HirExpr {
                                                kind: HirExprKind::Local(tmp),
                                                ty: bty,
                                                span,
                                            }),
                                            start: hs,
                                            end: he,
                                            inclusive,
                                        },
                                        ty,
                                        span,
                                    })),
                                    ty,
                                    span,
                                },
                            },
                            ty,
                            span,
                        });
                    }
                    b
                };
                let hs = match start {
                    Some(s) => Some(Box::new(self.elaborate_expr(*s, None)?)),
                    None => None,
                };
                let he = match end {
                    Some(e) => Some(Box::new(self.elaborate_expr(*e, None)?)),
                    None => None,
                };
                Ok(HirExpr {
                    kind: HirExprKind::Slice {
                        base: Box::new(ebase),
                        start: hs,
                        end: he,
                        inclusive,
                    },
                    ty,
                    span,
                })
            }

            HirExprKind::Block { label_id, block } => {
                let nb = self.elaborate_block(block, ScopeKind::Block(label_id), extend_scope)?;
                Ok(HirExpr {
                    kind: HirExprKind::Block {
                        label_id,
                        block: nb,
                    },
                    ty,
                    span,
                })
            }

            HirExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => {
                let prev_if_target = self.if_cond_target_scope;
                let cur_blk = self.current_block_scope();
                self.if_cond_target_scope = Some(cur_blk);
                let ctemp = self.scopes.len();
                self.scopes.push(DropScope {
                    kind: ScopeKind::Temp,
                    locals: Vec::new(),
                });
                let econd = self.elaborate_expr(*cond, None)?;
                let cdrops = self.emit_scope_drops(ctemp, span);
                self.scopes.pop();
                self.if_cond_target_scope = prev_if_target;

                let nthen = self.elaborate_block(then_blk, ScopeKind::Block(None), None)?;
                let nelse = match else_expr {
                    Some(ee) => Some(Box::new(self.elaborate_expr(*ee, None)?)),
                    None => None,
                };
                if cdrops.is_empty() {
                    Ok(HirExpr {
                        kind: HirExprKind::If {
                            cond: Box::new(econd),
                            then_blk: nthen,
                            else_expr: nelse,
                        },
                        ty,
                        span,
                    })
                } else {
                    let clid = self.alloc_local(String::from("__if_cond"), TY_BOOL, false, span);
                    let mut stmts = vec![HirStmt::Let {
                        pat: HirPat {
                            kind: HirPatKind::Binding {
                                local: clid,
                                by_ref: false,
                                subpat: None,
                            },
                            ty: TY_BOOL,
                            span,
                        },
                        init: Some(econd),
                        span,
                    }];
                    stmts.extend(cdrops);
                    Ok(HirExpr {
                        kind: HirExprKind::Block {
                            label_id: None,
                            block: HirBlock {
                                stmts,
                                tail: Some(Box::new(HirExpr {
                                    kind: HirExprKind::If {
                                        cond: Box::new(HirExpr {
                                            kind: HirExprKind::Local(clid),
                                            ty: TY_BOOL,
                                            span,
                                        }),
                                        then_blk: nthen,
                                        else_expr: nelse,
                                    },
                                    ty,
                                    span,
                                })),
                                ty,
                                span,
                            },
                        },
                        ty,
                        span,
                    })
                }
            }

            HirExprKind::Match { scrutinee, arms } => {
                self.elaborate_match(*scrutinee, arms, ty, span)
            }

            HirExprKind::Loop { label_id, body } => {
                let nb = self.elaborate_block(body, ScopeKind::Loop(label_id), None)?;
                Ok(HirExpr {
                    kind: HirExprKind::Loop { label_id, body: nb },
                    ty,
                    span,
                })
            }

            HirExprKind::Return { value } => {
                let mut stmts = Vec::new();
                let ret_val = if let Some(v) = value {
                    let ev = self.elaborate_expr(*v, None)?;
                    if ev.ty == TY_NEVER {
                        return Ok(ev);
                    }
                    let vty = ev.ty;
                    let rlid = self.alloc_local(String::from("__ret_val"), vty, false, span);
                    stmts.push(HirStmt::Let {
                        pat: HirPat {
                            kind: HirPatKind::Binding {
                                local: rlid,
                                by_ref: false,
                                subpat: None,
                            },
                            ty: vty,
                            span,
                        },
                        init: Some(ev),
                        span,
                    });
                    Some(Box::new(HirExpr {
                        kind: HirExprKind::Local(rlid),
                        ty: vty,
                        span,
                    }))
                } else {
                    None
                };
                stmts.extend(self.emit_drops_down_to(0, span));
                stmts.push(HirStmt::Expr {
                    expr: HirExpr {
                        kind: HirExprKind::Return { value: ret_val },
                        ty: TY_NEVER,
                        span,
                    },
                    span,
                });
                Ok(HirExpr {
                    kind: HirExprKind::Block {
                        label_id: None,
                        block: HirBlock {
                            stmts,
                            tail: None,
                            ty: TY_NEVER,
                            span,
                        },
                    },
                    ty: TY_NEVER,
                    span,
                })
            }

            HirExprKind::Break { label_id, value } => {
                let mut stmts = Vec::new();
                let brk_val = if let Some(v) = value {
                    let ev = self.elaborate_expr(*v, None)?;
                    if ev.ty == TY_NEVER {
                        return Ok(ev);
                    }
                    let vty = ev.ty;
                    let blid = self.alloc_local(String::from("__brk_val"), vty, false, span);
                    stmts.push(HirStmt::Let {
                        pat: HirPat {
                            kind: HirPatKind::Binding {
                                local: blid,
                                by_ref: false,
                                subpat: None,
                            },
                            ty: vty,
                            span,
                        },
                        init: Some(ev),
                        span,
                    });
                    Some(Box::new(HirExpr {
                        kind: HirExprKind::Local(blid),
                        ty: vty,
                        span,
                    }))
                } else {
                    None
                };
                let target_idx = self
                    .scopes
                    .iter()
                    .rposition(|s| {
                        s.kind == ScopeKind::Loop(label_id)
                            || s.kind == ScopeKind::Block(Some(label_id))
                    })
                    .unwrap_or(1);
                stmts.extend(self.emit_drops_down_to(target_idx, span));
                stmts.push(HirStmt::Expr {
                    expr: HirExpr {
                        kind: HirExprKind::Break {
                            label_id,
                            value: brk_val,
                        },
                        ty: TY_NEVER,
                        span,
                    },
                    span,
                });
                Ok(HirExpr {
                    kind: HirExprKind::Block {
                        label_id: None,
                        block: HirBlock {
                            stmts,
                            tail: None,
                            ty: TY_NEVER,
                            span,
                        },
                    },
                    ty: TY_NEVER,
                    span,
                })
            }

            HirExprKind::Continue { label_id } => {
                let target_idx = self
                    .scopes
                    .iter()
                    .rposition(|s| s.kind == ScopeKind::Loop(label_id))
                    .unwrap_or(1);
                let mut stmts = self.emit_drops_down_to(target_idx, span);
                if stmts.is_empty() {
                    return Ok(HirExpr {
                        kind: HirExprKind::Continue { label_id },
                        ty: TY_NEVER,
                        span,
                    });
                }
                stmts.push(HirStmt::Expr {
                    expr: HirExpr {
                        kind: HirExprKind::Continue { label_id },
                        ty: TY_NEVER,
                        span,
                    },
                    span,
                });
                Ok(HirExpr {
                    kind: HirExprKind::Block {
                        label_id: None,
                        block: HirBlock {
                            stmts,
                            tail: None,
                            ty: TY_NEVER,
                            span,
                        },
                    },
                    ty: TY_NEVER,
                    span,
                })
            }

            HirExprKind::Assign { lhs, rhs } => self.elaborate_assign(*lhs, *rhs, span),

            HirExprKind::CompoundAssign { op, lhs, rhs } => Ok(HirExpr {
                kind: HirExprKind::CompoundAssign {
                    op,
                    lhs: Box::new(self.elaborate_place_subexprs(*lhs)?),
                    rhs: Box::new(self.elaborate_expr(*rhs, None)?),
                },
                ty,
                span,
            }),

            HirExprKind::Binary { op, lhs, rhs } => Ok(HirExpr {
                kind: HirExprKind::Binary {
                    op,
                    lhs: Box::new(self.elaborate_expr(*lhs, None)?),
                    rhs: Box::new(self.elaborate_expr(*rhs, None)?),
                },
                ty,
                span,
            }),

            HirExprKind::Cast { expr: inner } => Ok(HirExpr {
                kind: HirExprKind::Cast {
                    expr: Box::new(self.elaborate_expr(*inner, extend_scope)?),
                },
                ty,
                span,
            }),

            HirExprKind::UnsizeToDyn {
                expr: inner,
                vtable,
            } => Ok(HirExpr {
                kind: HirExprKind::UnsizeToDyn {
                    expr: Box::new(self.elaborate_expr(*inner, extend_scope)?),
                    vtable,
                },
                ty,
                span,
            }),

            HirExprKind::Transmute(inner) => Ok(HirExpr {
                kind: HirExprKind::Transmute(Box::new(self.elaborate_expr(*inner, None)?)),
                ty,
                span,
            }),

            HirExprKind::ArrayToSlice { array_ptr, len } => Ok(HirExpr {
                kind: HirExprKind::ArrayToSlice {
                    array_ptr: Box::new(self.elaborate_expr(*array_ptr, extend_scope)?),
                    len,
                },
                ty,
                span,
            }),

            HirExprKind::MakeSlice { ptr, len } => Ok(HirExpr {
                kind: HirExprKind::MakeSlice {
                    ptr: Box::new(self.elaborate_expr(*ptr, None)?),
                    len: Box::new(self.elaborate_expr(*len, None)?),
                },
                ty,
                span,
            }),

            HirExprKind::DropBoxDyn(e) => Ok(HirExpr {
                kind: HirExprKind::DropBoxDyn(Box::new(self.elaborate_expr(*e, None)?)),
                ty,
                span,
            }),

            HirExprKind::SliceLen(e) => Ok(HirExpr {
                kind: HirExprKind::SliceLen(Box::new(self.elaborate_expr(*e, None)?)),
                ty,
                span,
            }),

            HirExprKind::SlicePtr(e) => Ok(HirExpr {
                kind: HirExprKind::SlicePtr(Box::new(self.elaborate_expr(*e, None)?)),
                ty,
                span,
            }),

            HirExprKind::CallDirect { callee, args } => {
                let mut eargs = Vec::with_capacity(args.len());
                for a in args {
                    eargs.push(self.elaborate_expr(a, None)?);
                }
                Ok(HirExpr {
                    kind: HirExprKind::CallDirect {
                        callee,
                        args: eargs,
                    },
                    ty,
                    span,
                })
            }

            HirExprKind::CallExtern { callee, args } => {
                let mut eargs = Vec::with_capacity(args.len());
                for a in args {
                    eargs.push(self.elaborate_expr(a, None)?);
                }
                Ok(HirExpr {
                    kind: HirExprKind::CallExtern {
                        callee,
                        args: eargs,
                    },
                    ty,
                    span,
                })
            }

            HirExprKind::CallIndirect { callee, args } => {
                let ec = self.elaborate_expr(*callee, None)?;
                let mut eargs = Vec::with_capacity(args.len());
                for a in args {
                    eargs.push(self.elaborate_expr(a, None)?);
                }
                Ok(HirExpr {
                    kind: HirExprKind::CallIndirect {
                        callee: Box::new(ec),
                        args: eargs,
                    },
                    ty,
                    span,
                })
            }

            HirExprKind::DynMethodCall {
                receiver,
                slot,
                args,
                param_tys,
                ret_ty,
            } => {
                let er = self.elaborate_expr(*receiver, None)?;
                let mut eargs = Vec::with_capacity(args.len());
                for a in args {
                    eargs.push(self.elaborate_expr(a, None)?);
                }
                Ok(HirExpr {
                    kind: HirExprKind::DynMethodCall {
                        receiver: Box::new(er),
                        slot,
                        args: eargs,
                        param_tys,
                        ret_ty,
                    },
                    ty,
                    span,
                })
            }

            HirExprKind::StructInit { fields } => {
                let mut out = Vec::with_capacity(fields.len());
                for (idx, fe) in fields {
                    out.push((idx, self.elaborate_expr(fe, extend_scope)?));
                }
                Ok(HirExpr {
                    kind: HirExprKind::StructInit { fields: out },
                    ty,
                    span,
                })
            }

            HirExprKind::UnionInit { field_idx, value } => Ok(HirExpr {
                kind: HirExprKind::UnionInit {
                    field_idx,
                    value: Box::new(self.elaborate_expr(*value, extend_scope)?),
                },
                ty,
                span,
            }),

            HirExprKind::EnumInit {
                variant_idx,
                discriminant,
                fields,
            } => {
                let mut out = Vec::with_capacity(fields.len());
                for (idx, fe) in fields {
                    out.push((idx, self.elaborate_expr(fe, extend_scope)?));
                }
                Ok(HirExpr {
                    kind: HirExprKind::EnumInit {
                        variant_idx,
                        discriminant,
                        fields: out,
                    },
                    ty,
                    span,
                })
            }

            HirExprKind::TupleInit(elems) => {
                let mut out = Vec::with_capacity(elems.len());
                for e in elems {
                    out.push(self.elaborate_expr(e, extend_scope)?);
                }
                Ok(HirExpr {
                    kind: HirExprKind::TupleInit(out),
                    ty,
                    span,
                })
            }

            HirExprKind::ArrayInit(elems) => {
                let mut out = Vec::with_capacity(elems.len());
                for e in elems {
                    out.push(self.elaborate_expr(e, extend_scope)?);
                }
                Ok(HirExpr {
                    kind: HirExprKind::ArrayInit(out),
                    ty,
                    span,
                })
            }

            HirExprKind::ArrayRepeat { value, len } => Ok(HirExpr {
                kind: HirExprKind::ArrayRepeat {
                    value: Box::new(self.elaborate_expr(*value, extend_scope)?),
                    len,
                },
                ty,
                span,
            }),

            HirExprKind::BuiltinInt { op, lhs, rhs } => Ok(HirExpr {
                kind: HirExprKind::BuiltinInt {
                    op,
                    lhs: Box::new(self.elaborate_expr(*lhs, None)?),
                    rhs: match rhs {
                        Some(r) => Some(Box::new(self.elaborate_expr(*r, None)?)),
                        None => None,
                    },
                },
                ty,
                span,
            }),

            HirExprKind::BuiltinFloat { op, lhs, rhs } => Ok(HirExpr {
                kind: HirExprKind::BuiltinFloat {
                    op,
                    lhs: Box::new(self.elaborate_expr(*lhs, None)?),
                    rhs: match rhs {
                        Some(r) => Some(Box::new(self.elaborate_expr(*r, None)?)),
                        None => None,
                    },
                },
                ty,
                span,
            }),

            HirExprKind::FormatPrint {
                stderr,
                newline,
                fmt,
                args,
            } => {
                let mut eargs = Vec::with_capacity(args.len());
                for a in args {
                    eargs.push(self.elaborate_borrowed_macro_arg(a)?);
                }
                Ok(HirExpr {
                    kind: HirExprKind::FormatPrint {
                        stderr,
                        newline,
                        fmt,
                        args: eargs,
                    },
                    ty,
                    span,
                })
            }

            HirExprKind::Panic { fmt, args } => {
                let mut eargs = Vec::with_capacity(args.len());
                for a in args {
                    eargs.push(self.elaborate_borrowed_macro_arg(a)?);
                }
                Ok(HirExpr {
                    kind: HirExprKind::Panic { fmt, args: eargs },
                    ty,
                    span,
                })
            }

            HirExprKind::AssertEq {
                is_ne,
                lhs,
                rhs,
                msg,
            } => Ok(HirExpr {
                kind: HirExprKind::AssertEq {
                    is_ne,
                    lhs: Box::new(self.elaborate_borrowed_macro_arg(*lhs)?),
                    rhs: Box::new(self.elaborate_borrowed_macro_arg(*rhs)?),
                    msg,
                },
                ty,
                span,
            }),

            other => Ok(HirExpr {
                kind: other,
                ty,
                span,
            }),
        }
    }
}
