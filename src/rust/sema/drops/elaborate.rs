//! Dynamic drop-flag tracking and HIR block/statement/expression drop elaboration.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec;
use alloc::vec::Vec;

use super::places::{
    collect_partial_move_locals, collect_pat_bindings, emit_guarded_drop, extract_local_place_path,
    pat_moved_field_indices,
};
use crate::rust::ast::UnaryOp;
use crate::rust::diag::RustError;
use crate::rust::hir::*;
use crate::rust::sema::Sema;
use crate::rust::span::Span;
use crate::rust::types::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum PlaceStep {
    Field {
        field_idx: usize,
        offset: u64,
        is_packed: bool,
        ty: TypeId,
    },
    DerefBox {
        ptr_ty: TypeId,
        inner_ty: TypeId,
    },
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum PathKey {
    Field(usize),
    DerefBox,
}

impl PlaceStep {
    pub(super) fn key(self) -> PathKey {
        match self {
            Self::Field { field_idx, .. } => PathKey::Field(field_idx),
            Self::DerefBox { .. } => PathKey::DerefBox,
        }
    }
}

#[derive(Clone)]
pub(crate) struct FieldDropSlot {
    pub(crate) path: Vec<PlaceStep>,
    pub(crate) ty: TypeId,
    pub(crate) flag: LocalId,
    pub(crate) drop_fn: FnId,
}

#[derive(Clone)]
pub(crate) struct BoxFreeSlot {
    pub(crate) path: Vec<PlaceStep>,
    pub(crate) ptr_ty: TypeId,
    pub(crate) inner_ty: TypeId,
    pub(crate) flag: LocalId,
}

#[derive(Clone)]
pub(crate) enum LocalDropInfo {
    Whole {
        ty: TypeId,
        flag: LocalId,
        drop_fn: FnId,
    },
    Fields {
        ty: TypeId,
        fields: Vec<FieldDropSlot>,
        box_frees: Vec<BoxFreeSlot>,
    },
}

pub(super) fn path_starts_with(steps: &[PlaceStep], prefix: &[PathKey]) -> bool {
    steps.len() >= prefix.len() && steps.iter().zip(prefix.iter()).all(|(s, &p)| s.key() == p)
}

pub(crate) fn build_place_expr(
    lid: LocalId,
    root_ty: TypeId,
    path: &[PlaceStep],
    span: Span,
) -> HirExpr {
    let mut place = HirExpr {
        kind: HirExprKind::Local(lid),
        ty: root_ty,
        span,
    };
    for &step in path {
        place = match step {
            PlaceStep::Field {
                field_idx,
                offset,
                is_packed,
                ty,
            } => HirExpr {
                kind: HirExprKind::Field {
                    base: Box::new(place),
                    field_idx,
                    offset,
                    is_packed,
                },
                ty,
                span,
            },
            PlaceStep::DerefBox { ptr_ty, inner_ty } => {
                let ptr_expr = HirExpr {
                    kind: HirExprKind::Field {
                        base: Box::new(place),
                        field_idx: 0,
                        offset: 0,
                        is_packed: false,
                    },
                    ty: ptr_ty,
                    span,
                };
                HirExpr {
                    kind: HirExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: Box::new(ptr_expr),
                    },
                    ty: inner_ty,
                    span,
                }
            }
        };
    }
    place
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
        let orig_locals: Vec<(LocalId, TypeId, bool, Span)> = hfn
            .locals
            .iter()
            .map(|l| (l.id, l.ty, l.is_param, l.span))
            .collect();
        let async_cap_set: BTreeSet<LocalId> = hfn
            .async_meta
            .as_ref()
            .map(|m| m.capture_locals.iter().map(|&(l, _)| l).collect())
            .unwrap_or_default();
        let mut elab = Self {
            sema,
            hfn,
            drop_info: BTreeMap::new(),
            flag_inits: Vec::new(),
            scopes: Vec::new(),
            if_cond_target_scope: None,
        };
        for (lid, lty, is_param, lspan) in orig_locals {
            if !elab.sema.type_needs_drop(lty) {
                continue;
            }
            let init_live = is_param || async_cap_set.contains(&lid);
            if let Some(deref_boxes) = partial_locals.get(&lid)
                && let Some(info) =
                    elab.alloc_field_drop_info(lty, init_live, deref_boxes, lspan)?
            {
                elab.drop_info.insert(lid, info);
                continue;
            }
            if let Some(df) = elab.sema.get_or_create_drop_glue(lty, lspan)? {
                let flag = elab.alloc_flag(init_live, lspan);
                elab.drop_info.insert(
                    lid,
                    LocalDropInfo::Whole {
                        ty: lty,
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
        name: LocalName,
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
            lives: Lives::Block,
            span,
        });
        id
    }

    pub(super) fn alloc_flag(&mut self, init_val: bool, span: Span) -> LocalId {
        let id = self.alloc_local(LocalName::temp("dflag"), TY_BOOL, true, span);
        self.flag_inits.push((id, init_val));
        id
    }

    #[allow(clippy::too_many_arguments)]
    fn collect_leaf_field_slots(
        &mut self,
        ty: TypeId,
        prefix: &mut Vec<PlaceStep>,
        init_live: bool,
        deref_boxes: &BTreeSet<Vec<PathKey>>,
        span: Span,
        out: &mut Vec<FieldDropSlot>,
        box_frees: &mut Vec<BoxFreeSlot>,
    ) -> Result<(), RustError> {
        let prefix_keys: Vec<PathKey> = prefix.iter().map(|s| s.key()).collect();
        if let Some(inner_ty) = self.sema.box_inner_ty(ty)
            && !self.sema.types.is_unsized(inner_ty)
            && deref_boxes.contains(&prefix_keys)
            && let TypeKind::Struct(st) = self.sema.types.get(ty).clone()
            && !st.fields.is_empty()
        {
            let ptr_ty = st.fields[0].ty;
            let box_path = prefix.clone();
            prefix.push(PlaceStep::DerefBox { ptr_ty, inner_ty });
            let inner_keys: Vec<PathKey> = prefix.iter().map(|s| s.key()).collect();
            let split_inner = (self.sema.box_inner_ty(inner_ty).is_some()
                && deref_boxes.contains(&inner_keys))
                || (!self.sema.has_explicit_drop_impl(inner_ty)
                    && !self.sema.is_no_drop_wrapper(inner_ty)
                    && matches!(
                        self.sema.types.get(inner_ty),
                        TypeKind::Struct(_) | TypeKind::Tuple(_)
                    ));
            if split_inner {
                self.collect_leaf_field_slots(
                    inner_ty,
                    prefix,
                    init_live,
                    deref_boxes,
                    span,
                    out,
                    box_frees,
                )?;
            } else if self.sema.type_needs_drop(inner_ty)
                && let Some(df) = self.sema.get_or_create_drop_glue(inner_ty, span)?
            {
                let flag = self.alloc_flag(init_live, span);
                out.push(FieldDropSlot {
                    path: prefix.clone(),
                    ty: inner_ty,
                    flag,
                    drop_fn: df,
                });
            }
            prefix.pop();
            let flag = self.alloc_flag(init_live, span);
            box_frees.push(BoxFreeSlot {
                path: box_path,
                ptr_ty,
                inner_ty,
                flag,
            });
            return Ok(());
        }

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
            prefix.push(PlaceStep::Field {
                field_idx: idx,
                offset: off,
                is_packed: packed,
                ty: fty,
            });
            let cur_keys: Vec<PathKey> = prefix.iter().map(|s| s.key()).collect();
            let split_box =
                self.sema.box_inner_ty(fty).is_some() && deref_boxes.contains(&cur_keys);
            if split_box
                || (!self.sema.has_explicit_drop_impl(fty)
                    && !self.sema.is_no_drop_wrapper(fty)
                    && matches!(
                        self.sema.types.get(fty),
                        TypeKind::Struct(_) | TypeKind::Tuple(_)
                    ))
            {
                self.collect_leaf_field_slots(
                    fty,
                    prefix,
                    init_live,
                    deref_boxes,
                    span,
                    out,
                    box_frees,
                )?;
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
        deref_boxes: &BTreeSet<Vec<PathKey>>,
        span: Span,
    ) -> Result<Option<LocalDropInfo>, RustError> {
        let is_deref_box = self.sema.box_inner_ty(ty).is_some_and(|inner| {
            !self.sema.types.is_unsized(inner) && deref_boxes.contains(&Vec::new())
        });
        if !is_deref_box {
            if self.sema.has_explicit_drop_impl(ty) || self.sema.is_no_drop_wrapper(ty) {
                return Ok(None);
            }
            if !matches!(
                self.sema.types.get(ty),
                TypeKind::Struct(_) | TypeKind::Tuple(_)
            ) {
                return Ok(None);
            }
        }
        let mut slots = Vec::new();
        let mut box_frees = Vec::new();
        let mut prefix = Vec::new();
        self.collect_leaf_field_slots(
            ty,
            &mut prefix,
            init_live,
            deref_boxes,
            span,
            &mut slots,
            &mut box_frees,
        )?;
        if slots.is_empty() && box_frees.is_empty() {
            return Ok(None);
        }
        Ok(Some(LocalDropInfo::Fields {
            ty,
            fields: slots,
            box_frees,
        }))
    }

    pub(super) fn register_temp_local(
        &mut self,
        ty: TypeId,
        per_field: bool,
        scope_idx: usize,
        span: Span,
    ) -> Result<LocalId, RustError> {
        let lid = self.alloc_local(LocalName::temp("dtmp"), ty, true, span);
        let empty = BTreeSet::new();
        if per_field && let Some(info) = self.alloc_field_drop_info(ty, false, &empty, span)? {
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
        let mut param_locals: Vec<LocalId> = self
            .hfn
            .params
            .iter()
            .map(|(lid, _)| *lid)
            .filter(|lid| self.drop_info.contains_key(lid))
            .collect();
        if let Some(meta) = &self.hfn.async_meta {
            for &(lid, _) in &meta.capture_locals {
                if self.drop_info.contains_key(&lid) && !param_locals.contains(&lid) {
                    param_locals.push(lid);
                }
            }
        }

        self.scopes.push(DropScope {
            kind: ScopeKind::FnRoot,
            locals: param_locals,
        });

        let body = core::mem::replace(
            &mut self.hfn.body,
            HirBlock {
                stmts: Vec::new(),
                tail: None,
                ty: TY_UNIT,
                span,
            },
        );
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
                    pat: Box::new(HirPat {
                        kind: HirPatKind::Binding {
                            local: flid,
                            by_ref: false,
                            subpat: None,
                        },
                        ty: TY_BOOL,
                        span,
                    }),
                    init: Some(Box::new(HirExpr {
                        kind: HirExprKind::BoolLit(init_val),
                        ty: TY_BOOL,
                        span,
                    })),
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
            LocalDropInfo::Fields {
                fields, box_frees, ..
            } => fields
                .iter()
                .map(|f| assign_flag(f.flag))
                .chain(box_frees.iter().map(|bf| assign_flag(bf.flag)))
                .collect(),
        }
    }

    pub(super) fn set_field_path_live_stmts(
        &self,
        lid: LocalId,
        path: &[PathKey],
        live: bool,
        span: Span,
    ) -> Vec<HirStmt> {
        let Some(LocalDropInfo::Fields {
            fields, box_frees, ..
        }) = self.drop_info.get(&lid)
        else {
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
        let mut out = Vec::new();
        for slot in fields {
            if path_starts_with(&slot.path, path) {
                out.push(assign_flag(slot.flag));
            }
        }
        for bf in box_frees {
            if path_starts_with(&bf.path, path) {
                out.push(assign_flag(bf.flag));
            }
        }
        out
    }

    pub(super) fn emit_box_free_stmt(
        &mut self,
        lid: LocalId,
        root_ty: TypeId,
        bf: &BoxFreeSlot,
        span: Span,
    ) -> Option<HirStmt> {
        if self.sema.types.size_of(bf.inner_ty) == 0 {
            return None;
        }
        let free_eid = self.sema.resolve_core_alloc_free()?;
        let u8_ptr = self.sema.types.intern_ptr(true, crate::rust::types::TY_U8);
        let box_place = build_place_expr(lid, root_ty, &bf.path, span);
        let ptr_field = HirExpr {
            kind: HirExprKind::Field {
                base: Box::new(box_place),
                field_idx: 0,
                offset: 0,
                is_packed: false,
            },
            ty: bf.ptr_ty,
            span,
        };
        let ptr_u8 = HirExpr {
            kind: HirExprKind::Cast {
                expr: Box::new(ptr_field),
            },
            ty: u8_ptr,
            span,
        };
        let free_arg = self.sema.adjust_free_ptr_expr(ptr_u8, bf.inner_ty, span);
        let call = HirStmt::Expr {
            expr: HirExpr {
                kind: HirExprKind::CallExtern {
                    callee: free_eid,
                    args: vec![free_arg],
                },
                ty: TY_UNIT,
                span,
            },
            span,
        };
        Some(emit_guarded_drop(bf.flag, call, span))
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
            LocalDropInfo::Fields {
                ty,
                fields,
                box_frees,
            } => {
                let mut out = Vec::with_capacity(fields.len() + box_frees.len());
                for f in fields {
                    let ref_ty = self.sema.types.intern_ref(true, f.ty);
                    let ptr_ty = self.sema.types.intern_ptr(true, f.ty);
                    let fplace = build_place_expr(lid, ty, &f.path, span);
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
                for bf in &box_frees {
                    if let Some(st) = self.emit_box_free_stmt(lid, ty, bf, span) {
                        out.push(st);
                    }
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
            let rlid = self.alloc_local(LocalName::temp("blk_ret"), rty, false, span);
            blk.stmts.push(HirStmt::Let {
                pat: Box::new(HirPat {
                    kind: HirPatKind::Binding {
                        local: rlid,
                        by_ref: false,
                        subpat: None,
                    },
                    ty: rty,
                    span,
                }),
                init: Some(tail),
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
        // Synthetic `vec![...]` blocks expand to `{ let mut __vec_lit = ...; __vec_lit.push(e); __vec_lit }`.
        // In Rust (`<[_]>::into_vec(Box::new([...]))`), temporaries inside element expressions live until
        // the enclosing temporary/extended scope, not just each inner `.push(...)` statement.
        let vec_outer_temp = blk.tail.as_deref().and_then(|t| {
            if let HirExprKind::Local(lid) = t.kind
                && self.hfn.locals[lid.0 as usize]
                    .name
                    .is_temp(&["$vec_lit", "$vec_buf", "$v"])
            {
                Some(tail_extend.unwrap_or_else(|| self.current_temp_scope()))
            } else {
                None
            }
        });
        // Where the variables of `super let` live.
        let super_scope = tail_extend.unwrap_or_else(|| self.current_temp_scope());
        let block_scope_idx = self.scopes.len();
        self.scopes.push(DropScope {
            kind,
            locals: Vec::new(),
        });

        let mut out_stmts = Vec::new();
        for stmt in blk.stmts {
            let scopes = (block_scope_idx, super_scope);
            self.elaborate_stmt(stmt, scopes, vec_outer_temp, &mut out_stmts)?;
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
                let rlid = self.alloc_local(LocalName::temp("tail_res"), rty, false, tspan);
                out_stmts.push(HirStmt::Let {
                    pat: Box::new(HirPat {
                        kind: HirPatKind::Binding {
                            local: rlid,
                            by_ref: false,
                            subpat: None,
                        },
                        ty: rty,
                        span: tspan,
                    }),
                    init: Some(Box::new(etail)),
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
        (block_scope_idx, super_scope): (usize, usize),
        outer_temp_scope: Option<usize>,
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
                            pat: Box::new(HirPat {
                                kind: HirPatKind::Binding {
                                    local: tmp,
                                    by_ref: false,
                                    subpat: None,
                                },
                                ty: tmp_ty,
                                span,
                            }),
                            init: Some(Box::new(ee)),
                            span,
                        });
                        out.extend(self.set_local_live_stmts(tmp, true, span));
                    } else {
                        out.push(HirStmt::Expr { expr: ee, span });
                    }
                }
                if let Some(outer_t) = outer_temp_scope {
                    let tlocs = core::mem::take(&mut self.scopes[temp_idx].locals);
                    self.scopes[outer_t].locals.extend(tlocs);
                    self.scopes.pop();
                } else {
                    let tdrops = self.emit_scope_drops(temp_idx, span);
                    self.scopes.pop();
                    out.extend(tdrops);
                }
            }
            HirStmt::StorageDead { .. } | HirStmt::LetElse(_) => out.push(stmt),
            HirStmt::Let { pat, init, span } => {
                let is_super = pat.any(&mut |p| {
                    matches!(p.kind, HirPatKind::Binding { local, .. }
                        if self.hfn.locals[local.0 as usize].lives != Lives::Block)
                });
                let block_scope_idx = if is_super {
                    super_scope
                } else {
                    block_scope_idx
                };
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
                let init_expr = *init_expr;

                let is_for_scrutinee = matches!(
                    &pat.kind,
                    HirPatKind::Binding {
                        local,
                        by_ref: false,
                        subpat: None,
                    } if self.hfn.locals[local.0 as usize]
                        .name
                        .is_temp(&["for_iter", "for_sl", "for_arr", "for_vec", "for_rng"])
                );
                // `super let` opens no scope for temporaries.
                let temp_idx = if is_super {
                    self.current_temp_scope()
                } else {
                    self.scopes.push(DropScope {
                        kind: ScopeKind::Temp,
                        locals: Vec::new(),
                    });
                    self.scopes.len() - 1
                };

                match &pat.kind {
                    HirPatKind::Binding {
                        local: lid,
                        by_ref: false,
                        subpat: None,
                    } => {
                        let lid = *lid;
                        let is_vec_val = outer_temp_scope.is_some()
                            && self.hfn.locals[lid.0 as usize].name.is_temp(&["$vec_val"]);
                        let init_extend = if is_vec_val {
                            outer_temp_scope
                        } else {
                            Some(block_scope_idx)
                        };
                        let einit = self.elaborate_expr(init_expr, init_extend)?;
                        out.push(HirStmt::Let {
                            pat,
                            init: Some(Box::new(einit)),
                            span,
                        });
                        if is_for_scrutinee {
                            let tlocs = core::mem::take(&mut self.scopes[temp_idx].locals);
                            self.scopes[block_scope_idx].locals.extend(tlocs);
                        } else if is_vec_val && let Some(outer_t) = outer_temp_scope {
                            let tlocs = core::mem::take(&mut self.scopes[temp_idx].locals);
                            self.scopes[outer_t].locals.extend(tlocs);
                        }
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
                                init: Some(Box::new(pe)),
                                span,
                            });
                        } else {
                            let einit = self.elaborate_expr(init_expr, Some(block_scope_idx))?;
                            if self.sema.type_needs_drop(einit.ty) {
                                let tmp =
                                    self.register_temp_local(einit.ty, false, temp_idx, span)?;
                                let tty = einit.ty;
                                out.push(HirStmt::Let {
                                    pat: Box::new(HirPat {
                                        kind: HirPatKind::Binding {
                                            local: tmp,
                                            by_ref: false,
                                            subpat: None,
                                        },
                                        ty: tty,
                                        span,
                                    }),
                                    init: Some(Box::new(einit)),
                                    span,
                                });
                                out.extend(self.set_local_live_stmts(tmp, true, span));
                            } else {
                                out.push(HirStmt::Let {
                                    pat,
                                    init: Some(Box::new(einit)),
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
                                HirExprKind::Local(l) => Some((*l, Vec::new())),
                                _ => extract_local_place_path(self.sema, &init_expr),
                            };
                            let pe = self.elaborate_place_subexprs(init_expr)?;
                            let moved_fields = pat_moved_field_indices(&pat, &self.drop_info);
                            out.push(HirStmt::Let {
                                pat,
                                init: Some(Box::new(pe)),
                                span,
                            });
                            for &(lid, _) in &by_val_locals {
                                if self.drop_info.contains_key(&lid) {
                                    out.extend(self.set_local_live_stmts(lid, true, span));
                                    self.scopes[block_scope_idx].locals.push(lid);
                                }
                            }
                            if any_drop_by_val && let Some((sl, base_path)) = src_place {
                                self.clear_moved_from_pat(sl, &base_path, &moved_fields, span, out);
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
                                    pat: Box::new(HirPat {
                                        kind: HirPatKind::Binding {
                                            local: tmp,
                                            by_ref: false,
                                            subpat: None,
                                        },
                                        ty: tty,
                                        span,
                                    }),
                                    init: Some(Box::new(einit)),
                                    span,
                                });
                                out.extend(self.set_local_live_stmts(tmp, true, span));
                                out.push(HirStmt::Let {
                                    pat,
                                    init: Some(Box::new(HirExpr {
                                        kind: HirExprKind::Local(tmp),
                                        ty: tty,
                                        span,
                                    })),
                                    span,
                                });
                                for &(lid, _) in &by_val_locals {
                                    if self.drop_info.contains_key(&lid) {
                                        out.extend(self.set_local_live_stmts(lid, true, span));
                                        self.scopes[block_scope_idx].locals.push(lid);
                                    }
                                }
                                if any_drop_by_val {
                                    self.clear_moved_from_pat(tmp, &[], &moved_fields, span, out);
                                }
                            } else {
                                out.push(HirStmt::Let {
                                    pat,
                                    init: Some(Box::new(einit)),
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

                if !is_super {
                    let tdrops = self.emit_scope_drops(temp_idx, span);
                    self.scopes.pop();
                    out.extend(tdrops);
                }
            }
        }
        Ok(())
    }

    pub(super) fn clear_moved_from_pat(
        &self,
        src: LocalId,
        base_path: &[PathKey],
        moved_fields: &[usize],
        span: Span,
        out: &mut Vec<HirStmt>,
    ) {
        match self.drop_info.get(&src) {
            Some(LocalDropInfo::Fields { .. }) => {
                if !moved_fields.is_empty() {
                    let mut any = false;
                    for &fidx in moved_fields {
                        let mut full = base_path.to_vec();
                        full.push(PathKey::Field(fidx));
                        let cs = self.set_field_path_live_stmts(src, &full, false, span);
                        if !cs.is_empty() {
                            any = true;
                            out.extend(cs);
                        }
                    }
                    if !any {
                        if !base_path.is_empty() {
                            let cs = self.set_field_path_live_stmts(src, base_path, false, span);
                            if !cs.is_empty() {
                                out.extend(cs);
                                return;
                            }
                        }
                        out.extend(self.set_local_live_stmts(src, false, span));
                    }
                } else if !base_path.is_empty() {
                    let cs = self.set_field_path_live_stmts(src, base_path, false, span);
                    if !cs.is_empty() {
                        out.extend(cs);
                    } else {
                        out.extend(self.set_local_live_stmts(src, false, span));
                    }
                } else {
                    out.extend(self.set_local_live_stmts(src, false, span));
                    if !self.hfn.locals[src.0 as usize].is_param && self.hfn.async_meta.is_none() {
                        out.push(HirStmt::StorageDead { local: src, span });
                    }
                }
            }
            Some(_) => {
                out.extend(self.set_local_live_stmts(src, false, span));
                if !self.hfn.locals[src.0 as usize].is_param && self.hfn.async_meta.is_none() {
                    out.push(HirStmt::StorageDead { local: src, span });
                }
            }
            None => {}
        }
    }

    pub(super) fn elaborate_place_subexprs(&mut self, expr: HirExpr) -> Result<HirExpr, RustError> {
        self.elaborate_place_subexprs_ext(expr, None)
    }

    pub(super) fn elaborate_place_subexprs_ext(
        &mut self,
        expr: HirExpr,
        extend_scope: Option<usize>,
    ) -> Result<HirExpr, RustError> {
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
                    base: Box::new(self.elaborate_place_subexprs_ext(*base, extend_scope)?),
                    field_idx,
                    offset,
                    is_packed,
                },
                ty,
                span,
            }),
            HirExprKind::UnionField { base, field_idx } => Ok(HirExpr {
                kind: HirExprKind::UnionField {
                    base: Box::new(self.elaborate_place_subexprs_ext(*base, extend_scope)?),
                    field_idx,
                },
                ty,
                span,
            }),
            HirExprKind::Index { base, index } => {
                let ebase = if self.is_hir_place_expr(&base) {
                    self.elaborate_place_subexprs_ext(*base, extend_scope)?
                } else {
                    self.elaborate_expr(*base, extend_scope)?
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
                    expr: Box::new(self.elaborate_expr(*inner, extend_scope)?),
                },
                ty,
                span,
            }),
            HirExprKind::Await(aw) => {
                let HirAwait {
                    into_fut,
                    fut_ty,
                    poll_fn,
                    poll_dyn_slot,
                    poll_ret_ty,
                    await_idx,
                    cancel: _,
                } = *aw;
                let efut = self.elaborate_expr(*into_fut, None)?;
                Ok(HirExpr {
                    kind: HirExprKind::Await(Box::new(HirAwait {
                        cancel: HirBlock::empty(Span::DUMMY),
                        into_fut: Box::new(efut),
                        fut_ty,
                        poll_fn,
                        poll_dyn_slot,
                        poll_ret_ty,
                        await_idx,
                    })),
                    ty,
                    span,
                })
            }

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
                    let mv = self.alloc_local(LocalName::temp("mv"), ty, false, span);
                    let mut stmts = vec![HirStmt::Let {
                        pat: Box::new(HirPat {
                            kind: HirPatKind::Binding {
                                local: mv,
                                by_ref: false,
                                subpat: None,
                            },
                            ty,
                            span,
                        }),
                        init: Some(Box::new(HirExpr {
                            kind: HirExprKind::Local(lid),
                            ty,
                            span,
                        })),
                        span,
                    }];
                    stmts.extend(self.set_local_live_stmts(lid, false, span));
                    if !self.hfn.locals[lid.0 as usize].is_param && self.hfn.async_meta.is_none() {
                        stmts.push(HirStmt::StorageDead { local: lid, span });
                    }
                    return Ok(HirExpr {
                        kind: HirExprKind::Block {
                            label_id: None,
                            block: Box::new(HirBlock {
                                stmts,
                                tail: Some(Box::new(HirExpr {
                                    kind: HirExprKind::Local(mv),
                                    ty,
                                    span,
                                })),
                                ty,
                                span,
                            }),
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

            // Borrowing `&expr` / `&mut expr` / `&raw const expr` / `&raw mut expr`:
            // place borrows don't move; rvalue borrows materialize into a temporary
            // (extended to `extend_scope` if in `let`-extending position!).
            HirExprKind::Unary {
                op:
                    op @ (UnaryOp::AddrOf
                    | UnaryOp::AddrOfMut
                    | UnaryOp::RawAddrOfConst
                    | UnaryOp::RawAddrOfMut),
                expr: inner,
            } => {
                let ext = if matches!(op, UnaryOp::AddrOf | UnaryOp::AddrOfMut) {
                    extend_scope
                } else {
                    None
                };
                self.elaborate_addr_of(op, *inner, ty, ext, span)
            }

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
                                || extract_local_place_path(self.sema, base)
                                    .is_some_and(|(l, _)| self.drop_info.contains_key(&l)))
                ) =>
            {
                let HirExprKind::Field { base, .. } = &inner.kind else {
                    unreachable!()
                };
                let (blid, bpath) = match base.kind {
                    HirExprKind::Local(l) => (l, Vec::new()),
                    _ => extract_local_place_path(self.sema, base).unwrap(),
                };
                let has_box_free_slot = matches!(
                    self.drop_info.get(&blid),
                    Some(LocalDropInfo::Fields { box_frees, .. })
                        if box_frees.iter().any(|bf| {
                            bf.path.len() == bpath.len()
                                && bf.path.iter().zip(bpath.iter()).all(|(s, k)| s.key() == *k)
                        })
                );
                let mv = self.alloc_local(LocalName::temp("box_mv"), ty, false, span);
                let mut stmts = vec![HirStmt::Let {
                    pat: Box::new(HirPat {
                        kind: HirPatKind::Binding {
                            local: mv,
                            by_ref: false,
                            subpat: None,
                        },
                        ty,
                        span,
                    }),
                    init: Some(Box::new(HirExpr {
                        kind: HirExprKind::Unary {
                            op: UnaryOp::Deref,
                            expr: inner.clone(),
                        },
                        ty,
                        span,
                    })),
                    span,
                }];
                if has_box_free_slot {
                    // Shallowly-initialized `Box`: keep the allocation alive so a subsequent
                    // `*b = new_val` reuses it; `BoxFreeSlot` frees it at scope exit otherwise.
                    let mut deref_path = bpath;
                    deref_path.push(PathKey::DerefBox);
                    stmts.extend(self.set_field_path_live_stmts(blid, &deref_path, false, span));
                } else {
                    if self.sema.types.size_of(ty) > 0
                        && let Some(free_eid) = self.sema.resolve_core_alloc_free()
                    {
                        let u8_ptr = self.sema.types.intern_ptr(true, crate::rust::types::TY_U8);
                        let ptr_u8 = HirExpr {
                            kind: HirExprKind::Cast { expr: inner },
                            ty: u8_ptr,
                            span,
                        };
                        let free_arg = self.sema.adjust_free_ptr_expr(ptr_u8, ty, span);
                        stmts.push(HirStmt::Expr {
                            expr: HirExpr {
                                kind: HirExprKind::CallExtern {
                                    callee: free_eid,
                                    args: vec![free_arg],
                                },
                                ty: TY_UNIT,
                                span,
                            },
                            span,
                        });
                    }
                    if bpath.is_empty() {
                        stmts.extend(self.set_local_live_stmts(blid, false, span));
                        if !self.hfn.locals[blid.0 as usize].is_param
                            && self.hfn.async_meta.is_none()
                        {
                            stmts.push(HirStmt::StorageDead { local: blid, span });
                        }
                    } else {
                        stmts.extend(self.set_field_path_live_stmts(blid, &bpath, false, span));
                    }
                }
                Ok(HirExpr {
                    kind: HirExprKind::Block {
                        label_id: None,
                        block: Box::new(HirBlock {
                            stmts,
                            tail: Some(Box::new(HirExpr {
                                kind: HirExprKind::Local(mv),
                                ty,
                                span,
                            })),
                            ty,
                            span,
                        }),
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
                let bptr = self.alloc_local(LocalName::temp("box_ptr"), ptr_ty, false, span);
                let mv = self.alloc_local(LocalName::temp("box_mv"), ty, false, span);
                let bptr_expr = HirExpr {
                    kind: HirExprKind::Local(bptr),
                    ty: ptr_ty,
                    span: ptr_span,
                };
                let mut stmts = vec![
                    HirStmt::Let {
                        pat: Box::new(HirPat {
                            kind: HirPatKind::Binding {
                                local: bptr,
                                by_ref: false,
                                subpat: None,
                            },
                            ty: ptr_ty,
                            span: ptr_span,
                        }),
                        init: Some(Box::new(HirExpr {
                            kind: HirExprKind::Field {
                                base: Box::new(ebase),
                                field_idx,
                                offset,
                                is_packed,
                            },
                            ty: ptr_ty,
                            span: ptr_span,
                        })),
                        span: ptr_span,
                    },
                    HirStmt::Let {
                        pat: Box::new(HirPat {
                            kind: HirPatKind::Binding {
                                local: mv,
                                by_ref: false,
                                subpat: None,
                            },
                            ty,
                            span,
                        }),
                        init: Some(Box::new(HirExpr {
                            kind: HirExprKind::Unary {
                                op: UnaryOp::Deref,
                                expr: Box::new(bptr_expr.clone()),
                            },
                            ty,
                            span,
                        })),
                        span,
                    },
                ];
                if self.sema.types.size_of(ty) > 0
                    && let Some(free_eid) = self.sema.resolve_core_alloc_free()
                {
                    let u8_ptr = self.sema.types.intern_ptr(true, crate::rust::types::TY_U8);
                    let ptr_u8 = HirExpr {
                        kind: HirExprKind::Cast {
                            expr: Box::new(bptr_expr),
                        },
                        ty: u8_ptr,
                        span,
                    };
                    let free_arg = self.sema.adjust_free_ptr_expr(ptr_u8, ty, span);
                    stmts.push(HirStmt::Expr {
                        expr: HirExpr {
                            kind: HirExprKind::CallExtern {
                                callee: free_eid,
                                args: vec![free_arg],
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
                            tail: Some(Box::new(HirExpr {
                                kind: HirExprKind::Local(mv),
                                ty,
                                span,
                            })),
                            ty,
                            span,
                        }),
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
                    if let Some((lid, path)) = extract_local_place_path(self.sema, &fexpr)
                        && self.sema.type_needs_drop(ty)
                    {
                        let clear_stmts = self.set_field_path_live_stmts(lid, &path, false, span);
                        if !clear_stmts.is_empty() {
                            let mv = self.alloc_local(LocalName::temp("mv_f"), ty, false, span);
                            let mut stmts = Vec::with_capacity(1 + clear_stmts.len());
                            stmts.push(HirStmt::Let {
                                pat: Box::new(HirPat {
                                    kind: HirPatKind::Binding {
                                        local: mv,
                                        by_ref: false,
                                        subpat: None,
                                    },
                                    ty,
                                    span,
                                }),
                                init: Some(Box::new(fexpr)),
                                span,
                            });
                            stmts.extend(clear_stmts);
                            return Ok(HirExpr {
                                kind: HirExprKind::Block {
                                    label_id: None,
                                    block: Box::new(HirBlock {
                                        stmts,
                                        tail: Some(Box::new(HirExpr {
                                            kind: HirExprKind::Local(mv),
                                            ty,
                                            span,
                                        })),
                                        ty,
                                        span,
                                    }),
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
                    let mv = self.alloc_local(LocalName::temp("fval"), ty, false, span);
                    let mut stmts = vec![HirStmt::Let {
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
                    }];
                    stmts.extend(self.set_local_live_stmts(tmp, true, span));
                    stmts.push(HirStmt::Let {
                        pat: Box::new(HirPat {
                            kind: HirPatKind::Binding {
                                local: mv,
                                by_ref: false,
                                subpat: None,
                            },
                            ty,
                            span,
                        }),
                        init: Some(Box::new(HirExpr {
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
                        })),
                        span,
                    });
                    if field_needs_drop {
                        let cs = self.set_field_path_live_stmts(
                            tmp,
                            &[PathKey::Field(field_idx)],
                            false,
                            span,
                        );
                        if !cs.is_empty() {
                            stmts.extend(cs);
                        } else {
                            stmts.extend(self.set_local_live_stmts(tmp, false, span));
                        }
                    }
                    return Ok(HirExpr {
                        kind: HirExprKind::Block {
                            label_id: None,
                            block: Box::new(HirBlock {
                                stmts,
                                tail: Some(Box::new(HirExpr {
                                    kind: HirExprKind::Local(mv),
                                    ty,
                                    span,
                                })),
                                ty,
                                span,
                            }),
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
                    }];
                    stmts.extend(self.set_local_live_stmts(tmp, true, span));
                    return Ok(HirExpr {
                        kind: HirExprKind::Block {
                            label_id: None,
                            block: Box::new(HirBlock {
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
                            }),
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
                    self.elaborate_place_subexprs_ext(*base, extend_scope)?
                } else {
                    let b = self.elaborate_expr(*base, extend_scope)?;
                    if self.sema.type_needs_drop(b.ty) {
                        let target = extend_scope.unwrap_or_else(|| self.current_temp_scope());
                        let tmp = self.register_temp_local(b.ty, false, target, span)?;
                        let bty = b.ty;
                        let mut stmts = vec![HirStmt::Let {
                            pat: Box::new(HirPat {
                                kind: HirPatKind::Binding {
                                    local: tmp,
                                    by_ref: false,
                                    subpat: None,
                                },
                                ty: bty,
                                span,
                            }),
                            init: Some(Box::new(b)),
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
                                block: Box::new(HirBlock {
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
                                }),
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
                let nb = self.elaborate_block(*block, ScopeKind::Block(label_id), extend_scope)?;
                Ok(HirExpr {
                    kind: HirExprKind::Block {
                        label_id,
                        block: Box::new(nb),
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
                let chain_scope = self.scopes.len();
                self.scopes.push(DropScope {
                    kind: ScopeKind::Temp,
                    locals: Vec::new(),
                });
                self.if_cond_target_scope = Some(chain_scope);
                let ctemp = self.scopes.len();
                self.scopes.push(DropScope {
                    kind: ScopeKind::Temp,
                    locals: Vec::new(),
                });
                let econd = self.elaborate_expr(*cond, None)?;
                let cdrops = self.emit_scope_drops(ctemp, span);
                self.scopes.pop();
                self.if_cond_target_scope = prev_if_target;

                let has_chain_drops = !self.scopes[chain_scope].locals.is_empty();
                let mut nthen =
                    self.elaborate_block(*then_blk, ScopeKind::Block(None), extend_scope)?;
                let chain_drops = if has_chain_drops {
                    self.emit_scope_drops(chain_scope, span)
                } else {
                    Vec::new()
                };
                if !chain_drops.is_empty() {
                    nthen = self.append_drops_to_block(nthen, chain_drops.clone(), span);
                }
                self.scopes[chain_scope].locals.clear();
                let nelse = match else_expr {
                    Some(ee) => {
                        let eelse = self.elaborate_expr(*ee, extend_scope)?;
                        if chain_drops.is_empty() {
                            Some(Box::new(eelse))
                        } else {
                            let ety = eelse.ty;
                            let mut stmts = chain_drops;
                            let (tail, bty) = if ety == TY_UNIT {
                                stmts.push(HirStmt::Expr { expr: eelse, span });
                                (None, TY_UNIT)
                            } else {
                                (Some(Box::new(eelse)), ety)
                            };
                            Some(Box::new(HirExpr {
                                kind: HirExprKind::Block {
                                    label_id: None,
                                    block: Box::new(HirBlock {
                                        stmts,
                                        tail,
                                        ty: bty,
                                        span,
                                    }),
                                },
                                ty: bty,
                                span,
                            }))
                        }
                    }
                    None => {
                        if chain_drops.is_empty() {
                            None
                        } else {
                            Some(Box::new(HirExpr {
                                kind: HirExprKind::Block {
                                    label_id: None,
                                    block: Box::new(HirBlock {
                                        stmts: chain_drops,
                                        tail: None,
                                        ty: TY_UNIT,
                                        span,
                                    }),
                                },
                                ty: TY_UNIT,
                                span,
                            }))
                        }
                    }
                };
                self.scopes.pop();
                if cdrops.is_empty() {
                    Ok(HirExpr {
                        kind: HirExprKind::If {
                            cond: Box::new(econd),
                            then_blk: Box::new(nthen),
                            else_expr: nelse,
                        },
                        ty,
                        span,
                    })
                } else {
                    let clid = self.alloc_local(LocalName::temp("if_cond"), TY_BOOL, false, span);
                    let mut stmts = vec![HirStmt::Let {
                        pat: Box::new(HirPat {
                            kind: HirPatKind::Binding {
                                local: clid,
                                by_ref: false,
                                subpat: None,
                            },
                            ty: TY_BOOL,
                            span,
                        }),
                        init: Some(Box::new(econd)),
                        span,
                    }];
                    stmts.extend(cdrops);
                    Ok(HirExpr {
                        kind: HirExprKind::Block {
                            label_id: None,
                            block: Box::new(HirBlock {
                                stmts,
                                tail: Some(Box::new(HirExpr {
                                    kind: HirExprKind::If {
                                        cond: Box::new(HirExpr {
                                            kind: HirExprKind::Local(clid),
                                            ty: TY_BOOL,
                                            span,
                                        }),
                                        then_blk: Box::new(nthen),
                                        else_expr: nelse,
                                    },
                                    ty,
                                    span,
                                })),
                                ty,
                                span,
                            }),
                        },
                        ty,
                        span,
                    })
                }
            }

            HirExprKind::Match(m) => {
                let HirMatch {
                    scrutinee,
                    arms,
                    drop_before_else,
                } = *m;
                self.elaborate_match(*scrutinee, arms, drop_before_else, extend_scope, ty, span)
            }

            HirExprKind::Loop { label_id, body } => {
                let nb = self.elaborate_block(*body, ScopeKind::Loop(label_id), None)?;
                Ok(HirExpr {
                    kind: HirExprKind::Loop {
                        label_id,
                        body: Box::new(nb),
                    },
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
                    let rlid = self.alloc_local(LocalName::temp("ret_val"), vty, false, span);
                    stmts.push(HirStmt::Let {
                        pat: Box::new(HirPat {
                            kind: HirPatKind::Binding {
                                local: rlid,
                                by_ref: false,
                                subpat: None,
                            },
                            ty: vty,
                            span,
                        }),
                        init: Some(Box::new(ev)),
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
                        block: Box::new(HirBlock {
                            stmts,
                            tail: None,
                            ty: TY_NEVER,
                            span,
                        }),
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
                    let blid = self.alloc_local(LocalName::temp("brk_val"), vty, false, span);
                    stmts.push(HirStmt::Let {
                        pat: Box::new(HirPat {
                            kind: HirPatKind::Binding {
                                local: blid,
                                by_ref: false,
                                subpat: None,
                            },
                            ty: vty,
                            span,
                        }),
                        init: Some(Box::new(ev)),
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
                        block: Box::new(HirBlock {
                            stmts,
                            tail: None,
                            ty: TY_NEVER,
                            span,
                        }),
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
                        block: Box::new(HirBlock {
                            stmts,
                            tail: None,
                            ty: TY_NEVER,
                            span,
                        }),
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

            HirExprKind::DynUpcast {
                expr: inner,
                vtable_slot,
            } => Ok(HirExpr {
                kind: HirExprKind::DynUpcast {
                    expr: Box::new(self.elaborate_expr(*inner, extend_scope)?),
                    vtable_slot,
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

            HirExprKind::PtrWrite {
                dst,
                val,
                unaligned,
            } => Ok(HirExpr {
                kind: HirExprKind::PtrWrite {
                    dst: Box::new(self.elaborate_expr(*dst, None)?),
                    val: Box::new(self.elaborate_expr(*val, None)?),
                    unaligned,
                },
                ty,
                span,
            }),

            HirExprKind::AtomicOp(ao) => {
                let HirAtomicOpExpr {
                    op,
                    order,
                    ptr,
                    val,
                    val2,
                    elem_ty,
                } = *ao;
                Ok(HirExpr {
                    kind: HirExprKind::AtomicOp(Box::new(HirAtomicOpExpr {
                        op,
                        order,
                        ptr: ptr
                            .map(|p| self.elaborate_expr(*p, None).map(Box::new))
                            .transpose()?,
                        val: val
                            .map(|v| self.elaborate_expr(*v, None).map(Box::new))
                            .transpose()?,
                        val2: val2
                            .map(|v| self.elaborate_expr(*v, None).map(Box::new))
                            .transpose()?,
                        elem_ty,
                    })),
                    ty,
                    span,
                })
            }

            HirExprKind::DropBoxDyn { ptr: e, free_mem } => Ok(HirExpr {
                kind: HirExprKind::DropBoxDyn {
                    ptr: Box::new(self.elaborate_expr(*e, None)?),
                    free_mem,
                },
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
                let extend_recv = extend_scope.filter(|_| {
                    matches!(self.sema.types.get(ty), TypeKind::Ref { .. })
                        && self.sema.fn_sigs.get(callee.0 as usize).is_some_and(|sig| {
                            matches!(
                                sig.head.name.as_str(),
                                "deref"
                                    | "deref_mut"
                                    | "index"
                                    | "index_mut"
                                    | "as_str"
                                    | "as_mut_str"
                                    | "as_slice"
                                    | "as_mut_slice"
                            )
                        })
                        && args.first().is_some_and(|a| {
                            matches!(
                                a.kind,
                                HirExprKind::Unary {
                                    op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                    ..
                                }
                            )
                        })
                });
                let mut eargs = Vec::with_capacity(args.len());
                for (i, a) in args.into_iter().enumerate() {
                    let aext = if i == 0 { extend_recv } else { None };
                    eargs.push(self.elaborate_expr(a, aext)?);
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

            HirExprKind::CallIndirect(ci) => {
                let HirCallIndirect { callee, args } = *ci;
                let ec = self.elaborate_expr(*callee, None)?;
                let mut eargs = Vec::with_capacity(args.len());
                for a in args {
                    eargs.push(self.elaborate_expr(a, None)?);
                }
                Ok(HirExpr {
                    kind: HirExprKind::CallIndirect(Box::new(HirCallIndirect {
                        callee: Box::new(ec),
                        args: eargs,
                    })),
                    ty,
                    span,
                })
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
                let er = self.elaborate_expr(*receiver, None)?;
                let mut eargs = Vec::with_capacity(args.len());
                for a in args {
                    eargs.push(self.elaborate_expr(a, None)?);
                }
                Ok(HirExpr {
                    kind: HirExprKind::DynMethodCall(Box::new(HirDynMethodCall {
                        receiver: Box::new(er),
                        slot,
                        args: eargs,
                        self_param_ty,
                        param_tys,
                        ret_ty,
                    })),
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

            HirExprKind::EnumInit(ei) => {
                let HirEnumInit {
                    variant_idx,
                    discriminant,
                    fields,
                } = *ei;
                let mut out = Vec::with_capacity(fields.len());
                for (idx, fe) in fields {
                    out.push((idx, self.elaborate_expr(fe, extend_scope)?));
                }
                Ok(HirExpr {
                    kind: HirExprKind::EnumInit(Box::new(HirEnumInit {
                        variant_idx,
                        discriminant,
                        fields: out,
                    })),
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

            HirExprKind::InlineAsm(asm) => {
                let HirInlineAsm {
                    template,
                    operands,
                    labels,
                    sym_fns,
                    sym_globals,
                    clobber_regs,
                    clobber_fp_regs,
                    clobber_memory,
                    volatile,
                    noreturn,
                } = *asm;
                let mut eops = Vec::with_capacity(operands.len());
                for op in operands {
                    eops.push(match op {
                        HirAsmOperand::In { reg, expr } => HirAsmOperand::In {
                            reg,
                            expr: self.elaborate_expr(expr, None)?,
                        },
                        HirAsmOperand::Out {
                            reg,
                            late,
                            place,
                            ty: oty,
                        } => HirAsmOperand::Out {
                            reg,
                            late,
                            place: match place {
                                Some(p) => Some(self.elaborate_expr(p, None)?),
                                None => None,
                            },
                            ty: oty,
                        },
                        HirAsmOperand::InOut {
                            reg,
                            late,
                            in_expr,
                            out_place,
                            ty: oty,
                        } => HirAsmOperand::InOut {
                            reg,
                            late,
                            in_expr: self.elaborate_expr(in_expr, None)?,
                            out_place: match out_place {
                                Some(p) => Some(self.elaborate_expr(p, None)?),
                                None => None,
                            },
                            ty: oty,
                        },
                    });
                }
                let mut elabels = Vec::with_capacity(labels.len());
                for blk in labels {
                    elabels.push(self.elaborate_block(blk, ScopeKind::Block(None), None)?);
                }
                Ok(HirExpr {
                    kind: HirExprKind::InlineAsm(Box::new(HirInlineAsm {
                        template,
                        operands: eops,
                        labels: elabels,
                        sym_fns,
                        sym_globals,
                        clobber_regs,
                        clobber_fp_regs,
                        clobber_memory,
                        volatile,
                        noreturn,
                    })),
                    ty,
                    span,
                })
            }

            HirExprKind::NakedAsm(na) => Ok(HirExpr {
                kind: HirExprKind::NakedAsm(na),
                ty,
                span,
            }),

            HirExprKind::FormatPrint(fp) => {
                let HirFormatPrint {
                    stderr,
                    newline,
                    fmt,
                    args,
                } = *fp;
                let mut eargs = Vec::with_capacity(args.len());
                for a in args {
                    eargs.push(self.elaborate_borrowed_macro_arg(a)?);
                }
                Ok(HirExpr {
                    kind: HirExprKind::FormatPrint(Box::new(HirFormatPrint {
                        stderr,
                        newline,
                        fmt,
                        args: eargs,
                    })),
                    ty,
                    span,
                })
            }

            HirExprKind::Panic(p) => {
                let HirPanic { fmt, args } = *p;
                let mut eargs = Vec::with_capacity(args.len());
                for a in args {
                    eargs.push(self.elaborate_borrowed_macro_arg(a)?);
                }
                Ok(HirExpr {
                    kind: HirExprKind::Panic(Box::new(HirPanic { fmt, args: eargs })),
                    ty,
                    span,
                })
            }

            HirExprKind::AssertEq(ae) => {
                let HirAssertEq {
                    is_ne,
                    lhs,
                    rhs,
                    msg,
                } = *ae;
                Ok(HirExpr {
                    kind: HirExprKind::AssertEq(Box::new(HirAssertEq {
                        is_ne,
                        lhs: Box::new(self.elaborate_borrowed_macro_arg(*lhs)?),
                        rhs: Box::new(self.elaborate_borrowed_macro_arg(*rhs)?),
                        msg,
                    })),
                    ty,
                    span,
                })
            }

            HirExprKind::Await(aw) => {
                let HirAwait {
                    into_fut,
                    fut_ty,
                    poll_fn,
                    poll_dyn_slot,
                    poll_ret_ty,
                    await_idx,
                    cancel: _,
                } = *aw;
                let efut = self.elaborate_expr(*into_fut, None)?;
                Ok(HirExpr {
                    kind: HirExprKind::Await(Box::new(HirAwait {
                        cancel: HirBlock::empty(Span::DUMMY),
                        into_fut: Box::new(efut),
                        fut_ty,
                        poll_fn,
                        poll_dyn_slot,
                        poll_ret_ty,
                        await_idx,
                    })),
                    ty,
                    span,
                })
            }

            other => Ok(HirExpr {
                kind: other,
                ty,
                span,
            }),
        }
    }
}
