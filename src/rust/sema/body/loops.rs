//! Control-flow desugaring for `for` loops (range, slice/array, `Iterator`) and `?` try expressions.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::hir::*;
use crate::rust::sema::generics::*;
use crate::rust::span::Span;
use crate::rust::types::*;

use super::ast_util::{is_untyped_num_lit, is_var_path};
use super::{BodyChecker, LoopCtx};

impl<'a> BodyChecker<'a> {
    pub(super) fn check_for_loop(
        &mut self,
        label: Option<String>,
        pat: &Pat,
        iter: &Expr,
        body: &Block,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        // Case 1: `for pat in start..end` / `for pat in start..=end` / `for pat in start..`.
        if let ExprKind::Range {
            start: Some(lo_ast),
            end,
            inclusive,
        } = &iter.kind
        {
            if let Some(hi_ast) = end.as_deref() {
                let (hlo, hhi, ity) = if is_untyped_num_lit(lo_ast) && !is_untyped_num_lit(hi_ast) {
                    let hhi = self.check_expr(hi_ast, None)?;
                    let ity = hhi.ty;
                    let hlo = self.check_expr(lo_ast, Some(ity))?;
                    let hlo = self.coerce_expr(hlo, ity)?;
                    (hlo, hhi, ity)
                } else if is_untyped_num_lit(lo_ast)
                    && is_untyped_num_lit(hi_ast)
                    && let PatKind::Ident {
                        name, subpat: None, ..
                    } = &pat.kind
                    && let Some(ht) = self
                        .infer_local_hint(name, &body.stmts, body.tail.as_deref(), None)
                        .filter(|&t| self.sema.types.is_int(t))
                {
                    let hlo = self.check_expr(lo_ast, Some(ht))?;
                    let hhi = self.check_expr(hi_ast, Some(ht))?;
                    (hlo, hhi, ht)
                } else {
                    let hlo = self.check_expr(lo_ast, None)?;
                    let ity = hlo.ty;
                    let hhi = self.check_expr(hi_ast, Some(ity))?;
                    let hhi = self.coerce_expr(hhi, ity)?;
                    (hlo, hhi, ity)
                };
                return self.emit_range_for_loop(
                    label,
                    pat,
                    hlo,
                    Some(hhi),
                    ity,
                    *inclusive,
                    body,
                    span,
                );
            } else if !*inclusive {
                let lo_hint = if is_untyped_num_lit(lo_ast)
                    && let PatKind::Ident {
                        name, subpat: None, ..
                    } = &pat.kind
                {
                    self.infer_local_hint(name, &body.stmts, body.tail.as_deref(), None)
                        .filter(|&t| self.sema.types.is_int(t))
                } else {
                    None
                };
                let hlo = self.check_expr(lo_ast, lo_hint)?;
                let ity = hlo.ty;
                return self.emit_range_for_loop(label, pat, hlo, None, ity, false, body, span);
            }
        }

        // Case 2: `for pat in range_val` (first-class `Range<T>` / `RangeInclusive<T>` / `RangeFrom<T>`),
        // `array`, or `slice`.
        let hiter = if let ExprKind::MethodCall {
            receiver: rng,
            method,
            ty_args,
            args,
        } = &iter.kind
            && matches!(method.as_str(), "rev" | "step_by")
            && ty_args.is_empty()
            && let ExprKind::Range {
                start: Some(lo_ast),
                end: Some(hi_ast),
                inclusive,
            } = &rng.kind
            && is_untyped_num_lit(lo_ast)
            && is_untyped_num_lit(hi_ast)
            && let PatKind::Ident {
                name, subpat: None, ..
            } = &pat.kind
            && let Some(ht) = self
                .infer_local_hint(name, &body.stmts, body.tail.as_deref(), None)
                .filter(|&t| self.sema.types.is_int(t))
            && let Some(cm) = self.sema.core_mod_id
            && let Some(&ops_mod) = self.sema.modules[cm].submodules.get("ops")
            && let Some(&rgid) = self.sema.modules[ops_mod].generic_types.get(if *inclusive {
                "RangeInclusive"
            } else {
                "Range"
            })
            && let Ok(rty) =
                self.sema
                    .instantiate_generic_type_mono(rgid, vec![MonoArg::Type(ht)], rng.span)
        {
            let hrecv = self.check_expr(rng, Some(rty))?;
            self.check_method_call_on_hir(
                hrecv, rng.span, method, ty_args, args, None, iter.span, 0,
            )?
        } else if let ExprKind::Array(es) = &iter.kind
            && !es.is_empty()
            && es.iter().any(super::ast_util::expr_needs_inference_hint)
            && let Some(elem_ty) = {
                let refs: Vec<&Expr> = es.iter().collect();
                self.infer_common_array_elem_ty(&refs, iter.span, false)
                    .or_else(|| {
                        self.infer_pat_hint_from_block(pat, &body.stmts, body.tail.as_deref())
                            .and_then(|raw_elem| self.adapt_pat_hint_to_expr(raw_elem, &es[0]))
                    })
                    .or_else(|| self.infer_common_array_elem_ty(&refs, iter.span, true))
            }
        {
            let arr_ty = self.sema.types.intern_array(elem_ty, es.len() as u64);
            self.check_expr(iter, Some(arr_ty))
                .or_else(|_| self.check_expr(iter, None))?
        } else if let ExprKind::Unary {
            op: op @ (UnaryOp::AddrOf | UnaryOp::AddrOfMut),
            expr: inner,
        } = &iter.kind
            && let ExprKind::Array(es) = &inner.kind
            && !es.is_empty()
            && es.iter().any(super::ast_util::expr_needs_inference_hint)
            && let Some(elem_ty) = {
                let refs: Vec<&Expr> = es.iter().collect();
                self.infer_common_array_elem_ty(&refs, inner.span, false)
                    .or_else(|| {
                        self.infer_pat_hint_from_block(pat, &body.stmts, body.tail.as_deref())
                            .and_then(|raw| self.sema.types.deref_inner(raw).or(Some(raw)))
                            .and_then(|raw_elem| self.adapt_pat_hint_to_expr(raw_elem, &es[0]))
                    })
                    .or_else(|| self.infer_common_array_elem_ty(&refs, inner.span, true))
            }
        {
            let arr_ty = self.sema.types.intern_array(elem_ty, es.len() as u64);
            let ref_ty = self
                .sema
                .types
                .intern_ref(*op == UnaryOp::AddrOfMut, arr_ty);
            self.check_expr(iter, Some(ref_ty))
                .or_else(|_| self.check_expr(iter, None))?
        } else if let ExprKind::Block { block: vb, .. } = &iter.kind
            && vb.tail.as_deref().is_some_and(|t| {
                is_var_path(t, "__v") || is_var_path(t, "__vec_lit") || is_var_path(t, "__vec_buf")
            })
            && let Some(elem_ty) =
                self.infer_pat_hint_from_block(pat, &body.stmts, body.tail.as_deref())
            && let Some(vgid) = self.sema.core_vec_gid()
            && let Ok(vty) = self.sema.instantiate_generic_type_mono(
                vgid,
                vec![MonoArg::Type(elem_ty)],
                iter.span,
            )
        {
            self.check_expr(iter, Some(vty))?
        } else {
            self.check_expr(iter, None)?
        };
        let iter_ty = hiter.ty;
        if let Some((gid, margs)) = self.sema.mono_type_origin.get(&iter_ty).cloned()
            && margs.len() == 1
            && self
                .sema
                .core_mod_id
                .and_then(|cm| self.sema.modules[cm].submodules.get("ops"))
                .copied()
                == Some(self.sema.generic_types[gid.0 as usize].mod_id)
            && let gname = self.sema.generic_types[gid.0 as usize].name.as_str()
            && (gname == "Range" || gname == "RangeInclusive" || gname == "RangeFrom")
            && let Some(MonoArg::Type(ity)) = margs.first().cloned()
            && self.sema.types.is_int(ity)
            && let TypeKind::Struct(st) = self.sema.types.get(iter_ty).clone()
            && !st.fields.is_empty()
        {
            let inclusive = gname == "RangeInclusive";
            let has_end = gname != "RangeFrom";
            let rng_lid = self.alloc_local(String::from("__for_rng"), iter_ty, false, false, span);
            let rng_expr = HirExpr {
                kind: HirExprKind::Local(rng_lid),
                ty: iter_ty,
                span,
            };
            let hlo = HirExpr {
                kind: HirExprKind::Field {
                    base: Box::new(rng_expr.clone()),
                    field_idx: 0,
                    offset: st.fields[0].offset,
                    is_packed: false,
                },
                ty: ity,
                span,
            };
            let hhi = if has_end && st.fields.len() >= 2 {
                Some(HirExpr {
                    kind: HirExprKind::Field {
                        base: Box::new(rng_expr),
                        field_idx: 1,
                        offset: st.fields[1].offset,
                        is_packed: false,
                    },
                    ty: ity,
                    span,
                })
            } else {
                None
            };
            let loop_expr =
                self.emit_range_for_loop(label, pat, hlo, hhi, ity, inclusive, body, span)?;
            return Ok(HirExpr {
                kind: HirExprKind::Block {
                    label_id: None,
                    block: HirBlock {
                        stmts: vec![
                            HirStmt::Let {
                                pat: HirPat {
                                    kind: HirPatKind::Binding {
                                        local: rng_lid,
                                        by_ref: false,
                                        subpat: None,
                                    },
                                    ty: iter_ty,
                                    span,
                                },
                                init: Some(hiter),
                                span,
                            },
                            HirStmt::Expr {
                                expr: loop_expr,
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
            });
        }
        let lid = self.sema.fresh_label_id();
        // `for x in vec_val` (owned `Vec<T>`): pop from reversed copy if `T` needs drop so
        // elements move out cleanly and early `break` drops remaining elements!
        if let Some(elem) = self.sema.vec_elem_ty(iter_ty) {
            if self.sema.type_needs_drop(elem) {
                let v_lid = self.alloc_local(String::from("__for_vec"), iter_ty, true, false, span);
                let vref_ty = self.sema.types.intern_ref(true, iter_ty);
                let vref = HirExpr {
                    kind: HirExprKind::Unary {
                        op: UnaryOp::AddrOfMut,
                        expr: Box::new(HirExpr {
                            kind: HirExprKind::Local(v_lid),
                            ty: iter_ty,
                            span,
                        }),
                    },
                    ty: vref_ty,
                    span,
                };
                let rev_call = self.call_vec_method_hir(iter_ty, "reverse", vref.clone(), span)?;
                let pop_call = self.call_vec_method_hir(iter_ty, "pop", vref, span)?;
                let opt_ty = pop_call.ty;
                let (some_idx, some_disc, none_idx, none_disc) = match self.sema.types.get(opt_ty) {
                    TypeKind::Enum(et) => {
                        let (si, sv) = et
                            .variants
                            .iter()
                            .enumerate()
                            .find(|(_, v)| v.name == "Some")
                            .unwrap();
                        let (ni, nv) = et
                            .variants
                            .iter()
                            .enumerate()
                            .find(|(_, v)| v.name == "None")
                            .unwrap();
                        (si, sv.discriminant, ni, nv.discriminant)
                    }
                    _ => unreachable!(),
                };
                self.loops.push(LoopCtx {
                    label,
                    label_id: lid,
                    is_block: false,
                    break_ty: Some(TY_UNIT),
                });
                self.push_scope();
                let hpat = self.check_pat(pat, elem)?;
                let hb = self.check_block_inner(body, Some(TY_UNIT))?;
                self.pop_scope();
                self.loops.pop();
                let match_e = HirExpr {
                    kind: HirExprKind::Match {
                        scrutinee: Box::new(pop_call),
                        arms: vec![
                            HirMatchArm {
                                pat: HirPat {
                                    kind: HirPatKind::EnumVariant {
                                        variant_idx: some_idx,
                                        discriminant: some_disc,
                                        fields: vec![(0, hpat)],
                                    },
                                    ty: opt_ty,
                                    span,
                                },
                                guard: None,
                                body: HirExpr {
                                    kind: HirExprKind::Block {
                                        label_id: None,
                                        block: hb,
                                    },
                                    ty: TY_UNIT,
                                    span: body.span,
                                },
                                span,
                            },
                            HirMatchArm {
                                pat: HirPat {
                                    kind: HirPatKind::EnumVariant {
                                        variant_idx: none_idx,
                                        discriminant: none_disc,
                                        fields: Vec::new(),
                                    },
                                    ty: opt_ty,
                                    span,
                                },
                                guard: None,
                                body: HirExpr {
                                    kind: HirExprKind::Break {
                                        label_id: lid,
                                        value: None,
                                    },
                                    ty: TY_NEVER,
                                    span,
                                },
                                span,
                            },
                        ],
                    },
                    ty: TY_UNIT,
                    span,
                };
                return Ok(HirExpr {
                    kind: HirExprKind::Block {
                        label_id: None,
                        block: HirBlock {
                            stmts: vec![
                                HirStmt::Let {
                                    pat: HirPat {
                                        kind: HirPatKind::Binding {
                                            local: v_lid,
                                            by_ref: false,
                                            subpat: None,
                                        },
                                        ty: iter_ty,
                                        span,
                                    },
                                    init: Some(hiter),
                                    span,
                                },
                                HirStmt::Expr {
                                    expr: rev_call,
                                    span,
                                },
                                HirStmt::Expr {
                                    expr: HirExpr {
                                        kind: HirExprKind::Loop {
                                            label_id: lid,
                                            body: HirBlock {
                                                stmts: vec![HirStmt::Expr {
                                                    expr: match_e,
                                                    span,
                                                }],
                                                tail: None,
                                                ty: TY_UNIT,
                                                span: body.span,
                                            },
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
                });
            }
            let v_lid = self.alloc_local(String::from("__for_vec"), iter_ty, false, false, span);
            let sl = self.make_vec_slice_expr(
                HirExpr {
                    kind: HirExprKind::Local(v_lid),
                    ty: iter_ty,
                    span,
                },
                elem,
                false,
                span,
            );
            let sl_ty = sl.ty;
            let sl_lid = self.alloc_local(String::from("__for_sl"), sl_ty, false, false, span);
            let le = HirExpr {
                kind: HirExprKind::SliceLen(Box::new(HirExpr {
                    kind: HirExprKind::Local(sl_lid),
                    ty: sl_ty,
                    span,
                })),
                ty: TY_USIZE,
                span,
            };
            let loop_inner = self.emit_seq_for_loop(
                label, lid, pat, elem, false, sl, sl_ty, sl_lid, le, body, span,
            )?;
            return Ok(HirExpr {
                kind: HirExprKind::Block {
                    label_id: None,
                    block: HirBlock {
                        stmts: vec![
                            HirStmt::Let {
                                pat: HirPat {
                                    kind: HirPatKind::Binding {
                                        local: v_lid,
                                        by_ref: false,
                                        subpat: None,
                                    },
                                    ty: iter_ty,
                                    span,
                                },
                                init: Some(hiter),
                                span,
                            },
                            HirStmt::Expr {
                                expr: loop_inner,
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
            });
        }
        // `for x in &vec_val` / `for x in &mut vec_val` -> iterate over `&[T]` / `&mut [T]`.
        let (hiter, iter_ty) = if let TypeKind::Ref { mutable, inner } =
            self.sema.types.get(iter_ty).clone()
            && let Some(elem) = self.sema.vec_elem_ty(inner)
        {
            let derefed = HirExpr {
                kind: HirExprKind::Unary {
                    op: UnaryOp::Deref,
                    expr: Box::new(hiter),
                },
                ty: inner,
                span,
            };
            let sl = self.make_vec_slice_expr(derefed, elem, mutable, span);
            let sty = sl.ty;
            (sl, sty)
        } else {
            (hiter, iter_ty)
        };
        let (elem_ty, is_ref_elem, len_expr, seq_lid) = match self.sema.types.get(iter_ty).clone() {
            TypeKind::Array { elem, len } => {
                if self.sema.type_needs_drop(elem) {
                    return self.check_iterator_for_loop(label, lid, pat, hiter, body, span);
                }
                let sl = self.alloc_local(String::from("__for_arr"), iter_ty, false, false, span);
                (
                    elem,
                    false,
                    HirExpr {
                        kind: HirExprKind::IntLit(len as i128),
                        ty: TY_USIZE,
                        span,
                    },
                    sl,
                )
            }
            TypeKind::Ref { mutable, inner } => match self.sema.types.get(inner).clone() {
                TypeKind::Array { elem, len } => {
                    let sl =
                        self.alloc_local(String::from("__for_arr"), iter_ty, false, false, span);
                    let ref_e = self.sema.types.intern_ref(mutable, elem);
                    (
                        ref_e,
                        true,
                        HirExpr {
                            kind: HirExprKind::IntLit(len as i128),
                            ty: TY_USIZE,
                            span,
                        },
                        sl,
                    )
                }
                TypeKind::Slice(elem) => {
                    let sl =
                        self.alloc_local(String::from("__for_sl"), iter_ty, false, false, span);
                    let ref_e = self.sema.types.intern_ref(mutable, elem);
                    let le = HirExpr {
                        kind: HirExprKind::SliceLen(Box::new(HirExpr {
                            kind: HirExprKind::Local(sl),
                            ty: iter_ty,
                            span,
                        })),
                        ty: TY_USIZE,
                        span,
                    };
                    (ref_e, true, le, sl)
                }
                _ => {
                    return self.check_iterator_for_loop(label, lid, pat, hiter, body, span);
                }
            },
            _ => {
                return self.check_iterator_for_loop(label, lid, pat, hiter, body, span);
            }
        };

        self.emit_seq_for_loop(
            label,
            lid,
            pat,
            elem_ty,
            is_ref_elem,
            hiter,
            iter_ty,
            seq_lid,
            len_expr,
            body,
            span,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_seq_for_loop(
        &mut self,
        label: Option<String>,
        lid: u32,
        pat: &Pat,
        elem_ty: TypeId,
        is_ref_elem: bool,
        hiter: HirExpr,
        iter_ty: TypeId,
        seq_lid: LocalId,
        len_expr: HirExpr,
        body: &Block,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let idx_lid = self.alloc_local(String::from("__for_idx"), TY_USIZE, true, false, span);
        let len_lid = self.alloc_local(String::from("__for_len"), TY_USIZE, false, false, span);
        let cur_idx_lid = self.alloc_local(String::from("__for_i"), TY_USIZE, false, false, span);

        self.loops.push(LoopCtx {
            label,
            label_id: lid,
            is_block: false,
            break_ty: Some(TY_UNIT),
        });
        self.push_scope();
        let hpat = self.check_pat(pat, elem_ty)?;
        let hb = self.check_block_inner(body, Some(TY_UNIT))?;
        self.pop_scope();
        self.loops.pop();

        let elem_raw_ty = if is_ref_elem {
            self.sema.types.deref_inner(elem_ty).unwrap_or(elem_ty)
        } else {
            elem_ty
        };
        let indexed = HirExpr {
            kind: HirExprKind::Index {
                base: Box::new(HirExpr {
                    kind: HirExprKind::Local(seq_lid),
                    ty: iter_ty,
                    span,
                }),
                index: Box::new(HirExpr {
                    kind: HirExprKind::Local(cur_idx_lid),
                    ty: TY_USIZE,
                    span,
                }),
            },
            ty: elem_raw_ty,
            span,
        };
        let bound_val = if is_ref_elem {
            let is_mut = matches!(
                self.sema.types.get(elem_ty),
                TypeKind::Ref { mutable: true, .. }
            );
            HirExpr {
                kind: HirExprKind::Unary {
                    op: if is_mut {
                        UnaryOp::AddrOfMut
                    } else {
                        UnaryOp::AddrOf
                    },
                    expr: Box::new(indexed),
                },
                ty: elem_ty,
                span,
            }
        } else {
            indexed
        };

        let mut loop_stmts = vec![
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
            HirStmt::Let {
                pat: HirPat {
                    kind: HirPatKind::Binding {
                        local: cur_idx_lid,
                        by_ref: false,
                        subpat: None,
                    },
                    ty: TY_USIZE,
                    span,
                },
                init: Some(HirExpr {
                    kind: HirExprKind::Local(idx_lid),
                    ty: TY_USIZE,
                    span,
                }),
                span,
            },
            HirStmt::Expr {
                expr: HirExpr {
                    kind: HirExprKind::CompoundAssign {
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
                    ty: TY_UNIT,
                    span,
                },
                span,
            },
            HirStmt::Let {
                pat: hpat,
                init: Some(bound_val),
                span,
            },
        ];
        loop_stmts.extend(hb.stmts);
        if let Some(t) = hb.tail {
            loop_stmts.push(HirStmt::Expr {
                span: t.span,
                expr: *t,
            });
        }

        let outer_stmts = vec![
            HirStmt::Let {
                pat: HirPat {
                    kind: HirPatKind::Binding {
                        local: seq_lid,
                        by_ref: false,
                        subpat: None,
                    },
                    ty: iter_ty,
                    span,
                },
                init: Some(hiter),
                span,
            },
            HirStmt::Let {
                pat: HirPat {
                    kind: HirPatKind::Binding {
                        local: len_lid,
                        by_ref: false,
                        subpat: None,
                    },
                    ty: TY_USIZE,
                    span,
                },
                init: Some(len_expr),
                span,
            },
            HirStmt::Let {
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
            },
            HirStmt::Expr {
                expr: HirExpr {
                    kind: HirExprKind::Loop {
                        label_id: lid,
                        body: HirBlock {
                            stmts: loop_stmts,
                            tail: None,
                            ty: TY_UNIT,
                            span: body.span,
                        },
                    },
                    ty: TY_UNIT,
                    span,
                },
                span,
            },
        ];

        Ok(HirExpr {
            kind: HirExprKind::Block {
                label_id: None,
                block: HirBlock {
                    stmts: outer_stmts,
                    tail: None,
                    ty: TY_UNIT,
                    span,
                },
            },
            ty: TY_UNIT,
            span,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_range_for_loop(
        &mut self,
        label: Option<String>,
        pat: &Pat,
        hlo: HirExpr,
        hhi: Option<HirExpr>,
        ity: TypeId,
        inclusive: bool,
        body: &Block,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let lid = self.sema.fresh_label_id();
        let cur_lid = self.alloc_local(String::from("__for_cur"), ity, true, false, span);
        let end_lid = hhi
            .as_ref()
            .map(|_| self.alloc_local(String::from("__for_end"), ity, false, false, span));
        let done_lid = if hhi.is_some() && inclusive {
            Some(self.alloc_local(String::from("__for_done"), TY_BOOL, true, false, span))
        } else {
            None
        };

        self.loops.push(LoopCtx {
            label,
            label_id: lid,
            is_block: false,
            break_ty: Some(TY_UNIT),
        });
        self.push_scope();
        let hpat = self.check_pat(pat, ity)?;
        let hb = self.check_block_inner(body, Some(TY_UNIT))?;
        self.pop_scope();
        self.loops.pop();

        let val_lid = self.alloc_local(String::from("__for_val"), ity, false, false, span);
        let mut loop_stmts = Vec::new();
        if let Some(elid) = end_lid {
            let cond_done = if let Some(dlid) = done_lid {
                HirExpr {
                    kind: HirExprKind::Binary {
                        op: BinOpKind::LogOr,
                        lhs: Box::new(HirExpr {
                            kind: HirExprKind::Local(dlid),
                            ty: TY_BOOL,
                            span,
                        }),
                        rhs: Box::new(HirExpr {
                            kind: HirExprKind::Binary {
                                op: BinOpKind::Gt,
                                lhs: Box::new(HirExpr {
                                    kind: HirExprKind::Local(cur_lid),
                                    ty: ity,
                                    span,
                                }),
                                rhs: Box::new(HirExpr {
                                    kind: HirExprKind::Local(elid),
                                    ty: ity,
                                    span,
                                }),
                            },
                            ty: TY_BOOL,
                            span,
                        }),
                    },
                    ty: TY_BOOL,
                    span,
                }
            } else {
                HirExpr {
                    kind: HirExprKind::Binary {
                        op: BinOpKind::Ge,
                        lhs: Box::new(HirExpr {
                            kind: HirExprKind::Local(cur_lid),
                            ty: ity,
                            span,
                        }),
                        rhs: Box::new(HirExpr {
                            kind: HirExprKind::Local(elid),
                            ty: ity,
                            span,
                        }),
                    },
                    ty: TY_BOOL,
                    span,
                }
            };
            loop_stmts.push(HirStmt::Expr {
                expr: HirExpr {
                    kind: HirExprKind::If {
                        cond: Box::new(cond_done),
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
            });
        }
        loop_stmts.push(HirStmt::Let {
            pat: HirPat {
                kind: HirPatKind::Binding {
                    local: val_lid,
                    by_ref: false,
                    subpat: None,
                },
                ty: ity,
                span,
            },
            init: Some(HirExpr {
                kind: HirExprKind::Local(cur_lid),
                ty: ity,
                span,
            }),
            span,
        });

        let inc_cur = HirExpr {
            kind: HirExprKind::Assign {
                lhs: Box::new(HirExpr {
                    kind: HirExprKind::Local(cur_lid),
                    ty: ity,
                    span,
                }),
                rhs: Box::new(HirExpr {
                    kind: HirExprKind::BuiltinInt {
                        op: BuiltinIntOp::WrappingAdd,
                        lhs: Box::new(HirExpr {
                            kind: HirExprKind::Local(cur_lid),
                            ty: ity,
                            span,
                        }),
                        rhs: Some(Box::new(HirExpr {
                            kind: HirExprKind::IntLit(1),
                            ty: ity,
                            span,
                        })),
                    },
                    ty: ity,
                    span,
                }),
            },
            ty: TY_UNIT,
            span,
        };
        if let (Some(elid), Some(dlid)) = (end_lid, done_lid) {
            loop_stmts.push(HirStmt::Expr {
                expr: HirExpr {
                    kind: HirExprKind::If {
                        cond: Box::new(HirExpr {
                            kind: HirExprKind::Binary {
                                op: BinOpKind::Eq,
                                lhs: Box::new(HirExpr {
                                    kind: HirExprKind::Local(cur_lid),
                                    ty: ity,
                                    span,
                                }),
                                rhs: Box::new(HirExpr {
                                    kind: HirExprKind::Local(elid),
                                    ty: ity,
                                    span,
                                }),
                            },
                            ty: TY_BOOL,
                            span,
                        }),
                        then_blk: HirBlock {
                            stmts: vec![HirStmt::Expr {
                                expr: HirExpr {
                                    kind: HirExprKind::Assign {
                                        lhs: Box::new(HirExpr {
                                            kind: HirExprKind::Local(dlid),
                                            ty: TY_BOOL,
                                            span,
                                        }),
                                        rhs: Box::new(HirExpr {
                                            kind: HirExprKind::BoolLit(true),
                                            ty: TY_BOOL,
                                            span,
                                        }),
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
                        else_expr: Some(Box::new(inc_cur)),
                    },
                    ty: TY_UNIT,
                    span,
                },
                span,
            });
        } else {
            loop_stmts.push(HirStmt::Expr {
                expr: inc_cur,
                span,
            });
        }

        loop_stmts.push(HirStmt::Let {
            pat: hpat,
            init: Some(HirExpr {
                kind: HirExprKind::Local(val_lid),
                ty: ity,
                span,
            }),
            span,
        });
        loop_stmts.extend(hb.stmts);
        if let Some(t) = hb.tail {
            loop_stmts.push(HirStmt::Expr {
                span: t.span,
                expr: *t,
            });
        }

        let mut outer_stmts = vec![HirStmt::Let {
            pat: HirPat {
                kind: HirPatKind::Binding {
                    local: cur_lid,
                    by_ref: false,
                    subpat: None,
                },
                ty: ity,
                span,
            },
            init: Some(hlo),
            span,
        }];
        if let (Some(elid), Some(hhi_e)) = (end_lid, hhi) {
            outer_stmts.push(HirStmt::Let {
                pat: HirPat {
                    kind: HirPatKind::Binding {
                        local: elid,
                        by_ref: false,
                        subpat: None,
                    },
                    ty: ity,
                    span,
                },
                init: Some(hhi_e),
                span,
            });
        }
        if let Some(dlid) = done_lid {
            outer_stmts.push(HirStmt::Let {
                pat: HirPat {
                    kind: HirPatKind::Binding {
                        local: dlid,
                        by_ref: false,
                        subpat: None,
                    },
                    ty: TY_BOOL,
                    span,
                },
                init: Some(HirExpr {
                    kind: HirExprKind::BoolLit(false),
                    ty: TY_BOOL,
                    span,
                }),
                span,
            });
        }
        outer_stmts.push(HirStmt::Expr {
            expr: HirExpr {
                kind: HirExprKind::Loop {
                    label_id: lid,
                    body: HirBlock {
                        stmts: loop_stmts,
                        tail: None,
                        ty: TY_UNIT,
                        span: body.span,
                    },
                },
                ty: TY_UNIT,
                span,
            },
            span,
        });
        Ok(HirExpr {
            kind: HirExprKind::Block {
                label_id: None,
                block: HirBlock {
                    stmts: outer_stmts,
                    tail: None,
                    ty: TY_UNIT,
                    span,
                },
            },
            ty: TY_UNIT,
            span,
        })
    }

    fn check_iterator_for_loop(
        &mut self,
        label: Option<String>,
        lid: u32,
        pat: &Pat,
        hiter: HirExpr,
        body: &Block,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let orig_ty = hiter.ty;
        let iter_tid = self.sema.core_trait_id("iter", "Iterator");
        let into_iter_tid = self.sema.core_trait_id("iter", "IntoIterator");
        let (iter_init, iter_lid, next_call) = {
            let probe_lid =
                self.alloc_local(String::from("__for_iter"), orig_ty, true, false, span);
            let probe_recv = HirExpr {
                kind: HirExprKind::Local(probe_lid),
                ty: orig_ty,
                span,
            };
            let direct_next = if let Some(itid) = iter_tid {
                self.call_iterator_trait_method(probe_recv.clone(), span, itid, "next", span)
            } else {
                None
            };
            if let Some(Ok(nc)) = direct_next {
                (hiter, probe_lid, nc)
            } else {
                let into_res = if let Some(iitid) = into_iter_tid {
                    self.call_iterator_trait_method(hiter.clone(), span, iitid, "into_iter", span)
                } else {
                    None
                };
                let into_it_opt = match into_res {
                    Some(Ok(v)) => Some(v),
                    _ => self
                        .check_method_call_on_hir(hiter, span, "into_iter", &[], &[], None, span, 0)
                        .ok(),
                };
                if let Some(into_it) = into_it_opt {
                    let it_ty = into_it.ty;
                    let it_lid =
                        self.alloc_local(String::from("__for_iter"), it_ty, true, false, span);
                    let it_recv = HirExpr {
                        kind: HirExprKind::Local(it_lid),
                        ty: it_ty,
                        span,
                    };
                    let nc_res = iter_tid
                        .and_then(|itid| {
                            self.call_iterator_trait_method(
                                it_recv.clone(),
                                span,
                                itid,
                                "next",
                                span,
                            )
                        })
                        .unwrap_or_else(|| {
                            self.check_method_call_on_hir(
                                it_recv,
                                span,
                                "next",
                                &[],
                                &[],
                                None,
                                span,
                                0,
                            )
                        });
                    let nc = nc_res.map_err(|_| {
                        RustError::new(
                            Phase::Sema,
                            span,
                            format!(
                                "cannot iterate over `{}` in `for` loop",
                                self.sema.types.type_name(orig_ty)
                            ),
                        )
                    })?;
                    (into_it, it_lid, nc)
                } else {
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        format!(
                            "cannot iterate over `{}` in `for` loop",
                            self.sema.types.type_name(orig_ty)
                        ),
                    ));
                }
            }
        };

        let iter_ty = iter_init.ty;
        let opt_ty = next_call.ty;
        let (some_idx, some_disc, item_ty) = match self.sema.types.get(opt_ty) {
            TypeKind::Enum(et) => {
                let Some((si, sv)) = et
                    .variants
                    .iter()
                    .enumerate()
                    .find(|(_, v)| v.name == "Some" && v.fields.len() == 1)
                else {
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        format!(
                            "iterator `next` must return `Option`, found `{}`",
                            self.sema.types.type_name(opt_ty)
                        ),
                    ));
                };
                (si, sv.discriminant, sv.fields[0].ty)
            }
            _ => {
                return Err(RustError::new(
                    Phase::Sema,
                    span,
                    format!(
                        "iterator `next` must return `Option`, found `{}`",
                        self.sema.types.type_name(opt_ty)
                    ),
                ));
            }
        };

        self.loops.push(LoopCtx {
            label,
            label_id: lid,
            is_block: false,
            break_ty: Some(TY_UNIT),
        });
        self.push_scope();
        let hpat = self.check_pat(pat, item_ty)?;
        let hb = self.check_block_inner(body, Some(TY_UNIT))?;
        self.pop_scope();
        self.loops.pop();

        let match_stmt = HirStmt::Expr {
            expr: HirExpr {
                kind: HirExprKind::Match {
                    scrutinee: Box::new(next_call),
                    arms: vec![
                        HirMatchArm {
                            pat: HirPat {
                                kind: HirPatKind::EnumVariant {
                                    variant_idx: some_idx,
                                    discriminant: some_disc,
                                    fields: vec![(0, hpat)],
                                },
                                ty: opt_ty,
                                span,
                            },
                            guard: None,
                            body: HirExpr {
                                kind: HirExprKind::Block {
                                    label_id: None,
                                    block: hb,
                                },
                                ty: TY_UNIT,
                                span: body.span,
                            },
                            span: body.span,
                        },
                        HirMatchArm {
                            pat: HirPat {
                                kind: HirPatKind::Wildcard,
                                ty: opt_ty,
                                span,
                            },
                            guard: None,
                            body: HirExpr {
                                kind: HirExprKind::Break {
                                    label_id: lid,
                                    value: None,
                                },
                                ty: TY_NEVER,
                                span,
                            },
                            span,
                        },
                    ],
                },
                ty: TY_UNIT,
                span,
            },
            span,
        };
        Ok(HirExpr {
            kind: HirExprKind::Block {
                label_id: None,
                block: HirBlock {
                    stmts: vec![
                        HirStmt::Let {
                            pat: HirPat {
                                kind: HirPatKind::Binding {
                                    local: iter_lid,
                                    by_ref: false,
                                    subpat: None,
                                },
                                ty: iter_ty,
                                span,
                            },
                            init: Some(iter_init),
                            span,
                        },
                        HirStmt::Expr {
                            expr: HirExpr {
                                kind: HirExprKind::Loop {
                                    label_id: lid,
                                    body: HirBlock {
                                        stmts: vec![match_stmt],
                                        tail: None,
                                        ty: TY_UNIT,
                                        span: body.span,
                                    },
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
        })
    }

    pub(super) fn check_try_expr(
        &mut self,
        inner: &Expr,
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let skip_err_hint = matches!(
            &inner.kind,
            ExprKind::MethodCall { method, .. }
                if matches!(method.as_str(), "map_err" | "ok_or" | "ok_or_else")
        );
        let prev_try_ok = self.try_ok_hint;
        let inner_exp = if skip_err_hint {
            self.try_ok_hint = expected;
            None
        } else {
            expected.and_then(|ok_ty| {
                let ret_ty = self.ret_ty;
                if let TypeKind::Enum(ret_et) = self.sema.types.get(ret_ty).clone() {
                    if let Some(err_v) = ret_et
                        .variants
                        .iter()
                        .find(|v| v.name == "Err" && v.fields.len() == 1)
                        && let Some(res_gid) = self.sema.core_result_gid()
                    {
                        return self
                            .sema
                            .instantiate_generic_type_mono(
                                res_gid,
                                vec![MonoArg::Type(ok_ty), MonoArg::Type(err_v.fields[0].ty)],
                                span,
                            )
                            .ok();
                    }
                    if ret_et
                        .variants
                        .iter()
                        .any(|v| v.name == "Some" && v.fields.len() == 1)
                        && let Some(opt_gid) = self.sema.core_option_gid()
                    {
                        return self
                            .sema
                            .instantiate_generic_type_mono(
                                opt_gid,
                                vec![MonoArg::Type(ok_ty)],
                                span,
                            )
                            .ok();
                    }
                }
                if self.is_inferring_ret
                    && self.ret_ty == TY_UNIT
                    && let Some(res_gid) = self.sema.core_result_gid()
                {
                    return self
                        .sema
                        .instantiate_generic_type_mono(
                            res_gid,
                            vec![MonoArg::Type(ok_ty), MonoArg::Type(TY_UNIT)],
                            span,
                        )
                        .ok();
                }
                None
            })
        };
        let he_res = self.check_expr(inner, inner_exp);
        self.try_ok_hint = prev_try_ok;
        let he = he_res?;
        let ety = he.ty;
        let TypeKind::Enum(et) = self.sema.types.get(ety).clone() else {
            return Err(RustError::new(
                Phase::Sema,
                span,
                format!(
                    "the `?` operator can only be applied to `Result` or `Option`, found `{}`",
                    self.sema.types.type_name(ety)
                ),
            ));
        };
        let ok_v = et
            .variants
            .iter()
            .enumerate()
            .find(|(_, v)| v.name == "Ok" && v.fields.len() == 1);
        let err_v = et
            .variants
            .iter()
            .enumerate()
            .find(|(_, v)| v.name == "Err" && v.fields.len() == 1);
        if let (Some((ok_idx, ok_info)), Some((err_idx, err_info))) = (ok_v, err_v) {
            let ok_ty = ok_info.fields[0].ty;
            let err_ty = err_info.fields[0].ty;
            let ret_ty =
                if self.is_inferring_ret && self.inferred_ret.is_none() && self.ret_ty == TY_UNIT {
                    if let Some(ok_t) = self.provisional_result_ok
                        && let Some(rgid) = self.sema.core_result_gid()
                        && let Ok(comb) = self.sema.instantiate_generic_type_mono(
                            rgid,
                            vec![MonoArg::Type(ok_t), MonoArg::Type(err_ty)],
                            span,
                        )
                    {
                        self.provisional_try_ret = Some(comb);
                        comb
                    } else {
                        self.provisional_try_ret.get_or_insert(ety);
                        ety
                    }
                } else {
                    self.inferred_ret.unwrap_or(self.ret_ty)
                };
            let TypeKind::Enum(ret_et) = self.sema.types.get(ret_ty).clone() else {
                return Err(RustError::new(
                    Phase::Sema,
                    span,
                    format!(
                        "the `?` operator can only be used in a function that returns `Result`, found `{}`",
                        self.sema.types.type_name(ret_ty)
                    ),
                ));
            };
            let Some((ret_err_idx, ret_err_info)) = ret_et
                .variants
                .iter()
                .enumerate()
                .find(|(_, v)| v.name == "Err" && v.fields.len() == 1)
            else {
                return Err(RustError::new(
                    Phase::Sema,
                    span,
                    format!(
                        "return type `{}` has no `Err` variant for `?`",
                        self.sema.types.type_name(ret_ty)
                    ),
                ));
            };
            let ret_err_ty = ret_err_info.fields[0].ty;
            let ok_lid = self.alloc_local(String::from("__try_ok"), ok_ty, false, false, span);
            let err_lid = self.alloc_local(String::from("__try_err"), err_ty, false, false, span);
            let err_local = HirExpr {
                kind: HirExprKind::Local(err_lid),
                ty: err_ty,
                span,
            };
            let err_val = if err_ty == ret_err_ty {
                err_local
            } else if let Some(converted) =
                self.try_emit_into_expr(&err_local, &err_local, Some(ret_err_ty), span)?
            {
                converted
            } else {
                self.coerce_expr(err_local, ret_err_ty)?
            };
            let ret_err = HirExpr {
                kind: HirExprKind::Return {
                    value: Some(Box::new(HirExpr {
                        kind: HirExprKind::EnumInit {
                            variant_idx: ret_err_idx,
                            discriminant: ret_err_info.discriminant,
                            fields: vec![(0, err_val)],
                        },
                        ty: ret_ty,
                        span,
                    })),
                },
                ty: TY_NEVER,
                span,
            };
            return Ok(HirExpr {
                kind: HirExprKind::Match {
                    scrutinee: Box::new(he),
                    arms: vec![
                        HirMatchArm {
                            pat: HirPat {
                                kind: HirPatKind::EnumVariant {
                                    variant_idx: ok_idx,
                                    discriminant: ok_info.discriminant,
                                    fields: vec![(
                                        0,
                                        HirPat {
                                            kind: HirPatKind::Binding {
                                                local: ok_lid,
                                                by_ref: false,
                                                subpat: None,
                                            },
                                            ty: ok_ty,
                                            span,
                                        },
                                    )],
                                },
                                ty: ety,
                                span,
                            },
                            guard: None,
                            body: HirExpr {
                                kind: HirExprKind::Local(ok_lid),
                                ty: ok_ty,
                                span,
                            },
                            span,
                        },
                        HirMatchArm {
                            pat: HirPat {
                                kind: HirPatKind::EnumVariant {
                                    variant_idx: err_idx,
                                    discriminant: err_info.discriminant,
                                    fields: vec![(
                                        0,
                                        HirPat {
                                            kind: HirPatKind::Binding {
                                                local: err_lid,
                                                by_ref: false,
                                                subpat: None,
                                            },
                                            ty: err_ty,
                                            span,
                                        },
                                    )],
                                },
                                ty: ety,
                                span,
                            },
                            guard: None,
                            body: ret_err,
                            span,
                        },
                    ],
                },
                ty: ok_ty,
                span,
            });
        }

        let some_v = et
            .variants
            .iter()
            .enumerate()
            .find(|(_, v)| v.name == "Some" && v.fields.len() == 1);
        let none_v = et
            .variants
            .iter()
            .enumerate()
            .find(|(_, v)| v.name == "None" && v.fields.is_empty());
        if let (Some((some_idx, some_info)), Some((none_idx, none_info))) = (some_v, none_v) {
            let some_ty = some_info.fields[0].ty;
            let ret_ty =
                if self.is_inferring_ret && self.inferred_ret.is_none() && self.ret_ty == TY_UNIT {
                    self.provisional_try_ret.get_or_insert(ety);
                    ety
                } else {
                    self.inferred_ret.unwrap_or(self.ret_ty)
                };
            let TypeKind::Enum(ret_et) = self.sema.types.get(ret_ty).clone() else {
                return Err(RustError::new(
                    Phase::Sema,
                    span,
                    format!(
                        "the `?` operator can only be used in a function that returns `Option`, found `{}`",
                        self.sema.types.type_name(ret_ty)
                    ),
                ));
            };
            let Some((ret_none_idx, ret_none_info)) = ret_et
                .variants
                .iter()
                .enumerate()
                .find(|(_, v)| v.name == "None" && v.fields.is_empty())
            else {
                return Err(RustError::new(
                    Phase::Sema,
                    span,
                    format!(
                        "return type `{}` has no `None` variant for `?`",
                        self.sema.types.type_name(ret_ty)
                    ),
                ));
            };
            let some_lid =
                self.alloc_local(String::from("__try_some"), some_ty, false, false, span);
            let ret_none = HirExpr {
                kind: HirExprKind::Return {
                    value: Some(Box::new(HirExpr {
                        kind: HirExprKind::EnumInit {
                            variant_idx: ret_none_idx,
                            discriminant: ret_none_info.discriminant,
                            fields: Vec::new(),
                        },
                        ty: ret_ty,
                        span,
                    })),
                },
                ty: TY_NEVER,
                span,
            };
            return Ok(HirExpr {
                kind: HirExprKind::Match {
                    scrutinee: Box::new(he),
                    arms: vec![
                        HirMatchArm {
                            pat: HirPat {
                                kind: HirPatKind::EnumVariant {
                                    variant_idx: some_idx,
                                    discriminant: some_info.discriminant,
                                    fields: vec![(
                                        0,
                                        HirPat {
                                            kind: HirPatKind::Binding {
                                                local: some_lid,
                                                by_ref: false,
                                                subpat: None,
                                            },
                                            ty: some_ty,
                                            span,
                                        },
                                    )],
                                },
                                ty: ety,
                                span,
                            },
                            guard: None,
                            body: HirExpr {
                                kind: HirExprKind::Local(some_lid),
                                ty: some_ty,
                                span,
                            },
                            span,
                        },
                        HirMatchArm {
                            pat: HirPat {
                                kind: HirPatKind::EnumVariant {
                                    variant_idx: none_idx,
                                    discriminant: none_info.discriminant,
                                    fields: Vec::new(),
                                },
                                ty: ety,
                                span,
                            },
                            guard: None,
                            body: ret_none,
                            span,
                        },
                    ],
                },
                ty: some_ty,
                span,
            });
        }

        Err(RustError::new(
            Phase::Sema,
            span,
            format!(
                "cannot apply `?` to enum `{}`",
                self.sema.types.type_name(ety)
            ),
        ))
    }
}
