//! Synthesized `drop_in_place` HIR glue generation for structs, enums, tuples,
//! arrays, `Box<T>`, slices, and `dyn Trait` objects.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::rust::ast::{BinOpKind, UnaryOp};
use crate::rust::diag::RustError;
use crate::rust::hir::*;
use crate::rust::sema::{FnSig, Sema};
use crate::rust::span::Span;
use crate::rust::types::*;

impl Sema {
    #[allow(clippy::too_many_arguments)]
    fn emit_slice_elem_drop_loop(
        &mut self,
        locals: &mut Vec<HirLocal>,
        stmts: &mut Vec<HirStmt>,
        fat_lid: LocalId,
        fat_ptr_ty: TypeId,
        len_lid: LocalId,
        elem: TypeId,
        span: Span,
    ) -> Result<(), RustError> {
        let Some(df) = self.get_or_create_drop_glue(elem, span)? else {
            return Ok(());
        };
        let loop_lbl = self.fresh_label_id();
        let idx_lid = LocalId(locals.len() as u32);
        locals.push(HirLocal {
            id: idx_lid,
            name: String::from("__bs_i"),
            ty: TY_USIZE,
            is_mut: true,
            is_param: false,
            span,
        });
        let eptr_ty = self.types.intern_ptr(true, elem);
        let eref_ty = self.types.intern_ref(true, elem);
        let elem_place = HirExpr {
            kind: HirExprKind::Index {
                base: Box::new(HirExpr {
                    kind: HirExprKind::Local(fat_lid),
                    ty: fat_ptr_ty,
                    span,
                }),
                index: Box::new(HirExpr {
                    kind: HirExprKind::Local(idx_lid),
                    ty: TY_USIZE,
                    span,
                }),
            },
            ty: elem,
            span,
        };
        let eptr = HirExpr {
            kind: HirExprKind::Cast {
                expr: Box::new(HirExpr {
                    kind: HirExprKind::Unary {
                        op: UnaryOp::AddrOfMut,
                        expr: Box::new(elem_place),
                    },
                    ty: eref_ty,
                    span,
                }),
            },
            ty: eptr_ty,
            span,
        };
        stmts.push(HirStmt::Let {
            pat: HirPat {
                kind: HirPatKind::Binding {
                    local: idx_lid,
                    by_ref: false,
                    subpat: None,
                },
                ty: TY_USIZE,
                span,
            },
            init: Some(HirExpr {
                kind: HirExprKind::IntLit(0),
                ty: TY_USIZE,
                span,
            }),
            span,
        });
        stmts.push(HirStmt::Expr {
            expr: HirExpr {
                kind: HirExprKind::Loop {
                    label_id: loop_lbl,
                    body: HirBlock {
                        stmts: vec![
                            HirStmt::Expr {
                                expr: HirExpr {
                                    kind: HirExprKind::If {
                                        cond: Box::new(HirExpr {
                                            kind: HirExprKind::Binary {
                                                op: BinOpKind::Ge,
                                                lhs: Box::new(HirExpr {
                                                    kind: HirExprKind::Local(idx_lid),
                                                    ty: TY_USIZE,
                                                    span,
                                                }),
                                                rhs: Box::new(HirExpr {
                                                    kind: HirExprKind::Local(len_lid),
                                                    ty: TY_USIZE,
                                                    span,
                                                }),
                                            },
                                            ty: TY_BOOL,
                                            span,
                                        }),
                                        then_blk: HirBlock {
                                            stmts: vec![HirStmt::Expr {
                                                expr: HirExpr {
                                                    kind: HirExprKind::Break {
                                                        label_id: loop_lbl,
                                                        value: None,
                                                    },
                                                    ty: TY_NEVER,
                                                    span,
                                                },
                                                span,
                                            }],
                                            tail: None,
                                            ty: TY_NEVER,
                                            span,
                                        },
                                        else_expr: None,
                                    },
                                    ty: TY_UNIT,
                                    span,
                                },
                                span,
                            },
                            HirStmt::Expr {
                                expr: HirExpr {
                                    kind: HirExprKind::CallDirect {
                                        callee: df,
                                        args: vec![eptr],
                                    },
                                    ty: TY_UNIT,
                                    span,
                                },
                                span,
                            },
                            HirStmt::Expr {
                                expr: HirExpr {
                                    kind: HirExprKind::Assign {
                                        lhs: Box::new(HirExpr {
                                            kind: HirExprKind::Local(idx_lid),
                                            ty: TY_USIZE,
                                            span,
                                        }),
                                        rhs: Box::new(HirExpr {
                                            kind: HirExprKind::Binary {
                                                op: BinOpKind::Add,
                                                lhs: Box::new(HirExpr {
                                                    kind: HirExprKind::Local(idx_lid),
                                                    ty: TY_USIZE,
                                                    span,
                                                }),
                                                rhs: Box::new(HirExpr {
                                                    kind: HirExprKind::IntLit(1),
                                                    ty: TY_USIZE,
                                                    span,
                                                }),
                                            },
                                            ty: TY_USIZE,
                                            span,
                                        }),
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
                },
                ty: TY_UNIT,
                span,
            },
            span,
        });
        Ok(())
    }

    pub(crate) fn get_or_create_drop_glue(
        &mut self,
        ty: TypeId,
        span: Span,
    ) -> Result<Option<FnId>, RustError> {
        if !self.type_needs_drop(ty) {
            return Ok(None);
        }
        if let Some(&fid) = self.drop_glue_cache.get(&ty) {
            return Ok(Some(fid));
        }

        let fid = FnId(self.fn_sigs.len() as u32);
        let ptr_ty = self.types.intern_ptr(true, ty);
        let name = format!("__drop_in_place_{}", fid.0);
        self.fn_sigs.push(FnSig {
            name: name.clone(),
            link_name: name.clone(),
            is_exported: false,
            is_c_abi: false,
            is_inline: false,
            is_always_inline: false,
            is_noinline: false,
            is_cold: false,
            self_param: None,
            params: vec![ptr_ty],
            ret: TY_UNIT,
            rpit_sig: None,
            is_rpit: false,
            needs_rpit_body: false,
        });
        self.drop_glue_cache.insert(ty, fid);
        self.drop_glue_fn_ids.insert(fid);

        let ptr_lid = LocalId(0);
        let mut locals = vec![HirLocal {
            id: ptr_lid,
            name: String::from("__ptr"),
            ty: ptr_ty,
            is_mut: false,
            is_param: true,
            span,
        }];
        let mut stmts = Vec::new();

        // Special drop glue for unsized `Box<dyn Trait>`, `Box<[T]>`, and `Box<str>`.
        if let Some(inner) = self.box_inner_ty(ty)
            && self.types.is_unsized(inner)
        {
            let fat_ptr_ty = self.types.intern_ptr(true, inner);
            let fat_field = HirExpr {
                kind: HirExprKind::Field {
                    base: Box::new(HirExpr {
                        kind: HirExprKind::Unary {
                            op: UnaryOp::Deref,
                            expr: Box::new(HirExpr {
                                kind: HirExprKind::Local(ptr_lid),
                                ty: ptr_ty,
                                span,
                            }),
                        },
                        ty,
                        span,
                    }),
                    field_idx: 0,
                    offset: 0,
                    is_packed: false,
                },
                ty: fat_ptr_ty,
                span,
            };
            match self.types.get(inner).clone() {
                TypeKind::DynTrait(_) => {
                    stmts.push(HirStmt::Expr {
                        expr: HirExpr {
                            kind: HirExprKind::DropBoxDyn {
                                ptr: Box::new(fat_field),
                                free_mem: true,
                            },
                            ty: TY_UNIT,
                            span,
                        },
                        span,
                    });
                }
                TypeKind::Slice(elem) => {
                    let fat_lid = LocalId(locals.len() as u32);
                    locals.push(HirLocal {
                        id: fat_lid,
                        name: String::from("__bs_fat"),
                        ty: fat_ptr_ty,
                        is_mut: false,
                        is_param: false,
                        span,
                    });
                    stmts.push(HirStmt::Let {
                        pat: HirPat {
                            kind: HirPatKind::Binding {
                                local: fat_lid,
                                by_ref: false,
                                subpat: None,
                            },
                            ty: fat_ptr_ty,
                            span,
                        },
                        init: Some(fat_field),
                        span,
                    });
                    let len_lid = LocalId(locals.len() as u32);
                    locals.push(HirLocal {
                        id: len_lid,
                        name: String::from("__bs_len"),
                        ty: TY_USIZE,
                        is_mut: false,
                        is_param: false,
                        span,
                    });
                    stmts.push(HirStmt::Let {
                        pat: HirPat {
                            kind: HirPatKind::Binding {
                                local: len_lid,
                                by_ref: false,
                                subpat: None,
                            },
                            ty: TY_USIZE,
                            span,
                        },
                        init: Some(HirExpr {
                            kind: HirExprKind::SliceLen(Box::new(HirExpr {
                                kind: HirExprKind::Local(fat_lid),
                                ty: fat_ptr_ty,
                                span,
                            })),
                            ty: TY_USIZE,
                            span,
                        }),
                        span,
                    });
                    self.emit_slice_elem_drop_loop(
                        &mut locals,
                        &mut stmts,
                        fat_lid,
                        fat_ptr_ty,
                        len_lid,
                        elem,
                        span,
                    )?;
                    if self.types.size_of(elem) > 0
                        && let Some(free_eid) = self.resolve_core_alloc_free()
                    {
                        let u8_ptr = self.types.intern_ptr(true, crate::rust::types::TY_U8);
                        stmts.push(HirStmt::Expr {
                            expr: HirExpr {
                                kind: HirExprKind::If {
                                    cond: Box::new(HirExpr {
                                        kind: HirExprKind::Binary {
                                            op: BinOpKind::Gt,
                                            lhs: Box::new(HirExpr {
                                                kind: HirExprKind::Local(len_lid),
                                                ty: TY_USIZE,
                                                span,
                                            }),
                                            rhs: Box::new(HirExpr {
                                                kind: HirExprKind::IntLit(0),
                                                ty: TY_USIZE,
                                                span,
                                            }),
                                        },
                                        ty: TY_BOOL,
                                        span,
                                    }),
                                    then_blk: HirBlock {
                                        stmts: vec![HirStmt::Expr {
                                            expr: HirExpr {
                                                kind: HirExprKind::CallExtern {
                                                    callee: free_eid,
                                                    args: vec![HirExpr {
                                                        kind: HirExprKind::Cast {
                                                            expr: Box::new(HirExpr {
                                                                kind: HirExprKind::SlicePtr(
                                                                    Box::new(HirExpr {
                                                                        kind: HirExprKind::Local(
                                                                            fat_lid,
                                                                        ),
                                                                        ty: fat_ptr_ty,
                                                                        span,
                                                                    }),
                                                                ),
                                                                ty: u8_ptr,
                                                                span,
                                                            }),
                                                        },
                                                        ty: u8_ptr,
                                                        span,
                                                    }],
                                                },
                                                ty: TY_UNIT,
                                                span,
                                            },
                                            span,
                                        }],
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
                }
                _ => {}
            }
            self.completed_hir_fns.push(HirFn {
                id: fid,
                name: name.clone(),
                link_name: name,
                is_exported: false,
                is_c_abi: false,
                is_inline: false,
                is_always_inline: false,
                is_noinline: false,
                is_cold: false,
                params: vec![(ptr_lid, ptr_ty)],
                ret: TY_UNIT,
                locals,
                body: HirBlock {
                    stmts,
                    tail: None,
                    ty: TY_UNIT,
                    span,
                },
                async_meta: None,
                file: FileId(0),
                span,
            });
            return Ok(Some(fid));
        }

        // Unsized `dyn Trait` and `[T]` in-place drop glue (used by `core::ptr::drop_in_place`,
        // `Arc<dyn Trait>`, `Rc<dyn Trait>`, `Arc<[T]>`, and unsized struct tails).
        match self.types.get(ty).clone() {
            TypeKind::DynTrait(_) => {
                stmts.push(HirStmt::Expr {
                    expr: HirExpr {
                        kind: HirExprKind::DropBoxDyn {
                            ptr: Box::new(HirExpr {
                                kind: HirExprKind::Local(ptr_lid),
                                ty: ptr_ty,
                                span,
                            }),
                            free_mem: false,
                        },
                        ty: TY_UNIT,
                        span,
                    },
                    span,
                });
                self.completed_hir_fns.push(HirFn {
                    id: fid,
                    name: name.clone(),
                    link_name: name,
                    is_exported: false,
                    is_c_abi: false,
                    is_inline: false,
                    is_always_inline: false,
                    is_noinline: false,
                    is_cold: false,
                    params: vec![(ptr_lid, ptr_ty)],
                    ret: TY_UNIT,
                    locals,
                    body: HirBlock {
                        stmts,
                        tail: None,
                        ty: TY_UNIT,
                        span,
                    },
                    async_meta: None,
                    file: FileId(0),
                    span,
                });
                return Ok(Some(fid));
            }
            TypeKind::Slice(elem) => {
                let len_lid = LocalId(locals.len() as u32);
                locals.push(HirLocal {
                    id: len_lid,
                    name: String::from("__sl_len"),
                    ty: TY_USIZE,
                    is_mut: false,
                    is_param: false,
                    span,
                });
                stmts.push(HirStmt::Let {
                    pat: HirPat {
                        kind: HirPatKind::Binding {
                            local: len_lid,
                            by_ref: false,
                            subpat: None,
                        },
                        ty: TY_USIZE,
                        span,
                    },
                    init: Some(HirExpr {
                        kind: HirExprKind::SliceLen(Box::new(HirExpr {
                            kind: HirExprKind::Local(ptr_lid),
                            ty: ptr_ty,
                            span,
                        })),
                        ty: TY_USIZE,
                        span,
                    }),
                    span,
                });
                self.emit_slice_elem_drop_loop(
                    &mut locals,
                    &mut stmts,
                    ptr_lid,
                    ptr_ty,
                    len_lid,
                    elem,
                    span,
                )?;
                self.completed_hir_fns.push(HirFn {
                    id: fid,
                    name: name.clone(),
                    link_name: name,
                    is_exported: false,
                    is_c_abi: false,
                    is_inline: false,
                    is_always_inline: false,
                    is_noinline: false,
                    is_cold: false,
                    params: vec![(ptr_lid, ptr_ty)],
                    ret: TY_UNIT,
                    locals,
                    body: HirBlock {
                        stmts,
                        tail: None,
                        ty: TY_UNIT,
                        span,
                    },
                    async_meta: None,
                    file: FileId(0),
                    span,
                });
                return Ok(Some(fid));
            }
            _ => {}
        }

        // Step 1: call `<ty as Drop>::drop(&mut *ptr)` if `ty` implements `Drop`.
        if let Some(drop_fn) = self.resolve_drop_impl_fn(ty, span)? {
            let ref_ty = self.types.intern_ref(true, ty);
            stmts.push(HirStmt::Expr {
                expr: HirExpr {
                    kind: HirExprKind::CallDirect {
                        callee: drop_fn,
                        args: vec![HirExpr {
                            kind: HirExprKind::Cast {
                                expr: Box::new(HirExpr {
                                    kind: HirExprKind::Local(ptr_lid),
                                    ty: ptr_ty,
                                    span,
                                }),
                            },
                            ty: ref_ty,
                            span,
                        }],
                    },
                    ty: TY_UNIT,
                    span,
                },
                span,
            });
        }

        // Step 2: recursively drop owned sub-parts in declaration order.
        if !self.is_no_drop_wrapper(ty) && !self.async_futures.contains_key(&ty) {
            let deref_ptr = || HirExpr {
                kind: HirExprKind::Unary {
                    op: UnaryOp::Deref,
                    expr: Box::new(HirExpr {
                        kind: HirExprKind::Local(ptr_lid),
                        ty: ptr_ty,
                        span,
                    }),
                },
                ty,
                span,
            };
            match self.types.get(ty).clone() {
                TypeKind::Struct(st) => {
                    let packed = st.repr.packed.is_some();
                    for (idx, fi) in st.fields.iter().enumerate() {
                        if let Some(df) = self.get_or_create_drop_glue(fi.ty, span)? {
                            let fptr_ty = self.types.intern_ptr(true, fi.ty);
                            let fref_ty = self.types.intern_ref(true, fi.ty);
                            let fplace = HirExpr {
                                kind: HirExprKind::Field {
                                    base: Box::new(deref_ptr()),
                                    field_idx: idx,
                                    offset: fi.offset,
                                    is_packed: packed,
                                },
                                ty: fi.ty,
                                span,
                            };
                            let fptr = if packed
                                && !self.types.is_unsized(fi.ty)
                                && self.types.align_of(fi.ty) > 1
                            {
                                // Copy packed field into an aligned stack local before dropping.
                                let alid = LocalId(locals.len() as u32);
                                locals.push(HirLocal {
                                    id: alid,
                                    name: format!("__packed_f{idx}"),
                                    ty: fi.ty,
                                    is_mut: true,
                                    is_param: false,
                                    span,
                                });
                                stmts.push(HirStmt::Let {
                                    pat: HirPat {
                                        kind: HirPatKind::Binding {
                                            local: alid,
                                            by_ref: false,
                                            subpat: None,
                                        },
                                        ty: fi.ty,
                                        span,
                                    },
                                    init: Some(fplace),
                                    span,
                                });
                                HirExpr {
                                    kind: HirExprKind::Cast {
                                        expr: Box::new(HirExpr {
                                            kind: HirExprKind::Unary {
                                                op: UnaryOp::AddrOfMut,
                                                expr: Box::new(HirExpr {
                                                    kind: HirExprKind::Local(alid),
                                                    ty: fi.ty,
                                                    span,
                                                }),
                                            },
                                            ty: fref_ty,
                                            span,
                                        }),
                                    },
                                    ty: fptr_ty,
                                    span,
                                }
                            } else {
                                HirExpr {
                                    kind: HirExprKind::Cast {
                                        expr: Box::new(HirExpr {
                                            kind: HirExprKind::Unary {
                                                op: UnaryOp::AddrOfMut,
                                                expr: Box::new(fplace),
                                            },
                                            ty: fref_ty,
                                            span,
                                        }),
                                    },
                                    ty: fptr_ty,
                                    span,
                                }
                            };
                            stmts.push(HirStmt::Expr {
                                expr: HirExpr {
                                    kind: HirExprKind::CallDirect {
                                        callee: df,
                                        args: vec![fptr],
                                    },
                                    ty: TY_UNIT,
                                    span,
                                },
                                span,
                            });
                        }
                    }
                }
                TypeKind::Tuple(tt) => {
                    for (idx, &et) in tt.elems.iter().enumerate() {
                        if let Some(df) = self.get_or_create_drop_glue(et, span)? {
                            let fptr_ty = self.types.intern_ptr(true, et);
                            let fref_ty = self.types.intern_ref(true, et);
                            let fplace = HirExpr {
                                kind: HirExprKind::Field {
                                    base: Box::new(deref_ptr()),
                                    field_idx: idx,
                                    offset: tt.offsets[idx],
                                    is_packed: false,
                                },
                                ty: et,
                                span,
                            };
                            let fptr = HirExpr {
                                kind: HirExprKind::Cast {
                                    expr: Box::new(HirExpr {
                                        kind: HirExprKind::Unary {
                                            op: UnaryOp::AddrOfMut,
                                            expr: Box::new(fplace),
                                        },
                                        ty: fref_ty,
                                        span,
                                    }),
                                },
                                ty: fptr_ty,
                                span,
                            };
                            stmts.push(HirStmt::Expr {
                                expr: HirExpr {
                                    kind: HirExprKind::CallDirect {
                                        callee: df,
                                        args: vec![fptr],
                                    },
                                    ty: TY_UNIT,
                                    span,
                                },
                                span,
                            });
                        }
                    }
                }
                TypeKind::Array { elem, len } if len > 0 => {
                    if let Some(df) = self.get_or_create_drop_glue(elem, span)? {
                        let lid = self.fresh_label_id();
                        let idx_lid = LocalId(locals.len() as u32);
                        locals.push(HirLocal {
                            id: idx_lid,
                            name: String::from("__di"),
                            ty: TY_USIZE,
                            is_mut: true,
                            is_param: false,
                            span,
                        });
                        let eptr_ty = self.types.intern_ptr(true, elem);
                        let eref_ty = self.types.intern_ref(true, elem);
                        let elem_place = HirExpr {
                            kind: HirExprKind::Index {
                                base: Box::new(deref_ptr()),
                                index: Box::new(HirExpr {
                                    kind: HirExprKind::Local(idx_lid),
                                    ty: TY_USIZE,
                                    span,
                                }),
                            },
                            ty: elem,
                            span,
                        };
                        let eptr = HirExpr {
                            kind: HirExprKind::Cast {
                                expr: Box::new(HirExpr {
                                    kind: HirExprKind::Unary {
                                        op: UnaryOp::AddrOfMut,
                                        expr: Box::new(elem_place),
                                    },
                                    ty: eref_ty,
                                    span,
                                }),
                            },
                            ty: eptr_ty,
                            span,
                        };
                        stmts.push(HirStmt::Let {
                            pat: HirPat {
                                kind: HirPatKind::Binding {
                                    local: idx_lid,
                                    by_ref: false,
                                    subpat: None,
                                },
                                ty: TY_USIZE,
                                span,
                            },
                            init: Some(HirExpr {
                                kind: HirExprKind::IntLit(0),
                                ty: TY_USIZE,
                                span,
                            }),
                            span,
                        });
                        stmts.push(HirStmt::Expr {
                            expr: HirExpr {
                                kind: HirExprKind::Loop {
                                    label_id: lid,
                                    body: HirBlock {
                                        stmts: vec![
                                            HirStmt::Expr {
                                                expr: HirExpr {
                                                    kind: HirExprKind::If {
                                                        cond: Box::new(HirExpr {
                                                            kind: HirExprKind::Binary {
                                                                op: BinOpKind::Ge,
                                                                lhs: Box::new(HirExpr {
                                                                    kind: HirExprKind::Local(
                                                                        idx_lid,
                                                                    ),
                                                                    ty: TY_USIZE,
                                                                    span,
                                                                }),
                                                                rhs: Box::new(HirExpr {
                                                                    kind: HirExprKind::IntLit(
                                                                        len as i128,
                                                                    ),
                                                                    ty: TY_USIZE,
                                                                    span,
                                                                }),
                                                            },
                                                            ty: TY_BOOL,
                                                            span,
                                                        }),
                                                        then_blk: HirBlock {
                                                            stmts: vec![HirStmt::Expr {
                                                                expr: HirExpr {
                                                                    kind: HirExprKind::Break {
                                                                        label_id: lid,
                                                                        value: None,
                                                                    },
                                                                    ty: TY_NEVER,
                                                                    span,
                                                                },
                                                                span,
                                                            }],
                                                            tail: None,
                                                            ty: TY_NEVER,
                                                            span,
                                                        },
                                                        else_expr: None,
                                                    },
                                                    ty: TY_UNIT,
                                                    span,
                                                },
                                                span,
                                            },
                                            HirStmt::Expr {
                                                expr: HirExpr {
                                                    kind: HirExprKind::CallDirect {
                                                        callee: df,
                                                        args: vec![eptr],
                                                    },
                                                    ty: TY_UNIT,
                                                    span,
                                                },
                                                span,
                                            },
                                            HirStmt::Expr {
                                                expr: HirExpr {
                                                    kind: HirExprKind::Assign {
                                                        lhs: Box::new(HirExpr {
                                                            kind: HirExprKind::Local(idx_lid),
                                                            ty: TY_USIZE,
                                                            span,
                                                        }),
                                                        rhs: Box::new(HirExpr {
                                                            kind: HirExprKind::Binary {
                                                                op: BinOpKind::Add,
                                                                lhs: Box::new(HirExpr {
                                                                    kind: HirExprKind::Local(
                                                                        idx_lid,
                                                                    ),
                                                                    ty: TY_USIZE,
                                                                    span,
                                                                }),
                                                                rhs: Box::new(HirExpr {
                                                                    kind: HirExprKind::IntLit(1),
                                                                    ty: TY_USIZE,
                                                                    span,
                                                                }),
                                                            },
                                                            ty: TY_USIZE,
                                                            span,
                                                        }),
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
                                },
                                ty: TY_UNIT,
                                span,
                            },
                            span,
                        });
                    }
                }
                TypeKind::Enum(et) => {
                    if et.variants.len() == 1 && self.types.is_zero_sized(ty) {
                        for fi in &et.variants[0].fields {
                            if let Some(df) = self.get_or_create_drop_glue(fi.ty, span)? {
                                let fptr_ty = self.types.intern_ptr(true, fi.ty);
                                stmts.push(HirStmt::Expr {
                                    expr: HirExpr {
                                        kind: HirExprKind::CallDirect {
                                            callee: df,
                                            args: vec![HirExpr {
                                                kind: HirExprKind::Cast {
                                                    expr: Box::new(HirExpr {
                                                        kind: HirExprKind::Local(ptr_lid),
                                                        ty: ptr_ty,
                                                        span,
                                                    }),
                                                },
                                                ty: fptr_ty,
                                                span,
                                            }],
                                        },
                                        ty: TY_UNIT,
                                        span,
                                    },
                                    span,
                                });
                            }
                        }
                    } else {
                        let mut arms = Vec::new();
                        for (v_idx, var) in et.variants.iter().enumerate() {
                            let mut f_drops: Vec<(usize, TypeId, FnId)> = Vec::new();
                            for (fidx, fi) in var.fields.iter().enumerate() {
                                if let Some(df) = self.get_or_create_drop_glue(fi.ty, span)? {
                                    f_drops.push((fidx, fi.ty, df));
                                }
                            }
                            if f_drops.is_empty() {
                                continue;
                            }
                            let mut pat_fields = Vec::with_capacity(f_drops.len());
                            let mut arm_stmts = Vec::with_capacity(f_drops.len());
                            for (fidx, fty, df) in f_drops {
                                let ref_ty = self.types.intern_ref(true, fty);
                                let fptr_ty = self.types.intern_ptr(true, fty);
                                let rlid = LocalId(locals.len() as u32);
                                locals.push(HirLocal {
                                    id: rlid,
                                    name: format!("__ev_{v_idx}_{fidx}"),
                                    ty: ref_ty,
                                    is_mut: false,
                                    is_param: false,
                                    span,
                                });
                                pat_fields.push((
                                    fidx,
                                    HirPat {
                                        kind: HirPatKind::Binding {
                                            local: rlid,
                                            by_ref: true,
                                            subpat: None,
                                        },
                                        ty: fty,
                                        span,
                                    },
                                ));
                                arm_stmts.push(HirStmt::Expr {
                                    expr: HirExpr {
                                        kind: HirExprKind::CallDirect {
                                            callee: df,
                                            args: vec![HirExpr {
                                                kind: HirExprKind::Cast {
                                                    expr: Box::new(HirExpr {
                                                        kind: HirExprKind::Local(rlid),
                                                        ty: ref_ty,
                                                        span,
                                                    }),
                                                },
                                                ty: fptr_ty,
                                                span,
                                            }],
                                        },
                                        ty: TY_UNIT,
                                        span,
                                    },
                                    span,
                                });
                            }
                            arms.push(HirMatchArm {
                                pat: HirPat {
                                    kind: HirPatKind::EnumVariant {
                                        variant_idx: v_idx,
                                        discriminant: var.discriminant,
                                        fields: pat_fields,
                                    },
                                    ty,
                                    span,
                                },
                                guard: None,
                                body: HirExpr {
                                    kind: HirExprKind::Block {
                                        label_id: None,
                                        block: HirBlock {
                                            stmts: arm_stmts,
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
                        if !arms.is_empty() {
                            if arms.len() < et.variants.len() {
                                arms.push(HirMatchArm {
                                    pat: HirPat {
                                        kind: HirPatKind::Wildcard,
                                        ty,
                                        span,
                                    },
                                    guard: None,
                                    body: HirExpr {
                                        kind: HirExprKind::Unit,
                                        ty: TY_UNIT,
                                        span,
                                    },
                                    span,
                                });
                            }
                            stmts.push(HirStmt::Expr {
                                expr: HirExpr {
                                    kind: HirExprKind::Match {
                                        scrutinee: Box::new(deref_ptr()),
                                        arms,
                                        drop_before_else: false,
                                    },
                                    ty: TY_UNIT,
                                    span,
                                },
                                span,
                            });
                        }
                    }
                }
                _ => {}
            }
        }

        self.completed_hir_fns.push(HirFn {
            id: fid,
            name: name.clone(),
            link_name: name,
            is_exported: false,
            is_c_abi: false,
            is_inline: false,
            is_always_inline: false,
            is_noinline: false,
            is_cold: false,
            params: vec![(ptr_lid, ptr_ty)],
            ret: TY_UNIT,
            locals,
            body: HirBlock {
                stmts,
                tail: None,
                ty: TY_UNIT,
                span,
            },
            async_meta: None,
            file: FileId(0),
            span,
        });
        Ok(Some(fid))
    }
}
