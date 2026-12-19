//! True suspending/resuming `async` / `.await` coroutine state-machine lowering.
//!
//! Each `async fn` body or `async [move] { ... }` block lowers to a concrete
//! state-machine struct implementing `core::future::Future` and `core::ops::Drop`:
//! - Field 0: `__state: u32` (`0` = unpolled, `1..=K` = suspended at `.await`
//!   point `k`, `K+1` = running / no active sub-future, `u32::MAX` = completed).
//! - Fields `1..=M`: captured arguments/upvars (fixed `#[repr(C)]` prefix).
//! - Appended in Pass 9: all non-param, non-ZST locals (including drop flags)
//!   and a unioned `__await_storage` byte region sized to the maximum sub-future.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::hir::*;
use crate::rust::span::Span;
use crate::rust::types::*;

use super::body::BodyChecker;
use super::closures::patch_provisional_try_returns;
use super::drops::elaborate::{LocalDropInfo, PlaceStep};
use super::generics::{MonoArg, TraitId};
use super::{FnSig, Sema};

#[derive(Clone, Debug)]
pub(crate) struct AsyncFutureInfo {
    pub output_ty: TypeId,
    pub origin: (FileId, Span),
}

impl Sema {
    pub(crate) fn core_future_trait_id(&self) -> Option<TraitId> {
        self.core_trait_id("future", "Future")
    }

    pub(crate) fn core_into_future_trait_id(&self) -> Option<TraitId> {
        self.core_trait_id("future", "IntoFuture")
    }

    pub(crate) fn core_poll_gid(&self) -> Option<super::generics::GenericTypeId> {
        let cm = self.core_mod_id?;
        let &tmod = self.modules[cm].submodules.get("task")?;
        self.modules[tmod].generic_types.get("Poll").copied()
    }

    pub(crate) fn core_pin_gid(&self) -> Option<super::generics::GenericTypeId> {
        let cm = self.core_mod_id?;
        let &pmod = self.modules[cm].submodules.get("pin")?;
        self.modules[pmod].generic_types.get("Pin").copied()
    }

    pub(crate) fn core_box_gid(&self) -> Option<super::generics::GenericTypeId> {
        let cm = self.core_mod_id?;
        let &bmod = self.modules[cm].submodules.get("boxed")?;
        self.modules[bmod].generic_types.get("Box").copied()
    }

    pub(crate) fn core_context_ty(&self) -> Option<TypeId> {
        let cm = self.core_mod_id?;
        let &tmod = self.modules[cm].submodules.get("task")?;
        self.modules[tmod].types.get("Context").copied()
    }

    /// If `ty` is `core::pin::Pin<P>`, return `Some(P)`.
    pub(crate) fn pin_inner_ty(&self, ty: TypeId) -> Option<TypeId> {
        if let TypeKind::Struct(st) = self.types.get(ty)
            && st.name.starts_with("Pin<")
            && st.fields.len() == 1
        {
            return Some(st.fields[0].ty);
        }
        None
    }

    /// Extract `(ready_idx, pending_idx, output_ty)` from a concrete `core::task::Poll<T>`.
    pub(crate) fn poll_enum_info(&self, poll_ty: TypeId) -> Option<(u32, u32, TypeId)> {
        let TypeKind::Enum(et) = self.types.get(poll_ty) else {
            return None;
        };
        let mut ready_idx = None;
        let mut pending_idx = None;
        let mut out_ty = None;
        for (i, v) in et.variants.iter().enumerate() {
            if v.name == "Ready" {
                ready_idx = Some(i as u32);
                out_ty = v.fields.first().map(|f| f.ty).or(Some(TY_UNIT));
            } else if v.name == "Pending" {
                pending_idx = Some(i as u32);
            }
        }
        Some((ready_idx?, pending_idx?, out_ty?))
    }

    /// Flatten nested `.await` expressions across all lowered async `poll` functions
    /// so no live SSA register crosses a suspension point, and assign dense `await_idx`s.
    pub(crate) fn flatten_all_async_awaits(&mut self) {
        let mut fns = core::mem::take(&mut self.completed_hir_fns);
        for hfn in &mut fns {
            if hfn.async_meta.is_none() {
                continue;
            }
            let mut flattener = AwaitFlattener {
                types: &self.types,
                locals: &mut hfn.locals,
                await_points: Vec::new(),
            };
            let new_body = flattener.flatten_block(core::mem::replace(
                &mut hfn.body,
                HirBlock {
                    stmts: Vec::new(),
                    tail: None,
                    ty: TY_UNIT,
                    span: hfn.span,
                },
            ));
            let points = flattener.await_points;
            hfn.body = new_body;
            if let Some(meta) = &mut hfn.async_meta {
                meta.await_points = points;
            }
        }
        self.completed_hir_fns = fns;
    }

    /// Finalize every async `State` struct's full layout (fixed-point over nested
    /// futures), refresh vtables, and synthesize cancellation/unpolled `Drop` bodies.
    pub(crate) fn finalize_all_async_fns(&mut self) -> Result<(), RustError> {
        if self.async_futures.is_empty() {
            return Ok(());
        }

        // 1. Resolve drop glue for every awaited sub-future first.
        let mut awaited_tys: Vec<(usize, usize, TypeId, Span)> = Vec::new();
        for (fi, hfn) in self.completed_hir_fns.iter().enumerate() {
            if let Some(meta) = &hfn.async_meta {
                for (ai, ap) in meta.await_points.iter().enumerate() {
                    awaited_tys.push((fi, ai, ap.fut_ty, hfn.span));
                }
            }
        }
        for (fi, ai, fut_ty, span) in awaited_tys {
            let df = if self.type_needs_drop(fut_ty) {
                self.get_or_create_drop_glue(fut_ty, span)?
            } else {
                None
            };
            if let Some(meta) = &mut self.completed_hir_fns[fi].async_meta {
                meta.await_points[ai].drop_fn = df;
            }
        }

        // 2. Iteratively lay out every async State struct until sizes converge
        //    (handles outer async fns awaiting inner async fns to arbitrary depth).
        let async_fn_indices: Vec<usize> = self
            .completed_hir_fns
            .iter()
            .enumerate()
            .filter_map(|(i, f)| f.async_meta.is_some().then_some(i))
            .collect();

        // Compute once per async fn which body locals must live inside `State`
        // (captures, locals live across an `.await`, address-taken locals when
        // the body contains an `.await`, and drop flags for any state local).
        let state_locals_by_fn: Vec<Vec<bool>> = async_fn_indices
            .iter()
            .map(|&fi| {
                let hfn = &self.completed_hir_fns[fi];
                let meta = hfn.async_meta.as_ref().unwrap();
                let cancel_drops = self.async_cancel_drops.get(&hfn.id);
                compute_async_state_locals(hfn, meta, cancel_drops)
            })
            .collect();

        for _iter in 0..16 {
            let mut changed = false;
            for (ai_idx, &fi) in async_fn_indices.iter().enumerate() {
                let keep_in_state = &state_locals_by_fn[ai_idx];
                let (state_ty, self_lid, cx_lid, cap_locals, locals_snap, await_tys) = {
                    let hfn = &self.completed_hir_fns[fi];
                    let meta = hfn.async_meta.as_ref().unwrap();
                    (
                        meta.state_ty,
                        meta.self_local,
                        meta.cx_local,
                        meta.capture_locals.clone(),
                        hfn.locals.clone(),
                        meta.await_points
                            .iter()
                            .map(|a| a.fut_ty)
                            .collect::<Vec<_>>(),
                    )
                };
                let (old_sz, old_al, old_name) = match self.types.get(state_ty) {
                    TypeKind::Struct(st) => (st.size, st.align, st.name.clone()),
                    _ => continue,
                };

                // Build fixed Repr::C layout:
                //   field 0: __state: u32
                //   fields 1..=M: captured vars (exact prefix preserved!)
                //   remaining: body locals + drop flags
                //   tail: __await_storage byte union
                let mut fields: Vec<StructFieldInfo> = Vec::new();
                let mut max_align: u64 = 4;

                fields.push(StructFieldInfo {
                    name: String::from("__state"),
                    ty: TY_U32,
                    offset: 0,
                });
                let mut offset: u64 = 4;

                let mut local_offsets: Vec<Option<u64>> = vec![None; locals_snap.len()];
                let mut cap_set: BTreeSet<LocalId> = BTreeSet::new();
                for (ci, &(lid, cty)) in cap_locals.iter().enumerate() {
                    cap_set.insert(lid);
                    let fsz = self.types.size_of(cty);
                    let fal = self.types.align_of(cty).max(1);
                    offset = offset.next_multiple_of(fal);
                    max_align = max_align.max(fal);
                    fields.push(StructFieldInfo {
                        name: format!("__cap_{ci}"),
                        ty: cty,
                        offset,
                    });
                    if !self.types.is_zero_sized(cty) {
                        local_offsets[lid.0 as usize] = Some(offset);
                    }
                    offset += fsz;
                }
                let cap_end_offset = offset;

                for l in &locals_snap {
                    if l.id == self_lid || l.id == cx_lid || cap_set.contains(&l.id) {
                        continue;
                    }
                    if !keep_in_state.get(l.id.0 as usize).copied().unwrap_or(true) {
                        continue;
                    }
                    if self.types.is_zero_sized(l.ty) {
                        continue;
                    }
                    let fsz = self.types.size_of(l.ty);
                    let fal = self.types.align_of(l.ty).max(1);
                    offset = offset.next_multiple_of(fal);
                    max_align = max_align.max(fal);
                    local_offsets[l.id.0 as usize] = Some(offset);
                    offset += fsz;
                }

                let mut await_max_sz: u64 = 0;
                let mut await_max_al: u64 = 1;
                for fty in await_tys {
                    if !self.types.is_zero_sized(fty) {
                        await_max_sz = await_max_sz.max(self.types.size_of(fty));
                        await_max_al = await_max_al.max(self.types.align_of(fty).max(1));
                    }
                }
                let await_storage_offset = offset.next_multiple_of(await_max_al);
                max_align = max_align.max(await_max_al);
                offset = await_storage_offset + await_max_sz;
                let total_size = offset.next_multiple_of(max_align);
                if total_size > cap_end_offset {
                    let frame_ty = self.types.intern_array(TY_U8, total_size - cap_end_offset);
                    fields.push(StructFieldInfo {
                        name: String::from("__frame"),
                        ty: frame_ty,
                        offset: cap_end_offset,
                    });
                }

                if total_size != old_sz || max_align != old_al {
                    changed = true;
                }

                *self.types.get_mut(state_ty) = TypeKind::Struct(alloc::rc::Rc::new(StructType {
                    name: old_name,
                    is_tuple: false,
                    repr: Repr {
                        is_c: true,
                        align: Some(max_align as u32),
                        ..Repr::default()
                    },
                    fields,
                    size: total_size,
                    align: max_align,
                }));

                if let Some(meta) = &mut self.completed_hir_fns[fi].async_meta {
                    meta.local_offsets = local_offsets;
                    meta.await_storage_offset = await_storage_offset;
                }
            }

            if self.types.recompute_all_aggregate_layouts() {
                changed = true;
            }
            if !changed {
                break;
            }
        }

        // Re-evaluate any `const` items/blocks that queried `size_of`/`align_of`/`offset_of`
        // on an async future before its State layout converged.
        self.async_layouts_finalized = true;
        let deferred_consts = core::mem::take(&mut self.deferred_async_consts);
        for dc in deferred_consts {
            let pushed = if let Some(sub) = dc.subst {
                self.push_subst(sub);
                true
            } else {
                false
            };
            if let Ok((cv, _)) = self.eval_const_expr(&dc.expr, Some(dc.ty), dc.mod_id, dc.self_ty)
            {
                let sz = self.types.size_of(dc.ty) as usize;
                let mut bytes = vec![0u8; sz.max(1)];
                let mut relocs = Vec::new();
                cv.encode(&self.types, dc.ty, 0, &mut bytes, &mut relocs);
                if let Some(g) = self.globals.get_mut(dc.gid.0 as usize) {
                    g.init = HirGlobalInit::Bytes { bytes, relocs };
                }
            }
            if pushed {
                self.pop_subst();
            }
        }

        // Refresh vtable sizes & alignments and all HIR Field offsets now that async State layouts are final.
        for (vi, vt) in self.vtables.iter_mut().enumerate() {
            if let Some(&cty) = self.vtable_concrete_tys.get(vi) {
                vt.size = self.types.size_of(cty);
                vt.align = self.types.align_of(cty).max(1);
            }
        }
        let types_ref = &self.types;
        for hfn in &mut self.completed_hir_fns {
            refresh_block_field_offsets(&mut hfn.body, types_ref);
        }

        // 3. Synthesize each async State's Drop::drop body for unpolled & cancelled futures.
        let mut fn_idx_by_id: BTreeMap<FnId, usize> = BTreeMap::new();
        for (i, f) in self.completed_hir_fns.iter().enumerate() {
            fn_idx_by_id.insert(f.id, i);
        }

        for &fi in &async_fn_indices {
            let (
                poll_fn_id,
                drop_fn_id,
                state_ty,
                cap_locals,
                local_offsets,
                await_off,
                await_pts,
                span,
            ) = {
                let hfn = &self.completed_hir_fns[fi];
                let meta = hfn.async_meta.as_ref().unwrap();
                (
                    hfn.id,
                    meta.drop_fn,
                    meta.state_ty,
                    meta.capture_locals.clone(),
                    meta.local_offsets.clone(),
                    meta.await_storage_offset,
                    meta.await_points.clone(),
                    hfn.span,
                )
            };
            let cancel_drops = self
                .async_cancel_drops
                .get(&poll_fn_id)
                .cloned()
                .unwrap_or_default();

            let self_ref_ty = self.types.intern_ref(true, state_ty);
            let u8_mut_ptr = self.types.intern_ptr(true, TY_U8);
            let self_lid = LocalId(0);
            let st_lid = LocalId(1);
            let base_lid = LocalId(2);
            let mut dlocals = vec![
                HirLocal {
                    id: self_lid,
                    name: String::from("self"),
                    ty: self_ref_ty,
                    is_mut: false,
                    is_param: true,
                    span,
                },
                HirLocal {
                    id: st_lid,
                    name: String::from("__st"),
                    ty: TY_U32,
                    is_mut: false,
                    is_param: false,
                    span,
                },
                HirLocal {
                    id: base_lid,
                    name: String::from("__base"),
                    ty: u8_mut_ptr,
                    is_mut: false,
                    is_param: false,
                    span,
                },
            ];

            let deref_self = |ty: TypeId| HirExpr {
                kind: HirExprKind::Unary {
                    op: UnaryOp::Deref,
                    expr: Box::new(HirExpr {
                        kind: HirExprKind::Local(self_lid),
                        ty: self_ref_ty,
                        span,
                    }),
                },
                ty,
                span,
            };
            let state_field = || HirExpr {
                kind: HirExprKind::Field {
                    base: Box::new(deref_self(state_ty)),
                    field_idx: 0,
                    offset: 0,
                    is_packed: false,
                },
                ty: TY_U32,
                span,
            };

            let mut stmts: Vec<HirStmt> = Vec::new();
            // let __st = (*self).__state;
            stmts.push(HirStmt::Let {
                pat: HirPat {
                    kind: HirPatKind::Binding {
                        local: st_lid,
                        by_ref: false,
                        subpat: None,
                    },
                    ty: TY_U32,
                    span,
                },
                init: Some(state_field()),
                span,
            });
            // let __base = self as *mut State as *mut u8;
            let state_mut_ptr = self.types.intern_ptr(true, state_ty);
            stmts.push(HirStmt::Let {
                pat: HirPat {
                    kind: HirPatKind::Binding {
                        local: base_lid,
                        by_ref: false,
                        subpat: None,
                    },
                    ty: u8_mut_ptr,
                    span,
                },
                init: Some(HirExpr {
                    kind: HirExprKind::Cast {
                        expr: Box::new(HirExpr {
                            kind: HirExprKind::Cast {
                                expr: Box::new(HirExpr {
                                    kind: HirExprKind::Local(self_lid),
                                    ty: self_ref_ty,
                                    span,
                                }),
                            },
                            ty: state_mut_ptr,
                            span,
                        }),
                    },
                    ty: u8_mut_ptr,
                    span,
                }),
                span,
            });

            // Helper: `*mut T` at byte offset `off` inside `self`.
            let ptr_at = |this: &mut Sema, off: u64, ty: TypeId| -> HirExpr {
                let pty = this.types.intern_ptr(true, ty);
                let byte_ptr = if off == 0 {
                    HirExpr {
                        kind: HirExprKind::Local(base_lid),
                        ty: u8_mut_ptr,
                        span,
                    }
                } else {
                    HirExpr {
                        kind: HirExprKind::Binary {
                            op: BinOpKind::Add,
                            lhs: Box::new(HirExpr {
                                kind: HirExprKind::Local(base_lid),
                                ty: u8_mut_ptr,
                                span,
                            }),
                            rhs: Box::new(HirExpr {
                                kind: HirExprKind::IntLit(off as i128),
                                ty: TY_USIZE,
                                span,
                            }),
                        },
                        ty: u8_mut_ptr,
                        span,
                    }
                };
                HirExpr {
                    kind: HirExprKind::Cast {
                        expr: Box::new(byte_ptr),
                    },
                    ty: pty,
                    span,
                }
            };

            // Branch 1: `__st == 0` (dropped before ever being polled -> drop captures directly).
            let mut unpolled_stmts: Vec<HirStmt> = Vec::new();
            for &(lid, cty) in cap_locals.iter().rev() {
                if !self.type_needs_drop(cty) {
                    continue;
                }
                if let Some(df) = self.get_or_create_drop_glue(cty, span)?
                    && let Some(off) = local_offsets.get(lid.0 as usize).copied().flatten()
                {
                    let cptr = ptr_at(self, off, cty);
                    unpolled_stmts.push(HirStmt::Expr {
                        expr: HirExpr {
                            kind: HirExprKind::CallDirect {
                                callee: df,
                                args: vec![cptr],
                            },
                            ty: TY_UNIT,
                            span,
                        },
                        span,
                    });
                }
            }

            // Branch 2: `__st != 0 && __st != u32::MAX` (cancelled while suspended or mid-poll).
            let mut cancel_stmts: Vec<HirStmt> = Vec::new();
            // 2a. Drop active suspended sub-future if `__st == k + 1`.
            for (k, ap) in await_pts.iter().enumerate() {
                let Some(df) = ap.drop_fn else {
                    continue;
                };
                let fptr = ptr_at(self, await_off, ap.fut_ty);
                let call = HirStmt::Expr {
                    expr: HirExpr {
                        kind: HirExprKind::CallDirect {
                            callee: df,
                            args: vec![fptr],
                        },
                        ty: TY_UNIT,
                        span,
                    },
                    span,
                };
                cancel_stmts.push(HirStmt::Expr {
                    expr: HirExpr {
                        kind: HirExprKind::If {
                            cond: Box::new(HirExpr {
                                kind: HirExprKind::Binary {
                                    op: BinOpKind::Eq,
                                    lhs: Box::new(HirExpr {
                                        kind: HirExprKind::Local(st_lid),
                                        ty: TY_U32,
                                        span,
                                    }),
                                    rhs: Box::new(HirExpr {
                                        kind: HirExprKind::IntLit((k + 1) as i128),
                                        ty: TY_U32,
                                        span,
                                    }),
                                },
                                ty: TY_BOOL,
                                span,
                            }),
                            then_blk: HirBlock {
                                stmts: vec![call],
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
                });
            }

            // 2b. Drop every live local/capture whose drop-flag byte in State is true (reverse order).
            let mut cancel_keys: Vec<LocalId> = cancel_drops.keys().copied().collect();
            cancel_keys.sort_by_key(|l| core::cmp::Reverse(l.0));
            for lid in cancel_keys {
                let Some(info) = cancel_drops.get(&lid) else {
                    continue;
                };
                let Some(loc_off) = local_offsets.get(lid.0 as usize).copied().flatten() else {
                    continue;
                };
                match info {
                    LocalDropInfo::Whole { ty, flag, drop_fn } => {
                        let Some(flag_off) = local_offsets.get(flag.0 as usize).copied().flatten()
                        else {
                            continue;
                        };
                        let flag_place = HirExpr {
                            kind: HirExprKind::Unary {
                                op: UnaryOp::Deref,
                                expr: Box::new(ptr_at(self, flag_off, TY_BOOL)),
                            },
                            ty: TY_BOOL,
                            span,
                        };
                        let val_ptr = ptr_at(self, loc_off, *ty);
                        let clear_flag = HirStmt::Expr {
                            expr: HirExpr {
                                kind: HirExprKind::Assign {
                                    lhs: Box::new(flag_place.clone()),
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
                        };
                        let drop_call = HirStmt::Expr {
                            expr: HirExpr {
                                kind: HirExprKind::CallDirect {
                                    callee: *drop_fn,
                                    args: vec![val_ptr],
                                },
                                ty: TY_UNIT,
                                span,
                            },
                            span,
                        };
                        cancel_stmts.push(HirStmt::Expr {
                            expr: HirExpr {
                                kind: HirExprKind::If {
                                    cond: Box::new(flag_place),
                                    then_blk: HirBlock {
                                        stmts: vec![clear_flag, drop_call],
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
                        });
                    }
                    LocalDropInfo::Fields {
                        ty,
                        fields,
                        box_frees,
                    } => {
                        for fslot in fields.iter().rev() {
                            let Some(flag_off) =
                                local_offsets.get(fslot.flag.0 as usize).copied().flatten()
                            else {
                                continue;
                            };
                            let flag_place = HirExpr {
                                kind: HirExprKind::Unary {
                                    op: UnaryOp::Deref,
                                    expr: Box::new(ptr_at(self, flag_off, TY_BOOL)),
                                },
                                ty: TY_BOOL,
                                span,
                            };
                            let mut place = HirExpr {
                                kind: HirExprKind::Unary {
                                    op: UnaryOp::Deref,
                                    expr: Box::new(ptr_at(self, loc_off, *ty)),
                                },
                                ty: *ty,
                                span,
                            };
                            for &step in &fslot.path {
                                place = match step {
                                    PlaceStep::Field {
                                        field_idx,
                                        offset,
                                        is_packed,
                                        ty: fty,
                                    } => HirExpr {
                                        kind: HirExprKind::Field {
                                            base: Box::new(place),
                                            field_idx,
                                            offset,
                                            is_packed,
                                        },
                                        ty: fty,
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
                            let fref_ty = self.types.intern_ref(true, fslot.ty);
                            let fptr_ty = self.types.intern_ptr(true, fslot.ty);
                            let fptr = HirExpr {
                                kind: HirExprKind::Cast {
                                    expr: Box::new(HirExpr {
                                        kind: HirExprKind::Unary {
                                            op: UnaryOp::AddrOfMut,
                                            expr: Box::new(place),
                                        },
                                        ty: fref_ty,
                                        span,
                                    }),
                                },
                                ty: fptr_ty,
                                span,
                            };
                            cancel_stmts.push(HirStmt::Expr {
                                expr: HirExpr {
                                    kind: HirExprKind::If {
                                        cond: Box::new(flag_place.clone()),
                                        then_blk: HirBlock {
                                            stmts: vec![
                                                HirStmt::Expr {
                                                    expr: HirExpr {
                                                        kind: HirExprKind::Assign {
                                                            lhs: Box::new(flag_place),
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
                                                HirStmt::Expr {
                                                    expr: HirExpr {
                                                        kind: HirExprKind::CallDirect {
                                                            callee: fslot.drop_fn,
                                                            args: vec![fptr],
                                                        },
                                                        ty: TY_UNIT,
                                                        span,
                                                    },
                                                    span,
                                                },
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
                            });
                        }
                        let _ = box_frees;
                    }
                }
            }

            if !unpolled_stmts.is_empty() || !cancel_stmts.is_empty() {
                let else_active = if !cancel_stmts.is_empty() {
                    Some(Box::new(HirExpr {
                        kind: HirExprKind::If {
                            cond: Box::new(HirExpr {
                                kind: HirExprKind::Binary {
                                    op: BinOpKind::Ne,
                                    lhs: Box::new(HirExpr {
                                        kind: HirExprKind::Local(st_lid),
                                        ty: TY_U32,
                                        span,
                                    }),
                                    rhs: Box::new(HirExpr {
                                        kind: HirExprKind::IntLit(u32::MAX as i128),
                                        ty: TY_U32,
                                        span,
                                    }),
                                },
                                ty: TY_BOOL,
                                span,
                            }),
                            then_blk: HirBlock {
                                stmts: cancel_stmts,
                                tail: None,
                                ty: TY_UNIT,
                                span,
                            },
                            else_expr: None,
                        },
                        ty: TY_UNIT,
                        span,
                    }))
                } else {
                    None
                };
                stmts.push(HirStmt::Expr {
                    expr: HirExpr {
                        kind: HirExprKind::If {
                            cond: Box::new(HirExpr {
                                kind: HirExprKind::Binary {
                                    op: BinOpKind::Eq,
                                    lhs: Box::new(HirExpr {
                                        kind: HirExprKind::Local(st_lid),
                                        ty: TY_U32,
                                        span,
                                    }),
                                    rhs: Box::new(HirExpr {
                                        kind: HirExprKind::IntLit(0),
                                        ty: TY_U32,
                                        span,
                                    }),
                                },
                                ty: TY_BOOL,
                                span,
                            }),
                            then_blk: HirBlock {
                                stmts: unpolled_stmts,
                                tail: None,
                                ty: TY_UNIT,
                                span,
                            },
                            else_expr: else_active,
                        },
                        ty: TY_UNIT,
                        span,
                    },
                    span,
                });
            }

            // (*self).__state = u32::MAX;
            stmts.push(HirStmt::Expr {
                expr: HirExpr {
                    kind: HirExprKind::Assign {
                        lhs: Box::new(state_field()),
                        rhs: Box::new(HirExpr {
                            kind: HirExprKind::IntLit(u32::MAX as i128),
                            ty: TY_U32,
                            span,
                        }),
                    },
                    ty: TY_UNIT,
                    span,
                },
                span,
            });

            let _ = &mut dlocals;
            if let Some(&dfi) = fn_idx_by_id.get(&drop_fn_id) {
                let dfn = &mut self.completed_hir_fns[dfi];
                dfn.locals = dlocals;
                dfn.body = HirBlock {
                    stmts,
                    tail: None,
                    ty: TY_UNIT,
                    span,
                };
            }
        }

        Ok(())
    }
}

impl<'a> BodyChecker<'a> {
    /// Type-check and lower `async [move] { body }` / `async fn` into a state-machine
    /// struct implementing `core::future::Future` + `core::ops::Drop`.
    pub(super) fn check_async_expr(
        &mut self,
        is_move: bool,
        ret: Option<&TypeExpr>,
        body: &Block,
        capture_all_locals: bool,
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        self.check_async_expr_with_out(is_move, ret, body, capture_all_locals, expected, None, span)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn check_async_expr_with_out(
        &mut self,
        is_move: bool,
        ret: Option<&TypeExpr>,
        body: &Block,
        capture_all_locals: bool,
        expected: Option<TypeId>,
        expected_out: Option<TypeId>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let body_expr = Expr {
            kind: ExprKind::Block {
                label: None,
                is_unsafe: false,
                block: body.clone(),
            },
            span: body.span,
        };

        // 1. Collect captured outer variables.
        let mut bound: Vec<BTreeSet<String>> = vec![BTreeSet::new()];
        let mut raw_captures: Vec<(String, u8)> = Vec::new();
        let mut cap_indices: BTreeMap<String, usize> = BTreeMap::new();
        let mut field_modes: BTreeMap<(String, String), u8> = BTreeMap::new();
        self.scan_value_expr_captures(
            &body_expr,
            &mut bound,
            &mut raw_captures,
            &mut cap_indices,
            &mut field_modes,
        );
        if capture_all_locals {
            for scope in &self.scopes {
                for name in scope.keys() {
                    if !cap_indices.contains_key(name) {
                        let idx = raw_captures.len();
                        raw_captures.push((name.clone(), 2));
                        cap_indices.insert(name.clone(), idx);
                    }
                }
            }
        }

        let mut whole_uses: BTreeSet<String> = BTreeSet::new();
        let mut field_uses: BTreeMap<String, Vec<String>> = BTreeMap::new();
        {
            let mut fbound: Vec<BTreeSet<String>> = vec![BTreeSet::new()];
            super::closures::collect_field_capture_uses(
                &body_expr,
                &mut fbound,
                &mut whole_uses,
                &mut field_uses,
            );
        }

        struct AsyncCap {
            name: String,
            src: super::closures::CapSource,
            inner_ty: TypeId,
            field_ty: TypeId,
            by_ref: bool,
            ref_mut: bool,
            is_mut_binding: bool,
        }

        let mut field_specs: Vec<(String, TypeId)> = vec![(String::from("__state"), TY_U32)];
        let mut caps: Vec<AsyncCap> = Vec::with_capacity(raw_captures.len());
        for (cname, cap_mode) in &raw_captures {
            let Some(inner_ty) = self.capturable_var_ty(cname) else {
                continue;
            };
            let is_mut_binding = if let Some((lid, _)) = self.lookup_local(cname) {
                self.locals[lid.0 as usize].is_mut
            } else if let Some(&(_, _, is_mut)) = self.async_ref_captures.get(cname) {
                is_mut
            } else if let Some(ref env) = self.captured_env {
                env.vars
                    .get(cname)
                    .is_some_and(|cv| cv.is_mut_binding && (!cv.by_ref || cv.ref_mut))
            } else {
                false
            };
            let move_local = capture_all_locals && self.lookup_local(cname).is_some();
            let move_owned_env = capture_all_locals
                && self
                    .captured_env
                    .as_ref()
                    .is_some_and(|env| env.vars.get(cname).is_some_and(|cv| !cv.by_ref));
            if !capture_all_locals
                && !whole_uses.contains(cname)
                && !self.sema.has_explicit_drop_impl(inner_ty)
                && let Some(fnames) = field_uses.get(cname)
                && !fnames.is_empty()
                && let TypeKind::Struct(st) = self.sema.types.get(inner_ty).clone()
                && st.repr.packed.is_none()
            {
                let mut resolved_fields = Vec::with_capacity(fnames.len());
                let mut all_ok = true;
                for fname in fnames {
                    if let Some((fi_idx, fi)) =
                        st.fields.iter().enumerate().find(|(_, f)| f.name == *fname)
                    {
                        resolved_fields.push((fname.clone(), fi_idx, fi.offset, fi.ty));
                    } else {
                        all_ok = false;
                        break;
                    }
                }
                if all_ok {
                    for (fname, fi_idx, fi_off, fi_ty) in resolved_fields {
                        let fmode = field_modes
                            .get(&(cname.clone(), fname.clone()))
                            .copied()
                            .unwrap_or(0);
                        let f_consumed_drop = fmode == 2
                            && !matches!(self.sema.types.get(fi_ty), TypeKind::Ref { .. })
                            && self.sema.type_is_non_copy_for_capture(fi_ty);
                        let copy_ref = !is_mut_binding
                            && matches!(self.sema.types.get(fi_ty), TypeKind::Ref { .. });
                        let copy_closure = fmode == 2
                            && !is_mut_binding
                            && self.sema.closures.contains_key(&fi_ty);
                        let must_move = is_move || f_consumed_drop || copy_ref || copy_closure;
                        let (by_ref, ref_mut, field_ty) = if must_move {
                            (false, false, fi_ty)
                        } else {
                            let rmut = fmode >= 1 && is_mut_binding;
                            (true, rmut, self.sema.types.intern_ref(rmut, fi_ty))
                        };
                        field_specs.push((format!("__cap_{}", caps.len()), field_ty));
                        caps.push(AsyncCap {
                            name: cname.clone(),
                            src: super::closures::CapSource::VarField(fname, fi_idx, fi_off),
                            inner_ty: fi_ty,
                            field_ty,
                            by_ref,
                            ref_mut,
                            is_mut_binding,
                        });
                    }
                    continue;
                }
            }
            let consumed_drop = *cap_mode == 2
                && !matches!(self.sema.types.get(inner_ty), TypeKind::Ref { .. })
                && self.sema.type_is_non_copy_for_capture(inner_ty);
            let copy_ref =
                !is_mut_binding && matches!(self.sema.types.get(inner_ty), TypeKind::Ref { .. });
            let copy_closure =
                *cap_mode == 2 && !is_mut_binding && self.sema.closures.contains_key(&inner_ty);
            let must_move = is_move
                || move_local
                || move_owned_env
                || consumed_drop
                || copy_ref
                || copy_closure;
            let (by_ref, ref_mut, field_ty) = if must_move {
                (false, false, inner_ty)
            } else {
                let rmut = *cap_mode >= 1;
                (true, rmut, self.sema.types.intern_ref(rmut, inner_ty))
            };
            field_specs.push((format!("__cap_{}", caps.len()), field_ty));
            caps.push(AsyncCap {
                name: cname.clone(),
                src: super::closures::CapSource::WholeVar,
                inner_ty,
                field_ty,
                by_ref,
                ref_mut,
                is_mut_binding,
            });
        }
        for (vname, fnames) in &field_uses {
            if cap_indices.contains_key(vname) || self.lookup_local(vname).is_some() {
                continue;
            }
            for fname in fnames {
                let Some((fi_ty, outer_by_ref, outer_ref_mut, outer_is_mut)) =
                    self.capturable_field_info(vname, fname)
                else {
                    continue;
                };
                let is_mut_binding = outer_is_mut && (!outer_by_ref || outer_ref_mut);
                let fmode = field_modes
                    .get(&(vname.clone(), fname.clone()))
                    .copied()
                    .unwrap_or(0);
                let f_consumed_drop = fmode == 2
                    && !matches!(self.sema.types.get(fi_ty), TypeKind::Ref { .. })
                    && self.sema.type_is_non_copy_for_capture(fi_ty);
                let copy_ref =
                    !is_mut_binding && matches!(self.sema.types.get(fi_ty), TypeKind::Ref { .. });
                let copy_closure =
                    fmode == 2 && !is_mut_binding && self.sema.closures.contains_key(&fi_ty);
                let move_owned_env = capture_all_locals && !outer_by_ref;
                let must_move =
                    is_move || move_owned_env || f_consumed_drop || copy_ref || copy_closure;
                let (by_ref, ref_mut, field_ty) = if must_move {
                    (false, false, fi_ty)
                } else {
                    let rmut = fmode >= 1 && is_mut_binding;
                    (true, rmut, self.sema.types.intern_ref(rmut, fi_ty))
                };
                field_specs.push((format!("__cap_{}", caps.len()), field_ty));
                caps.push(AsyncCap {
                    name: vname.clone(),
                    src: super::closures::CapSource::OuterField(fname.clone()),
                    inner_ty: fi_ty,
                    field_ty,
                    by_ref,
                    ref_mut,
                    is_mut_binding,
                });
            }
        }

        // Reuse an already-lowered identical async block from the same `(file, span)`
        // when re-checking statements after resolving a deferred container (e.g. `FuturesUnordered`).
        if let Some(exp_ty) = expected
            && self
                .sema
                .async_futures
                .get(&exp_ty)
                .is_some_and(|info| info.origin == (self.file, span))
            && let TypeKind::Struct(existing_st) = self.sema.types.get(exp_ty).clone()
            && existing_st.fields.len() > caps.len()
            && existing_st.fields[0].ty == TY_U32
            && existing_st.fields[1..1 + caps.len()]
                .iter()
                .zip(caps.iter())
                .all(|(f, c)| f.ty == c.field_ty)
        {
            let mut init_fields: Vec<(usize, HirExpr)> = Vec::with_capacity(1 + caps.len());
            init_fields.push((
                0,
                HirExpr {
                    kind: HirExprKind::IntLit(0),
                    ty: TY_U32,
                    span,
                },
            ));
            for (i, cap) in caps.iter().enumerate() {
                let base_expr = self
                    .emit_cap_source_access(&cap.name, &cap.src, cap.inner_ty, span)
                    .unwrap_or(HirExpr {
                        kind: HirExprKind::Unit,
                        ty: cap.inner_ty,
                        span,
                    });
                let val_expr = if cap.by_ref {
                    HirExpr {
                        kind: HirExprKind::Unary {
                            op: if cap.ref_mut {
                                UnaryOp::AddrOfMut
                            } else {
                                UnaryOp::AddrOf
                            },
                            expr: Box::new(base_expr),
                        },
                        ty: cap.field_ty,
                        span,
                    }
                } else {
                    base_expr
                };
                init_fields.push((1 + i, val_expr));
            }
            return Ok(HirExpr {
                kind: HirExprKind::StructInit {
                    fields: init_fields,
                },
                ty: exp_ty,
                span,
            });
        }

        // 2. Allocate concrete state-machine struct (Repr::C so fields 0..=M keep fixed offsets).
        let fut_num = self.sema.async_futures.len();
        let state_name = format!("__async_fut_{fut_num}");
        let state_repr = Repr {
            is_c: true,
            ..Repr::default()
        };
        let (sfields, ssize, salign) = self.sema.types.layout_fields(&field_specs, state_repr);
        let state_ty = self
            .sema
            .types
            .push(TypeKind::Struct(alloc::rc::Rc::new(StructType {
                name: state_name.clone(),
                is_tuple: false,
                repr: state_repr,
                fields: sfields,
                size: ssize,
                align: salign,
            })));

        // Determine explicit output type if annotated or implied by expected `Future<Output = T>`
        // or an enclosing `fn ... -> impl Future<Output = T>` RPIT return signature.
        let exp_out = expected_out
            .or_else(|| {
                expected.and_then(|et| {
                    let fut_tid = self.sema.core_future_trait_id()?;
                    self.sema.resolve_assoc_type(et, Some(fut_tid), "Output")
                })
            })
            .or(self.arg_future_output);
        let explicit_ret = match ret {
            Some(r) if !matches!(r.kind, TypeExprKind::Infer) => {
                if super::body::type_expr_has_infer(r) || super::type_expr_has_impl_trait(r) {
                    exp_out
                } else {
                    Some(self.sema.resolve_type(r, self.mod_id, self.self_ty)?)
                }
            }
            _ => exp_out,
        };

        // 3. Build inner BodyChecker for the async body (`in_async = true`).
        let pin_gid = self.sema.core_pin_gid().ok_or_else(|| {
            RustError::new(Phase::Sema, span, "missing `core::pin::Pin` in prelude")
        })?;
        let state_mut_ref = self.sema.types.intern_ref(true, state_ty);
        let pin_self_ty = self.sema.instantiate_generic_type_mono(
            pin_gid,
            vec![MonoArg::Type(state_mut_ref)],
            span,
        )?;
        let ctx_ty = self.sema.core_context_ty().ok_or_else(|| {
            RustError::new(
                Phase::Sema,
                span,
                "missing `core::task::Context` in prelude",
            )
        })?;
        let cx_mut_ref = self.sema.types.intern_ref(true, ctx_ty);

        // Pre-register `state_ty` + `poll`/`drop` signatures for recursive `async fn`
        // (e.g. `Box::pin(scan_bus(...)).await?`) when the enclosing `async fn` output
        // type is already known before checking the body.
        let pre_registered: Option<(TypeId, u32, u32, FnId, String, FnId, String)> =
            if let (Some(cur_fid), Some(out_ty)) = (self.current_fn_id, explicit_ret)
                && self.is_inferring_ret
                && capture_all_locals
                && self.sema.fn_sigs[cur_fid.0 as usize].ret == TY_UNIT
                && let Some(poll_gid) = self.sema.core_poll_gid()
                && let Ok(poll_enum_ty) = self.sema.instantiate_generic_type_mono(
                    poll_gid,
                    vec![MonoArg::Type(out_ty)],
                    span,
                )
                && let Some((ready_variant_idx, pending_variant_idx, _)) =
                    self.sema.poll_enum_info(poll_enum_ty)
            {
                let poll_fn_id = FnId(self.sema.fn_sigs.len() as u32);
                let poll_link = format!("__rs_async_poll_{}", poll_fn_id.0);
                self.sema.fn_sigs.push(FnSig {
                    name: format!("{state_name}::poll"),
                    link_name: poll_link.clone(),
                    is_exported: false,
                    is_c_abi: false,
                    is_inline: false,
                    is_always_inline: false,
                    is_noinline: false,
                    is_cold: false,
                    self_param: None,
                    params: vec![pin_self_ty, cx_mut_ref],
                    ret: poll_enum_ty,
                    rpit_sig: None,
                    is_rpit: false,
                    needs_rpit_body: false,
                });
                let drop_fn_id = FnId(self.sema.fn_sigs.len() as u32);
                let drop_link = format!("__rs_async_drop_{}", drop_fn_id.0);
                self.sema.fn_sigs.push(FnSig {
                    name: format!("{state_name}::drop"),
                    link_name: drop_link.clone(),
                    is_exported: false,
                    is_c_abi: false,
                    is_inline: false,
                    is_always_inline: false,
                    is_noinline: false,
                    is_cold: false,
                    self_param: Some((true, true)),
                    params: vec![state_mut_ref],
                    ret: TY_UNIT,
                    rpit_sig: None,
                    is_rpit: false,
                    needs_rpit_body: false,
                });
                self.sema.fn_sigs[cur_fid.0 as usize].ret = state_ty;
                self.sema.async_futures.insert(
                    state_ty,
                    AsyncFutureInfo {
                        output_ty: out_ty,
                        origin: (self.file, span),
                    },
                );
                if let Some(ftid) = self.sema.core_future_trait_id() {
                    self.sema
                        .local_trait_impl_methods
                        .insert((state_ty, ftid, String::from("poll")), poll_fn_id);
                }
                if let Some(dtid) = self.sema.drop_trait_id() {
                    self.sema
                        .local_trait_impl_methods
                        .insert((state_ty, dtid, String::from("drop")), drop_fn_id);
                }
                self.sema.needs_drop_cache.insert(state_ty, true);
                self.sema
                    .type_impls_trait_cache
                    .1
                    .retain(|k, _| k.0 != state_ty);
                self.sema
                    .type_impls_trait_cache_noargs
                    .1
                    .retain(|k, _| k.0 != state_ty);
                self.sema.assoc_type_cache.1.retain(|k, _| k.0 != state_ty);
                Some((
                    poll_enum_ty,
                    ready_variant_idx,
                    pending_variant_idx,
                    poll_fn_id,
                    poll_link,
                    drop_fn_id,
                    drop_link,
                ))
            } else {
                None
            };

        let self_lid = LocalId(0);
        let cx_lid = LocalId(1);
        let mut inner_locals = vec![
            HirLocal {
                id: self_lid,
                name: String::from("__self_pin"),
                ty: pin_self_ty,
                is_mut: false,
                is_param: true,
                span,
            },
            HirLocal {
                id: cx_lid,
                name: String::from("__cx"),
                ty: cx_mut_ref,
                is_mut: false,
                is_param: true,
                span,
            },
        ];
        let mut inner_scope: BTreeMap<String, LocalId> = BTreeMap::new();
        let mut async_ref_caps: BTreeMap<String, (LocalId, TypeId, bool)> = BTreeMap::new();
        let mut async_field_caps: BTreeMap<(String, String), super::closures::AsyncFieldCap> =
            BTreeMap::new();
        let mut capture_locals: Vec<(LocalId, TypeId)> = Vec::with_capacity(caps.len());

        for cap in &caps {
            let lid = LocalId(inner_locals.len() as u32);
            let local_name = match &cap.src {
                super::closures::CapSource::WholeVar => cap.name.clone(),
                super::closures::CapSource::VarField(fname, _, _)
                | super::closures::CapSource::OuterField(fname) => {
                    format!("__fcap_{}_{}", cap.name, fname)
                }
            };
            inner_locals.push(HirLocal {
                id: lid,
                name: local_name,
                ty: cap.field_ty,
                is_mut: cap.is_mut_binding,
                is_param: false,
                span,
            });
            capture_locals.push((lid, cap.field_ty));
            match &cap.src {
                super::closures::CapSource::WholeVar => {
                    if cap.by_ref {
                        async_ref_caps.insert(
                            cap.name.clone(),
                            (lid, cap.inner_ty, cap.ref_mut && cap.is_mut_binding),
                        );
                    } else {
                        inner_scope.insert(cap.name.clone(), lid);
                    }
                }
                super::closures::CapSource::VarField(fname, _, _)
                | super::closures::CapSource::OuterField(fname) => {
                    async_field_caps.insert(
                        (cap.name.clone(), fname.clone()),
                        super::closures::AsyncFieldCap {
                            local: lid,
                            inner_ty: cap.inner_ty,
                            by_ref: cap.by_ref,
                            ref_mut: cap.ref_mut,
                            is_mut_binding: cap.is_mut_binding,
                        },
                    );
                }
            }
        }

        let tail_ok_err_ty = if explicit_ret.is_none() && self.provisional_result_err.is_none() {
            let mut tail_opt = body.tail.as_deref();
            while let Some(Expr {
                kind: ExprKind::Block { block, .. },
                ..
            }) = tail_opt
            {
                tail_opt = block.tail.as_deref();
            }
            if let Some(Expr {
                kind: ExprKind::Call { callee, args },
                ..
            }) = tail_opt
                && args.len() == 1
                && let ExprKind::Path { segs, ty_args, .. } = &callee.kind
                && segs.last().map(String::as_str) == Some("Ok")
                && ty_args.len() == 2
                && let GenericArg::Type(err_te) = &ty_args[1]
                && !super::body::type_expr_has_infer(err_te)
            {
                self.sema
                    .resolve_type(err_te, self.mod_id, self.self_ty)
                    .ok()
            } else {
                None
            }
        } else {
            None
        };
        let (ep_ok_ty, ep_err_ty, ep_partial) = if explicit_ret.is_none()
            && let Some((ep_mod, ep_te, ep_sub)) = self.expected_partial_ty.clone()
        {
            let (umod, exp_te) = self.expand_type_alias_for_unify(ep_mod, ep_te.clone());
            let mut ok_r = None;
            let mut err_r = None;
            if let TypeExprKind::Path { segs, args } = &exp_te.kind
                && segs.last().map(String::as_str) == Some("Result")
            {
                let pushed = if let Some(ref sub) = ep_sub {
                    self.sema.push_subst(sub.clone());
                    true
                } else {
                    false
                };
                if let Some(GenericArg::Type(ok_te)) = args.first()
                    && !super::body::type_expr_has_infer(ok_te)
                {
                    ok_r = self.sema.resolve_type(ok_te, umod, self.self_ty).ok();
                }
                if let Some(GenericArg::Type(err_te)) = args.get(1)
                    && !super::body::type_expr_has_infer(err_te)
                {
                    err_r = self.sema.resolve_type(err_te, umod, self.self_ty).ok();
                }
                if pushed {
                    self.sema.pop_subst();
                }
            }
            (ok_r, err_r, Some((ep_mod, ep_te, ep_sub)))
        } else {
            (None, None, None)
        };
        let mut inner_bc = BodyChecker {
            sema: self.sema,
            mod_id: self.mod_id,
            file: self.file,
            current_fn_id: None,
            self_ty: self.self_ty,
            impl_trait_id: self.impl_trait_id,
            ret_ty: explicit_ret.unwrap_or(TY_UNIT),
            is_inferring_ret: explicit_ret.is_none(),
            rpit_needs_recheck: false,
            inferred_ret: None,
            provisional_try_ret: None,
            provisional_result_ok: explicit_ret
                .is_none()
                .then_some(ep_ok_ty.or(self.provisional_result_ok))
                .flatten(),
            provisional_result_err: explicit_ret
                .is_none()
                .then_some(ep_err_ty.or(self.provisional_result_err).or(tail_ok_err_ty))
                .flatten(),
            provisional_either_arm: None,
            closure_known_param_hints: Vec::new(),
            closure_local_inits: alloc::collections::BTreeMap::new(),
            partial_rpit_ret: ep_partial,
            rpit_sig: None,
            rpit_iter_item: None,
            rpit_iter_wrapped: false,
            rpit_future_output: None,
            arg_future_output: None,
            expected_closure_sig: None,
            expected_rpit_assoc: None,
            nom_parser_ie: self.nom_parser_ie,
            split_tuple_try_ok: false,
            expected_closure_iter_item: None,
            rpit_inner_fn_sig: None,
            expected_closure_partial_ret: None,
            expected_partial_ty: None,
            pending_arg0_hint: None,
            try_ok_hint: None,
            try_err_hint: None,
            try_block_label: None,
            outer_fn_ret_ty: None,
            param_into_hints: self.param_into_hints.clone(),
            param_trait_bound_hints: self.param_trait_bound_hints.clone(),
            type_param_trait_bounds: self.type_param_trait_bounds.clone(),
            assoc_ty_param_bounds: self.assoc_ty_param_bounds.clone(),
            ty_trait_bound_hints: self.ty_trait_bound_hints.clone(),
            type_param_vars: self.type_param_vars.clone(),
            locals: inner_locals,
            uninit_locals: alloc::collections::BTreeSet::new(),
            scopes: vec![inner_scope],
            local_consts: self.local_consts.clone(),
            local_const_restores: Vec::new(),
            local_type_restores: Vec::new(),
            local_fn_restores: Vec::new(),
            local_extern_fn_restores: Vec::new(),
            local_static_restores: Vec::new(),
            local_submod_restores: Vec::new(),
            local_mod_restores: Vec::new(),
            or_pat_bindings: None,
            loops: Vec::new(),
            captured_env: None,
            async_ref_captures: async_ref_caps,
            async_field_captures: async_field_caps,
            in_async: true,
            hint_env: super::body::HintEnv::new(),
            hint_target_gid: None,
            hint_partial_idx_ty: None,
            hint_partial_val_ty: None,
            hint_partial_tuple_slots: Vec::new(),
            hint_option_array_len: None,
            hint_prefer_slice: false,
            hint_prefer_int: false,
            in_pat_hint_scan: false,
            ctor_hint_depth: 0,
            closure_sig_infer_depth: 0,
            deref_active: Vec::new(),
            deferred_empty_vecs: BTreeMap::new(),
            layer_subscriber_hint: None,
            rechecking_deferred_block: false,
            deferred_recheck_closures: BTreeMap::new(),
            cur_local_block_span: Span::DUMMY,
        };

        let pre_body_locals_len = inner_bc.locals.len();
        let pre_body_scopes = explicit_ret.is_none().then(|| inner_bc.scopes.clone());
        let hbody = inner_bc.check_block(body, explicit_ret)?;
        let out_ty = match explicit_ret {
            Some(rt) => rt,
            None => inner_bc.inferred_ret.unwrap_or(if hbody.ty == TY_NEVER {
                inner_bc.provisional_try_ret.unwrap_or(TY_NEVER)
            } else {
                hbody.ty
            }),
        };
        let hbody = if explicit_ret.is_none()
            && inner_bc.rpit_needs_recheck
            && out_ty != TY_NEVER
            && let Some(saved_scopes) = pre_body_scopes
        {
            inner_bc.locals.truncate(pre_body_locals_len);
            inner_bc.scopes = saved_scopes;
            inner_bc.uninit_locals.clear();
            inner_bc.loops.clear();
            inner_bc.deferred_empty_vecs.clear();
            inner_bc.provisional_try_ret = None;
            inner_bc.provisional_result_ok = None;
            inner_bc.provisional_result_err = None;
            inner_bc.provisional_either_arm = None;
            inner_bc.partial_rpit_ret = None;
            inner_bc.rpit_needs_recheck = false;
            inner_bc.is_inferring_ret = false;
            inner_bc.ret_ty = out_ty;
            inner_bc.inferred_ret = Some(out_ty);
            inner_bc.check_block(body, Some(out_ty))?
        } else {
            hbody
        };
        let hbody_ty = hbody.ty;
        let mut hbody_expr = inner_bc.coerce_expr(
            HirExpr {
                kind: HirExprKind::Block {
                    label_id: None,
                    block: hbody,
                },
                ty: hbody_ty,
                span: body.span,
            },
            out_ty,
        )?;
        // Fix up the block expression type cleanly without double wrapping.
        let mut hir_block = match hbody_expr.kind {
            HirExprKind::Block {
                label_id: None,
                block: b,
            } => b,
            other => {
                hbody_expr.kind = other;
                HirBlock {
                    stmts: Vec::new(),
                    tail: Some(Box::new(hbody_expr)),
                    ty: out_ty,
                    span: body.span,
                }
            }
        };
        if inner_bc.provisional_try_ret.is_some() {
            let mut tmp = HirExpr {
                kind: HirExprKind::Block {
                    label_id: None,
                    block: hir_block,
                },
                ty: out_ty,
                span: body.span,
            };
            patch_provisional_try_returns(&mut tmp, out_ty, &inner_bc.sema.types);
            hir_block = match tmp.kind {
                HirExprKind::Block { block: b, .. } => b,
                _ => unreachable!(),
            };
        }
        hir_block.ty = out_ty;
        let checked_locals = inner_bc.locals;

        // 4. Instantiate `core::task::Poll<out_ty>` and register `poll` + `drop` functions.
        let (
            poll_enum_ty,
            ready_variant_idx,
            pending_variant_idx,
            poll_fn_id,
            poll_link,
            drop_fn_id,
            drop_link,
        ) = if let Some(pre) = pre_registered {
            pre
        } else {
            let poll_gid = self.sema.core_poll_gid().ok_or_else(|| {
                RustError::new(Phase::Sema, span, "missing `core::task::Poll` in prelude")
            })?;
            let poll_enum_ty = self.sema.instantiate_generic_type_mono(
                poll_gid,
                vec![MonoArg::Type(out_ty)],
                span,
            )?;
            let (ready_variant_idx, pending_variant_idx, _) = self
                .sema
                .poll_enum_info(poll_enum_ty)
                .ok_or_else(|| RustError::new(Phase::Sema, span, "malformed `core::task::Poll`"))?;

            let poll_fn_id = FnId(self.sema.fn_sigs.len() as u32);
            let poll_link = format!("__rs_async_poll_{}", poll_fn_id.0);
            self.sema.fn_sigs.push(FnSig {
                name: format!("{state_name}::poll"),
                link_name: poll_link.clone(),
                is_exported: false,
                is_c_abi: false,
                is_inline: false,
                is_always_inline: false,
                is_noinline: false,
                is_cold: false,
                self_param: None,
                params: vec![pin_self_ty, cx_mut_ref],
                ret: poll_enum_ty,
                rpit_sig: None,
                is_rpit: false,
                needs_rpit_body: false,
            });

            let drop_fn_id = FnId(self.sema.fn_sigs.len() as u32);
            let drop_link = format!("__rs_async_drop_{}", drop_fn_id.0);
            self.sema.fn_sigs.push(FnSig {
                name: format!("{state_name}::drop"),
                link_name: drop_link.clone(),
                is_exported: false,
                is_c_abi: false,
                is_inline: false,
                is_always_inline: false,
                is_noinline: false,
                is_cold: false,
                self_param: Some((true, true)),
                params: vec![state_mut_ref],
                ret: TY_UNIT,
                rpit_sig: None,
                is_rpit: false,
                needs_rpit_body: false,
            });
            (
                poll_enum_ty,
                ready_variant_idx,
                pending_variant_idx,
                poll_fn_id,
                poll_link,
                drop_fn_id,
                drop_link,
            )
        };

        let meta = HirAsyncMeta {
            state_ty,
            self_local: self_lid,
            cx_local: cx_lid,
            drop_fn: drop_fn_id,
            capture_locals: capture_locals.clone(),
            local_offsets: Vec::new(),
            await_storage_offset: 0,
            await_points: Vec::new(),
            poll_enum_ty,
            ready_variant_idx,
            pending_variant_idx,
            output_ty: out_ty,
            capture_drop_flags: Vec::new(),
            body_drop_flags: Vec::new(),
        };

        self.sema.completed_hir_fns.push(HirFn {
            id: poll_fn_id,
            name: format!("{state_name}::poll"),
            link_name: poll_link,
            is_exported: false,
            is_c_abi: false,
            is_inline: false,
            is_always_inline: false,
            is_noinline: false,
            is_cold: false,
            params: vec![(self_lid, pin_self_ty), (cx_lid, cx_mut_ref)],
            ret: poll_enum_ty,
            locals: checked_locals,
            body: hir_block,
            async_meta: Some(meta),
            file: self.file,
            span,
        });

        self.sema.completed_hir_fns.push(HirFn {
            id: drop_fn_id,
            name: format!("{state_name}::drop"),
            link_name: drop_link,
            is_exported: false,
            is_c_abi: false,
            is_inline: false,
            is_always_inline: false,
            is_noinline: false,
            is_cold: false,
            params: vec![(LocalId(0), state_mut_ref)],
            ret: TY_UNIT,
            locals: vec![HirLocal {
                id: LocalId(0),
                name: String::from("self"),
                ty: state_mut_ref,
                is_mut: false,
                is_param: true,
                span,
            }],
            body: HirBlock {
                stmts: Vec::new(),
                tail: None,
                ty: TY_UNIT,
                span,
            },
            async_meta: None,
            file: self.file,
            span,
        });

        // Register `Future` and `Drop` trait impls for `state_ty`.
        self.sema.async_futures.insert(
            state_ty,
            AsyncFutureInfo {
                output_ty: out_ty,
                origin: (self.file, span),
            },
        );
        if let Some(ftid) = self.sema.core_future_trait_id() {
            self.sema
                .local_trait_impl_methods
                .insert((state_ty, ftid, String::from("poll")), poll_fn_id);
        }
        if let Some(dtid) = self.sema.drop_trait_id() {
            self.sema
                .local_trait_impl_methods
                .insert((state_ty, dtid, String::from("drop")), drop_fn_id);
        }
        self.sema.needs_drop_cache.insert(state_ty, true);
        self.sema
            .type_impls_trait_cache
            .1
            .retain(|k, _| k.0 != state_ty);
        self.sema
            .type_impls_trait_cache_noargs
            .1
            .retain(|k, _| k.0 != state_ty);
        self.sema.assoc_type_cache.1.retain(|k, _| k.0 != state_ty);

        // 5. Construct the initial `State { __state: 0, __cap_0, ... }` in the outer context.
        let mut init_fields: Vec<(usize, HirExpr)> = Vec::with_capacity(1 + caps.len());
        init_fields.push((
            0,
            HirExpr {
                kind: HirExprKind::IntLit(0),
                ty: TY_U32,
                span,
            },
        ));
        for (i, cap) in caps.iter().enumerate() {
            let base_expr = self
                .emit_cap_source_access(&cap.name, &cap.src, cap.inner_ty, span)
                .unwrap_or(HirExpr {
                    kind: HirExprKind::Unit,
                    ty: cap.inner_ty,
                    span,
                });
            let val_expr = if cap.by_ref {
                HirExpr {
                    kind: HirExprKind::Unary {
                        op: if cap.ref_mut {
                            UnaryOp::AddrOfMut
                        } else {
                            UnaryOp::AddrOf
                        },
                        expr: Box::new(base_expr),
                    },
                    ty: cap.field_ty,
                    span,
                }
            } else {
                base_expr
            };
            init_fields.push((i + 1, val_expr));
        }

        Ok(HirExpr {
            kind: HirExprKind::StructInit {
                fields: init_fields,
            },
            ty: state_ty,
            span,
        })
    }

    /// Lower `hb.await` inside an `async` body into a true suspending `HirExprKind::Await`.
    pub(super) fn check_await_expr(
        &mut self,
        hb: HirExpr,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let fut_tid = self.sema.core_future_trait_id().ok_or_else(|| {
            RustError::new(
                Phase::Sema,
                span,
                "missing `core::future::Future` in prelude",
            )
        })?;

        // 1. Convert `hb` via `IntoFuture::into_future` unless `hb.ty` already implements `Future`.
        let mut fut_expr = hb;
        let direct_future = self.sema.type_implements_trait(fut_expr.ty, fut_tid)
            || self.is_dyn_future_wrapper(fut_expr.ty, fut_tid).is_some();
        if !direct_future
            && let Some(if_tid) = self.sema.core_into_future_trait_id()
            && let Some((impl_idx, impl_subst, fdecl, fattrs, fn_mod, fn_file)) = self
                .sema
                .find_trait_impl_method(fut_expr.ty, "into_future", Some(if_tid))
        {
            let impl_generics = self.sema.trait_impls[impl_idx].block.generics.clone();
            let mut mono_args = Vec::with_capacity(impl_generics.len());
            for gp in &impl_generics {
                match gp {
                    GenericParam::Type { name, .. } => {
                        if let Some(&tid) = impl_subst.types.get(name) {
                            mono_args.push(MonoArg::Type(tid));
                        }
                    }
                    GenericParam::Const { name, .. } => {
                        if let Some(&(val, _)) = impl_subst.consts.get(name) {
                            mono_args.push(MonoArg::Const(val));
                        }
                    }
                }
            }
            let fid = self.sema.instantiate_mono_fn(
                super::generics::MonoFnKey::TraitMethod {
                    impl_idx,
                    method_name: String::from("into_future"),
                },
                mono_args,
                fn_mod,
                fn_file,
                Some(fut_expr.ty),
                &fdecl,
                &fattrs,
                impl_subst,
                span,
            )?;
            let ret_ty = self.sema.fn_sigs[fid.0 as usize].ret;
            fut_expr = HirExpr {
                kind: HirExprKind::CallDirect {
                    callee: fid,
                    args: vec![fut_expr],
                },
                ty: ret_ty,
                span,
            };
        }

        let fut_ty = fut_expr.ty;

        // 2a. Check if `fut_ty` is a `dyn Future` wrapper (`Pin<Box<dyn Future>>`, `Pin<&mut dyn Future>`, `&mut dyn Future`).
        if let Some((dyn_ty, slot_idx, out_ty)) = self.is_dyn_future_wrapper(fut_ty, fut_tid) {
            let _ = dyn_ty;
            let poll_gid = self.sema.core_poll_gid().ok_or_else(|| {
                RustError::new(Phase::Sema, span, "missing `core::task::Poll` in prelude")
            })?;
            let poll_ret_ty = self.sema.instantiate_generic_type_mono(
                poll_gid,
                vec![MonoArg::Type(out_ty)],
                span,
            )?;
            return Ok(HirExpr {
                kind: HirExprKind::Await {
                    into_fut: Box::new(fut_expr),
                    fut_ty,
                    poll_fn: None,
                    poll_dyn_slot: Some(slot_idx),
                    poll_ret_ty,
                    await_idx: 0,
                },
                ty: out_ty,
                span,
            });
        }

        // 2b. Direct `local_trait_impl_methods` (another lowered `async` state machine!).
        let poll_fn = if let Some(&fid) =
            self.sema
                .local_trait_impl_methods
                .get(&(fut_ty, fut_tid, String::from("poll")))
        {
            fid
        } else if let Some((impl_idx, impl_subst, fdecl, fattrs, fn_mod, fn_file)) = self
            .sema
            .find_trait_impl_method(fut_ty, "poll", Some(fut_tid))
        {
            let impl_generics = self.sema.trait_impls[impl_idx].block.generics.clone();
            let mut mono_args = Vec::with_capacity(impl_generics.len());
            for gp in &impl_generics {
                match gp {
                    GenericParam::Type { name, .. } => {
                        if let Some(&tid) = impl_subst.types.get(name) {
                            mono_args.push(MonoArg::Type(tid));
                        }
                    }
                    GenericParam::Const { name, .. } => {
                        if let Some(&(val, _)) = impl_subst.consts.get(name) {
                            mono_args.push(MonoArg::Const(val));
                        }
                    }
                }
            }
            self.sema.instantiate_mono_fn(
                super::generics::MonoFnKey::TraitMethod {
                    impl_idx,
                    method_name: String::from("poll"),
                },
                mono_args,
                fn_mod,
                fn_file,
                Some(fut_ty),
                &fdecl,
                &fattrs,
                impl_subst,
                span,
            )?
        } else {
            return Err(RustError::new(
                Phase::Sema,
                span,
                format!("`{}` is not a `Future`", self.sema.types.type_name(fut_ty)),
            ));
        };

        let poll_ret_ty = self.sema.fn_sigs[poll_fn.0 as usize].ret;
        let (_, _, out_ty) = self.sema.poll_enum_info(poll_ret_ty).ok_or_else(|| {
            RustError::new(
                Phase::Sema,
                span,
                format!(
                    "`Future::poll` returned non-`Poll` type `{}`",
                    self.sema.types.type_name(poll_ret_ty)
                ),
            )
        })?;

        Ok(HirExpr {
            kind: HirExprKind::Await {
                into_fut: Box::new(fut_expr),
                fut_ty,
                poll_fn: Some(poll_fn),
                poll_dyn_slot: None,
                poll_ret_ty,
                await_idx: 0,
            },
            ty: out_ty,
            span,
        })
    }

    /// Detect `Pin<Box<dyn Future<Output = T>>>`, `Pin<&mut dyn Future<Output = T>>`,
    /// or `&mut dyn Future<Output = T>` and return `(dyn_ty, poll_vtable_slot, output_ty)`.
    fn is_dyn_future_wrapper(
        &mut self,
        ty: TypeId,
        fut_tid: TraitId,
    ) -> Option<(TypeId, usize, TypeId)> {
        let mut cur = ty;
        loop {
            if let Some(inner) = self.sema.pin_inner_ty(cur) {
                cur = inner;
                continue;
            }
            if let Some(inner) = self.sema.box_inner_ty(cur) {
                cur = inner;
                continue;
            }
            if let TypeKind::Ref { inner, .. } = self.sema.types.get(cur) {
                cur = *inner;
                continue;
            }
            break;
        }
        let leaf = self.sema.types.peel_single_field_wrappers(cur);
        let TypeKind::DynTrait(dt) = self.sema.types.get(leaf).clone() else {
            return None;
        };
        if dt.trait_id >= self.sema.traits.len() {
            return None;
        }
        let supers = self.sema.collect_supertraits(TraitId(dt.trait_id as u32));
        if !supers.contains(&fut_tid) {
            return None;
        }
        let slots = self.sema.dyn_vtable_slots(leaf);
        let slot_idx = slots
            .iter()
            .position(|(st, name, _)| *st == Some(fut_tid) && name == "poll")?;
        let out_ty = dt
            .assoc_bindings
            .iter()
            .find(|(n, _)| n == "Output")
            .map(|(_, t)| *t)
            .unwrap_or(TY_UNIT);
        Some((leaf, slot_idx, out_ty))
    }
}

/// Flattens all nested `HirExprKind::Await` expressions into statement-level
/// `let __atmp = await_expr;` bindings so no transient SSA value ever crosses a
/// coroutine suspension point, and assigns sequential `await_idx` numbers.
struct AwaitFlattener<'a> {
    types: &'a TypeTable,
    locals: &'a mut Vec<HirLocal>,
    await_points: Vec<HirAwaitPoint>,
}

impl<'a> AwaitFlattener<'a> {
    fn alloc_tmp(&mut self, ty: TypeId, span: Span) -> LocalId {
        let id = LocalId(self.locals.len() as u32);
        self.locals.push(HirLocal {
            id,
            name: format!("__atmp_{}", id.0),
            ty,
            is_mut: false,
            is_param: false,
            span,
        });
        id
    }

    fn bind_tmp(&mut self, expr: HirExpr, out: &mut Vec<HirStmt>) -> HirExpr {
        let ty = expr.ty;
        let span = expr.span;
        if matches!(
            expr.kind,
            HirExprKind::Unit
                | HirExprKind::BoolLit(_)
                | HirExprKind::IntLit(_)
                | HirExprKind::FloatLit(_)
                | HirExprKind::CharLit(_)
                | HirExprKind::SizeOf(_)
                | HirExprKind::AlignOf(_)
                | HirExprKind::StrLit(_)
                | HirExprKind::ByteStrLit(_)
                | HirExprKind::CStrLit(_)
                | HirExprKind::FnRef(_)
                | HirExprKind::ExternFnRef(_)
                | HirExprKind::Local(_)
                | HirExprKind::Global(_)
        ) {
            return expr;
        }
        let lid = self.alloc_tmp(ty, span);
        out.push(HirStmt::Let {
            pat: HirPat {
                kind: HirPatKind::Binding {
                    local: lid,
                    by_ref: false,
                    subpat: None,
                },
                ty,
                span,
            },
            init: Some(expr),
            span,
        });
        HirExpr {
            kind: HirExprKind::Local(lid),
            ty,
            span,
        }
    }

    fn flatten_block(&mut self, blk: HirBlock) -> HirBlock {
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

    fn flatten_stmt(&mut self, stmt: HirStmt, out: &mut Vec<HirStmt>) {
        match stmt {
            HirStmt::Let { pat, init, span } => {
                let new_init = init.map(|ie| {
                    // Allow direct `let x = fut.await;` without an extra tmp when `pat` is a plain binding.
                    if matches!(pat.kind, HirPatKind::Binding { .. })
                        && let HirExprKind::Await {
                            into_fut,
                            fut_ty,
                            poll_fn,
                            poll_dyn_slot,
                            poll_ret_ty,
                            ..
                        } = ie.kind
                    {
                        let flat_fut = self.flatten_expr(*into_fut, out);
                        let idx = self.await_points.len() as u32;
                        self.await_points.push(HirAwaitPoint {
                            fut_ty,
                            drop_fn: None,
                        });
                        return HirExpr {
                            kind: HirExprKind::Await {
                                into_fut: Box::new(flat_fut),
                                fut_ty,
                                poll_fn,
                                poll_dyn_slot,
                                poll_ret_ty,
                                await_idx: idx,
                            },
                            ty: ie.ty,
                            span: ie.span,
                        };
                    }
                    self.flatten_stmt_expr(ie, out)
                });
                out.push(HirStmt::Let {
                    pat,
                    init: new_init,
                    span,
                });
            }
            HirStmt::Expr { expr: e, span } => {
                if let HirExprKind::Await {
                    into_fut,
                    fut_ty,
                    poll_fn,
                    poll_dyn_slot,
                    poll_ret_ty,
                    ..
                } = e.kind
                {
                    let mut stmt_hoist = Vec::new();
                    let flat_fut = self.flatten_expr(*into_fut, &mut stmt_hoist);
                    let idx = self.await_points.len() as u32;
                    self.await_points.push(HirAwaitPoint {
                        fut_ty,
                        drop_fn: None,
                    });
                    let await_stmt = HirStmt::Expr {
                        expr: HirExpr {
                            kind: HirExprKind::Await {
                                into_fut: Box::new(flat_fut),
                                fut_ty,
                                poll_fn,
                                poll_dyn_slot,
                                poll_ret_ty,
                                await_idx: idx,
                            },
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
                                    block: HirBlock {
                                        stmts: stmt_hoist,
                                        tail: None,
                                        ty: TY_UNIT,
                                        span,
                                    },
                                },
                                ty: TY_UNIT,
                                span,
                            },
                            span,
                        });
                    }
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
                                    block: HirBlock {
                                        stmts: stmt_hoist,
                                        tail: None,
                                        ty: TY_UNIT,
                                        span,
                                    },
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

    fn flatten_expr_list(&mut self, exprs: Vec<HirExpr>, out: &mut Vec<HirStmt>) -> Vec<HirExpr> {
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

    fn flatten_place(&mut self, place: HirExpr, out: &mut Vec<HirStmt>) -> HirExpr {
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

    fn flatten_expr(&mut self, expr: HirExpr, out: &mut Vec<HirStmt>) -> HirExpr {
        let fe = self.flatten_stmt_expr(expr, out);
        if expr_has_await(&fe) {
            self.bind_tmp(fe, out)
        } else {
            fe
        }
    }

    fn flatten_stmt_expr(&mut self, expr: HirExpr, out: &mut Vec<HirStmt>) -> HirExpr {
        // Even without an inner `.await`, hoist non-place `&rvalue` / `&mut rvalue`
        // into a State-backed `HirLocal` so references created before an `.await`
        // never point into a transient poll stack frame.
        if !expr_has_await(&expr) {
            return self.hoist_rvalue_borrows(expr, out);
        }
        let ty = expr.ty;
        let span = expr.span;
        match expr.kind {
            HirExprKind::Await {
                into_fut,
                fut_ty,
                poll_fn,
                poll_dyn_slot,
                poll_ret_ty,
                ..
            } => {
                let flat_fut = self.flatten_expr(*into_fut, out);
                let idx = self.await_points.len() as u32;
                self.await_points.push(HirAwaitPoint {
                    fut_ty,
                    drop_fn: None,
                });
                let aw = HirExpr {
                    kind: HirExprKind::Await {
                        into_fut: Box::new(flat_fut),
                        fut_ty,
                        poll_fn,
                        poll_dyn_slot,
                        poll_ret_ty,
                        await_idx: idx,
                    },
                    ty,
                    span,
                };
                let lid = self.alloc_tmp(ty, span);
                out.push(HirStmt::Let {
                    pat: HirPat {
                        kind: HirPatKind::Binding {
                            local: lid,
                            by_ref: false,
                            subpat: None,
                        },
                        ty,
                        span,
                    },
                    init: Some(aw),
                    span,
                });
                HirExpr {
                    kind: HirExprKind::Local(lid),
                    ty,
                    span,
                }
            }
            HirExprKind::Block { label_id, block } => {
                let fb = self.flatten_block(block);
                HirExpr {
                    kind: HirExprKind::Block {
                        label_id,
                        block: fb,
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
                let fc = self.flatten_expr(*cond, out);
                let ft = self.flatten_block(then_blk);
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
                                block: HirBlock {
                                    stmts: estmts,
                                    tail: Some(Box::new(ev)),
                                    ty: ev_ty,
                                    span: ev_span,
                                },
                            },
                            ty: ev_ty,
                            span: ev_span,
                        })
                    }
                });
                HirExpr {
                    kind: HirExprKind::If {
                        cond: Box::new(fc),
                        then_blk: ft,
                        else_expr: fe,
                    },
                    ty,
                    span,
                }
            }
            HirExprKind::Match {
                scrutinee,
                arms,
                drop_before_else,
            } => {
                let fs = self.flatten_expr(*scrutinee, out);
                let fs = self.bind_tmp(fs, out);
                let new_arms = arms
                    .into_iter()
                    .map(|arm| {
                        let guard = arm.guard.map(|g| {
                            let mut gstmts = Vec::new();
                            let gv = self.flatten_expr(g, &mut gstmts);
                            if gstmts.is_empty() {
                                gv
                            } else {
                                let gv_span = gv.span;
                                HirExpr {
                                    kind: HirExprKind::Block {
                                        label_id: None,
                                        block: HirBlock {
                                            stmts: gstmts,
                                            tail: Some(Box::new(gv)),
                                            ty: TY_BOOL,
                                            span: gv_span,
                                        },
                                    },
                                    ty: TY_BOOL,
                                    span: gv_span,
                                }
                            }
                        });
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
                                    block: HirBlock {
                                        stmts: bstmts,
                                        tail: Some(Box::new(bv)),
                                        ty: bv_ty,
                                        span: bv_span,
                                    },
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
                HirExpr {
                    kind: HirExprKind::Match {
                        scrutinee: Box::new(fs),
                        arms: new_arms,
                        drop_before_else,
                    },
                    ty,
                    span,
                }
            }
            HirExprKind::Loop { label_id, body } => {
                let fb = self.flatten_block(body);
                HirExpr {
                    kind: HirExprKind::Loop { label_id, body: fb },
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
                        then_blk: HirBlock {
                            stmts: rstmts,
                            tail: Some(Box::new(fr)),
                            ty: TY_BOOL,
                            span,
                        },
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
                        then_blk: HirBlock {
                            stmts: Vec::new(),
                            tail: Some(Box::new(HirExpr {
                                kind: HirExprKind::BoolLit(true),
                                ty: TY_BOOL,
                                span,
                            })),
                            ty: TY_BOOL,
                            span,
                        },
                        else_expr: Some(Box::new(HirExpr {
                            kind: HirExprKind::Block {
                                label_id: None,
                                block: HirBlock {
                                    stmts: rstmts,
                                    tail: Some(Box::new(fr)),
                                    ty: TY_BOOL,
                                    span,
                                },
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
                    self.bind_mut_tmp(v, out)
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
                let fl = self.flatten_place(*lhs, out);
                let fr = self.flatten_expr(*rhs, out);
                let fr = self.bind_tmp(fr, out);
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
            HirExprKind::CallIndirect { callee, args } => {
                let args_aw = args.iter().any(expr_has_await);
                let fc = self.flatten_expr(*callee, out);
                let fc = if args_aw { self.bind_tmp(fc, out) } else { fc };
                let fargs = self.flatten_expr_list(args, out);
                HirExpr {
                    kind: HirExprKind::CallIndirect {
                        callee: Box::new(fc),
                        args: fargs,
                    },
                    ty,
                    span,
                }
            }
            HirExprKind::DynMethodCall {
                receiver,
                slot,
                args,
                self_param_ty,
                param_tys,
                ret_ty,
            } => {
                let args_aw = args.iter().any(expr_has_await);
                let fr = self.flatten_expr(*receiver, out);
                let fr = if args_aw { self.bind_tmp(fr, out) } else { fr };
                let fargs = self.flatten_expr_list(args, out);
                HirExpr {
                    kind: HirExprKind::DynMethodCall {
                        receiver: Box::new(fr),
                        slot,
                        args: fargs,
                        self_param_ty,
                        param_tys,
                        ret_ty,
                    },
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
            HirExprKind::EnumInit {
                variant_idx,
                discriminant,
                fields,
            } => {
                let (idxs, vals): (Vec<usize>, Vec<HirExpr>) = fields.into_iter().unzip();
                let fvals = self.flatten_expr_list(vals, out);
                HirExpr {
                    kind: HirExprKind::EnumInit {
                        variant_idx,
                        discriminant,
                        fields: idxs.into_iter().zip(fvals).collect(),
                    },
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
                let fb = self.flatten_expr(*base, out);
                let fb = if idx_aw { self.bind_tmp(fb, out) } else { fb };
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
                let fb = self.flatten_expr(*base, out);
                let fb = if rest_aw { self.bind_tmp(fb, out) } else { fb };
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
            HirExprKind::AtomicOp {
                op,
                order,
                ptr,
                val,
                val2,
                elem_ty,
            } => {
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
                    kind: HirExprKind::AtomicOp {
                        op,
                        order,
                        ptr: fp,
                        val: fv,
                        val2: fv2,
                        elem_ty,
                    },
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
            HirExprKind::FormatPrint {
                stderr,
                newline,
                fmt,
                args,
            } => {
                let fargs = self.flatten_expr_list(args, out);
                HirExpr {
                    kind: HirExprKind::FormatPrint {
                        stderr,
                        newline,
                        fmt,
                        args: fargs,
                    },
                    ty,
                    span,
                }
            }
            HirExprKind::Panic { fmt, args } => {
                let fargs = self.flatten_expr_list(args, out);
                HirExpr {
                    kind: HirExprKind::Panic { fmt, args: fargs },
                    ty,
                    span,
                }
            }
            HirExprKind::AssertEq {
                is_ne,
                lhs,
                rhs,
                msg,
            } => {
                let rhs_aw = expr_has_await(&rhs);
                let fl = self.flatten_expr(*lhs, out);
                let fl = if rhs_aw { self.bind_tmp(fl, out) } else { fl };
                let fr = self.flatten_expr(*rhs, out);
                HirExpr {
                    kind: HirExprKind::AssertEq {
                        is_ne,
                        lhs: Box::new(fl),
                        rhs: Box::new(fr),
                        msg,
                    },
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

    fn bind_mut_tmp(&mut self, expr: HirExpr, out: &mut Vec<HirStmt>) -> HirExpr {
        let ty = expr.ty;
        let span = expr.span;
        let lid = LocalId(self.locals.len() as u32);
        self.locals.push(HirLocal {
            id: lid,
            name: format!("__arval_{}", lid.0),
            ty,
            is_mut: true,
            is_param: false,
            span,
        });
        out.push(HirStmt::Let {
            pat: HirPat {
                kind: HirPatKind::Binding {
                    local: lid,
                    by_ref: false,
                    subpat: None,
                },
                ty,
                span,
            },
            init: Some(expr),
            span,
        });
        HirExpr {
            kind: HirExprKind::Local(lid),
            ty,
            span,
        }
    }

    fn hoist_rvalue_borrows(&mut self, expr: HirExpr, out: &mut Vec<HirStmt>) -> HirExpr {
        let ty = expr.ty;
        let span = expr.span;
        match expr.kind {
            HirExprKind::Unary {
                op:
                    op @ (UnaryOp::AddrOf
                    | UnaryOp::AddrOfMut
                    | UnaryOp::RawAddrOfConst
                    | UnaryOp::RawAddrOfMut),
                expr: inner,
            } => {
                if is_hir_place(self.types, &inner) {
                    let fe = self.hoist_rvalue_borrows(*inner, out);
                    HirExpr {
                        kind: HirExprKind::Unary {
                            op,
                            expr: Box::new(fe),
                        },
                        ty,
                        span,
                    }
                } else {
                    let fi = self.hoist_rvalue_borrows(*inner, out);
                    let tmp = self.bind_mut_tmp(fi, out);
                    HirExpr {
                        kind: HirExprKind::Unary {
                            op,
                            expr: Box::new(tmp),
                        },
                        ty,
                        span,
                    }
                }
            }
            HirExprKind::Unary { op, expr: inner } => HirExpr {
                kind: HirExprKind::Unary {
                    op,
                    expr: Box::new(self.hoist_rvalue_borrows(*inner, out)),
                },
                ty,
                span,
            },
            HirExprKind::Binary { op, lhs, rhs } => HirExpr {
                kind: HirExprKind::Binary {
                    op,
                    lhs: Box::new(self.hoist_rvalue_borrows(*lhs, out)),
                    rhs: Box::new(self.hoist_rvalue_borrows(*rhs, out)),
                },
                ty,
                span,
            },
            HirExprKind::Assign { lhs, rhs } => HirExpr {
                kind: HirExprKind::Assign {
                    lhs: Box::new(self.hoist_rvalue_borrows(*lhs, out)),
                    rhs: Box::new(self.hoist_rvalue_borrows(*rhs, out)),
                },
                ty,
                span,
            },
            HirExprKind::CompoundAssign { op, lhs, rhs } => HirExpr {
                kind: HirExprKind::CompoundAssign {
                    op,
                    lhs: Box::new(self.hoist_rvalue_borrows(*lhs, out)),
                    rhs: Box::new(self.hoist_rvalue_borrows(*rhs, out)),
                },
                ty,
                span,
            },
            HirExprKind::Cast { expr: inner } => HirExpr {
                kind: HirExprKind::Cast {
                    expr: Box::new(self.hoist_rvalue_borrows(*inner, out)),
                },
                ty,
                span,
            },
            HirExprKind::UnsizeToDyn {
                expr: inner,
                vtable,
            } => HirExpr {
                kind: HirExprKind::UnsizeToDyn {
                    expr: Box::new(self.hoist_rvalue_borrows(*inner, out)),
                    vtable,
                },
                ty,
                span,
            },
            HirExprKind::DynUpcast {
                expr: inner,
                vtable_slot,
            } => HirExpr {
                kind: HirExprKind::DynUpcast {
                    expr: Box::new(self.hoist_rvalue_borrows(*inner, out)),
                    vtable_slot,
                },
                ty,
                span,
            },
            HirExprKind::Transmute(inner) => HirExpr {
                kind: HirExprKind::Transmute(Box::new(self.hoist_rvalue_borrows(*inner, out))),
                ty,
                span,
            },
            HirExprKind::DropBoxDyn {
                ptr: inner,
                free_mem,
            } => HirExpr {
                kind: HirExprKind::DropBoxDyn {
                    ptr: Box::new(self.hoist_rvalue_borrows(*inner, out)),
                    free_mem,
                },
                ty,
                span,
            },
            HirExprKind::SliceLen(inner) => HirExpr {
                kind: HirExprKind::SliceLen(Box::new(self.hoist_rvalue_borrows(*inner, out))),
                ty,
                span,
            },
            HirExprKind::SlicePtr(inner) => HirExpr {
                kind: HirExprKind::SlicePtr(Box::new(self.hoist_rvalue_borrows(*inner, out))),
                ty,
                span,
            },
            HirExprKind::MakeSlice { ptr, len } => HirExpr {
                kind: HirExprKind::MakeSlice {
                    ptr: Box::new(self.hoist_rvalue_borrows(*ptr, out)),
                    len: Box::new(self.hoist_rvalue_borrows(*len, out)),
                },
                ty,
                span,
            },
            HirExprKind::Slice {
                base,
                start,
                end,
                inclusive,
            } => HirExpr {
                kind: HirExprKind::Slice {
                    base: Box::new(self.hoist_rvalue_borrows(*base, out)),
                    start: start.map(|e| Box::new(self.hoist_rvalue_borrows(*e, out))),
                    end: end.map(|e| Box::new(self.hoist_rvalue_borrows(*e, out))),
                    inclusive,
                },
                ty,
                span,
            },
            HirExprKind::PtrWrite {
                dst,
                val,
                unaligned,
            } => HirExpr {
                kind: HirExprKind::PtrWrite {
                    dst: Box::new(self.hoist_rvalue_borrows(*dst, out)),
                    val: Box::new(self.hoist_rvalue_borrows(*val, out)),
                    unaligned,
                },
                ty,
                span,
            },
            HirExprKind::AtomicOp {
                op,
                order,
                ptr,
                val,
                val2,
                elem_ty,
            } => HirExpr {
                kind: HirExprKind::AtomicOp {
                    op,
                    order,
                    ptr: ptr.map(|e| Box::new(self.hoist_rvalue_borrows(*e, out))),
                    val: val.map(|e| Box::new(self.hoist_rvalue_borrows(*e, out))),
                    val2: val2.map(|e| Box::new(self.hoist_rvalue_borrows(*e, out))),
                    elem_ty,
                },
                ty,
                span,
            },
            HirExprKind::UnionInit { field_idx, value } => HirExpr {
                kind: HirExprKind::UnionInit {
                    field_idx,
                    value: Box::new(self.hoist_rvalue_borrows(*value, out)),
                },
                ty,
                span,
            },
            HirExprKind::ArrayInit(es) => HirExpr {
                kind: HirExprKind::ArrayInit(
                    es.into_iter()
                        .map(|e| self.hoist_rvalue_borrows(e, out))
                        .collect(),
                ),
                ty,
                span,
            },
            HirExprKind::ArrayRepeat { value, len } => HirExpr {
                kind: HirExprKind::ArrayRepeat {
                    value: Box::new(self.hoist_rvalue_borrows(*value, out)),
                    len,
                },
                ty,
                span,
            },
            HirExprKind::CallExtern { callee, args } => HirExpr {
                kind: HirExprKind::CallExtern {
                    callee,
                    args: args
                        .into_iter()
                        .map(|a| self.hoist_rvalue_borrows(a, out))
                        .collect(),
                },
                ty,
                span,
            },
            HirExprKind::CallIndirect { callee, args } => HirExpr {
                kind: HirExprKind::CallIndirect {
                    callee: Box::new(self.hoist_rvalue_borrows(*callee, out)),
                    args: args
                        .into_iter()
                        .map(|a| self.hoist_rvalue_borrows(a, out))
                        .collect(),
                },
                ty,
                span,
            },
            HirExprKind::DynMethodCall {
                receiver,
                slot,
                args,
                self_param_ty,
                param_tys,
                ret_ty,
            } => HirExpr {
                kind: HirExprKind::DynMethodCall {
                    receiver: Box::new(self.hoist_rvalue_borrows(*receiver, out)),
                    slot,
                    args: args
                        .into_iter()
                        .map(|a| self.hoist_rvalue_borrows(a, out))
                        .collect(),
                    self_param_ty,
                    param_tys,
                    ret_ty,
                },
                ty,
                span,
            },
            HirExprKind::BuiltinInt { op, lhs, rhs } => HirExpr {
                kind: HirExprKind::BuiltinInt {
                    op,
                    lhs: Box::new(self.hoist_rvalue_borrows(*lhs, out)),
                    rhs: rhs.map(|e| Box::new(self.hoist_rvalue_borrows(*e, out))),
                },
                ty,
                span,
            },
            HirExprKind::BuiltinFloat { op, lhs, rhs } => HirExpr {
                kind: HirExprKind::BuiltinFloat {
                    op,
                    lhs: Box::new(self.hoist_rvalue_borrows(*lhs, out)),
                    rhs: rhs.map(|e| Box::new(self.hoist_rvalue_borrows(*e, out))),
                },
                ty,
                span,
            },
            HirExprKind::FormatPrint {
                stderr,
                newline,
                fmt,
                args,
            } => HirExpr {
                kind: HirExprKind::FormatPrint {
                    stderr,
                    newline,
                    fmt,
                    args: args
                        .into_iter()
                        .map(|a| self.hoist_rvalue_borrows(a, out))
                        .collect(),
                },
                ty,
                span,
            },
            HirExprKind::Panic { fmt, args } => HirExpr {
                kind: HirExprKind::Panic {
                    fmt,
                    args: args
                        .into_iter()
                        .map(|a| self.hoist_rvalue_borrows(a, out))
                        .collect(),
                },
                ty,
                span,
            },
            HirExprKind::AssertEq {
                is_ne,
                lhs,
                rhs,
                msg,
            } => HirExpr {
                kind: HirExprKind::AssertEq {
                    is_ne,
                    lhs: Box::new(self.hoist_rvalue_borrows(*lhs, out)),
                    rhs: Box::new(self.hoist_rvalue_borrows(*rhs, out)),
                    msg,
                },
                ty,
                span,
            },
            HirExprKind::Break { label_id, value } => HirExpr {
                kind: HirExprKind::Break {
                    label_id,
                    value: value.map(|v| Box::new(self.hoist_rvalue_borrows(*v, out))),
                },
                ty,
                span,
            },
            HirExprKind::Return { value } => HirExpr {
                kind: HirExprKind::Return {
                    value: value.map(|v| Box::new(self.hoist_rvalue_borrows(*v, out))),
                },
                ty,
                span,
            },
            HirExprKind::Match {
                scrutinee,
                arms,
                drop_before_else,
            } => HirExpr {
                kind: HirExprKind::Match {
                    scrutinee: Box::new(self.hoist_rvalue_borrows(*scrutinee, out)),
                    arms: arms
                        .into_iter()
                        .map(|arm| {
                            let guard = arm.guard.map(|g| {
                                let mut gs = Vec::new();
                                let gv = self.hoist_rvalue_borrows(g, &mut gs);
                                if gs.is_empty() {
                                    gv
                                } else {
                                    let gty = gv.ty;
                                    let gsp = gv.span;
                                    HirExpr {
                                        kind: HirExprKind::Block {
                                            label_id: None,
                                            block: HirBlock {
                                                stmts: gs,
                                                tail: Some(Box::new(gv)),
                                                ty: gty,
                                                span: gsp,
                                            },
                                        },
                                        ty: gty,
                                        span: gsp,
                                    }
                                }
                            });
                            let mut bs = Vec::new();
                            let bv = self.hoist_rvalue_borrows(arm.body, &mut bs);
                            let body = if bs.is_empty() {
                                bv
                            } else {
                                let bty = bv.ty;
                                let bsp = bv.span;
                                HirExpr {
                                    kind: HirExprKind::Block {
                                        label_id: None,
                                        block: HirBlock {
                                            stmts: bs,
                                            tail: Some(Box::new(bv)),
                                            ty: bty,
                                            span: bsp,
                                        },
                                    },
                                    ty: bty,
                                    span: bsp,
                                }
                            };
                            HirMatchArm {
                                pat: arm.pat,
                                guard,
                                body,
                                span: arm.span,
                            }
                        })
                        .collect(),
                    drop_before_else,
                },
                ty,
                span,
            },
            HirExprKind::Field {
                base,
                field_idx,
                offset,
                is_packed,
            } => HirExpr {
                kind: HirExprKind::Field {
                    base: Box::new(self.hoist_rvalue_borrows(*base, out)),
                    field_idx,
                    offset,
                    is_packed,
                },
                ty,
                span,
            },
            HirExprKind::UnionField { base, field_idx } => HirExpr {
                kind: HirExprKind::UnionField {
                    base: Box::new(self.hoist_rvalue_borrows(*base, out)),
                    field_idx,
                },
                ty,
                span,
            },
            HirExprKind::Index { base, index } => HirExpr {
                kind: HirExprKind::Index {
                    base: Box::new(self.hoist_rvalue_borrows(*base, out)),
                    index: Box::new(self.hoist_rvalue_borrows(*index, out)),
                },
                ty,
                span,
            },
            HirExprKind::Block { label_id, block } => HirExpr {
                kind: HirExprKind::Block {
                    label_id,
                    block: self.flatten_block(block),
                },
                ty,
                span,
            },
            HirExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => HirExpr {
                kind: HirExprKind::If {
                    cond: Box::new(self.hoist_rvalue_borrows(*cond, out)),
                    then_blk: self.flatten_block(then_blk),
                    else_expr: else_expr.map(|e| {
                        let mut es = Vec::new();
                        let ev = self.hoist_rvalue_borrows(*e, &mut es);
                        if es.is_empty() {
                            Box::new(ev)
                        } else {
                            let ev_ty = ev.ty;
                            let ev_span = ev.span;
                            Box::new(HirExpr {
                                kind: HirExprKind::Block {
                                    label_id: None,
                                    block: HirBlock {
                                        stmts: es,
                                        tail: Some(Box::new(ev)),
                                        ty: ev_ty,
                                        span: ev_span,
                                    },
                                },
                                ty: ev_ty,
                                span: ev_span,
                            })
                        }
                    }),
                },
                ty,
                span,
            },
            HirExprKind::Loop { label_id, body } => HirExpr {
                kind: HirExprKind::Loop {
                    label_id,
                    body: self.flatten_block(body),
                },
                ty,
                span,
            },
            HirExprKind::ArrayToSlice { array_ptr, len } => HirExpr {
                kind: HirExprKind::ArrayToSlice {
                    array_ptr: Box::new(self.hoist_rvalue_borrows(*array_ptr, out)),
                    len,
                },
                ty,
                span,
            },
            HirExprKind::CallDirect { callee, args } => HirExpr {
                kind: HirExprKind::CallDirect {
                    callee,
                    args: args
                        .into_iter()
                        .map(|a| self.hoist_rvalue_borrows(a, out))
                        .collect(),
                },
                ty,
                span,
            },
            HirExprKind::StructInit { fields } => HirExpr {
                kind: HirExprKind::StructInit {
                    fields: fields
                        .into_iter()
                        .map(|(i, e)| (i, self.hoist_rvalue_borrows(e, out)))
                        .collect(),
                },
                ty,
                span,
            },
            HirExprKind::EnumInit {
                variant_idx,
                discriminant,
                fields,
            } => HirExpr {
                kind: HirExprKind::EnumInit {
                    variant_idx,
                    discriminant,
                    fields: fields
                        .into_iter()
                        .map(|(i, e)| (i, self.hoist_rvalue_borrows(e, out)))
                        .collect(),
                },
                ty,
                span,
            },
            HirExprKind::TupleInit(es) => HirExpr {
                kind: HirExprKind::TupleInit(
                    es.into_iter()
                        .map(|e| self.hoist_rvalue_borrows(e, out))
                        .collect(),
                ),
                ty,
                span,
            },
            other => HirExpr {
                kind: other,
                ty,
                span,
            },
        }
    }
}

fn is_hir_place(types: &TypeTable, e: &HirExpr) -> bool {
    match &e.kind {
        HirExprKind::Local(_) | HirExprKind::Global(_) | HirExprKind::ConstBytes { .. } => true,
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

fn block_has_await(b: &HirBlock) -> bool {
    b.stmts.iter().any(|s| match s {
        HirStmt::Let { init, .. } => init.as_ref().is_some_and(expr_has_await),
        HirStmt::Expr { expr: e, .. } => expr_has_await(e),
        HirStmt::StorageDead { .. } => false,
    }) || b.tail.as_deref().is_some_and(expr_has_await)
}

pub(super) fn expr_has_await(e: &HirExpr) -> bool {
    match &e.kind {
        HirExprKind::Await { .. } => true,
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
        HirExprKind::Match {
            scrutinee, arms, ..
        } => {
            expr_has_await(scrutinee)
                || arms.iter().any(|a| {
                    a.guard.as_ref().is_some_and(expr_has_await) || expr_has_await(&a.body)
                })
        }
        HirExprKind::InlineAsm {
            operands, labels, ..
        } => {
            operands.iter().any(|op| match op {
                HirAsmOperand::In { expr, .. } => expr_has_await(expr),
                HirAsmOperand::Out { place, .. } => place.as_ref().is_some_and(expr_has_await),
                HirAsmOperand::InOut {
                    in_expr, out_place, ..
                } => expr_has_await(in_expr) || out_place.as_ref().is_some_and(expr_has_await),
            }) || labels.iter().any(block_has_await)
        }
        HirExprKind::Break { value, .. } | HirExprKind::Return { value } => {
            value.as_deref().is_some_and(expr_has_await)
        }
        HirExprKind::Unary { expr, .. }
        | HirExprKind::Cast { expr }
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
        }
        | HirExprKind::AssertEq { lhs, rhs, .. } => expr_has_await(lhs) || expr_has_await(rhs),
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
        | HirExprKind::ArrayInit(args)
        | HirExprKind::FormatPrint { args, .. }
        | HirExprKind::Panic { args, .. } => args.iter().any(expr_has_await),
        HirExprKind::CallIndirect { callee, args }
        | HirExprKind::DynMethodCall {
            receiver: callee,
            args,
            ..
        } => expr_has_await(callee) || args.iter().any(expr_has_await),
        HirExprKind::StructInit { fields } | HirExprKind::EnumInit { fields, .. } => {
            fields.iter().any(|(_, e)| expr_has_await(e))
        }
        HirExprKind::AtomicOp { ptr, val, val2, .. } => {
            ptr.as_deref().is_some_and(expr_has_await)
                || val.as_deref().is_some_and(expr_has_await)
                || val2.as_deref().is_some_and(expr_has_await)
        }
        _ => false,
    }
}

fn refresh_block_field_offsets(b: &mut HirBlock, types: &TypeTable) {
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

fn refresh_expr_field_offsets(e: &mut HirExpr, types: &TypeTable) {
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
        HirExprKind::Match {
            scrutinee, arms, ..
        } => {
            refresh_expr_field_offsets(scrutinee, types);
            for a in arms {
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
        | HirExprKind::SlicePtr(expr)
        | HirExprKind::Await { into_fut: expr, .. } => {
            refresh_expr_field_offsets(expr, types);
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
        }
        | HirExprKind::AssertEq { lhs, rhs, .. } => {
            refresh_expr_field_offsets(lhs, types);
            refresh_expr_field_offsets(rhs, types);
        }
        HirExprKind::BuiltinInt { lhs, rhs, .. } | HirExprKind::BuiltinFloat { lhs, rhs, .. } => {
            refresh_expr_field_offsets(lhs, types);
            if let Some(r) = rhs {
                refresh_expr_field_offsets(r, types);
            }
        }
        HirExprKind::InlineAsm {
            operands, labels, ..
        } => {
            for op in operands {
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
            for blk in labels {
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
        | HirExprKind::ArrayInit(args)
        | HirExprKind::FormatPrint { args, .. }
        | HirExprKind::Panic { args, .. } => {
            for a in args {
                refresh_expr_field_offsets(a, types);
            }
        }
        HirExprKind::CallIndirect { callee, args }
        | HirExprKind::DynMethodCall {
            receiver: callee,
            args,
            ..
        } => {
            refresh_expr_field_offsets(callee, types);
            for a in args {
                refresh_expr_field_offsets(a, types);
            }
        }
        HirExprKind::StructInit { fields } | HirExprKind::EnumInit { fields, .. } => {
            for (_, f) in fields {
                refresh_expr_field_offsets(f, types);
            }
        }
        HirExprKind::AtomicOp { ptr, val, val2, .. } => {
            if let Some(p) = ptr {
                refresh_expr_field_offsets(p, types);
            }
            if let Some(v) = val {
                refresh_expr_field_offsets(v, types);
            }
            if let Some(v2) = val2 {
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
fn compute_async_state_locals(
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
                    HirPatKind::EnumVariant { fields, .. } | HirPatKind::Struct { fields } => {
                        fields.iter().any(|(_, p)| Self::pat_has_by_ref(p))
                    }
                    HirPatKind::Tuple { elems } | HirPatKind::Array { elems } => {
                        elems.iter().any(|(_, p)| Self::pat_has_by_ref(p))
                    }
                    HirPatKind::Slice {
                        prefix,
                        rest_binding,
                        suffix,
                        ..
                    } => {
                        rest_binding.is_some()
                            || prefix.iter().any(Self::pat_has_by_ref)
                            || suffix.iter().any(Self::pat_has_by_ref)
                    }
                    HirPatKind::Deref(inner) => Self::pat_has_by_ref(inner),
                    HirPatKind::Or(alts) => alts.iter().any(Self::pat_has_by_ref),
                    HirPatKind::Wildcard
                    | HirPatKind::IntLit(_)
                    | HirPatKind::FloatLit(_)
                    | HirPatKind::BoolLit(_)
                    | HirPatKind::StrLit(_)
                    | HirPatKind::ByteStrLit(_)
                    | HirPatKind::IntRange { .. }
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
                    HirPatKind::EnumVariant { fields, .. } | HirPatKind::Struct { fields } => {
                        for (_, p) in fields {
                            self.visit_pat(p);
                        }
                    }
                    HirPatKind::Tuple { elems } | HirPatKind::Array { elems } => {
                        for (_, p) in elems {
                            self.visit_pat(p);
                        }
                    }
                    HirPatKind::Slice {
                        prefix,
                        rest_binding,
                        suffix,
                        ..
                    } => {
                        for p in prefix {
                            self.visit_pat(p);
                        }
                        if let Some(rb) = rest_binding {
                            self.touch(*rb);
                        }
                        for p in suffix {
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
                    | HirPatKind::IntRange { .. }
                    | HirPatKind::FloatRange { .. } => {}
                }
            }

            fn block_has_await(blk: &HirBlock) -> bool {
                blk.stmts.iter().any(Self::stmt_has_await)
                    || blk.tail.as_deref().is_some_and(Self::expr_has_await)
            }

            fn stmt_has_await(st: &HirStmt) -> bool {
                match st {
                    HirStmt::Let { init, .. } => init.as_ref().is_some_and(Self::expr_has_await),
                    HirStmt::Expr { expr, .. } => Self::expr_has_await(expr),
                    HirStmt::StorageDead { .. } => false,
                }
            }

            fn expr_has_await(e: &HirExpr) -> bool {
                match &e.kind {
                    HirExprKind::Await { .. } => true,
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
                    HirExprKind::Match {
                        scrutinee, arms, ..
                    } => {
                        Self::expr_has_await(scrutinee)
                            || arms.iter().any(|a| {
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
                    }
                    | HirExprKind::AssertEq { lhs, rhs, .. } => {
                        Self::expr_has_await(lhs) || Self::expr_has_await(rhs)
                    }
                    HirExprKind::CallDirect { args, .. }
                    | HirExprKind::CallExtern { args, .. }
                    | HirExprKind::TupleInit(args)
                    | HirExprKind::ArrayInit(args)
                    | HirExprKind::FormatPrint { args, .. }
                    | HirExprKind::Panic { args, .. } => args.iter().any(Self::expr_has_await),
                    HirExprKind::CallIndirect { callee, args }
                    | HirExprKind::DynMethodCall {
                        receiver: callee,
                        args,
                        ..
                    } => Self::expr_has_await(callee) || args.iter().any(Self::expr_has_await),
                    HirExprKind::StructInit { fields } | HirExprKind::EnumInit { fields, .. } => {
                        fields.iter().any(|(_, f)| Self::expr_has_await(f))
                    }
                    HirExprKind::Slice {
                        base, start, end, ..
                    } => {
                        Self::expr_has_await(base)
                            || start.as_deref().is_some_and(Self::expr_has_await)
                            || end.as_deref().is_some_and(Self::expr_has_await)
                    }
                    HirExprKind::AtomicOp { ptr, val, val2, .. } => {
                        ptr.as_deref().is_some_and(Self::expr_has_await)
                            || val.as_deref().is_some_and(Self::expr_has_await)
                            || val2.as_deref().is_some_and(Self::expr_has_await)
                    }
                    HirExprKind::BuiltinInt { lhs, rhs, .. }
                    | HirExprKind::BuiltinFloat { lhs, rhs, .. } => {
                        Self::expr_has_await(lhs)
                            || rhs.as_deref().is_some_and(Self::expr_has_await)
                    }
                    HirExprKind::InlineAsm {
                        operands, labels, ..
                    } => {
                        operands.iter().any(|op| match op {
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
                        }) || labels.iter().any(Self::block_has_await)
                    }
                    HirExprKind::Unit
                    | HirExprKind::IntLit(_)
                    | HirExprKind::FloatLit(_)
                    | HirExprKind::BoolLit(_)
                    | HirExprKind::CharLit(_)
                    | HirExprKind::SizeOf(_)
                    | HirExprKind::AlignOf(_)
                    | HirExprKind::StrLit(_)
                    | HirExprKind::ByteStrLit(_)
                    | HirExprKind::CStrLit(_)
                    | HirExprKind::Local(_)
                    | HirExprKind::Global(_)
                    | HirExprKind::FnRef(_)
                    | HirExprKind::ExternFnRef(_)
                    | HirExprKind::ConstBytes { .. }
                    | HirExprKind::Continue { .. }
                    | HirExprKind::NakedAsm { .. } => false,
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
                    HirExprKind::Await { into_fut, .. } => {
                        self.visit_expr(into_fut);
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
                    HirExprKind::Match {
                        scrutinee, arms, ..
                    } => {
                        if arms.iter().any(|a| Self::pat_has_by_ref(&a.pat)) {
                            self.mark_root_addr_taken(scrutinee);
                        }
                        self.visit_expr(scrutinee);
                        for arm in arms {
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
                    }
                    | HirExprKind::AssertEq { lhs, rhs, .. } => {
                        self.visit_expr(lhs);
                        self.visit_expr(rhs);
                    }
                    HirExprKind::CallDirect { args, .. }
                    | HirExprKind::CallExtern { args, .. }
                    | HirExprKind::TupleInit(args)
                    | HirExprKind::ArrayInit(args)
                    | HirExprKind::FormatPrint { args, .. }
                    | HirExprKind::Panic { args, .. } => {
                        for a in args {
                            self.visit_expr(a);
                        }
                    }
                    HirExprKind::CallIndirect { callee, args }
                    | HirExprKind::DynMethodCall {
                        receiver: callee,
                        args,
                        ..
                    } => {
                        self.visit_expr(callee);
                        for a in args {
                            self.visit_expr(a);
                        }
                    }
                    HirExprKind::StructInit { fields } | HirExprKind::EnumInit { fields, .. } => {
                        for (_, f) in fields {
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
                    HirExprKind::AtomicOp { ptr, val, val2, .. } => {
                        if let Some(p) = ptr {
                            self.visit_expr(p);
                        }
                        if let Some(v) = val {
                            self.visit_expr(v);
                        }
                        if let Some(v2) = val2 {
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
                    HirExprKind::InlineAsm {
                        operands, labels, ..
                    } => {
                        for op in operands {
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
                        for blk in labels {
                            self.visit_block(blk);
                        }
                    }
                    HirExprKind::Unit
                    | HirExprKind::IntLit(_)
                    | HirExprKind::FloatLit(_)
                    | HirExprKind::BoolLit(_)
                    | HirExprKind::CharLit(_)
                    | HirExprKind::SizeOf(_)
                    | HirExprKind::AlignOf(_)
                    | HirExprKind::StrLit(_)
                    | HirExprKind::ByteStrLit(_)
                    | HirExprKind::CStrLit(_)
                    | HirExprKind::Global(_)
                    | HirExprKind::FnRef(_)
                    | HirExprKind::ExternFnRef(_)
                    | HirExprKind::ConstBytes { .. }
                    | HirExprKind::Continue { .. }
                    | HirExprKind::NakedAsm { .. } => {}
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
